//! The synthetic members of a typed unit's classes, which the lowering's crate makes.

use crate::inlining::Lent;
use crate::tpd::TNodeId;
use crate::{SourceFiles, Typer, Units};
use syntax::ast::Span;

/// What adds the synthetic members of a unit's classes before its inline calls expand, keeping what
/// it finds for the lowering of the unit; `()` adds none.
pub trait SyntheticMembers {
    /// Adds the synthetic members of the classes of typed unit `root` of files `files` (dotty's
    /// `SyntheticMembers` as PostTyper runs it), on Scala.js also the exporters of `PrepJSInterop`;
    /// or why it cannot.
    fn add(&mut self, lent: Lent<'_>, root: TNodeId, files: &SourceFiles) -> Result<(), (Span, String)>;
}

impl SyntheticMembers for () {
    fn add(&mut self, _: Lent<'_>, _: TNodeId, _: &SourceFiles) -> Result<(), (Span, String)> {
        Ok(())
    }
}

impl<S: SyntheticMembers> Units<S> {
    /// Adds the synthetic members of the `declared_files` of unit `typed` among `files`.
    pub fn add_synthetic_members(&mut self, typer: &mut Typer, typed: TNodeId, files: &[TNodeId]) {
        let Some(root) = self.declared_root(typer, typed, files) else { return };
        let lent = (&mut *typer.u, &mut typer.tpd, &mut *typer.names, &mut *typer.fresh);
        if let Err((at, what)) = self.synthetic_members.add(lent, root, &typer.files) {
            typer.unsupported_text_at(at, what);
            self.note(typer);
        }
    }
}
