// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/TypeEval.scala
//! `scala.compiletime.ops` applications on constants folded (dotty's
//! `tryCompiletimeConstantFold`, see `folds.rs`), and compared (`compareCompiletimeAppliedType`).

use super::super::Cmp;
use super::any_folds::{ANY_OPS, TO_STRING};
use super::folds::{C, failure, fold};
use super::string_folds::STRING_OPS;
use crate::Kind;
use crate::tags::INTconst;
use crate::types::{Type, TypeId};

/// How many term references `widen_term_refs` widens.
const MAX_WIDENINGS: u32 = 64;

impl Cmp<'_> {
    /// The object of `scala.compiletime.ops` and the name of the operation `tycon` refers to.
    pub fn compiletime_op(&mut self, tycon: TypeId) -> Option<(String, String)> {
        let s = match *self.u.ty(tycon) {
            Type::Sym(_, s) => s,
            Type::TypeRef(..) => self.u.resolve_ref(tycon)?,
            _ => return None,
        };
        if self.u.symbol(s).kind != Kind::Type {
            return None;
        }
        let owner = self.u.full_name(self.u.symbol(s).owner?);
        let module = owner.strip_prefix("scala.compiletime.ops.")?.strip_suffix('$')?.to_owned();
        Some((module, self.u.symbol(s).name.clone()))
    }

    /// Whether `tycon` is `scala.compiletime.ops.int.S`.
    pub fn is_succ(&mut self, tycon: TypeId) -> bool {
        self.compiletime_op(tycon).is_some_and(|(m, n)| m == "int" && n == "S")
    }

    /// Whether `t` is a path, a constant, or an operation on such types only, as
    /// `a.type + 1` (dotty's `AppliedType.computeIsStable`).
    pub fn is_stable_operand(&mut self, t: TypeId) -> bool {
        if self.is_stable(t) {
            return true;
        }
        let Some((tycon, args)) = self.u.applied(t).map(|(c, a)| (c, a.to_vec())) else { return false };
        self.compiletime_op(tycon).is_some() && args.into_iter().all(|a| self.is_stable_operand(a))
    }

    /// The constant type operation application `t` folds to.
    pub fn fold_compiletime(&mut self, t: TypeId) -> Option<TypeId> {
        let (tycon, args) = self.u.applied(t)?;
        let args = args.to_vec();
        if let [arg] = args[..]
            && self.is_named_tuple_from(tycon)
        {
            return self.fields_of(tycon, arg);
        }
        let (module, name) = self.compiletime_op(tycon)?;
        let normal = self.normal_args(args.clone());
        if module == STRING_OPS {
            return self.fold_string(&name, &normal);
        }
        if module == ANY_OPS {
            return self.fold_any(&name, &args, &normal);
        }
        let values: Vec<C> = normal.iter().map(|&a| self.const_value(a)).collect::<Option<_>>()?;
        if name == TO_STRING && matches!(values[..], [C::Int(_)]) {
            return self.fold_any(&name, &args, &normal);
        }
        let folded = fold(&module, &name, &values)?;
        Some(self.u.intern_type(folded.to_type()))
    }

    /// Gives the message of the exception dotty's fold of operation application `t`, dealiased,
    /// throws, as `/ by zero` for `1 / 0` (dotty's `runConstantOp`).
    pub fn fold_failure(&mut self, t: TypeId) -> Option<&'static str> {
        let t = self.u.dealias(t);
        let (tycon, args) = self.u.applied(t)?;
        let args = args.to_vec();
        let (module, name) = self.compiletime_op(tycon)?;
        let normal = self.normal_args(args);
        let values: Vec<C> = normal.into_iter().map(|a| self.const_value(a)).collect::<Option<_>>()?;
        failure(&module, &name, &values)
    }

    /// Operation arguments `args` with term references widened, dealiased and normalized.
    fn normal_args(&mut self, args: Vec<TypeId>) -> Vec<TypeId> {
        args.into_iter()
            .map(|a| {
                let a = self.widen_term_refs(a);
                let a = self.u.dealias(a);
                self.normal(a)
            })
            .collect()
    }

    /// The constant `t` conforms to: a constant type, or one part of an intersection (dotty's
    /// `constValue`).
    pub fn const_value(&self, t: TypeId) -> Option<C> {
        match *self.u.ty(t) {
            Type::Constant(tag, bits) => C::of(tag, bits),
            Type::And(a, b) => self.const_value(a).or_else(|| self.const_value(b)),
            _ => None,
        }
    }

    /// The `Int` constant `t` conforms to, as `const_value`.
    pub fn int_constant(&self, t: TypeId) -> Option<i32> {
        match self.const_value(t)? {
            C::Int(n) => Some(n),
            _ => None,
        }
    }

    /// `t` with term references replaced by their underlying types, repeatedly.
    pub fn widen_term_refs(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_WIDENINGS {
            let term = match *self.u.ty(t) {
                Type::TermRef(..) => true,
                Type::Sym(_, s) => self.u.symbol(s).kind.is_term(),
                _ => false,
            };
            match term.then(|| self.u.widen_once(t)).flatten() {
                Some(w) => t = w,
                None => return t,
            }
        }
        t
    }

    /// `op <: other` (or `other <: op` if `from_below`) for an operation application `op`:
    /// `S[n]` as `n + 1`, `S[x]` against `n` as `x` against `n - 1`, others folded.
    pub fn compare_compiletime(&mut self, op: TypeId, other: TypeId, from_below: bool) -> bool {
        let Some((tycon, args)) = self.u.applied(op) else { return false };
        let args = args.to_vec();
        let (x, y) = if self.is_succ(tycon) {
            let [arg] = args[..] else { return false };
            match self.nat_value(arg) {
                Some(n) if n < i32::MAX as i64 => {
                    (self.u.intern_type(Type::Constant(INTconst, n + 1)), other)
                }
                _ => match self.nat_value(other) {
                    Some(n) if n > 0 => (arg, self.u.intern_type(Type::Constant(INTconst, n - 1))),
                    _ => return false,
                },
            }
        } else {
            match self.fold_compiletime(op) {
                Some(folded) => (folded, other),
                None => return false,
            }
        };
        if from_below { self.recur(y, x) } else { self.recur(x, y) }
    }
}
