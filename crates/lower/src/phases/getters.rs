// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Getters.scala
//! dotty's `Getters`: each value of a class becomes a parameterless getter method with the
//! value's right-hand side, none for a class parameter's; a static or private local value stays a field,
//! none for a class parameter only the constructor uses (assignments: `setter_calls.rs`).

use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::tags::{
    ERASED, FIELDaccessor, FINAL, INLINE, LAZY, LOCAL, MUTABLE, PARAMsetter, PRIVATE, STATIC, SYNTHETIC,
};
use tasty::{Flags, Kind, SymbolId, Type};
use typer::tpd::{TNodeId, Template, Tree};

/// The annotation of a class parameter that may not become a field.
const CONSTRUCTOR_ONLY: &str = "scala.annotation.constructorOnly";

/// What `Getters` records of a unit's values.
#[derive(Default)]
pub struct GetterTables {
    /// The span of each getter's right-hand side, its point at its start.
    pub rhs: FxHashMap<SymbolId, Span>,
    /// The owner of each field made a local of its class's constructor, and of each symbol
    /// declared in such a field, before.
    pub owners_before: FxHashMap<SymbolId, SymbolId>,
}

/// Makes the values of class definition `td` getters, an object's lazy ones in a class; drops the
/// private parameter fields not in `retained`; makes the private local values not in `retained`
/// values of the constructor; drops the values of objects in objects.
pub fn transform(l: &mut Lower, td: TNodeId, retained: &FxHashSet<SymbolId>) -> Result<()> {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, body, .. } = *l.tpd.tree(template) else { return Ok(()) };
    let constructor = l.tpd.sym(constr).expect("a constructor's symbol");
    let stats = l.tpd.items(body).to_vec();
    let mut kept = Vec::new();
    for stat in stats {
        kept.push(stat);
        let Tree::ValDef { name, tpt, rhs } = *l.tpd.tree(stat) else { continue };
        let Some(sym) = l.tpd.sym(stat) else { continue };
        let owner = l.u.symbol(sym).owner;
        if !owner.is_some_and(|o| l.u.is_class(o)) || has(l.u, sym, ERASED) {
            continue;
        }
        let in_trait = owner.is_some_and(|o| l.u.is_trait(o));
        let in_value_class = owner.is_some_and(|o| l.u.underlying(o).is_some());
        if l.u.is_module(sym) {
            if owner.is_some_and(|o| l.u.is_static_module(o)) {
                kept.pop();
                continue;
            }
            let flags = l.u.symbol(sym).flags.with(LAZY);
            l.u.set_flags(sym, flags);
        }
        if has(l.u, sym, LAZY) {
            let flags = l.u.symbol(sym).flags.with(FIELDaccessor);
            l.u.set_flags(sym, flags);
            if let (Some(class), Some(rhs), false) = (owner, rhs, in_trait) {
                super::lazy_vals::define_members(l, class, sym, rhs);
            }
            let paramss = l.tpd.clauses(&[]);
            l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs };
            continue;
        }
        if has(l.u, sym, STATIC) {
            l.fields.insert(sym, sym);
            continue;
        }
        if rhs.is_none() && !is_param_accessor(l, sym) {
            let flags = l.u.symbol(sym).flags.with(FIELDaccessor);
            l.u.set_flags(sym, flags);
            l.u.set_deferred(sym, true);
            let paramss = l.tpd.clauses(&[]);
            l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: None };
            continue;
        }
        let private_local = has(l.u, sym, PRIVATE) && has(l.u, sym, LOCAL) && !in_trait && !in_value_class;
        if private_local && is_param_accessor(l, sym) && !retained.contains(&sym) {
            kept.pop();
            l.u.unenter(sym);
            continue;
        }
        if is_param_accessor(l, sym) && l.u.is_annotated(sym, CONSTRUCTOR_ONLY) {
            return unsupported(l.tpd.span(stat), "a `@constructorOnly` parameter retained as a field");
        }
        if private_local && !is_param_accessor(l, sym) && !retained.contains(&sym) {
            if let Some(class) = l.u.symbol(sym).owner {
                l.getters.owners_before.insert(sym, class);
            }
            l.u.set_owner(sym, constructor);
            for local in l.u.symbol(sym).decls.clone() {
                l.getters.owners_before.insert(local, sym);
                l.u.set_owner(local, constructor);
            }
            continue;
        }
        if private_local {
            l.fields.insert(sym, sym);
            continue;
        }
        let flags = l.u.symbol(sym).flags.with(FIELDaccessor);
        l.u.set_flags(sym, flags);
        if let (Tree::TypeTree { inferred: true }, Some(rhs)) = (l.tpd.tree(tpt), rhs) {
            let at = l.tpd.span(rhs).without_inlined_call().start_pos();
            l.tpd.get_mut(tpt).span = at;
        }
        let paramss = l.tpd.clauses(&[]);
        l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs };
        let setter_name = format!("{}_=", l.u.symbol(sym).name);
        let class = owner.expect("a value's class");
        if has(l.u, sym, MUTABLE) && l.u.decls_named(class, &setter_name).is_empty() {
            let at = Span::at(l.tpd.span(td).point());
            kept.push(param_setter(l, class, sym, &setter_name, at));
        }
    }
    let Tree::Template { constr, parents, self_, .. } = *l.tpd.tree(template) else {
        unreachable!("a template")
    };
    let body = l.tpd.list(&kept);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    Ok(())
}

/// The setter `name(x$0)` of variable `var` of class `class` that has none (a private mutable
/// class parameter) at `span`, with all of `var`'s flags and `FIELDaccessor`, its body left to
/// `Memoize` (dotty's `ensureSetter`).
fn param_setter(l: &mut Lower, class: SymbolId, var: SymbolId, name: &str, span: Span) -> TNodeId {
    let flags = l.u.symbol(var).flags.with(FIELDaccessor);
    let setter = l.u.define(symbol(name, Kind::Def, class, flags));
    let value = l.u.info(var);
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let binder = l.u.fresh_binder();
    let params = [(l.u.intern_name(&name_kinds::synthetic_param(0)), value)];
    let info = l.u.intern_method(binder, &params, unit, false, false);
    l.u.set_info(setter, info);
    let param = l.u.define(symbol(
        &name_kinds::synthetic_param(0),
        Kind::Param,
        setter,
        Flags::default().with(SYNTHETIC),
    ));
    l.u.set_info(param, value);
    let param = l.param_def(param, span);
    let tpt = l.type_tree(unit, span);
    l.build().def_def(setter, &[&[param]], tpt, None, span)
}

/// Records the span of the right-hand side of each getter of class definition `td`, its point at
/// its start.
pub fn record_rhs(l: &mut Lower, td: TNodeId) {
    let Some(Template { body, .. }) = l.tpd.class_template(td) else { return };
    for &stat in l.tpd.items(body) {
        let (Tree::DefDef { rhs: Some(rhs), .. }, Some(s)) = (l.tpd.tree(stat), l.tpd.sym(stat)) else {
            continue;
        };
        let r = l.tpd.span(*rhs).without_inlined_call();
        if has(l.u, s, FIELDaccessor) && r.exists() {
            l.getters.rhs.insert(s, r.with_point(r.start()));
        }
    }
}

/// Whether `s` is a value a class parameter defines (the typer marks it `PARAMsetter`).
pub fn is_param_accessor(l: &Lower, s: SymbolId) -> bool {
    has(l.u, s, PARAMsetter)
}

/// Whether `s` is a `final` value, not a variable, of a constant type, which needs no field
/// (dotty's `isConstExprFinalVal`).
pub fn is_const_final(l: &mut Lower, s: SymbolId) -> bool {
    is_constant_value(l, s) && !super::prep_js_interop::sjs_needs_field(l, s)
}

/// Whether `s` is a `final` or `inline` value, not a variable, whose references are its constant if
/// it is of a constant type (dotty's `isInlineVal`).
pub fn is_inline_value(l: &Lower, s: SymbolId) -> bool {
    let value = l.u.symbol(s).kind == Kind::Val || has(l.u, s, FIELDaccessor);
    value && !has(l.u, s, MUTABLE) && (has(l.u, s, FINAL) || has(l.u, s, INLINE))
}

/// Whether `s` is a `final` value, not a variable, of a constant type.
fn is_constant_value(l: &mut Lower, s: SymbolId) -> bool {
    if !has(l.u, s, FINAL) || !is_inline_value(l, s) {
        return false;
    }
    let info = l.u.info(s);
    matches!(l.u.ty(info), Type::Constant(..) | Type::Str(_))
}

/// Whether `setter` of trait `mixin` is a variable's whose getter `class` does not get from
/// `mixin`, an abstract variable's.
pub fn is_abstract_var_setter(l: &mut Lower, class: SymbolId, mixin: SymbolId, setter: SymbolId) -> bool {
    let name = l.u.symbol(setter).name.clone();
    let getters = l.u.decls_named(mixin, name.strip_suffix(name_kinds::SETTER_SUFFIX).unwrap_or(&name));
    let var = getters.into_iter().find(|&g| has(l.u, g, MUTABLE) && !is_setter(l, g));
    var.is_some_and(|g| !super::trait_fields::implemented_by(l, class, g))
}

/// Whether `s` is the setter `x_=` of a variable.
pub fn is_setter(l: &Lower, s: SymbolId) -> bool {
    has(l.u, s, FIELDaccessor) && l.u.symbol(s).name.ends_with(name_kinds::SETTER_SUFFIX)
}
