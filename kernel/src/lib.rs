#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

pub mod commands;
pub mod fox;
pub mod gdt;
pub mod idt;
pub mod keyboard;
pub mod memory;
pub mod pic;
pub mod shell;
pub mod vga;

use crate::fox::print_fox;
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

#[no_mangle]
#[link_section = ".text.boot"]
pub extern "C" fn kernel_main() -> ! {
    vga::clear_screen();
    gdt::init();
    idt::init();
    pic::init();
    memory::init(128 * 1024);
    unsafe {
        core::arch::asm!("sti");
    }
    vga::set_color(vga::Color::LightCyan, vga::Color::Black);
    vga::set_color(vga::Color::White, vga::Color::Black);
    shell::run();
}
