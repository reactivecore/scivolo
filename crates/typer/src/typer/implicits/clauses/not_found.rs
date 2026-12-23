// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The text of dotty's `MissingImplicitArgument` for a search no candidate answers: the
//! `implicitNotFound` message of the parameter or of the type, else the default one.

use super::super::super::Typer;
use super::ImplicitClause;
use super::user_text;
use tasty::{Kind, SymbolId, Type, TypeId};

const IMPLICIT_NOT_FOUND: &str = "scala.annotation.implicitNotFound";
/// The prefix of an `implicitNotFound` message that only explains, which dotty leaves out.
const EXPLAIN_TAG: &str = "explain=";
/// The class whose `implicitNotFound` message, on implicit views, dotty leaves out under
/// Scala 3.
const FUNCTION1: &str = "scala.Function1";
/// The text of a missing `summonInline` in the code of `typeChecks` that `typeCheckErrors` does
/// not list.
pub const UNLISTED: &str = "No given instance was found";

/// An `implicitNotFound` message, or `Unknown` where dotty may word it otherwise.
enum Custom {
    None,
    Text(String),
    Unknown,
}

impl ImplicitClause {
    /// The text dotty reports for the parameter `param` of type `formal` that no implicit
    /// supplies, placed as `place`; `None` where dotty may word it otherwise.
    pub fn not_found_text(
        &self,
        t: &mut Typer<'_>,
        param: &str,
        formal: TypeId,
        place: &str,
    ) -> Option<String> {
        self.not_found_text_shown(t, (param, place), formal, |t| t.message_text(formal))
    }

    /// `not_found_text` with `formal` shown by `shown` where no `implicitNotFound` message
    /// replaces dotty's default one.
    pub fn not_found_text_shown(
        &self,
        t: &mut Typer<'_>,
        (param, place): (&str, &str),
        formal: TypeId,
        shown: impl FnOnce(&mut Typer<'_>) -> Option<String>,
    ) -> Option<String> {
        match self.custom_message(t, param, formal) {
            Custom::Text(text) => Some(text),
            Custom::Unknown => None,
            Custom::None => {
                let shown = shown(t)?;
                Some(format!("No given instance of type {shown} was found for {place}"))
            }
        }
    }

    /// The `implicitNotFound` message on parameter `param` of the method, its `${X}` replaced by
    /// the type argument of the method's type parameter `X`.
    fn param_message(&self, t: &mut Typer<'_>, param: &str) -> Custom {
        let Some(m) = self.meth else { return Custom::Unknown };
        let decls = t.u.symbol(m).decls.clone();
        let p = decls.into_iter().find(|&p| t.u.symbol(p).kind == Kind::Param && t.u.symbol(p).name == param);
        match p.map(|p| annotation(t, p)) {
            Some(Custom::Text(raw)) if raw.contains("${") => {
                let Some(targs) = self.type_args(t) else { return Custom::Unknown };
                let names: Vec<String> = targs.iter().map(|&(_, p)| t.u.symbol(p).name.clone()).collect();
                let args: Vec<TypeId> = targs.into_iter().map(|(a, _)| a).collect();
                substituted(t, &raw, &names, &args)
            }
            Some(found) => found,
            None => Custom::None,
        }
    }

    /// Tells whether parameter `param` or type `formal` has an `implicitNotFound` message that
    /// `not_found_text` cannot show.
    pub fn has_unshown_message(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> bool {
        matches!(self.custom_message(t, param, formal), Custom::Unknown)
    }

    /// The `implicitNotFound` message of parameter `param`, else of type `formal`.
    fn custom_message(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Custom {
        match self.param_message(t, param) {
            Custom::None => type_message(t, formal),
            other => other,
        }
    }
}

/// Determines the text dotty reports for `summonInline[formal]` that no implicit supplies: the
/// `implicitNotFound` message of the type, else `No given instance of type ... was found` (its
/// `missingArgMsg` without a place); `None` where dotty may word it otherwise.
pub fn summoned_not_found_text(t: &mut Typer<'_>, formal: TypeId) -> Option<String> {
    match type_message(t, formal) {
        Custom::Text(text) => Some(text),
        Custom::Unknown => None,
        Custom::None => {
            let shown = t.local_message_texts(&[formal])?.pop()?;
            Some(format!("No given instance of type {shown} was found"))
        }
    }
}

/// The `implicitNotFound` message of class type `formal`, its type arguments substituted, or
/// of a base class without variables (dotty's `userDefinedImplicitNotFoundTypeMessage`).
fn type_message(t: &mut Typer<'_>, formal: TypeId) -> Custom {
    let (tycon, args) = t.u.applied(formal).map_or((formal, Vec::new()), |(c, a)| (c, a.to_vec()));
    let c = match *t.u.ty(tycon) {
        Type::Sym(_, c) => Some(c),
        Type::TypeRef(..) => t.u.resolve_ref(tycon),
        _ => None,
    };
    if let Some(o) = c.filter(|&o| t.u.symbol(o).is_opaque())
        && let Custom::Text(raw) = annotation(t, o)
    {
        let names: Vec<String> = t.u.type_params(o).iter().map(|&p| t.u.symbol(p).name.clone()).collect();
        return substituted(t, &raw, &names, &args);
    }
    let Some(c) = c.filter(|&c| t.u.symbol(c).kind == Kind::Class) else { return any_message(t, formal) };
    let names: Vec<String> = t.u.type_params(c).iter().map(|&p| t.u.symbol(p).name.clone()).collect();
    match annotation(t, c) {
        Custom::Text(raw) => return substituted(t, &raw, &names, &args),
        Custom::Unknown => return Custom::Unknown,
        Custom::None => {}
    }
    for b in t.u.linearization(c).into_iter().skip(1) {
        match annotation(t, b) {
            Custom::Text(raw) => {
                let names: Vec<String> =
                    t.u.type_params(b).iter().map(|&p| t.u.symbol(p).name.clone()).collect();
                let Some(base) = t.u.base_type(formal, b) else { return Custom::Unknown };
                let args = t.u.applied(base).map_or(Vec::new(), |(_, a)| a.to_vec());
                return substituted(t, &raw, &names, &args);
            }
            Custom::None => {}
            Custom::Unknown => return Custom::Unknown,
        }
    }
    Custom::None
}

/// `Custom::None` if no alias, class or base class `formal` refers to carries an
/// `implicitNotFound` message, else `Unknown`.
fn any_message(t: &mut Typer<'_>, formal: TypeId) -> Custom {
    let mut parts = t.type_parts(formal);
    parts.push(t.u.dealias(formal));
    for part in parts {
        let sym = match *t.u.ty(part) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, n) => t.u.resolve(p, n, true),
            _ => None,
        };
        let Some(s) = sym.filter(|&s| !t.u.symbol(s).kind.is_term()) else { continue };
        let mut syms = vec![s];
        if t.u.symbol(s).kind == Kind::Class {
            syms = t.u.linearization(s);
        }
        if syms.into_iter().any(|s| !matches!(annotation(t, s), Custom::None)) {
            return Custom::Unknown;
        }
    }
    Custom::None
}

/// The `implicitNotFound` message on `sym`, `Custom::None` for one that only explains and for
/// `Function1`'s.
fn annotation(t: &mut Typer<'_>, sym: SymbolId) -> Custom {
    if !t.u.is_annotated(sym, IMPLICIT_NOT_FOUND) || t.u.full_name(sym) == FUNCTION1 {
        return Custom::None;
    }
    match t.u.annotation_literal(sym, IMPLICIT_NOT_FOUND) {
        Some(raw) if raw.starts_with(EXPLAIN_TAG) => Custom::None,
        Some(raw) => Custom::Text(raw),
        None => Custom::Unknown,
    }
}

/// `user_text::substituted` as a message, `Unknown` where it is not known.
fn substituted(t: &mut Typer<'_>, raw: &str, names: &[String], args: &[TypeId]) -> Custom {
    user_text::substituted(t, raw, names, args).map_or(Custom::Unknown, Custom::Text)
}
