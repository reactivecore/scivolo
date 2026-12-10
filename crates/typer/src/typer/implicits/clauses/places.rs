// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Where dotty's `MissingImplicitArgument` places the parameter it found no argument for (its
//! `implicitParamString`).

use super::super::super::Typer;
use super::ImplicitClause;
use crate::tpd::Tree as T;
use names::nme;
use tasty::tags::{EXTENSION, GIVEN, HASDEFAULT, IMPLICIT};
use tasty::{Kind, TypeId};

/// The prefix of the names of the parameters of anonymous context bounds (dotty's
/// `ContextBoundParamName`).
const EVIDENCE: &str = "evidence$";

impl ImplicitClause {
    /// Where dotty's message places parameter `param` of the outermost search:
    /// `parameter ord of method max in trait IterableOnceOps`, `a context parameter of method
    /// sorted` for a context bound, `parameter of (Int) ?=> Int` for a context function.
    pub fn place(&self, t: &mut Typer<'_>, param: &str) -> Option<String> {
        self.place_of(t, Some(param))
    }

    /// `not_found_text` placed as `place` gives, which only the default text needs: an
    /// `implicitNotFound` message is reported also for a parameter of a synthetic name, `x$1`.
    pub fn missing_text(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        if let Some(place) = self.place(t, param) {
            return self.not_found_text(t, param, formal, &place);
        }
        self.place_of(t, None)?;
        self.not_found_text_shown(t, (param, ""), formal, |_| None)
    }

    fn place_of(&self, t: &mut Typer<'_>, param: Option<&str>) -> Option<String> {
        if !t.history.open.is_empty() {
            return None;
        }
        if self.is_function_apply(t) {
            return self.function_place(t);
        }
        let shown_param = match param {
            None => String::new(),
            Some(p) if p.strip_prefix(EVIDENCE).is_some_and(|n| n.parse::<u32>().is_ok()) => {
                "a context parameter".to_owned()
            }
            Some(p) if p.contains('$') => return None,
            Some(p) => format!("parameter {p}"),
        };
        let m = t.tpd.sym(t.tpd.meth_part(self.tree))?;
        let sym = t.u.symbol(m);
        let (name, owner, flags) = (sym.name.clone(), sym.owner?, sym.flags);
        if sym.kind != Kind::Def
            || name.contains(['$', '<'])
            || [GIVEN, IMPLICIT, EXTENSION].into_iter().any(|f| flags.has(f))
            || sym.decls.iter().any(|&p| t.u.symbol(p).flags.has(HASDEFAULT))
        {
            return None;
        }
        let location = t.location(owner)?;
        Some(format!("{shown_param} of method {name}{location}"))
    }

    /// Whether the method is the `apply` of a function or context function class.
    fn is_function_apply(&self, t: &mut Typer<'_>) -> bool {
        let Some(m) = self.meth else { return false };
        let Some(owner) = t.u.symbol(m).owner else { return false };
        let full = t.u.full_name(owner);
        let function = ["scala.Function", "scala.ContextFunction"]
            .iter()
            .any(|f| full.strip_prefix(f).is_some_and(|n| n.parse::<usize>().is_ok()));
        function && t.u.symbol(m).name == nme::APPLY
    }

    /// Where dotty's message places the parameter of the tree `f.apply` of function type `F`:
    /// `parameter of F`, with `Where F is an alias of: G` for an alias; `None` for another tree.
    fn function_place(&self, t: &mut Typer<'_>) -> Option<String> {
        let T::Select { qualifier, .. } = *t.tpd.tree(self.tree) else { return None };
        let tpe = t.tpd.tpe(qualifier);
        let widened = t.u.widen(tpe);
        let shown = t.message_text(widened)?;
        let dealiased = t.u.dealias(widened);
        if dealiased == widened {
            return Some(format!("parameter of {shown}"));
        }
        let alias = t.message_text(dealiased)?;
        Some(format!("parameter of {shown}\nWhere {shown} is an alias of: {alias}"))
    }
}
