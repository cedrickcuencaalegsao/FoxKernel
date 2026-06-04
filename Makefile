# =============================================================================
# FoxOS — Makefile
# =============================================================================
TARGET    := x86_64-unknown-none
BUILD_DIR := build
LLD      := /opt/homebrew/bin/ld.lld
OBJCOPY  := /opt/homebrew/opt/llvm/bin/llvm-objcopy
STAGE1_BIN := $(BUILD_DIR)/stage1.bin
STAGE2_BIN := $(BUILD_DIR)/stage2.bin
KERNEL_LIB := kernel/target/$(TARGET)/release/libmyos_kernel.a
KERNEL_ELF := $(BUILD_DIR)/kernel.elf
KERNEL_BIN := $(BUILD_DIR)/kernel.bin
DISK_IMG   := $(BUILD_DIR)/foxos.img
QEMU_LOG   := $(BUILD_DIR)/qemu.log

.PHONY: all clean run run-debug run-headless dirs

all: dirs $(DISK_IMG)
	@echo ""
	@echo "  Build complete! Disk image: $(DISK_IMG)"
	@echo "  Run with:  make run"
	@echo ""

dirs:
	@mkdir -p $(BUILD_DIR)

# ---- Stage 1 ----------------------------------------------------------------
$(STAGE1_BIN): bootloader/stage1.asm
	@echo "[ASM]  Assembling Stage 1..."
	nasm -f bin -o $@ $<
	@test $$(wc -c < $@) -eq 512 || (echo "ERROR: Stage 1 is not 512 bytes!" && exit 1)
	@echo "       $$(wc -c < $@) bytes — OK"
	@printf "       Boot signature: "; xxd -s 510 -l 2 $@

# ---- Stage 2 ----------------------------------------------------------------
$(STAGE2_BIN): bootloader/stage2.asm
	@echo "[ASM]  Assembling Stage 2..."
	nasm -f bin -o $@ $<
	@echo "       $$(wc -c < $@) bytes"

# ---- Kernel (Rust) ----------------------------------------------------------
$(KERNEL_LIB): $(wildcard kernel/src/*.rs) kernel/Cargo.toml
	@echo "[RUST] Building kernel (release)..."
	cd kernel && cargo +nightly build --release \
	    -Z build-std=core,compiler_builtins \
	    -Z build-std-features=compiler-builtins-mem \
	    --target $(TARGET)

$(KERNEL_ELF): $(KERNEL_LIB) kernel/src/linker.ld
	@echo "[LD]   Linking kernel ELF..."
	$(LLD) -flavor ld \
	    -T kernel/src/linker.ld \
	    -o $@ \
	    $(KERNEL_LIB)
	@echo "       $$(wc -c < $@) bytes (ELF)"

$(KERNEL_BIN): $(KERNEL_ELF)
	@echo "[OBJ]  Extracting flat binary..."
	$(OBJCOPY) -O binary $< $@
	@echo "       $$(wc -c < $@) bytes (flat binary)"

# ---- Disk Image -------------------------------------------------------------
$(DISK_IMG): $(STAGE1_BIN) $(STAGE2_BIN) $(KERNEL_BIN)
	@echo "[IMG]  Creating disk image..."
	dd if=/dev/zero      of=$@ bs=1M   count=64  status=none
	dd if=$(STAGE1_BIN)  of=$@ bs=512  seek=0    conv=notrunc status=none
	dd if=$(STAGE2_BIN)  of=$@ bs=512  seek=1    conv=notrunc status=none
	dd if=$(KERNEL_BIN)  of=$@ bs=512  seek=17   conv=notrunc status=none
	@echo "       Disk image ready: $@"
	@echo "       Total size: $$(du -h $@ | cut -f1)"

# ---- QEMU -------------------------------------------------------------------
run: all
	@echo "[QEMU] Booting FoxOS... (log -> $(QEMU_LOG))"
	qemu-system-x86_64 \
	    -drive file=$(DISK_IMG),format=raw,index=0,media=disk \
	    -boot order=c,menu=off \
	    -m 128M \
	    -no-reboot \
	    -no-shutdown \
	    -serial stdio \
	    -display cocoa \
	    -vga std \
	    -d int,cpu_reset 2>$(QEMU_LOG)

run-debug: all
	@echo "[QEMU] Debug mode — GDB on :1234 (log -> $(QEMU_LOG))"
	qemu-system-x86_64 \
	    -drive file=$(DISK_IMG),format=raw,index=0,media=disk \
	    -boot order=c,menu=off \
	    -m 128M \
	    -no-reboot \
	    -no-shutdown \
	    -serial stdio \
	    -s -S \
	    -display cocoa \
	    -vga std \
	    -d int,cpu_reset 2>$(QEMU_LOG)

run-headless: all
	qemu-system-x86_64 \
	    -drive file=$(DISK_IMG),format=raw,index=0,media=disk \
	    -boot order=c,menu=off \
	    -m 128M \
	    -no-reboot \
	    -no-shutdown \
	    -nographic \
	    -serial mon:stdio \
	    -d int,cpu_reset 2>$(QEMU_LOG)

# ---- Clean ------------------------------------------------------------------
clean:
	@echo "[CLN]  Cleaning..."
	rm -rf $(BUILD_DIR)
	cd kernel && cargo clean
	@echo "       Done."
