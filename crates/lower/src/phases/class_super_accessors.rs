// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ResolveSuper.scala
//! The super accessors a class declares for the classes nested in it.

use super::context_expansion::expand_body;
use super::resolve_super::{accessed_member, is_super_accessor};
use crate::{Lower, Result};
use typer::tpd::{TNodeId, Tree};

/// Gives the super accessors without a body that class definition `td` declares their calls
/// `C.super.m(params)` (dotty's `transformDefDef` in `ResolveSuper`): those of a local class of an
/// inline method or a quote read from TASTy, `class C extends B { class In { C.super.m } }`, whose
/// copies dotty leaves out.
pub fn transform(l: &mut Lower, td: TNodeId) -> Result<()> {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    let Some(template) = l.tpd.class_template(td).filter(|_| !l.u.is_trait(class)) else { return Ok(()) };
    for stat in l.tpd.items(template.body).to_vec() {
        let (Tree::DefDef { rhs: None, .. }, Some(acc)) = (l.tpd.tree(stat), l.tpd.sym(stat)) else {
            continue;
        };
        if !l.u.is_deferred(acc) || !is_super_accessor(l, acc) {
            continue;
        }
        let span = l.tpd.span(stat);
        let member = accessed_member(l, class, acc, span)?;
        let owner = l.u.symbol(member).owner.expect("a member's owner");
        l.u.set_deferred(acc, false);
        let def = l.forwarding_def(acc, span, |l, args, result| {
            let sup = l.super_mix(class, owner, span);
            let fun = l.select(sup, member, span);
            l.apply(fun, args, result, span)
        });
        expand_body(l, def, (class, member));
        l.copy_node(stat, def);
    }
    Ok(())
}
