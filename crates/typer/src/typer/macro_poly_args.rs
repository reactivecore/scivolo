// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Polymorphic arguments of a macro-built application applied to inferred type arguments.

use super::{Pt, Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Applies each polymorphic argument of application `apply` in a macro's result to type
    /// arguments inferred from its parameter type in `params`, as `Lib.take(Lib.pick)` becomes
    /// `Lib.take(Lib.pick[String])` and quicklens's `copy$default$2` of a generic class
    /// `copy$default$2[Any]` (dotty's `adaptNoArgs` of a `PolyType` while retyping the expansion,
    /// then `interpolateTypeVars` at the application). Refuses an argument that is still a method
    /// once applied, as `def f[T](x: T): Int` passed for an `Int`.
    pub fn with_macro_poly_args(&mut self, apply: TNodeId, params: &[TypeId]) -> Result<(), Refusal> {
        let T::Apply { fun, args } = *self.tpd.tree(apply) else { return Ok(()) };
        let mut items = self.tpd.items(args).to_vec();
        let from = self.constraint.count();
        let mut applied_any = false;
        for (arg, &param) in items.iter_mut().zip(params) {
            let tpe = self.tpd.tpe(*arg);
            let info = self.method_info(tpe).unwrap_or(tpe);
            if self.u.poly(info).is_none() {
                continue;
            }
            let applied = self.with_type_vars(*arg)?;
            let found = self.u.widen(self.tpd.tpe(applied));
            if matches!(self.u.ty(found), Type::Method { .. } | Type::Poly { .. }) {
                return Err("a polymorphic method in a macro's result applied to type arguments only".into());
            }
            let required = self.u.by_name(param).unwrap_or(param);
            let mark = self.constraint.mark();
            if !self.conforms(found, required) {
                self.constraint.rollback(mark);
            }
            (*arg, applied_any) = (applied, true);
        }

        if applied_any {
            let args = self.tpd.list(&items);
            self.tpd.get_mut(apply).tree = T::Apply { fun, args };
            self.interpolate(apply, Pt::Any, from)?;
            self.define_tree_since(apply, from)?;
        }
        Ok(())
    }
}
