#![allow(non_camel_case_types)]
/// ARINC 653 Process Management within a partition.
///
/// Each partition can create multiple processes (threads of execution).
/// Processes are scheduled by priority within their partition's time window.
/// Only one process runs at a time within a partition.
///
/// Every partition has a **main process**: the entry point of the partition,
/// registered by the scheduler when the partition is added. A partition that
/// creates no other process runs its main process for the whole window, and a
/// waiting process is skipped by the scheduler until its deadline (TIMED_WAIT).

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

/// Read the generic timer counter, in ticks (EL1).
fn now_ticks() -> u64 {
    let now: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) now); }
    now
}

/// The id of the main process of a partition: the first process of its table.
pub fn main_id(partition_id: usize) -> PROCESS_ID_TYPE {
    (partition_id * MAX_PROCESSES_PER_PARTITION) as u64
}

/// Register the main process of a partition. The scheduler calls this when it
/// adds a partition, so that the entry point is a process with a state, and
/// `TIMED_WAIT` has a process to block.
pub fn register_main(partition_id: usize, entry_point: u64) -> PROCESS_ID_TYPE {
    unsafe {
        if partition_id >= MAX_PARTITIONS || PROCESS_COUNTS[partition_id] != 0 {
            return main_id(partition_id);
        }
        let pid = main_id(partition_id);
        PROCESS_TABLES[partition_id][0] = Process {
            id: pid,
            priority: 0,
            state: ProcessState::Ready,
            entry_point,
            wait_until: 0,
        };
        PROCESS_COUNTS[partition_id] = 1;
        CURRENT_PROCESS[partition_id] = 0;
        pid
    }
}

/// Create a process within a partition. Returns the process ID.
/// The process starts in DORMANT state — call `start_process` to activate it.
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

/// Whether the main process of a partition may run in this window.
///
/// A process that is waiting stays out of the schedule until its deadline. The
/// check clears the wait when the deadline passed, so a partition resumes in
/// the first window after its `TIMED_WAIT` expired.
pub fn ready(partition_id: usize) -> bool {
    unsafe {
        if partition_id >= MAX_PARTITIONS { return false; }
        let idx = CURRENT_PROCESS[partition_id];
        if idx >= PROCESS_COUNTS[partition_id] {
            // No process registered: the partition is not ours to hold back.
            return true;
        }
        let process = &mut PROCESS_TABLES[partition_id][idx];
        if process.state != ProcessState::Waiting || process.wait_until == 0 {
            return true;
        }
        if now_ticks() >= process.wait_until {
            process.state = ProcessState::Ready;
            process.wait_until = 0;
            return true;
        }
        false
    }
}

/// The state of the main process of a partition, for the scheduler's log.
pub fn state(partition_id: usize) -> ProcessState {
    unsafe {
        if partition_id >= MAX_PARTITIONS { return ProcessState::Dormant; }
        let idx = CURRENT_PROCESS[partition_id];
        if idx < PROCESS_COUNTS[partition_id] {
            PROCESS_TABLES[partition_id][idx].state
        } else {
            ProcessState::Dormant
        }
    }
}

/// Check waiting processes and wake any whose wait has expired.
/// Called by the scheduler on each timer tick.
pub fn wake_expired(partition_id: usize) {
    let now = now_ticks();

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

/// Wake the expired processes of every partition.
pub fn wake_expired_all() {
    for partition in 0..MAX_PARTITIONS {
        wake_expired(partition);
    }
}
