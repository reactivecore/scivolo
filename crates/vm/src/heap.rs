//! Raw memory: objects and arrays in Scala Native's Immix collector, a never-freed permanent
//! heap for runtime metadata, modules and literals, and the only place the VM reads or writes
//! memory by address.
//!
//! Addresses come from interpreted NIR, which the VM trusts the way a CPU trusts the machine
//! code it runs: NIR may compute any address, and a wrong one is a bug in that program.
//!
//! The collector finds live objects from the native stack, the frame stack and the permanent
//! heap, all scanned conservatively; see ADR 0004.

#[cfg(not(portable))]
mod collector;
mod live;
#[cfg(portable)]
mod portable;
mod region;
mod roots;

#[cfg(not(portable))]
use collector::Collector;
pub use live::LiveObject;
#[cfg(portable)]
use portable::Collector;
#[cfg(portable)]
pub use portable::HEAP_CAP;
pub use region::{Blob, Trained};
pub use roots::ThreadRoots;

use crate::layout::{ARRAY_HEADER, ARRAY_LENGTH, ARRAY_STRIDE};
use region::Region;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, Ordering};

const CHUNK: usize = 1 << 20;
const ALIGN: usize = 16;

pub struct Heap {
    cur: usize,
    end: usize,
    pub allocated: usize,
    region: Option<Region>,
    gc: Collector,
}

impl Heap {
    /// Starts the collector on the calling thread, whose stack spans `stack`, in training if
    /// the region is mapped. `symbol` finds C runtime functions.
    pub fn new(symbol: impl Fn(&str) -> Option<usize>, stack: (usize, usize)) -> Result<Self, String> {
        static STARTED: AtomicBool = AtomicBool::new(false);
        if STARTED.swap(true, Ordering::SeqCst) {
            return Err("the collector serves one VM per process".into());
        }
        let gc = Collector::new(symbol)?;
        let region = Region::map();
        gc.start(stack);
        Ok(Self { cur: 0, end: 0, allocated: 0, region, gc })
    }

    /// A zeroed object of `size` bytes whose header points to `rtti`; may collect first.
    pub fn object(&mut self, rtti: usize, size: usize) -> usize {
        if let Some(obj) = self.train(size) {
            write(obj, rtti);
            return obj;
        }
        self.gc.alloc(rtti, size)
    }

    /// A zeroed array of `len` elements of `stride` bytes; may collect first.
    pub fn array(&mut self, rtti: usize, len: usize, stride: usize) -> usize {
        if let Some(arr) = self.train(ARRAY_HEADER as usize + len * stride) {
            write(arr, rtti);
            write(arr + ARRAY_LENGTH, len as i32);
            write(arr + ARRAY_STRIDE, stride as i32);
            return arr;
        }
        self.gc.alloc_array(rtti, len, stride)
    }

    /// `size` zeroed bytes aligned to 16 holding `blob` that are never freed; the collector
    /// scans them.
    pub fn permanent(&mut self, size: usize, blob: Blob) -> usize {
        let size = size.max(1).next_multiple_of(ALIGN);
        self.allocated += size;
        let gc = &mut self.gc;
        if let Some(addr) = self.region.as_mut().and_then(|r| r.alloc(size, blob, |l, h| gc.add_roots(l, h)))
        {
            return addr;
        }
        if size > CHUNK / 4 {
            return self.chunk(size);
        }
        if self.cur + size > self.end {
            self.cur = self.chunk(CHUNK);
            self.end = self.cur + CHUNK;
        }
        let addr = self.cur;
        self.cur += size;
        addr
    }

    fn train(&mut self, size: usize) -> Option<usize> {
        let gc = &mut self.gc;
        self.region.as_mut()?.train(size.next_multiple_of(ALIGN), |low, high| gc.add_roots(low, high))
    }

    fn chunk(&mut self, size: usize) -> usize {
        let layout = Layout::from_size_align(size, ALIGN).expect("allocation size overflows");
        // SAFETY: `layout` has a non-zero size.
        let ptr = unsafe { System.alloc_zeroed(layout) } as usize;
        assert!(ptr != 0, "out of memory allocating {size} bytes");
        self.gc.add_roots(ptr, ptr + size);
        ptr
    }
}

/// `len` zeroed bytes of fresh address space, at `hint` if that is free.
#[cfg(not(portable))]
fn map(hint: usize, len: usize) -> Option<usize> {
    // SAFETY: an anonymous private mapping without `MAP_FIXED` touches no existing memory.
    let addr = unsafe {
        libc::mmap(
            hint as *mut libc::c_void,
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE,
            -1,
            0,
        )
    };
    (addr != libc::MAP_FAILED).then_some(addr as usize)
}

/// Releases `len` bytes `map` returned at `addr`, of which nothing was handed out.
#[cfg(not(portable))]
fn unmap(addr: usize, len: usize) {
    // SAFETY: the caller's contract; nothing refers to the mapping.
    unsafe { libc::munmap(addr as *mut libc::c_void, len) };
}

/// Addresses below this lie in the page every platform leaves unmapped; accessing them is a
/// VM or program bug that panics instead of faulting.
const NULL_PAGE: usize = 4096;

/// Reads a `T` at `addr`, which the running program vouches for.
pub fn read<T: Copy>(addr: usize) -> T {
    assert!(addr >= NULL_PAGE, "read of address {addr:#x}");
    // SAFETY: the trusted program owns `addr..addr + size_of::<T>()`, see the module
    // documentation and ADR 0002; the read tolerates misalignment.
    unsafe { (addr as *const T).read_unaligned() }
}

/// Copies `len` bytes from `from` to `to`, which the running program vouches for.
pub fn copy(from: usize, to: usize, len: usize) {
    assert!(from >= NULL_PAGE && to >= NULL_PAGE, "copy between {from:#x} and {to:#x}");
    // SAFETY: as for `read`; `copy` tolerates overlapping ranges.
    unsafe { std::ptr::copy(from as *const u8, to as *mut u8, len) }
}

/// Sets `len` bytes at `addr` to zero, which the running program vouches for.
pub fn zero(addr: usize, len: usize) {
    fill(addr, len, 0);
}

/// Sets `len` bytes at `addr` to `byte`, which the running program vouches for.
pub fn fill(addr: usize, len: usize, byte: u8) {
    assert!(addr >= NULL_PAGE, "filling address {addr:#x}");
    // SAFETY: as for `read`.
    unsafe { std::ptr::write_bytes(addr as *mut u8, byte, len) }
}

/// Writes a `T` at `addr`, which the running program vouches for.
pub fn write<T: Copy>(addr: usize, value: T) {
    assert!(addr >= NULL_PAGE, "write of address {addr:#x}");
    // SAFETY: as for `read`.
    unsafe { (addr as *mut T).write_unaligned(value) }
}
