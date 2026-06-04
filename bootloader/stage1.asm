; =============================================================================
; Stage 1 Bootloader — MyOS
; Loaded by BIOS at 0x7C00, runs in 16-bit real mode
; Goal: load Stage 2 from disk, jump to it
; =============================================================================

[BITS 16]
[ORG 0x7C00]

STAGE2_LOAD_ADDR  equ 0x8000      ; where we load Stage 2
STAGE2_SECTORS    equ 16          ; how many sectors to load (8 KB)
STAGE2_START_LBA  equ 1           ; Stage 2 starts at LBA sector 1

start:
    ; Disable interrupts while setting up segment registers
    cli

    ; Zero out all segment registers; set stack just below 0x7C00
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00

    ; Save the BIOS drive number (BIOS puts it in DL on boot)
    mov [boot_drive], dl

    sti

    ; Print boot message
    mov si, msg_boot
    call print_string

    ; Load Stage 2 from disk using LBA (INT 13h, AH=42h — Extended Read)
    call load_stage2

    ; Jump to Stage 2
    jmp STAGE2_LOAD_ADDR

; -----------------------------------------------------------------------------
; load_stage2 — uses BIOS INT 13h extended read (LBA mode)
; -----------------------------------------------------------------------------
load_stage2:
    mov si, msg_loading
    call print_string

    ; Build the Disk Address Packet on the stack
    mov ah, 0x42                  ; Extended Read Sectors
    mov dl, [boot_drive]
    mov si, dap                   ; pointer to DAP structure
    int 0x13

    jc disk_error                 ; CF set = error

    mov si, msg_ok
    call print_string
    ret

disk_error:
    mov si, msg_disk_err
    call print_string
    jmp $                         ; hang forever

; -----------------------------------------------------------------------------
; print_string — print null-terminated string from SI using BIOS teletype
; -----------------------------------------------------------------------------
print_string:
    pusha
.loop:
    lodsb                         ; AL = *SI++
    test al, al
    jz .done
    mov ah, 0x0E                  ; BIOS teletype
    mov bh, 0
    int 0x10
    jmp .loop
.done:
    popa
    ret

; -----------------------------------------------------------------------------
; Data
; -----------------------------------------------------------------------------
boot_drive db 0

; Disk Address Packet (DAP) for INT 13h extended read
dap:
    db 0x10                       ; size of DAP = 16 bytes
    db 0                          ; reserved
    dw STAGE2_SECTORS             ; number of sectors to read
    dw STAGE2_LOAD_ADDR           ; destination offset
    dw 0x0000                     ; destination segment
    dq STAGE2_START_LBA           ; 64-bit LBA start sector

msg_boot     db "MyOS Stage 1 Bootloader", 0x0D, 0x0A, 0
msg_loading  db "Loading Stage 2...", 0x0D, 0x0A, 0
msg_ok       db "OK", 0x0D, 0x0A, 0
msg_disk_err db "DISK ERROR! Halted.", 0x0D, 0x0A, 0

; -----------------------------------------------------------------------------
; Boot sector padding + signature
; Must be exactly 512 bytes, last two bytes = 0x55 0xAA
; -----------------------------------------------------------------------------
times 510 - ($ - $$) db 0
dw 0xAA55
