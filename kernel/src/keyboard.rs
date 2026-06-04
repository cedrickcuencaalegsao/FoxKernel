// =============================================================================
// keyboard.rs — PS/2 Keyboard Driver
// Handles Set 1 scancodes, translates to ASCII characters
// =============================================================================

use spin::Mutex;

// Simple circular input buffer
const BUF_SIZE: usize = 256;

struct KeyBuffer {
    buf: [u8; BUF_SIZE],
    read: usize,
    write: usize,
}

impl KeyBuffer {
    const fn new() -> Self {
        KeyBuffer {
            buf: [0; BUF_SIZE],
            read: 0,
            write: 0,
        }
    }

    fn push(&mut self, c: u8) {
        let next = (self.write + 1) % BUF_SIZE;
        if next != self.read {
            self.buf[self.write] = c;
            self.write = next;
        }
    }

    fn pop(&mut self) -> Option<u8> {
        if self.read == self.write {
            None
        } else {
            let c = self.buf[self.read];
            self.read = (self.read + 1) % BUF_SIZE;
            Some(c)
        }
    }

    fn is_empty(&self) -> bool {
        self.read == self.write
    }
}

static KEYBUF: Mutex<KeyBuffer> = Mutex::new(KeyBuffer::new());

// ---- Shift state ------------------------------------------------------------

static mut SHIFT_HELD: bool = false;
static mut CAPS_LOCK: bool = false;

// ---- Scancode Set 1 → ASCII table (unshifted) --------------------------------

const SCAN_TO_ASCII: [u8; 58] = [
    0,    // 0x00 — unused
    0x1B, // 0x01 — Escape
    b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0', b'-', b'=', 0x08, // Backspace
    b'\t', b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i', b'o', b'p', b'[', b']',
    b'\n', // Enter
    0,     // Left Ctrl
    b'a', b's', b'd', b'f', b'g', b'h', b'j', b'k', b'l', b';', b'\'', b'`', 0, // Left Shift
    b'\\', b'z', b'x', b'c', b'v', b'b', b'n', b'm', b',', b'.', b'/', 0, // Right Shift
    b'*', 0,    // Left Alt
    b' ', // Space
];

const SCAN_TO_ASCII_SHIFTED: [u8; 58] = [
    0, 0x1B, b'!', b'@', b'#', b'$', b'%', b'^', b'&', b'*', b'(', b')', b'_', b'+', 0x08, b'\t',
    b'Q', b'W', b'E', b'R', b'T', b'Y', b'U', b'I', b'O', b'P', b'{', b'}', b'\n', 0, b'A', b'S',
    b'D', b'F', b'G', b'H', b'J', b'K', b'L', b':', b'"', b'~', 0, b'|', b'Z', b'X', b'C', b'V',
    b'B', b'N', b'M', b'<', b'>', b'?', 0, b'*', 0, b' ',
];

// ---- Scancode handler (called from IDT keyboard handler) --------------------

pub fn handle_scancode(sc: u8) {
    // Key release: high bit set
    if sc & 0x80 != 0 {
        let make = sc & 0x7F;
        if make == 0x2A || make == 0x36 {
            // shift keys released
            unsafe {
                SHIFT_HELD = false;
            }
        }
        return;
    }

    // Key press
    match sc {
        0x2A | 0x36 => unsafe {
            SHIFT_HELD = true;
        }, // Left/Right Shift
        0x3A => unsafe {
            CAPS_LOCK = !CAPS_LOCK;
        }, // Caps Lock toggle
        _ => {
            if (sc as usize) < SCAN_TO_ASCII.len() {
                let shift = unsafe { SHIFT_HELD };
                let caps = unsafe { CAPS_LOCK };
                let ascii = if shift {
                    SCAN_TO_ASCII_SHIFTED[sc as usize]
                } else {
                    SCAN_TO_ASCII[sc as usize]
                };

                if ascii == 0 {
                    return;
                } // no mapping

                // Apply caps lock to letters only
                let ch = if caps && ascii.is_ascii_alphabetic() {
                    if ascii.is_ascii_uppercase() {
                        ascii.to_ascii_lowercase()
                    } else {
                        ascii.to_ascii_uppercase()
                    }
                } else {
                    ascii
                };

                KEYBUF.lock().push(ch);
            }
        }
    }
}

/// Read one character from the keyboard buffer (non-blocking).
/// Returns None if no key is available.
pub fn read_char() -> Option<char> {
    KEYBUF.lock().pop().map(|b| b as char)
}

/// Block until a character is available, then return it.
pub fn wait_char() -> char {
    loop {
        if let Some(c) = read_char() {
            return c;
        }
        // Let interrupts fire while we wait
        unsafe {
            core::arch::asm!("hlt");
        }
    }
}

pub fn read_line(buf: &mut [u8]) -> usize {
    let mut pos = 0;
    // Snapshot the column where the prompt ended — this is always accurate
    // even after a clear, scroll, or any other screen state change.
    let prompt_col = crate::vga::cursor_col();

    // Draw the soft cursor and position the hardware cursor right after the prompt.
    crate::vga::draw_soft_cursor();
    crate::vga::set_hardware_cursor(crate::vga::cursor_row(), crate::vga::cursor_col());

    loop {
        let c = wait_char();

        // Erase soft cursor before we mutate the line content.
        crate::vga::erase_soft_cursor();

        match c {
            '\n' | '\r' => {
                crate::print!("\n");
                // Sync hardware cursor to the new line position and stop.
                crate::vga::set_hardware_cursor(crate::vga::cursor_row(), crate::vga::cursor_col());
                break;
            }
            '\x08' if pos > 0 && crate::vga::cursor_col() > prompt_col => {
                pos -= 1;
                crate::print!("\x08");
            }
            c if pos < buf.len() - 1 && !c.is_control() => {
                buf[pos] = c as u8;
                pos += 1;
                crate::print!("{}", c);
            }
            _ => {}
        }

        // Redraw soft cursor and sync hardware cursor after every keypress.
        crate::vga::draw_soft_cursor();
        crate::vga::set_hardware_cursor(crate::vga::cursor_row(), crate::vga::cursor_col());
    }

    buf[pos] = 0;
    pos
}
