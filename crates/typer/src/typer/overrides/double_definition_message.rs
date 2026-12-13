// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/core/Signature.scala
//! dotty's `DoubleDefinition` (E120) for two members of a class that match.

use super::super::Typer;
use super::OverrideChecks;
use super::override_kinds::definition_span;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::Message;
use tasty::defn::UNIT_NAME;
use tasty::{Erased, Kind, SymbolId, Type};

/// What dotty's message adds when the two methods have the same erased signature.
const TARGET_NAME_HINT: &str =
    "\n\nConsider adding a @targetName annotation to one of the conflicting definitions\nfor disambiguation.";

impl OverrideChecks {
    /// Makes dotty's `DoubleDefinition` for member `decl`, of the class or inherited, and the
    /// member `previous` it conflicts with; where a definition or type may be shown otherwise than
    /// dotty shows it, as `show_def` and `show_user` show it.
    pub fn double_definition_error(&self, t: &mut Typer<'_>, decl: SymbolId, previous: SymbolId) -> Message {
        let (owner, previous_owner) = (t.u.symbol(decl).owner, t.u.symbol(previous).owner);
        let clash = if owner == previous_owner {
            "Conflicting definitions"
        } else if owner == Some(self.cls) {
            "Name clash between defined and inherited member"
        } else {
            "Name clash between inherited members"
        };
        let details = details(t, decl, previous);
        let (decl, previous) = (located_def(t, decl), located_def(t, previous));
        super::super::errors::double_definition(format!("{clash}:\n{previous} and\n{decl}\n{details}"))
    }

    /// Determines the span of the definition of `decl` or of the export selector that defines it,
    /// that of the class for a member without one.
    pub fn decl_span(&self, t: &Typer<'_>, decl: SymbolId) -> Span {
        definition_span(t, decl).unwrap_or(self.span)
    }
}

/// The last line of dotty's `DoubleDefinition` for `decl` and `previous`, which have the same
/// erased parameters, by how their signatures match (`Signature.matchDegree`): none unless both
/// are methods other than accessors; the erased type of `decl` if both have term parameters and
/// their results are erased alike or neither has, with a hint unless one has a `@targetName`;
/// else `neither has parameters.` if just one has no parameters at all, else `have matching
/// parameter types.`.
fn details(t: &mut Typer<'_>, decl: SymbolId, previous: SymbolId) -> String {
    let real = |t: &Typer<'_>, m| t.u.symbol(m).kind == Kind::Def && !t.syms.flags_of(m).is(f::ACCESSOR);
    if !real(t, decl) || !real(t, previous) {
        return String::new();
    }
    let shape = |t: &mut Typer<'_>, m| {
        let info = t.u.info(m);
        let (poly, under) = match *t.u.ty(info) {
            Type::Poly { result, .. } => (true, result),
            _ => (false, info),
        };
        let no_result = !matches!(*t.u.ty(under), Type::Method { .. });
        (no_result, no_result && !poly)
    };
    let ((a, plain_a), (b, plain_b)) = (shape(t, decl), shape(t, previous));
    let same_result = a && b || !a && !b && t.u.erased_method(decl).1 == t.u.erased_method(previous).1;
    if !same_result {
        return match plain_a != plain_b {
            true => "neither has parameters.".to_owned(),
            false => "have matching parameter types.".to_owned(),
        };
    }
    let targeted = [decl, previous].iter().any(|&m| t.u.symbol(m).target.is_some());
    let hint = if targeted { "" } else { TARGET_NAME_HINT };
    let name = if t.u.symbol(decl).name == t.u.symbol(previous).name { "" } else { " name and" };
    match erased_text(t, decl) {
        Some(erased) => format!("have the same{name} type {erased} after erasure.{hint}"),
        None => format!("have the same{name} type after erasure.{hint}"),
    }
}

/// Shows member `def` with its owner and, if the unit defines it, the line of its name, as
/// `def f: Int in class A at line 2`.
fn located_def(t: &mut Typer<'_>, def: SymbolId) -> String {
    let owner = t.u.symbol(def).owner;
    let owner = owner.map(|o| t.shown_from(o).unwrap_or_else(|| t.shown_class(o))).unwrap_or_default();
    let line = t.syms.def_trees.get(&def).and_then(|&tree| {
        let span = t.ast.span(tree);
        t.ast.line(span.point(), t.files.start(t.file_of(span)))
    });
    let line = line.map(|l| format!(" at line {l}")).unwrap_or_default();
    format!("{} in {owner}{line}", t.u.show_def(def))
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
