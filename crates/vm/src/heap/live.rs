/// An object or array of the collected heap that a collection kept, its size rounded up to the
/// allocation's.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveObject {
    pub addr: usize,
    pub size: usize,
}

impl LiveObject {
    /// Iterates over its words, the header among them.
    pub fn words(self) -> impl Iterator<Item = usize> {
        (self.addr..self.addr + self.size).step_by(size_of::<u64>()).map(|at| super::read::<u64>(at) as usize)
    }
}
