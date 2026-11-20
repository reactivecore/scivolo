// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala

use crate::position::Position;
use crate::tree::{Tree, TreeKind};

impl Tree {
    /// Builds a block of `stats` as `Block.apply` does: nested blocks spliced in, skips dropped, a
    /// skip for no statement and the statement itself for one.
    pub fn block(stats: Vec<Tree>, pos: Position) -> Tree {
        let mut flat = Vec::with_capacity(stats.len());
        for stat in stats {
            match stat.kind {
                TreeKind::Skip => {}
                TreeKind::Block(inner) => flat.extend(inner),
                _ => flat.push(stat),
            }
        }
        match flat.len() {
            0 => Tree::new(TreeKind::Skip, pos),
            1 => flat.pop().expect("one statement"),
            _ => Tree::new(TreeKind::Block(flat), pos),
        }
    }

    /// Returns `Skip` at `pos`.
    pub fn skip(pos: Position) -> Tree {
        Tree::new(TreeKind::Skip, pos)
    }
}
