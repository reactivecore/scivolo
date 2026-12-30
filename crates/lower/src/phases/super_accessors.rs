// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SuperAccessors.scala
//! dotty's `SuperAccessors`: `C.super[M].m` in a trait `C` without `M`, in a class nested in `C`
//! or in a method of value class `C` with an extension method, becomes `C.this.acc` of a super
//! accessor `C` declares, as does `C.this.m` of a protected `m` whose protected accessor trait `C`
//! would host. A trait's accessors have no body and the classes mixing the trait in implement them
//! (`resolve_super.rs`); a class's call `m` (`transformSuperSelect`, `superAccessorCall`).

use super::extension_symbols::has_extension;
use super::first_transform::reference_to_literal;
use super::mixin::{has_body, java_named};
use super::protected_accessors::super_accessor_needed;
use super::walk;
use crate::definitions::symbol;
use crate::symbols::has;
use crate::{Lower, Result, unsupported};
use names::name_kinds;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::tags::{ABSTRACT, ARTIFACT, INLINE, OVERRIDE};
use tasty::{Flags, Kind, SymbolId, Type, TypeId};
use typer::constant_paths::is_constant_path;
use typer::tpd::{TNodeId, Tree};

/// A super selection: its tree, the class whose `super` it selects on, the mixin's name if
/// given, the member it selects, whether it is in a method with an extension method.
struct SuperSelect {
    sel: TNodeId,
    clazz: SymbolId,
    mix: String,
    member: SymbolId,
    in_extension: bool,
}

pub fn transform(l: &mut Lower, classes: &[TNodeId]) -> Result<()> {
    let mut defs: FxHashMap<SymbolId, Vec<TNodeId>> = FxHashMap::default();
    let points: FxHashMap<SymbolId, Span> = classes
        .iter()
        .map(|&td| (l.tpd.sym(td).expect("a class definition's symbol"), Span::at(l.tpd.span(td).point())))
        .collect();
    let selects: Vec<(SymbolId, Vec<SuperSelect>)> = classes
        .iter()
        .map(|&td| Ok((l.tpd.sym(td).expect("a class definition's symbol"), super_selects(l, td)?)))
        .collect::<Result<_>>()?;
    for (current, ss) in &selects {
        for s in ss {
            let span = l.tpd.span(s.sel);
            if is_constant_path(l.tpd, l.u, s.sel) {
                reference_to_literal(l, s.sel);
                continue;
            }
            if matches!(l.u.symbol(s.member).kind, Kind::Val | Kind::Param) {
                return unsupported(span, "super calls of values");
            }
            let abstract_override = s.mix.is_empty() && is_abstract_override(l, s.clazz, s.member);
            if !has_body(l, s.member) && !abstract_override {
                return unsupported(span, "super calls of abstract members");
            }
            if s.clazz == *current && !s.in_extension && !(s.mix.is_empty() && l.u.is_trait(s.clazz)) {
                continue;
            }
            let point = match l.u.is_trait(s.clazz) {
                true => Span::at(span.point()),
                false => points.get(&s.clazz).copied().unwrap_or(Span::NONE),
            };
            let acc = accessor(l, s, point, defs.entry(s.clazz).or_default())?;
            let this = l.this(s.clazz, Span::NONE);
            let sel = l.select(this, acc, Span::NONE);
            l.with_span(sel, span);
            let (tree, tpe) = (l.tpd.tree(sel).clone(), l.tpd.get(sel).tpe);
            let node = l.tpd.get_mut(s.sel);
            (node.tree, node.tpe, node.span, node.sym) = (tree, tpe, span, Some(acc));
        }
    }
    for &td in classes {
        let class = l.tpd.sym(td).expect("a class definition's symbol");
        if let Some(accessors) = defs.remove(&class) {
            add_after_params(l, td, accessors);
        }
    }
    Ok(())
}

/// The term selections on `super` in class definition `td`, outside its nested classes, and those
/// on `this` of protected members whose accessor a trait would host, in the order dotty's
/// `PostTyper` visits them.
fn super_selects(l: &mut Lower, td: TNodeId) -> Result<Vec<SuperSelect>> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let order = post_typer_order(l, td);
    let mut in_extension = FxHashSet::default();
    for &t in &order {
        let Some(m) = l.tpd.sym(t).filter(|_| matches!(l.tpd.tree(t), Tree::DefDef { .. })) else { continue };
        if has_extension(l, m) {
            in_extension.extend(walk::subtrees(l.tpd, t));
        }
    }
    let mut out = Vec::new();
    for t in order {
        let Tree::Select { qualifier, name } = *l.tpd.tree(t) else { continue };
        let (Some(clazz), Some(member)) = (l.tpd.sym(qualifier), l.tpd.sym(t)) else { continue };
        if name.is_type || has(l.u, member, INLINE) {
            continue;
        }
        let mix = match *l.tpd.tree(qualifier) {
            Tree::Super { mix, .. } => match *l.tpd.tree(mix) {
                Tree::Ident { name: mix } => l.names.text(mix.name).to_owned(),
                _ => continue,
            },
            Tree::This { .. } => match super_accessor_needed(l, member, class, l.tpd.span(t))? {
                true => String::new(),
                false => continue,
            },
            _ => continue,
        };
        out.push(SuperSelect { sel: t, clazz, mix, member, in_extension: in_extension.contains(&t) });
    }
    Ok(out)
}

/// The trees of class definition `td` but type trees and nested classes, in pre-order, the
/// arguments of an application before its function.
fn post_typer_order(l: &Lower, td: TNodeId) -> Vec<TNodeId> {
    let mut out = Vec::new();
    let mut todo = vec![td];
    while let Some(t) = todo.pop() {
        out.push(t);
        match *l.tpd.tree(t) {
            Tree::SingletonTypeTree { .. } | Tree::AppliedTypeTree { .. } | Tree::TypeTree { .. } => {}
            Tree::TypeDef { .. } if t != td => {}
            Tree::Apply { fun, args } => {
                todo.push(fun);
                todo.extend(l.tpd.items(args).iter().rev());
            }
            _ => todo.extend(walk::children(l.tpd, t).into_iter().rev()),
        }
    }
    out
}

/// Whether `clazz` declares a member of the name of `sym` that is `abstract override`.
fn is_abstract_override(l: &mut Lower, clazz: SymbolId, sym: SymbolId) -> bool {
    let name = l.u.symbol(sym).name.clone();
    let decls = l.u.decls_named(clazz, &name);
    decls.into_iter().any(|m| has(l.u, m, ABSTRACT) && has(l.u, m, OVERRIDE))
}

/// Puts `stats` into the body of class definition `td` after its leading synthetic methods (the
/// typer's `hashCode` and `equals` of a value class), then its type members and parameter
/// accessors.
fn add_after_params(l: &mut Lower, td: TNodeId, stats: Vec<TNodeId>) {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return };
    let old = l.tpd.items(body).to_vec();
    let synthetic = old.iter().take_while(|&&s| is_synthetic_method(l, s)).count();
    let params = synthetic + old[synthetic..].iter().take_while(|&&s| is_param(l, s)).count();
    let mut out = old[..params].to_vec();
    out.extend(stats);
    out.extend_from_slice(&old[params..]);
    let body = l.tpd.list(&out);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
}

/// Whether class statement `s` defines a synthetic method.
fn is_synthetic_method(l: &Lower, s: TNodeId) -> bool {
    let synthetic = l.tpd.sym(s).is_some_and(|m| has(l.u, m, tasty::tags::SYNTHETIC));
    matches!(l.tpd.tree(s), Tree::DefDef { .. }) && synthetic
}

/// Whether class statement `s` is a type member or a parameter accessor.
fn is_param(l: &Lower, s: TNodeId) -> bool {
    match l.tpd.tree(s) {
        Tree::TypeDef { rhs, .. } => !matches!(l.tpd.tree(*rhs), Tree::Template { .. }),
        Tree::ValDef { .. } | Tree::DefDef { .. } => {
            l.tpd.sym(s).is_some_and(|p| has(l.u, p, tasty::tags::PARAMsetter))
        }
        _ => false,
    }
}

/// The super accessor of `s.clazz` for `s`: the one already there, else a new one whose
/// definition joins `defs`, at `span`.
fn accessor(l: &mut Lower, s: &SuperSelect, span: Span, defs: &mut Vec<TNodeId>) -> Result<SymbolId> {
    let trait_ = l.u.is_trait(s.clazz);
    let accessor_name = |l: &Lower, original: &str| {
        let unexpanded = name_kinds::super_accessor(original, &s.mix);
        match trait_ {
            true => name_kinds::expanded(&l.u.expanded_prefix(s.clazz), &unexpanded),
            false => unexpanded,
        }
    };
    let name = accessor_name(l, &l.u.symbol(s.member).name);
    let target = l.u.symbol(s.member).target.clone().map(|t| accessor_name(l, &t));
    let declared = l.u.decls_named(s.clazz, &name);
    if let Some(acc) =
        declared.into_iter().find(|a| l.super_accessors.get(a).is_some_and(|&(m, _)| m == s.member))
    {
        return Ok(acc);
    }
    let info = l.u.widen(l.tpd.tpe(s.sel));
    let info = java_named(l, s.member, info);
    let info = typer::pickle::bind_super_type_params(l.u, s.member, info);
    let acc = l.u.define(symbol(&name, Kind::Def, s.clazz, Flags::default().with(ARTIFACT)));
    l.u.set_info(acc, info);
    if let Some(target) = target {
        l.u.set_target(acc, &target);
    }
    l.super_accessors.insert(acc, (s.member, !s.mix.is_empty()));
    let def = match trait_ {
        true => {
            l.u.set_deferred(acc, true);
            deferred_def(l, acc, info, span)
        }
        false => {
            let (clazz, member) = (s.clazz, s.member);
            let owner = l.u.symbol(member).owner.expect("a member's owner");
            l.forwarding_def(acc, span, |l, args, result| {
                let sup = l.super_mix(clazz, owner, span);
                let fun = l.select(sup, member, span);
                l.apply(fun, args, result, span)
            })
        }
    };
    defs.push(def);
    Ok(acc)
}

/// The definition without a body of method `acc` of type `info`.
fn deferred_def(l: &mut Lower, acc: SymbolId, info: TypeId, span: Span) -> TNodeId {
    let (tparams, mono) = type_params(l, acc, info);
    let tdefs: Vec<TNodeId> = tparams.iter().map(|&t| l.type_param_def(t, span)).collect();
    let (mut clauses, mut result) = (Vec::new(), mono);
    while let Some(m) = l.u.method(result) {
        let (params, next) = (m.params.to_vec(), m.result);
        let mut defs = Vec::new();
        for (pname, ptype) in params {
            let pname = l.u.name(pname).to_owned();
            let p = l.u.define(symbol(&pname, Kind::Param, acc, Flags::default()));
            l.u.set_info(p, ptype);
            defs.push(l.param_def(p, span));
        }
        clauses.push(defs);
        result = next;
    }
    let tpt = l.type_tree(result, span);
    let mut paramss: Vec<&[TNodeId]> = if tdefs.is_empty() { vec![] } else { vec![&tdefs] };
    paramss.extend(clauses.iter().map(Vec::as_slice));
    l.build().def_def(acc, &paramss, tpt, None, span)
}

/// New type parameters of method `acc` for those of its type `info`, and the result of `info`
/// referring to them.
pub fn type_params(l: &mut Lower, acc: SymbolId, info: TypeId) -> (Vec<SymbolId>, TypeId) {
    let Some((binder, names, bounds, result)) =
        l.u.poly(info).map(|p| (p.binder, p.names(), p.param_types(), p.result))
    else {
        return (Vec::new(), info);
    };
    let tparams: Vec<SymbolId> = names
        .iter()
        .map(|&n| {
            let n = l.u.name(n).to_owned();
            l.u.define(symbol(&n, Kind::TypeParam, acc, Flags::default()))
        })
        .collect();
    let args: Vec<TypeId> = tparams.iter().map(|&t| l.u.intern_type(Type::Sym(None, t))).collect();
    for (&t, bounds) in tparams.iter().zip(bounds) {
        let bounds = l.u.subst(bounds, binder, &names, &args);
        l.u.set_info(t, bounds);
    }
    (tparams, l.u.subst(result, binder, &names, &args))
}
