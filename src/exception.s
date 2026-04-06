.global exception_vector_table
.align 11
exception_vector_table:
    // Current EL with SP0
    b default_handler ; .align 7
    b default_handler ; .align 7
    b default_handler ; .align 7
    b default_handler ; .align 7

    // Current EL with SPx (kernel mode)
    b sync_handler_spx      // Sync (SVC, Data Abort)
    .align 7
    b irq_handler_spx       // IRQ (Timer)
    .align 7
    b default_handler       // FIQ
    .align 7
    b default_handler       // SError
    .align 7

    // Lower EL using AArch64 (partition mode, EL0)
    b sync_handler_lower    // Sync (SVC from partition)
    .align 7
    b irq_handler_lower     // IRQ (Timer while partition running)
    .align 7
    b default_handler       // FIQ
    .align 7
    b default_handler       // SError
    .align 7

    // Lower EL using AArch32
    b default_handler ; .align 7
    b default_handler ; .align 7
    b default_handler ; .align 7
    b default_handler ; .align 7

// Save all registers including SP_EL0 for partition context preservation.
// Layout: x0-x29 (30 regs), LR, ELR_EL1, SPSR_EL1, SP_EL0 = 34 * 8 = 272 bytes
.macro save_all
    sub sp, sp, #34 * 8
    stp x0, x1, [sp, #16 * 0]
    stp x2, x3, [sp, #16 * 1]
    stp x4, x5, [sp, #16 * 2]
    stp x6, x7, [sp, #16 * 3]
    stp x8, x9, [sp, #16 * 4]
    stp x10, x11, [sp, #16 * 5]
    stp x12, x13, [sp, #16 * 6]
    stp x14, x15, [sp, #16 * 7]
    stp x16, x17, [sp, #16 * 8]
    stp x18, x19, [sp, #16 * 9]
    stp x20, x21, [sp, #16 * 10]
    stp x22, x23, [sp, #16 * 11]
    stp x24, x25, [sp, #16 * 12]
    stp x26, x27, [sp, #16 * 13]
    stp x28, x29, [sp, #16 * 14]

    mrs x21, elr_el1
    mrs x22, spsr_el1
    mrs x23, sp_el0
    stp x30, x21, [sp, #16 * 15]  // LR, ELR
    stp x22, x23, [sp, #16 * 16]  // SPSR, SP_EL0
.endm

// Restore all registers including SP_EL0, then return via ERET.
.macro restore_all
    ldp x22, x23, [sp, #16 * 16]  // SPSR, SP_EL0
    msr spsr_el1, x22
    msr sp_el0, x23
    ldp x30, x21, [sp, #16 * 15]  // LR, ELR
    msr elr_el1, x21

    ldp x28, x29, [sp, #16 * 14]
    ldp x26, x27, [sp, #16 * 13]
    ldp x24, x25, [sp, #16 * 12]
    ldp x22, x23, [sp, #16 * 11]
    ldp x20, x21, [sp, #16 * 10]
    ldp x18, x19, [sp, #16 * 9]
    ldp x16, x17, [sp, #16 * 8]
    ldp x14, x15, [sp, #16 * 7]
    ldp x12, x13, [sp, #16 * 6]
    ldp x10, x11, [sp, #16 * 5]
    ldp x8, x9, [sp, #16 * 4]
    ldp x6, x7, [sp, #16 * 3]
    ldp x4, x5, [sp, #16 * 2]
    ldp x2, x3, [sp, #16 * 1]
    ldp x0, x1, [sp, #16 * 0]
    add sp, sp, #34 * 8
    eret
.endm

sync_handler_spx:
    save_all
    mov x0, sp
    bl rust_sync_handler
    restore_all

irq_handler_spx:
    save_all
    mov x0, sp
    bl rust_irq_handler
    mov sp, x0
    restore_all

sync_handler_lower:
    save_all
    mov x0, sp
    bl rust_sync_handler
    restore_all

// Timer IRQ while a partition runs at EL0. Same logic as kernel-mode IRQ:
// save context, call scheduler for context switch, restore next partition.
irq_handler_lower:
    save_all
    mov x0, sp
    bl rust_irq_handler
    mov sp, x0
    restore_all

default_handler:
    save_all
    bl rust_default_handler
    restore_all
