// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TreeChecker.scala
use super::TreeChecker;
use names::nme;
use tasty::tags::{LAZY, OBJECT};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Reports each definition among the statements under `root` whose owner is neither the
/// definition it is in nor, through values, one that definition is in; and each class whose
/// template or constructor the class does not own (dotty's `checkOwner`, `typedStats`,
/// `typedLabeled` and `typedClassDef`). `unit_owner` owns the trees outside definitions.
pub fn check(c: &mut TreeChecker, root: TNodeId, unit_owner: SymbolId) {
    let mut stack = vec![(root, unit_owner)];
    while let Some((t, owner)) = stack.pop() {
        let inner = defined(c, t).unwrap_or(owner);
        match *c.tpd.tree(t) {
            Tree::Block { stats, .. }
            | Tree::PackageDef { stats, .. }
            | Tree::Inlined { bindings: stats, .. } => {
                c.tpd.items(stats).iter().for_each(|&s| check_owner(c, s, inner));
            }
            Tree::Labeled { .. } => check_owner(c, t, owner),
            Tree::TypeDef { rhs, .. } if matches!(c.tpd.tree(rhs), Tree::Template { .. }) => {
                class_parts(c, t, rhs, inner);
            }
            _ => {}
        }
        stack.extend(c.tpd.children(t).into_iter().map(|child| (child, child_owner(c, t, child, inner))));
    }
}

/// The symbol tree `t` defines and that owns the definitions in it: a value's, method's, type's
/// or package's.
fn defined(c: &TreeChecker, t: TNodeId) -> Option<SymbolId> {
    match *c.tpd.tree(t) {
        Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } => c.tpd.sym(t),
        Tree::PackageDef { pid, .. } => c.tpd.sym(pid),
        _ => None,
    }
}

/// The owner of the trees in `child` of tree `t`, whose own trees `inner` owns: the primary
/// constructor for the parents of a template (dotty's `superCallContext`), the template's symbol
/// for its expression statements, else `inner`.
fn child_owner(c: &TreeChecker, t: TNodeId, child: TNodeId, inner: SymbolId) -> SymbolId {
    let Tree::Template { constr, parents, .. } = *c.tpd.tree(t) else { return inner };
    if child == constr || defined(c, child).is_some() {
        return inner;
    }
    let owner = match c.tpd.items(parents).contains(&child) {
        true => c.tpd.sym(constr),
        false => c.tpd.sym(t),
    };
    owner.unwrap_or(inner)
}

/// Reports the template `template` and constructor of class definition `td` unless class
/// `class` owns them, and the definitions of its body unless it owns them.
fn class_parts(c: &mut TreeChecker, td: TNodeId, template: TNodeId, class: SymbolId) {
    let Tree::Template { constr, body, .. } = *c.tpd.tree(template) else { return };
    for part in [template, constr] {
        if let Some(s) = c.tpd.sym(part).filter(|&s| s != class && c.u.symbol(s).owner != Some(class)) {
            let what =
                format!("{} of {} is owned by {}", c.u.full_name(s), c.u.full_name(class), owner_name(c, s));
            c.report(td, what);
        }
    }
    c.tpd.items(body).iter().for_each(|&s| check_owner(c, s, class));
}

/// Reports definition `t` unless `expected`, or a value `expected` is in, owns its symbol.
fn check_owner(c: &mut TreeChecker, t: TNodeId, expected: SymbolId) {
    let label = matches!(c.tpd.tree(t), Tree::Labeled { .. });
    let Some(s) = defined(c, t).or_else(|| c.tpd.sym(t).filter(|_| label)) else { return };
    let owner = c.u.symbol(s).owner;
    let mut at = Some(expected);
    while let Some(o) = at {
        if owner == Some(o) {
            return;
        }
        at = is_weak_owner(c, o).then(|| c.u.symbol(o).owner).flatten();
    }
    let what = format!(
        "{} {} is owned by {}, expected {}",
        c.kind(t),
        c.u.full_name(s),
        owner_name(c, s),
        c.u.full_name(expected)
    );
    c.report(t, what);
}

/// Whether the definitions in `s` may be owned by its owner instead (dotty's `isWeakOwner`): a
/// package object, or a value but a lazy one, an object or a local dummy.
fn is_weak_owner(c: &TreeChecker, s: SymbolId) -> bool {
    let sym = c.u.symbol(s);
    let value = matches!(sym.kind, Kind::Val | Kind::Param) && !sym.flags.has(LAZY) && !sym.flags.has(OBJECT);
    c.u.is_package_object(s) || value && !sym.name.starts_with(nme::LOCAL_DUMMY_PREFIX)
}

fn owner_name(c: &TreeChecker, s: SymbolId) -> String {
    c.u.symbol(s).owner.map_or_else(|| "nothing".to_owned(), |o| c.u.full_name(o))
}
