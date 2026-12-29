// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/sbt/ExtractAPI.scala
//! The API of a unit's classes as hashes for sbt's Zinc, which compares only hashes: per class
//! a hash of its shell, per member name and scope one of the signatures of the members of that
//! name, and for a trait one of its private fields (dotty's `ExtractAPI`, as Zinc's `HashAPI`
//! and `NameHashing` reduce it). Taken where the TASTy is pickled, before inline calls expand.
//!
//! - Shell: the kind, modifiers, access, annotations, type parameters, self type, parents and
//!   sealed children.
//! - Member: declared and inherited from bases not of Scala 2, but the private ones; its kind,
//!   modifiers, access and info, an opaque type's right-hand side, which parameters have
//!   defaults; a declared one's annotations with their arguments and, for an inline method, its
//!   body and those of the inline methods it refers to, transitively, without positions, the names the typer
//!   made numbered within the text. An
//!   inherited member's annotations and body are left out, so that a class has the same hashes
//!   whether its bases are compiled with it or read from TASTy; a change there changes the
//!   base's hashes, and a use of the member depends on the base, its owner.
//! - Trait private fields: its private `val`s, `var`s and objects, and its super accessors.

mod inline;
mod made_names;
mod members;
mod text;

use super::recorder::is_local;
use crate::Typer;
use crate::tpd::{TNodeId, Tree};
use rustc_hash::FxHashMap;
use tasty::SymbolId;

/// The hash of the signatures of the members named `name` of a class, by the name a use of them
/// records (`p;C;init;` for a constructor); `implicit` for the implicit or given ones (Zinc's
/// `UseScope.Implicit`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct NameHash {
    pub name: String,
    pub implicit: bool,
    pub hash: u64,
}

/// The API hashes of class `name` (the name Zinc knows it by), an object's if `module`: of its
/// shell, of its private fields if a trait, whether it declares a macro, and its names'.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClassHashes {
    pub name: String,
    pub module: bool,
    pub shell: u64,
    pub private: u64,
    pub has_macro: bool,
    pub names: Vec<NameHash>,
}

/// Hashes the API of the classes not local of a unit's typed files.
#[derive(Default)]
pub struct ExtractApi {
    /// The right-hand side of each inline method the files define.
    inline_bodies: FxHashMap<SymbolId, TNodeId>,
    /// The definition of each member the files define but a class's.
    defs: FxHashMap<SymbolId, TNodeId>,
    /// The classes not local the files define, in the order of their definitions.
    classes: Vec<SymbolId>,
}

impl ExtractApi {
    /// Hashes the API of the classes not local of typed files `files`, but of those another process
    /// compiles, whose inline methods the others may refer to.
    pub fn run(mut self, typer: &mut Typer, files: &[TNodeId]) -> Vec<ClassHashes> {
        crate::special::repeated_param_class(typer.u);
        for &f in files {
            let entered = self.classes.len();
            self.enter(typer, f);
            if typer.files.is_left_out(typer.file_of(typer.tpd.span(f))) {
                self.classes.truncate(entered);
            }
        }
        let classes = std::mem::take(&mut self.classes);
        classes.into_iter().map(|c| self.class_hashes(typer, c)).collect()
    }

    /// Enters the classes not local and the inline methods of file tree `f`.
    fn enter(&mut self, typer: &Typer, f: TNodeId) {
        let (tpd, u) = (&typer.tpd, &*typer.u);
        let mut todo = vec![f];
        while let Some(t) = todo.pop() {
            match (tpd.tree(t), tpd.sym(t)) {
                (Tree::TypeDef { rhs, .. }, Some(s))
                    if matches!(tpd.tree(*rhs), Tree::Template { .. }) && !is_local(u, s) =>
                {
                    self.classes.push(s)
                }
                (Tree::DefDef { rhs: Some(rhs), .. }, Some(s))
                    if u.symbol(s).flags.has(tasty::tags::INLINE) =>
                {
                    self.inline_bodies.insert(s, *rhs);
                }
                _ => {}
            }
            let member = match tpd.tree(t) {
                Tree::ValDef { .. } | Tree::DefDef { .. } => true,
                Tree::TypeDef { rhs, .. } => !matches!(tpd.tree(*rhs), Tree::Template { .. }),
                _ => false,
            };
            if let (true, Some(s)) = (member, tpd.sym(t)) {
                self.defs.insert(s, t);
            }
            todo.extend(tpd.children(t).iter().rev());
        }
    }
}

/// Hashes `text` (64-bit FNV-1a), the same in every run and version.
fn hash(text: &str) -> u64 {
    /// FNV-1a's offset basis.
    const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    /// FNV-1a's prime.
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    text.bytes().fold(BASIS, |h, b| (h ^ u64::from(b)).wrapping_mul(PRIME))
}
