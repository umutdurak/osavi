use crate::uart::MiniUart;
use crate::link;
use crate::timer;
use crate::hm::{handle_fault, FaultType};
use crate::ports;
use crate::sched;
use crate::process;
use crate::semaphore;
use core::arch::global_asm;

global_asm!(include_str!("exception.s"));

extern "C" {
    static exception_vector_table: u8;
}

pub fn init() {
    unsafe {
        // Enable FP/SIMD at EL0 and EL1.
        // CPACR_EL1.FPEN [21:20] = 0b11 → no trap.
        // Reset value is 0b00 (trap all), which causes EC=0x07 faults when
        // the Rust optimizer emits NEON instructions inside kernel functions.
        let mut cpacr: u64;
        core::arch::asm!("mrs {}, cpacr_el1", out(reg) cpacr);
        cpacr |= 3 << 20;
        core::arch::asm!("msr cpacr_el1, {}", in(reg) cpacr);
        core::arch::asm!("isb");

        core::arch::asm!("msr vbar_el1, {}", in(reg) &exception_vector_table as *const _ as u64);
        core::arch::asm!("msr daifclr, #2");
    }
}

/// Saved register state during an exception.
/// Layout must match save_all/restore_all macros in exception.s.
#[repr(C)]
pub struct ExceptionContext {
    pub x0: u64, pub x1: u64, pub x2: u64, pub x3: u64,
    pub x4: u64, pub x5: u64, pub x6: u64, pub x7: u64,
    pub x8: u64, pub x9: u64, pub x10: u64, pub x11: u64,
    pub x12: u64, pub x13: u64, pub x14: u64, pub x15: u64,
    pub x16: u64, pub x17: u64, pub x18: u64, pub x19: u64,
    pub x20: u64, pub x21: u64, pub x22: u64, pub x23: u64,
    pub x24: u64, pub x25: u64, pub x26: u64, pub x27: u64,
    pub x28: u64, pub x29: u64, pub lr: u64,  pub elr: u64,
    pub spsr: u64, pub sp_el0: u64,
    /// The vector registers, at offset 272 of the frame. The partition computes
    /// in floating point, so the kernel has to give them back exactly as it found
    /// them, or every APEX call would quietly change the arithmetic of the caller.
    pub q: [u128; 32],
}

/// SVC dispatch table. x0 holds the service number, other registers carry parameters.
///
/// Service Numbers:
///  1  WRITE_SAMPLING_MESSAGE    x1=port_id, x2=msg_addr, x3=length
///  2  READ_SAMPLING_MESSAGE     x1=port_id, x2=msg_addr → x1=length, x5=validity
///  3  GET_PARTITION_STATUS      → x1=partition_id, x2=mode
///  4  SET_PARTITION_MODE        x1=mode
///  5  CREATE_PROCESS            x1=entry_point, x2=priority → x1=process_id
///  6  START (process)           x1=process_id
///  7  GET_MY_ID                 → x1=process_id
///  8  GET_TIME                  → x1=system_ticks
///  9  TIMED_WAIT                x1=duration_ticks
/// 10  DEBUG_PRINT               x1=string_addr, x2=string_len
/// 11  CREATE_SEMAPHORE          x1=initial_value, x2=max_value → x1=sem_id
/// 12  WAIT_SEMAPHORE            x1=sem_id
/// 13  SIGNAL_SEMAPHORE          x1=sem_id
/// 14  REPORT_APPLICATION_MESSAGE x1=error_code
/// 15  LINK_WRITE                x1=address, x2=length (not ARINC 653)
/// 16  LINK_READ                 x1=address, x2=capacity → x1=count (not ARINC 653)
/// Synchronous exception handler. Returns the kernel-side SP of the context to
/// resume: the one that the exception saved, or the one of another partition
/// when the call gave the processor away (TIMED_WAIT).
#[no_mangle]
pub extern "C" fn rust_sync_handler(ctx: *mut ExceptionContext) -> u64 {
    let ctx_ref = unsafe { &mut *ctx };
    let sp = ctx as u64;
    let esr: u64;
    unsafe { core::arch::asm!("mrs {}, esr_el1", out(reg) esr); }

    let ec = esr >> 26;

    // SVC from AArch64 (EC = 0x15)
    if ec == 0x15 {
        let svc_num = ctx_ref.x0;
        let pid = sched::current_partition_id() as usize;

        match svc_num {
            // --- Sampling Ports ---
            1 => {
                // WRITE_SAMPLING_MESSAGE
                let port_id = ctx_ref.x1;
                let msg_addr = ctx_ref.x2;
                let length = ctx_ref.x3;
                let data = unsafe { core::ptr::read_volatile(msg_addr as *const u64) };
                if ports::write_port(port_id, data, length).is_ok() {
                    ctx_ref.x0 = 0; // NO_ERROR
                } else {
                    handle_fault(FaultType::IllegalRequest, pid);
                }
            }
            2 => {
                // READ_SAMPLING_MESSAGE
                let port_id = ctx_ref.x1;
                let msg_addr = ctx_ref.x2;
                match ports::read_port(port_id) {
                    Ok((data, length, valid)) => {
                        if msg_addr != 0 {
                            unsafe { core::ptr::write_volatile(msg_addr as *mut u64, data); }
                        }
                        ctx_ref.x0 = 0;        // NO_ERROR
                        ctx_ref.x1 = length;
                        ctx_ref.x5 = valid;
                    }
                    Err(()) => {
                        handle_fault(FaultType::IllegalRequest, pid);
                    }
                }
            }

            // --- Partition Management ---
            3 => {
                // GET_PARTITION_STATUS
                ctx_ref.x0 = 0; // NO_ERROR
                ctx_ref.x1 = pid as u64;
                ctx_ref.x2 = 1; // Mode: NORMAL (simplified)
            }
            4 => {
                // SET_PARTITION_MODE (x1=mode: 0=IDLE, 1=COLD_START, 2=WARM_START, 3=NORMAL)
                let mode = ctx_ref.x1;
                if mode == 0 {
                    // IDLE → suspend this partition
                    sched::suspend_partition(pid);
                }
                ctx_ref.x0 = 0;
            }

            // --- Process Management ---
            5 => {
                // CREATE_PROCESS: x1=entry_point, x2=priority
                match process::create_process(pid, ctx_ref.x1, ctx_ref.x2) {
                    Ok(proc_id) => {
                        ctx_ref.x0 = 0;
                        ctx_ref.x1 = proc_id;
                    }
                    Err(()) => { ctx_ref.x0 = 3; } // INVALID_PARAM
                }
            }
            6 => {
                // START: x1=process_id
                if process::start_process(pid, ctx_ref.x1).is_ok() {
                    ctx_ref.x0 = 0;
                } else {
                    ctx_ref.x0 = 3;
                }
            }
            7 => {
                // GET_MY_ID
                ctx_ref.x0 = 0;
                ctx_ref.x1 = process::get_my_id(pid);
            }

            // --- Time Management ---
            8 => {
                // GET_TIME → x1 = system time in nanoseconds (SYSTEM_TIME_TYPE)
                ctx_ref.x0 = 0;
                ctx_ref.x1 = timer::now_ns();
            }
            9 => {
                // TIMED_WAIT: x1 = duration in nanoseconds. The process waits,
                // and the processor goes to the next partition that may run;
                // the scheduler keeps this one out until the deadline.
                let until = timer::now_ticks() + timer::ns_to_ticks(ctx_ref.x1);
                ctx_ref.x0 = 0;
                return sched::wait_until_tick(sp, until);
            }

            // --- Debug ---
            10 => {
                // DEBUG_PRINT: x1=string_addr, x2=string_len
                let addr = ctx_ref.x1;
                let len = ctx_ref.x2 as usize;
                for i in 0..len {
                    let ch = unsafe { *((addr + i as u64) as *const u8) };
                    if ch == 0 { break; }
                    if ch == b'\n' { MiniUart::send_char('\r'); }
                    MiniUart::send_char(ch as char);
                }
                ctx_ref.x0 = 0;
            }

            // --- Semaphores ---
            11 => {
                // CREATE_SEMAPHORE: x1=initial_value, x2=max_value
                match semaphore::create_semaphore(ctx_ref.x1 as i64, ctx_ref.x2 as i64) {
                    Ok(sem_id) => {
                        ctx_ref.x0 = 0;
                        ctx_ref.x1 = sem_id;
                    }
                    Err(()) => { ctx_ref.x0 = 3; }
                }
            }
            12 => {
                // WAIT_SEMAPHORE: x1=sem_id
                if semaphore::wait_semaphore(ctx_ref.x1).is_ok() {
                    ctx_ref.x0 = 0;
                } else {
                    ctx_ref.x0 = 2; // NOT_AVAILABLE
                }
            }
            13 => {
                // SIGNAL_SEMAPHORE: x1=sem_id
                if semaphore::signal_semaphore(ctx_ref.x1).is_ok() {
                    ctx_ref.x0 = 0;
                } else {
                    ctx_ref.x0 = 3;
                }
            }

            // --- Health Monitoring ---
            14 => {
                // REPORT_APPLICATION_MESSAGE: x1=error_code
                MiniUart::send_str("[HM] Application error from partition ");
                MiniUart::send_char((b'A' + pid as u8) as char);
                MiniUart::send_str("\n");
                ctx_ref.x0 = 0;
            }

            // --- The link, the console service's sibling (not ARINC 653) ---
            x if x == link::SERVICE_WRITE => {
                // LINK_WRITE: x1=address, x2=length
                let addr = ctx_ref.x1;
                let len = ctx_ref.x2 as usize;
                if addr == 0 || len > link::MAX_TRANSFER {
                    ctx_ref.x0 = 3; // INVALID_PARAM
                } else {
                    let bytes = unsafe { core::slice::from_raw_parts(addr as *const u8, len) };
                    ctx_ref.x0 = link::write(bytes);
                }
            }
            x if x == link::SERVICE_READ => {
                // LINK_READ: x1=address, x2=capacity → x1=count
                let addr = ctx_ref.x1;
                let capacity = ctx_ref.x2 as usize;
                if addr == 0 || capacity > link::MAX_TRANSFER {
                    ctx_ref.x0 = 3; // INVALID_PARAM
                    ctx_ref.x1 = 0;
                } else {
                    let into = unsafe { core::slice::from_raw_parts_mut(addr as *mut u8, capacity) };
                    ctx_ref.x0 = 0;
                    ctx_ref.x1 = link::read(into) as u64;
                }
            }

            _ => {
                handle_fault(FaultType::IllegalRequest, pid);
            }
        }

        // A call that faulted has suspended the caller, and the health monitor has
        // said so. The processor therefore goes to the next partition that may run,
        // exactly as if the partition had asked to wait: a suspended partition that
        // returned to its own context would run the fault handler of the kernel and
        // then continue the test that produced the fault, which is the one thing a
        // suspended partition must never do.
        if !sched::partition_active(pid) {
            return sched::schedule(Some(sp)).unwrap_or(sp);
        }

        // NOTE: Do NOT advance ELR here. On AArch64, an SVC exception sets
        // ELR_EL1 to the address of the instruction *following* the SVC, so
        // ERET already resumes at the correct point. Adding 4 would skip the
        // next instruction and corrupt the partition's control flow.
        return sp;
    }

    // Data Abort (0x24/0x25) or Instruction Abort (0x20/0x21)
    if ec == 0x24 || ec == 0x20 || ec == 0x25 || ec == 0x21 {
        // The access that aborted is the fault of the running partition, and it is
        // contained the same way as an illegal request: the partition is suspended,
        // and the module keeps flying with the partitions that remain.
        let pid = sched::current_partition_id() as usize;
        handle_fault(FaultType::MemoryViolation, pid);
        return match sched::schedule(Some(sp)) {
            Some(next) => next,
            None => loop {
                unsafe { core::arch::asm!("wfe") };
            },
        };
    }

    let far: u64;
    unsafe { core::arch::asm!("mrs {}, far_el1", out(reg) far); }
    MiniUart::send_str("\n!! FATAL SYNC EXCEPTION !!\n");
    MiniUart::send_str("   ESR_EL1 EC=0x");
    let ec_nibble = ((ec >> 2) & 0xF) as u8;
    let ec_nibble2 = (ec & 0xF) as u8;
    MiniUart::send_char(if ec_nibble < 10 { (b'0'+ec_nibble) as char } else { (b'a'+ec_nibble-10) as char });
    MiniUart::send_char(if ec_nibble2 < 10 { (b'0'+ec_nibble2) as char } else { (b'a'+ec_nibble2-10) as char });
    MiniUart::send_str("  FAR=0x");
    for i in (0..16).rev() {
        let nib = ((far >> (i*4)) & 0xF) as u8;
        MiniUart::send_char(if nib < 10 { (b'0'+nib) as char } else { (b'a'+nib-10) as char });
    }
    MiniUart::send_str("\n");
    loop { unsafe { core::arch::asm!("wfe") }; }
}

/// Timer IRQ handler: acknowledge, then hand the processor to the next
/// partition that may run. When every partition waits, the kernel idles here
/// until the next window, because the timer of the waiting partitions is the
/// only thing that can wake the module.
#[no_mangle]
pub extern "C" fn rust_irq_handler(current_sp: u64) -> u64 {
    timer::handle_irq();
    let mut save = Some(current_sp);
    loop {
        process::wake_expired_all();
        if let Some(sp) = sched::schedule(save.take()) {
            return sp;
        }
        // No partition is ready in this window: wait a short window and look again.
        timer::set_timeout_ms(1);
        unsafe { core::arch::asm!("wfi") };
    }
}

#[no_mangle]
pub extern "C" fn rust_default_handler() {
    MiniUart::send_str("\n!! UNHANDLED EXCEPTION !!\n");
    loop { unsafe { core::arch::asm!("wfe") }; }
}
