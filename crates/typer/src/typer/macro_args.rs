// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Adaptations of the arguments of a macro-built application: polymorphic ones and elements of a
//! repeated parameter.

use super::{Pt, Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{SymbolId, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Applies each polymorphic argument of application `apply` in a macro's result to type
    /// arguments inferred from its formal type in `formals`, as `Lib.take(Lib.pick)` becomes
    /// `Lib.take(Lib.pick[String])` and quicklens's `copy$default$2` of a generic class
    /// `copy$default$2[Any]` (dotty's `adaptNoArgs` of a `PolyType` while retyping the expansion,
    /// then `interpolateTypeVars` at the application). Refuses an argument that is still a method
    /// once applied, as `def f[T](x: T): Int` passed for an `Int`.
    pub fn with_macro_poly_args(&mut self, apply: TNodeId, formals: &[TypeId]) -> Result<(), Refusal> {
        let T::Apply { fun, args } = *self.tpd.tree(apply) else { return Ok(()) };
        let mut items = self.tpd.items(args).to_vec();
        let from = self.constraint.count();
        let mut applied_any = false;
        for (arg, &param) in items.iter_mut().zip(formals) {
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

    /// Wraps argument `arg` of a macro-built call of `meth`, passed to its repeated parameter of
    /// type `param` as one element, into a sequence literal, as `Lib.f(a)` for `def f(xs: Int*)`
    /// becomes `Lib.f([a : Int]*)` (dotty's `makeVarArg` while retyping the expansion).
    pub fn macro_vararg(&mut self, arg: TNodeId, param: TypeId, meth: Option<SymbolId>) -> TNodeId {
        let Some(elem) = self.repeated_param_elem(param) else { return arg };
        let elem = self.normalized_tuple_type(elem);
        let elem = self.java_object_elem(meth, elem);
        let seq = self.seq_literal(&[arg], elem, self.tpd.span(arg));
        if self.u.by_name(param).is_some()
            && let T::Typed { expr, .. } = *self.tpd.tree(seq)
        {
            self.type_seq_literal(expr);
        }
        seq
    }
}
