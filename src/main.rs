#![no_std]
#![no_main]

mod uart;
mod exception;
mod timer;
mod hm;
mod ports;
mod mmu;
mod sched;
mod process;
mod semaphore;

#[cfg(feature = "conformity_tests")]
mod test_harness;

mod config_gen;
pub mod apex;
pub mod lock;

use core::arch::global_asm;
use core::sync::atomic::{AtomicBool, Ordering};

static SYSTEM_READY: AtomicBool = AtomicBool::new(false);

global_asm!(include_str!("boot.s"));

// C partition entry points (linked from apps/*.o).
// Extern "C" functions are unsafe to call, so we wrap them in safe trampolines
// that the scheduler can invoke directly.
#[cfg(not(feature = "conformity_tests"))]
mod c_partitions {
    extern "C" { fn altitude_sensor_main(); }

    #[no_mangle]
    pub extern "C" fn altitude_sensor_trampoline() {
        unsafe { altitude_sensor_main(); }
    }
}

#[no_mangle]
pub extern "C" fn rust_main(core_id: u64) -> ! {
    if core_id == 0 {
        uart::MiniUart::init();
        exception::init();
        mmu::init();
        timer::init_core(0);

        uart::MiniUart::send_str("\n=========================\n");
        uart::MiniUart::send_str("OSAVI - ARINC 653 Core Software\n");
        uart::MiniUart::send_str("Target: BCM2710 Cortex-A53 (Pi Zero 2 W)\n");
        uart::MiniUart::send_str("=========================\n\n");

        #[cfg(feature = "conformity_tests")]
        {
            test_harness::rbt::run_kernel_rbt();
            sched::add_partition(0, 0, test_harness::part3a::part3a_test_sampling_ports, 10);
            sched::add_partition(0, 1, test_harness::part3a::part3a_test_hm, 10);
        }

        #[cfg(not(feature = "conformity_tests"))]
        {
            config_gen::load_xml_partitions();
        }

        SYSTEM_READY.store(true, Ordering::Release);
        unsafe { core::arch::asm!("sev"); }

    } else {
        while !SYSTEM_READY.load(Ordering::Acquire) {
            unsafe { core::arch::asm!("wfe"); }
        }

        exception::init();
        mmu::init();
        timer::init_core(core_id);
    }

    // Idle loop: timer IRQs drive partition scheduling
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}

// Flight Display Partition (Rust): reads altitude from Sampling Port 1.
// Runs at EL0 with spatial isolation. Uses DEBUG_PRINT SVC for output
// since UART MMIO is kernel-only.
#[cfg(not(feature = "conformity_tests"))]
#[no_mangle]
pub extern "C" fn flight_display_main() {
    let mut altitude: u64 = 0;
    let mut len: apex::MESSAGE_SIZE_TYPE = 0;
    let mut valid: u64 = 0;
    let mut status = apex::RETURN_CODE_TYPE::NO_ERROR;

    loop {
        apex::READ_SAMPLING_MESSAGE(
            1,
            &mut altitude as *mut _ as u64,
            &mut len,
            &mut valid,
            &mut status,
        );

        if valid == 1 {
            apex::DEBUG_PRINT("[PFD] Altitude updated.\n");
        }

        unsafe { for _ in 0..100_000u64 { core::arch::asm!("nop"); } }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    uart::MiniUart::send_str("\n!!! PANIC !!!\n");
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}
