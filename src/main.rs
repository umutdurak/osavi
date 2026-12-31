#![no_std]
#![no_main]

mod uart;
mod auxuart;
mod link;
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
pub mod hil;
pub mod lock;
pub mod sampling;

use core::arch::global_asm;
use core::sync::atomic::{AtomicBool, Ordering};

static SYSTEM_READY: AtomicBool = AtomicBool::new(false);

global_asm!(include_str!("boot.s"));

// C partition entry points linked from apps/*.o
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

        uart::MiniUart::send_str("\r\n");
        uart::MiniUart::send_str("============================================================\r\n");
        uart::MiniUart::send_str("  OSAVI — Open Source ARINC 653 Virtual Integrator\r\n");
        uart::MiniUart::send_str("  Educational Bare-Metal RTOS  |  BCM2710 Cortex-A53\r\n");
        uart::MiniUart::send_str("============================================================\r\n");
        uart::MiniUart::send_str("\r\n");

        uart::MiniUart::send_str("[KERNEL] Initializing exception vectors (VBAR_EL1)...\r\n");
        exception::init();

        uart::MiniUart::send_str("[KERNEL] Initializing MMU: kernel identity map, EL0 isolation...\r\n");
        mmu::init();

        uart::MiniUart::send_str("[KERNEL] Initializing the system timer (ARM generic timer)...\r\n");
        timer::init_core(0);

        uart::MiniUart::send_str("\r\n");
        uart::MiniUart::send_str("[KERNEL] Initializing the link: mini UART, 115200 baud...\r\n");
        link::init();

        uart::MiniUart::send_str("\r\n");
        uart::MiniUart::send_str("[KERNEL] Loading partition schedule from system_config.xml:\r\n");
        uart::MiniUart::send_str("  Partition 0  AltitudeSensor   Core 0   Window  1ms   [C]\r\n");
        uart::MiniUart::send_str("  Partition 1  FlightDisplay    Core 0   Window  1ms   [Rust]\r\n");
        uart::MiniUart::send_str("  Partition 2  Control          Core 0   Window  6ms   [Rust]\r\n");
        uart::MiniUart::send_str("  Partition 3  Link             Core 0   Window 12ms   [Rust]\r\n");
        uart::MiniUart::send_str("  Major frame 20ms: one period of the hardware-in-the-loop loop.\r\n");
        uart::MiniUart::send_str("\r\n");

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

        uart::MiniUart::send_str("[KERNEL] All partitions registered. Starting scheduler.\r\n");
        uart::MiniUart::send_str("------------------------------------------------------------\r\n");
        uart::MiniUart::send_str("\r\n");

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

    // Idle — timer IRQs drive the partition scheduler
    loop { unsafe { core::arch::asm!("wfe") }; }
}

// ── Flight Display Partition (Rust, EL0) ─────────────────────────────────────
// Reads altitude from Sampling Port 1 and displays it.
// All output via DEBUG_PRINT SVC — direct UART access is kernel-only.
#[cfg(not(feature = "conformity_tests"))]
#[no_mangle]
pub extern "C" fn flight_display_main() {
    let mut altitude: u64 = 0;
    let mut len: apex::MESSAGE_SIZE_TYPE = 0;
    let mut valid: u64 = 0;
    let mut status = apex::RETURN_CODE_TYPE::NO_ERROR;

    apex::DEBUG_PRINT("[P1:FlightDisplay] NORMAL mode. Polling sampling port 1...\n");

    let mut last_shown: u64 = u64::MAX;
    loop {
        apex::READ_SAMPLING_MESSAGE(
            1,
            &mut altitude as *mut _ as u64,
            &mut len,
            &mut valid,
            &mut status,
        );

        // Only report when the value actually changes — this makes the
        // producer→consumer data flow over the sampling port easy to follow.
        if valid == 1 && altitude != last_shown {
            apex::DEBUG_PRINT("[P1:FlightDisplay] received ALT=");
            apex::debug_print_u64(altitude);
            apex::DEBUG_PRINT(" ft from port 1\n");
            last_shown = altitude;
        }

        unsafe { for _ in 0..10_000u64 { core::arch::asm!("nop"); } }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    uart::MiniUart::send_str("\r\n[KERNEL] !! PANIC !! System halted.\r\n");
    loop { unsafe { core::arch::asm!("wfe") }; }
}
