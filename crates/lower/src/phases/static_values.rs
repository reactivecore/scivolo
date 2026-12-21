// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/MoveStatics.scala
//! `@static` values of an object as Scala Native emulates static fields: fields of the object
//! without initializers, set by a `<clinit>` of the companion class, their setters static methods
//! of the companion (dotty's `MoveStatics` for values). For Scala Native the `<clinit>` is
//! positioned at the first initial value, or at the companion's first statement if that comes
//! before it and the companion has lazy values.

use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::{name_kinds, nme};
use syntax::ast::Span;
use tasty::tags::{LAZY, LOCAL, MUTABLE, PRIVATE, STATIC, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Template, Tree};

/// Makes the `@static` values among `stats` of object class `module` with template body `body`
/// fields without initializers; the setters of the variables but `private[this]` ones, with their
/// bodies, and a `<clinit>` of companion class `class`, defined by `target`, storing their initial
/// values, to move there.
pub fn transform(
    l: &mut Lower,
    (module, class, target): (SymbolId, SymbolId, TNodeId),
    (stats, body): (&[TNodeId], &[TNodeId]),
) -> Result<Vec<TNodeId>> {
    let mut inits = Vec::new();
    let jvm = l.backend.as_jvm();
    for &stat in stats {
        let Tree::ValDef { name, tpt, rhs } = *l.tpd.tree(stat) else { continue };
        let Some(s) = l.tpd.sym(stat) else { continue };
        if has(l.u, s, LAZY) || l.u.is_module(s) {
            return unsupported(l.tpd.span(stat), "@static lazy values");
        }
        let Some(rhs) = rhs else { return unsupported(l.tpd.span(stat), "@static values without a value") };
        super::static_members::check_needs_no_this(l, rhs, false)?;
        let flags = l.u.symbol(s).flags.with(STATIC);
        l.u.set_flags(s, flags);
        l.tpd.get_mut(stat).tree = Tree::ValDef { name, tpt, rhs: None };
        inits.push((s, rhs));
    }
    if inits.is_empty() {
        return Ok(Vec::new());
    }
    let source = l.u.source_module(module).expect("an object's value");
    let mut moved = Vec::new();
    let with_setter = |&s: &SymbolId| has(l.u, s, MUTABLE) && !(has(l.u, s, PRIVATE) && has(l.u, s, LOCAL));
    let vars: Vec<SymbolId> = inits.iter().map(|&(s, _)| s).filter(with_setter).collect();
    for var in vars {
        let name = name_kinds::setter(&l.u.symbol(var).name);
        let setter = l.u.decls_named(module, &name).into_iter().next();
        let def = setter.and_then(|s| body.iter().copied().find(|&d| l.tpd.sym(d) == Some(s)));
        let Some(def) = def else { return unsupported(Span::NONE, "@static variables without a setter") };
        set_setter_body(l, def, source, var);
        moved.push(def);
    }
    let at = l.tpd.span(inits[0].1);
    if jvm {
        let mut fields: Vec<TNodeId> =
            stats.iter().copied().filter(|&s| matches!(l.tpd.tree(s), Tree::ValDef { .. })).collect();
        fields.push(clinit(l, class, source, &inits, Span::NONE));
        fields.extend(moved);
        return Ok(fields);
    }
    let first = offsets_start(l, target)?;
    let at = match first.filter(|f| f.exists() && f.start() < at.start()) {
        Some(f) => Span::at(f.start()),
        None => at,
    };
    moved.push(clinit(l, class, source, &inits, at));
    Ok(moved)
}

/// The span of the first statement of class definition `td` if dotty's `LazyVals` gives the class
/// offset fields, which its `<clinit>` then starts with; refused for such a class with
/// constructor parameters, parents but `Object` or synthetic objects.
fn offsets_start(l: &mut Lower, td: TNodeId) -> Result<Option<Span>> {
    let (Some(class), Some(Template { constr, body, .. })) = (l.tpd.sym(td), l.tpd.class_template(td)) else {
        return Ok(None);
    };
    let stats = l.tpd.items(body).to_vec();
    let lazy = |l: &Lower, s: SymbolId| has(l.u, s, LAZY) || l.u.is_module(s) && !l.u.is_module_class(s);
    let mut own: Vec<SymbolId> = stats.iter().filter_map(|&s| l.tpd.sym(s)).collect();
    own.retain(|&s| lazy(l, s) && !l.u.is_annotated(s, "scala.annotation.threadUnsafe"));
    let bases: Vec<SymbolId> = l.u.linearization(class).into_iter().skip(1).collect();
    let traits: Vec<SymbolId> = bases.iter().copied().filter(|&b| l.u.is_trait(b)).collect();
    let inherited: Vec<SymbolId> =
        traits.into_iter().flat_map(|b| l.u.decls(b).unwrap_or_default()).collect();
    let mixed = inherited.into_iter().any(|s| lazy(l, s));
    if own.is_empty() && !mixed {
        return Ok(None);
    }
    let synthetic = own.iter().any(|&s| l.u.is_module(s) && has(l.u, s, SYNTHETIC));
    let params = match *l.tpd.tree(constr) {
        Tree::DefDef { paramss, .. } => {
            l.tpd.clause_items(paramss).iter().any(|&c| !l.tpd.items(c).is_empty())
        }
        _ => true,
    };
    let d = l.u.defn();
    let plain = bases.iter().all(|b| [d.object, d.matchable, d.any].contains(b));
    if params || !plain || synthetic {
        let span = l.tpd.span(td);
        return unsupported(
            span,
            "@static values of an object whose companion class has lazy values and parameters, parents or synthetic objects",
        );
    }
    Ok(stats.first().map(|&s| l.tpd.span(s)))
}

/// Makes the body of setter definition `def` the store of its parameter into static field `var`
/// of object `source`.
fn set_setter_body(l: &mut Lower, def: TNodeId, source: SymbolId, var: SymbolId) {
    let Tree::DefDef { name, paramss, tpt, .. } = *l.tpd.tree(def) else { unreachable!("a setter") };
    let span = l.tpd.span(def);
    let at = Span::at(span.start());
    let param = l.tpd.clause_items(paramss).first().and_then(|&c| l.tpd.items(c).first().copied());
    let param = param.and_then(|p| l.tpd.sym(p)).expect("a setter's parameter");
    let value = l.ident(param, at);
    let assign = store(l, source, var, value, at);
    l.tpd.get_mut(def).tree = Tree::DefDef { name, paramss, tpt, rhs: Some(assign) };
}

/// `source.var = value` at `span`.
fn store(l: &mut Lower, source: SymbolId, var: SymbolId, value: TNodeId, span: Span) -> TNodeId {
    let module = l.ident(source, span);
    let lhs = l.select(module, var, span);
    let info = l.u.info(var);
    l.tpd.get_mut(lhs).tpe = Some(l.u.widen(info));
    let unit = l.u.class_ref(tasty::defn::UNIT);
    l.tpd.node(Tree::Assign { lhs, rhs: value }, span, Some(unit), None)
}

/// `static def <clinit>(): Unit` of class `class` storing each initial value of `inits` into its
/// field of object `source`, at `span`.
fn clinit(
    l: &mut Lower,
    class: SymbolId,
    source: SymbolId,
    inits: &[(SymbolId, TNodeId)],
    span: Span,
) -> TNodeId {
    let sym = clinit_symbol(l, class);
    let stores: Vec<TNodeId> = inits
        .iter()
        .map(|&(var, rhs)| {
            let span = l.tpd.span(rhs);
            store(l, source, var, rhs, span)
        })
        .collect();
    clinit_def(l, sym, &stores, span)
}

/// Defines the static initializer of class `class`, private on the JVM.
pub fn clinit_symbol(l: &mut Lower, class: SymbolId) -> SymbolId {
    let mut flags = Flags::default().with(STATIC);
    if l.backend.as_jvm() {
        flags = flags.with(PRIVATE);
    }
    let sym = l.u.define(symbol(nme::STATIC_CONSTRUCTOR, Kind::Def, class, flags));
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &[], unit, false, false);
    l.u.set_info(sym, info);
    sym
}

/// Builds the definition of static initializer `sym` running `stats`, at `span`.
pub fn clinit_def(l: &mut Lower, sym: SymbolId, stats: &[TNodeId], span: Span) -> TNodeId {
    let unit = l.u.class_ref(tasty::defn::UNIT);
    let done = l.unit_literal(span);
    let body = l.block(stats, done, span);
    let tpt = l.type_tree(unit, span);
    l.build().def_def(sym, &[&[]], tpt, Some(body), span)
}
