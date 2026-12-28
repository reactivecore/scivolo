//! Typing the source files of one compilation run together.

use crate::ctx::Ctx;
use crate::inlining::Macros;
use crate::suspended_files::suspends;
use crate::timings::{Stage, Started};
use crate::{Fallback, Recorded, SyntheticMembers, Typed, Typer, Units, kept_files, typer};
use syntax::ast::{Ast, NodeId, Span, Tree};
use syntax::config::FileGroup;
use syntax::diag::{Diagnostics, Pass, ReportedAt};
use syntax::names::{FreshNames, Names};
use tasty::{Place, Universe};

/// Leaves out the bodies of the files outside `group`, `file_roots` the definitions of each file,
/// and records those files as stubbed, and the paths their bodies use as unknown.
fn stub_other_groups(typer: &mut Typer, group: FileGroup, file_roots: &[Vec<NodeId>]) {
    let members = group.members(typer.files.sources.iter().map(|(file, _)| file.text.as_str()));
    for (file, roots) in file_roots.iter().enumerate().filter(|(file, _)| !members.contains(file)) {
        crate::stubbed_bodies::stub_bodies(typer.ast, typer.names, roots);
        typer.files.stubbed.push(file);
        typer.u.set_paths_partial();
    }
}

/// A source file of a unit of several: its desugared root, the offset it starts at and the
/// settings its parser ended with, its language imports added.
#[derive(Clone, Copy)]
pub struct SourceUnit {
    pub root: NodeId,
    pub start: syntax::source::Offset,
    pub cfg: syntax::config::Config,
}

impl<S: SyntheticMembers> Units<S> {
    /// Types `units`, the source files of one `ast` in increasing order of their starts, as
    /// dotty's namer and typer do: enters the symbols of all, then types each, under its file's
    /// features and source version, expanding macro calls through `macros`. The result's root is
    /// a package clause of the root package holding the typed units. Refuses the units of a file
    /// group at the first file suspended, as one process types all bodies then.
    pub fn type_units(
        &mut self,
        u: &mut Universe,
        ast: &mut Ast,
        (names, fresh): (&mut Names, &mut FreshNames),
        units: &[SourceUnit],
        macros: Option<&mut dyn Macros>,
    ) -> Result<Typed, Fallback> {
        let outer = u.modes.match_type_rules;
        let typed = self.type_source_units(u, ast, (names, fresh), units, macros);
        u.modes.match_type_rules = outer;
        u.note_typed_unit();
        typed
    }

    fn type_source_units(
        &mut self,
        u: &mut Universe,
        ast: &mut Ast,
        (names, fresh): (&mut Names, &mut FreshNames),
        units: &[SourceUnit],
        macros: Option<&mut dyn Macros>,
    ) -> Result<Typed, Fallback> {
        let start = Started::now();
        u.profile_at(Place::of("index"));
        let file_roots: Vec<Vec<NodeId>> = units
            .iter()
            .map(|unit| match *ast.tree(unit.root) {
                Tree::Thicket { trees } => ast.items(trees).to_vec(),
                Tree::Empty => Vec::new(),
                _ => vec![unit.root],
            })
            .collect();
        let roots = file_roots.concat();
        let trees = ast.list(&roots);
        let unit = ast.node(Tree::Thicket { trees });
        let unsupported = |what| Fallback::from(Recorded::new(Span::NONE, what));
        let with_code: Vec<&SourceUnit> =
            units.iter().zip(&file_roots).filter(|(_, roots)| !roots.is_empty()).map(|(u, _)| u).collect();
        self.refused = typer::source_versions(ast, &with_code);
        self.errors = Diagnostics::default();
        if let Some(first) = self.refused.first().cloned() {
            return Err(first.into());
        }
        let first = with_code.first().copied().or(units.first());
        let cfg = first.map_or_else(|| syntax::config::Config::from_options(&[]), |unit| unit.cfg);
        let mut typer =
            Typer::new(u, (ast, unit), (names, fresh), cfg, &mut self.syms).map_err(unsupported)?;
        typer.files.starts = units.iter().skip(1).map(|unit| unit.start).collect();
        typer.files.cfgs = units.iter().map(|unit| unit.cfg).collect();
        typer.files.names = self.source_names.clone();
        typer.files.sources = std::mem::take(&mut self.sources);
        typer.macros = macros.map(|m| m as &mut dyn Macros);
        typer.late.refusals = self.late_refusals.then(Vec::new);
        typer.start_uniques(&self.met_uniques);
        let ctx = Ctx::root(&mut typer);
        for (file, roots) in file_roots.iter().enumerate() {
            let from = typer.diags.items.len();
            typer.enter_file(file);
            typer.u.profile_at(Place::file("index", file));
            typer.index(roots, ctx);
            typer.diags.mark_reported(from, ReportedAt { pass: Pass::Namer, file });
            self.refused.extend(typer.take_refusals());
        }
        typer.u.profile_at(Place::of("index"));
        if let Some(name) = typer.u.stand_in_left() {
            return Err(unsupported(format!("{name} missing from the library")));
        }
        typer.record_nested_classes(&file_roots.concat());
        typer.check_split_companions();
        typer.complete_library_aliases();
        typer.complete_scala_parents_of_java_sources();
        self.refused.extend(typer.take_refusals());
        self.timings.add(Stage::Index, start);

        let start = Started::now();
        let mut typed = Vec::new();
        self.own_file_suspensions = 0;
        let leaving_group = self.file_group;
        let leaves_bodies = leaving_group.is_some();
        if let Some(group) = leaving_group {
            stub_other_groups(&mut typer, group, &file_roots);
        }
        typer.record_capture_syntax();
        for (file, roots) in file_roots.iter().enumerate() {
            let from = typer.diags.items.len();
            typer.syms.uniques.begin_file();
            typer.fresh.typing(leaves_bodies.then_some(file));
            typer.enter_file(file);
            typer.u.profile_at(Place::file("bodies", file));
            typed.extend(roots.iter().map(|&r| typer.typed(r, typer::Pt::Any, ctx)));
            typer.diags.mark_reported(from, ReportedAt { pass: Pass::Typer, file });
            let mut refusals = typer.take_refusals();
            let suspension = refusals.iter().position(|r| suspends(&typer, r, file));
            if leaves_bodies && let Some(at) = suspension {
                return Err(refusals.swap_remove(at).into());
            }
            self.own_file_suspensions += refusals.iter().filter(|r| suspends(&typer, r, file)).count();
            self.refused.extend(refusals);
        }
        typer.syms.uniques.begin_file();
        typer.fresh.typing(None);
        typer.u.profile_at(Place::of("bodies"));
        typer.typed_java_source_annotations(ctx);
        typer.check_java_source_bounds();
        typer.check_well_known_uses();
        self.refused.extend(typer.take_refusals());
        self.timings.add(Stage::Bodies, start);

        let start = Started::now();
        let pickling = self.timings.get(Stage::Pickling);
        typer.u.profile_at(Place::of("finish"));
        let unit = kept_files::root_package(&mut typer, &typed);
        let finished = self.finish(typer, unit, &typed);
        self.timings.add_outer(Stage::Finish, start, (Stage::Pickling, pickling));
        finished
    }
}
