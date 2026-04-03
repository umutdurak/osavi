.section .text._start

.globl _start
_start:
    /* Read processor ID. We only want CPU core 0 to do the setup. */
    mrs x0, mpidr_el1
    and x0, x0, #3
    cbz x0, master      /* If core ID is 0, jump to master */
    
hang:
    wfe
    b hang              /* Other cores sleep indefinitely */

master:
    /* We are booted in EL2 (Hypervisor mode). We need to drop to EL1 explicitly. */
    /* Configure HCR_EL2 (execution state for lower EL) to AArch64 */
    ldr x0, =0x80000000      // HCR_EL2.RW = 1 (AArch64)
    msr hcr_el2, x0

    /* Configure SPSR_EL2 */
    ldr x0, =0x3C5           // D, A, I, F masked exactly, EL1h (SP_EL1)
    msr spsr_el2, x0

    /* Set return address to el1_entry and return! */
    adr x0, el1_entry
    msr elr_el2, x0
    eret
    
el1_entry:
    /* Set stack pointer just below the loaded code at 0x80000 */
    ldr x0, =0x80000
    mov sp, x0

    /* Clear the BSS section (uninitialized data) */
    ldr x0, =__bss_start
    ldr x1, =__bss_end

clear_bss:
    cmp x0, x1
    b.ge bss_done
    str xzr, [x0], #8
    b clear_bss

bss_done:
    /* Jump over to the Rust entry point */
    bl rust_main
    b hang
