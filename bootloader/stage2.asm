; =============================================================================
; Stage 2 Bootloader — FoxOS
; Loaded at 0x8000 by Stage 1, still in 16-bit real mode
; Steps:
;   1. Enable A20 line
;   2. Detect memory map (INT 15h E820)
;   3. Load kernel from disk to 0x10000
;   4. Enter 32-bit protected mode
;   5. Copy kernel from 0x10000 to 0x100000 (1 MiB)
;   6. Set up 4-level paging
;   7. Enable 64-bit long mode
;   8. Jump to kernel entry at 0x100000
; =============================================================================

[BITS 16]
[ORG 0x8000]

KERNEL_LOAD_SEG     equ 0x1000    ; load kernel to segment 0x1000 = phys 0x10000
KERNEL_LOAD_PHYS    equ 0x10000   ; physical address of temporary load area
KERNEL_FINAL_ADDR   equ 0x100000  ; final kernel address: 1 MiB
KERNEL_SECTORS      equ 299       ; 152808 bytes / 512 = 298.45 → round up
KERNEL_START_LBA    equ 17        ; kernel starts at LBA sector 17 in disk image
PML4_ADDR           equ 0x1000    ; page tables at 0x1000–0x5000

; =============================================================================
; 16-BIT REAL MODE START
; =============================================================================
start16:
    mov [boot_drive], dl          ; save BIOS boot drive number
    mov si, msg_stage2
    call print16

    ; Step 1: Enable A20 via port 0x92 (fast A20)
    in  al, 0x92
    or  al, 2
    out 0x92, al

    ; Step 2: Detect memory map
    call detect_memory

    ; Step 3: Load kernel sectors from disk
    call load_kernel_disk

    ; Step 4: Enter protected mode → long mode → jump to kernel
    call enter_protected_mode

    cli
    hlt

; -----------------------------------------------------------------------------
; detect_memory — BIOS E820 memory map
; -----------------------------------------------------------------------------
detect_memory:
    mov di, mmap_buffer
    xor ebx, ebx
    xor bp, bp
.loop:
    mov eax, 0xE820
    mov ecx, 24
    mov edx, 0x534D4150
    int 0x15
    jc  .done
    cmp eax, 0x534D4150
    jne .done
    test ecx, ecx
    jz  .next
    inc bp
    add di, 24
.next:
    test ebx, ebx
    jnz .loop
.done:
    mov [mmap_count], bp
    ret

; -----------------------------------------------------------------------------
; print16 — print null-terminated string via BIOS teletype
; -----------------------------------------------------------------------------
print16:
    pusha
.loop:
    lodsb
    test al, al
    jz   .done
    mov  ah, 0x0E
    xor  bh, bh
    int  0x10
    jmp  .loop
.done:
    popa
    ret

; -----------------------------------------------------------------------------
; print_hex_byte — print AL as 2 hex digits via BIOS teletype
; -----------------------------------------------------------------------------
print_hex_byte:
    pusha
    mov cx, ax
    shr al, 4
    call .nibble
    mov ax, cx
    and al, 0x0F
    call .nibble
    popa
    ret
.nibble:
    add al, '0'
    cmp al, '9'
    jle .print
    add al, 7
.print:
    mov ah, 0x0E
    xor bh, bh
    int 0x10
    ret

; -----------------------------------------------------------------------------
; load_kernel_disk — load in 127-sector chunks to avoid DMA boundary errors
;   Error code 09 = data boundary error: single large read crossed 64K boundary
;   Fix: read <=127 sectors at a time, advancing segment each chunk
; -----------------------------------------------------------------------------
load_kernel_disk:
    xor ax, ax
    mov ds, ax
    mov si, msg_kern_load
    call print16

    ; initialise chunk state
    mov dword [chunk_lba],     KERNEL_START_LBA
    mov dword [chunk_lba + 4], 0
    mov word  [chunk_seg],     KERNEL_LOAD_SEG
    mov word  [chunk_off],     0
    mov word  [sectors_left],  KERNEL_SECTORS

.next_chunk:
    mov ax, [sectors_left]
    test ax, ax
    jz  .done

    cmp ax, 127
    jle .do_read
    mov ax, 127

.do_read:
    ; fill DAP
    mov [kernel_dap + 2], ax          ; sector count
    mov bx, [chunk_off]
    mov [kernel_dap + 4], bx          ; dest offset
    mov bx, [chunk_seg]
    mov [kernel_dap + 6], bx          ; dest segment
    mov eax, [chunk_lba]
    mov [kernel_dap + 8], eax         ; LBA low
    mov eax, [chunk_lba + 4]
    mov [kernel_dap + 12], eax        ; LBA high

    mov ah, 0x42
    mov dl, [boot_drive]
    mov si, kernel_dap
    int 0x13
    jc  .err

    ; advance state
    mov ax, [kernel_dap + 2]          ; sectors read this chunk
    sub [sectors_left], ax
    add [chunk_lba], ax               ; advance LBA

    ; advance segment: ax sectors * 512 bytes / 16 = ax * 32
    mov bx, ax
    shl bx, 5
    add [chunk_seg], bx

    jmp .next_chunk

.done:
    ret

.err:
    mov al, ah
    call print_hex_byte
    mov si, msg_disk_err
    call print16
    jmp $

; -----------------------------------------------------------------------------
; enter_protected_mode
; -----------------------------------------------------------------------------
enter_protected_mode:
    cli
    lgdt [gdt32_desc]
    mov  eax, cr0
    or   eax, 1
    mov  cr0, eax
    jmp  0x08:pm_start

; =============================================================================
; DATA
; =============================================================================
msg_stage2    db "MyOS Stage 2 OK", 0x0D, 0x0A, 0
msg_kern_load db "Loading kernel...", 0x0D, 0x0A, 0
msg_disk_err  db "Kernel load failed!", 0x0D, 0x0A, 0

boot_drive    db 0
mmap_count    dw 0
mmap_buffer   times 24*32 db 0

; chunk state (initialised at runtime by load_kernel_disk)
chunk_lba     dd 0, 0
chunk_seg     dw 0
chunk_off     dw 0
sectors_left  dw 0

; Disk Address Packet (filled at runtime)
kernel_dap:
    db 0x10                       ; DAP size = 16 bytes
    db 0                          ; reserved
    dw 0                          ; sector count  — filled at runtime
    dw 0                          ; dest offset   — filled at runtime
    dw 0                          ; dest segment  — filled at runtime
    dq 0                          ; LBA           — filled at runtime

; =============================================================================
; 32-bit GDT (for protected mode transition)
; =============================================================================
align 8
gdt32:
    dq 0                          ; null
    ; code: base=0, limit=4GiB, 32-bit exec/read
    dw 0xFFFF, 0x0000
    db 0x00, 10011010b, 11001111b, 0x00
    ; data: base=0, limit=4GiB, read/write
    dw 0xFFFF, 0x0000
    db 0x00, 10010010b, 11001111b, 0x00
gdt32_desc:
    dw $ - gdt32 - 1
    dd gdt32

; =============================================================================
; 32-BIT PROTECTED MODE
; =============================================================================
[BITS 32]

pm_start:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    mov esp, 0x90000

    ; Load 64-bit GDT
    lgdt [gdt64_desc]

    ; Copy kernel from temporary load area (0x10000) to 1 MiB (0x100000)
    mov esi, KERNEL_LOAD_PHYS     ; source: 0x10000
    mov edi, KERNEL_FINAL_ADDR    ; dest:   0x100000
    mov ecx, (KERNEL_SECTORS * 512) / 4
    rep movsd

    ; Set up identity-mapped paging
    call setup_paging

    ; Enable PAE
    mov eax, cr4
    or  eax, (1 << 5)
    mov cr4, eax

    ; Point CR3 to PML4
    mov eax, PML4_ADDR
    mov cr3, eax

    ; Enable long mode in EFER
    mov ecx, 0xC0000080
    rdmsr
    or  eax, (1 << 8)
    wrmsr

    ; Enable paging — activates long mode
    mov eax, cr0
    or  eax, (1 << 31)
    mov cr0, eax

    jmp 0x08:lm_start

; -----------------------------------------------------------------------------
; setup_paging — identity map first 2 GiB with 2 MiB huge pages
; -----------------------------------------------------------------------------
setup_paging:
    ; Zero 16 KiB for page tables
    mov edi, PML4_ADDR
    mov ecx, 0x4000 / 4
    xor eax, eax
    rep stosd

    ; PML4[0] → PDPT @ 0x2000
    mov dword [PML4_ADDR],     0x2003
    mov dword [PML4_ADDR + 4], 0

    ; PDPT[0] → PD @ 0x3000 (0–1 GiB)
    mov dword [0x2000], 0x3003
    mov dword [0x2004], 0

    ; PDPT[1] → PD @ 0x4000 (1–2 GiB, where kernel lives)
    mov dword [0x2008], 0x4003
    mov dword [0x200C], 0

    ; PD @ 0x3000: 512 x 2 MiB huge pages covering 0-1 GiB
    mov edi, 0x3000
    mov eax, 0x000083
    mov ecx, 512
.pd0:
    mov [edi],        eax
    mov dword [edi+4], 0
    add eax, 0x200000
    add edi, 8
    loop .pd0

    ; PD @ 0x4000: 512 x 2 MiB huge pages covering 1-2 GiB
    mov edi, 0x4000
    mov eax, 0x40000083
    mov ecx, 512
.pd1:
    mov [edi],        eax
    mov dword [edi+4], 0
    add eax, 0x200000
    add edi, 8
    loop .pd1

    ret

; =============================================================================
; 64-bit GDT
; =============================================================================
align 8
gdt64:
    dq 0
    ; code: L=1 (long mode)
    dw 0xFFFF, 0x0000
    db 0x00, 10011010b, 00100000b, 0x00
    ; data
    dw 0xFFFF, 0x0000
    db 0x00, 10010010b, 00000000b, 0x00
gdt64_desc:
    dw $ - gdt64 - 1
    dq gdt64

; =============================================================================
; 64-BIT LONG MODE
; =============================================================================
[BITS 64]

lm_start:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    mov rsp, 0x90000

    ; Kernel was copied to 0x100000 — jump directly to entry point
    mov rax, KERNEL_FINAL_ADDR
    jmp rax

    cli
    hlt
