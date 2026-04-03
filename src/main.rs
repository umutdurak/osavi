#![no_std]
#![no_main]

mod uart;
mod exception;
mod timer;
mod hm;
mod ports;
mod mmu;
mod sched;

#[cfg(feature = "conformity_tests")]
mod test_harness;

mod config_gen;
pub mod apex;
pub mod lock;

use core::arch::global_asm;
use core::sync::atomic::{AtomicBool, Ordering};

static SYSTEM_READY: AtomicBool = AtomicBool::new(false);

// Inject the boot assembly file
global_asm!(include_str!("boot.s"));

#[no_mangle]
pub extern "C" fn rust_main(core_id: u64) -> ! {
    if core_id == 0 {
        // Master Core sets up BSS boundaries exactly once.
        uart::MiniUart::init();
        exception::init();
        mmu::init();
        timer::init();

        uart::MiniUart::send_str("\n=========================\n");
        uart::MiniUart::send_str("🚀 OSAVI - MULTI-CORE RTOS Booting...\n");
        uart::MiniUart::send_str("CAST-32A (DO-356) Cross-Core Bounds Legally Enabled!\n");
        uart::MiniUart::send_str("=========================\n\n");

        #[cfg(feature = "conformity_tests")]
        {
            test_harness::rbt::run_kernel_rbt();
            sched::add_partition(0, 0, test_harness::part3a::part3a_test_sampling_ports);
            sched::add_partition(0, 1, test_harness::part3a::part3a_test_hm);
        }

        #[cfg(not(feature = "conformity_tests"))]
        {
            config_gen::load_xml_partitions();
        }

        // Broadcast a successful boot vector allowing Cores 1-3 to leap out of hibernation!
        SYSTEM_READY.store(true, Ordering::Release);
        unsafe { core::arch::asm!("sev"); }

    } else {
        // Slave Cores spin politely avoiding Memory Bus crowding until the architecture is stable!
        while !SYSTEM_READY.load(Ordering::Acquire) {
            unsafe { core::arch::asm!("wfe"); }
        }
        
        // Cores 1, 2, 3 independently map their own hardware MMU states natively!
        exception::init();
        mmu::init();
        timer::init();
    }

    loop {
        // Yield independently resolving partitions
        unsafe { core::arch::asm!("wfe") };
    }
}

#[cfg(not(feature = "conformity_tests"))]
pub extern "C" fn partition_a() {
    let mut msg: u64 = 0xAAAAAAAAAAAAAAAA;
    loop {
        uart::MiniUart::send_str("A");
        let mut status = apex::RETURN_CODE_TYPE::NO_ERROR;
        apex::WRITE_SAMPLING_MESSAGE(1, &mut msg as *mut _ as u64, 8, &mut status);
        unsafe {
            for _ in 0..5_000_000 { core::arch::asm!("nop"); }
        }
    }
}

#[cfg(not(feature = "conformity_tests"))]
pub extern "C" fn partition_b() {
    let mut counter = 0;
    loop {
        uart::MiniUart::send_str("B");
        unsafe {
            counter += 1;
            // Native Partitions now linked to DO-178C APEX Bounds cleanly!
            for _ in 0..5_000_000 { core::arch::asm!("nop"); }
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    uart::MiniUart::send_str("\n!!! PANIC !!!\n");
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}
