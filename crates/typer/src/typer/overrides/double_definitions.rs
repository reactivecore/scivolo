// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Two methods of a class that match (dotty's `Checking.checkNoDoubleDeclaration`) and dotty's
//! `DoubleDefinition` (E120) for them.

use super::super::shown_types::is_concrete_part;
use super::super::{Refusal, Typer};
use super::OverrideChecks;
use crate::symbols::Syms;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::Message;
use tasty::{Erased, Kind, SymbolId, Type};

/// The modifiers dotty's message shows in front of a definition, which it does not show here.
const SHOWN_MODIFIERS: f::FlagSet = f::PRIVATE
    .or(f::PROTECTED)
    .or(f::OVERRIDE)
    .or(f::FINAL)
    .or(f::IMPLICIT)
    .or(f::GIVEN)
    .or(f::INLINE)
    .or(f::TRANSPARENT)
    .or(f::INFIX)
    .or(f::ERASED)
    .or(f::EXTENSION_METHOD)
    .or(f::MACRO);

/// The refusal of two matching methods whose message is not certain.
const DOUBLE_DEFINITION: Refusal = Refusal::gap("double definition");

/// What dotty's message adds when the two methods have the same erased signature.
const TARGET_NAME_HINT: &str =
    "\n\nConsider adding a @targetName annotation to one of the conflicting definitions\nfor disambiguation.";

impl OverrideChecks {
    /// The errors dotty reports for the methods of `own`, the class's declarations, that match
    /// with the same erased parameters, as `def f(x: List[Int])` and `def f(x: List[String])`,
    /// each at its span; refused where two of them may not be defined together and the message
    /// is not certain, or where both have default arguments.
    pub fn double_definition(
        &self,
        t: &mut Typer<'_>,
        own: &[SymbolId],
    ) -> Result<Vec<(Span, Message)>, Refusal> {
        let defs: Vec<SymbolId> = own.iter().copied().filter(|&d| t.u.symbol(d).kind == Kind::Def).collect();
        defs.iter().for_each(|&d| t.complete_erased_classes(d));
        let mut errors = Vec::new();
        for (k, &a) in defs.iter().enumerate() {
            for &b in &defs[..k] {
                if t.u.symbol(a).name != t.u.symbol(b).name {
                    continue;
                }
                if t.is_scala_static(a) == t.is_scala_static(b)
                    && t.same_member(self.site, a, b)
                    && t.u.erased_method(a).0 == t.u.erased_method(b).0
                    && !super::is_erroneous(t, a)
                    && !super::is_erroneous(t, b)
                {
                    if [a, b].iter().any(|&m| t.u.erased_method_value(m) != t.u.erased_method(m)) {
                        return Err(DOUBLE_DEFINITION);
                    }
                    let synthetic = t.syms.flags_of(a).is(f::SYNTHETIC);
                    let (decl, previous) = if synthetic { (b, a) } else { (a, b) };
                    errors.push(self.double_definition_error(t, decl, previous).ok_or(DOUBLE_DEFINITION)?);
                }
                if has_default_args(&t.syms, a) && has_default_args(&t.syms, b) {
                    return Err(Refusal::gap("overloads with default arguments"));
                }
            }
        }
        Ok(errors)
    }

    /// Dotty's `DoubleDefinition` for method `decl` of the class and the method `previous` it
    /// conflicts with, at the span of `decl`; `None` where the message is not certain.
    pub fn double_definition_error(
        &self,
        t: &mut Typer<'_>,
        decl: SymbolId,
        previous: SymbolId,
    ) -> Option<(Span, Message)> {
        let class = t.shown_class(self.cls);
        if t.u.symbol(self.cls).name.contains('$') && !t.u.is_module_class(self.cls) {
            return None;
        }
        let (decl_shown, decl_line, span) = located_def(t, decl)?;
        let (previous_shown, previous_line, _) = located_def(t, previous)?;

        let (decl_erased, previous_erased) = (t.u.erased_method(decl), t.u.erased_method(previous));
        let details = match decl_erased.1 == previous_erased.1 {
            true => format!("have the same type {} after erasure.{TARGET_NAME_HINT}", erased_text(t, decl)?),
            false => "have matching parameter types.".to_owned(),
        };
        let text = format!(
            "Conflicting definitions:\n{previous_shown} in {class} at line {previous_line} and\n{decl_shown} in {class} at line {decl_line}\n{details}"
        );
        Some((span, super::super::errors::double_definition(text)))
    }
}

/// Method `def` as dotty's message shows its definition, the line of its name and its span;
/// `None` for a method with modifiers dotty shows, without parameters, or whose types `show_user`
/// may not show as dotty does.
fn located_def(t: &mut Typer<'_>, def: SymbolId) -> Option<(String, usize, Span)> {
    let clauses = t.syms.param_clauses.get(&def)?;
    if clauses.is_empty() || t.syms.flags_of(def).is_one_of(SHOWN_MODIFIERS) {
        return None;
    }
    let tree = *t.syms.def_trees.get(&def)?;
    let span = t.ast.span(tree);
    let start = t.files.start(t.file_of(span));
    let line = t.ast.line(span.point(), start)?;

    let info = t.u.info(def);
    for part in t.type_parts(info) {
        if !shown_as_dotty_in(t, part, def) {
            return None;
        }
    }
    Some((t.u.show_def(def), line, span))
}

/// Whether `show_def` shows `part` of the type of method `def` as dotty's message does: a type
/// constructor, a type parameter of `def`, or a reference `shown_as_dotty`.
fn shown_as_dotty_in(t: &mut Typer<'_>, part: tasty::TypeId, def: SymbolId) -> bool {
    match *t.u.ty(part) {
        Type::Method { .. } | Type::Poly { .. } | Type::Param(..) | Type::Applied(..) => true,
        Type::And(..) | Type::Or(..) | Type::ByName(_) | Type::Bounds(..) => true,
        Type::Sym(_, s) if t.u.symbol(s).kind == Kind::TypeParam && t.u.symbol(s).owner == Some(def) => true,
        Type::Sym(..) | Type::TypeRef(..) | Type::TermRef(..) | Type::This(_) | Type::Package(_) => {
            is_concrete_part(t.u, part) && t.shown_as_dotty(part)
        }
        _ => false,
    }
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
        Erased::Prim('z') => "Boolean",
        Erased::Prim('c') => "Char",
        Erased::Prim('b') => "Byte",
        Erased::Prim('s') => "Short",
        Erased::Prim('i') => "Int",
        Erased::Prim('j') => "Long",
        Erased::Prim('f') => "Float",
        Erased::Prim('d') => "Double",
        Erased::Unit => "Unit",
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
