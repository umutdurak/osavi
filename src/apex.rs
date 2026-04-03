#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(dead_code)]

// APEX DO-178C Variable Bounds
pub type SYSTEM_TIME_TYPE = u64;
pub type MESSAGE_ADDR_TYPE = u64;
pub type MESSAGE_SIZE_TYPE = u64;
pub type SAMPLING_PORT_ID_TYPE = u64;

#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub enum RETURN_CODE_TYPE {
    NO_ERROR = 0,
    NO_ACTION = 1,
    NOT_AVAILABLE = 2,
    INVALID_PARAM = 3,
    INVALID_CONFIG = 4,
    INVALID_MODE = 5,
    TIMED_OUT = 6,
}

/// Natively abstracts Memory Tunnels routing standard Application Logic explicitly down into Assembly Exceptions safely.
#[no_mangle]
pub extern "C" fn WRITE_SAMPLING_MESSAGE(
    SAMPLING_PORT_ID: SAMPLING_PORT_ID_TYPE,
    MESSAGE_ADDR: MESSAGE_ADDR_TYPE,
    LENGTH: MESSAGE_SIZE_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let target_svc: u64 = 1;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") target_svc => err_code,
            in("x1") SAMPLING_PORT_ID,
            in("x2") MESSAGE_ADDR,
            in("x3") LENGTH,
        );
    }
    *RETURN_CODE = if err_code == 0 { RETURN_CODE_TYPE::NO_ERROR } else { RETURN_CODE_TYPE::INVALID_PARAM };
}

#[no_mangle]
pub extern "C" fn READ_SAMPLING_MESSAGE(
    SAMPLING_PORT_ID: SAMPLING_PORT_ID_TYPE,
    MESSAGE_ADDR: MESSAGE_ADDR_TYPE,
    LENGTH: &mut MESSAGE_SIZE_TYPE,
    VALIDITY: &mut u64,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let mut out_len: u64;
    let target_svc: u64 = 2;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") target_svc => err_code,
            inlateout("x1") SAMPLING_PORT_ID => out_len,
            in("x2") MESSAGE_ADDR,
        );
    }
    *LENGTH = out_len;
    *VALIDITY = 1;
    *RETURN_CODE = if err_code == 0 { RETURN_CODE_TYPE::NO_ERROR } else { RETURN_CODE_TYPE::NO_ACTION };
}
