// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/InlineReducer.scala
//! The types a `summonFrom` pattern such as `case l: Link[T, s]` binds (dotty's `reducePattern`
//! of an implicit pattern: `registerAsGadtSyms`, `searchImplicit`, `addTypeBindings`).

use super::Reducer;
use crate::inlining::Unsupported;
use crate::inlining::quote_match::{bind_variances, bound_types};
use crate::tpd::TNodeId;
use crate::typer::stability::is_stable_path;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId};

impl Reducer<'_, '_> {
    /// Summons evidence of pattern type `tpe`, which binds the types `binds`, at `at`: searched
    /// for `tpe` with each bind a wildcard of its bounds, each bind then bound to the type the
    /// evidence's type gives it, approximated as dotty approximates its GADT bounds; `Ok(None)`
    /// if there is none. Refuses a pattern type in which a bind occurs more than once or in the
    /// bounds of a bind, and evidence whose type does not conform to `tpe`.
    pub fn summon_binding(
        &mut self,
        tpe: TypeId,
        binds: &[SymbolId],
        at: Span,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let refused: Unsupported = (at, "type binding in a summonFrom pattern").into();
        let mut occurrences = vec![0usize; binds.len()];
        self.i.u.map_type(tpe, &mut |u, part| {
            if let Some((None, s)) = u.sym_ref(part)
                && let Some(i) = binds.iter().position(|&b| b == s)
            {
                occurrences[i] += 1;
            }
            None
        });
        if occurrences.iter().any(|&n| n != 1) {
            return Err(refused);
        }

        let mut wildcards = Vec::with_capacity(binds.len());
        for &b in binds {
            let info = self.i.u.info(b);
            let Some((lo, hi)) = self.i.u.bounds(info) else { return Err(refused) };
            if binds.iter().any(|&o| self.i.mentions(lo, o) || self.i.mentions(hi, o)) {
                return Err(refused);
            }
            wildcards.push(self.i.u.intern_type(Type::Bounds(lo, hi)));
        }
        let searched = self.i.u.map_type(tpe, &mut |u, part| match u.sym_ref(part) {
            Some((None, s)) => binds.iter().position(|&b| b == s).map(|i| wildcards[i]),
            _ => None,
        });

        let Some(evidence) = self.i.summon(searched, at)? else { return Ok(None) };
        let found = self.i.tpd.tpe(evidence);
        let variances = bind_variances(self.i.u, tpe, binds);
        let types = bound_types(self.i.u, found, tpe, &variances).map_err(|w| (at, w))?.ok_or(refused)?;
        self.type_bindings.extend(binds.iter().copied().zip(types));
        if self.i.u.is_subtype(found, tpe) {
            return Ok(Some(evidence));
        }
        let target = self.gadt_cast_target(found, tpe).ok_or((at, "GADT cast to an unstable type"))?;
        Ok(Some(self.i.cast(evidence, target)?))
    }

    /// The type evidence of type `found` is cast to as it conforms to pattern type `tpe` only by
    /// the types the pattern binds: `tpe`, or for a path `found & W & tpe` with `W` its widened
    /// type (dotty's `insertGadtCast`); `None` if that intersection is not a stable type.
    fn gadt_cast_target(&mut self, found: TypeId, tpe: TypeId) -> Option<TypeId> {
        if !is_stable_path(self.i.u, found) {
            return Some(tpe);
        }
        let widened = self.i.u.widen(found);
        let concrete = |u: &mut tasty::Universe, t: TypeId| {
            let d = u.dealias(t);
            u.class_symbol(d).is_some_and(|c| u.is_class(c))
        };
        if !concrete(self.i.u, widened) || !concrete(self.i.u, tpe) {
            return None;
        }
        let path = self.i.u.intern_type(Type::And(found, widened));
        Some(self.i.u.intern_type(Type::And(path, tpe)))
    }
}
