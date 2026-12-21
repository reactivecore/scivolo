// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The upper bounds of applied abstract type constructors, and the types they make any-kinded.

use super::Typer;
use super::implicits::translucent;
use tasty::{Kind, Type, TypeId};

/// How many upper bounds `has_any_kind` follows.
const ANY_KIND_DEPTH: u32 = 16;

impl Typer<'_> {
    /// Finds the upper bound of `t`, an abstract type or type parameter applied to arguments, as
    /// `[A] =>> Any` of `F[Int]` with `F[X] <: [A] =>> Any` (dotty's `AppliedType.superType`).
    pub fn applied_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let (tycon, args) = self.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))?;
        if matches!(self.u.ty(tycon), Type::Applied(..)) {
            let hi = self.applied_upper(tycon)?;
            return Some(self.applied_to(hi, args));
        }
        if self.u.sym_of(tycon).is_some_and(|s| self.u.is_class(s)) {
            return None;
        }
        self.u.upper_step(t).filter(|&hi| hi != t)
    }

    /// Checks whether `t` is `AnyKind`, bounded by it or stands for such a type, as `X` of
    /// `X <: AnyKind` or `T[AnyKind]` of `opaque type T[X <: AnyKind] = X`, which is no type of a
    /// value (dotty's `hasAnyKind`).
    pub fn has_any_kind(&mut self, t: TypeId) -> bool {
        let mut t = t;
        for _ in 0..ANY_KIND_DEPTH {
            t = translucent(self, t);
            if let Some(c) = self.u.referenced(t).filter(|&s| self.u.symbol(s).kind == Kind::Class) {
                return c == self.u.defn().any_kind;
            }
            t = match *self.u.ty(t) {
                Type::Refined(parent, ..) => parent,
                _ => match self.member_upper(t).filter(|&hi| hi != t) {
                    Some(hi) => hi,
                    None => return false,
                },
            };
        }
        false
    }

    /// Finds what `t` stands for or is bounded by, a type member as its prefix refines or binds it:
    /// `Int` for `t.X` of `t: T { type X <: Int }` with `type X <: AnyKind` in `T`; `Any` for a
    /// member another part of the prefix declares too.
    fn member_upper(&mut self, t: TypeId) -> Option<TypeId> {
        if let Type::Sym(Some(prefix), s) = *self.u.ty(t) {
            let prefix = match *self.u.ty(prefix) {
                Type::This(c) => self
                    .u
                    .class_symbol(c)
                    .filter(|&k| self.u.given_self_type(k).is_some())
                    .map_or(prefix, |k| self.u.self_type(k)),
                _ => prefix,
            };
            let info = self.u.refinement_info(prefix, s);
            let info = info.or_else(|| self.u.class_param_info(prefix, s));
            if info.is_none() && !self.u.overriders(prefix, s).is_empty() {
                return Some(tasty::ANY);
            }
            let upper =
                info.and_then(|i| self.u.bounds(i).map(|(_, hi)| hi).or_else(|| self.u.type_alias(i)));
            if upper.is_some() {
                return upper;
            }
        }
        self.u.upper_step(t)
    }
}
