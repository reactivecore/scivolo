//! What the VM tells the collector: the roots of green threads.

/// The roots of one green thread: its frame stack's `[low, top]` bounds, and `low..high` of its
/// native stack while suspended (empty while it runs).
#[repr(C)]
pub struct ThreadRoots {
    pub frames: *const usize,
    pub low: usize,
    pub high: usize,
}
