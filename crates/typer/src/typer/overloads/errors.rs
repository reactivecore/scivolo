// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Applications of an overloaded method that no alternative or several accept (dotty's
//! `NoMatchingOverload`, `AmbiguousOverload` from `adaptOverloaded`), reported where dotty tries
//! no conversion and the alternatives and arguments show as dotty shows them.

use super::Resolution;
use super::shapes::unknown_param_function;
use super::told_apart::alternative_texts;
use crate::tpd::TNodeId;
use crate::typer::refusal_errors::AMBIGUOUS_OVERLOAD;
use crate::typer::{Pt, Typer};
use syntax::ast::{NodeId, Tree};
use syntax::diag::Message;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Resolution {
    /// Reports `NoMatchingOverload` for callee `id` of methods `alts` applied to the arguments of
    /// the expected type, as `f(true)` among `def f(x: Int)` and `def f(x: String)`, or
    /// `AmbiguousOverload` if `ambiguous` of them match, also with a value among them whose `apply`
    /// methods match, as `f(null)` among `def f(e: Integer)` and `val f: A` of
    /// `apply(x: String)`; `None` where dotty may word or decide it otherwise. The caller makes
    /// sure dotty tries no conversion of a qualifier of `id`.
    pub fn overload_error(
        self,
        t: &mut Typer,
        id: NodeId,
        alts: &[SymbolId],
        ambiguous: Option<Vec<SymbolId>>,
    ) -> Option<TNodeId> {
        let Pt::Fun(proto) = self.pt else { return None };
        if ambiguous.as_ref().is_some_and(|a| a.iter().any(|&s| t.u.symbol(s).kind != Kind::Def)) {
            return Some(t.error(id, AMBIGUOUS_OVERLOAD.message()));
        }
        if !decided(t, proto, alts, ambiguous.is_some()) {
            return None;
        }
        let owner = t.u.symbol(alts[0]).owner?;
        if alts.iter().any(|&s| t.u.symbol(s).owner != Some(owner)) {
            return None;
        }

        let args = self.overload_args_text(t, proto, alts)?;
        let mut infos = Vec::new();
        for &s in alts.iter().rev().filter(|s| ambiguous.as_ref().is_none_or(|a| a.contains(s))) {
            let tpe = t.ref_type(self.prefix, s);
            infos.push(t.method_info(tpe)?);
        }
        let name = t.u.symbol(alts[0]).name.clone();
        let located = format!("method {name}{}", t.location(owner)?);
        let args = format!("({args})");
        let shown = alternative_texts(t, &infos, &format!("{located} {args}"))?;
        let mut msg = match ambiguous {
            Some(_) => crate::typer::errors::ambiguous_overload(&located, &shown.types, &args),
            None => crate::typer::errors::no_matching_overload(
                &located,
                &shown.types,
                &format!("arguments {args}"),
            ),
        };
        explain(&mut msg, &shown.where_clause);
        Some(t.error(id, msg))
    }

    /// Shows the types of the arguments of `proto`, typed, as dotty's message shows them.
    fn overload_args_text(self, t: &mut Typer, proto: usize, alts: &[SymbolId]) -> Option<String> {
        let ids = t.protos[proto].args.clone();
        if ids.iter().any(|&a| {
            matches!(t.ast.tree(a), Tree::NamedArg { .. } | Tree::Typed { .. } | Tree::Assign { .. })
                || unknown_param_function(t, a).is_some()
        }) {
            return None;
        }
        let typed = self.pretyped_args(t, proto, &self.members(alts)).ok()?;
        let mut texts = Vec::new();
        for a in typed {
            let tpe = t.tpd.tpe(a?);
            let tpe = t.zonk(tpe);
            if t.term_symbol(tpe).is_some_and(|s| t.u.symbol(s).kind == Kind::Def) {
                return None;
            }
            texts.push(t.found_message_text(tpe)?);
        }
        Some(texts.join(", "))
    }

    /// Reports `NoMatchingOverload` for reference `id` in the code of `typeChecks` to methods
    /// `alts`, none of which the expected value type takes, as `f` among `def f(b: Boolean)` and
    /// `def f(s: String)` where an `Int => Int` is expected, and returns an error tree; `None`
    /// where dotty may word the message otherwise.
    pub fn unmatched_in_checked_code(self, t: &mut Typer, id: NodeId, alts: &[SymbolId]) -> Option<TNodeId> {
        let Pt::Type(formal) = self.pt else { return None };
        if !t.in_checked_code(id)
            || !t.is_fully_defined(formal)
            || alts.iter().any(|&s| t.u.symbol(s).kind != Kind::Def)
        {
            return None;
        }
        let owner = t.u.symbol(alts[0]).owner?;
        let mut infos = Vec::new();
        for &s in alts.iter().rev() {
            let tpe = t.ref_type(self.prefix, s);
            infos.push(t.method_info(tpe)?);
        }
        let name = t.u.symbol(alts[0]).name.clone();
        let located = format!("method {name}{}", t.location(owner)?);
        let expected = format!("expected type {}", t.plain_text(formal)?);
        let shown = alternative_texts(t, &infos, &format!("{located} {expected}"))?;
        let mut msg = crate::typer::errors::no_matching_overload(&located, &shown.types, &expected);
        explain(&mut msg, &shown.where_clause);
        Some(t.error(id, msg))
    }
}

/// Checks whether dotty decides as overload resolution did that no alternative of methods `alts`,
/// or several if `ambiguous`, takes the arguments of `proto`: not where a later argument clause,
/// the expected result of an ambiguous call, the arguments' tuple or a value's `apply` may decide.
pub fn decided(t: &mut Typer, proto: usize, alts: &[SymbolId], ambiguous: bool) -> bool {
    let tupled = t.protos[proto].args.len() > 1
        && alts.iter().all(|&s| {
            let info = t.u.info(s);
            t.u.param_clauses(info).first().is_some_and(|(_, ps)| ps.len() == 1)
        });
    let p = &t.protos[proto];
    !(matches!(p.pt, Pt::Fun(_) | Pt::PolyFun(_))
        || ambiguous && matches!(p.pt, Pt::Type(_))
        || p.dual.is_some()
        || alts.iter().any(|&s| t.u.symbol(s).kind != Kind::Def)
        || tupled)
}

/// Adds `where_clause` to `msg` after an empty line, as dotty adds its explanations.
fn explain(msg: &mut Message, where_clause: &str) {
    if !where_clause.is_empty() {
        msg.text.push_str(&format!("\n\n{where_clause}"));
    }
}

/// Shows method type `info` as dotty's message shows it, `(x: Int): Int`, a class owned by a
/// package other than the root by its full name, `(q: p.Q): p.R`.
pub fn method_text(t: &mut Typer, info: TypeId) -> Option<String> {
    let (mut plain, mut full) = (true, true);
    for part in t.type_parts(info) {
        let ty = *t.u.ty(part);
        match ty {
            Type::Method { .. } | Type::Poly { .. } | Type::Param(..) | Type::ByName(_) => {}
            Type::Constant(..) | Type::Str(_) => return None,
            _ if !crate::typer::shown_types::is_concrete_part(t.u, part) => return None,
            _ => {
                plain &= t.shown_as_dotty(part);
                full &= t.statically_named(part);
            }
        }
    }
    if !(plain || full) || !t.distinct_names(&[info]) {
        return None;
    }
    let text = if plain { t.u.show_user(info) } else { t.u.show_message(info) };
    Some(text).filter(|text| !text.contains(['<', '?']))
}
