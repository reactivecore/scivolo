// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Function value parameters without a type that dotty cannot infer either, reported as
//! `AnonymousFunctionMissingParamType` (dotty's `typedFunctionValue`, `inferredFromTarget`).

use super::{Pt, Refusal, Typer};
use crate::tpd::TNodeId;
use syntax::ast::{Attrs, NodeId, Tree};

/// The refusal of a function parameter without a type that dotty may infer.
pub const UNTYPED_PARAM: Refusal = Refusal::gap("function parameter without a type");

impl Typer<'_> {
    /// Whether `p` is a parameter without a type.
    pub fn is_untyped_param(&self, p: NodeId) -> bool {
        matches!(*self.ast.tree(p), Tree::ValDef { tpt, .. }
            if self.is_inferred_tpt(tpt))
    }

    /// `pt` of function `id` of `params` and `body`, instantiated if it is a type variable, a
    /// parameter has no type and the body gives none.
    pub fn instantiated_pt(&mut self, id: NodeId, (params, body): (&[NodeId], NodeId), pt: Pt) -> Pt {
        let Pt::Type(p) = pt else { return pt };
        let t = self.zonk(p);
        if !params.iter().any(|&q| self.is_untyped_param(q)) || self.may_infer_from_callee(params, body) {
            return pt;
        }
        let direct = self.u.var(t).is_some();
        let Some(var) = (if direct { Some(t) } else { self.instantiatable_var(t) }) else { return pt };
        match self.fully_defined(var) {
            Ok(v) if direct => Pt::Type(v),
            Ok(_) => Pt::Type(self.zonk(t)),
            Err(what) => {
                self.unsupported(id, what);
                pt
            }
        }
    }

    /// Reports parameter `p` without a type of a function typed against `pt`, which gives the
    /// parameter none, as `x` of `val f = x => x`; its type tree. The message shows `pt` if it is
    /// defined.
    pub fn missing_param_type(&mut self, p: NodeId, pt: Pt) -> TNodeId {
        let shown = match pt {
            Pt::Type(t) => {
                let t = self.zonk(t);
                self.is_fully_defined(t).then(|| self.u.show_user(t))
            }
            _ => None,
        };
        let name = match *self.ast.tree(p) {
            Tree::ValDef { name, .. } => self.text(name.name).to_owned(),
            _ => String::new(),
        };
        self.error(p, super::errors::missing_parameter_type(&name, shown.as_deref()))
    }

    /// Whether `body` applies a callee, not as an infix operation, to arguments among which every
    /// parameter is exactly once, as `f(x, 1)` or `f(x*)`, not `f(x, x)` (dotty's `calleeType` with
    /// `paramIndices` may then give their types).
    pub fn may_infer_from_callee(&self, params: &[NodeId], body: NodeId) -> bool {
        if self.splices.contains_key(&body) {
            return true;
        }
        let mut b = body;
        while let Tree::Parens { t: inner } | Tree::Annotated { arg: inner, .. } = *self.ast.tree(b) {
            b = inner;
        }
        let Tree::Apply { args, .. } = *self.ast.tree(b) else { return false };
        if self.ast.attrs(b).contains(Attrs::WAS_TYPED_INFIX) {
            return false;
        }
        let args = self.ast.items(args);
        params.iter().all(|&p| {
            let Tree::ValDef { name, .. } = *self.ast.tree(p) else { return true };
            let refers = |&&a: &&NodeId| {
                let a = match *self.ast.tree(a) {
                    Tree::Typed { expr, .. } if self.is_sequence_arg(a) => expr,
                    _ => a,
                };
                matches!(*self.ast.tree(a), Tree::Ident { name: n } if n == name)
            };
            args.iter().filter(refers).count() == 1
        })
    }
}
