//! The classes of the files another process compiles, once nothing of them is read (ADR 0158).

use crate::Lower;
use rustc_hash::FxHashSet;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// Drops of the class definitions `classes` of a unit those of the files another process compiles,
/// but the base classes of the others, whose members the classes of this process mix in; what
/// remains of one dropped is its constructor and the classes nested in it, which name class files.
pub fn hollow(l: &mut Lower, classes: &mut Vec<TNodeId>) {
    if l.options.left_out.is_empty() {
        return;
    }
    let defined = |l: &Lower, td: TNodeId| l.tpd.sym(td).expect("a class definition's symbol");
    let mut kept: FxHashSet<SymbolId> = FxHashSet::default();
    for &td in &*classes {
        let class = defined(l, td);
        if !l.is_left_out(class) {
            kept.extend(l.u.linearization(class));
        }
    }
    let (left, hollowed): (Vec<TNodeId>, Vec<TNodeId>) =
        classes.iter().partition(|&&td| kept.contains(&defined(l, td)));
    *classes = left;

    for td in hollowed {
        let Tree::TypeDef { rhs: template, .. } = *l.tpd.tree(td) else { continue };
        let Tree::Template { constr, parents, self_, body } = *l.tpd.tree(template) else { continue };
        let nested: Vec<TNodeId> =
            l.tpd.items(body).iter().copied().filter(|&s| l.tpd.class_template(s).is_some()).collect();
        let body = l.tpd.list(&nested);
        l.tpd.get_mut(template).tree = Tree::Template { constr, parents, self_, body };
    }
}
