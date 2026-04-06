use crate::config_gen;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SamplingPort {
    pub payload: [u8; 256],
    pub length: u64,
    pub last_written: u64, // Tick count when last written (0 = never written)
}

const EMPTY_PORT: SamplingPort = SamplingPort { payload: [0; 256], length: 0, last_written: 0 };

static mut SAMPLING_PORTS: [SamplingPort; 16] = [EMPTY_PORT; 16];

/// Read the current system tick counter for freshness tracking.
fn current_tick() -> u64 {
    let tick: u64;
    unsafe { core::arch::asm!("mrs {}, cntvct_el0", out(reg) tick); }
    tick
}

/// Write a message to a sampling port. Stores the data and records a timestamp.
pub fn write_port(port_id: u64, data: u64, _length: u64) -> Result<(), ()> {
    if port_id as usize >= config_gen::MAX_SAMPLING_PORTS || port_id > 15 {
        return Err(());
    }
    unsafe {
        core::ptr::write_volatile(
            SAMPLING_PORTS[port_id as usize].payload.as_mut_ptr() as *mut u64,
            data,
        );
        SAMPLING_PORTS[port_id as usize].length = 8;
        SAMPLING_PORTS[port_id as usize].last_written = current_tick();
    }
    Ok(())
}

/// Read a message from a sampling port.
/// Returns (data, length, validity) where validity is 1 if the port has been written to.
pub fn read_port(port_id: u64) -> Result<(u64, u64, u64), ()> {
    if port_id as usize >= config_gen::MAX_SAMPLING_PORTS || port_id > 15 {
        return Err(());
    }
    unsafe {
        let data = core::ptr::read_volatile(
            SAMPLING_PORTS[port_id as usize].payload.as_ptr() as *const u64,
        );
        let length = SAMPLING_PORTS[port_id as usize].length;
        let valid = if SAMPLING_PORTS[port_id as usize].last_written > 0 { 1 } else { 0 };
        Ok((data, length, valid))
    }
}
