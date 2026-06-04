use crate::vga::{set_color, Color};

pub fn cmd_help() {
    set_color(Color::Yellow, Color::Black);
    crate::println!("             Available commands:         ");
    set_color(Color::White, Color::Black);
    crate::println!("  help                         show this help");
    crate::println!("  cls, clear                   clear the screen");
    crate::println!("  echo                         print arguments");
    crate::println!("  memstat                      show memory usage");
    crate::println!("  cpuid                        print CPU information");
    crate::println!("  halt                         halt the CPU");
    crate::println!("  reboot                       reboot the system");
    crate::println!("  sys, systeminfo              show system information");
}
