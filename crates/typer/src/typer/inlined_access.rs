// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Whether what inlined code refers to is accessible where the code ends up (dotty's
//! `InlineTyper.ensureAccessible`).

use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::defn::{PUBLIC_IN_BINARY, type_ref};
use syntax::ast::Span;
use tasty::tags::MUTABLE;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports `CannotBeAccessed` at `at`, about inlined code at `inner`, if `sym` selected through
    /// `prefix` is not accessible in `ctx`: `new A()` in an inline method of object `Test`, `A`
    /// its private class, called outside `Test`. Accepts a type alias whose alias is accessible,
    /// a stable member of a constant type, a `@publicInBinary` term and an accessible inherited
    /// member of the same name (dotty's `InlineTyper.ensureAccessible`, `accessibleType`).
    /// Refuses an inaccessible reference whose message it does not show.
    pub fn check_inlined_access(
        &mut self,
        sym: SymbolId,
        prefix: TypeId,
        ctx: Ctx,
        (at, inner): (Span, Span),
    ) -> Result<(), Refusal> {
        let prefix = self.object_ref(prefix);
        if self.is_accessible_from(sym, Some(prefix), ctx) || self.inlined_access_allowed(sym, prefix, ctx) {
            return Ok(());
        }
        let Some(message) = self.cannot_be_accessed_message(sym, prefix, ctx) else {
            return Err(Refusal::gap("an inaccessible reference in inlined code"));
        };
        self.inlined_error_at(at, inner, message);
        Ok(())
    }

    /// `prefix`, a reference to object `O` in place of `O.this`, as inlined code refers to it.
    fn object_ref(&mut self, prefix: TypeId) -> TypeId {
        let Type::This(c) = *self.u.ty(prefix) else { return prefix };
        let module = self.u.class_symbol(c).filter(|&k| self.u.is_module_class(k));
        match module.and_then(|k| self.u.source_module(k)) {
            Some(m) => type_ref(self.u, m),
            None => prefix,
        }
    }

    /// Whether inaccessible `sym`, selected through `prefix`, may stay in inlined code in `ctx`:
    /// an accessible alias, a constant stable member, a `@publicInBinary` term or an accessible
    /// inherited member of the same name stands for it.
    fn inlined_access_allowed(&mut self, sym: SymbolId, prefix: TypeId, ctx: Ctx) -> bool {
        let s = self.u.symbol(sym);
        let (kind, mutable, name) = (s.kind, s.flags.has(MUTABLE), s.name.clone());
        if kind.is_term() && self.u.is_annotated(sym, PUBLIC_IN_BINARY) {
            return true;
        }
        let info = self.u.info(sym);
        match *self.u.ty(info) {
            Type::Alias(alias) => {
                return match *self.u.ty(alias) {
                    Type::Sym(Some(p), s) => {
                        self.is_accessible_from(s, Some(p), ctx) || self.inlined_access_allowed(s, p, ctx)
                    }
                    _ => true,
                };
            }
            Type::Constant(..) | Type::Str(_) if kind == Kind::Val && !mutable => return true,
            _ => {}
        }
        let inherited = self.non_private_members(prefix, &name);
        inherited.into_iter().any(|m| m != sym && self.is_accessible_from(m, Some(prefix), ctx))
    }
}
