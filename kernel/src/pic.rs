// =============================================================================
// pic.rs — 8259A Programmable Interrupt Controller (PIC1 + PIC2)
// Remaps IRQ 0-15 to interrupt vectors 0x20-0x2F
// =============================================================================

// I/O ports
const PIC1_CMD:  u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD:  u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;

// Initialization command words
const ICW1_INIT: u8 = 0x10;
const ICW1_ICW4: u8 = 0x01;
const ICW4_8086: u8 = 0x01;

const PIC_EOI: u8 = 0x20; // End-of-interrupt command

// ---- Port I/O helpers -------------------------------------------------------

unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!(
        "out dx, al",
        in("dx") port,
        in("al") val,
        options(nomem, nostack)
    );
}

unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!(
        "in al, dx",
        in("dx") port,
        out("al") val,
        options(nomem, nostack)
    );
    val
}

// Small I/O delay (write to port 0x80 — unused POST port)
unsafe fn io_wait() {
    outb(0x80, 0);
}

// ---- PIC initialization -----------------------------------------------------

/// Remap PIC1 to 0x20–0x27, PIC2 to 0x28–0x2F, then mask all IRQs except
/// timer (IRQ0) and keyboard (IRQ1).
pub fn init() {
    unsafe {
        // Save existing masks (optional, we'll set our own)
        let _mask1 = inb(PIC1_DATA);
        let _mask2 = inb(PIC2_DATA);

        // ICW1: start initialization sequence
        outb(PIC1_CMD,  ICW1_INIT | ICW1_ICW4);  io_wait();
        outb(PIC2_CMD,  ICW1_INIT | ICW1_ICW4);  io_wait();

        // ICW2: vector offsets
        outb(PIC1_DATA, 0x20);  io_wait(); // PIC1 → IRQ0–7 at 0x20–0x27
        outb(PIC2_DATA, 0x28);  io_wait(); // PIC2 → IRQ8–15 at 0x28–0x2F

        // ICW3: cascade wiring (PIC2 is on IRQ2 of PIC1)
        outb(PIC1_DATA, 4);  io_wait(); // bit mask: IRQ2 = 0b00000100
        outb(PIC2_DATA, 2);  io_wait(); // cascade identity = 2

        // ICW4: 8086 mode
        outb(PIC1_DATA, ICW4_8086);  io_wait();
        outb(PIC2_DATA, ICW4_8086);  io_wait();

        // Set masks: unmask IRQ0 (timer) and IRQ1 (keyboard), mask everything else
        // PIC1 mask: 0b11111100 → unmask 0 and 1
        outb(PIC1_DATA, 0b11111100);
        // PIC2 mask: mask all slave IRQs for now
        outb(PIC2_DATA, 0b11111111);
    }
}

// ---- End-of-Interrupt -------------------------------------------------------

/// Send EOI to the appropriate PIC(s).
/// `irq` is 0-based (0 = timer, 1 = keyboard, …)
pub unsafe fn send_eoi(irq: u8) {
    if irq >= 8 {
        outb(PIC2_CMD, PIC_EOI);
    }
    outb(PIC1_CMD, PIC_EOI);
}

// ---- Mask / unmask individual IRQs ------------------------------------------

pub fn mask_irq(irq: u8) {
    unsafe {
        let (port, bit) = if irq < 8 {
            (PIC1_DATA, irq)
        } else {
            (PIC2_DATA, irq - 8)
        };
        let mask = inb(port) | (1 << bit);
        outb(port, mask);
    }
}

pub fn unmask_irq(irq: u8) {
    unsafe {
        let (port, bit) = if irq < 8 {
            (PIC1_DATA, irq)
        } else {
            (PIC2_DATA, irq - 8)
        };
        let mask = inb(port) & !(1 << bit);
        outb(port, mask);
    }
}
