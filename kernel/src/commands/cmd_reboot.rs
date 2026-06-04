pub fn cmd_reboot() {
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
