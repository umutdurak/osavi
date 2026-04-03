use crate::uart::MiniUart;
use crate::timer;
use core::arch::global_asm;

global_asm!(include_str!("exception.s"));

extern "C" {
    static exception_vector_table: u8;
}

pub fn init() {
    unsafe {
        // Map the Vector Base Address Register (EL1) to our table
        core::arch::asm!("msr vbar_el1, {}", in(reg) &exception_vector_table as *const _ as u64);
        
        // Enable IRQs by clearing the 'I' bit in DAIF
        core::arch::asm!("msr daifclr, #2");
    }
}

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
    pub spsr: u64, pub _pad: u64,
}

#[no_mangle]
pub extern "C" fn rust_sync_handler(ctx: *mut ExceptionContext) {
    let ctx_ref = unsafe { &mut *ctx };
    let mut esr: u64;
    let mut elr: u64;
    unsafe {
        core::arch::asm!("mrs {}, esr_el1", out(reg) esr);
        core::arch::asm!("mrs {}, elr_el1", out(reg) elr);
    }
    
    // Decrypt the Exception Class (EC) which lies at bits [31:26]
    let ec = esr >> 26;

    // 0x15 defines an SVC (Supervisor Call) generated strictly in AArch64 execution state
    if ec == 0x15 {
        // We've been hit with an APEX Hypercall from user-space!
        // The x0 register securely ferries the partition's Syscall ID
        let syscall_num = ctx_ref.x0;
        
        if syscall_num == 1 {
            MiniUart::send_str("[KERNEL SVC] Partition invoked internal GET_TIME hypercall.\n");
            // Mutate the user stack to safely return virtual time inside User reg `x0`
            ctx_ref.x0 = 42; 
        } else if syscall_num == 2 {
            MiniUart::send_str("[KERNEL SVC] Partition passed an A653 inter-partition hypermessage!\n");
        }

        // Extremely critical: advance the Exception Link Register past the 4-byte `SVC` opcode!
        // Without this jump, the CPU eret returns *back* into the SAME instruction infinitely.
        ctx_ref.elr += 4;
        return;
    }

    MiniUart::send_str("\n!! FATAL MEMORY/SYNC EXCEPTION INTERCEPTED !!\n");
    // Halt logic
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}

#[no_mangle]
pub extern "C" fn rust_irq_handler(current_sp: u64) -> u64 {
    // Ack the timer and re-arm it
    timer::handle_irq();

    // Consult the scheduler for the next context frame
    crate::sched::schedule(current_sp)
}

#[no_mangle]
pub extern "C" fn rust_default_handler() {
    MiniUart::send_str("\n!! UNHANDLED EXCEPTION !!\n");
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}
