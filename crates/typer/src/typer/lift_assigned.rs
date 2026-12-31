// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/EtaExpansion.scala
//! Lifting the parts of an assignment target that `x = x op y` names twice (dotty's `liftAssigned`).

use super::lift::LIFTING;
use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use tasty::TypeId;

impl Typer<'_> {
    /// Assignment target `lhs` with the prefix of its selection and the arguments of its call
    /// lifted (dotty's `liftAssigned` with `LiftComplex`).
    pub fn lift_assigned(
        &mut self,
        defs: &mut Vec<TNodeId>,
        lhs: TNodeId,
        ctx: Ctx,
    ) -> Result<TNodeId, Refusal> {
        let span = self.tpd.span(lhs);
        let (tpe, sym) = (self.tpd.get(lhs).tpe, self.tpd.sym(lhs));
        match *self.tpd.tree(lhs) {
            T::Select { qualifier, name } => {
                let lifted = self.lift(defs, qualifier, "", true, ctx);
                if lifted == qualifier {
                    return Ok(lhs);
                }
                let sym = sym.ok_or(LIFTING)?;
                let site = self.tpd.tpe(lifted);
                let tpe = self.ref_type(Some(site), sym);
                Ok(self.tpd.node(T::Select { qualifier: lifted, name }, span, Some(tpe), Some(sym)))
            }
            T::Apply { fun, args } => {
                let fun_tpe = self.tpd.tpe(fun);
                let info = self.method_info(fun_tpe).unwrap_or(fun_tpe);
                let Some(params) = self.u.method(info).map(|m| m.params.to_vec()) else {
                    return Err(LIFTING);
                };
                let items = self.tpd.items(args).to_vec();
                if items.len() != params.len() {
                    return Err(Refusal::gap("assignment operator on a call with repeated arguments"));
                }
                let fun = match *self.tpd.tree(fun) {
                    T::TypeApply { fun: select, args: targs } => {
                        let select = self.lift_assigned(defs, select, ctx)?;
                        let types: Vec<TypeId> =
                            self.tpd.items(targs).iter().map(|&a| self.tpd.tpe(a)).collect();
                        let tpe = self.instantiated(select, &types)?;
                        self.tpd.node(
                            T::TypeApply { fun: select, args: targs },
                            self.tpd.span(fun),
                            Some(tpe),
                            None,
                        )
                    }
                    T::Select { .. } => self.lift_assigned(defs, fun, ctx)?,
                    _ => return Err(Refusal::gap("assignment operator on a complex call")),
                };
                let mut arg_defs = Vec::new();
                let lifted = self.lift_args(&mut arg_defs, &params, &items, true, ctx);
                defs.extend(arg_defs.into_iter().map(|(_, d)| d));
                let args = self.tpd.list(&lifted);
                Ok(self.tpd.node(T::Apply { fun, args }, span, tpe, sym))
            }
            _ => Ok(lhs),
        }
    }
}
