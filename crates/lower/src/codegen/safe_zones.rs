// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//! Allocations in a safe zone (nscplugin's `genSafeZoneAlloc`).

use super::Gen;
use crate::{Result, unsupported};
use names::nme;
use nir::ValId;
use syntax::ast::Span;
use typer::tpd::{TNodeId, Tree};

/// Scala Native's `SafeZoneAllocator.allocate`: owner and method name.
pub const ALLOCATE: (&str, &str) = ("scala.scalanative.runtime.SafeZoneAllocator$", "allocate");

impl Gen<'_, '_> {
    /// Generates `allocate(sz, obj)` of `SafeZoneAllocator`, which `sz alloc obj` and
    /// `SafeZone.alloc(obj)` expand to: zone `sz`, then `obj`, a `new C(...)` or a
    /// `new Array[T](n)`, allocated in that zone. Refuses another `obj`, which nscplugin rejects.
    pub fn gen_safe_zone_alloc(&mut self, args: &[TNodeId], span: Span) -> Result<ValId> {
        let &[sz, obj] = args else {
            return unsupported(span, "`SafeZoneAllocator.allocate` without two arguments");
        };
        let Some(creation) = self.creation(obj) else {
            return unsupported(
                self.l.tpd.span(obj),
                "`SafeZoneAllocator.allocate` of an expression that is not `new`",
            );
        };
        let zone = self.gen_expr(sz)?;
        let outer = self.m.zone.replace((creation, zone));
        let v = self.gen_expr(obj);
        let unused = std::mem::replace(&mut self.m.zone, outer).is_some();
        if unused && v.is_ok() {
            return unsupported(self.l.tpd.span(obj), "this allocation in a safe zone");
        }
        v
    }

    /// Takes the safe zone that instance creation `t` allocates in, if any.
    pub fn zone_of(&mut self, t: TNodeId) -> Option<ValId> {
        self.m.zone.take_if(|&mut (c, _)| c == t).map(|(_, zone)| zone)
    }

    /// The instance creation `t` is, past ascriptions: a `new C(...)` or `new Array[T](n)`.
    fn creation(&self, mut t: TNodeId) -> Option<TNodeId> {
        while let Tree::Typed { expr, .. } = *self.l.tpd.tree(t) {
            t = expr;
        }
        let Tree::Apply { fun, .. } = *self.l.tpd.tree(t) else { return None };
        let fun = if let Tree::TypeApply { fun, .. } = *self.l.tpd.tree(fun) { fun } else { fun };
        let Tree::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return None };
        let new = matches!(self.l.tpd.tree(qualifier), Tree::New { .. });
        (new && self.l.u.symbol(self.l.tpd.sym(fun)?).name == nme::CONSTRUCTOR).then_some(t)
    }
}
