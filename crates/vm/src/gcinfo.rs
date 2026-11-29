//! The program's weak reference handler, and the portable heap's cap.

use crate::Vm;
use crate::interp::Flow;

/// The id of the first array class in native executables' type tests;
/// `scala.scalanative.runtime.Array` has the one before.
pub const FIRST_ARRAY: i32 = 13;

#[derive(Default)]
pub struct GcClasses {
    /// The program's function to run after a collection cleared weak references.
    pub weak_handler: Option<u64>,
}

impl Vm {
    /// `scalanative_GC_set_weak_references_collected_callback(f)`: `f` runs at the next call
    /// after such a collection, not inside the allocation that collected.
    pub fn set_weak_handler(&mut self, f: u64) {
        self.gc_classes.weak_handler = (f != 0).then_some(f);
        self.heap.watch_weak_refs();
    }

    pub fn run_weak_handler(&mut self) -> Flow<()> {
        if let Some(f) = self.gc_classes.weak_handler {
            self.call_value(f, &[])?;
        }
        Ok(())
    }

    /// Collects first if `collect` and due, then throws `OutOfMemoryError` if allocations
    /// passed the cap (portable mode); runs at calls and loop back-edges.
    #[cfg(portable)]
    pub fn heap_safepoint(&mut self, collect: bool) -> Flow<()> {
        if collect {
            self.heap.collect_if_due();
        }
        match self.heap.take_over_cap() {
            true => self.throw_new("java.lang.OutOfMemoryError").map(drop),
            false => Ok(()),
        }
    }

    /// Makes `bytes` of live objects the most before `OutOfMemoryError` (portable mode).
    #[cfg(portable)]
    pub fn set_heap_cap(&mut self, bytes: usize) {
        self.heap.set_cap(bytes);
    }

    /// Makes every safepoint collect and freed memory hold garbage (portable mode), which shows
    /// objects the VM holds without rooting them.
    #[cfg(portable)]
    pub fn stress_collections(&mut self) {
        self.heap.stress();
    }

    /// Bytes of objects allocated and not yet collected (portable mode).
    #[cfg(portable)]
    pub fn heap_used(&self) -> usize {
        self.heap.used()
    }
}
