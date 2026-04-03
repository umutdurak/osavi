use crate::exception::ExceptionContext;
use crate::uart::MiniUart;

const STACK_SIZE: usize = 4096;

#[repr(C, align(16))]
pub struct PartitionContext {
    stack: [u8; STACK_SIZE],
    pub saved_sp: u64,
    pub active: bool,
}

impl PartitionContext {
    pub const fn new() -> Self {
        Self {
            stack: [0; STACK_SIZE],
            saved_sp: 0,
            active: false,
        }
    }

    pub fn init(&mut self, entry_point: u64) {
        let sp_top = self.stack.as_ptr() as u64 + STACK_SIZE as u64;
        let sp_ctx = sp_top - core::mem::size_of::<ExceptionContext>() as u64;
        
        let ctx = unsafe { &mut *(sp_ctx as *mut ExceptionContext) };
        
        // Zero out the registers to avoid leaks
        unsafe { core::ptr::write_bytes(ctx as *mut ExceptionContext, 0, 1) };
        
        ctx.elr = entry_point;
        
        // CPU in Unprivileged User Mode (EL0t) immediately following eret!
        // Unmasked interrupts (DAIF logic natively clears) allowing Core Timer ticks.
        ctx.spsr = 0x00;
        
        self.saved_sp = sp_ctx;
        self.active = true;
    }
}

// Simple round-robin of 2 static partitions for now
static mut PARTITIONS: [PartitionContext; 2] = [PartitionContext::new(), PartitionContext::new()];
static mut CURRENT_PARTITION: usize = 0;
// We also need a place to stash the kernel/main thread stack if we switch
static mut MAIN_STACK: u64 = 0;
static mut SCHEDULER_STARTED: bool = false;

pub fn add_partition(index: usize, entry_point: extern "C" fn()) {
    unsafe {
        PARTITIONS[index].init(entry_point as u64);
    }
}

pub fn suspend_partition(index: usize) {
    unsafe {
        PARTITIONS[index].active = false;
    }
}

pub fn current_partition_id() -> usize {
    unsafe { CURRENT_PARTITION }
}

pub fn schedule(current_sp: u64) -> u64 {
    unsafe {
        if !SCHEDULER_STARTED {
            // First tick: save main thread, switch to partition 0
            MAIN_STACK = current_sp;
            SCHEDULER_STARTED = true;
            CURRENT_PARTITION = 0;
            return PARTITIONS[0].saved_sp;
        }

        // Save current SP into current partition
        PARTITIONS[CURRENT_PARTITION].saved_sp = current_sp;

        // Switch to next context
        CURRENT_PARTITION = (CURRENT_PARTITION + 1) % 2;

        if !PARTITIONS[CURRENT_PARTITION].active {
            // Skip inactive ones (for now fall back to kernel)
            return MAIN_STACK;
        }

        // Return new SP
        PARTITIONS[CURRENT_PARTITION].saved_sp
    }
}
