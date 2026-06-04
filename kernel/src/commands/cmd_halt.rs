pub fn cmd_halt() {
    crate::println!("CPU halted. Goodbye!");
    unsafe {
        core::arch::asm!("cli; hlt", options(nostack, nomem));
    }
}
