// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/typer/ConstFold.scala
//! Operations on constants typed by their results (dotty's `ConstFold`, which also runs when
//! a copied tree is typed again).

use super::Inlining;
use super::purity::PRIMITIVE_OWNERS;
use crate::tpd::{TNodeId, Tree as T, constant_type_of};
use crate::typer::const_ops::{fold_binop, fold_unop};
use tasty::TypeId;

/// The types of the operands of a selection or application, whose change makes dotty type a copy
/// of the tree again (`TypedTreeCopier`).
#[derive(Clone, Copy, PartialEq)]
pub struct OperandTypes {
    /// The type of a selection's qualifier; that of an applied method's, widened if unstable, as
    /// the method's type has it.
    qualifier: Option<TypeId>,
    arg: Option<TypeId>,
}

impl Inlining<'_> {
    /// Determines the types of the operands of `t`, a selection or the application of a selected
    /// method to one argument.
    pub fn operand_types(&mut self, t: TNodeId) -> Option<OperandTypes> {
        match *self.tpd.tree(t) {
            T::Select { qualifier, .. } => {
                Some(OperandTypes { qualifier: self.tpd.get(qualifier).tpe, arg: None })
            }
            T::Apply { fun, args } => {
                let (&T::Select { qualifier, .. }, &[arg]) = (self.tpd.tree(fun), self.tpd.items(args))
                else {
                    return None;
                };
                let qualifier = self.tpd.get(qualifier).tpe.map(|q| self.widen_if_unstable(q));
                Some(OperandTypes { qualifier, arg: self.tpd.get(arg).tpe })
            }
            _ => None,
        }
    }

    /// Folds `t` as `fold_constants` does if the types of its operands are no longer `before`:
    /// `two(1) == 2` stays a comparison when the call of `inline def two(x: Int): Int` expands,
    /// `1 + k` becomes `3` when that of `inline def k: Int = 2` does.
    pub fn fold_retyped(&mut self, t: TNodeId, before: Option<OperandTypes>) {
        if before.is_some() && self.operand_types(t) != before {
            self.fold_constants(t);
        }
    }

    /// Gives selection or application `t` the constant type of its operation on constants, if it
    /// is one.
    pub fn fold_constants(&mut self, t: TNodeId) {
        let folded = match *self.tpd.tree(t) {
            T::Select { qualifier, name } => {
                let owner = self.tpd.sym(t).and_then(|s| self.u.symbol(s).owner).map(|o| self.u.full_name(o));
                let primitive = owner.is_some_and(|o| PRIMITIVE_OWNERS.contains(&o.as_str()));
                let x = if primitive { self.constant_operand(qualifier) } else { None };
                x.and_then(|x| fold_unop(self.names.text(name.name), &x))
            }
            T::Apply { fun, args } => match (self.tpd.tree(fun).clone(), self.tpd.items(args)) {
                (T::Select { qualifier, name }, &[arg]) => {
                    match (self.constant_operand(qualifier), self.constant_operand(arg)) {
                        (Some(x), Some(y)) => fold_binop(self.names.text(name.name), &x, &y),
                        _ => None,
                    }
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(c) = folded {
            self.tpd.get_mut(t).tpe = Some(constant_type_of(self.u, &c));
        }
    }
}
