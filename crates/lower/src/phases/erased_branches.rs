// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//! The branches of conditionals, `try`s and switches typed by `Erasure`.

use super::adapt::erased_type;
use super::casts::{class_named, type_of};
use super::erasure::typed;
use crate::definitions::type_ref;
use crate::{Lower, Result, unsupported};
use tasty::Erased;
use typer::tpd::{List, Mark, MatchKind, TNodeId, Tree};

/// `try expr catch cases finally finalizer` of `t`, its branches typed as `typed_branches`, its
/// finalizer against `Unit`.
pub fn typed_try(
    l: &mut Lower,
    t: TNodeId,
    (expr, cases, finalizer): (TNodeId, List, Option<TNodeId>),
    pt: Option<&Erased>,
) -> Result<Tree> {
    let cases: Vec<TNodeId> = l.tpd.items(cases).to_vec();
    let mut bodies = vec![expr];
    for &c in &cases {
        if let Tree::CaseDef { body, .. } = *l.tpd.tree(c) {
            bodies.push(body);
        }
    }
    let typed_bodies = typed_branches(l, t, &bodies, pt)?;
    for (&c, &body) in cases.iter().zip(&typed_bodies[1..]) {
        if let Tree::CaseDef { pat, guard, .. } = *l.tpd.tree(c) {
            l.tpd.get_mut(c).tree = Tree::CaseDef { pat, guard, body };
            l.recopy_class_literals(c);
        }
    }
    let finalizer = match finalizer {
        Some(f) => Some(typed(l, f, Some(&Erased::Unit))?),
        None => None,
    };
    Ok(Tree::Try { expr: typed_bodies[0], cases: l.tpd.list(&cases), finalizer })
}

/// Switch `selector match cases`, its selector and case bodies typed without an expected type.
pub fn typed_switch(l: &mut Lower, selector: TNodeId, cases: List) -> Result<Tree> {
    for c in l.tpd.items(cases).to_vec() {
        if let Tree::CaseDef { pat, guard, body } = *l.tpd.tree(c) {
            l.tpd.get_mut(c).tree = Tree::CaseDef { pat, guard, body: typed(l, body, None)? };
            l.recopy_class_literals(c);
        }
    }
    Ok(Tree::Match { selector: Some(typed(l, selector, None)?), cases, kind: MatchKind::Plain })
}

/// The branches of conditional or `try` `t`, typed against `pt` if a reference or a value class's
/// value is expected or `t` is of type `Nothing`, else against the erasure of `t`'s type; `t` then
/// of the value class expected, of the erased lub of their classes if they were typed against a
/// reference, of `pt` if it was of type `Nothing` and a branch is not.
pub fn typed_branches(
    l: &mut Lower,
    t: TNodeId,
    branches: &[TNodeId],
    pt: Option<&Erased>,
) -> Result<Vec<TNodeId>> {
    let reference = |p: &Erased| matches!(p, Erased::Class(_) | Erased::Array(_));
    if let Some(result) = by_name_result(l, l.tpd.tpe(t)) {
        l.tpd.get_mut(t).tpe = Some(result);
    }
    let own = l.u.erase_value(l.tpd.tpe(t));
    let nothing = own == Erased::Nothing;
    let expected = match pt.filter(|p| reference(p) || nothing || matches!(p, Erased::Value(..))) {
        Some(p) => p.clone(),
        None => own.clone(),
    };
    let mut out = Vec::new();
    for &b in branches {
        out.push(typed(l, b, Some(&expected))?);
    }
    let falls_through = out.iter().any(|&b| erased_type(l, b) != Erased::Nothing);
    if let Erased::Value(name, _) = &expected
        && own != expected
        && (falls_through || !nothing)
        && let Some(class) = class_named(l, name)
    {
        l.tpd.get_mut(t).tpe = Some(type_ref(l.u, class));
    } else if nothing && !reference(&expected) && falls_through {
        l.tpd.get_mut(t).tpe = Some(match expected {
            Erased::Unit => l.u.class_ref(tasty::defn::UNIT),
            ref e => type_of(l, e),
        });
    }
    if reference(&expected) {
        let mut classes: Vec<Erased> = Vec::new();
        for &b in &out {
            let e = erased_type(l, b);
            if !matches!(e, Erased::Nothing | Erased::Null) && !classes.contains(&e) {
                classes.push(e);
            }
        }
        let mut lub: Option<tasty::TypeId> = None;
        for class in &classes {
            if !matches!(class, Erased::Class(_) | Erased::Array(_)) {
                return unsupported(l.tpd.span(t), "branches of erased types other than classes and arrays");
            }
            let tpe = type_of(l, class);
            lub = Some(match lub {
                Some(acc) => {
                    let union = l.u.intern_type(tasty::Type::Or(acc, tpe, false));
                    let class = l.u.erase(union);
                    type_of(l, &class)
                }
                None => tpe,
            });
        }
        if let Some(lub) = lub {
            l.tpd.get_mut(t).tpe = Some(lub);
            l.tpd.mark(t, Mark::BoxedType);
        }
    }
    Ok(out)
}

/// The result type of `tpe` if it is a reference to a by-name parameter, as `try x` has: the
/// type the branch has once `x` is evaluated (dotty's `Erasure` retyping the `try` from its parts).
fn by_name_result(l: &mut Lower, tpe: tasty::TypeId) -> Option<tasty::TypeId> {
    let s = l.u.sym_of(tpe).filter(|&s| l.u.symbol(s).kind.is_term())?;
    let info = l.u.info(s);
    l.u.by_name(info)
}
