// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Bridges.scala
//! dotty's `Bridges`: a class, not a trait, gets a bridge for each overriding pair of its
//! members whose erasures differ, of the overridden member's type, calling the overriding one
//! with its arguments cast where their erasures differ, put before the lifted functions.

use super::adapt::adapt;
use super::mixin::{is_jdk, with_java_param_names};
use super::overriding_pairs::{is_deferred, overriding_pairs};
use super::param_forwarding::is_accessible;
use super::varargs_forwarders::forwarded;
use crate::symbols::same_erasure;
use crate::{Lower, Result};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::tags::{CASEaccessor, FIELDaccessor, LAZY, OBJECT, PARAMsetter};
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree};

pub fn transform(l: &mut Lower, td: TNodeId, deferred: &FxHashSet<SymbolId>) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    if l.u.is_trait(class) {
        return Ok(());
    }
    let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { unreachable!("a class definition") };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { return Ok(()) };
    let mut stats = l.tpd.items(body).to_vec();
    let mut made: Vec<(SymbolId, Vec<Erased>, Erased)> = Vec::new();
    let (mut removed, mut bridges, mut lifted) = (Vec::new(), Vec::new(), Vec::new());
    for (member, other) in overriding_pairs(l, class, deferred) {
        if is_deferred(l, deferred, member) {
            continue;
        }
        if !differ(l, member, other) || forwarded(l, member, other) {
            continue;
        }
        if l.u.is_java_defined(member) && !is_accessible(l, member, class) {
            continue;
        }
        let (params, result) = l.u.erased_method(other);
        let key = (member, params, result);
        if made.contains(&key) {
            continue;
        }
        made.push(key);
        if l.u.symbol(other).owner == Some(class) {
            removed.push(other);
        }
        let positioned = |l: &Lower, s| l.tpd.span(s).exists() && !l.varargs_forwarders.contains(&member);
        let module_class = l.u.is_module(member).then(|| l.u.module_class(member)).flatten();
        let defines = |l: &Lower, s| {
            l.tpd.sym(s) == Some(member) || module_class.is_some() && l.tpd.sym(s) == module_class
        };
        let own = stats.iter().copied().find(|&s| defines(l, s) && positioned(l, s));
        let coord = l.coords.get(&member).copied().filter(|c| c.exists());
        let point = |l: &Lower, s| match module_class.is_some() && l.tpd.sym(s) == module_class {
            true => l.tpd.span(s).start(),
            false => l.tpd.span(s).point(),
        };
        let at = coord.unwrap_or_else(|| Span::at(point(l, own.unwrap_or(td))));
        let depth = |l: &Lower, s| l.context_results.get(&s).map_or(0, |&(_, d)| d);
        match depth(l, member) != depth(l, other) {
            true => {
                let (def, closures) = super::context_bridges::bridge(l, class, member, other, at)?;
                bridges.push(def);
                lifted.extend(closures);
            }
            false => bridges.push(bridge(l, class, member, other, at)?),
        }
    }
    let lifted_at = stats.iter().position(|&s| l.tpd.sym(s).is_some_and(|m| l.is_lifted(m)));
    let at = lifted_at.unwrap_or(stats.len());
    stats.splice(at..at, bridges);
    stats.extend(lifted);
    if !made.is_empty() {
        stats.retain(|&s| l.tpd.sym(s).is_none_or(|s| !removed.contains(&s)));
        let body = l.tpd.list(&stats);
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    }
    Ok(())
}

/// Whether `member` overriding `other` needs a bridge: their run-time names or erasures differ.
pub fn differ(l: &mut Lower, member: SymbolId, other: SymbolId) -> bool {
    fn target(s: &tasty::Symbol) -> &str {
        s.target.as_deref().unwrap_or(&s.name)
    }
    target(l.u.symbol(member)) != target(l.u.symbol(other)) || !same_erasure(l.u, member, other)
}

/// `def m(params): R = this.m(params)` with the type of `other` that `m` overrides.
fn bridge(l: &mut Lower, class: SymbolId, m: SymbolId, other: SymbolId, span: Span) -> Result<TNodeId> {
    let mut info = l.u.info(other);
    if l.u.symbol(other).owner.is_some_and(|o| is_jdk(l, o)) {
        info = with_java_param_names(l, info);
    }
    let m_info = l.u.info(m);
    let m_result = l.u.result_type(m_info);
    let mut flags = l.u.symbol(m).flags;
    for tag in [FIELDaccessor, PARAMsetter, CASEaccessor, LAZY, OBJECT] {
        flags = flags.without(tag);
    }
    let (params, other_params) = (l.u.erased_method(m).0, l.u.erased_method(other).0);
    let value_params = l.u.erased_method_value(m).0;
    let other_result = l.u.erased_method_value(other).1;
    let language = l.u.erasure_language(other);
    let previous = l.erasure.owner.replace(m);
    let outer = l.u.set_erasure_language(language);
    let made = l.method_like(class, other, flags, info, span, |l, args, _| {
        let args: Vec<TNodeId> = args
            .iter()
            .zip(params.iter().zip(&other_params).zip(&value_params))
            .map(|(&a, ((p, o), v))| if p == o { a } else { adapt(l, a, v) })
            .collect();
        l.u.set_erasure_language(outer);
        let this = l.this(class, span);
        let fun = l.select(this, m, span);
        let call = match l.u.is_module(m) && l.u.is_static_module(class) {
            true => fun,
            false => l.apply(fun, &args, m_result, span),
        };
        adapt(l, call, &other_result)
    });
    l.u.set_erasure_language(outer);
    l.erasure.owner = previous;
    let (sym, def) = made?;
    if language != tasty::SourceLanguage::Scala3 {
        l.u.set_bridge_language(sym, language);
    }
    for t in super::walk::subtrees(l.tpd, def) {
        let local = l
            .tpd
            .sym(t)
            .filter(|&s| matches!(l.tpd.tree(t), Tree::ValDef { .. }) && l.u.symbol(s).owner == Some(m));
        if let Some(s) = local {
            l.u.set_owner(s, sym);
        }
    }
    l.bridges.insert(sym);
    if l.varargs_forwarders.contains(&m) {
        l.varargs_forwarders.insert(sym);
    }
    Ok(def)
}
