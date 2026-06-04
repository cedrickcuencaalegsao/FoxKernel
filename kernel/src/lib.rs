// =============================================================================
// lib.rs — MyOS Kernel Entry Point
// =============================================================================
//
// Kernel features required:
//   - #![no_std]      : no Rust standard library (we have no OS to provide it)
//   - #![no_main]     : we define our own entry point
//
// Nightly-only features we use:
//   - abi_x86_interrupt : for the extern "x86-interrupt" calling convention
#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

// Declare all kernel modules
pub mod gdt;
pub mod idt;
pub mod keyboard;
pub mod memory;
pub mod pic;
pub mod shell;
pub mod vga;

// =============================================================================
// Panic Handler — required by #![no_std]
// =============================================================================
use core::panic::PanicInfo;

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    vga::set_color(vga::Color::LightRed, vga::Color::Black);
    println!("\n\n========== KERNEL PANIC ==========");
    if let Some(loc) = info.location() {
        println!("File: {}:{}", loc.file(), loc.line());
    }
    println!("Message: {}", info.message());
    println!("==================================");
    loop {
        unsafe {
            core::arch::asm!("cli; hlt");
        }
    }
}

// =============================================================================
// Kernel Entry Point
// #[link_section = ".text.boot"] ensures kernel_main is placed first in the
// binary at 0x100000, so the bootloader jumps to the right place.
// =============================================================================
#[no_mangle]
#[link_section = ".text.boot"]
pub extern "C" fn kernel_main() -> ! {
    // 1. Clear VGA screen
    vga::clear_screen();
    vga::set_color(vga::Color::LightGreen, vga::Color::Black);
    println!("==============================================");
    println!("=                                            =");
    println!("=        MyOS Kernel Booting...              =");
    println!("=        Assembly + Rust, no C!              =");
    println!("=                                            =");
    println!("==============================================");
    vga::set_color(vga::Color::White, vga::Color::Black);

    // 2. Set up kernel GDT
    print!("[GDT] Initializing... ");
    gdt::init();
    println!("OK");

    // 3. Set up IDT (interrupt handlers)
    print!("[IDT] Initializing... ");
    idt::init();
    println!("OK");

    // 4. Initialize PIC (remap IRQs, unmask timer + keyboard)
    print!("[PIC] Initializing... ");
    pic::init();
    println!("OK");

    // 5. Initialize physical memory allocator
    print!("[MEM] Initializing frame allocator... ");
    memory::init(128 * 1024); // 128 MiB in KiB
    println!("OK");

    // 6. Enable interrupts
    print!("[CPU] Enabling interrupts... ");
    unsafe {
        core::arch::asm!("sti");
    }
    println!("OK");

    // 7. Print boot summary
    vga::set_color(vga::Color::LightCyan, vga::Color::Black);
    println!("\n[OK] Kernel initialized successfully!");
    vga::set_color(vga::Color::White, vga::Color::Black);
    let (used, total) = memory::stats();
    println!(
        "[MEM] {} / {} frames used ({} MiB free)",
        used,
        total,
        ((total - used) * 4096) / (1024 * 1024)
    );

    // 8. Drop into the shell
    shell::run();
}
