// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ProtectedAccessors.scala
//! Protected members selected through a path that would need a protected accessor.

use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::protected_access::host_for_accessor_of;
use names::nme;
use syntax::ast::NodeId;
use tasty::tags::{PROTECTED, PROTECTEDqualified};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports protected `sym` selected by `id` from a path of type `qual_tpe` other than `this` or
    /// `super`, outside its access boundary, from a class not deriving from its owner, a class,
    /// unless the path derives from the class hosting its accessor, or it is a constructor of a
    /// parent of the class whose parent calls `ctx` is in and `new` the qualifier (dotty's
    /// `ProtectedAccessors.needsAccessor`, `ifNoHost`). Refuses a path not of the hosting class.
    pub fn check_protected_path(
        &mut self,
        (id, sym): (NodeId, SymbolId),
        qual_tpe: TypeId,
        new: bool,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        let flags = self.u.symbol(sym).flags;
        if !(flags.has(PROTECTED) || flags.has(PROTECTEDqualified))
            || matches!(self.u.ty(qual_tpe), Type::This(_) | Type::Super(..))
            || self.inside_boundary_of(sym, ctx)
        {
            return Ok(());
        }
        let parent = self.u.symbol(sym).owner;
        let enclosing = self.enclosing_class(ctx.owner);
        if parent.is_some_and(|p| self.u.is_trait(p) || enclosing.is_some_and(|c| self.u.derives_from(c, p)))
        {
            return Ok(());
        }

        let host = enclosing.and_then(|c| host_for_accessor_of(self.u, sym, c));
        let qual_class = self.u.widen(qual_tpe);
        let qual_class = self.u.class_symbol(qual_class);
        if host.zip(qual_class).is_some_and(|(h, q)| self.u.derives_from(q, h)) {
            return Ok(());
        }
        let super_call = new
            && self.u.symbol(sym).name == nme::CONSTRUCTOR
            && self.super_call_class(ctx).zip(parent).is_some_and(|(c, p)| self.u.derives_from(c, p));
        if super_call {
            return Ok(());
        }
        if host.is_some() {
            return Err(Refusal::gap("protected member through a path"));
        }

        let from = enclosing.map_or_else(String::new, |c| self.syms.described(self.u, c));
        let text = format!("illegal access to protected {} from {from}", self.shown_located(sym));
        self.refchecks_error(self.ast.span(id), text);
        Ok(())
    }

    /// Whether `ctx` is inside the access boundary of protected `sym` seen from its package, which
    /// a plain `protected` widens to that package (dotty's `insideBoundaryOf`).
    fn inside_boundary_of(&mut self, sym: SymbolId, ctx: Ctx) -> bool {
        let Some(mut boundary) = self.access_boundary(sym) else { return true };
        let owner = self.u.symbol(sym).owner;
        if self.u.symbol(sym).flags.has(PROTECTED) && Some(boundary) == owner {
            boundary = self.enclosing_package(boundary);
        }
        self.is_within(boundary, sym, ctx)
    }
}
