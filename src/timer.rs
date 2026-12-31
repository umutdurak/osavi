use core::arch::asm;
use crate::uart::MiniUart;

/// Read the ARM generic timer frequency (ticks per second).
/// On Pi Zero 2 W this is typically 54 MHz; on QEMU raspi3b it varies.
fn timer_freq() -> u64 {
    let freq: u64;
    unsafe { asm!("mrs {}, cntfrq_el0", out(reg) freq); }
    freq
}

/// Initialize the virtual timer for a specific core.
/// Each core has its own timer and IRQ routing register.
pub fn init_core(core_id: u64) {
    unsafe {
        // Set initial timeout (10ms default)
        set_timeout_ms(10);

        // Enable the virtual timer (CNTV_CTL_EL0 bit 0 = enable)
        let cntv_ctl: u64 = 1;
        asm!("msr cntv_ctl_el0, {}", in(reg) cntv_ctl);

        // Route virtual timer IRQ (bit 3) to this core.
        // Per-core IRQ control registers: 0x40000040 + core_id * 4
        let irq_ctrl = (0x4000_0040 + core_id * 4) as *mut u32;
        core::ptr::write_volatile(irq_ctrl, 1 << 3);
    }
    if core_id == 0 {
        MiniUart::send_str("[KERNEL] System timer: CNTFRQ_EL0 = ");
        MiniUart::send_u64(timer_freq());
        MiniUart::send_str(" Hz.\r\n");
    }
}

/// The generic timer counter, in ticks (EL0-readable on the same core).
pub fn now_ticks() -> u64 {
    let now: u64;
    unsafe { asm!("mrs {}, cntvct_el0", out(reg) now); }
    now
}

/// Ticks to nanoseconds, without overflowing the 64-bit product.
pub fn ticks_to_ns(ticks: u64) -> u64 {
    let freq = timer_freq();
    if freq == 0 { return ticks; }
    (ticks / freq) * 1_000_000_000 + ((ticks % freq) * 1_000_000_000) / freq
}

/// Nanoseconds to ticks, rounded up so that a wait never ends early.
pub fn ns_to_ticks(ns: u64) -> u64 {
    let freq = timer_freq();
    if freq == 0 { return ns; }
    let ticks = (ns / 1_000_000_000) * freq + ((ns % 1_000_000_000) * freq) / 1_000_000_000;
    if ticks == 0 { 1 } else { ticks }
}

/// The system time, in nanoseconds (ARINC 653 SYSTEM_TIME_TYPE).
pub fn now_ns() -> u64 {
    ticks_to_ns(now_ticks())
}

/// Set the timer to fire after the given number of raw ticks.
pub fn set_timeout(ticks: u64) {
    unsafe {
        asm!("msr cntv_tval_el0, {}", in(reg) ticks);
    }
}

/// Set the timer to fire after the given number of milliseconds.
/// Reads CNTFRQ_EL0 to compute the correct tick count.
pub fn set_timeout_ms(ms: u64) {
    let ticks = (timer_freq() / 1000) * ms;
    set_timeout(ticks);
}

/// Acknowledge the timer interrupt and re-arm with a default value.
/// The scheduler will override this with the correct partition window duration.
pub fn handle_irq() {
    set_timeout_ms(10);
}
