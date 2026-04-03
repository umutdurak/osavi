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

use core::arch::global_asm;

// Inject the boot assembly file
global_asm!(include_str!("boot.s"));

#[no_mangle]
pub extern "C" fn rust_main() -> ! {
    // Initialize the Mini UART
    uart::MiniUart::init();
    
    // Initialize the Exception Vector Table
    exception::init();

    // Lockdown MMU Page Tables (Spatial Partitioning bedrock)
    mmu::init();

    // Initialize Timer Interrupts (Temporal Partitioning bedrock)
    timer::init();

    uart::MiniUart::send_str("\n=========================\n");
    uart::MiniUart::send_str("🚀 OSAVI - Bare-metal RTOS running...\n");
    uart::MiniUart::send_str("Interrupts and Scheduling Timer armed!\n");
    uart::MiniUart::send_str("=========================\n\n");

    #[cfg(feature = "conformity_tests")]
    {
        // System Hardware Diagnostic RBTs cleanly bounded before exposing unsafe domains limits
        test_harness::rbt::run_kernel_rbt();
        
        // Load natively bound ARINC 653 Part 3A Test Partitions (Test Execution Profile)
        sched::add_partition(0, test_harness::part3a::part3a_test_sampling_ports);
        sched::add_partition(1, test_harness::part3a::part3a_test_hm);
    }

    #[cfg(not(feature = "conformity_tests"))]
    {
        // Load operational APEX Application Partitions (Offline XML Blueprint Generation)
        config_gen::load_xml_partitions();
    }

    loop {
        // Yield to the ether; interrupts will drive context switching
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
