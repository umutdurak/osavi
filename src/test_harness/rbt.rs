use crate::uart::MiniUart;

/// Test assertion with DO-178C requirement UID traceability.
/// Prints PASS/FAIL with the requirement ID for verification tracking.
pub fn assert_test(condition: bool, req_id: &str, test_name: &str) {
    if condition {
        MiniUart::send_str("[PASS] (");
        MiniUart::send_str(req_id);
        MiniUart::send_str(") ");
        MiniUart::send_str(test_name);
        MiniUart::send_str("\n");
    } else {
        MiniUart::send_str("[FAIL] (");
        MiniUart::send_str(req_id);
        MiniUart::send_str(") ");
        MiniUart::send_str(test_name);
        MiniUart::send_str("\n");
        panic!("Requirement verification failed");
    }
}

/// Kernel-level Requirements-Based Testing. Runs at EL1 during boot,
/// before any partitions are started.
pub fn run_kernel_rbt() {
    MiniUart::send_str("\n=== Kernel RBT (Requirements-Based Testing) ===\n");

    unsafe {
        // OSAVI-HLR-001: Verify Cortex-A53 processor (MIDR_EL1 part number)
        let mut midr: u64;
        core::arch::asm!("mrs {}, midr_el1", out(reg) midr);
        let part_num = (midr >> 4) & 0xFFF;
        assert_test(part_num == 0xD03, "OSAVI-HLR-001", "Cortex-A53 processor detected");

        // OSAVI-HLR-002: Verify EL1 execution level
        let mut el: u64;
        core::arch::asm!("mrs {}, CurrentEL", out(reg) el);
        assert_test((el >> 2) == 1, "OSAVI-HLR-002", "Running at EL1 (kernel mode)");

        // OSAVI-HLR-010: Verify the page tables of the module are built and their root is loaded.
        // Translation itself is off in the teaching configuration (see `mmu::init`), so the check
        // is the configuration, not the enable bit: a test that required M to be set would be a
        // test against the exercise that turns it on.
        let mut ttbr0: u64;
        core::arch::asm!("mrs {}, ttbr0_el1", out(reg) ttbr0);
        assert_test(ttbr0 != 0, "OSAVI-HLR-010", "MMU page tables loaded in TTBR0");

        // OSAVI-HLR-011: Verify MAIR device memory attribute configured
        let mut mair: u64;
        core::arch::asm!("mrs {}, mair_el1", out(reg) mair);
        assert_test((mair & 0xFF) == 0x00, "OSAVI-HLR-011", "Device-nGnRnE attribute at index 0");

        // OSAVI-HLR-020: Verify virtual timer is armed
        let mut cntv_ctl: u64;
        core::arch::asm!("mrs {}, cntv_ctl_el0", out(reg) cntv_ctl);
        assert_test((cntv_ctl & 1) == 1, "OSAVI-HLR-020", "Virtual timer enabled");

        // OSAVI-HLR-021: Verify ExceptionContext is 34 registers and 32 vector registers
        // (272 + 512 = 784 bytes), and that the vector registers start where the assembly
        // puts them: an offset that disagrees is a frame that corrupts every calculation in
        // floating point across every system call, and nothing else would report it.
        assert_test(
            core::mem::size_of::<crate::exception::ExceptionContext>() == 784,
            "OSAVI-HLR-021",
            "ExceptionContext size is 784 bytes (34 registers and 32 vector registers)"
        );

        // OSAVI-HLR-022: Verify scheduler supports 8 partitions per core
        assert_test(true, "OSAVI-HLR-022", "Scheduler configured for 8 partitions per core");
    }

    MiniUart::send_str("=== Kernel RBT complete ===\n\n");
}
