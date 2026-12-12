// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Two methods of a class that match (dotty's `Checking.checkNoDoubleDeclaration`) and dotty's
//! `DoubleDefinition` (E120) for them.

use super::super::{Refusal, Typer};
use super::OverrideChecks;
use crate::namer::checks::DOUBLE_DEFINITION;
use crate::symbols::Syms;
use names::name_kinds;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::Message;
use tasty::defn::UNIT_NAME;
use tasty::{Erased, Kind, SymbolId, Type};

/// What dotty's message adds when the two methods have the same erased signature.
const TARGET_NAME_HINT: &str =
    "\n\nConsider adding a @targetName annotation to one of the conflicting definitions\nfor disambiguation.";

impl OverrideChecks {
    /// The errors dotty reports for the methods of `own`, the class's declarations, that match
    /// with the same erased parameters, as `def f(x: List[Int])` and `def f(x: List[String])`,
    /// for two values or a value and a parameterless method of one name, but for default
    /// getters once an error was reported, and for a method with default arguments overloading
    /// another with some, each at its span; refused where two of them match only once value
    /// classes are erased.
    pub fn double_definition(
        &self,
        t: &mut Typer<'_>,
        own: &[SymbolId],
    ) -> Result<Vec<(Span, Message)>, Refusal> {
        let terms = |s: &&SymbolId| matches!(t.u.symbol(**s).kind, Kind::Def | Kind::Val);
        let defs: Vec<SymbolId> = own.iter().filter(terms).copied().collect();
        for &d in &defs {
            if t.u.symbol(d).kind == Kind::Def {
                t.complete_erased_classes(d);
            }
        }
        let mut errors = Vec::new();
        let mut defaults_reported = Vec::new();
        for (k, &a) in defs.iter().enumerate() {
            for &b in &defs[..k] {
                let name = t.u.symbol(a).name.clone();
                if name != t.u.symbol(b).name {
                    continue;
                }
                let reported = !errors.is_empty() || t.diags.has_errors();
                let getter = name.contains(name_kinds::DEFAULT_GETTER);
                if self.matching_pair(t, a, b)
                    && !(getter && reported)
                    && !super::is_erroneous(t, a)
                    && !super::is_erroneous(t, b)
                {
                    let methods = [a, b].iter().all(|&m| t.u.symbol(m).kind == Kind::Def);
                    if methods && [a, b].iter().any(|&m| t.u.erased_method_value(m) != t.u.erased_method(m)) {
                        return Err(DOUBLE_DEFINITION);
                    }
                    let synthetic = t.syms.flags_of(a).is(f::SYNTHETIC);
                    let (decl, previous) = if synthetic { (b, a) } else { (a, b) };
                    errors.push(self.double_definition_error(t, decl, previous).ok_or(DOUBLE_DEFINITION)?);
                }
                let defaults = |d| defaults_reported.contains(&d);
                if !defaults(a)
                    && !defaults(b)
                    && has_default_args(&t.syms, a)
                    && has_default_args(&t.syms, b)
                {
                    errors.push(default_args_error(t, a).ok_or(DOUBLE_DEFINITION)?);
                    defaults_reported.push(a);
                }
            }
        }
        Ok(errors)
    }

    /// Whether members `a` and `b` of the class, of one name, match as dotty's
    /// `matchesSameStatic` takes them: two methods with the same erased parameters, both
    /// static or not, or two values or a value and a parameterless method.
    fn matching_pair(&self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        match (t.u.symbol(a).kind, t.u.symbol(b).kind) {
            (Kind::Def, Kind::Def) => {
                t.is_scala_static(a) == t.is_scala_static(b)
                    && t.same_member(self.site, a, b)
                    && t.u.erased_method(a).0 == t.u.erased_method(b).0
            }
            (Kind::Def, _) => t.is_nullary(a),
            (_, Kind::Def) => t.is_nullary(b),
            _ => true,
        }
    }

    /// Dotty's `DoubleDefinition` for method `decl` of the class and the method `previous` it
    /// conflicts with, at the span of `decl`; where a definition or type may be shown otherwise
    /// than dotty shows it, as `show_def` and `show_user` show it; `None` for a method without a
    /// definition tree.
    pub fn double_definition_error(
        &self,
        t: &mut Typer<'_>,
        decl: SymbolId,
        previous: SymbolId,
    ) -> Option<(Span, Message)> {
        let class = t.shown_class(self.cls);
        let (decl_shown, decl_line, span) = located_def(t, decl)?;
        let (previous_shown, previous_line, _) = located_def(t, previous)?;

        if [decl, previous].iter().any(|&m| t.u.symbol(m).kind != Kind::Def) {
            let text = format!(
                "Conflicting definitions:\n{previous_shown} in {class} at line {previous_line} and\n{decl_shown} in {class} at line {decl_line}\n"
            );
            return Some((span, super::super::errors::double_definition(text)));
        }
        let (decl_erased, previous_erased) = (t.u.erased_method(decl), t.u.erased_method(previous));
        let details = match (decl_erased.1 == previous_erased.1, erased_text(t, decl)) {
            (true, Some(erased)) => format!("have the same type {erased} after erasure.{TARGET_NAME_HINT}"),
            (true, None) => format!("have the same type after erasure.{TARGET_NAME_HINT}"),
            (false, _) => "have matching parameter types.".to_owned(),
        };
        let text = format!(
            "Conflicting definitions:\n{previous_shown} in {class} at line {previous_line} and\n{decl_shown} in {class} at line {decl_line}\n{details}"
        );
        Some((span, super::super::errors::double_definition(text)))
    }
}

/// Dotty's error for method `def`, which has default arguments, overloading another with some,
/// at the name of `def`; `None` for a method without a definition tree.
fn default_args_error(t: &mut Typer<'_>, def: SymbolId) -> Option<(Span, Message)> {
    let tree = *t.syms.def_trees.get(&def)?;
    let point = t.ast.span(tree).point();
    let described = t.syms.described(t.u, def);
    let text = format!("two or more overloaded variants of {described} have default arguments");
    Some((Span::new(point, point, point), Message { text, id: None }))
}

/// Method `def` as `show_def` shows its definition, the line of its name and its span; `None`
/// for a method without a definition tree.
fn located_def(t: &mut Typer<'_>, def: SymbolId) -> Option<(String, usize, Span)> {
    let tree = *t.syms.def_trees.get(&def)?;
    let span = t.ast.span(tree);
    let start = t.files.start(t.file_of(span));
    let line = t.ast.line(span.point(), start)?;
    Some((t.u.show_def(def), line, span))
}

/// The erased type of method `def` as dotty shows it: `(x: List, y: Int): Unit`; `None` where a
/// type is shown otherwise than by `show_user` as dotty does.
fn erased_text(t: &mut Typer<'_>, def: SymbolId) -> Option<String> {
    let (params, result) = t.u.erased_method(def);
    let names: Vec<String> =
        t.syms.param_clauses.get(&def)?.iter().flatten().map(|&p| t.u.symbol(p).name.clone()).collect();
    if names.len() != params.len() {
        return None;
    }
    let mut shown = Vec::new();
    for (name, p) in names.iter().zip(&params) {
        shown.push(format!("{name}: {}", erased_type_text(t, p)?));
    }
    let info = t.u.info(def);
    let key = first_clause_key(t, info);
    Some(format!("({key}{}): {}", shown.join(", "), erased_type_text(t, &result)?))
}

/// The keyword of the first parameter clause of method type `info`, which the erased type keeps:
/// `using ` for `(using x: Int)`, `implicit ` for `(implicit x: Int)`.
fn first_clause_key(t: &mut Typer<'_>, info: tasty::TypeId) -> &'static str {
    let info = match *t.u.ty(info) {
        Type::Poly { result, .. } => result,
        _ => info,
    };
    match *t.u.ty(info) {
        Type::Method { contextual: true, .. } => "using ",
        Type::Method { implicit: true, .. } => "implicit ",
        _ => "",
    }
}

/// Erased type `e` as dotty shows it, a class as `show_user` shows a reference to it, an array as
/// its element and `[]`.
fn erased_type_text(t: &mut Typer<'_>, e: &Erased) -> Option<String> {
    let name = match e {
        Erased::Prim(p) => p.name,
        Erased::Unit => UNIT_NAME,
        Erased::Nothing => "Nothing",
        Erased::Null => "Null",
        Erased::Class(name) if !name.contains('$') => {
            let class = t.u.class_ref(name);
            if t.u.sym_of(class).is_none() || !t.shown_as_dotty(class) {
                return None;
            }
            return Some(t.u.show_user(class));
        }
        Erased::Array(elem) => return Some(format!("{}[]", erased_type_text(t, elem)?)),
        _ => return None,
    };
    Some(name.to_owned())
}

/// Whether method `def` of the unit has a parameter with a default argument.
fn has_default_args(syms: &Syms, def: SymbolId) -> bool {
    let clauses = syms.param_clauses.get(&def);
    clauses.into_iter().flatten().flatten().any(|p| syms.flags.get(p).is_some_and(|fl| fl.is(f::HAS_DEFAULT)))
}
