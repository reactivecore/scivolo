// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/transform/ExpandSAMs.scala
//! Closures of single abstract method types that are not functional interfaces as anonymous
//! classes whose method calls the closure's, or a wrapper casting its array arguments (dotty's
//! `ExpandSAMs.transformBlock`, `tpd.AnonClass`).

use super::anon_class::{class_symbol, def, instance, param};
use super::sam::abstract_methods;
use crate::definitions::{symbol, type_ref};
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use tasty::tags::{FINAL, SYNTHETIC};
use tasty::{Erased, Flags, Kind, NameId, SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Makes lambda block `block`, of method definition `fn_def` of `anon`, implementing class type
/// `sam`, `{ fn_def; { final class $anon extends sam { type T = A; final def m(ps) = anon(ps) };
/// new $anon() } }`, a type member for each type alias refinement of `sam`.
pub fn to_anon_class(
    l: &mut Lower,
    block: TNodeId,
    fn_def: TNodeId,
    anon: SymbolId,
    sam: TypeId,
) -> Result<()> {
    let span = coord(l, fn_def, anon);
    let (sam, aliases) = strip_aliases(l, sam);
    let class = l.u.class_symbol(sam).expect("a single abstract method class");
    let methods = abstract_methods(l, class);
    let Some(&method) = methods.first() else {
        return unsupported(span, "single abstract method classes without an abstract method");
    };
    if methods.iter().any(|&m| l.u.symbol(m).name != l.u.symbol(method).name) {
        return unsupported(span, "single abstract method types whose expansion needs bridges");
    }
    let mut parents = vec![sam];
    if l.u.is_trait(class) {
        let (object, any) = (l.u.defn().object, l.u.defn().any);
        let bases = l.u.linearization(class);
        let sup = bases[1..].iter().copied().find(|&b| !l.u.is_trait(b)).filter(|&b| b != any);
        let sup = sup.unwrap_or(object);
        let head = l.u.base_type(sam, sup).unwrap_or_else(|| type_ref(l.u, sup));
        parents.insert(0, head);
    }
    let first = l.u.class_symbol(parents[0]).expect("a parent class");
    let Some(ctor) = no_arg_constructor(l, first) else {
        return unsupported(span, "single abstract method classes without a constructor of no arguments");
    };
    let owner = l.u.symbol(anon).owner.expect("a closure's owner");
    let cls = class_symbol(l, owner, parents);
    for (name, info) in aliases {
        let name = l.u.name(name).to_owned();
        let member = l.u.define(symbol(&name, Kind::Type, cls, Flags::default().with(SYNTHETIC)));
        l.u.set_info(member, info);
    }
    let Tree::Block { stats, .. } = *l.tpd.tree(block) else { unreachable!("a lambda's block") };
    let sam_info = l.u.member_info(sam, method);
    let (stats, target) = match array_wrapper(l, anon, sam_info, span) {
        Some((wrapper, def)) => {
            let items = [l.tpd.items(stats), &[def]].concat();
            (l.tpd.list(&items), wrapper)
        }
        None => (stats, anon),
    };
    let forwarder = forwarder(l, cls, method, target, span)?;
    let new = instance(l, cls, ctor, &[forwarder], span);
    if l.backend == crate::Backend::Js
        && let Tree::Block { stats, .. } = *l.tpd.tree(new)
        && let Some(&td) = l.tpd.items(stats).first()
    {
        l.tpd.get_mut(td).span = l.tpd.span(fn_def);
    }
    l.tpd.get_mut(block).tree = Tree::Block { stats, expr: new };
    Ok(())
}

/// Makes, where a parameter of abstract method type `sam_info` erases to an array but closure
/// method `anon`'s does not, a method of `sam_info` beside `anon` calling it with its arguments
/// cast, and its definition at `span` (dotty's `ExpandSAMs.transformBlock`, `needsArrayAdaptation`).
fn array_wrapper(l: &mut Lower, anon: SymbolId, sam_info: TypeId, span: Span) -> Option<(SymbolId, TNodeId)> {
    let anon_info = l.u.info(anon);
    let (sam_params, result) = l.u.method(sam_info).map(|m| (m.params.to_vec(), m.result))?;
    let impl_params = l.u.method(anon_info)?.params.to_vec();
    let mut adapted = sam_params.iter().zip(&impl_params);
    let array = |l: &mut Lower, t| matches!(l.u.erase_value(t), Erased::Array(_));
    if !adapted.any(|(&(_, s), &(_, i))| array(l, s) && !array(l, i)) {
        return None;
    }
    let name = l.u.symbol(anon).name.clone();
    let owner = l.u.symbol(anon).owner.expect("a closure's owner");
    let wrapper = l.u.define(symbol(&name, Kind::Def, owner, Flags::default().with(SYNTHETIC)));
    l.u.set_info(wrapper, sam_info);
    let params: Vec<SymbolId> = sam_params
        .iter()
        .map(|&(n, t)| {
            let n = l.u.name(n).to_owned();
            param(l, wrapper, &n, t)
        })
        .collect();
    let args: Vec<TNodeId> = params
        .iter()
        .zip(&impl_params)
        .map(|(&p, &(_, to))| {
            let arg = l.ident(p, span);
            if l.u.info(p) == to { arg } else { cast(l, arg, to) }
        })
        .collect();
    let fun = l.ident(anon, span);
    let anon_result = l.u.method(anon_info).expect("a closure's method type").result;
    let call = l.apply(fun, &args, anon_result, span);
    let d = def(l, wrapper, (&[], &params), (result, call), span);
    Some((wrapper, l.with_span(d, span)))
}

/// `t.asInstanceOf[tpe]`.
fn cast(l: &mut Lower, t: TNodeId, tpe: TypeId) -> TNodeId {
    let fun = l.select(t, l.defs.as_instance_of, Span::NONE);
    let fun = l.positioned(fun);
    let tpt = l.type_tree(tpe, Span::NONE);
    let args = l.tpd.list(&[tpt]);
    let cast = l.tpd.node(Tree::TypeApply { fun, args }, Span::NONE, Some(tpe), Some(l.defs.as_instance_of));
    l.positioned(cast)
}

/// `t` without its outer type alias refinements, and these by name, innermost first (dotty's
/// `collectAndStripRefinements`).
fn strip_aliases(l: &mut Lower, mut t: TypeId) -> (TypeId, Vec<(NameId, TypeId)>) {
    let mut aliases = Vec::new();
    while let Type::Refined(parent, name, info) = *l.u.ty(t) {
        if l.u.type_alias(info).is_none() {
            break;
        }
        aliases.insert(0, (name, info));
        t = parent;
    }
    (t, aliases)
}

/// The position of closure method `anon` defined by `fn_def`, as dotty's symbol of it has: the
/// point of the definition, its end if the method takes no parameters.
fn coord(l: &mut Lower, fn_def: TNodeId, anon: SymbolId) -> Span {
    let span = l.tpd.span(fn_def);
    let info = l.u.info(anon);
    match l.u.method(info) {
        Some(m) if m.params.is_empty() => Span::at(span.end()),
        _ => Span::at(span.point()),
    }
}

/// The final method of class `cls` named as `method` calling `anon` with its parameters, at `span`.
fn forwarder(l: &mut Lower, cls: SymbolId, method: SymbolId, anon: SymbolId, span: Span) -> Result<TNodeId> {
    let name = l.u.symbol(method).name.clone();
    let fwd = l.u.define(symbol(&name, Kind::Def, cls, Flags::default().with(SYNTHETIC).with(FINAL)));
    let info = l.u.info(anon);
    l.u.set_info(fwd, info);
    let Some((params, result)) = l.u.method(info).map(|m| (m.params.to_vec(), m.result)) else {
        return unsupported(span, "polymorphic single abstract methods");
    };
    let params: Vec<SymbolId> = params
        .iter()
        .map(|&(n, t)| {
            let n = l.u.name(n).to_owned();
            param(l, fwd, &n, t)
        })
        .collect();
    let fun = l.ident(anon, span);
    let args: Vec<TNodeId> = params.iter().map(|&p| l.ident(p, span)).collect();
    let call = l.apply(fun, &args, result, span);
    let d = def(l, fwd, (&[], &params), (result, call), span);
    Ok(l.with_span(d, span))
}

/// The constructor of class `c` taking no arguments, or only repeated ones.
fn no_arg_constructor(l: &mut Lower, c: SymbolId) -> Option<SymbolId> {
    l.u.decls_named(c, nme::CONSTRUCTOR).into_iter().find(|&ctor| {
        let info = l.u.info(ctor);
        let info = l.u.strip_poly(info);
        let Some((params, result)) = l.u.method(info).map(|m| (m.params.to_vec(), m.result)) else {
            return false;
        };
        let no_args = match params[..] {
            [] => true,
            [(_, p)] => l.u.repeated_elem(p).is_some(),
            _ => false,
        };
        no_args && l.u.method(result).is_none()
    })
}
