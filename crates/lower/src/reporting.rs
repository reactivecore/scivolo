// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/Reporter.scala
//   compiler/src/dotty/tools/dotc/reporting/WConf.scala
//   compiler/src/dotty/tools/dotc/Run.scala
//! The warnings of a run as dotty's reporter issues them: silenced by `@nowarn`, acted on by
//! `-Wconf`, those of a category whose option is not given counted in a summary.

use crate::wconf::{Action, Filter, WConf, parse_filters};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};
use syntax::config::{Lint, Warnings};
use syntax::diag::{Category, Counted, Diagnostic, Diagnostics, Level, Nowarn, Pass, Phase, ReportedAt};
use syntax::source::{Offset, SourceFile, Sources};

/// Dotty's warning on a `@nowarn` that silences no warning, under `-Wunused:nowarn`.
const UNUSED_NOWARN: &str = "@nowarn annotation does not suppress any warnings";

/// Whether `-Wunused:nowarn` reports the `@nowarn` annotations that silence no warning: not while
/// the frontend lacks warnings dotty reports, which such an annotation may be for (#110).
const UNUSED_NOWARN_REPORTED: bool = false;

/// How a suppression was used (dotty's `Suppression` states).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Unused,
    Used,
    /// It matched a warning another suppression silenced.
    Superseded,
}

/// A `@nowarn` annotation with its filters parsed (dotty's `Suppression`).
struct Suppression<'a> {
    nowarn: &'a Nowarn,
    filters: Vec<Filter>,
    /// `@nowarn("v")`: a silenced warning is shown with its filters.
    verbose: bool,
    used: Use,
}

/// The reporting of the warnings of one run.
pub struct Reporting<'a> {
    wconf: &'a WConf,
    warnings: Warnings,
    /// The start of each file and its absolute path, as `-Wconf:src=` matches it.
    paths: Vec<(Offset, String)>,
}

/// The warnings of a category not shown and where the first was reported, which orders the
/// summaries.
struct Unshown {
    category: Category,
    counted: Counted,
    first: Option<ReportedAt>,
}

impl<'a> Reporting<'a> {
    /// Sets up the reporting of the files `sources` after `wconf` and the warning settings.
    pub fn new(wconf: &'a WConf, warnings: Warnings, sources: &[SourceFile]) -> Reporting<'a> {
        let located = Sources::new(sources).ok();
        let files = located.as_ref().map(|l| l.files().to_vec()).unwrap_or_default();
        let absolute =
            |f: &SourceFile| std::path::absolute(&f.name).map_or(f.name.clone(), |p| p.display().to_string());
        Reporting { wconf, warnings, paths: files.into_iter().map(|(at, f)| (at, absolute(f))).collect() }
    }

    /// Determines the diagnostics a run shows of `diags`: each warning silenced by the innermost
    /// `@nowarn` around it that matches, else acted on by the last `-Wconf` rule that matches, else
    /// shown, or counted if its category's option is not given; then dotty's warnings on unused
    /// `@nowarn` and the summaries of the counted ones (dotty's `issueIfNotSuppressed`,
    /// `Run.suppressions`, `summarizeUnreportedWarnings`). Verbose warnings are shown as plain ones.
    pub fn issued(&self, diags: Diagnostics) -> Diagnostics {
        let Diagnostics { mut items, nowarns } = diags;
        let mut invalid = Diagnostics::default();
        let mut suppressions: Vec<Suppression> =
            nowarns.iter().map(|n| suppression(n, &mut invalid)).collect();
        suppressions.sort_by_key(|s| std::cmp::Reverse(s.nowarn.range.0));
        invalid.items.into_iter().for_each(|d| self.insert_typed(d, &mut items));
        let mut out = Diagnostics::default();
        let mut unshown: Vec<Unshown> = Vec::new();
        for d in items {
            if d.level == Level::Warning && !self.nowarn_shows(&d, &mut suppressions) {
                continue;
            }
            self.issue(d, &mut out, &mut unshown);
        }
        if UNUSED_NOWARN_REPORTED && !out.has_errors() && self.warnings.lints.has(Lint::UnusedNowarn) {
            for mut d in unused_nowarns(&suppressions).items {
                d.phase = Phase::RunEnd;
                self.issue(d, &mut out, &mut Vec::new());
            }
        }
        for Unshown { counted, first, .. } in unshown {
            let mut summary = Diagnostics::default();
            summary.warning_unpositioned(summary_text(counted.option, counted.warnings.values().sum()));
            let mut summary = summary.items.remove(0);
            summary.counted = Some(counted);
            (summary.phase, summary.reported) = (Phase::RunEnd, first);
            self.issue(summary, &mut out, &mut Vec::new());
        }
        out
    }

    /// Inserts `d`, on a `@nowarn` filter, among the diagnostics `items` behind those of typing its
    /// file, which reads the annotation.
    fn insert_typed(&self, mut d: Diagnostic, items: &mut Vec<Diagnostic>) {
        let typed = d.offset.and_then(|at| self.paths.iter().rposition(|&(start, _)| start <= at));
        let typed = ReportedAt { pass: Pass::Typer, file: typed.unwrap_or(0) };
        d.reported = Some(typed);
        let is_later = |o: &Diagnostic| match o.reported {
            _ if o.phase != Phase::Typer => true,
            Some(at) => (at.pass, at.file) > (typed.pass, typed.file),
            None => o.offset.is_some(),
        };
        let at = items.iter().position(is_later).unwrap_or(items.len());
        items.insert(at, d);
    }

    /// Whether warning `d` is shown after the `@nowarn` annotations `suppressions`, innermost
    /// first; marks them used (dotty's `nowarnAction`).
    fn nowarn_shows(&self, d: &Diagnostic, suppressions: &mut [Suppression]) -> bool {
        if d.offset.is_none() {
            return true;
        }
        let path = self.path(d);
        let matches =
            |s: &Suppression| d.in_nowarn(s.nowarn.range) && s.filters.iter().all(|f| f.matches(d, path));
        let mut matching = suppressions.iter_mut().filter(|s| matches(s));
        let Some(first) = matching.next() else { return true };
        first.used = Use::Used;
        let verbose = first.verbose;
        matching.filter(|s| s.used != Use::Used).for_each(|s| s.used = Use::Superseded);
        verbose
    }

    /// Issues `d` into `out` after the `-Wconf` rules, or counts it in `unshown` (dotty's
    /// `issueUnconfigured`).
    fn issue(&self, mut d: Diagnostic, out: &mut Diagnostics, unshown: &mut Vec<Unshown>) {
        if d.level != Level::Warning {
            out.items.push(d);
            return;
        }
        match self.wconf.action(&d, self.path(&d)) {
            Some(Action::Silent) => return,
            Some(Action::Error) => d.level = Level::Error,
            Some(Action::Info) => d.level = Level::Info,
            Some(Action::Warning | Action::Verbose) => {}
            None => {
                if let Some(c) = d.category.filter(|&c| !self.warnings.shows(c)) {
                    let known = unshown.iter().position(|k| k.category == c);
                    let at = known.unwrap_or_else(|| {
                        let counted =
                            Counted { option: c.option().unwrap_or_default(), warnings: Default::default() };
                        unshown.push(Unshown { category: c, counted, first: d.reported });
                        unshown.len() - 1
                    });
                    *unshown[at].counted.warnings.entry(hash_of(&d)).or_default() += 1;
                    return;
                }
            }
        }
        out.items.push(d);
    }

    /// Finds the path of the file of `d`, `""` without a position.
    fn path(&self, d: &Diagnostic) -> &str {
        let Some(at) = d.offset else { return "" };
        let file = self.paths.iter().rev().find(|(start, _)| *start <= at);
        file.map_or("", |(_, p)| p.as_str())
    }
}

/// Parses the filter of `nowarn`, a warning on it into `invalid` if it does not parse (dotty's
/// `registerNowarn`).
fn suppression<'a>(nowarn: &'a Nowarn, invalid: &mut Diagnostics) -> Suppression<'a> {
    let (filters, verbose) = match nowarn.filter.as_deref() {
        Some("") => (vec![Filter::Any], false),
        Some("none") | None => (vec![Filter::None], false),
        Some("verbose" | "v") => (vec![Filter::Any], true),
        Some(conf) => match parse_filters(conf) {
            Ok(filters) => (filters, false),
            Err(errors) => {
                invalid.warning(nowarn.filter_at, format!("Invalid message filter\n{}", errors.join("\n")));
                (vec![Filter::None], false)
            }
        },
    };
    Suppression { nowarn, filters, verbose, used: Use::Unused }
}

/// Reports the suppressions that silenced no warning, but those whose annotation another one
/// used and those whose filter matches nothing (dotty's `runFinished`).
fn unused_nowarns(suppressions: &[Suppression]) -> Diagnostics {
    let mut out = Diagnostics::default();
    let mut in_order: Vec<&Suppression> = suppressions.iter().collect();
    in_order.sort_by_key(|s| s.nowarn.annotation.0);
    for s in &in_order {
        let duplicate =
            in_order.iter().any(|o| o.used == Use::Used && o.nowarn.annotation == s.nowarn.annotation);
        if s.used == Use::Used || duplicate || matches!(s.filters[..], [Filter::None]) {
            continue;
        }
        let more = if s.used == Use::Superseded { " but matches a diagnostic" } else { "" };
        let (start, end) = s.nowarn.annotation;
        out.warning_at(start, end, start, format!("{UNUSED_NOWARN}{more}"));
    }
    out
}

/// Hashes the position and message of `d`, alike in every process of a run.
fn hash_of(d: &Diagnostic) -> u64 {
    let mut hasher = FxHasher::default();
    (d.offset, &d.message).hash(&mut hasher);
    hasher.finish()
}

/// Words dotty's summary of `n` warnings counted that `option` shows.
pub fn summary_text(option: &str, n: usize) -> String {
    let name = option.trim_start_matches('-');
    match n {
        1 => format!("there was 1 {name} warning; re-run with {option} for details"),
        _ => format!("there were {n} {name} warnings; re-run with {option} for details"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Reporting, suppression, unused_nowarns};
    use crate::wconf::WConf;
    use syntax::diag::{Diagnostics, Nowarn};

    #[test]
    fn reports_unused_nowarns_as_dotty() {
        let nowarn = |filter: &str, at| Nowarn {
            annotation: (at, at + 7),
            range: (at, 20),
            filter: Some(filter.into()),
            filter_at: at + 8,
        };
        let nowarns = [nowarn("", 2), nowarn("msg=inside", 3), nowarn("msg=nothing", 4), nowarn("none", 5)];
        let mut invalid = Diagnostics::default();
        let mut suppressions: Vec<_> = nowarns.iter().rev().map(|n| suppression(n, &mut invalid)).collect();
        let mut warned = Diagnostics::default();
        warned.warning_at(10, 12, 10, "inside");
        let wconf = WConf::default();
        let reporting = Reporting::new(&wconf, Default::default(), &[]);
        assert!(!reporting.nowarn_shows(&warned.items[0], &mut suppressions));
        let unused = unused_nowarns(&suppressions);
        let shown: Vec<_> = unused.items.iter().map(|d| (d.offset, d.message.as_str())).collect();
        assert_eq!(
            shown,
            [
                (Some(2), "@nowarn annotation does not suppress any warnings but matches a diagnostic"),
                (Some(4), "@nowarn annotation does not suppress any warnings")
            ]
        );
    }
}
