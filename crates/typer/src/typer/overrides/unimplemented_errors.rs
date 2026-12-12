// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! dotty's `ConcreteClassHasUnimplementedMethods` (E231) for a concrete class leaving abstract
//! members unimplemented, at its `classErrorPositions`.

use super::super::{Refusal, Typer};
use super::OverrideChecks;
use names::nme;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use syntax::source::Offset;
use tasty::tags::CASE;
use tasty::{Kind, SymbolId, Type};

/// The refusal text of a concrete class with an unimplemented member on Scala.js.
const UNIMPLEMENTED: &str = "concrete class with an unimplemented member";

impl OverrideChecks {
    /// Reports the class, which is concrete, at its name if it leaves abstract members
    /// unimplemented (`unimplemented`), with dotty's `ConcreteClassHasUnimplementedMethods`
    /// (E231): noted for `report_refchecks_errors`, or reported at once if `now`. On Scala.js the
    /// class is refused instead, after the errors of `PrepJSInterop`.
    pub fn report_unimplemented(&self, t: &mut Typer<'_>, expanded: bool, now: bool) {
        let missing = self.unimplemented(t, expanded);
        if missing.is_empty() {
            return;
        }
        if t.late.refusals.is_some() && t.checked_code.is_none() {
            return t.unsupported_after_prep(self.span, Refusal::gap(UNIMPLEMENTED));
        }
        let msg = unimplemented_message(t, self.cls, &missing);
        for point in error_points(t, self.cls, self.span) {
            let at = Span::new(point, point, point);
            match now {
                true => t.error_at(at, msg.clone()),
                false => t.refchecks_error(at, msg.clone()),
            }
        }
    }
}

/// The positions to report class `cls`, defined at `span`, at (dotty's `classErrorPositions`):
/// the name of the enum case whose anonymous class it is, or of each simple case of the enum
/// for the anonymous class of `$new`, else `span`'s point.
fn error_points(t: &mut Typer<'_>, cls: SymbolId, span: Span) -> Vec<Offset> {
    let at = |t: &Typer<'_>, s: SymbolId| t.syms.def_trees.get(&s).map(|&tree| t.ast.span(tree).point());
    let fallback = vec![span.point()];
    let owner = t.u.symbol(cls).owner.filter(|_| t.u.symbol(cls).name == nme::ANON_CLASS);
    let Some(owner) = owner else { return fallback };
    let o = t.u.symbol(owner);
    if o.kind == Kind::Val && o.flags.has(CASE) {
        return at(t, owner).map_or(fallback, |p| vec![p]);
    }
    let new = o.name == nme::DOLLAR_NEW;
    let parent = t.u.parents(cls).first().copied().and_then(|p| t.u.class_symbol(p));
    let Some(e) = parent.filter(|_| new) else { return fallback };
    let mut points = Vec::new();
    for c in crate::sealed::enum_cases(t.u, e) {
        t.complete(c);
        let info = t.u.info(c);
        let simple =
            matches!(*t.u.ty(info), Type::Sym(..) | Type::TypeRef(..)) && t.u.class_symbol(info) == Some(e);
        if t.u.symbol(c).kind == Kind::Val && simple {
            points.extend(at(t, c));
        }
    }
    if points.is_empty() { fallback } else { points }
}

/// Dotty's `ConcreteClassHasUnimplementedMethods` for class `cls` and its `missing` members, as
/// `class B needs to be abstract, since def f: Int in trait A is not defined`.
fn unimplemented_message(t: &mut Typer<'_>, cls: SymbolId, missing: &[SymbolId]) -> Message {
    let anonymous = t.u.symbol(cls).name.starts_with(nme::ANON_CLASS);
    let prelude = if anonymous || t.u.is_module_class(cls) {
        "object creation impossible".to_owned()
    } else if t.syms.flags_of(cls).is(f::SYNTHETIC) {
        "instance cannot be created".to_owned()
    } else {
        format!("{} needs to be abstract", t.shown_class(cls))
    };
    let mut shown = Vec::new();
    for &m in missing {
        let owner = t.u.symbol(m).owner.map(|o| t.syms.described(t.u, o)).unwrap_or_default();
        shown.push((t.u.show_def(m), owner));
    }
    let text = match &shown[..] {
        [(def, owner)] => format!("{prelude}, since {def} in {owner} is not defined"),
        _ => {
            let listed: Vec<String> =
                shown.iter().map(|(def, owner)| format!("- {def} in {owner}")).collect();
            format!("{prelude}, since it has {} unimplemented members.\n\n{}", shown.len(), listed.join("\n"))
        }
    };
    let id = MessageId {
        code: ErrorMessageId::ConcreteClassHasUnimplementedMethods,
        kind: "Declaration",
        explained: false,
    };
    Message { text, id: Some(id) }
}
