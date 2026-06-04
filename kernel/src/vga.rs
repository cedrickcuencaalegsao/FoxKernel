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
    pub col: usize,
    pub row: usize,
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

    pub fn col(&self) -> usize {
        self.col
    }

    pub fn row(&self) -> usize {
        self.row
    }

    pub fn set_color(&mut self, fg: Color, bg: Color) {
        self.color = ColorCode::new(fg, bg);
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.newline(),
            0x08 => {
                if self.col > 0 {
                    self.col -= 1;
                    self.buf.chars[self.row][self.col] = VgaChar {
                        ascii: b' ',
                        color_code: self.color,
                    };
                }
            }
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
                0x08 => self.write_byte(0x08),
                0x20..=0x7E | b'\n' => self.write_byte(byte),
                _ => self.write_byte(0xFE),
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
        for row in 1..VGA_HEIGHT {
            for col in 0..VGA_WIDTH {
                self.buf.chars[row - 1][col] = self.buf.chars[row][col];
            }
        }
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

    /// Write a character directly into the buffer at (row, col) without
    /// advancing the writer position. Used for the soft cursor.
    pub fn poke(&mut self, row: usize, col: usize, ascii: u8) {
        self.buf.chars[row][col] = VgaChar {
            ascii,
            color_code: self.color,
        };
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

// ---- Public helpers ---------------------------------------------------------

pub fn clear_screen() {
    WRITER.lock().clear();
}

pub fn set_color(fg: Color, bg: Color) {
    WRITER.lock().set_color(fg, bg);
}

/// Current writer column (used by keyboard read_line for prompt boundary).
pub fn cursor_col() -> usize {
    WRITER.lock().col()
}

/// Current writer row.
pub fn cursor_row() -> usize {
    WRITER.lock().row()
}

// ---- Hardware cursor (VGA CRTC ports 0x3D4 / 0x3D5) ------------------------

/// Move the VGA hardware blinking cursor to the given (row, col).
pub fn set_hardware_cursor(row: usize, col: usize) {
    let pos: u16 = (row * VGA_WIDTH + col) as u16;
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x3D4u16,
            in("al") 0x0Eu8,
            options(nomem, nostack)
        );
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x3D5u16,
            in("al") ((pos >> 8) as u8),
            options(nomem, nostack)
        );
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x3D4u16,
            in("al") 0x0Fu8,
            options(nomem, nostack)
        );
        core::arch::asm!(
            "out dx, al",
            in("dx") 0x3D5u16,
            in("al") (pos as u8),
            options(nomem, nostack)
        );
    }
}

// ---- Software cursor --------------------------------------------------------

/// Draw a '_' at the current writer position without moving the writer.
pub fn draw_soft_cursor() {
    let mut w = WRITER.lock();
    let (row, col) = (w.row, w.col);
    w.poke(row, col, b'_');
}

/// Erase the soft cursor by writing a space at the current writer position.
pub fn erase_soft_cursor() {
    let mut w = WRITER.lock();
    let (row, col) = (w.row, w.col);
    w.poke(row, col, b' ');
}
