// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! dotty's migration warnings and errors about refutable patterns of definitions and generators
//! (the messages of `Checking.checkIrrefutable`).

use super::super::Typer;
use super::{RUNTIME_CHECKED, Refutable, UNCHECKED};
use crate::tpd::{TNodeId, Tree as T};
use syntax::config::{Migration, Severity, SourceVersion};
use tasty::{Kind, TypeId};

/// Reports `reason` as dotty's migration warning or error about a refutable pattern of selector
/// `sel`: of a definition if `pat_def`, as `val Some(x) = opt`, else of a generator, as
/// `for (Some(x) <- opts)`, at the pattern. Refuses an error whose types dotty may show otherwise.
pub fn warn_refutable(
    t: &mut Typer<'_>,
    reason: Refutable,
    sel: TNodeId,
    pat_def: bool,
) -> Result<(), &'static str> {
    let migration = match pat_def {
        true => Migration::ForComprehensionUncheckedPathDefs,
        false => Migration::ForComprehensionPatternWithoutCase,
    };
    let error = migration.severity(t.source_version) == Some(Severity::Error);
    let shown = |t: &mut Typer<'_>, tpe| match message_type(t, tpe) {
        Some(text) => Ok(text),
        None if error => Err("refutable pattern of a type shown otherwise"),
        None => Ok(t.u.show_user(tpe)),
    };
    let (message, usage, span) = match reason {
        Refutable::NonConforming(p, pt) => {
            let p_tpe = t.tpd.tpe(p);
            let pt = t.without_annotation(pt, UNCHECKED);
            let pt = t.without_annotation(pt, RUNTIME_CHECKED);
            let pt = if t.is_singleton(p_tpe) { pt } else { t.u.widen(pt) };
            let problem =
                if t.u.is_subtype(p_tpe, pt) { "is more specialized than" } else { "does not match" };
            let (p_text, pt_text) = (shown(t, p_tpe)?, shown(t, pt)?);
            let message =
                format!("pattern's type {p_text} {problem} the right hand side expression's type {pt_text}");
            let span = if pat_def { t.tpd.span(sel) } else { t.tpd.span(p) };
            (message, "the narrowing", span)
        }
        Refutable::Extractor(p) => {
            let message = match extractor_name(t, p) {
                Some(name) => format!("pattern binding uses refutable extractor `{name}`"),
                None => "pattern binding uses refutable extractor".to_owned(),
            };
            let span = if pat_def { t.tpd.span(p).union(t.tpd.span(sel)) } else { t.tpd.span(p) };
            (message, "this usage", span)
        }
        Refutable::Unknown => return Ok(()),
    };

    let (fix, version) = match t.source_version.is_at_least(SourceVersion::V3_8) {
        true if pat_def => ("adding `.runtimeChecked` after the expression", "3.8-migration"),
        _ if pat_def => ("adding `: @unchecked` after the expression", "3.2-migration"),
        _ => ("adding the `case` keyword before the full pattern", "3.2-migration"),
    };
    let addendum = match pat_def {
        true => "may result in a MatchError at runtime",
        false => "will result in a filtering for expression (using `withFilter`)",
    };
    let rewrite = t.rewrite_notice("This patch", version);
    let text = format!(
        "{message}\n\nIf {usage} is intentional, this can be communicated by {fix},\nwhich {addendum}.{rewrite}"
    );
    t.error_or_migration_warning(span, text, migration);
    Ok(())
}

/// Type `tpe` as dotty's messages show it, a repeated type as `T*`, a reference to a value as
/// `(x : T)`; none if it may be shown otherwise.
fn message_type(t: &mut Typer<'_>, tpe: TypeId) -> Option<String> {
    if let Some(elem) = t.repeated_elem(tpe) {
        return Some(format!("{}*", message_type(t, elem)?));
    }
    if !t.is_singleton(tpe) {
        return t.plain_text(tpe);
    }
    if let Some(text) = t.found_text(tpe) {
        return Some(text);
    }
    let value = t.term_symbol(tpe).is_some_and(|s| matches!(t.u.symbol(s).kind, Kind::Val | Kind::Param));
    let path = t.u.show_user(tpe).strip_suffix(".type")?.to_owned();
    let widened = t.u.widen(tpe);
    let shown = t.u.show_user(widened);
    (value && !path.contains('<') && is_plain_with_wildcards(&shown)).then(|| format!("({path} : {shown})"))
}

/// Whether type text `shown` has no `<` and only unbounded wildcards `?`, as `Option[?]`.
fn is_plain_with_wildcards(shown: &str) -> bool {
    let bounded =
        shown.match_indices('?').any(|(i, _)| !matches!(shown[i + 1..].chars().next(), Some(']' | ',')));
    !shown.contains('<') && !bounded
}

/// The path of the object whose extractor pattern `pat` calls, as dotty shows it.
fn extractor_name(t: &mut Typer<'_>, pat: TNodeId) -> Option<String> {
    let T::UnApply { fun, .. } = *t.tpd.tree(pat) else { return None };
    let T::Select { qualifier, .. } = *t.tpd.tree(t.tpd.meth_part(fun)) else { return None };
    path_text(t, qualifier)
}

/// Path `tree`, identifiers selected from identifiers, an identifier with the prefix of its
/// type (`Test.A` for `A`).
fn path_text(t: &mut Typer<'_>, tree: TNodeId) -> Option<String> {
    match *t.tpd.tree(tree) {
        T::Ident { name } => {
            let shown = t.u.show_user(t.tpd.tpe(tree));
            let name = t.text(name.name);
            let with_prefix = shown.strip_suffix(".type").filter(|s| s.ends_with(&format!(".{name}")));
            Some(with_prefix.unwrap_or(name).to_owned())
        }
        T::Select { qualifier, name } => {
            let prefix = path_text(t, qualifier)?;
            Some(format!("{prefix}.{}", t.text(name.name)))
        }
        _ => None,
    }
}
