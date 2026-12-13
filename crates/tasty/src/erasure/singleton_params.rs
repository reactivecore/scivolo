// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The singleton types of a method's parameters in its own type, as its erasure reads them.

use super::signatures::ParamClause;
use crate::Universe;
use crate::types::{Type, TypeId};

impl Universe {
    /// Determines the type that `t` has in a method type with `clauses`: for `x.type` of a
    /// parameter `x` of a clause, the type of `x` there, else `t`.
    pub fn singleton_param_type(&mut self, mut t: TypeId, clauses: &[ParamClause]) -> TypeId {
        for _ in clauses.iter().flat_map(|(_, params)| params) {
            let Some(info) = self.singleton_param_info(t, clauses) else { break };
            t = info;
        }
        t
    }

    /// Replaces `x.type` of each parameter `x` of `clauses` by the type of `x` there
    /// (`singleton_param_type`) where the erasure of `t` depends on it: as `t` itself, as an array's
    /// element and as a side of an intersection or a union, as `Array[x.type]` by `Array[Int]` for
    /// `x: T` of a `Base[T]` seen from a subclass of `Base[Int]`.
    pub fn singleton_params_widened(&mut self, t: TypeId, clauses: &[ParamClause]) -> TypeId {
        let t = self.singleton_param_type(t, clauses);
        let ty = *self.ty(t);
        match ty {
            Type::Applied(tycon, args) if self.class_name(tycon).as_deref() == Some(crate::defn::ARRAY) => {
                let args = self.types_of(args).to_vec();
                let args: Vec<_> =
                    args.into_iter().map(|a| self.singleton_params_widened(a, clauses)).collect();
                self.intern_applied(tycon, &args)
            }
            Type::And(a, b) => {
                let sides = [a, b].map(|side| self.singleton_params_widened(side, clauses));
                self.intern_type(Type::And(sides[0], sides[1]))
            }
            Type::Or(a, b, soft) => {
                let sides = [a, b].map(|side| self.singleton_params_widened(side, clauses));
                self.intern_type(Type::Or(sides[0], sides[1], soft))
            }
            _ => t,
        }
    }

    /// Determines the declared type of parameter `x` of `clauses` for `t`, `x.type`, its
    /// references to parameters of `clauses` by binder; `None` for another type.
    pub fn singleton_param_info(&mut self, t: TypeId, clauses: &[ParamClause]) -> Option<TypeId> {
        let as_refs = |u: &mut Self, t| clauses.iter().fold(t, |r, (b, ps)| u.param_syms_as_refs(r, ps, *b));
        let as_ref = as_refs(self, t);
        let (binder, i) = self.param_ref(as_ref)?;
        let (_, params) = clauses.iter().find(|(b, _)| *b == binder)?;
        let &(_, param) = params.get(i as usize)?;
        Some(as_refs(self, param))
    }
}
