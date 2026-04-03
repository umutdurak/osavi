#[derive(Copy, Clone)]
pub struct Partition {
    pub id: u64,
    pub sp: u64,
    pub entry_point: u64,
}

#[derive(Copy, Clone)]
pub struct Scheduler {
    pub partitions: [Partition; 8],
    pub count: usize,
    pub current_idx: usize,
}

static mut SCHEDULERS: [Scheduler; 4] = [Scheduler {
    partitions: [Partition { id: 0, sp: 0, entry_point: 0 }; 8],
    count: 0,
    current_idx: 0,
}; 4];

fn core_id() -> usize {
    let mut id: u64;
    unsafe { core::arch::asm!("mrs {}, mpidr_el1", out(reg) id) };
    (id & 3) as usize
}

pub fn add_partition(target_core: u64, id: u64, entry_func: extern "C" fn()) {
    unsafe {
        let core = target_core as usize;
        let p_count = SCHEDULERS[core].count;
        
        let initial_sp = 0x80000 - (core as u64 * 0x10000) - 0x1000 - (p_count as u64 * 0x1000);
        let mut sp = initial_sp;
        sp -= 272; // ExceptionContext
        
        let ctx = sp as *mut crate::exception::ExceptionContext;
        (*ctx).elr = entry_func as *const () as u64;
        (*ctx).spsr = 0; // EL0 execution limit bounds natively
        
        SCHEDULERS[core].partitions[p_count] = Partition {
            id,
            sp,
            entry_point: entry_func as *const () as u64,
        };
        SCHEDULERS[core].count += 1;
    }
}

pub fn schedule(current_sp: u64) -> u64 {
    let core = core_id();
    unsafe {
        if SCHEDULERS[core].count == 0 {
            return current_sp;
        }
        let current = SCHEDULERS[core].current_idx;
        SCHEDULERS[core].partitions[current].sp = current_sp;
        
        let next = (current + 1) % SCHEDULERS[core].count;
        SCHEDULERS[core].current_idx = next;
        
        SCHEDULERS[core].partitions[next].sp
    }
}

pub fn current_partition_id() -> u64 {
    let core = core_id();
    unsafe {
        if SCHEDULERS[core].count == 0 {
            return 99; // Kernel Null-Cycle limit
        }
        SCHEDULERS[core].partitions[SCHEDULERS[core].current_idx].id
    }
}

pub fn suspend_partition(partition_id: usize) {
    let core = core_id();
    unsafe {
        for i in 0..SCHEDULERS[core].count {
            if SCHEDULERS[core].partitions[i].id as usize == partition_id {
                // Cast partition into endless null cycle
                SCHEDULERS[core].partitions[i].id = 999;
            }
        }
    }
}
