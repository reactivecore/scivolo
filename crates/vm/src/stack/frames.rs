//! The interpreter's frame stack: slots, `stackalloc` memory and escaping variables of every
//! active call of one thread.

const ALIGN: usize = 16;

/// The end of the frame stack only `StackOverflowError` construction may use.
#[cfg(not(portable))]
const RESERVE: usize = 16 << 20;
/// The end of the frame stack only `StackOverflowError` construction may use.
#[cfg(portable)]
const RESERVE: usize = 1 << 20;

/// Bytes of every frame stack in portable mode, taken from the allocator at once.
#[cfg(portable)]
const PORTABLE_SIZE: usize = 16 << 20;

/// A frame's header: the header of the enclosing frame, the frame's method and the index of the
/// instruction it executes.
const HEADER: usize = 24;

/// The slots, `stackalloc` memory and escaping variables of every active interpreted call, in
/// one region: `[0]` is its low end, `[1]` the top, which the collector scans up to.
pub struct Frames {
    bounds: Box<[usize; 2]>,
    size: usize,
    end: usize,
    reserve_open: bool,
    innermost: usize,
}

/// A state of the frame stack to return to.
#[derive(Clone, Copy)]
pub struct Mark {
    top: usize,
    innermost: usize,
}

impl Frames {
    /// A frame stack of `size` bytes of address space, more than `RESERVE`; pages are committed
    /// as deep calls touch them.
    #[cfg(not(portable))]
    pub fn new(size: usize) -> Result<Self, String> {
        assert!(size > 2 * RESERVE, "frame stack of {size} bytes");
        // SAFETY: an anonymous private mapping touches no existing memory; it is unmapped only
        // when the `Frames` is dropped, after its thread's calls have ended.
        let base = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE,
                -1,
                0,
            )
        };
        if base == libc::MAP_FAILED {
            return Err("cannot reserve a frame stack".into());
        }
        let low = base as usize;
        let bounds = Box::new([low, low]);
        Ok(Self { bounds, size, end: low + size, reserve_open: false, innermost: 0 })
    }

    /// A frame stack of `PORTABLE_SIZE` bytes from the allocator, whatever `size` asks for.
    #[cfg(portable)]
    pub fn new(_size: usize) -> Result<Self, String> {
        let size = PORTABLE_SIZE;
        // SAFETY: `layout` has a non-zero size.
        let low = unsafe { std::alloc::alloc_zeroed(Self::layout(size)) } as usize;
        if low == 0 {
            return Err("cannot allocate a frame stack".into());
        }
        let bounds = Box::new([low, low]);
        Ok(Self { bounds, size, end: low + size, reserve_open: false, innermost: 0 })
    }

    #[cfg(portable)]
    fn layout(size: usize) -> std::alloc::Layout {
        std::alloc::Layout::from_size_align(size, ALIGN).expect("a valid layout")
    }

    /// Lets pushes use the reserve, or stops them.
    pub fn open_reserve(&mut self, open: bool) {
        self.reserve_open = open;
    }

    /// Lets pushes use at most `size` bytes above the top, and the reserve above them.
    pub fn limit(&mut self, size: usize) {
        self.end = self.end.min(self.bounds[1] + size + RESERVE);
    }

    /// The bounds the collector reads, `[low, top]`.
    pub fn bounds(&self) -> *const usize {
        self.bounds.as_ptr()
    }

    pub fn mark(&self) -> Mark {
        Mark { top: self.bounds[1], innermost: self.innermost }
    }

    /// Frees everything pushed since `mark`, and returns to its innermost frame.
    pub fn reset(&mut self, mark: Mark) {
        self.bounds[1] = mark.top;
        self.innermost = mark.innermost;
    }

    /// Pushes a frame of method `method`: a header linking to the enclosing frame, then `len`
    /// zeroed slots, whose address it returns. The alignment gap below the header is zeroed too.
    #[inline]
    pub fn push_frame(&mut self, method: u64, len: usize) -> Option<usize> {
        let old_top = self.bounds[1];
        let at = old_top.next_multiple_of(ALIGN);
        let limit = if self.reserve_open { self.end } else { self.end - RESERVE };
        let top = at.checked_add(HEADER + 8 * len).filter(|&t| t <= limit)?;
        // SAFETY: `old_top..top` lies inside the mapping and above every live frame; `at` is
        // 16-byte aligned.
        unsafe {
            std::ptr::write_bytes(old_top as *mut u8, 0, at - old_top);
            (at as *mut [u64; 3]).write([self.innermost as u64, method, 0]);
            std::ptr::write_bytes((at + HEADER) as *mut u64, 0, len);
        }
        self.bounds[1] = top;
        self.innermost = at;
        Some(at + HEADER)
    }

    /// The header of the innermost frame, 0 when there is none.
    pub fn innermost(&self) -> usize {
        self.innermost
    }

    /// The header of the frame enclosing the one at `header`, 0 when there is none.
    pub fn caller(header: usize) -> usize {
        crate::heap::read(header)
    }

    /// The method of the frame at `header`.
    pub fn method(header: usize) -> u64 {
        crate::heap::read(header + 8)
    }

    /// Records that the innermost frame executes instruction `pc`.
    #[inline]
    pub fn set_pc(&mut self, pc: usize) {
        debug_assert!(self.innermost != 0, "no frame to record a pc in");
        // SAFETY: `innermost` is the header `push_frame` wrote, whose third word is the pc.
        unsafe { ((self.innermost + 16) as *mut u64).write(pc as u64) };
    }

    /// The instruction the frame at `header` executes.
    pub fn pc(header: usize) -> usize {
        crate::heap::read::<u64>(header + 16) as usize
    }

    /// `bytes` zeroed bytes aligned to 16 on top, or `None` when the region is full; the
    /// alignment gap below them is zeroed too.
    pub fn push(&mut self, bytes: usize) -> Option<usize> {
        let old_top = self.bounds[1];
        let at = old_top.next_multiple_of(ALIGN);
        let limit = if self.reserve_open { self.end } else { self.end - RESERVE };
        let top = at.checked_add(bytes).filter(|&t| t <= limit)?;
        // SAFETY: `old_top..top` lies inside the mapping and above every live frame.
        unsafe { std::ptr::write_bytes(old_top as *mut u8, 0, top - old_top) };
        self.bounds[1] = top;
        Some(at)
    }

    /// The `len` slots pushed at `at`.
    pub fn slots<'a>(&self, at: usize, len: usize) -> &'a mut [u64] {
        debug_assert!(at >= self.bounds[0] && at + 8 * len <= self.bounds[1]);
        // SAFETY: `at` came from `push` of at least `8 * len` bytes; the region stays mapped while
        // the calls of its thread run and later pushes lie above it, so the slice aliases nothing
        // until its frame is reset, after which its call no longer uses it.
        unsafe { std::slice::from_raw_parts_mut(at as *mut u64, len) }
    }
}

impl Drop for Frames {
    #[cfg(not(portable))]
    fn drop(&mut self) {
        // SAFETY: the mapping came from `mmap` in `new` with this size; the thread's calls have
        // ended, so nothing refers into it.
        unsafe { libc::munmap(self.bounds[0] as *mut libc::c_void, self.size) };
    }

    #[cfg(portable)]
    fn drop(&mut self) {
        // SAFETY: the memory came from `alloc` in `new` with this layout; the thread's calls have
        // ended, so nothing refers into it.
        unsafe { std::alloc::dealloc(self.bounds[0] as *mut u8, Self::layout(self.size)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pushed_frame_slots_are_zero_after_earlier_frames() {
        let mut frames = Frames::new(4 * RESERVE).expect("a frame stack");
        let mark = frames.mark();
        let at = frames.push_frame(1, 4).expect("room for a frame");
        frames.slots(at, 4).fill(0xdead_beef);
        frames.reset(mark);

        let again = frames.push_frame(2, 4).expect("room for a frame");

        assert_eq!(again, at);
        assert_eq!(frames.slots(again, 4), [0; 4]);
    }

    #[test]
    fn alignment_gaps_between_frames_are_zero_after_earlier_frames() {
        let mut frames = Frames::new(4 * RESERVE).expect("a frame stack");
        let mark = frames.mark();
        let at = frames.push_frame(1, 5).expect("room for a frame");
        frames.slots(at, 5).fill(0xdead_beef);
        frames.reset(mark);

        frames.push_frame(2, 2).expect("room for a frame");
        frames.push_frame(3, 0).expect("room for a frame");

        assert_eq!(frames.slots(at, 5)[2], 0);
    }
}
