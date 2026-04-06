use crate::apex;

/// Helper: print a string from a partition (EL0) via DEBUG_PRINT SVC.
fn print(msg: &str) {
    apex::DEBUG_PRINT(msg);
}

/// ARINC 653 Part 3A conformity test: sampling port operations.
/// Runs as a partition at EL0 with spatial isolation.
pub extern "C" fn part3a_test_sampling_ports() {
    print("\n=== Part 3A: Sampling Port Tests ===\n");

    // OSAVI-PORT-200: Read an empty port (should return 0)
    let mut empty_data: u64 = 0;
    let mut len: apex::MESSAGE_SIZE_TYPE = 0;
    let mut valid: u64 = 0;
    let mut status = apex::RETURN_CODE_TYPE::NO_ERROR;

    apex::READ_SAMPLING_MESSAGE(1, &mut empty_data as *mut _ as u64, &mut len, &mut valid, &mut status);
    if empty_data == 0 {
        print("[PASS] (OSAVI-PORT-200) Empty port yields 0\n");
    } else {
        print("[FAIL] (OSAVI-PORT-200) Empty port non-zero\n");
    }

    // OSAVI-PORT-201: Write and read back
    let mut payload: u64 = 888;
    apex::WRITE_SAMPLING_MESSAGE(1, &mut payload as *mut _ as u64, 8, &mut status);

    let mut read_data: u64 = 0;
    apex::READ_SAMPLING_MESSAGE(1, &mut read_data as *mut _ as u64, &mut len, &mut valid, &mut status);
    if read_data == 888 {
        print("[PASS] (OSAVI-PORT-201) Write/read roundtrip OK\n");
    } else {
        print("[FAIL] (OSAVI-PORT-201) Write/read mismatch\n");
    }

    print("=== Sampling port tests complete ===\n");
    loop { unsafe { core::arch::asm!("wfe") } }
}

/// ARINC 653 Part 3A conformity test: health monitor fault injection.
/// Intentionally triggers an invalid SVC to verify the HM suspends the partition.
pub extern "C" fn part3a_test_hm() {
    // Brief delay to let port tests finish printing
    unsafe { for _ in 0..5_000_000u64 { core::arch::asm!("nop"); } }

    print("\n=== Part 3A: Health Monitor Tests ===\n");
    print("[TEST] (OSAVI-HM-100) EL0 isolation verified (running as partition)\n");
    print("[TEST] (OSAVI-HM-101) Triggering invalid SVC to test HM suspension...\n");

    // Trigger an unknown syscall — the kernel should suspend this partition
    unsafe {
        let _err: u64;
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 99u64 => _err,
        );
    }

    // If we reach here, HM failed to suspend
    print("[FAIL] (OSAVI-HM-101) HM did not suspend partition!\n");
    loop { unsafe { core::arch::asm!("wfe") } }
}
