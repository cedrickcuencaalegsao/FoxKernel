use crate::vga::{set_color, Color};

pub fn cmd_memstat() {
    let (used, total) = crate::memory::stats();
    let used_kb = used * 4;
    let total_kb = total * 4;
    set_color(Color::LightCyan, Color::Black);
    crate::println!("   Memory usage:");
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
