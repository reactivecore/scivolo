// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The infos of methods' parameters, of a type definition typed when it is first needed.

use crate::ctx::Ctx;
use crate::symbols::PendingType;
use crate::typer::Typer;
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Types the info of type parameter, type lambda parameter or refinement member `s` if it is
    /// entered but not typed yet, as a later one is when an earlier one refers to it (dotty's
    /// `TypeDefCompleter`); returns whether it did.
    pub fn complete_pending_type(&mut self, s: SymbolId) -> bool {
        let Some(pending) = self.syms.pending_types.remove(&s) else { return false };
        match pending {
            PendingType::Param(p, ctx) => self.param_info(s, p, ctx),
            PendingType::LambdaParam(p, ctx) => self.lambda_param_info(s, p, ctx),
            PendingType::Refinement(r, ctx) => self.complete_refinement(s, r, ctx),
        }
        true
    }

    /// Sets the info of type lambda parameter `s` from its bounds in `p`, typed in `ctx`.
    fn lambda_param_info(&mut self, s: SymbolId, p: NodeId, ctx: Ctx) {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(p) else { return };
        let info = self.type_def_info(rhs, ctx);
        self.complete_lower_bound(info);
        self.u.set_info(s, info);
        self.check_non_cyclic(s, info, p);
    }

    /// Sets the info of parameter `s` from its type or bounds in `p`, typed in `ctx`.
    pub fn param_info(&mut self, s: SymbolId, p: NodeId, ctx: Ctx) {
        self.add_annotations(s, p, ctx);
        let info = match *self.ast.tree(p) {
            Tree::ValDef { tpt, .. } => {
                let info = self.value_type_ahead(tpt, ctx.with_owner(s));
                let info = self.suppress_into(info);
                let repeated = self.repeated_elem(info).is_some();
                match self.u.annotated(info) {
                    Some((seq, _)) if repeated => {
                        self.syms.repeated_params.insert(s, info);
                        seq
                    }
                    _ => info,
                }
            }
            Tree::TypeDef { rhs, .. } => self.type_def_info(rhs, ctx.with_owner(s)),
            _ => self.u.intern_type(Type::Error),
        };
        if self.u.is_type_symbol(s) {
            self.complete_lower_bound(info);
        }
        self.u.set_info(s, info);
        if self.u.is_type_symbol(s) {
            self.kind_projector_qmark(p);
            self.check_non_cyclic(s, info, p);
            self.check_array_self_bound(s, info, p);
        } else {
            self.mark_erased_by_type(s, p, info);
            self.complete_named_classes(s);
        }
    }
}
