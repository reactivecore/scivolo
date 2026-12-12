// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//! The arguments of `@JSGlobal` and `@JSImport` as this run typed them (dotty's
//! `argumentConstantString`).

use crate::Lower;
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::{SymbolId, Type};
use typer::tpd::{Mark, Tree};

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
    /// Whether its type derives from `String`.
    pub is_string: bool,
    /// Whether it refers to a static, stable member: a `val` or object of static objects.
    pub static_stable: bool,
    /// The symbol it refers to, if any.
    pub sym: Option<SymbolId>,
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

/// Reads the annotations of the classes with full names `fulls` its source writes on `sym` as
/// this run typed them, in their order, each with the index of its class in `fulls`.
pub fn annotations_of(l: &mut Lower, sym: SymbolId, fulls: &[&str]) -> Vec<(usize, LoadSpecAnnotation)> {
    let mut out = Vec::new();
    for annot in l.tpd.annotations(sym).to_vec() {
        if l.tpd.has_mark(annot, Mark::InternalAnnotation) {
            continue;
        }
        let Some(class) = l.u.class_symbol(l.tpd.tpe(annot)) else { continue };
        let full = l.u.full_name(class);
        let Some(i) = fulls.iter().position(|f| *f == full) else { continue };
        let span = l.tpd.span(annot);
        let args = match *l.tpd.tree(annot) {
            Tree::Apply { args, .. } => l.tpd.items(args).to_vec(),
            _ => Vec::new(),
        };
        let args = args.into_iter().map(|a| argument(l, a)).collect();
        out.push((i, LoadSpecAnnotation { span, args }));
    }
    out
}

/// Determines the span of the annotation of the class with full name `full` on `sym` as this run
/// typed it, else `at`.
pub fn annotation_span(l: &mut Lower, sym: SymbolId, full: &str, at: Span) -> Span {
    load_spec_annotation(l, sym, full).map_or(at, |a| a.span)
}

/// Reads annotation argument `a`.
fn argument(l: &mut Lower, a: typer::tpd::TNodeId) -> LoadSpecArg {
    let string = l.u.class_ref(tasty::defn::STRING);
    let is_string = l.u.is_subtype(l.tpd.tpe(a), string);
    let sym = l.tpd.sym(a);
    let static_stable = sym.is_some_and(|s| {
        let sym = l.u.symbol(s);
        let stable = sym.kind == tasty::Kind::Val && !sym.flags.has(tasty::tags::MUTABLE);
        let owner = sym.owner;
        stable && (owner.is_some_and(|o| l.u.is_static_owner(o)) || l.u.is_static_module(s))
    });
    LoadSpecArg { value: value(l, a), span: l.tpd.span(a), is_string, static_stable, sym }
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
