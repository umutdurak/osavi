use crate::uart::MiniUart;

// Minimal test assertion wrapping DO-178C `UID` traceability
fn assert_test(condition: bool, req_id: &str, test_name: &str) {
    if condition {
        MiniUart::send_str("\n[TEST PASS] (");
        MiniUart::send_str(req_id);
        MiniUart::send_str(") - ");
        MiniUart::send_str(test_name);
        MiniUart::send_str("\n");
    } else {
        MiniUart::send_str("\n!! [TEST FAIL] (");
        MiniUart::send_str(req_id);
        MiniUart::send_str(") - ");
        MiniUart::send_str(test_name);
        MiniUart::send_str(" !!\n");
    }
}

pub extern "C" fn part3a_test_sampling_ports() {
    MiniUart::send_str("\n=== STARTING PART 3A CONFORMITY SUITE ===\n");
    
    unsafe {
        // Step 1: Read an empty sampling port (Should yield 0)
        let empty_data: u64;
        core::arch::asm!("mov x0, #2", "svc #0", out("x0") empty_data);
        assert_test(empty_data == 0, "OSAVI-PORT-200", "Empty Sampling Port yields default 0 payload");

        // Step 2: Write specific payload '888' targeting the sampling interface
        core::arch::asm!("mov x0, #1", "mov x1, #888", "svc #0");
        
        // Step 3: Read back and verify memory stability
        let payload_data: u64;
        core::arch::asm!("mov x0, #2", "svc #0", out("x0") payload_data);
        assert_test(payload_data == 888, "OSAVI-PORT-201", "Cross-partition SVC Sampling Port Memory Ferrying");

        MiniUart::send_str("[Test 1 Completed] Test Partition entering idle wait...\n");
        // Yield permanently to preserve a clean Test Matrix interface
        loop { core::arch::asm!("wfe") };
    }
}

pub extern "C" fn part3a_test_hm() {
    unsafe {
        // Sleep dynamically to allow Partition 0 to clear the serial stream initially
        for _ in 0..15_000_000 { core::arch::asm!("nop"); }
        
        MiniUart::send_str("\n=== EXECUTING HM FAULT INJECTION TESTS ===\n");
        MiniUart::send_str("[TEST DISPATCH] (OSAVI-HM-100) Intentionally issuing an Illegal Exception Block...\n");
        
        // Throw an illegal APEX identifier (99) to prove HM intercepts and drops context
        // If the Health Monitor acts correctly, the partition context will be securely suspended,
        // logging a success naturally on the Terminal output as it kills us.
        core::arch::asm!("mov x0, #99", "svc #0");
        
        // If we hit this line, HM failed to halt the partition!
        MiniUart::send_str("\n!! [TEST FAIL] (OSAVI-HM-101) HM Failed to suspend execution frame! !!\n");
        loop { core::arch::asm!("wfe") };
    }
}
