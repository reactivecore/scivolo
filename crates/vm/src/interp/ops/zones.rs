// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//   nativelib/src/main/scala/scala/scalanative/runtime/Arrays.scala
//! Allocations in a safe zone (`scala.scalanative.memory.SafeZone`).

use crate::Vm;
use crate::class::ClassId;
use crate::heap;
use crate::interp::Flow;
use crate::layout::{ARRAY_HEADER, ARRAY_LENGTH, ARRAY_STRIDE};

/// The signature of `SafeZone.allocImpl(cls: RawPtr, size: RawSize): RawPtr`.
const ALLOC_IMPL: &str = "D9allocImplR_wR_EO";

impl Vm {
    /// Allocates an instance of class `cls` in safe zone `zone` (`Lower`'s `classalloc` with a
    /// zone): `zone.allocImpl`, which throws once the zone is closed.
    pub fn zone_object(&mut self, cls: ClassId, zone: u64) -> Flow {
        let (rtti, size) = (self.class(cls).rtti as u64, self.class(cls).size as u64);
        self.alloc_impl(zone, rtti, size)
    }

    /// Allocates array class `cls` of length `len` in safe zone `zone` (`Lower`'s `arrayalloc`
    /// with a zone, calling `<Elem>Array.alloc(length, zone)`).
    pub fn zone_array(&mut self, cls: ClassId, len: usize, zone: u64) -> Flow {
        let (elem, rtti) = (self.class(cls).array_elem.unwrap_or(8) as usize, self.class(cls).rtti);
        let arr = self.alloc_impl(zone, rtti as u64, (ARRAY_HEADER as usize + elem * len) as u64)? as usize;
        heap::write(arr + ARRAY_LENGTH, len as i32);
        heap::write(arr + ARRAY_STRIDE, elem as i32);
        Ok(arr as u64)
    }

    fn alloc_impl(&mut self, zone: u64, rtti: u64, size: u64) -> Flow {
        if zone == 0 {
            return self.null_pointer();
        }
        let sig = nir::StrId(self.world.pool.strings.intern(ALLOC_IMPL.into()));
        let f = self.virtual_method(zone as usize, sig)?;
        self.call(f, &[zone, rtti, size])
    }
}
