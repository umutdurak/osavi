use crate::config_gen;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SamplingPort {
    pub payload: [u8; 256],
    pub length: u64,
}

const EMPTY_PORT: SamplingPort = SamplingPort { payload: [0; 256], length: 0 };

// ARINC 653 bounds restrict run-time array sizing dynamically. Limits are explicitly allocated.
static mut SAMPLING_PORTS: [SamplingPort; 16] = [EMPTY_PORT; 16];

pub fn write_port(port_id: u64, data: u64) -> Result<(), ()> {
    // Structural bounds cleanly trap implicitly mapping to HM arrays naturally.
    if port_id as usize >= config_gen::MAX_SAMPLING_PORTS || port_id > 15 {
        return Err(());
    }
    unsafe {
        core::ptr::write_volatile(SAMPLING_PORTS[port_id as usize].payload.as_mut_ptr() as *mut u64, data);
        SAMPLING_PORTS[port_id as usize].length = 8;
    }
    Ok(())
}

pub fn read_port(port_id: u64) -> Result<u64, ()> {
    if port_id as usize >= config_gen::MAX_SAMPLING_PORTS || port_id > 15 {
        return Err(());
    }
    unsafe {
        Ok(core::ptr::read_volatile(SAMPLING_PORTS[port_id as usize].payload.as_ptr() as *const u64))
    }
}
