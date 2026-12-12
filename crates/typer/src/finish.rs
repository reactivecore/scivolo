//! What follows typing a unit: annotations, type variables, synthetic members, inline calls and
//! the checks after them.

use crate::inlining::Lent;
use crate::pickle::Pickled;
use crate::sbt::{Dependencies, ExtractApi, ExtractDependencies};
use crate::tpd::TNodeId;
use crate::{Fallback, Recorded, Typed, Units};
use crate::{SourceFiles, Typer};
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Diagnostics, Level, Phase};

/// Adds the synthetic members of the classes of typed unit `root` of files `SourceFiles` (dotty's
/// `SyntheticMembers` as PostTyper runs it), on Scala.js also the exporters of `PrepJSInterop`
/// with the diagnostics of their exports; or why it cannot.
pub type SyntheticMembers =
    fn(Lent<'_>, TNodeId, &SourceFiles) -> Result<Option<Diagnostics>, (Span, String)>;

/// Wraps typed source files `files` in a package clause of the root package.
pub fn root_package(typer: &mut Typer, files: &[TNodeId]) -> TNodeId {
    let root = typer.u.root();
    let tpe = typer.u.intern_type(tasty::Type::Package(root));
    let name = syntax::ast::TName { name: typer.names.intern(names::nme::ROOT_PKG), is_type: false };
    let pid = typer.tpd.node(crate::tpd::Tree::Ident { name }, Span::NONE, Some(tpe), Some(root));
    let stats = typer.tpd.list(files);
    typer.tpd.node(crate::tpd::Tree::PackageDef { pid, stats }, Span::NONE, Some(tpe), None)
}

impl Units {
    /// Completes typed unit `typed` of source files `files`: its annotations, type variables,
    /// synthetic members and inline calls. Each stage runs on the files no refusal lies in so far,
    /// so that the refusals of all files are collected, and not at all after type errors or a
    /// refusal in no file.
    pub fn finish(&mut self, mut typer: Typer, typed: TNodeId, files: &[TNodeId]) -> Result<Typed, Fallback> {
        let mut pickles = Vec::new();
        self.export_diags = None;
        typer.report_cyclic_base_type(Span::NONE);
        typer.check_val_parameter_overrides(0);
        self.note(&mut typer);
        typer.typed_annotations();
        if !self.typer_only {
            typer.top_level_annotations(files, &self.source_names);
            typer.js_internal_annotations(files);
        }
        typer.check_dynamic_calls();
        for (at, what) in typer.zonk_trees().err().unwrap_or_default() {
            self.note(&mut typer);
            typer.unsupported_at(at, what);
        }
        typer.warn_matches_no_case(files);
        typer.renumber_uniques();
        self.note(&mut typer);
        let typed_diags = typer.diags.items.len();
        if !typer.diags.has_errors()
            && let Some(root) = self.kept_root(&mut typer, typed, files)
        {
            typer.check_variances(root);
            typer.check_applied_types(root);
            typer.check_poly_function_types(root);
            typer.check_legal_paths(root);
            typer.check_missing_types(root);
            if !self.typer_only {
                typer.check_cross_versions(root);
            }
            typer.check_stage_levels(root);
            self.note(&mut typer);
        }
        typer.report_post_typer_errors(typed_diags);
        let expanding = self.refused.len();
        let expanded = (!self.typer_only).then(|| self.expand(&mut typer, (typed, files), &mut pickles));
        typer.report_post_typer_errors(typed_diags);
        typer.report_refchecks_errors(!self.refused.is_empty());
        if let Some(root) = self.kept_root(&mut typer, typed, files) {
            typer.check_macro_annotated();
            typer.check_forward_refs(root);
        }
        for refusal in typer.take_exhausted_budgets(true) {
            typer.unsupported_at(Span::NONE, refusal);
        }
        self.note(&mut typer);
        self.syms = std::mem::take(&mut typer.syms);
        self.syms.end_unit(typer.u);
        typer.report_refusal_errors(&mut self.refused, expanding);
        if self.errors_first && typer.diags.has_errors() {
            return Err(Fallback::Errors(typer.diags));
        }
        if let Some(first) = self.refused.first().cloned() {
            if typer.diags.has_errors() {
                self.errors = typer.diags;
            }
            return Err(first.into());
        }
        if typer.diags.has_errors() {
            return Err(Fallback::Errors(typer.diags));
        }
        let mut diags = typer.diags;
        if !self.typer_only {
            let late = typer.late.erasure.items.iter_mut();
            late.filter(|d| d.phase == Phase::Typer).for_each(|d| d.phase = Phase::Erasure);
            diags.items.append(&mut typer.late.erasure.items);
        }
        let late = typer.late.refusals.take().and_then(|late| late.into_iter().next());
        let late_refusal = late.map(|r| (r.at, r.text));
        let dependencies = expanded.unwrap_or_default();
        let (export_diags, semanticdb) = (self.export_diags.take(), std::mem::take(&mut self.occurrences));
        let (tpd, root) = (typer.tpd, typed);
        Ok(Typed { tpd, root, diags, pickles, dependencies, semanticdb, late_refusal, export_diags })
    }

    /// Flattens the spreads of the files `at.1` of unit `at.0` not refused, adds their synthetic
    /// members, pickles them into `out`, selects package objects on packages and expands their
    /// inline calls; their dependencies and SemanticDB occurrences if asked.
    fn expand(
        &mut self,
        typer: &mut Typer,
        at: (TNodeId, &[TNodeId]),
        out: &mut Vec<Pickled>,
    ) -> Dependencies {
        let (typed, files) = at;
        if let Some(root) = self.kept_root(typer, typed, files)
            && !typer.spread_ctxs.is_empty()
        {
            typer.flatten_spreads(root);
        }
        let mut deps = self.zinc_dependencies.then(ExtractDependencies::default);
        if let (Some(deps), Some(kept)) = (&mut deps, self.kept_files(typer, files)) {
            deps.typed(typer, &kept);
        }
        if let Some(kept) = self.semanticdb.then(|| self.kept_files(typer, files)).flatten() {
            self.occurrences = crate::semanticdb::extract(typer, &kept);
        }
        typer.quote_bodies.iter().for_each(|&body| typer.tpd.keep_typer_templates(body));
        if let Some(root) = self.kept_root(typer, typed, files) {
            let lent = (&mut *typer.u, &mut typer.tpd, &mut *typer.names, &mut *typer.fresh);
            match self.synthetic_members.map_or(Ok(None), |add| add(lent, root, &typer.files)) {
                Ok(diags) => self.export_diags = diags,
                Err((at, what)) => {
                    typer.unsupported_text_at(at, what);
                    self.note(typer);
                }
            }
        }
        if let Err((at, what)) = typer.record_quote_child_annotations() {
            typer.unsupported_at(at, what);
            self.note(typer);
        }
        let mut apis = Vec::new();
        if let Some(kept) = self.kept_files(typer, files) {
            let start = crate::timings::Started::now();
            self.pickle_files(typer, &kept, out);
            self.timings.add(crate::timings::Stage::Pickling, start);
            if deps.is_some() {
                apis = ExtractApi::default().run(typer, &kept);
            }
        }
        if let Some(root) = self.kept_root(typer, typed, files) {
            typer.select_package_objects(root);
            let refusals = typer.with_inlining(false, |i| i.run_all(root));
            if let Err(at) = typer.check_copied_sums(root) {
                typer.unsupported_at(
                    at,
                    "sum Mirror of an inlined sealed class whose children inlining dropped or reordered",
                );
            }
            self.note(typer);
            self.refused.extend(refusals);
        }
        if let (Some(deps), Some(kept)) = (&mut deps, self.kept_files(typer, files)) {
            deps.inlined(typer, &kept);
        }
        deps.map(|d| Dependencies { apis, ..d.finish(typer) }).unwrap_or_default()
    }

    /// Moves the typer's refusals into `refused`.
    fn note(&mut self, typer: &mut Typer) {
        self.refused.extend(typer.take_refusals());
    }

    /// The top-level trees among `files` of the files no refusal or type error lies in, none if a
    /// refusal or type error lies in no file, or there is no such file.
    fn kept_files(&self, typer: &Typer, files: &[TNodeId]) -> Option<Vec<TNodeId>> {
        let in_file = |&Recorded { at, .. }: &Recorded| {
            (at.exists() && !at.is_in_other_source()).then(|| typer.file_of(at))
        };
        let mut refused = self.refused.iter().map(in_file).collect::<Option<Vec<usize>>>()?;
        let errors = typer.diags.items.iter().filter(|d| d.level == Level::Error);
        let error_file = |d: &Diagnostic| d.offset.map(|o| typer.files.file_at(o));
        refused.extend(errors.map(error_file).collect::<Option<Vec<usize>>>()?);
        let kept: Vec<TNodeId> =
            files.iter().copied().filter(|&f| !refused.contains(&typer.file_of(typer.tpd.span(f)))).collect();
        (!kept.is_empty()).then_some(kept)
    }

    /// `typed` if no refusal lies in its files `files`, else a package clause of the kept ones.
    fn kept_root(&self, typer: &mut Typer, typed: TNodeId, files: &[TNodeId]) -> Option<TNodeId> {
        let kept = self.kept_files(typer, files)?;
        Some(match kept.len() == files.len() {
            true => typed,
            false => root_package(typer, &kept),
        })
    }
}
