// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The text of dotty's `MissingImplicitArgument` for a search no candidate answers: the
//! `implicitNotFound` message of the parameter or of the type, else the default one.

use super::super::super::Typer;
use super::ImplicitClause;
use tasty::{Kind, SymbolId, Type, TypeId};

const IMPLICIT_NOT_FOUND: &str = "scala.annotation.implicitNotFound";
/// The prefix of an `implicitNotFound` message that only explains, which dotty leaves out.
const EXPLAIN_TAG: &str = "explain=";
/// The class whose `implicitNotFound` message, on implicit views, dotty leaves out under
/// Scala 3.
const FUNCTION1: &str = "scala.Function1";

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

    /// `not_found_text` placed as `place` gives, which only the default text needs: an
    /// `implicitNotFound` message is reported also for a parameter of a synthetic name, `x$1`.
    pub fn missing_text(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        match self.custom_message(t, param, formal) {
            Custom::Text(text) => self.placeable(t).then_some(text),
            Custom::Unknown => None,
            Custom::None => {
                let place = self.place(t, param)?;
                self.not_found_text(t, param, formal, &place)
            }
        }
    }

    /// The `implicitNotFound` message of parameter `param`, else of its type `formal`.
    fn custom_message(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Custom {
        match self.param_message(t, param) {
            Custom::None => type_message(t, formal),
            other => other,
        }
    }

    /// The `implicitNotFound` message on parameter `param` of the method, without arguments.
    fn param_message(&self, t: &mut Typer<'_>, param: &str) -> Custom {
        let Some(m) = self.meth else { return Custom::Unknown };
        let decls = t.u.symbol(m).decls.clone();
        let p = decls.into_iter().find(|&p| t.u.symbol(p).kind == Kind::Param && t.u.symbol(p).name == param);
        match p.map(|p| annotation(t, p)) {
            Some(Custom::Text(raw)) if raw.contains("${") => Custom::Unknown,
            Some(found) => found,
            None => Custom::None,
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

/// `raw` with each `${X}` replaced by the argument of the type parameter `X` among `names`
/// (dotty's `userDefinedErrorString`); `Unknown` for another variable or an argument shown
/// otherwise.
fn substituted(t: &mut Typer<'_>, raw: &str, names: &[String], args: &[TypeId]) -> Custom {
    let mut pieces = Vec::new();
    let mut used = Vec::new();
    let mut rest = raw;
    while let Some(start) = rest.find("${") {
        let Some(len) = rest[start..].find('}') else { return Custom::Unknown };
        let name = rest[start + 2..start + len].trim();
        let Some(&arg) = names.iter().position(|n| n == name).and_then(|i| args.get(i)) else {
            return Custom::Unknown;
        };
        pieces.push(&rest[..start]);
        used.push(arg);
        rest = &rest[start + len + 1..];
    }

    let Some(shown) = arguments_text(t, &used) else { return Custom::Unknown };
    let mut out: String =
        pieces.into_iter().zip(shown).flat_map(|(piece, arg)| [piece.to_owned(), arg]).collect();
    out.push_str(rest);
    Custom::Text(out)
}

/// Type arguments `args` as dotty's message shows them, a constant with its type: `(1 : Int)`,
/// as `local_message_texts` shows the others.
fn arguments_text(t: &mut Typer<'_>, args: &[TypeId]) -> Option<Vec<String>> {
    let is_constant = |t: &mut Typer<'_>, a: TypeId| matches!(t.u.ty(a), Type::Constant(..) | Type::Str(_));
    let others: Vec<TypeId> = args.iter().copied().filter(|&a| !is_constant(t, a)).collect();
    let mut others = t.local_message_texts(&others)?.into_iter();
    let mut out = Vec::new();
    for &a in args {
        out.push(if is_constant(t, a) { t.found_text(a)? } else { others.next()? });
    }
    Some(out)
}
