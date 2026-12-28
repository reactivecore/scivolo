//! Typing a unit of one root, such as a script or a REPL line.

use crate::ctx::Ctx;
use crate::inlining::Macros;
use crate::{Fallback, Recorded, SyntheticMembers, Typed, Typer, Units, typer};
use syntax::ast::{Ast, NodeId, Span};
use syntax::diag::Diagnostics;
use syntax::names::{FreshNames, Names};
use tasty::Universe;

impl<S: SyntheticMembers> Units<S> {
    /// Types unit `root` like `type_unit`, the symbols of the units typed before counting as
    /// script symbols; its inline calls expand unless `typer_only` is set.
    pub fn type_unit(
        &mut self,
        u: &mut Universe,
        ast: &mut Ast,
        (names, fresh): (&mut Names, &mut FreshNames),
        (root, cfg): (NodeId, syntax::config::Config),
        macros: Option<&mut dyn Macros>,
    ) -> Result<Typed, Fallback> {
        let outer = u.modes.match_type_rules;
        let typed = self.type_one_unit(u, ast, (names, fresh), (root, cfg), macros);
        u.modes.match_type_rules = outer;
        u.note_typed_unit();
        typed
    }

    fn type_one_unit(
        &mut self,
        u: &mut Universe,
        ast: &mut Ast,
        (names, fresh): (&mut Names, &mut FreshNames),
        (root, cfg): (NodeId, syntax::config::Config),
        macros: Option<&mut dyn Macros>,
    ) -> Result<Typed, Fallback> {
        self.refused.clear();
        self.errors = Diagnostics::default();
        let mut typer = Typer::new(u, (ast, root), (names, fresh), cfg, &mut self.syms)
            .map_err(|what| Fallback::from(Recorded::new(Span::NONE, what)))?;
        typer.macros = macros.map(|m| m as &mut dyn Macros);
        typer.late.refusals = self.late_refusals.then(Vec::new);
        typer.files.sources = std::mem::take(&mut self.sources);
        typer.record_capture_syntax();
        let ctx = Ctx::root(&mut typer);
        let typed = typer.typed(root, typer::Pt::Any, ctx);
        self.finish(typer, typed, &[typed])
    }
}
