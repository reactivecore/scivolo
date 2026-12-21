// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/MoveStatics.scala
//! dotty's `MoveStatics`: each `@static` method of an object moves to the companion class as a
//! static method, its values become static fields (`static_values.rs`); methods whose bodies
//! need the object's `this`, or but on the JVM define local methods, are refused.

use super::walk::{class_defs, subtrees};
use crate::{Lower, Result, unsupported};
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::defn::STATIC_ANNOT;
use tasty::tags::STATIC;
use tasty::{Kind, SymbolId};
use typer::tpd::{Mark, TNodeId, Tree};

pub fn transform(l: &mut Lower, root: TNodeId) -> Result<()> {
    let classes = class_defs(l.tpd, root);
    let mut moved = FxHashSet::default();
    for &td in &classes {
        let Some(module) = l.tpd.sym(td).filter(|&c| l.u.is_module_class(c)) else { continue };
        let statics: Vec<TNodeId> =
            body(l, td).into_iter().filter(|&s| l.tpd.sym(s).is_some_and(|m| is_static(l, m))).collect();
        if statics.is_empty() {
            continue;
        }
        let companion = l.u.companion_class(module);
        let target = classes.iter().copied().find(|&c| l.tpd.sym(c).is_some() && l.tpd.sym(c) == companion);
        let plain = companion.is_some_and(|c| l.u.underlying(c).is_none());
        let Some(target) = target.filter(|_| plain) else {
            return unsupported(
                l.tpd.span(statics[0]),
                "@static members of an object whose companion is a value class or in another unit",
            );
        };
        let class = companion.expect("a companion class");
        let module_body = body(l, td);
        let values = super::static_values::transform(l, (module, class, target), (&statics, &module_body))?;
        let mut statics: Vec<TNodeId> =
            statics.into_iter().filter(|&s| matches!(l.tpd.tree(s), Tree::DefDef { .. })).collect();
        for &stat in &statics {
            check_movable(l, stat)?;
        }
        for v in values {
            if !statics.contains(&v) {
                statics.push(v);
            }
        }
        let kept: Vec<TNodeId> = module_body.into_iter().filter(|s| !statics.contains(s)).collect();
        set_body(l, td, &kept);
        let mut target_body = body(l, target);
        target_body.extend_from_slice(&statics);
        set_body(l, target, &target_body);
        for &stat in &statics {
            let m = l.tpd.sym(stat).expect("a method");
            let owner = l.u.symbol(m).owner;
            if owner != Some(class) {
                if let Some(owner) = owner {
                    l.moved_from.insert(m, owner);
                }
                l.u.set_owner(m, class);
                l.u.enter(m);
            }
            let flags = l.u.symbol(m).flags.with(STATIC);
            l.u.set_flags(m, flags);
            moved.insert(m);
        }
    }
    let trees = subtrees(l.tpd, root);
    let assigned: FxHashMap<TNodeId, TNodeId> = (trees.iter())
        .filter_map(|&t| match *l.tpd.tree(t) {
            Tree::Assign { lhs, .. } => Some((lhs, t)),
            _ => None,
        })
        .collect();
    let mut blocks = FxHashSet::default();
    for t in trees {
        let Some(s) = l.tpd.sym(t) else { continue };
        if matches!(l.tpd.tree(t), Tree::Select { .. }) {
            move_from_library(l, s);
        }
        let static_value = is_static(l, s) && l.u.symbol(s).flags.has(STATIC);
        if (moved.contains(&s) || static_value) && matches!(l.tpd.tree(t), Tree::Select { .. }) {
            let span = l.tpd.span(t);
            l.tpd.get_mut(t).span = span.with_point(span.start());
            if l.backend.as_jvm() {
                let Tree::Select { qualifier, .. } = *l.tpd.tree(t) else { unreachable!("a selection") };
                let this = matches!(l.tpd.tree(qualifier), Tree::This { .. });
                let path = this || super::select_static::is_static_owner_ref(l, qualifier);
                let tpe = l.tpd.tpe(t);
                let mut r = l.ident(s, span);
                l.tpd.get_mut(r).tpe = Some(tpe);
                if let Some(&assign) = assigned.get(&t).filter(|_| !path) {
                    super::select_static::assign_after_qualifier(l, assign, qualifier, r);
                    continue;
                }
                if !path {
                    r = l.block(&[qualifier], r, span);
                    blocks.insert(t);
                }
                l.copy_node(t, r);
                if path {
                    l.tpd.mark(t, Mark::Backquoted);
                }
            }
        } else if !moved.contains(&s)
            && l.u.symbol(s).tree.is_none()
            && is_static(l, s)
            && !l.u.symbol(s).flags.has(STATIC)
        {
            return unsupported(l.tpd.span(t), "@static members");
        }
    }
    if blocks.is_empty() {
        return Ok(());
    }
    for t in subtrees(l.tpd, root).into_iter().rev() {
        super::select_static::normalize(l, t, &mut blocks);
    }
    Ok(())
}

/// Moves `@static` member `s` of an object of a library to the companion class, where the library's
/// compilation put it (dotty's `MoveStatics.transformSym`); but on the JVM only methods. A Java
/// static of the JDK's TASTy, `@static` there, stays.
fn move_from_library(l: &mut Lower, s: SymbolId) {
    let sym = l.u.symbol(s);
    let (library, method, owner) = (sym.tree.is_some(), sym.kind == Kind::Def, sym.owner);
    if !library || sym.flags.has(STATIC) || !(method || l.backend.as_jvm()) || !is_static(l, s) {
        return;
    }
    let object = owner.filter(|&o| l.u.is_module_class(o) && !l.u.is_from_jdk_jars(o));
    let Some(object) = object else { return };
    let Some(class) = l.u.companion_class(object) else { return };
    if !method {
        l.fields.insert(s, s);
    }
    l.moved_from.insert(s, object);
    l.u.set_owner(s, class);
    l.u.enter(s);
    let flags = l.u.symbol(s).flags.with(STATIC);
    l.u.set_flags(s, flags);
}

fn is_static(l: &mut Lower, s: SymbolId) -> bool {
    l.u.is_annotated(s, STATIC_ANNOT)
}

/// Refuses `@static` method definition `stat` unless its body needs no `this` of the object and,
/// but on the JVM, defines no method but closures' of function types and those of classes.
fn check_movable(l: &Lower, stat: TNodeId) -> Result<()> {
    let Tree::DefDef { rhs, .. } = *l.tpd.tree(stat) else { unreachable!("a method") };
    rhs.map_or(Ok(()), |r| check_needs_no_this(l, r, l.backend == crate::Backend::Jvm))
}

/// Refuses `t` if it needs the `this` of a class not defined in it or, unless `local_defs`,
/// defines a method but closures' of function types and those of classes.
pub fn check_needs_no_this(l: &Lower, t: TNodeId, local_defs: bool) -> Result<()> {
    let trees = subtrees(l.tpd, t);
    let defines = |t: &TNodeId| matches!(l.tpd.tree(*t), Tree::TypeDef { .. });
    let classes: FxHashSet<SymbolId> =
        trees.iter().filter(|t| defines(t)).filter_map(|&t| l.tpd.sym(t)).collect();
    for t in trees {
        let refused = match l.tpd.tree(t) {
            Tree::DefDef { .. } if !local_defs => l.tpd.sym(t).is_some_and(|s| {
                let s = l.u.symbol(s);
                s.name != nme::ANON_FUN && !s.owner.is_some_and(|o| classes.contains(&o))
            }),
            Tree::This { .. } => !l.tpd.sym(t).is_some_and(|c| classes.contains(&c)),
            _ => false,
        };
        if refused {
            return unsupported(l.tpd.span(t), "@static method needing its object or defining local methods");
        }
    }
    Ok(())
}

fn body(l: &Lower, td: TNodeId) -> Vec<TNodeId> {
    l.tpd.class_template(td).map_or_else(Vec::new, |t| l.tpd.items(t.body).to_vec())
}

fn set_body(l: &mut Lower, td: TNodeId, stats: &[TNodeId]) {
    let Tree::TypeDef { rhs, .. } = *l.tpd.tree(td) else { return };
    let list = l.tpd.list(stats);
    if let Tree::Template { body, .. } = &mut l.tpd.get_mut(rhs).tree {
        *body = list;
    }
}
