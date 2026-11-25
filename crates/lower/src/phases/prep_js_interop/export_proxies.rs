// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSExports.scala
//! The definitions of exporters, methods calling the member they export (dotty's
//! `genProxyDefDef`, `finalResultTypeToAny`).

use crate::definitions::symbol;
use crate::{Lower, Result, unsupported};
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

/// Generates the definition of method `proxy` of `class` at the point of `at` calling `target` on
/// `this` with its parameters, clause by clause (dotty's `genProxyDefDef`), the call at the
/// start of `at` without parameters as dotty's spanless trees; a parameter has a default if the
/// target's has one. Refuses a polymorphic method.
pub fn proxy_def(
    l: &mut Lower,
    (class, target): (SymbolId, SymbolId),
    proxy: SymbolId,
    at: Span,
) -> Result<TNodeId> {
    let span = Span::new(at.point(), at.end(), at.point());
    let info = l.u.info(proxy);
    if !l.u.poly_binders(info).is_empty() {
        return unsupported(span, "a @JSExport of a polymorphic method on Scala.js");
    }
    let defaults = default_params(l, target);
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
    let this = l.this(class, call_at);
    let mut call = l.select(this, target, call_at);
    let mut tpe = l.u.info(target);
    for args in &argss {
        if let Type::Method { result, .. } = *l.u.ty(tpe) {
            tpe = result;
        }
        call = l.apply(call, args, tpe, call_at);
    }
    let result = l.u.result_type(info);
    let tpt = l.type_tree(result, span);
    let clauses: Vec<&[TNodeId]> = clauses.iter().map(Vec::as_slice).collect();
    Ok(l.build().def_def(proxy, &clauses, tpt, Some(call), span))
}
