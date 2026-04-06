.section .text._start

.globl _start
_start:
    mrs x0, mpidr_el1
    and x0, x0, #3

    // Per-core stack (temporary at EL2, reused at EL1)
    mov x1, #0x10000
    mul x1, x1, x0
    ldr x2, =0x80000
    sub sp, x2, x1

    // Drop from EL2 to EL1h (Hypervisor → Kernel)
    ldr x1, =0x80000000
    msr hcr_el2, x1

    ldr x1, =0x3C5          // EL1h, DAIF masked
    msr spsr_el2, x1

    adr x1, el1_entry
    msr elr_el2, x1
    eret

el1_entry:
    // Set SP_EL1 for this core (x0 = core_id, preserved across eret)
    mov x1, #0x10000
    mul x1, x1, x0
    ldr x2, =0x80000
    sub sp, x2, x1

    cbz x0, clear_bss
    b wait_for_data

clear_bss:
    ldr x1, =__bss_start
    ldr x2, =__bss_end
1:  cmp x1, x2
    b.ge bss_done
    str xzr, [x1], #8
    b 1b

bss_done:
wait_for_data:
    bl rust_main
hang:
    wfe
    b hang
