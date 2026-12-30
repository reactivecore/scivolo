// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Calls of structural methods that fail, so that their qualifier is converted.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use tasty::TypeId;

impl Typer<'_> {
    /// Tells whether a structural method of type `method` may take the arguments of `proto`, of the
    /// types `types`, also converted and by name; so also where that is undecided.
    pub fn structural_takes(&mut self, method: TypeId, proto: usize, types: &[TypeId], ctx: Ctx) -> bool {
        let Some(m) = self.u.method(method) else { return true };
        let params = m.params.to_vec();
        let args = self.protos[proto].args.clone();
        if params.len() != types.len() || args.len() != types.len() {
            return false;
        }

        let fits = |t: &mut Self| {
            types.iter().enumerate().all(|(i, &tpe)| {
                let param = match t.arg_name(args[i]) {
                    Some(name) => params.iter().find(|&&(p, _)| t.u.name(p) == name),
                    None => params.get(i),
                };
                param.is_some_and(|&(_, p)| t.compatible(tpe, p, true, ctx) != Some(false))
            })
        };
        self.explored(fits).result
    }

    /// Forgets the structural selection in `fun`, the function of a call typed otherwise.
    pub fn forget_structural(&mut self, fun: TNodeId) {
        if let Some(select) = self.retried_select(fun) {
            self.dynamic.structural.remove(&select);
        }
    }
}
