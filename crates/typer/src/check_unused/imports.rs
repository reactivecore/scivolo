// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The imports of a source file: their scopes, which of them may be reported, and the warnings
//! on their unused selectors (dotty's `RefInfos.register` of an `Import`, `checkImports`).

use super::{CheckUnused, Scope};
use crate::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::Span;
use syntax::diag::{Diagnostics, ErrorMessageId, Message, MessageId, Phase};
use tasty::TypeId;

/// The package whose imports make dotty drop the checks of a file (`isCompiletimeTesting`).
const COMPILETIME_TESTING: &str = "scala.compiletime.testing";

/// What an import selector imports.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SelectorKind {
    /// `name` or `name as rename`.
    Named,
    /// `*`, or `given` with or without a bound.
    Wildcard { given: bool },
    /// `name as _`.
    Unimport,
}

#[derive(Clone)]
pub struct Selector {
    pub span: Span,
    pub kind: SelectorKind,
    pub name: String,
    pub rename: String,
    /// The type of the bound of `given T`.
    pub bound: Option<TypeId>,
    /// The selector as dotty prints it, `Map as M` or `given T`.
    pub text: String,
}

/// A selector to report if unused: where it is, and the import of it alone as dotty prints it
/// (`collection.mutable.{Map as M}`), which `-Wconf:origin=` matches.
pub struct Warnable {
    pub span: Span,
    pub origin: String,
}

/// An import: the type of its path and its selectors.
pub struct Import {
    pub qual: TypeId,
    pub selectors: Vec<Selector>,
}

impl CheckUnused {
    /// Opens the scope of import `t`; on the trees as typed, records its selectors to report if
    /// unused unless it is in an inline method or expansion, is a language import or synthetic,
    /// as one of an enum's cases; an import of `scala.compiletime.testing` drops the file's report.
    pub fn open_import(&mut self, typer: &mut Typer, t: TNodeId) {
        let T::Import { expr, selectors, .. } = *typer.tpd.tree(t) else { return };
        let Some(qual) = typer.tpd.get(expr).tpe else { return };
        let selectors = typer.tpd.items(selectors).to_vec();
        let selectors: Vec<Selector> = selectors.into_iter().filter_map(|s| selector(typer, s)).collect();
        let span = typer.tpd.span(t);
        let site = typer.import_site(qual);
        if site.is_some_and(|s| typer.u.full_name(s) == COMPILETIME_TESTING) {
            self.nullified = true;
        }
        let warnable = self.registering
            && span.is_source_derived()
            && self.is_user_code(span)
            && self.inliners == 0
            && !typer.is_language_import(qual);
        if warnable {
            let path = path_text(typer, expr);
            self.warnable
                .extend(selectors.iter().map(|s| Warnable { span: s.span, origin: origin(&path, s) }));
        }
        self.imports.push(Import { qual, selectors });
        self.scopes.push(Scope::Import(self.imports.len() - 1));
    }

    /// Warns about each selector of a reported import no reference resolved to, in the order of
    /// their positions, as dotty's phase after the pattern matcher (dotty's `checkImports` and
    /// `UnusedSymbol.imports`).
    pub fn report_imports(&self, typer: &mut Typer) {
        let mut unused: Vec<&Warnable> =
            self.warnable.iter().filter(|w| !self.used.contains(&(w.span.start(), w.span.end()))).collect();
        unused.sort_by_key(|w| w.span.point());
        let id = MessageId { code: ErrorMessageId::UnusedSymbol, kind: "Unused Symbol", explained: false };
        let mut warnings = Diagnostics::default();
        for w in unused {
            let message = Message { text: "unused import".into(), id: Some(id) };
            warnings.warning_at(w.span.start(), w.span.end(), w.span.point(), message);
            warnings.items.last_mut().expect("just reported").origin = Some(w.origin.clone());
        }
        warnings.items.iter_mut().for_each(|d| d.phase = Phase::PatternMatcher);
        typer.late.erasure.items.append(&mut warnings.items);
    }
}

/// The selector typed import selector `s` is.
fn selector(typer: &Typer, s: TNodeId) -> Option<Selector> {
    let T::ImportSelector { imported, renamed, bound } = *typer.tpd.tree(s) else { return None };
    let name_of = |t: TNodeId| match *typer.tpd.tree(t) {
        T::Ident { name } => Some(typer.text(name.name).to_owned()),
        _ => None,
    };
    let name = name_of(imported)?;
    let rename = renamed.and_then(name_of).unwrap_or_else(|| name.clone());
    let kind = match () {
        _ if name == nme::WILDCARD || name.is_empty() => SelectorKind::Wildcard { given: name.is_empty() },
        _ if rename == nme::WILDCARD => SelectorKind::Unimport,
        _ => SelectorKind::Named,
    };
    let id = match kind {
        SelectorKind::Wildcard { given: true } => "given".to_owned(),
        SelectorKind::Wildcard { given: false } => "*".to_owned(),
        _ => name.clone(),
    };
    let renamed = if rename != name { format!(" as {rename}") } else { String::new() };
    let bound_text = bound.map(|b| path_text(typer, b)).filter(|b| !b.is_empty());
    let bound_text = bound_text.map(|b| format!(" {b}")).unwrap_or_default();
    let text = format!("{id}{renamed}{bound_text}");
    let bound = bound.and_then(|b| typer.tpd.get(b).tpe);
    Some(Selector { span: typer.tpd.span(s), kind, name, rename, bound, text })
}

/// The import of selector `s` alone from `path`, as dotty prints it (dotty's `importText`).
fn origin(path: &str, s: &Selector) -> String {
    match s.text.contains(' ') {
        true => format!("{path}.{{{}}}", s.text),
        false => format!("{path}.{}", s.text),
    }
}

/// The path tree `t` is, as written: identifiers separated by dots.
fn path_text(typer: &Typer, t: TNodeId) -> String {
    match *typer.tpd.tree(t) {
        T::Ident { name } => typer.text(name.name).to_owned(),
        T::Select { qualifier, name } => format!("{}.{}", path_text(typer, qualifier), typer.text(name.name)),
        T::This { .. } => "this".to_owned(),
        _ => String::new(),
    }
}
