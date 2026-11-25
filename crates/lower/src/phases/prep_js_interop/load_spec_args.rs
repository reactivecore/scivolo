// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//! The arguments of `@JSGlobal` and `@JSImport` as this run typed them (dotty's
//! `argumentConstantString`).

use crate::Lower;
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::{SymbolId, Type};
use typer::tpd::Tree;

/// The module `JSImport.Namespace`, the name an `@JSImport` gives to import a whole module.
const JS_IMPORT_NAMESPACE: &str = "scala.scalajs.js.annotation.JSImport$.Namespace";

/// What an argument of a load spec annotation is.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadSpecValue {
    /// A string constant: a literal or a constant `final val` such as `JSImport.Default`.
    String(String),
    /// The object `JSImport.Namespace`.
    Namespace,
    /// Anything else.
    Other,
}

/// An argument of a load spec annotation at its span.
pub struct LoadSpecArg {
    pub value: LoadSpecValue,
    pub span: Span,
}

/// A load spec annotation of a definition at its span.
pub struct LoadSpecAnnotation {
    pub span: Span,
    pub args: Vec<LoadSpecArg>,
}

impl LoadSpecAnnotation {
    /// Gives the string constant argument `i`, if it is one (dotty's `argumentConstantString`).
    pub fn string(&self, i: usize) -> Option<&str> {
        match &self.args.get(i)?.value {
            LoadSpecValue::String(s) => Some(s),
            _ => None,
        }
    }
}

/// Reads the annotation of the class with full name `full` on `sym` as this run typed it; `None`
/// if this run typed none.
pub fn load_spec_annotation(l: &mut Lower, sym: SymbolId, full: &str) -> Option<LoadSpecAnnotation> {
    annotations_of(l, sym, &[full]).into_iter().next().map(|(_, a)| a)
}

/// Reads the annotations of the classes with full names `fulls` on `sym` as this run typed them,
/// in their order, each with the index of its class in `fulls`.
pub fn annotations_of(l: &mut Lower, sym: SymbolId, fulls: &[&str]) -> Vec<(usize, LoadSpecAnnotation)> {
    let mut out = Vec::new();
    for annot in l.tpd.annotations(sym).to_vec() {
        let Some(class) = l.u.class_symbol(l.tpd.tpe(annot)) else { continue };
        let full = l.u.full_name(class);
        let Some(i) = fulls.iter().position(|f| *f == full) else { continue };
        let span = l.tpd.span(annot);
        let args = match *l.tpd.tree(annot) {
            Tree::Apply { args, .. } => l.tpd.items(args).to_vec(),
            _ => Vec::new(),
        };
        let args =
            args.into_iter().map(|a| LoadSpecArg { value: value(l, a), span: l.tpd.span(a) }).collect();
        out.push((i, LoadSpecAnnotation { span, args }));
    }
    out
}

/// Determines the span of the annotation of the class with full name `full` on `sym` as this run
/// typed it, else `at`.
pub fn annotation_span(l: &mut Lower, sym: SymbolId, full: &str, at: Span) -> Span {
    load_spec_annotation(l, sym, full).map_or(at, |a| a.span)
}

/// Determines what annotation argument `arg` is.
fn value(l: &mut Lower, arg: typer::tpd::TNodeId) -> LoadSpecValue {
    if let Tree::Literal { value: Constant::String(s) } = l.tpd.tree(arg) {
        return String::from_utf16(s).map_or(LoadSpecValue::Other, LoadSpecValue::String);
    }
    if l.tpd.sym(arg).is_some_and(|s| l.u.full_name(s) == JS_IMPORT_NAMESPACE) {
        return LoadSpecValue::Namespace;
    }
    let mut t = l.tpd.tpe(arg);
    loop {
        if let Type::Str(n) = *l.u.ty(t) {
            return LoadSpecValue::String(l.u.name(n).to_owned());
        }
        match l.u.widen_once(t) {
            Some(w) if w != t => t = w,
            _ => return LoadSpecValue::Other,
        }
    }
}
