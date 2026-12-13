// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The errors dotty's `InlineTyper` reports twice, which `typeCheckErrors` lists.

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::Type;

impl Inlining<'_> {
    /// Reports the errors since `mark`, those of retyping the arguments of application `t`, again
    /// in the code of `typeChecks` if `t` applies a selected method other than a constructor,
    /// without explicit type arguments: dotty's `typedApply` then looks for a conversion of the
    /// qualifier (`tryInsertImplicitOnQualifier`), which retypes the arguments
    /// (`FunProto.isMatchedBy`), but not if one has an erroneous tree inside (`hasErrorArg`).
    pub fn repeat_argument_errors(&mut self, t: TNodeId, mark: (usize, usize)) {
        if !self.checked || self.host.error_count() == mark {
            return;
        }
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return };
        let args = self.tpd.items(args);
        if self.has_convertible_qualifier(fun) && !args.iter().any(|&a| self.has_inner_error(a)) {
            self.host.repeat_errors(mark);
        }
    }

    /// Whether `fun` selects a method other than a constructor, applied to no type arguments but
    /// inferred ones.
    fn has_convertible_qualifier(&self, fun: TNodeId) -> bool {
        match *self.tpd.tree(fun) {
            T::Select { name, .. } => self.names.text(name.name) != nme::CONSTRUCTOR,
            T::TypeApply { fun, args } => {
                let inferred = |&a: &TNodeId| matches!(self.tpd.tree(a), T::TypeTree { inferred: true });
                self.tpd.items(args).iter().all(inferred) && self.has_convertible_qualifier(fun)
            }
            _ => false,
        }
    }

    /// Whether argument `t`, or the result of a closure, has an erroneous tree inside that is not
    /// `t` itself by its span or its type (dotty's `FunProto.hasInnerErrors`).
    fn has_inner_error(&self, t: TNodeId) -> bool {
        if let T::Typed { expr, .. } = *self.tpd.tree(t) {
            return self.has_inner_error(expr);
        }
        if let Some(def) = self.tpd.closure_def(t)
            && let T::DefDef { rhs: Some(rhs), .. } = *self.tpd.tree(def)
        {
            return self.has_inner_error(rhs);
        }
        let (span, tpe) = (self.tpd.span(t).to_synthetic(), self.tpd.get(t).tpe);
        self.tpd.exists(t, |n| {
            let inner = self.tpd.get(n).tpe;
            inner.is_some_and(|i| *self.u.ty(i) == Type::Error)
                && inner != tpe
                && self.tpd.span(n).to_synthetic() != span
        })
    }
}
