use crate::fox::print_fox;
use crate::vga::{set_color, Color};

pub fn cmd_systeminfo() {
    crate::vga::clear_screen();
    print_fox();

    let info = [
        "  OS:       FoxOS v0.1.0",
        "  Kernel:   FoxOS-kernel Rust x86_64 bare metal",
        "  Shell:    FoxShell v0.1",
        "  Arch:     x86_64",
        "  Boot:     Custom 2-stage bootloader in ASM",
    ];

    for line in info.iter() {
        set_color(Color::LightGreen, Color::Black);
        crate::println!("{}", line);
    }

    set_color(Color::Yellow, Color::Black);
    crate::println!("\n   -- CPU --");
    set_color(Color::White, Color::Black);
    crate::commands::cmd_cpuid::cmd_cpuid();

    set_color(Color::Yellow, Color::Black);
    crate::println!("\n   -- Memory --");
    set_color(Color::White, Color::Black);
    crate::commands::cmd_memstat::cmd_memstat();

    set_color(Color::White, Color::Black);
}
