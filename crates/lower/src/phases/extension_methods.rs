// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ExtensionMethods.scala
//   compiler/src/dotty/tools/dotc/transform/FullParameterization.scala
// ExtensionMethods.scala: Copyright 2005-2013 LAMP/EPFL.
//! dotty's `ExtensionMethods` with `FullParameterization`: the body of each method of a value
//! class moves to its extension method `m$extension` in the companion object, `this` becoming
//! the parameter `$this`; the method forwards to it.

use super::drop_inlined::span_before_erasure;
use super::extension_symbols::{extension, has_extension};
use super::retained_bodies::add_bodies;
use super::walk::subtrees;
use crate::definitions::{symbol, type_ref};
use crate::{Lower, Result, unsupported};
use names::{name_kinds, nme};
use syntax::ast::{Span, TName};
use tasty::tags::{PRIVATE, PROTECTED};
use tasty::{Flags, Kind, SymbolId};
use typer::RETAINED_BODY;
use typer::tpd::{Mark, TNodeId, Tree};

/// The definitions of a forwarder and its extension method, and the span of the moved body
/// unless it is a match.
pub type Moved = (TNodeId, TNodeId, Option<Span>);

/// A value class and the name of its self, if it names it.
type Owner = (SymbolId, Option<TName>);

/// Moves the method bodies of the value classes among `classes` to their companions.
pub fn transform(l: &mut Lower, classes: &[TNodeId]) -> Result<Vec<Moved>> {
    let mut moved = Vec::new();
    for &td in classes {
        let class = l.tpd.sym(td).expect("a class definition's symbol");
        if l.u.is_trait(class) || l.u.underlying(class).is_none() {
            continue;
        }
        widen_constructors(l, class);
        let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
        let Tree::Template { body, self_, .. } = *l.tpd.tree(template) else { continue };
        let self_name = self_.and_then(|s| match *l.tpd.tree(s) {
            Tree::ValDef { name, .. } => Some(name),
            _ => None,
        });
        let mut defs = Vec::new();
        for stat in l.tpd.items(body).to_vec() {
            let Some(m) = l.tpd.sym(stat).filter(|_| matches!(l.tpd.tree(stat), Tree::DefDef { .. })) else {
                continue;
            };
            if !has_extension(l, m) {
                continue;
            }
            let Some(ext) = extension(l, m) else {
                return unsupported(l.tpd.span(stat), "methods of value classes without companions");
            };
            let name = l.u.symbol(m).name.clone();
            if let Some(retained) = name.strip_suffix(RETAINED_BODY) {
                l.u.rename(ext, &name_kinds::ext_meth(retained));
            }
            let def = move_body(l, (class, self_name), stat, ext);
            let Tree::DefDef { rhs: Some(rhs), .. } = *l.tpd.tree(def) else { unreachable!("a method") };
            let matched = matches!(l.tpd.tree(rhs), Tree::Match { .. });
            moved.push((stat, def, (!matched).then(|| span_before_erasure(l, rhs))));
            defs.push(def);
        }
        for (retainer, method) in add_bodies(l, template)? {
            let Some(entry) = moved.iter_mut().find(|(f, _, _)| *f == retainer) else { continue };
            *entry = (method, entry.1, Some(l.tpd.span(retainer)));
            if let (Some(m), Some(ext)) = (l.tpd.sym(method), l.tpd.sym(entry.1)) {
                l.extensions.insert(m, ext);
            }
        }
        let Some(module_class) = defs.first().and_then(|&d| l.tpd.sym(d)).and_then(|e| l.u.symbol(e).owner)
        else {
            continue;
        };
        let Some(&companion) = classes.iter().find(|&&c| l.tpd.sym(c) == Some(module_class)) else {
            return unsupported(l.tpd.span(td), "value classes with a companion in another unit");
        };
        append(l, companion, &defs);
    }
    Ok(moved)
}

/// Makes the private and protected constructors of value class `class` public.
fn widen_constructors(l: &mut Lower, class: SymbolId) {
    for c in l.u.decls(class).unwrap_or_default() {
        if l.u.is_constructor(c) {
            let flags = l.u.symbol(c).flags.without(PRIVATE).without(PROTECTED);
            l.u.set_flags(c, flags);
        }
    }
}

/// Gives the call of each forwarder of `moved` the span of its extension method's body, the one
/// `PatternMatcher` left for a match, and its parts that span's start.
pub fn forwarder_spans(l: &mut Lower, moved: &[Moved]) {
    for &(forwarder, ext, original) in moved {
        let (&Tree::DefDef { rhs: Some(call), .. }, &Tree::DefDef { rhs: Some(body), .. }) =
            (l.tpd.tree(forwarder), l.tpd.tree(ext))
        else {
            continue;
        };
        let span = original.unwrap_or(l.tpd.span(body));
        for t in subtrees(l.tpd, call) {
            l.tpd.get_mut(t).span = super::adapt::from_start(span);
        }
        l.tpd.get_mut(call).span =
            if ends_empty(l, forwarder) { super::adapt::from_start(span) } else { span };
    }
}

/// Whether the last value parameter clause of method definition `def` is empty.
fn ends_empty(l: &Lower, def: TNodeId) -> bool {
    let Tree::DefDef { paramss, .. } = *l.tpd.tree(def) else { return false };
    let clauses = l.tpd.clause_items(paramss);
    let is_value = |&&c: &&_| l.tpd.items(c).iter().all(|&p| matches!(l.tpd.tree(p), Tree::ValDef { .. }));
    clauses.iter().rfind(is_value).is_some_and(|&c| l.tpd.items(c).is_empty())
}

/// Appends `defs` to the body of class definition `td`.
fn append(l: &mut Lower, td: TNodeId, defs: &[TNodeId]) {
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return };
    let mut stats = l.tpd.items(body).to_vec();
    stats.extend_from_slice(defs);
    let body = l.tpd.list(&stats);
    l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
}

/// The definition of extension method `ext` of method definition `def` of value class `owner`
/// with `def`'s value parameters and body; `def` gets fresh parameters and forwards to `ext`
/// (`FullParameterization`'s `fullyParameterizedDef`).
fn move_body(l: &mut Lower, owner: Owner, def: TNodeId, ext: SymbolId) -> TNodeId {
    let class = owner.0;
    let m = l.tpd.sym(def).expect("a method definition's symbol");
    let Tree::DefDef { name, paramss, tpt, rhs } = *l.tpd.tree(def) else { unreachable!("a method") };
    let rhs = rhs.expect("a method with a body");
    let this = l.u.define(symbol(nme::SELF, Kind::Param, ext, Flags::default()));
    let class_type = type_ref(l.u, class);
    l.u.set_info(this, class_type);
    let span = l.tpd.span(def);
    l.coords.insert(ext, Span::at(span.point()));
    let this_def = l.param_def(this, Span::at(span.point()));
    let mut ext_clauses = vec![l.tpd.list(&[this_def])];
    let mut kept = Vec::new();
    let mut forwarded = Vec::new();
    for clause in l.tpd.clause_items(paramss).to_vec() {
        let items = l.tpd.items(clause).to_vec();
        if !items.iter().any(|&p| matches!(l.tpd.tree(p), Tree::ValDef { .. })) {
            kept.push(clause);
            continue;
        }
        ext_clauses.push(clause);
        let originals: Vec<SymbolId> = items.iter().filter_map(|&p| l.tpd.sym(p)).collect();
        let fresh: Vec<SymbolId> = originals.into_iter().map(|p| fresh_param(l, p, m)).collect();
        let defs: Vec<TNodeId> =
            fresh.iter().zip(&items).map(|(&p, &i)| l.param_def(p, l.tpd.span(i))).collect();
        kept.push(l.tpd.list(&defs));
        forwarded.push(fresh);
        for p in items {
            l.tpd.get_mut(p).span = Span::at(span.point());
        }
    }
    rewire_body(l, owner, m, ext, this, rhs);
    for &clause in &ext_clauses[1..] {
        for p in l.tpd.items(clause).to_vec().into_iter().filter_map(|p| l.tpd.sym(p)) {
            l.u.set_owner(p, ext);
        }
    }
    let call = forwarder(l, class, ext, &forwarded);
    let kept = l.tpd.clauses(&kept);
    l.tpd.get_mut(def).tree = Tree::DefDef { name, paramss: kept, tpt, rhs: Some(call) };
    let ext_name = l.build().term_name(ext);
    let ext_paramss = l.tpd.clauses(&ext_clauses);
    let ext_tpt = l.type_tree(l.tpd.tpe(tpt), Span::NONE);
    let tree = Tree::DefDef { name: ext_name, paramss: ext_paramss, tpt: ext_tpt, rhs: Some(rhs) };
    let info = l.u.info(ext);
    let body = span_before_erasure(l, rhs);
    let own = !span.is_in_other_source() && !body.is_in_other_source();
    let ext_span = if own { Span::at(span.point()).union(body).to_synthetic() } else { span };
    l.tpd.node(tree, ext_span, Some(info), Some(ext))
}

/// A parameter of method `m` like `p`.
fn fresh_param(l: &mut Lower, p: SymbolId, m: SymbolId) -> SymbolId {
    let s = l.u.symbol(p);
    let (name, flags) = (s.name.clone(), s.flags);
    let fresh = l.u.define(symbol(&name, Kind::Param, m, flags));
    let info = l.u.info(p);
    l.u.set_info(fresh, info);
    fresh
}

/// Makes body `rhs` of method `m` of value class `class`, whose self is named `self_name`, the
/// body of its extension method `ext`: `this`, the self and the members of `class` reached
/// through them as `$this`, the definitions and returns of `m` those of `ext`.
fn rewire_body(
    l: &mut Lower,
    (class, self_name): Owner,
    m: SymbolId,
    ext: SymbolId,
    this: SymbolId,
    rhs: TNodeId,
) {
    for t in subtrees(l.tpd, rhs) {
        let span = l.tpd.span(t);
        let sym = l.tpd.sym(t);
        let rewired = sym.filter(|&s| l.u.symbol(s).owner == Some(class) && has_extension(l, s));
        let this_of_class = sym == Some(class)
            && match *l.tpd.tree(t) {
                Tree::This { .. } => true,
                Tree::Ident { name } => Some(name) == self_name,
                _ => false,
            };
        match (l.tpd.tree(t), rewired) {
            (Tree::This { .. } | Tree::Ident { .. }, _) if this_of_class => {
                let this_ref = l.ident(this, span);
                l.copy_node(t, this_ref);
            }
            (&Tree::Select { qualifier, .. }, Some(method)) => {
                let call = rewired_call(l, method, qualifier);
                l.copy_node(t, call);
            }
            (Tree::Ident { .. }, Some(method)) => {
                let qualifier = l.ident(this, Span::NONE);
                let call = rewired_call(l, method, qualifier);
                l.copy_node(t, call);
            }
            (&Tree::Ident { name }, None) if sym.is_some_and(|s| is_member(l, class, s)) => {
                let qualifier = l.ident(this, span);
                l.tpd.get_mut(t).tree = Tree::Select { qualifier, name };
            }
            (&Tree::Return { from, .. }, _) if l.tpd.sym(from) == Some(m) => {
                let to = l.ident(ext, l.tpd.span(from));
                l.copy_node(from, to);
            }
            _ => {}
        }
        if let Some(s) = sym.filter(|&s| l.u.symbol(s).owner == Some(m) && defines(l, t)) {
            l.u.set_owner(s, ext);
        }
    }
}

/// `ext(qualifier)` for the extension method `ext` of method `m` (`FullParameterization`'s
/// `rewireCall`).
fn rewired_call(l: &mut Lower, m: SymbolId, qualifier: TNodeId) -> TNodeId {
    let ext = extension(l, m).expect("the extension method of a value class method");
    let fun = l.ident(ext, Span::NONE);
    let info = l.u.info(ext);
    let tpe = l.u.result_type(l.u.strip_poly(info));
    let call = l.apply(fun, &[qualifier], tpe, Span::NONE);
    l.positioned(call)
}

/// Whether `s` is a term member of `class`.
fn is_member(l: &Lower, class: SymbolId, s: SymbolId) -> bool {
    l.u.symbol(s).owner == Some(class) && l.u.symbol(s).kind.is_term() && !l.u.is_module(s)
}

/// Whether `t` defines its symbol.
fn defines(l: &Lower, t: TNodeId) -> bool {
    matches!(
        l.tpd.tree(t),
        Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. }
    )
}

/// `C.ext(this)(params...)` for the companion `C` of `class` (`FullParameterization`'s
/// `forwarder`).
fn forwarder(l: &mut Lower, class: SymbolId, ext: SymbolId, params: &[Vec<SymbolId>]) -> TNodeId {
    let module = l.u.companion_module(class).expect("a value class's companion");
    let module_ref = l.ident(module, Span::NONE);
    l.tpd.mark(module_ref, Mark::ImplicitQualifier);
    let mut call = l.select(module_ref, ext, Span::NONE);
    let tpe = l.u.info(ext);
    let mut tpe = l.u.strip_poly(tpe);
    let this = l.this(class, Span::NONE);
    tpe = l.u.result_type(tpe);
    call = l.apply(call, &[this], tpe, Span::NONE);
    for clause in params {
        let args: Vec<TNodeId> = clause.iter().map(|&p| l.ident(p, Span::NONE)).collect();
        tpe = l.u.result_type(tpe);
        call = l.apply(call, &args, tpe, Span::NONE);
    }
    call
}
