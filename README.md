# MyOS — x86-64 Operating System (Assembly + Rust, no C)

A bare-metal OS kernel written entirely in **NASM Assembly** (bootloader) and
**Rust** (kernel). No C, no libc, no std.

---

## Project Structure

```
myos/
├── Makefile
├── README.md
├── bootloader/
│   ├── stage1.asm      ← MBR boot sector (512 bytes, real mode, loads stage2)
│   └── stage2.asm      ← Protected→long mode setup, loads kernel
└── kernel/
    ├── Cargo.toml
    ├── .cargo/
    │   └── config.toml ← bare-metal target + build-std config
    └── src/
        ├── lib.rs       ← kernel_main() entry point, panic handler
        ├── linker.ld    ← linker script (kernel at 1 MiB)
        ├── vga.rs       ← VGA text mode driver + print!/println! macros
        ├── gdt.rs       ← Global Descriptor Table
        ├── idt.rs       ← Interrupt Descriptor Table + CPU exception handlers
        ├── pic.rs       ← 8259A PIC driver (IRQ remapping)
        ├── memory.rs    ← Physical frame allocator (bitmap)
        ├── keyboard.rs  ← PS/2 keyboard driver (scancode → ASCII)
        └── shell.rs     ← Interactive shell (help, echo, memstat, cpuid, …)
```

---

## Boot Flow

```
Power on
  └─ BIOS POST
       └─ Loads sector 0 (stage1.bin) to 0x7C00
            └─ Stage 1 (16-bit real mode)
                 • Sets up segments + stack
                 • Loads Stage 2 (sectors 1–16) to 0x8000
                 └─ Stage 2 (starts 16-bit, transitions to 64-bit)
                      • Enables A20 line
                      • Detects memory map (INT 15h E820)
                      • Loads kernel (sectors 17+) to 0x10000 → copies to 1 MiB
                      • Builds GDT (32-bit)
                      • Enters protected mode
                      • Sets up 4-level page tables (identity map 0–2 GiB)
                      • Enables PAE + long mode (EFER MSR)
                      • Enables paging → activates 64-bit mode
                      └─ Jumps to kernel_main() at 0x100000
                           └─ Rust kernel takes over
                                • GDT (64-bit)
                                • IDT (exceptions + IRQ handlers)
                                • PIC init (IRQ0=timer, IRQ1=keyboard)
                                • Physical frame allocator
                                • Enable interrupts
                                └─ Shell loop
```

---

## Prerequisites

### 1. Rust (nightly)

```bash
# Install rustup if you don't have it
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install nightly toolchain
rustup toolchain install nightly

# Add the bare-metal target
rustup target add x86_64-unknown-none --toolchain nightly

# Component needed for build-std
rustup component add rust-src --toolchain nightly
```

### 2. NASM assembler

```bash
# Ubuntu / Debian
sudo apt install nasm

# macOS (Homebrew)
brew install nasm

# Arch Linux
sudo pacman -S nasm
```

### 3. QEMU (for emulation)

```bash
# Ubuntu / Debian
sudo apt install qemu-system-x86

# macOS (Homebrew)
brew install qemu

# Arch Linux
sudo pacman -S qemu-system-x86
```

### 4. GNU binutils (ld linker)

```bash
# Usually already installed. If not:
sudo apt install binutils       # Ubuntu/Debian
brew install x86_64-elf-binutils  # macOS
```

---

## Building and Running

```bash
# Clone / cd into the project
cd myos

# Build everything + create disk image
make

# Run in QEMU
make run

# Debug (QEMU waits for GDB on port 1234)
make run-debug
# Then in another terminal:
gdb
  (gdb) target remote :1234
  (gdb) set architecture i386:x86-64
  (gdb) break kernel_main
  (gdb) continue

# Run headless (serial output only, good for CI)
make run-headless

# Clean build artifacts
make clean
```

---

## What You'll See

When QEMU boots:

```
MyOS Stage 1 Bootloader
Loading Stage 2...
OK
Loading kernel...
[BOOT] Entering protected mode...
[BOOT] Entering long mode...

████████████████████████████████████████████
█                                          █
█        MyOS Kernel Booting...            █
█        Assembly + Rust, no C!            █
█                                          █
████████████████████████████████████████████

[GDT] Initializing... OK
[IDT] Initializing... OK
[PIC] Initializing... OK
[MEM] Frame allocator ready. Total frames: 32512 (127 MiB usable)
[MEM] Initializing frame allocator... OK
[CPU] Enabling interrupts... OK

[OK] Kernel initialized successfully!
[MEM] 508 / 32512 frames used (126 MiB free)

╔══════════════════════════════════════╗
║         MyOS Shell v0.1              ║
║  Type 'help' for available commands  ║
╚══════════════════════════════════════╝

myos>
```

### Shell commands

| Command    | Description                          |
|------------|--------------------------------------|
| `help`     | Show available commands              |
| `clear`    | Clear the screen                     |
| `echo ...` | Print text                           |
| `memstat`  | Show physical memory usage           |
| `cpuid`    | Print CPU vendor, family, model      |
| `halt`     | Halt the CPU                         |
| `reboot`   | Reboot via keyboard controller       |

---

## Next Steps (What to Build Next)

### Milestone 2 — Virtual Memory
- `src/paging.rs` — map/unmap 4KiB pages, manage the CR3 page table
- `src/heap.rs` — kernel heap with `linked_list_allocator` crate
  - Enables `alloc` crate → `Vec`, `Box`, `String` in kernel

### Milestone 3 — Processes
- `src/process.rs` — process control block (PCB), kernel/user stacks
- `src/scheduler.rs` — round-robin scheduler with timer interrupt
- TSS (Task State Segment) for privilege-level switching
- Syscall interface via `SYSCALL`/`SYSRET` instructions

### Milestone 4 — Storage
- `src/ata.rs` — ATA PIO disk driver (read/write sectors)
- `src/fs/` — simple filesystem (FAT16 or a custom one)

### Milestone 5 — User Space
- ELF loader — parse ELF64 binaries, map into user address space
- Ring-3 processes with separate page tables
- System calls: `read`, `write`, `exit`, `fork`, `exec`

---

## Key Concepts

### Why `#![no_std]`?
`std` depends on OS services (heap, threads, I/O). Since **we are the OS**,
there's nothing beneath us. We use only `core` (portable Rust primitives) and
`alloc` (heap types, once we have a heap).

### Why nightly Rust?
We use `abi_x86_interrupt` — a calling convention that saves all registers
before calling the interrupt handler, matching what the CPU expects after
pushing an exception frame. It's not stable yet.

### Why identity mapping?
We map virtual address X → physical address X for all of memory. This keeps
the bootloader simple. A real OS would use higher-half mapping (kernel at
0xFFFFFFFF80000000) for better isolation.

### Spinlocks instead of Mutex?
Without an OS, there's no thread scheduler to sleep on. `spin::Mutex` busy-waits
(spins) until the lock is free — safe in a single-CPU kernel.

---

## Resources

- [Writing an OS in Rust](https://os.phil-opp.com/) — Philipp Oppermann's excellent series
- [OSDev Wiki](https://wiki.osdev.org/) — authoritative x86 reference
- [Intel Software Developer Manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html)
- [AMD64 Architecture Programmer's Manual](https://developer.amd.com/resources/developer-guides-manuals/)
- [NASM Documentation](https://nasm.us/doc/)
