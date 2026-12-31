//! Bounds as TASTy states them.

use super::Decoder;
use crate::types::{Type, TypeId};
use crate::{ANY, NOTHING, NodeId};
use names::tpnme;

/// The package of `Any` and `Nothing`.
const SCALA: &str = "scala";

impl Decoder<'_> {
    /// Decodes the bounds `lo` and `hi`: `Nothing` and `Any`, which TASTy refers to by name, as the types
    /// that bounds from sources have.
    pub fn stated_bounds(&mut self, lo: NodeId, hi: NodeId) -> Type {
        let (lo, hi) = (self.ty(lo), self.ty(hi));
        let lo = if self.is_scala_class(lo, tpnme::NOTHING) { NOTHING } else { lo };
        let hi = if self.is_scala_class(hi, tpnme::ANY) { ANY } else { hi };
        Type::Bounds(lo, hi)
    }

    /// Checks whether `t` refers by name to class `name` of package `scala`.
    fn is_scala_class(&self, t: TypeId, name: &str) -> bool {
        match *self.types.get(t) {
            Type::TypeRef(prefix, n) => self.types.name(n) == name && self.is_package(prefix, SCALA),
            _ => false,
        }
    }
}
