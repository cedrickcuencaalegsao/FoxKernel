// =============================================================================
// vga.rs — VGA Text Mode Driver (80×25, port 0xB8000)
// =============================================================================

use core::fmt;
use lazy_static::lazy_static;
use spin::Mutex;

// VGA buffer lives at physical address 0xB8000
const VGA_BUFFER: usize = 0xB8000;
const VGA_WIDTH: usize = 80;
const VGA_HEIGHT: usize = 25;

// ---- Color definitions -------------------------------------------------------

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
struct ColorCode(u8);

impl ColorCode {
    fn new(fg: Color, bg: Color) -> Self {
        ColorCode((bg as u8) << 4 | (fg as u8))
    }
}

// ---- VGA character cell (2 bytes: char + attribute) -------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct VgaChar {
    ascii: u8,
    color_code: ColorCode,
}

// ---- VGA buffer (80×25 array of cells) --------------------------------------

#[repr(transparent)]
struct VgaBuffer {
    chars: [[VgaChar; VGA_WIDTH]; VGA_HEIGHT],
}

// ---- Writer -----------------------------------------------------------------

pub struct Writer {
    col: usize,
    row: usize,
    color: ColorCode,
    buf: &'static mut VgaBuffer,
}

impl Writer {
    pub fn new() -> Self {
        Writer {
            col: 0,
            row: 0,
            color: ColorCode::new(Color::White, Color::Black),
            buf: unsafe { &mut *(VGA_BUFFER as *mut VgaBuffer) },
        }
    }

    pub fn set_color(&mut self, fg: Color, bg: Color) {
        self.color = ColorCode::new(fg, bg);
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.newline(),
            byte => {
                if self.col >= VGA_WIDTH {
                    self.newline();
                }
                self.buf.chars[self.row][self.col] = VgaChar {
                    ascii: byte,
                    color_code: self.color,
                };
                self.col += 1;
            }
        }
    }

    pub fn write_str_raw(&mut self, s: &str) {
        for byte in s.bytes() {
            match byte {
                0x20..=0x7E | b'\n' => self.write_byte(byte),
                _ => self.write_byte(0xFE), // unprintable → ■
            }
        }
    }

    fn newline(&mut self) {
        self.col = 0;
        if self.row + 1 < VGA_HEIGHT {
            self.row += 1;
        } else {
            self.scroll();
        }
    }

    fn scroll(&mut self) {
        // Move every row up by one
        for row in 1..VGA_HEIGHT {
            for col in 0..VGA_WIDTH {
                self.buf.chars[row - 1][col] = self.buf.chars[row][col];
            }
        }
        // Clear the last row
        let blank = VgaChar {
            ascii: b' ',
            color_code: self.color,
        };
        for col in 0..VGA_WIDTH {
            self.buf.chars[VGA_HEIGHT - 1][col] = blank;
        }
    }

    pub fn clear(&mut self) {
        let blank = VgaChar {
            ascii: b' ',
            color_code: self.color,
        };
        for row in 0..VGA_HEIGHT {
            for col in 0..VGA_WIDTH {
                self.buf.chars[row][col] = blank;
            }
        }
        self.col = 0;
        self.row = 0;
    }
}

// Implement fmt::Write so we can use write! / writeln! macros
impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write_str_raw(s);
        Ok(())
    }
}

// ---- Global singleton -------------------------------------------------------

// FIX: Mutex::new_with does not exist in spin 0.9.
// lazy_static! defers construction to first access, which is what we need
// because Writer::new() dereferences a raw pointer (the VGA buffer) — that
// can only happen at runtime, not in a const context.
lazy_static! {
    pub static ref WRITER: Mutex<Writer> = Mutex::new(Writer::new());
}

// ---- Convenience macros -----------------------------------------------------

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let mut w = $crate::vga::WRITER.lock();
        write!(w, $($arg)*).unwrap();
    }};
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

pub fn clear_screen() {
    WRITER.lock().clear();
}

pub fn set_color(fg: Color, bg: Color) {
    WRITER.lock().set_color(fg, bg);
}
