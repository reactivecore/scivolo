// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ExplicitOuter.scala
//! The constructor calls of class parents given as type trees, as `ClassDef.apply` makes them
//! (dotty's `ExplicitOuter.transformTemplate`).

use super::walk::is_type_tree;
use crate::{Lower, Result, unsupported};
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// Makes each class type tree among the parents of class definition `td`, not a trait, a call
/// `new P()` of the primary constructor of `P`, at the template's span, before outer parameters
/// are added; the parents `Any`, `Matchable`, `AnyVal`, `Null` and `Nothing` stay type trees
/// (dotty's `NotRuntimeClasses`). Refuses a parent class whose primary constructor takes
/// arguments, as dotty rejects it ("wrong number of arguments at constructors").
pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    let Tree::TypeDef { rhs, .. } = *l.tpd.tree(td) else { return Ok(()) };
    let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(rhs) else { return Ok(()) };
    if l.tpd.sym(td).is_none_or(|c| l.u.is_trait(c)) {
        return Ok(());
    }
    let mut called = l.tpd.items(parents).to_vec();
    let mut changed = false;
    for p in &mut called {
        let Some(class) = runtime_class(l, *p) else { continue };
        *p = call(l, *p, class, l.tpd.span(rhs))?;
        changed = true;
    }
    if changed {
        let parents = l.tpd.list(&called);
        l.tpd.get_mut(rhs).tree = Tree::Template { constr, parents, self_, body };
    }
    Ok(())
}

/// The class of parent `p` if `p` is a type tree of a class other than a trait and those of
/// `NotRuntimeClasses`.
fn runtime_class(l: &mut Lower, p: TNodeId) -> Option<SymbolId> {
    if !is_type_tree(l, p) {
        return None;
    }
    let c = l.u.class_symbol(l.tpd.tpe(p))?;
    let d = l.u.defn();
    let not_runtime = [d.any, d.matchable, d.nothing, d.null].contains(&c) || d.any_val == Some(c);
    (!l.u.is_trait(c) && !not_runtime).then_some(c)
}

/// `new P[targs]()` of type tree `p` of class `c` at `span`, `targs` the type arguments of `P`
/// (dotty's `New(tp, Nil)`).
fn call(l: &mut Lower, p: TNodeId, c: SymbolId, span: Span) -> Result<TNodeId> {
    let tpe = l.tpd.tpe(p);
    let dealiased = l.u.dealias(tpe);
    let targs = l.u.applied(dealiased).map_or(Vec::new(), |(_, args)| args.to_vec());
    let ctor = l.u.decls_named(c, nme::CONSTRUCTOR).first().copied();
    let Some((ctor, method)) = ctor.and_then(|k| without_arguments(l, k, targs.len()).map(|m| (k, m))) else {
        return unsupported(span, "a class parent given as a type whose constructor takes arguments");
    };

    let new = l.tpd.node(Tree::New { tpt: p }, span, Some(tpe), None);
    let mut fun = l.select(new, ctor, span);
    if !targs.is_empty() {
        let tpts: Vec<TNodeId> = targs.iter().map(|&t| l.type_tree(t, span)).collect();
        let args = l.tpd.list(&tpts);
        fun = l.tpd.node(Tree::TypeApply { fun, args }, span, Some(method), None);
    }
    Ok(l.apply(fun, &[], tpe, span))
}

/// The method type of constructor `k` after its `n` type parameters if it takes exactly `n` type
/// parameters and one empty parameter list.
fn without_arguments(l: &mut Lower, k: SymbolId, n: usize) -> Option<TypeId> {
    let info = l.u.info(k);
    let type_params = l.u.poly(info).map_or(0, |b| b.params.len());
    let method = l.u.strip_poly(info);
    let m = l.u.method(method)?;
    (type_params == n && m.params.is_empty() && l.u.method(m.result).is_none()).then_some(method)
}
