use crate::uart::MiniUart;

// Core 0 Interrupt Control on Pi 3 / Zero 2 W
const CORE0_TIMER_IRQCNTL: *mut u32 = 0x4000_0040 as *mut u32;

pub fn init() {
    unsafe {
        // 1. Give the timer a timeout value (e.g. 25 million cycles approx 1/2 sec)
        set_timeout(25_000_000);

        // 2. Enable the Virtual Timer
        let cntv_ctl: u64 = 1; 
        core::arch::asm!("msr cntv_ctl_el0, {}", in(reg) cntv_ctl);

        // 3. Route the Virtual Timer IRQ (bit 3) to Core 0
        core::ptr::write_volatile(CORE0_TIMER_IRQCNTL, 1 << 3);
    }
    MiniUart::send_str("System Timer initialized.\n");
}

pub fn set_timeout(cycles: u64) {
    unsafe {
        core::arch::asm!("msr cntv_tval_el0, {}", in(reg) cycles);
    }
}

pub fn handle_irq() {
    set_timeout(25_000_000); // Re-arm timer (approx 0.5s)
}
