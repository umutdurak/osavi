#![allow(non_camel_case_types)]
/// ARINC 653 Process Management within a partition.
///
/// Each partition can create multiple processes (threads of execution).
/// Processes are scheduled by priority within their partition's time window.
/// Only one process runs at a time within a partition.

pub type PROCESS_ID_TYPE = u64;

#[derive(Copy, Clone, PartialEq)]
pub enum ProcessState {
    Dormant,  // Created but not started
    Ready,    // Eligible to run
    Running,  // Currently executing
    Waiting,  // Blocked (e.g., TIMED_WAIT)
}

#[derive(Copy, Clone)]
pub struct Process {
    pub id: PROCESS_ID_TYPE,
    pub priority: u64,
    pub state: ProcessState,
    pub entry_point: u64,
    pub wait_until: u64, // Tick count when TIMED_WAIT expires (0 = not waiting)
}

const EMPTY_PROCESS: Process = Process {
    id: 0, priority: 0, state: ProcessState::Dormant, entry_point: 0, wait_until: 0,
};

/// Per-partition process table. Index by partition_id.
/// Each partition supports up to 4 processes.
pub const MAX_PROCESSES_PER_PARTITION: usize = 4;
const MAX_PARTITIONS: usize = 8;

static mut PROCESS_TABLES: [[Process; MAX_PROCESSES_PER_PARTITION]; MAX_PARTITIONS] =
    [[EMPTY_PROCESS; MAX_PROCESSES_PER_PARTITION]; MAX_PARTITIONS];
static mut PROCESS_COUNTS: [usize; MAX_PARTITIONS] = [0; MAX_PARTITIONS];
static mut CURRENT_PROCESS: [usize; MAX_PARTITIONS] = [0; MAX_PARTITIONS];

/// Create a process within a partition. Returns the process ID.
/// The process starts in DORMANT state — call start() to activate it.
pub fn create_process(partition_id: usize, entry_point: u64, priority: u64) -> Result<PROCESS_ID_TYPE, ()> {
    unsafe {
        if partition_id >= MAX_PARTITIONS { return Err(()); }
        let count = PROCESS_COUNTS[partition_id];
        if count >= MAX_PROCESSES_PER_PARTITION { return Err(()); }

        let pid = (partition_id * MAX_PROCESSES_PER_PARTITION + count) as u64;
        PROCESS_TABLES[partition_id][count] = Process {
            id: pid,
            priority,
            state: ProcessState::Dormant,
            entry_point,
            wait_until: 0,
        };
        PROCESS_COUNTS[partition_id] = count + 1;
        Ok(pid)
    }
}

/// Start a dormant process, making it eligible for scheduling.
pub fn start_process(partition_id: usize, process_id: PROCESS_ID_TYPE) -> Result<(), ()> {
    unsafe {
        if partition_id >= MAX_PARTITIONS { return Err(()); }
        for i in 0..PROCESS_COUNTS[partition_id] {
            if PROCESS_TABLES[partition_id][i].id == process_id
                && PROCESS_TABLES[partition_id][i].state == ProcessState::Dormant
            {
                PROCESS_TABLES[partition_id][i].state = ProcessState::Ready;
                return Ok(());
            }
        }
        Err(())
    }
}

/// Get the ID of the currently running process in a partition.
pub fn get_my_id(partition_id: usize) -> PROCESS_ID_TYPE {
    unsafe {
        if partition_id >= MAX_PARTITIONS { return 0; }
        let idx = CURRENT_PROCESS[partition_id];
        if idx < PROCESS_COUNTS[partition_id] {
            PROCESS_TABLES[partition_id][idx].id
        } else {
            0
        }
    }
}

/// Put the current process into WAITING state until the specified tick.
pub fn timed_wait(partition_id: usize, until_tick: u64) {
    unsafe {
        if partition_id >= MAX_PARTITIONS { return; }
        let idx = CURRENT_PROCESS[partition_id];
        if idx < PROCESS_COUNTS[partition_id] {
            PROCESS_TABLES[partition_id][idx].state = ProcessState::Waiting;
            PROCESS_TABLES[partition_id][idx].wait_until = until_tick;
        }
    }
}

/// Check waiting processes and wake any whose wait has expired.
/// Called by the scheduler on each timer tick.
pub fn wake_expired(partition_id: usize) {
    let now: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) now); }

    unsafe {
        if partition_id >= MAX_PARTITIONS { return; }
        for i in 0..PROCESS_COUNTS[partition_id] {
            if PROCESS_TABLES[partition_id][i].state == ProcessState::Waiting
                && PROCESS_TABLES[partition_id][i].wait_until > 0
                && now >= PROCESS_TABLES[partition_id][i].wait_until
            {
                PROCESS_TABLES[partition_id][i].state = ProcessState::Ready;
                PROCESS_TABLES[partition_id][i].wait_until = 0;
            }
        }
    }
}
