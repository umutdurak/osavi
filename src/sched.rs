use crate::mmu;
use crate::process;

#[derive(Copy, Clone)]
pub struct Partition {
    pub id: u64,
    pub sp: u64,         // Kernel-side SP (where exception context is saved)
    pub entry_point: u64,
    pub active: bool,
    pub window_ms: u64,  // Time window duration from XML schedule
}

#[derive(Copy, Clone)]
pub struct Scheduler {
    pub partitions: [Partition; 8],
    pub count: usize,
    pub current_idx: usize, // usize::MAX = no partition running yet
}

const EMPTY_PARTITION: Partition = Partition {
    id: 0, sp: 0, entry_point: 0, active: false, window_ms: 10,
};

static mut SCHEDULERS: [Scheduler; 4] = [Scheduler {
    partitions: [EMPTY_PARTITION; 8],
    count: 0,
    current_idx: usize::MAX, // Sentinel: kernel idle, no partition started
}; 4];

fn core_id() -> usize {
    let mut id: u64;
    unsafe { core::arch::asm!("mrs {}, mpidr_el1", out(reg) id) };
    (id & 3) as usize
}

/// Register a partition on a target core. Sets up:
/// - Kernel-side stack for exception context save/restore (in kernel memory)
/// - EL0 stack pointer in partition's own isolated memory region
/// - Per-partition MMU page tables for spatial isolation
/// - The main process of the partition, which `TIMED_WAIT` can block
pub fn add_partition(target_core: u64, id: u64, entry_func: extern "C" fn(), window_ms: u64) {
    unsafe {
        let core = target_core as usize;
        let p_count = SCHEDULERS[core].count;

        // Kernel-side stack: each partition gets 4KB within the core's kernel stack region.
        // Core N's stack base is 0x80000 - N*0x10000. Partitions are offset below that.
        let kernel_sp = 0x80000 - (core as u64 * 0x10000) - 0x1000 - (p_count as u64 * 0x1000);
        // The frame of the first entry: the whole saved context, general and
        // vector registers, 16-byte aligned because the frame holds q0-q31.
        let frame = core::mem::size_of::<crate::exception::ExceptionContext>() as u64;
        let sp = (kernel_sp - frame) & !0xF;

        // EL0 stack: top of partition's own 2MB memory region.
        // Partition 0 → 0x200000..0x3FFFFF, stack grows down from 0x400000
        // Partition 1 → 0x400000..0x5FFFFF, stack grows down from 0x600000
        let el0_sp = mmu::PARTITION_BASE + ((id + 1) * mmu::PARTITION_SIZE);

        // Build per-partition page tables (spatial isolation)
        mmu::init_partition_tables(id as usize);

        // Write the initial exception context (fake frame for first entry via ERET).
        // The frame starts zeroed: a partition begins with no value in any
        // register, and a zero is the one value that cannot be mistaken for a
        // number that a student left there.
        let ctx = sp as *mut crate::exception::ExceptionContext;
        core::ptr::write_bytes(ctx, 0, 1);
        (*ctx).elr = entry_func as *const () as u64;  // Entry point
        (*ctx).spsr = 0;                                // EL0t (unprivileged)
        (*ctx).sp_el0 = el0_sp;                         // Partition's own stack

        // The entry point is the main process of the partition. Without it,
        // TIMED_WAIT would have no process to put to sleep.
        process::register_main(id as usize, entry_func as *const () as u64);

        SCHEDULERS[core].partitions[p_count] = Partition {
            id,
            sp,
            entry_point: entry_func as *const () as u64,
            active: true,
            window_ms,
        };
        SCHEDULERS[core].count += 1;
    }
}

/// Select the next partition that may run and perform the context switch.
///
/// Called from the timer IRQ handler and from the TIMED_WAIT system call.
/// `save` is the kernel-side SP of the context to keep for the current
/// partition, or `None` when the caller has no context to save (the kernel was
/// idle). Returns the SP of the next context, or `None` when no partition is
/// ready in this window and the caller has to wait.
///
/// Enforces both spatial isolation (MMU switch) and temporal isolation
/// (arms the timer for the next partition's configured window duration).
pub fn schedule(save: Option<u64>) -> Option<u64> {
    let core = core_id();
    unsafe {
        let count = SCHEDULERS[core].count;
        if count == 0 {
            return None;
        }

        let current = SCHEDULERS[core].current_idx;

        // Save the current partition's kernel SP (skip on the first call from idle)
        if let (Some(sp), true) = (save, current < count) {
            SCHEDULERS[core].partitions[current].sp = sp;
        }

        // Find the next partition that is active and whose main process may run
        let start = if current < count { (current + 1) % count } else { 0 };
        let mut next = start;
        loop {
            let partition = SCHEDULERS[core].partitions[next];
            if partition.active && process::ready(partition.id as usize) {
                break;
            }
            next = (next + 1) % count;
            if next == start {
                return None; // Every partition waits: the caller idles
            }
        }

        SCHEDULERS[core].current_idx = next;

        // Spatial isolation: switch to partition's page tables
        let pid = SCHEDULERS[core].partitions[next].id as usize;
        mmu::switch_to_partition(pid);

        // Temporal isolation: arm timer for this partition's window duration
        let window = SCHEDULERS[core].partitions[next].window_ms;
        crate::timer::set_timeout_ms(window);

        Some(SCHEDULERS[core].partitions[next].sp)
    }
}

/// Make the running partition's main process wait for `until_tick`, and give
/// the context of the next partition to run, or the current one when no other
/// partition is ready.
pub fn wait_until_tick(current_sp: u64, until_tick: u64) -> u64 {
    let core = core_id();
    unsafe {
        let current = SCHEDULERS[core].current_idx;
        if current < SCHEDULERS[core].count {
            let pid = SCHEDULERS[core].partitions[current].id as usize;
            process::timed_wait(pid, until_tick);
        }
    }
    schedule(Some(current_sp)).unwrap_or(current_sp)
}

/// Get the ID of the partition currently running on this core.
pub fn current_partition_id() -> u64 {
    let core = core_id();
    unsafe {
        let idx = SCHEDULERS[core].current_idx;
        if idx >= SCHEDULERS[core].count {
            return 99; // No partition running (kernel idle)
        }
        SCHEDULERS[core].partitions[idx].id
    }
}

/// Suspend a partition: mark it inactive so the scheduler skips it.
/// The health monitor calls this when a partition faults.
/// Whether a partition is still allowed to run on this core.
pub fn partition_active(partition_id: usize) -> bool {
    let core = core_id();
    unsafe {
        for i in 0..SCHEDULERS[core].count {
            if SCHEDULERS[core].partitions[i].id as usize == partition_id {
                return SCHEDULERS[core].partitions[i].active;
            }
        }
    }
    false
}

pub fn suspend_partition(partition_id: usize) {
    let core = core_id();
    unsafe {
        for i in 0..SCHEDULERS[core].count {
            if SCHEDULERS[core].partitions[i].id as usize == partition_id {
                SCHEDULERS[core].partitions[i].active = false;
            }
        }
    }
}
