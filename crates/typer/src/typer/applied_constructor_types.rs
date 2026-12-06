// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Applied constructor types, `C(x)` as a type under `experimental.modularity`.

use super::parent_refinements::widen_skolems;
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::TNodeId;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::tags::{PARAMsetter, TRACKED};
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Tells whether type tree `id` is an applied constructor type: a call `new C(x)(y)` the
    /// parser made of the type `C(x)(y)`.
    pub fn is_applied_constructor_type(&self, id: NodeId) -> bool {
        self.constructor_type_new(id).is_some()
    }

    /// The `new` of applied constructor type `id`.
    fn constructor_type_new(&self, id: NodeId) -> Option<NodeId> {
        let mut fun = id;
        while let Tree::Apply { fun: f, .. } | Tree::TypeApply { fun: f, .. } = *self.ast.tree(fun) {
            fun = f;
        }
        let Tree::Select { qualifier, .. } = *self.ast.tree(fun) else { return None };
        matches!(self.ast.tree(qualifier), Tree::New { .. }).then_some(qualifier)
    }

    /// Types applied constructor type `id`, `C(42)`, as the type of the call `new C(42)` with its
    /// skolems widened, `C { val x: (42 : Int) }` for a tracked parameter `x`; its `new` is not
    /// checked as an instantiation (dotty's `typedAppliedConstructorType`).
    pub fn typed_applied_constructor_type(&mut self, id: NodeId, ctx: Ctx) -> TNodeId {
        if let Some(new) = self.constructor_type_new(id) {
            self.unchecked_news.insert(new);
        }
        let call = self.typed(id, Pt::Any, ctx.with_mode(Mode::CONSTRUCTOR_TYPE));
        let tpe = self.tpd.tpe(call);
        let tpe = widen_skolems(self.u, tpe);
        let span = self.ast.span(id);
        if !matches!(self.u.ty(tpe), Type::Error)
            && let Some(c) = self.called_class(call)
            && !self.has_only_tracked_params(c)
        {
            self.warning_at(span, only_fully_dependent());
        }
        self.tpd.spanless_type_tree(tpe)
    }

    /// Tells whether all value parameters of class `c` are tracked.
    fn has_only_tracked_params(&mut self, c: SymbolId) -> bool {
        self.complete(c);
        let decls = self.u.symbol(c).decls.clone();
        decls.into_iter().all(|d| {
            let (param, tracked) = match self.syms.flags.get(&d) {
                Some(flags) => (flags.is(f::PARAM_ACCESSOR), flags.is(f::TRACKED)),
                None => (self.u.symbol(d).flags.has(PARAMsetter), self.u.symbol(d).flags.has(TRACKED)),
            };
            !param || self.u.is_type_symbol(d) || tracked
        })
    }
}

/// Builds the warning `OnlyFullyDependentAppliedConstructorType`.
fn only_fully_dependent() -> Message {
    let text = "Applied constructor type can only be used with classes where all parameters in the first parameter list are tracked";
    Message {
        text: text.to_owned(),
        id: Some(MessageId {
            code: ErrorMessageId::OnlyFullyDependentAppliedConstructorType,
            kind: "Type",
            explained: false,
        }),
    }
}
