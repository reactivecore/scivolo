// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/typer/Linter.scala
//! dotty's `Linter.warnOnInterestingResultInStatement`: `-Wnonunit-statement`.

mod this_type_results;

use super::Typer;
use super::java_classes::is_java_member;
use super::shown_types::MAX_ONE_LINE;
use super::stability::is_stable_path;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use names::nme;
use syntax::config::Lints;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// Decides whether a statement's value is worth a warning under `-Wnonunit-statement`: the
/// result of a call such as `list.map(f)` is, while `()`, `sb.append(x)` returning its receiver,
/// `x += 1`, a constructor call and a call of a Java method are not.
pub struct Linter<'a> {
    tpd: &'a Tpd,
    /// The class `scala.Unit`.
    unit: SymbolId,
}

impl Typer<'_> {
    /// Warns about statement `t` if it has an interesting result under `-Wnonunit-statement`;
    /// whether it did. A type whose text dotty's message would wrap or show otherwise is shown
    /// widened on one line.
    pub fn warn_on_interesting_result(&mut self, t: TNodeId) -> bool {
        if !self.lints.contains(Lints::NONUNIT_STATEMENT) {
            return false;
        }
        let linter = Linter { tpd: &self.tpd, unit: self.defn.unit };
        if !linter.interesting_shape(self.u, t) {
            return false;
        }
        let at = match *self.tpd.tree(t) {
            T::Block { expr, .. } => expr,
            T::If { thenp, elsep, .. } if matches!(self.tpd.tree(elsep), T::Literal { .. }) => {
                match *self.tpd.tree(thenp) {
                    T::Block { expr, .. } => expr,
                    _ => thenp,
                }
            }
            _ => t,
        };
        let tpe = self.tpd.tpe(at);
        let span = self.tpd.span(t);
        let method = self.term_symbol(tpe).filter(|&s| self.u.symbol(s).kind == Kind::Def);
        let shown = match method {
            Some(m) => self.method_ref_text(tpe, m),
            None => self.found_message_text(tpe),
        };
        let shown = shown.unwrap_or_else(|| {
            let widened = self.u.widen(tpe);
            let result = self.u.by_name(widened).unwrap_or(widened);
            self.u.show_message(result)
        });
        let text = format!("unused value of type {shown}");
        let id =
            MessageId { code: ErrorMessageId::UnusedNonUnitValue, kind: "Potential Issue", explained: false };
        self.diags.warning_at(span.start(), span.end(), span.point(), Message { text, id: Some(id) });
        true
    }

    /// Reference `t` to parameterless method `m` through a stable prefix as dotty's message shows
    /// it, `(p.mk : => p.C)`, if it fits on one line.
    fn method_ref_text(&mut self, t: TypeId, m: SymbolId) -> Option<String> {
        let info = self.u.info(m);
        if matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. }) {
            return None;
        }
        let prefix = match *self.u.ty(t) {
            Type::TermRef(p, _) | Type::Sym(Some(p), _) => Some(p),
            _ => None,
        };
        if prefix.is_some_and(|p| !is_stable_path(self.u, p)) {
            return None;
        }
        let widened = self.u.widen(t);
        let result = match *self.u.ty(widened) {
            Type::ByName(r) => r,
            _ => widened,
        };
        let shown = self.u.show_message(t);
        let path = shown.strip_suffix(".type")?;
        let text = format!("({path} : => {})", self.message_text(result)?);
        (text.len() <= MAX_ONE_LINE).then_some(text)
    }
}

impl Linter<'_> {
    /// Whether statement `t`, or a branch or the result of a block it is, has an interesting
    /// result.
    fn interesting_shape(&self, u: &mut Universe, t: TNodeId) -> bool {
        match *self.tpd.tree(t) {
            T::If { thenp, elsep, .. } => {
                self.interesting_shape(u, thenp) || self.interesting_shape(u, elsep)
            }
            T::Block { expr, .. } => self.interesting_shape(u, expr),
            T::Match { cases, .. } => self.tpd.items(cases).iter().any(|&c| match *self.tpd.tree(c) {
                T::CaseDef { body, .. } => self.interesting_shape(u, body),
                _ => false,
            }),
            _ => self.interesting_result(u, t),
        }
    }

    /// dotty's `checksForInterestingResult`.
    fn interesting_result(&self, u: &mut Universe, t: TNodeId) -> bool {
        let sym = match *self.tpd.tree(t) {
            T::Ident { .. } | T::Select { .. } | T::Apply { .. } | T::TypeApply { .. } => {
                self.tpd.sym(self.tpd.meth_part(t))
            }
            _ => None,
        };
        let Some(sym) = sym else { return false };
        let tpe = self.tpd.tpe(t);
        !uninteresting_symbol(u, sym)
            && !self.uninteresting_type(u, tpe)
            && !self.is_this_type_result(u, t)
            && !self.is_java_application(u, t)
    }

    fn uninteresting_type(&self, u: &mut Universe, t: TypeId) -> bool {
        let w = u.widen(t);
        if w == tasty::NOTHING || matches!(u.ty(w), Type::Error) {
            return true;
        }
        let Some(c) = type_class(u, w) else { return false };
        let b = u.defn();
        [self.unit, b.nothing, b.null, b.any, b.object].contains(&c)
            || b.any_val == Some(c)
            || u.full_name(c) == crate::defn::BOXED_UNIT
    }

    /// dotty's `isJavaApplication`: a call of a Java method not of `Object`.
    fn is_java_application(&self, u: &mut Universe, t: TNodeId) -> bool {
        let T::Apply { fun, .. } = *self.tpd.tree(t) else { return false };
        let Some(f) = self.tpd.sym(fun) else { return false };
        let b = u.defn();
        let owner = u.symbol(f).owner;
        is_java_member(u, f) && !owner.is_some_and(|o| [b.object, b.any, b.matchable].contains(&o))
    }
}

fn uninteresting_symbol(u: &mut Universe, s: SymbolId) -> bool {
    let b = u.defn();
    let sym = u.symbol(s);
    let name = sym.name.trim_end_matches('$');
    name == nme::CONSTRUCTOR
        || sym.kind == Kind::Package
        || name == "package"
        || name.ends_with(nme::TOPLEVEL_SUFFIX)
        || [b.any, b.any_ref].contains(&s)
        || b.any_val == Some(s)
        || u.full_name(s) == crate::defn::BOXED_UNIT
}

/// The class `t` names, through aliases but not abstract types (dotty's `typeSymbol`).
fn type_class(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    let s = match *u.ty(t) {
        Type::Sym(_, s) => s,
        Type::TypeRef(..) => u.resolve_ref(t)?,
        Type::Applied(inner, _) | Type::Annotated(inner, _) => return type_class(u, inner),
        _ => return None,
    };
    match u.symbol(s).kind {
        Kind::Class => Some(s),
        Kind::Type => {
            let info = u.info(s);
            u.type_alias(info).and_then(|a| type_class(u, a))
        }
        _ => None,
    }
}
