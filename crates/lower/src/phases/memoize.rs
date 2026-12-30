// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Memoize.scala
//! dotty's `Memoize`: each getter of a class gets a private field that its right-hand side
//! (or, for a class parameter, the constructor) initializes and that the getter returns; a
//! setter stores its argument in the field; a constant `final` value needs no field. The class's
//! own accessors come first, then those `Mixin` added, in its order.

use super::accessor_names::{derivable_name, setter_getter_name};
use super::adapt::adapt_plain;
use super::getters::{is_const_final, is_param_accessor, is_setter};
use super::literals::is_wildcard;
use super::trait_fields::implemented_by;
use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::name_kinds;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::tags::{FIELDaccessor, INLINE, LAZY, LOCAL, MUTABLE, PRIVATE};
use tasty::{Erased, Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The getters of a class `Memoize` gave fields, by their names and by their run-time names, none
/// for a run-time name of several.
#[derive(Default)]
struct Memoized {
    by_name: FxHashMap<String, SymbolId>,
    by_run_name: FxHashMap<String, Option<SymbolId>>,
}

impl Memoized {
    fn insert(&mut self, l: &Lower, getter: SymbolId) {
        let s = l.u.symbol(getter);
        self.by_name.entry(s.name.clone()).or_insert(getter);
        let derivable = derivable_name(s.run_name()).to_owned();
        self.by_run_name.entry(derivable).and_modify(|g| *g = None).or_insert(Some(getter));
    }

    /// Finds the getter whose field `setter`, at `span`, stores in: that of `y_=` is named `y`,
    /// that of trait setter `T$_setter_$b_=` is named `b` at run time, as `@targetName("b") val y`.
    /// Refuses, as dotty, a trait setter in a class with two such getters, as that of
    /// `trait T { @targetName("b") val y = 1 }` in `class C extends T { val b = "s" }`.
    fn getter(&self, setter: &str, span: Span) -> Result<Option<SymbolId>> {
        let getter = setter_getter_name(setter);
        if !setter.contains(name_kinds::TRAIT_SETTER_SEPARATOR) {
            return Ok(self.by_name.get(getter).copied());
        }
        match self.by_run_name.get(getter) {
            Some(None) => unsupported(span, format!("a trait's value named {getter} as another at run time")),
            found => Ok(found.copied().flatten()),
        }
    }
}

pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    let items = l.tpd.items(body).to_vec();
    let mut fields: FxHashMap<TNodeId, TNodeId> = FxHashMap::default();
    let mut memoized = Memoized::default();
    let mut fence = false;
    for mixed in [false, true] {
        for &stat in &items {
            let param_setter =
                |l: &Lower, s| is_param_accessor(l, s) && is_setter(l, s) && !l.u.is_trait(class);
            let accessor = l
                .tpd
                .sym(stat)
                .filter(|&s| has(l.u, s, FIELDaccessor) && (!l.u.is_deferred(s) || param_setter(l, s)));
            let Some(accessor) = accessor.filter(|&s| l.is_mixin_accessor(s) == mixed) else { continue };
            if is_setter(l, accessor) {
                l.u.set_deferred(accessor, false);
                let getter = memoized.getter(&l.u.symbol(accessor).name, l.tpd.span(td))?;
                setter(l, stat, getter, &mut fence);
            } else if !is_const_final(l, accessor)
                && !has(l.u, accessor, LAZY)
                && !(has(l.u, accessor, INLINE) && !mixed)
            {
                fields.extend(getter(l, class, stat, accessor).map(|f| (stat, f)));
                memoized.insert(l, accessor);
            }
        }
    }
    let mut stats = Vec::new();
    for stat in items {
        stats.extend(fields.get(&stat).copied());
        stats.push(stat);
    }
    for getter in super::js_traits::mixed_in_js_trait_vals(l, class) {
        fence |= js_trait_val_field(l, class, getter);
    }
    if fence {
        let spans = super::walk::children(l.tpd, template).into_iter().map(|c| l.tpd.span(c));
        let own = spans.filter(|&s| l.is_in_file_of(s, class));
        let end = own.reduce(Span::union).unwrap_or(l.tpd.span(template));
        let release_fence = l.equality()?.release_fence;
        let call = l.static_call(release_fence, &[]);
        l.tpd.get_mut(call).span = end.end_pos();
        stats.push(call);
    }
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    Ok(())
}

/// Makes getter definition `stat` of `getter` return its field, or the value of a type needing
/// none (dotty's `erasedBottomTree`); the field's definition, none for a mixed-in or
/// uninitialized getter of such a type.
fn getter(l: &mut Lower, class: SymbolId, stat: TNodeId, getter: SymbolId) -> Option<TNodeId> {
    let Tree::DefDef { name, paramss, tpt, rhs } = *l.tpd.tree(stat) else { unreachable!("a getter") };
    let mixed_in = l.is_mixin_accessor(getter);
    let bottom = bottom(l, getter);
    let span = l.tpd.span(stat);
    let init = rhs.filter(|&r| !is_wildcard(l, r));
    let field = (bottom.is_none() || !mixed_in && init.is_some()).then(|| {
        let name_text = field_name(l, getter);
        let mut flags = Flags::default().with(PRIVATE).with(LOCAL);
        if has(l.u, getter, MUTABLE) {
            flags = flags.with(MUTABLE);
        }
        let field = l.u.define(symbol(&name_text, Kind::Val, class, flags));
        l.fields.insert(field, getter);
        l.getter_fields.insert(getter, field);
        let info = l.u.info(getter);
        l.u.set_info(field, info);
        let field_span = if mixed_in && init.is_none() { Span::NONE } else { span };
        let field_tpt = l.type_tree(info, field_span);
        let def = Tree::ValDef { name, tpt: field_tpt, rhs: init };
        (field, l.tpd.node(def, field_span, None, Some(field)))
    });
    let tpt_span = l.tpd.span(tpt);
    let inferred = matches!(l.tpd.tree(tpt), Tree::TypeTree { inferred: true });
    let recorded = l.getters.rhs.get(&getter).copied();
    let read_span = match (recorded, rhs.map(|r| l.tpd.span(r))) {
        _ if inferred && tpt_span.exists() => tpt_span.end_pos(),
        (Some(r), _) => r,
        (None, Some(r)) if r.exists() => r.with_point(r.start()),
        _ if span.exists() => span.with_point(span.start()),
        _ => span,
    };
    let read = match (bottom, field) {
        (Some(e), _) if e == Erased::boxed_unit() || e == Erased::Unit && l.backend == crate::Backend::Js => {
            let unit = l.defs.boxed_unit_unit;
            l.ident(unit, read_span)
        }
        (Some(Erased::Unit), _) => l.unit_literal(read_span),
        (Some(Erased::Null), _) => l.null_literal(read_span),
        (Some(_), _) => {
            let null = l.null_literal(read_span);
            l.throw_(null)
        }
        (None, Some((field, _))) => l.field_ref(field, read_span),
        (None, None) => unreachable!("a field"),
    };
    l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: Some(read) };
    field.map(|(_, def)| def)
}

/// The name of the field of `getter`: in a class file its run-time name, which another field of
/// another type may have; in NIR and Scala.js IR its own, which no other field of the class has.
fn field_name(l: &Lower, getter: SymbolId) -> String {
    let s = l.u.symbol(getter);
    let name = match l.backend {
        crate::Backend::Jvm => s.run_name(),
        _ => &s.name,
    };
    derivable_name(name).to_owned()
}

/// Makes the field of class `class` that the trait setter of JS trait getter `getter` stores in
/// mutable; whether the class has one, the back end leaving out that of a mixed-in getter.
fn js_trait_val_field(l: &mut Lower, class: SymbolId, getter: SymbolId) -> bool {
    if implemented_by(l, class, getter) {
        return true;
    }
    let name = l.u.symbol(getter).name.clone();
    let own =
        l.u.decls_named(class, &name).into_iter().find(|&g| !is_setter(l, g) && !l.bridges.contains(&g));
    let Some(own) = own.filter(|&g| !is_param_accessor(l, g)) else { return false };
    let Some(&field) = l.getter_fields.get(&own) else { return false };
    let flags = l.u.symbol(field).flags.with(MUTABLE);
    l.u.set_flags(field, flags);
    true
}

/// The erased class of getter `getter`'s value if it is `Unit`, `BoxedUnit`, `Null` or `Nothing`,
/// which need no field unless `@volatile` (dotty's `isErasableBottomField`).
pub fn bottom(l: &mut Lower, getter: SymbolId) -> Option<Erased> {
    if l.u.is_annotated(getter, "scala.volatile") {
        return None;
    }
    let info = l.u.info(getter);
    let erased = l.u.erase(info);
    let boxed_unit = erased == Erased::boxed_unit();
    (boxed_unit || matches!(erased, Erased::Unit | Erased::Null | Erased::Nothing)).then_some(erased)
}

/// Makes setter definition `stat` store its argument, cast or unboxed to the field's type, in the
/// field of its getter `getter`, if there is one and it is not a class parameter's `val`; else its
/// body stays `()`. The parameter of a value class holds the underlying value, as the field does.
/// A `val`'s field becomes mutable, and `fence` true (dotty's `classesThatNeedReleaseFence`).
fn setter(l: &mut Lower, stat: TNodeId, getter: Option<SymbolId>, fence: &mut bool) {
    let Tree::DefDef { name, paramss, tpt, rhs } = *l.tpd.tree(stat) else { unreachable!("a setter") };
    let unit_body = |l: &mut Lower| rhs.unwrap_or_else(|| l.unit_literal(l.tpd.span(stat)));
    let Some(getter) = getter.filter(|&g| !is_param_accessor(l, g) || has(l.u, g, MUTABLE)) else {
        let rhs = unit_body(l);
        l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) };
        return;
    };
    let field = l.fields.iter().find_map(|(&f, &g)| (g == getter && f != g).then_some(f));
    if !has(l.u, getter, MUTABLE) {
        if let Some(field) = field {
            let flags = l.u.symbol(field).flags.with(MUTABLE);
            l.u.set_flags(field, flags);
        }
        *fence = true;
    }
    let rhs = match (bottom(l, getter), field) {
        (Some(_), _) if l.backend == crate::Backend::Jvm => l.unit_literal(Span::NONE),
        (Some(_), _) if rhs.is_none() => {
            let s = l.tpd.span(stat);
            l.unit_literal(if s.exists() { s.with_point(s.start()) } else { s })
        }
        (Some(_), _) | (None, None) => unit_body(l),
        (None, Some(field)) => {
            let param_tree = l.tpd.items(l.tpd.clause_items(paramss)[0])[0];
            let span = rhs.map_or(l.tpd.span(param_tree), |r| l.tpd.span(r));
            let param = l.tpd.sym(param_tree).expect("a setter's parameter");
            let lhs = l.field_ref(field, span);
            let value = l.ident(param, span);
            let field_info = l.u.info(field);
            let field_type = l.u.erase(field_info);
            let param_info = l.u.info(param);
            let param_type = l.u.erase(param_info);
            let value = adapt_plain(l, value, &param_type, &field_type);
            let unit = l.u.intern_type(tasty::Type::Constant(tasty::tags::UNITconst, 0));
            l.tpd.node(Tree::Assign { lhs, rhs: value }, span, Some(unit), None)
        }
    };
    l.tpd.get_mut(stat).tree = Tree::DefDef { name, paramss, tpt, rhs: Some(rhs) };
}
