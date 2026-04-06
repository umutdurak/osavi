#![allow(non_camel_case_types)]
/// ARINC 653 Semaphore services for intra-partition synchronization.
///
/// Semaphores allow multiple processes within the same partition to
/// coordinate access to shared resources. They are counting semaphores
/// with a configurable maximum value.

pub type SEMAPHORE_ID_TYPE = u64;

#[derive(Copy, Clone)]
pub struct Semaphore {
    pub id: SEMAPHORE_ID_TYPE,
    pub current_value: i64,
    pub max_value: i64,
    pub active: bool,
}

const EMPTY_SEMAPHORE: Semaphore = Semaphore {
    id: 0, current_value: 0, max_value: 0, active: false,
};

/// Global semaphore table. Semaphores are scoped to partitions in a
/// production system, but a flat table is simpler for educational purposes.
pub const MAX_SEMAPHORES: usize = 16;
static mut SEMAPHORES: [Semaphore; MAX_SEMAPHORES] = [EMPTY_SEMAPHORE; MAX_SEMAPHORES];
static mut SEMAPHORE_COUNT: usize = 0;

/// Create a new semaphore with the given initial and maximum values.
/// Returns the semaphore ID.
pub fn create_semaphore(initial_value: i64, max_value: i64) -> Result<SEMAPHORE_ID_TYPE, ()> {
    unsafe {
        if SEMAPHORE_COUNT >= MAX_SEMAPHORES { return Err(()); }
        if initial_value > max_value || initial_value < 0 { return Err(()); }

        let id = SEMAPHORE_COUNT as SEMAPHORE_ID_TYPE;
        SEMAPHORES[SEMAPHORE_COUNT] = Semaphore {
            id,
            current_value: initial_value,
            max_value,
            active: true,
        };
        SEMAPHORE_COUNT += 1;
        Ok(id)
    }
}

/// Wait (P operation): decrement the semaphore.
/// Returns Ok if the semaphore was decremented, Err if it would go below 0.
/// In a full implementation, this would block the calling process.
pub fn wait_semaphore(sem_id: SEMAPHORE_ID_TYPE) -> Result<(), ()> {
    unsafe {
        let idx = sem_id as usize;
        if idx >= MAX_SEMAPHORES || !SEMAPHORES[idx].active { return Err(()); }

        if SEMAPHORES[idx].current_value > 0 {
            SEMAPHORES[idx].current_value -= 1;
            Ok(())
        } else {
            Err(()) // Would block — caller should retry or handle
        }
    }
}

/// Signal (V operation): increment the semaphore.
/// Returns Err if incrementing would exceed the maximum value.
pub fn signal_semaphore(sem_id: SEMAPHORE_ID_TYPE) -> Result<(), ()> {
    unsafe {
        let idx = sem_id as usize;
        if idx >= MAX_SEMAPHORES || !SEMAPHORES[idx].active { return Err(()); }

        if SEMAPHORES[idx].current_value < SEMAPHORES[idx].max_value {
            SEMAPHORES[idx].current_value += 1;
            Ok(())
        } else {
            Err(()) // Already at maximum
        }
    }
}
