// =============================================================================
// shell.rs — Simple Interactive Shell
// =============================================================================

use crate::vga::{set_color, Color};

const MAX_CMD: usize = 256;
pub const PROMPT: &str = "FoxOS> ";
pub const PROMPT_LEN: usize = PROMPT.len(); // = 7

pub fn run() -> ! {
    set_color(Color::LightCyan, Color::Black);
    crate::println!("╔══════════════════════════════════════╗");
    crate::println!("║         FoxOS Shell v0.1             ║");
    crate::println!("║  Type 'help' for available commands  ║");
    crate::println!("╚══════════════════════════════════════╝");
    set_color(Color::White, Color::Black);

    loop {
        set_color(Color::LightGreen, Color::Black);
        crate::print!("\n{}", PROMPT);
        set_color(Color::White, Color::Black);

        // Sync the hardware cursor to where the prompt ended.
        // read_line will draw the soft '_' cursor itself on entry.
        crate::vga::set_hardware_cursor(crate::vga::cursor_row(), crate::vga::cursor_col());

        let mut buf = [0u8; MAX_CMD];
        let len = crate::keyboard::read_line(&mut buf);

        if len == 0 {
            continue;
        }

        let cmd = core::str::from_utf8(&buf[..len]).unwrap_or("").trim();
        dispatch(cmd);
    }
}

fn dispatch(cmd: &str) {
    let (name, args) = match cmd.find(' ') {
        Some(i) => (&cmd[..i], cmd[i + 1..].trim()),
        None => (cmd, ""),
    };

    match name {
        "help" => cmd_help(),
        "clear" => cmd_clear(),
        "echo" => cmd_echo(args),
        "memstat" => cmd_memstat(),
        "cpuid" => cmd_cpuid(),
        "halt" => cmd_halt(),
        "reboot" => cmd_reboot(),
        "" => {}
        _ => {
            set_color(Color::LightRed, Color::Black);
            crate::println!("Unknown command: '{}'", name);
            set_color(Color::White, Color::Black);
        }
    }
}

fn cmd_help() {
    set_color(Color::Yellow, Color::Black);
    crate::println!("Available commands:");
    set_color(Color::White, Color::Black);
    crate::println!("  help    — show this help");
    crate::println!("  clear   — clear the screen");
    crate::println!("  echo    — print arguments");
    crate::println!("  memstat — show memory usage");
    crate::println!("  cpuid   — print CPU information");
    crate::println!("  halt    — halt the CPU");
    crate::println!("  reboot  — reboot the system");
}

fn cmd_clear() {
    crate::vga::clear_screen();
}

fn cmd_echo(args: &str) {
    crate::println!("{}", args);
}

fn cmd_memstat() {
    let (used, total) = crate::memory::stats();
    let used_kb = used * 4;
    let total_kb = total * 4;
    set_color(Color::LightCyan, Color::Black);
    crate::println!("Memory usage:");
    set_color(Color::White, Color::Black);
    crate::println!("  Used:  {} frames ({} KiB)", used, used_kb);
    crate::println!(
        "  Free:  {} frames ({} KiB)",
        total - used,
        (total - used) * 4
    );
    crate::println!(
        "  Total: {} frames ({} KiB = {} MiB)",
        total,
        total_kb,
        total_kb / 1024
    );
}

fn cmd_cpuid() {
    // FIX: LLVM reserves rbx for internal use on x86_64. You cannot list
    // "ebx" as an output operand directly. The workaround is to manually
    // push rbx before cpuid, copy ebx into a free register immediately
    // after, then pop rbx to restore it. We do this for both CPUID calls.

    // --- Leaf 0: max leaf + vendor string ------------------------------------
    let max_leaf: u32;
    let ebx0: u32;
    let ecx0: u32;
    let edx0: u32;
    unsafe {
        core::arch::asm!(
            "push rbx",             // save LLVM's rbx
            "cpuid",
            "mov {ebx_out:e}, ebx", // copy result out before restoring
            "pop rbx",              // restore LLVM's rbx
            inout("eax") 0u32 => max_leaf,
            out("ecx")         ecx0,
            out("edx")         edx0,
            ebx_out = out(reg) ebx0,
            options(nostack, preserves_flags),
        );
    }

    // Vendor string: EBX || EDX || ECX  (note: EDX comes before ECX)
    let mut vendor = [0u8; 12];
    vendor[0..4].copy_from_slice(&ebx0.to_le_bytes());
    vendor[4..8].copy_from_slice(&edx0.to_le_bytes());
    vendor[8..12].copy_from_slice(&ecx0.to_le_bytes());
    let vendor_str = core::str::from_utf8(&vendor).unwrap_or("unknown");

    // --- Leaf 1: family / model / stepping -----------------------------------
    let eax1: u32;
    unsafe {
        core::arch::asm!(
            "push rbx",
            "cpuid",
            "pop rbx",
            inout("eax") 1u32 => eax1,
            out("ecx") _,
            out("edx") _,
            options(nostack, preserves_flags),
        );
    }

    let family = (eax1 >> 8) & 0xF;
    let model = (eax1 >> 4) & 0xF;
    let step = eax1 & 0xF;

    set_color(Color::LightCyan, Color::Black);
    crate::println!("CPU Information:");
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

fn cmd_halt() {
    crate::println!("CPU halted. Goodbye!");
    unsafe {
        core::arch::asm!("cli; hlt", options(nostack, nomem));
    }
}

fn cmd_reboot() {
    crate::println!("Rebooting...");
    // Pulse the reset line via the keyboard controller (port 0x64)
    unsafe {
        core::arch::asm!(
            "mov al, 0xFE",
            "out 0x64, al",
            out("al") _,
            options(nomem, nostack)
        );
    }
}
