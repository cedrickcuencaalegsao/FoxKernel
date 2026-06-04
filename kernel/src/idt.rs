// =============================================================================
// idt.rs — Interrupt Descriptor Table + Exception / IRQ Handlers
// =============================================================================

use core::mem::size_of;

// ---- IDT Entry (16 bytes in 64-bit mode) ------------------------------------

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    zero: u32,
}

impl IdtEntry {
    const fn missing() -> Self {
        IdtEntry {
            offset_low: 0,
            selector: 0,
            ist: 0,
            type_attr: 0,
            offset_mid: 0,
            offset_high: 0,
            zero: 0,
        }
    }

    fn new(handler: u64, selector: u16, dpl: u8) -> Self {
        IdtEntry {
            offset_low: (handler & 0xFFFF) as u16,
            selector,
            ist: 0,
            type_attr: 0x8E | (dpl << 5),
            offset_mid: ((handler >> 16) & 0xFFFF) as u16,
            offset_high: (handler >> 32) as u32,
            zero: 0,
        }
    }
}

// ---- IDT + Descriptor -------------------------------------------------------

const IDT_ENTRIES: usize = 256;

static mut IDT: [IdtEntry; IDT_ENTRIES] = [IdtEntry::missing(); IDT_ENTRIES];

#[repr(C, packed)]
struct IdtDescriptor {
    limit: u16,
    base: u64,
}

// ---- CPU exception frame ----------------------------------------------------

#[derive(Debug)]
#[repr(C)]
pub struct ExceptionFrame {
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

// ---- Exception handlers -----------------------------------------------------

extern "x86-interrupt" fn handler_divide_error(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #DE Divide Error");
    crate::println!("  RIP={:#018x}  CS={:#06x}", frame.rip, frame.cs);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_debug(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #DB Debug");
    crate::println!("  RIP={:#018x}", frame.rip);
}

extern "x86-interrupt" fn handler_nmi(_frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] NMI Non-Maskable Interrupt");
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_breakpoint(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #BP Breakpoint at {:#018x}", frame.rip);
}

extern "x86-interrupt" fn handler_overflow(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #OF Overflow at {:#018x}", frame.rip);
}

extern "x86-interrupt" fn handler_bound_range(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #BR Bound Range Exceeded");
    crate::println!("  RIP={:#018x}", frame.rip);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_invalid_opcode(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #UD Invalid Opcode");
    crate::println!("  RIP={:#018x}", frame.rip);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_device_not_available(frame: ExceptionFrame) {
    crate::println!("\n[EXCEPTION] #NM Device Not Available");
    crate::println!("  RIP={:#018x}", frame.rip);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_double_fault(frame: ExceptionFrame, _code: u64) -> ! {
    crate::println!("\n[EXCEPTION] #DF Double Fault!");
    crate::println!("  RIP={:#018x}  RSP={:#018x}", frame.rip, frame.rsp);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_general_protection(frame: ExceptionFrame, error: u64) {
    crate::println!("\n[EXCEPTION] #GP General Protection Fault");
    crate::println!("  Error={:#06x}  RIP={:#018x}", error, frame.rip);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_page_fault(frame: ExceptionFrame, error: u64) {
    let cr2: u64;
    unsafe {
        core::arch::asm!("mov {}, cr2", out(reg) cr2);
    }
    crate::println!("\n[EXCEPTION] #PF Page Fault");
    crate::println!("  Addr={:#018x}  Error={:#010b}", cr2, error);
    crate::println!(
        "  P={} W={} U={} I={}",
        error & 1,
        (error >> 1) & 1,
        (error >> 2) & 1,
        (error >> 4) & 1
    );
    crate::println!("  RIP={:#018x}", frame.rip);
    loop {
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

extern "x86-interrupt" fn handler_timer(_frame: ExceptionFrame) {
    unsafe {
        crate::pic::send_eoi(0);
    }
}

extern "x86-interrupt" fn handler_keyboard(_frame: ExceptionFrame) {
    let scancode: u8 = unsafe {
        let mut sc: u8;
        core::arch::asm!("in al, 0x60", out("al") sc, options(nomem, nostack));
        sc
    };
    crate::keyboard::handle_scancode(scancode);
    unsafe {
        crate::pic::send_eoi(1);
    }
}

extern "x86-interrupt" fn handler_spurious(_frame: ExceptionFrame) {}

// ---- Helper: convert a fn pointer safely to u64 ----------------------------
//
// FIX: Rust nightly now warns (and in some lints, errors) on direct fn→u64
// casts because they skip the intermediate pointer step. The correct chain is:
//   fn_item as *const () as u64
// This is the standard pattern — cast to a thin raw pointer first, then to u64.

macro_rules! handler_addr {
    ($f:expr) => {
        $f as *const () as u64
    };
}

// ---- IDT initialization -----------------------------------------------------

pub fn init() {
    use crate::gdt::KERNEL_CODE_SEL;

    unsafe {
        IDT[0] = IdtEntry::new(handler_addr!(handler_divide_error), KERNEL_CODE_SEL, 0);
        IDT[1] = IdtEntry::new(handler_addr!(handler_debug), KERNEL_CODE_SEL, 0);
        IDT[2] = IdtEntry::new(handler_addr!(handler_nmi), KERNEL_CODE_SEL, 0);
        IDT[3] = IdtEntry::new(handler_addr!(handler_breakpoint), KERNEL_CODE_SEL, 3);
        IDT[4] = IdtEntry::new(handler_addr!(handler_overflow), KERNEL_CODE_SEL, 0);
        IDT[5] = IdtEntry::new(handler_addr!(handler_bound_range), KERNEL_CODE_SEL, 0);
        IDT[6] = IdtEntry::new(handler_addr!(handler_invalid_opcode), KERNEL_CODE_SEL, 0);
        IDT[7] = IdtEntry::new(
            handler_addr!(handler_device_not_available),
            KERNEL_CODE_SEL,
            0,
        );
        IDT[8] = IdtEntry::new(handler_addr!(handler_double_fault), KERNEL_CODE_SEL, 0);
        IDT[13] = IdtEntry::new(
            handler_addr!(handler_general_protection),
            KERNEL_CODE_SEL,
            0,
        );
        IDT[14] = IdtEntry::new(handler_addr!(handler_page_fault), KERNEL_CODE_SEL, 0);

        IDT[0x20] = IdtEntry::new(handler_addr!(handler_timer), KERNEL_CODE_SEL, 0);
        IDT[0x21] = IdtEntry::new(handler_addr!(handler_keyboard), KERNEL_CODE_SEL, 0);
        IDT[0x27] = IdtEntry::new(handler_addr!(handler_spurious), KERNEL_CODE_SEL, 0);

        // FIX: Taking a shared ref to a static mut produces a warning in Rust 2024.
        // Use addr_of! to get a raw pointer without creating a reference at all.
        let base = core::ptr::addr_of!(IDT) as u64;
        let desc = IdtDescriptor {
            limit: (size_of::<[IdtEntry; IDT_ENTRIES]>() - 1) as u16,
            base,
        };
        core::arch::asm!("lidt [{0}]", in(reg) &desc, options(nostack));
    }
}
