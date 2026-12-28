// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The applications read from TASTy, calls of constructors with using clauses adapted from the
//! scheme before Scala 3.2.

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashSet;
use tasty::NodeId;

/// The constructor calls read so far whose empty clause differs from the one pickled.
#[derive(Default)]
pub struct AdaptedCalls {
    /// The calls without the `()` pickled before their next using clause (dotty's
    /// `SuppressedApplyToNone`).
    suppressed: FxHashSet<TNodeId>,
    /// The calls with a final `()` that is not pickled (dotty's `InsertedApplyToNone`).
    inserted: FxHashSet<TNodeId>,
}

impl Unpickler<'_> {
    /// Applies `fun` to `args` for the application at `id`. A constructor call `new C()(using x)`
    /// of a class with only using clauses, as Scala before 3.2 pickles it, becomes
    /// `new C(using x)()`, and `new D()(using x)(1)` of a `class D(using X)(i: Int)` becomes
    /// `new D(using x)(1)` (dotty's `constructorApply`). Refused as `apply_type` refuses.
    pub fn application(&mut self, id: NodeId, fun: TNodeId, args: Vec<TNodeId>) -> Result<TNodeId, Refusal> {
        let method = self.tpd.sym(self.tpd.meth_part(fun));
        if !method.is_some_and(|m| self.u.is_constructor(m)) {
            return self.applied(fun, &args);
        }
        if args.is_empty() && self.takes_using_clause(fun) {
            self.adapted_calls.suppressed.insert(fun);
            return Ok(fun);
        }

        let suppressed = self.adapted_calls.suppressed.remove(&fun);
        let fun = match *self.tpd.tree(fun) {
            T::Apply { fun: inner, .. } if self.adapted_calls.inserted.remove(&fun) => inner,
            _ => fun,
        };
        let args = self.java_annotation_args(fun, args);
        let call = self.applied(fun, &args)?;
        if !suppressed {
            return Ok(call);
        }

        let (info, _) = self.method_type(call);
        if self.u.method(info).is_some_and(|m| m.params.is_empty()) {
            let call = self.positioned(id, call);
            let call = self.applied(call, &[])?;
            self.adapted_calls.inserted.insert(call);
            return Ok(call);
        }
        if self.takes_using_clause(call) {
            self.adapted_calls.suppressed.insert(call);
        }
        Ok(call)
    }

    /// Determines whether the next parameter clause of `fun` is a using clause.
    fn takes_using_clause(&mut self, fun: TNodeId) -> bool {
        let (info, _) = self.method_type(fun);
        self.u.method(info).is_some_and(|m| m.contextual)
    }

    fn applied(&mut self, fun: TNodeId, args: &[TNodeId]) -> Result<TNodeId, Refusal> {
        let tpe = self.apply_type(fun, args)?;
        let args = self.tpd.list(args);
        Ok(self.bare(T::Apply { fun, args }, Some(tpe), None))
    }
}
