// =============================================================================
// gdt.rs — Global Descriptor Table
// Sets up a minimal 64-bit GDT with kernel code + data segments
// =============================================================================
use core::mem::size_of;

// ---- GDT Entry (8 bytes) ----------------------------------------------------
#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub struct GdtEntry {
    limit_low: u16,  // limit[0:15]
    base_low: u16,   // base[0:15]
    base_mid: u8,    // base[16:23]
    access: u8,      // access byte
    granularity: u8, // flags + limit[16:19]
    base_high: u8,   // base[24:31]
}

impl GdtEntry {
    const fn null() -> Self {
        GdtEntry {
            limit_low: 0,
            base_low: 0,
            base_mid: 0,
            access: 0,
            granularity: 0,
            base_high: 0,
        }
    }

    const fn new(access: u8, flags: u8) -> Self {
        GdtEntry {
            limit_low: 0xFFFF,
            base_low: 0,
            base_mid: 0,
            access,
            granularity: (flags << 4) | 0x0F,
            base_high: 0,
        }
    }
}

// ---- GDT Descriptor (pointer loaded with LGDT) ------------------------------
#[repr(C, packed)]
struct GdtDescriptor {
    limit: u16,
    base: u64,
}

// ---- Segment selectors -------------------------------------------------------
pub const KERNEL_CODE_SEL: u16 = 0x08;
pub const KERNEL_DATA_SEL: u16 = 0x10;
pub const USER_CODE_SEL: u16 = 0x1B;
pub const USER_DATA_SEL: u16 = 0x23;

static GDT: [GdtEntry; 5] = [
    GdtEntry::null(),
    GdtEntry::new(0b10011010, 0b0010), // kernel code (L=1)
    GdtEntry::new(0b10010010, 0b0000), // kernel data
    GdtEntry::new(0b11111010, 0b0010), // user code  (DPL=3, L=1)
    GdtEntry::new(0b11110010, 0b0000), // user data  (DPL=3)
];

pub fn init() {
    let desc = GdtDescriptor {
        limit: (size_of::<[GdtEntry; 5]>() - 1) as u16,
        base: GDT.as_ptr() as u64,
    };

    unsafe {
        core::arch::asm!(
            "lgdt [{desc}]",
            desc = in(reg) &desc,
            options(nostack)
        );

        // FIX: labels "0" and "1" trigger an LLVM bug on x86 where they are
        // ambiguous with binary literals (0b...). Start numbering from 2+.
        core::arch::asm!(
            "push {sel}",
            "lea {tmp}, [rip + 2f]",  // was "1f" — renamed to "2f"
            "push {tmp}",
            "retfq",
            "2:",                      // was "1:" — renamed to "2:"
            sel = in(reg) KERNEL_CODE_SEL as u64,
            tmp = lateout(reg) _,
            options(nostack)
        );

        core::arch::asm!(
            "mov ax, {sel:x}",
            "mov ds, ax",
            "mov es, ax",
            "mov fs, ax",
            "mov gs, ax",
            "mov ss, ax",
            sel = in(reg) KERNEL_DATA_SEL as u64,
            options(nostack)
        );
    }
}
