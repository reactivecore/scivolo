// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! `js.dynamicImport[T](body)` rewritten to
//! `runtime.dynamicImport[T](new DynamicImportThunk { def apply(): Any = body })`.

use super::constructor_of::runtime_method;
use crate::definitions::{symbol, type_ref};
use crate::phases::anon_class::{class_symbol, def, instance};
use crate::phases::walk::subtrees;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use tasty::{Flags, Kind, SymbolId, Type, TypeId};
use typer::tpd::{List, TNodeId, Tree};

/// The object class of `js.dynamicImport`.
const JS_PACKAGE: &str = "scala.scalajs.js.package$";
/// The method `js.dynamicImport` and the runtime method it is rewritten to.
const DYNAMIC_IMPORT: &str = "dynamicImport";
/// The class whose `apply` the runtime runs in the dynamically loaded module.
const THUNK: &str = "scala.scalajs.runtime.DynamicImportThunk";

/// Rewrites each `js.dynamicImport` in `t`, owned by `owner`, those in the bodies of others too
/// (dotty's `PrepJSInterop.transform` case of `JSPackage_dynamicImport`); one in a statement of a
/// class body is owned by the class's local dummy. Refuses one owned by a class.
pub fn rewrite(l: &mut Lower, t: TNodeId, owner: SymbolId) -> Result<()> {
    walk(l, t, owner, &mut Vec::new())
}

/// Rewrites the dynamic imports in `t`, owned by `owner`, within the bodies of dynamic imports in
/// classes `enclosing`, whose `this` an identifier in them refers to explicitly then (dotty's
/// `hasImplicitThisPrefixToDynamicImportEnclosingClass` case, scala/scala3#17344).
fn walk(l: &mut Lower, t: TNodeId, owner: SymbolId, enclosing: &mut Vec<SymbolId>) -> Result<()> {
    if let Some((targs, body)) = dynamic_import(l, t) {
        if l.u.is_class(owner) {
            return unsupported(l.tpd.span(t), "js.dynamicImport in a statement of a class body");
        }
        let class = enclosing_class(l, owner);
        let apply = thunk(l, t, targs, body, owner);
        enclosing.push(class);
        let walked = walk(l, body, apply, enclosing);
        enclosing.pop();
        return walked;
    }
    if !enclosing.is_empty() && matches!(l.tpd.tree(t), Tree::Ident { .. }) {
        explicit_this(l, t, enclosing);
        return Ok(());
    }

    let owned: Vec<(TNodeId, SymbolId)> = l.tpd.owned_children(t, owner).collect();
    for (c, owner) in owned {
        walk(l, c, owner, enclosing)?;
    }
    Ok(())
}

/// The class `s` is in, or `s` if it is one.
fn enclosing_class(l: &Lower, s: SymbolId) -> SymbolId {
    let mut c = s;
    while !l.u.is_class(c) {
        let Some(o) = l.u.symbol(c).owner else { break };
        c = o;
    }
    c
}

/// Makes identifier `ident`, of a member of the `this` of one of classes `enclosing` through
/// members, that path: `C.this.m`.
fn explicit_this(l: &mut Lower, ident: TNodeId, enclosing: &[SymbolId]) {
    let span = l.tpd.span(ident);
    let Some(tpe) = l.tpd.get(ident).tpe else { return };
    let Some(path) = this_path(l, tpe, enclosing, span) else { return };
    let (tree, sym) = (l.tpd.tree(path).clone(), l.tpd.sym(path));
    let node = l.tpd.get_mut(ident);
    (node.tree, node.sym) = (tree, sym);
}

/// The tree of path type `tpe` if it is the `this` of one of classes `enclosing` or a member of
/// such a path, at `span`.
fn this_path(l: &mut Lower, tpe: TypeId, enclosing: &[SymbolId], span: Span) -> Option<TNodeId> {
    match *l.u.ty(tpe) {
        Type::This(c) => {
            let c = l.u.sym_of(c).filter(|c| enclosing.contains(c))?;
            Some(l.this(c, span))
        }
        Type::Sym(Some(prefix), s) if l.u.symbol(s).kind.is_term() => {
            let qual = this_path(l, prefix, enclosing, span)?;
            Some(l.select(qual, s, span))
        }
        _ => None,
    }
}

/// The type arguments and the body of `t` if it is `js.dynamicImport[T](body)`.
fn dynamic_import(l: &mut Lower, t: TNodeId) -> Option<(List, TNodeId)> {
    let Tree::Apply { fun, args } = *l.tpd.tree(t) else { return None };
    let Tree::TypeApply { fun: f, args: targs } = *l.tpd.tree(fun) else { return None };
    let &[body] = l.tpd.items(args) else { return None };
    let m = l.tpd.sym(f)?;
    let owner = l.u.symbol(m).owner?;
    let is_it = l.u.symbol(m).name == DYNAMIC_IMPORT && l.u.full_name(owner) == JS_PACKAGE;
    is_it.then_some((targs, body))
}

/// Makes call `t` of `js.dynamicImport[targs](body)`, owned by `owner`, the runtime's call of the
/// anonymous `DynamicImportThunk` whose `apply` is `body`, and returns that `apply`.
fn thunk(l: &mut Lower, t: TNodeId, targs: List, body: TNodeId, owner: SymbolId) -> SymbolId {
    let span = l.tpd.span(t);
    let (new, apply) = thunk_instance(l, span, body, owner);
    runtime_call(l, t, targs, new);
    apply
}

/// The block defining and instantiating the anonymous `DynamicImportThunk` of owner `owner` whose
/// `apply` is `body`, of call `js.dynamicImport(body)` at `span`, at the positions dotty gives
/// them, and that `apply`.
fn thunk_instance(l: &mut Lower, span: Span, body: TNodeId, owner: SymbolId) -> (TNodeId, SymbolId) {
    let thunk = l.u.class_of_binary_name(THUNK).expect("the Scala.js runtime's DynamicImportThunk");
    let parent = type_ref(l.u, thunk);
    let cls = class_symbol(l, owner, vec![parent]);
    let apply = l.u.define(symbol(nme::APPLY, Kind::Def, cls, Flags::default()));
    let any = type_ref(l.u, l.u.defn().any);
    let binder = l.u.fresh_binder();
    let info = l.u.intern_method(binder, &[], any, false, false);
    l.u.set_info(apply, info);
    for s in subtrees(l.tpd, body) {
        if let Some(sym) = l.tpd.sym(s).filter(|&d| defines(l, s) && l.u.symbol(d).owner == Some(owner)) {
            l.u.set_owner(sym, apply);
        }
    }

    let body_span = l.tpd.span(body);
    let derived = Span::synthetic(body_span.start(), body_span.end());
    let apply_def = def(l, apply, (&[], &[]), (any, body), derived);
    let apply_def = l.with_span(apply_def, derived);
    let ctor = l.u.decls_named(thunk, nme::CONSTRUCTOR)[0];
    let new = instance(l, cls, ctor, &[apply_def], derived);
    if let Tree::Block { stats, .. } = *l.tpd.tree(new)
        && let Some(&td) = l.tpd.items(stats).first()
    {
        l.tpd.get_mut(td).span = Span::new(span.point(), body_span.end(), span.point());
    }
    (new, apply)
}

/// Makes call `t` of `js.dynamicImport[targs]` the call `runtime.dynamicImport[targs](new)`.
fn runtime_call(l: &mut Lower, t: TNodeId, targs: List, new: TNodeId) {
    let span = l.tpd.span(t);
    let runtime = runtime_method(l, DYNAMIC_IMPORT);
    let span = Span::synthetic(span.start(), span.end());
    let fun = l.ident(runtime, Span::NONE);
    let info = l.u.info(runtime);
    let targ_types: Vec<_> = l.tpd.items(targs).iter().map(|&a| l.tpd.tpe(a)).collect();
    let poly =
        l.u.poly(info).map(|p| (p.binder, p.params.iter().map(|&(n, _)| n).collect::<Vec<_>>(), p.result));
    let (binder, names, result) = poly.expect("runtime.dynamicImport's type parameter");
    let method = l.u.subst(result, binder, &names, &targ_types);
    let type_apply = l.tpd.node(Tree::TypeApply { fun, args: targs }, span, Some(method), Some(runtime));
    let type_apply = l.positioned(type_apply);
    let args = l.tpd.list(&[new]);
    let node = l.tpd.get_mut(t);
    (node.tree, node.sym, node.span) = (Tree::Apply { fun: type_apply, args }, Some(runtime), span);
}

/// Tells whether `t` defines a symbol.
fn defines(l: &Lower, t: TNodeId) -> bool {
    matches!(
        l.tpd.tree(t),
        Tree::ValDef { .. }
            | Tree::DefDef { .. }
            | Tree::TypeDef { .. }
            | Tree::Bind { .. }
            | Tree::Labeled { .. }
    )
}
