// Strict Kernel-space encapsulation for cross-partition communication

pub struct SamplingPort {
    pub active: bool,
    pub payload: [u8; 16],
}

impl SamplingPort {
    const fn new() -> Self {
        Self {
            active: false,
            payload: [0; 16],
        }
    }
}

// We rely on static memory encapsulated deeply in the BSS so partitions (EL0)
// cannot access it directly, avoiding catastrophic spatial contamination.
// Partitions MUST use SVC hypercalls.
static mut SHARED_PORT: SamplingPort = SamplingPort::new();

pub fn write_port(data: u64) {
    unsafe {
        // Ferries a 64-bit integer straight into the payload channel
        core::ptr::write_volatile(SHARED_PORT.payload.as_mut_ptr() as *mut u64, data);
        SHARED_PORT.active = true;
    }
}

pub fn read_port() -> u64 {
    unsafe {
        if SHARED_PORT.active {
            core::ptr::read_volatile(SHARED_PORT.payload.as_ptr() as *const u64)
        } else {
            0 // Empty state
        }
    }
}
