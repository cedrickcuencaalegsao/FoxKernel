use crate::commands::*;
use crate::vga::{set_color, Color};

const MAX_CMD: usize = 256;
pub const PROMPT: &str = "FoxOS> ";
pub const PROMPT_LEN: usize = PROMPT.len(); // = 7

pub fn run() -> ! {
    loop {
        set_color(Color::LightGreen, Color::Black);
        crate::print!("\n{}", PROMPT);
        set_color(Color::White, Color::Black);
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
        "cls" => cmd_clear(),
        "echo" => cmd_echo(args),
        "memstat" => cmd_memstat(),
        "cpuid" => cmd_cpuid(),
        "halt" => cmd_halt(),
        "reboot" => cmd_reboot(),
        "systeminfo" => cmd_systeminfo(),
        "sys" => cmd_systeminfo(),
        "" => {}
        _ => {
            set_color(Color::LightRed, Color::Black);
            crate::println!("Unknown command: '{}'", name);
            set_color(Color::White, Color::Black);
        }
    }
}
