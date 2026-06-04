// ════════════════════════════════════════════════════════════════════════
//  OSAVI boot stub  —  AArch64, Raspberry Pi / QEMU raspi3b
//
//  The firmware loads kernel8.img at 0x80000 and starts all four cores at
//  this label.  This stub does the minimum to hand control to Rust:
//
//    1. Park secondary cores (core 0 runs the kernel single-core for now)
//    2. Set up a stack
//    3. Drop from EL2 (hypervisor) to EL1 (OS kernel) — see lecture notes
//    4. Zero the .bss section
//    5. Call rust_main()
//
//  All device drivers (UART, timer, MMU) are configured later in Rust.
// ════════════════════════════════════════════════════════════════════════

.section .text._start
.globl _start

_start:
    // ── Core gating: only core 0 boots the kernel ───────────────────────
    mrs  x0, mpidr_el1
    and  x0, x0, #3              // x0 = core ID (0..3)
    cbnz x0, secondary_park

    // ── Stack: grows down from 0x80000 (just below the kernel image) ─────
    ldr  x1, =0x80000
    mov  sp, x1

    // ── Exception-level transition ──────────────────────────────────────
    // The Pi firmware enters at EL2 (the ARM hypervisor level).  An OS
    // kernel belongs at EL1.  There is no "descend" instruction, so we fake
    // an exception return (ERET) into EL1.  On QEMU's raspi3b we may start
    // at EL2 directly, or at EL3 (secure monitor) — handle both.
    mrs  x0, CurrentEL
    lsr  x0, x0, #2             // x0 = current EL (1, 2, or 3)

    cmp  x0, #3
    b.eq from_el3
    cmp  x0, #2
    b.eq from_el2
    b    at_el1                 // already at EL1: nothing to do

from_el3:
    // EL3 → EL2: configure secure monitor, then ERET to from_el2
    mov  x0, #0x0531           // SCR_EL3: RW=1 (EL2 AArch64), NS, HCE, SMD
    msr  scr_el3, x0
    mov  x0, #0x03C9           // SPSR_EL3: return to EL2h, DAIF masked
    msr  spsr_el3, x0
    adr  x0, from_el2
    msr  elr_el3, x0
    eret

from_el2:
    // EL2 → EL1: set EL1 to AArch64, then ERET to at_el1
    mrs  x0, hcr_el2
    orr  x0, x0, #(1 << 31)    // HCR_EL2.RW = 1  → EL1 executes AArch64
    msr  hcr_el2, x0
    mov  x0, #0x03C5           // SPSR_EL2: return to EL1h, DAIF masked
    msr  spsr_el2, x0
    adr  x0, at_el1
    msr  elr_el2, x0
    eret

at_el1:
    // Re-establish the stack (SP is banked per exception level)
    ldr  x1, =0x80000
    mov  sp, x1

    // ── Zero .bss ───────────────────────────────────────────────────────
    ldr  x1, =__bss_start
    ldr  x2, =__bss_end
1:  cmp  x1, x2
    b.ge bss_done
    str  xzr, [x1], #8
    b    1b
bss_done:

    // ── Enter Rust.  x0 = core ID (0 for the boot core). ────────────────
    mov  x0, #0
    bl   rust_main

    // rust_main never returns; park if it somehow does
hang:
    wfe
    b    hang

// Secondary cores wait here until the kernel is extended to use them.
secondary_park:
    wfe
    b    secondary_park
