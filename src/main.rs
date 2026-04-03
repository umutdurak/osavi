#![no_std]
#![no_main]

mod uart;
mod exception;
mod timer;
mod hm;
mod ports;
mod mmu;
mod sched;
mod part3a;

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

    // Load natively bound ARINC 653 Part 3A Test Partitions
    sched::add_partition(0, part3a::part3a_test_sampling_ports);
    sched::add_partition(1, part3a::part3a_test_hm);

    loop {
        // Yield to the ether; interrupts will drive context switching
        unsafe { core::arch::asm!("wfe") };
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    uart::MiniUart::send_str("\n!!! PANIC !!!\n");
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}
