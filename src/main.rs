#![no_std]
#![no_main]

mod uart;
mod exception;
mod timer;
mod hm;
mod ports;
mod mmu;
mod sched;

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

    // Load mock partitions
    sched::add_partition(0, partition_a);
    sched::add_partition(1, partition_b);

    loop {
        // Yield to the ether; interrupts will drive context switching
        unsafe { core::arch::asm!("wfe") };
    }
}

pub extern "C" fn partition_a() {
    loop {
        uart::MiniUart::send_str("A");
        unsafe {
            // Mock APEX WRITE_SAMPLING_MESSAGE (SVC #1) sending a payload of '777' through the generic bridge via x1.
            core::arch::asm!("mov x0, #1", "mov x1, #777", "svc #0");
            for _ in 0..5_000_000 { core::arch::asm!("nop"); }
        }
    }
}

pub extern "C" fn partition_b() {
    let mut message_count = 0;
    loop {
        uart::MiniUart::send_str("B");
        unsafe {
            // Mock APEX READ_SAMPLING_MESSAGE (SVC #2) 
            let _data: u64;
            core::arch::asm!("mov x0, #2", "svc #0", out("x0") _data);
            
            message_count += 1;
            
            // Intentionally crash Partition B on loop cycle 3 by simulating a bad SVC Hypercall API signature (SVC #99)
            if message_count == 3 {
                uart::MiniUart::send_str("\n[PARTITION B] Simulating API Exception!\n");
                core::arch::asm!("mov x0, #99", "svc #0");
            }
            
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
