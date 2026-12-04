//! The marks of the `map` calls of `for` comprehensions that `DropForMap` reads.

use super::{TNodeId, Tpd};

impl Tpd {
    /// Marks `id`, the `map` call a `for` ends in, as one returning its generator's pattern or
    /// `()` (dotty's `TrailingForMap`).
    pub fn mark_trailing_map(&mut self, id: TNodeId) {
        self.trailing_maps.insert(id);
    }

    pub fn unmark_trailing_map(&mut self, id: TNodeId) {
        self.trailing_maps.remove(&id);
    }

    pub fn is_trailing_map(&self, id: TNodeId) -> bool {
        self.trailing_maps.contains(&id)
    }

    /// Marks `id`, the call of a `for`'s generator followed by several value definitions, as one
    /// whose receiver's `map` alternatives differ in result type (dotty's `TuplingMigrationForMap`
    /// on such a call).
    pub fn mark_tupling_map(&mut self, id: TNodeId) {
        self.tupling_maps.insert(id);
    }

    pub fn is_tupling_map(&self, id: TNodeId) -> bool {
        self.tupling_maps.contains(&id)
    }
}
