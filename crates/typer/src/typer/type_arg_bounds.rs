// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! The type arguments of type applications outside the bounds of their parameters, reported
//! after typing.

use super::{Typer, errors};
use crate::tpd::TNodeId;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::diag::Message;
use tasty::TypeId;

/// A type argument outside the bounds of its parameter.
pub struct Violation {
    /// The argument's position among the type arguments.
    pub index: usize,
    /// The upper bound the argument does not conform to.
    pub upper: Option<TypeId>,
    /// The lower bound that does not conform to the argument.
    pub lower: Option<TypeId>,
}

/// Holds the errors of the type applications with arguments outside their bounds, by their
/// trees, until the check after typing reports them in tree order (dotty's `checkBounds` of a
/// `TypeApply` in `PostTyper`).
#[derive(Default)]
pub struct OutOfBounds {
    pending: FxHashMap<TNodeId, Vec<(Span, Message)>>,
}

impl Typer<'_> {
    /// Records the errors of `violations` of type application `applied` with arguments `args` at
    /// `spans`.
    pub fn record_out_of_bounds(
        &mut self,
        applied: TNodeId,
        args: &[TypeId],
        spans: &[Span],
        violations: Vec<Violation>,
    ) {
        let mut errors = Vec::new();
        for v in violations {
            let at = spans[v.index].focus();
            let shown = self.u.show_user(args[v.index]);
            if let Some(hi) = v.upper {
                errors.push((at, errors::does_not_conform_to_bound(&shown, "upper", &self.u.show_user(hi))));
            }
            if let Some(lo) = v.lower {
                errors.push((at, errors::does_not_conform_to_bound(&shown, "lower", &self.u.show_user(lo))));
            }
        }
        self.out_of_bounds.pending.insert(applied, errors);
    }

    /// Reports the errors recorded for type application `t`.
    pub fn report_out_of_bounds(&mut self, t: TNodeId) {
        for (at, msg) in self.out_of_bounds.pending.remove(&t).unwrap_or_default() {
            self.error_at(at, msg);
        }
    }

    /// Refuses each type application with errors recorded that the check after typing did not
    /// reach.
    pub fn refuse_unreached_out_of_bounds(&mut self) {
        let mut spans: Vec<Span> =
            self.out_of_bounds.pending.drain().flat_map(|(_, e)| e).map(|(at, _)| at).collect();
        spans.sort_by_key(|s| s.start());
        if let Some(&at) = spans.first() {
            self.unsupported_at(at, "type argument outside its bounds");
        }
    }
}
