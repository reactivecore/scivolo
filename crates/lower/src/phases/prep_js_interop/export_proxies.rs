// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//! The definitions of exporters, methods calling the member they export (dotty's
//! `genProxyDefDef`, `finalResultTypeToAny`).

use crate::definitions::{symbol, type_ref};
use crate::phases::super_accessors::type_params;
use crate::{Lower, Result};
use syntax::ast::Span;
use tasty::tags::HASDEFAULT;
use tasty::{Flags, Kind, SymbolId, Type, TypeId};
use typer::tpd::TNodeId;

/// Lists whether each parameter of `m`, through all its clauses, has a default.
pub fn default_params(l: &mut Lower, m: SymbolId) -> Vec<bool> {
    let params = l.u.decls(m).unwrap_or_default().into_iter();
    params
        .filter(|&p| l.u.symbol(p).kind == Kind::Param)
        .map(|p| l.u.symbol(p).flags.has(HASDEFAULT))
        .collect()
}

/// Changes the final result type of method type `t` to `any` (dotty's `finalResultTypeToAny`).
pub fn result_to_any(l: &mut Lower, t: TypeId, any: TypeId) -> TypeId {
    match *l.u.ty(t) {
        Type::Method { binder, params, result, implicit, contextual } => {
            let result = result_to_any(l, result, any);
            l.u.intern_type(Type::Method { binder, params, result, implicit, contextual })
        }
        Type::Poly { binder, params, result } => {
            let result = result_to_any(l, result, any);
            l.u.intern_type(Type::Poly { binder, params, result })
        }
        _ => any,
    }
}

/// The class of member `m`.
fn class_of(l: &Lower, m: SymbolId) -> SymbolId {
    l.u.symbol(m).owner.expect("a member's class")
}

/// What an exporter calls.
#[derive(Clone, Copy)]
pub enum ProxyTarget {
    /// A member of `this`.
    Member(SymbolId),
    /// A constructor, with `new`.
    Constructor(SymbolId),
    /// The value of a tree without parameters.
    Value(TNodeId),
}

/// Generates the definition of method `proxy` of `class` at the point of `at` calling `target`
/// with its parameters, clause by clause (dotty's `genProxyDefDef`): a member on `this`, a
/// constructor with `new`; the call at the start of `at` without parameters as dotty's spanless
/// trees; a parameter has a default if the target's has one; of a polymorphic method, with type
/// parameters of its own passed on.
pub fn proxy_def(
    l: &mut Lower,
    (class, target): (SymbolId, ProxyTarget),
    proxy: SymbolId,
    at: Span,
) -> Result<TNodeId> {
    let span = Span::new(at.point(), at.end(), at.point());
    let info = l.u.info(proxy);
    let (tparams, info) = type_params(l, proxy, info);
    let defaults = match target {
        ProxyTarget::Member(m) | ProxyTarget::Constructor(m) => default_params(l, m),
        ProxyTarget::Value(_) => Vec::new(),
    };
    let (mut clauses, mut argss) = (Vec::new(), Vec::new());
    let mut index = 0;
    for (_, params) in l.u.method_clauses(info) {
        let (mut defs, mut args) = (Vec::new(), Vec::new());
        for (pname, ptype) in params {
            let pname = l.u.name(pname).to_owned();
            let flags = match defaults.get(index) {
                Some(true) => Flags::default().with(HASDEFAULT),
                _ => Flags::default(),
            };
            index += 1;
            let p = l.u.define(symbol(&pname, Kind::Param, proxy, flags));
            l.u.set_info(p, ptype);
            defs.push(l.param_def(p, span));
            args.push(l.ident(p, span));
        }
        clauses.push(defs);
        argss.push(args);
    }

    let call_at = match index {
        0 => Span::new(at.start(), at.end(), at.start()),
        _ => span,
    };
    let (mut call, method) = match target {
        ProxyTarget::Member(m) => {
            let this = l.this(class, call_at);
            (l.select(this, m, call_at), m)
        }
        ProxyTarget::Constructor(ctor) => {
            let new = l.new_(class_of(l, ctor), call_at);
            (l.select(new, ctor, call_at), ctor)
        }
        ProxyTarget::Value(t) => {
            let t = l.with_span(t, call_at);
            let tpt = l.type_tree(l.u.result_type(info), span);
            return Ok(l.build().def_def(proxy, &[], tpt, Some(t), span));
        }
    };
    let created = matches!(target, ProxyTarget::Constructor(_)).then(|| type_ref(l.u, class_of(l, method)));
    let mut tpe = l.u.info(method);
    if let Some(poly) = l.u.poly(tpe).filter(|_| !tparams.is_empty()) {
        let (binder, names, result) = (poly.binder, poly.names(), poly.result);
        let targs: Vec<TypeId> = tparams.iter().map(|&t| l.u.intern_type(Type::Sym(None, t))).collect();
        tpe = l.u.subst(result, binder, &names, &targs);
        let trees: Vec<TNodeId> = targs.iter().map(|&t| l.type_tree(t, call_at)).collect();
        call = l.build().type_apply(call, &trees, tpe, call_at);
    }
    for args in &argss {
        if let Type::Method { result, .. } = *l.u.ty(tpe) {
            tpe = result;
        }
        call = l.apply(call, args, created.unwrap_or(tpe), call_at);
    }
    let result = l.u.result_type(info);
    let tpt = l.type_tree(result, span);
    let tdefs: Vec<TNodeId> = tparams.iter().map(|&t| l.type_param_def(t, span)).collect();
    let tclause = Some(tdefs.as_slice()).filter(|t| !t.is_empty());
    let clauses: Vec<&[TNodeId]> = tclause.into_iter().chain(clauses.iter().map(Vec::as_slice)).collect();
    Ok(l.build().def_def(proxy, &clauses, tpt, Some(call), span))
}
