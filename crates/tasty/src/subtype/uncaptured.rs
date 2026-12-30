// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Wildcards within type arguments that are compared without being captured.

use super::Cmp;
use crate::types::TypeId;
use crate::{ANY, NOTHING, SymbolId};

impl Cmp<'_> {
    /// Compares argument `x` with `y` at a place of `variance` whose type parameter has the bounds
    /// `lo` and `hi`, a wildcard `x` with a type `y` by these (dotty's `compareCaptured` without a path to
    /// capture on).
    pub fn uncaptured_sub_arg(
        &mut self,
        x: TypeId,
        y: TypeId,
        variance: i8,
        (lo, hi): (TypeId, TypeId),
    ) -> bool {
        if self.written_bounds(x).is_none() || self.written_bounds(y).is_some() {
            return self.sub_arg(x, y, variance, Some((lo, hi)), (false, None));
        }
        match variance {
            1 => self.recur(hi, y),
            -1 => self.recur(y, lo),
            _ => false,
        }
    }

    /// Gives `Nothing` and `Any` for a type parameter `p` declared without bounds, else `None`.
    pub fn absent_bounds(&mut self, p: SymbolId) -> Option<(TypeId, TypeId)> {
        let info = self.u.info(p);
        self.u.bounds(info).filter(|&b| b == (NOTHING, ANY))
    }
}
