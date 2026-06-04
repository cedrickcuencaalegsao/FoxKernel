// =============================================================================
// memory.rs — Physical Frame Allocator (Bitmap allocator)
// Manages physical 4KiB frames from 2MiB upward
// =============================================================================

use spin::Mutex;

const FRAME_SIZE: usize = 4096;             // 4 KiB per frame
const MAX_FRAMES: usize = 1024 * 1024 / 8; // supports up to 4GiB (1M frames, 1bit each → 128KB bitmap)
const BITMAP_LEN: usize = MAX_FRAMES / 64;  // u64 words in bitmap

// ---- Bitmap allocator -------------------------------------------------------

struct FrameAllocator {
    bitmap:      [u64; BITMAP_LEN],
    total:       usize,  // total usable frames
    used:        usize,
    next_search: usize,  // start next scan from here (first-fit optimization)
}

impl FrameAllocator {
    const fn new() -> Self {
        FrameAllocator {
            bitmap:      [0u64; BITMAP_LEN],
            total:       0,
            used:        0,
            next_search: 0,
        }
    }

    /// Mark frame as used (set bit)
    fn set_used(&mut self, frame: usize) {
        self.bitmap[frame / 64] |= 1 << (frame % 64);
    }

    /// Mark frame as free (clear bit)
    fn set_free(&mut self, frame: usize) {
        self.bitmap[frame / 64] &= !(1 << (frame % 64));
    }

    fn is_free(&self, frame: usize) -> bool {
        self.bitmap[frame / 64] & (1 << (frame % 64)) == 0
    }

    /// Allocate one free frame; returns physical address or None
    fn alloc(&mut self) -> Option<u64> {
        let start = self.next_search;
        for word_idx in start..BITMAP_LEN {
            let word = self.bitmap[word_idx];
            if word == u64::MAX {
                continue; // all used
            }
            // Find first clear bit
            let bit = (!word).trailing_zeros() as usize;
            let frame = word_idx * 64 + bit;
            if frame >= self.total {
                break;
            }
            self.set_used(frame);
            self.used += 1;
            self.next_search = word_idx;
            return Some((frame * FRAME_SIZE) as u64);
        }
        // Wrap around and try from the beginning
        if start > 0 {
            self.next_search = 0;
            return self.alloc();
        }
        None // Out of memory
    }

    /// Free a previously allocated frame
    fn free(&mut self, phys_addr: u64) {
        let frame = (phys_addr as usize) / FRAME_SIZE;
        assert!(!self.is_free(frame), "double free of frame {}", frame);
        self.set_free(frame);
        self.used -= 1;
        if frame / 64 < self.next_search {
            self.next_search = frame / 64;
        }
    }

    /// Reserve a range of frames as used (for ROM, MMIO, kernel, etc.)
    fn reserve_range(&mut self, start: u64, end: u64) {
        let first = (start as usize) / FRAME_SIZE;
        let last  = ((end as usize) + FRAME_SIZE - 1) / FRAME_SIZE;
        for frame in first..last.min(self.total) {
            if self.is_free(frame) {
                self.set_used(frame);
                self.used += 1;
            }
        }
    }

    /// Mark a range of physical memory as available (free to use)
    fn add_region(&mut self, start: u64, size: u64) {
        let first = ((start as usize) + FRAME_SIZE - 1) / FRAME_SIZE; // round up
        let count = (size as usize) / FRAME_SIZE;
        for i in 0..count {
            let frame = first + i;
            if frame < MAX_FRAMES {
                if frame >= self.total {
                    self.total = frame + 1;
                }
                // leave as free (bitmap default is 0 = free)
            }
        }
    }
}

// ---- Global allocator -------------------------------------------------------

static ALLOCATOR: Mutex<FrameAllocator> = Mutex::new(FrameAllocator::new());

/// Initialize the physical memory allocator.
/// Called once from kernel_main with the memory map from Stage 2.
pub fn init(mem_upper_kb: u32) {
    let mut alloc = ALLOCATOR.lock();

    // Simple init: treat everything from 2MiB to mem_upper as free
    let mem_end = (mem_upper_kb as u64) * 1024;
    alloc.add_region(2 * 1024 * 1024, mem_end - 2 * 1024 * 1024);

    // Reserve: 0–1MiB (BIOS, VGA, ROM)
    alloc.reserve_range(0, 0x100000);

    // Reserve: 1MiB–4MiB (our kernel code lives here)
    alloc.reserve_range(0x100000, 0x400000);

    crate::println!("[MEM] Frame allocator ready. Total frames: {}  ({} MiB usable)",
        alloc.total,
        (alloc.total * FRAME_SIZE) / (1024 * 1024)
    );
}

/// Allocate one 4KiB physical frame. Returns physical address.
pub fn alloc_frame() -> Option<u64> {
    ALLOCATOR.lock().alloc()
}

/// Free a physical frame by its address.
pub fn free_frame(phys_addr: u64) {
    ALLOCATOR.lock().free(phys_addr);
}

pub fn stats() -> (usize, usize) {
    let a = ALLOCATOR.lock();
    (a.used, a.total)
}
