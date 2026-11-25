// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//! The `super` calls of JS classes extending inner or local JS classes given the JS class values
//! of their superclasses (dotty's `maybeWrapSuperCallWithContextualJSClassValue`).

use super::explicit_classes::is_inner_js_class;
use super::explicit_locals::LocalClassValues;
use super::explicit_news::{js_class_value, wrap};
use crate::{Lower, Result, unsupported};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// Wraps each fully applied `super.m(args)` or `super.x` of unit `root` in a class whose
/// superclass is an inner JS class or a local one of `locals` in
/// `withContextualJSClassValue(value, …)`, the value the superclass's field in its prefix or its
/// local, at the start of the call. Refuses an inner superclass of no stable prefix.
pub fn wrap_super_calls(l: &mut Lower, root: TNodeId, locals: &LocalClassValues) -> Result<()> {
    let calls = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        match *l.tpd.tree(t) {
            Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } => out.push((t, Some(fun))),
            Tree::Select { .. } => out.push((t, None)),
            _ => {}
        }
        out
    });
    let funs: Vec<TNodeId> = calls.iter().filter_map(|&(_, fun)| fun).collect();
    for (t, _) in calls {
        if funs.contains(&t) {
            continue;
        }
        let Some(class) = super_class_of(l, t) else { continue };
        let Some(parent_tpe) = l.u.parents(class).first().copied() else { continue };
        let Some(parent) = l.class_of(parent_tpe) else { continue };
        let at = l.tpd.span(t);
        let start = Span::new(at.start(), at.end(), at.start());
        let value = match locals.values.iter().find(|v| v.class == parent) {
            Some(v) => l.ident(v.local, start),
            None if is_inner_js_class(l, parent) => match js_class_value(l, parent_tpe, parent, start) {
                Some(value) => value,
                None => return unsupported(at, "a super call to an inner JS class of no stable prefix"),
            },
            None => continue,
        };
        wrap(l, t, value);
    }
    Ok(())
}

/// Finds the class whose `super` call `t` is, through its applications.
fn super_class_of(l: &mut Lower, mut t: TNodeId) -> Option<SymbolId> {
    loop {
        match *l.tpd.tree(t) {
            Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } => t = fun,
            Tree::Select { qualifier, .. } => {
                let Tree::Super { qual, .. } = *l.tpd.tree(qualifier) else { return None };
                return l.class_of(l.tpd.tpe(qual));
            }
            _ => return None,
        }
    }
}
