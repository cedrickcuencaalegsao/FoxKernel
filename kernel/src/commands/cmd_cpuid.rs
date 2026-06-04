use crate::vga::{set_color, Color};

pub fn cmd_cpuid() {
    let max_leaf: u32;
    let ebx0: u32;
    let ecx0: u32;
    let edx0: u32;
    unsafe {
        core::arch::asm!(
            "xchg {tmp}, rbx",      // save rbx into tmp
            "cpuid",
            "xchg {tmp}, rbx",      // restore rbx; tmp now holds cpuid's ebx
            inout("eax") 0u32 => max_leaf,
            out("ecx")         ecx0,
            out("edx")         edx0,
            tmp = out(reg)     ebx0,
            options(nostack, preserves_flags),
        );
    }

    let mut vendor = [0u8; 12];
    vendor[0..4].copy_from_slice(&ebx0.to_le_bytes());
    vendor[4..8].copy_from_slice(&edx0.to_le_bytes());
    vendor[8..12].copy_from_slice(&ecx0.to_le_bytes());
    let vendor_str = core::str::from_utf8(&vendor).unwrap_or("unknown");

    let eax1: u32;
    unsafe {
        core::arch::asm!(
            "xchg {tmp}, rbx",
            "cpuid",
            "xchg {tmp}, rbx",
            inout("eax") 1u32 => eax1,
            out("ecx") _,
            out("edx") _,
            tmp = out(reg) _,
            options(nostack, preserves_flags),
        );
    }

    let family = (eax1 >> 8) & 0xF;
    let model = (eax1 >> 4) & 0xF;
    let step = eax1 & 0xF;

    set_color(Color::LightCyan, Color::Black);
    crate::println!("   CPU Information:");
    set_color(Color::White, Color::Black);
    crate::println!("  Vendor:   {}", vendor_str);
    crate::println!(
        "  Family:   {}  Model: {}  Stepping: {}",
        family,
        model,
        step
    );
    crate::println!("  Max CPUID leaf: {}", max_leaf);
}
