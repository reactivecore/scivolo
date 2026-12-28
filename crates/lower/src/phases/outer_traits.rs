// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/transform/ExplicitOuter.scala
//! dotty's `ExplicitOuter` for traits: a trait in a class gets a deferred accessor
//! `O$T$$$outer()` that its references to the enclosing instance call; a class gets, for each
//! trait it mixes in that may use its enclosing instance, an implementation of that trait's
//! accessor returning the prefix of the trait in its type.

use super::explicit_outer::{
    enclosing_instance, outer_accessor, outer_accessor_name, outer_prefix, outer_this, terms,
};
use super::local_free::{enclosing_class, is_term};
use super::local_outer::needs_outer_if_referenced;
use crate::definitions::{symbol, type_ref};
use crate::symbols::is_static;
use crate::{Lower, Result, Unsupported, unsupported};
use syntax::ast::Span;
use tasty::tags::FINAL;
use tasty::{Flags, Kind, SymbolId, Type, TypeId, Universe};
use typer::tpd::{TNodeId, Template, Tree};

/// The class whose instance class or trait `c` can use (dotty's `needsOuterIfReferenced`).
pub fn outer_class(l: &Lower, c: SymbolId) -> Option<SymbolId> {
    if !l.u.is_trait(c) {
        return enclosing_instance(l, c);
    }
    let owner = l.u.symbol(c).owner?;
    if is_term(l, owner) {
        return needs_outer_if_referenced(l, c).then(|| enclosing_class(l, owner));
    }
    let nested = l.u.is_class(owner) && !l.u.is_static_owner(owner) && !is_static(l.u, c);
    (nested && !is_pure_interface(l.u, c)).then_some(owner)
}

/// Whether trait `t` has only abstract members and types (dotty's `PureInterface` of
/// `TreeInfo.bodyKind`).
pub fn is_pure_interface(u: &Universe, t: SymbolId) -> bool {
    let concrete = |s: SymbolId| match u.symbol(s).tree.is_some() {
        _ if u.symbol(s).name.starts_with(names::nme::LOCAL_DUMMY_PREFIX) => false,
        true => u.body(s).is_some(),
        false => !u.is_deferred(s),
    };
    u.no_inits(t)
        && u.symbol(t).decls.iter().all(|&d| match u.symbol(d).kind {
            Kind::Class => false,
            k if k.is_term() => u.is_constructor(d) || !concrete(d),
            _ => true,
        })
}

/// Adds to class definition `td` of `class`, not a trait, the implementations of the outer
/// accessors of the traits it mixes in that may need one, in the order of `mixins`, each at the
/// point of its trait among `classes`; whether there are any.
pub fn implement(l: &mut Lower, td: TNodeId, class: SymbolId, classes: &[TNodeId]) -> Result<bool> {
    if l.u.is_trait(class) {
        return Ok(false);
    }
    let linearization = l.u.linearization(class);
    let mixins: Vec<SymbolId> = linearization[1..].iter().copied().take_while(|&b| l.u.is_trait(b)).collect();
    let mut defs = Vec::new();
    for m in mixins.into_iter().rev() {
        let Some(outer) = outer_class(l, m) else { continue };
        super::explicit_outer::outer_accessor_from_elsewhere(l, m, classes);
        let span = Span::NONE;
        let prefix = prefix(l, class, m, outer);
        let rhs = path(l, class, prefix, span).map_err(|e| Unsupported { at: l.tpd.span(td), ..e })?;
        let result = result_type(l, class, outer, prefix);
        let name = outer_accessor_name(l, m);
        let sym = l.u.define(symbol(&name, Kind::Def, class, Flags::default().with(FINAL)));
        l.unexpanded.insert(sym, names::nme::OUTER.to_owned());
        let info = method_type(l, result);
        l.u.set_info(sym, info);
        if let Some(&t) = classes.iter().find(|&&t| l.tpd.sym(t) == Some(m)) {
            l.coords.insert(sym, Span::at(l.tpd.span(t).point()));
        }
        let tpt = l.type_tree(result, span);
        defs.push(l.method_def(sym, &[], tpt, rhs, span));
    }
    append(l, td, &defs);
    if !defs.is_empty() {
        let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
        l.recopy(template);
    }
    Ok(!defs.is_empty())
}

/// Whether a parent of `class` may use its enclosing instance.
pub fn has_inner_parent(l: &mut Lower, class: SymbolId) -> bool {
    let parents: Vec<SymbolId> = l.u.parents(class).into_iter().filter_map(|p| l.u.class_symbol(p)).collect();
    parents.into_iter().any(|p| outer_class(l, p).is_some())
}

/// Gives trait definition `td` of `trait_` its deferred outer accessor and makes its references
/// to enclosing instances call it.
pub fn add_outer(l: &mut Lower, td: TNodeId, trait_: SymbolId) {
    let accessor = outer_accessor(l, trait_);
    let Template { body, parents, .. } = l.tpd.class_template(td).expect("a trait definition");
    let stats = l.tpd.items(body).iter().chain(l.tpd.items(parents)).copied();
    let stats: Vec<TNodeId> = stats.filter(|&s| !matches!(l.tpd.tree(s), Tree::TypeDef { .. })).collect();
    for stat in stats {
        let all = terms(l, stat, false);
        for &t in &all {
            let t = outer_prefix(l, t, trait_).unwrap_or(t);
            let Some(chain) = outer_this(l, t, trait_) else { continue };
            let span = l.after_siblings_among(&all, t).unwrap_or(l.tpd.span(t));
            let mut read = l.this(trait_, span);
            let mut from = trait_;
            for c in chain {
                let accessor = outer_accessor(l, from);
                let fun = l.select(read, accessor, span);
                let tpe = type_ref(l.u, c);
                read = l.apply(fun, &[], tpe, span);
                from = c;
            }
            l.copy_node(t, read);
        }
    }
    let span = end_span(l, td);
    let info = l.u.info(accessor);
    let result = l.u.result_type(info);
    let tpt = l.type_tree(result, span);
    let def = l.build().def_def(accessor, &[&[]], tpt, None, span);
    append(l, td, &[def]);
}

/// The point after the parents and statements of class definition `td`, where dotty's copied
/// template places the members it adds.
fn end_span(l: &Lower, td: TNodeId) -> Span {
    Span::at(l.template_end(td).unwrap_or(0).max(l.tpd.span(td).point()))
}

/// Appends `defs` to the body of class definition `td`.
pub fn append(l: &mut Lower, td: TNodeId, defs: &[TNodeId]) {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return };
    let stats: Vec<TNodeId> = l.tpd.items(body).iter().chain(defs).copied().collect();
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
}

/// The prefix of trait `m` in the type of `this` of `class`, `this` of the class enclosing `m`
/// for none (dotty's `outerPrefix`).
fn prefix(l: &mut Lower, class: SymbolId, m: SymbolId, outer: SymbolId) -> TypeId {
    let this = type_ref(l.u, class);
    let this = l.u.intern_type(Type::This(this));
    let base = l.u.base_type(this, m).map(|b| l.u.applied(b).map_or(b, |(t, _)| t));
    match base.map(|b| *l.u.ty(b)) {
        Some(Type::Sym(Some(pre), _) | Type::TypeRef(pre, _)) => pre,
        _ => {
            let outer = type_ref(l.u, outer);
            l.u.intern_type(Type::This(outer))
        }
    }
}

/// The result type of the implementation in `class` of an accessor of an instance of `outer`: the
/// base type `outer` of the class enclosing `class` if that derives from it, else the prefix's.
fn result_type(l: &mut Lower, class: SymbolId, outer: SymbolId, prefix: TypeId) -> TypeId {
    let mut enclosing = l.u.symbol(class).owner;
    while let Some(e) = enclosing.filter(|&e| l.u.symbol(e).kind.is_term()) {
        enclosing = l.u.symbol(e).owner;
    }
    match enclosing.filter(|&e| l.u.is_class(e)) {
        Some(e) if l.u.derives_from(e, outer) => {
            let this = l.u.this_type(e);
            l.u.base_type(this, outer).unwrap_or_else(|| type_ref(l.u, outer))
        }
        _ => l.u.widen(prefix),
    }
}

fn method_type(l: &mut Lower, result: TypeId) -> TypeId {
    let binder = l.u.fresh_binder();
    l.u.intern_method(binder, &[], result, false, false)
}

/// Stable prefix `p` as a tree in `class`: `this` of a class, a static object or one seen from
/// outside it through its value (dotty's `fixThis`), values selected on such paths, also by name.
fn path(l: &mut Lower, class: SymbolId, p: TypeId, span: Span) -> Result<TNodeId> {
    let by_name = match *l.u.ty(p) {
        Type::TermRef(q, n) => l.u.resolve(q, n, false).map(|s| (q, s)),
        _ => None,
    };
    if let Some((q, s)) = by_name {
        let resolved = l.u.intern_type(Type::Sym(Some(q), s));
        return path(l, class, resolved, span);
    }
    match *l.u.ty(p) {
        Type::Annotated(p, _) => path(l, class, p, span),
        Type::This(c) => {
            let c = l.u.class_symbol(c).expect("a class's this");
            let module = l.u.is_module_class(c).then(|| l.u.source_module(c)).flatten();
            match module {
                Some(m) if is_static(l.u, m) && c != class => Ok(l.ident(m, span)),
                Some(_) if !super::local_free::within(l, class, c) => {
                    unsupported(span, "outer prefixes of mixed-in traits other than paths")
                }
                _ => Ok(l.this(c, span)),
            }
        }
        Type::Sym(q, s) if l.u.symbol(s).kind.is_term() => {
            let static_module = l.u.is_module(s) && is_static(l.u, s);
            if let Some(call) = super::local_lazy::object_call(l, s, span) {
                return Ok(call);
            }
            let Some(q) = q.filter(|&q| !static_module && l.u.package_of(q).is_none()) else {
                return Ok(l.ident(s, span));
            };
            let qualifier = path(l, class, q, span)?;
            Ok(l.select(qualifier, s, span))
        }
        _ => unsupported(span, "outer prefixes of mixed-in traits other than paths"),
    }
}
