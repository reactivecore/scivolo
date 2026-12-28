//! What follows typing a unit: annotations, type variables, synthetic members, inline calls and
//! the checks after them.

use crate::inlining::Lent;
use crate::pickle::Pickled;
use crate::sbt::{Dependencies, ExtractApi, ExtractDependencies};
use crate::tpd::TNodeId;
use crate::{Fallback, Typed, Units};
use crate::{SourceFiles, Typer};
use syntax::ast::Span;
use syntax::diag::Phase;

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
    /// Completes typed unit `typed` of source files `files`: its annotations, type variables,
    /// synthetic members and inline calls. Each stage runs on the files no refusal lies in so far,
    /// so that the refusals of all files are collected, and not at all after type errors or a
    /// refusal in no file.
    pub fn finish(&mut self, mut typer: Typer, typed: TNodeId, files: &[TNodeId]) -> Result<Typed, Fallback> {
        let mut pickles = Vec::new();
        self.outlines.clear();
        typer.report_cyclic_base_type(Span::NONE);
        typer.refuse_untyped_cycle();
        typer.check_val_parameter_overrides(0);
        self.note(&mut typer);
        typer.typed_annotations();
        typer.check_static_members();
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
        typer.agree_on_names(self.file_group, self.names_exchange);
        typer.renumber_uniques();
        self.note(&mut typer);
        self.suspend_readers(&mut typer, files);
        let typed_diags = typer.diags.items.len();
        let mut unused = crate::check_unused::UnusedChecks::default();
        let mut late_checks = typed_diags..typed_diags;
        if !typer.diags.has_errors()
            && let Some(root) = self.kept_root(&mut typer, typed, files)
        {
            typer.check_variances(root);
            typer.check_applied_types(root);
            typer.check_poly_function_types(root);
            typer.check_legal_paths(root);
            typer.check_missing_types(root);
            let late = !self.typer_only && !self.stops_after_inlining;
            if late && !typer.diags.has_errors() && typer.late.post_typer.is_empty() {
                late_checks.start = typer.diags.items.len();
                typer.check_cross_versions(root);
                typer.check_looping_implicits(root);
                late_checks.end = typer.diags.items.len();
            }
            typer.check_stage_levels(root);
            if let Some(kept) = self.kept_files(&typer, files) {
                unused = typer.check_unused(&kept);
            }
            self.note(&mut typer);
        }
        typer.report_post_typer_errors(typed_diags);
        let (expanding, own_suspensions) = (self.refused.len(), self.suspend_own_files(self.refused.len()));
        let expanded = (!self.typer_only).then(|| self.expand(&mut typer, (typed, files), &mut pickles));
        typer.report_post_typer_errors(typed_diags);
        if typer.diags.items[late_checks.end..].iter().any(|d| d.level == syntax::diag::Level::Error) {
            typer.diags.items.drain(late_checks);
        }
        typer.report_refchecks_errors(self.suspended_files(&typer));
        if let Some(root) = self.kept_root(&mut typer, typed, files) {
            typer.check_macro_annotated();
            typer.check_forward_refs(root);
            typer.report_unused(unused);
        }
        for refusal in typer.take_exhausted_budgets(true) {
            typer.unsupported_at(Span::NONE, refusal);
        }
        typer.suspend_left_out_references();
        self.note(&mut typer);
        self.syms = std::mem::take(&mut typer.syms);
        self.syms.end_unit(typer.u);
        typer.report_refusal_errors(&mut self.refused, expanding);
        if self.errors_first && typer.diags.has_errors() {
            return Err(Fallback::Errors(typer.diags));
        }
        let (root, suspended) = match own_suspensions {
            true => self.without_suspended(&mut typer, typed, files),
            false => (typed, Vec::new()),
        };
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
            let (late, stop) = (&mut typer.late.erasure.items, self.stops_after_inlining);
            late.iter_mut().filter(|d| d.phase == Phase::Typer).for_each(|d| d.phase = Phase::Erasure);
            late.retain(|d| !stop || d.phase != Phase::PatternMatcher);
            diags.items.append(late);
        }
        let late = typer.late.refusals.take().and_then(|late| late.into_iter().next());
        let late_refusal = late.map(|r| (r.at, r.text));
        let dependencies = expanded.unwrap_or_default();
        let semanticdb = std::mem::take(&mut self.occurrences);
        let (tpd, outlines) = (typer.tpd, std::mem::take(&mut self.outlines));
        Ok(Typed { tpd, root, diags, pickles, dependencies, semanticdb, late_refusal, suspended, outlines })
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
        self.add_synthetic_members(typer, typed, files);
        if let Err((at, what)) = typer.record_quote_child_annotations() {
            typer.unsupported_at(at, what);
            self.note(typer);
        }
        let mut apis = Vec::new();
        let pickled = self.kept_files(typer, files);
        if let Some(kept) = &pickled {
            let start = crate::timings::Started::now();
            self.pickle_files(typer, kept, out);
            self.timings.add(crate::timings::Stage::Pickling, start);
            if deps.is_some() {
                apis = ExtractApi::default().run(typer, kept);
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
        let expanded = self.kept_root(typer, typed, files);
        expanded.into_iter().for_each(|root| typer.check_type_tests(root, !self.stops_after_inlining));
        let kept = self.files_left(typer, files);
        if let (Some(pickled), Some(kept)) = (&pickled, &kept) {
            let left_out: Vec<TNodeId> = pickled.iter().copied().filter(|f| !kept.contains(f)).collect();
            self.forget_left_out(typer, &left_out, (out, &mut apis), deps.as_mut());
        }
        if let (Some(deps), Some(kept)) = (&mut deps, kept) {
            deps.inlined(typer, &kept);
        }
        deps.map(|d| Dependencies { apis, ..d.finish(typer) }).unwrap_or_default()
    }

    /// Adds the synthetic members of the files of unit `typed` among `files` no refusal lies in.
    fn add_synthetic_members(&mut self, typer: &mut Typer, typed: TNodeId, files: &[TNodeId]) {
        let Some(root) = self.kept_root(typer, typed, files) else { return };
        let lent = (&mut *typer.u, &mut typer.tpd, &mut *typer.names, &mut *typer.fresh);
        if let Err((at, what)) = self.synthetic_members.add(lent, root, &typer.files) {
            typer.unsupported_text_at(at, what);
            self.note(typer);
        }
    }

    /// Moves the typer's refusals into `refused`.
    fn note(&mut self, typer: &mut Typer) {
        self.refused.extend(typer.take_refusals());
    }
}
