#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(dead_code)]

// ARINC 653 Part 4 type definitions
pub type SYSTEM_TIME_TYPE = u64;
pub type MESSAGE_ADDR_TYPE = u64;
pub type MESSAGE_SIZE_TYPE = u64;
pub type SAMPLING_PORT_ID_TYPE = u64;
pub type PROCESS_ID_TYPE = u64;
pub type SEMAPHORE_ID_TYPE = u64;

#[repr(C)]
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum RETURN_CODE_TYPE {
    NO_ERROR = 0,
    NO_ACTION = 1,
    NOT_AVAILABLE = 2,
    INVALID_PARAM = 3,
    INVALID_CONFIG = 4,
    INVALID_MODE = 5,
    TIMED_OUT = 6,
}

#[repr(C)]
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
pub enum OPERATING_MODE_TYPE {
    IDLE = 0,
    COLD_START = 1,
    WARM_START = 2,
    NORMAL = 3,
}

// ---- Sampling Ports (SVC 1, 2) ----

#[no_mangle]
pub extern "C" fn WRITE_SAMPLING_MESSAGE(
    SAMPLING_PORT_ID: SAMPLING_PORT_ID_TYPE,
    MESSAGE_ADDR: MESSAGE_ADDR_TYPE,
    LENGTH: MESSAGE_SIZE_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 1u64 => err_code,
            in("x1") SAMPLING_PORT_ID,
            in("x2") MESSAGE_ADDR,
            in("x3") LENGTH,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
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
    let mut out_valid: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 2u64 => err_code,
            inlateout("x1") SAMPLING_PORT_ID => out_len,
            in("x2") MESSAGE_ADDR,
            lateout("x5") out_valid,
        );
    }
    *LENGTH = out_len;
    *VALIDITY = out_valid;
    *RETURN_CODE = return_code_from(err_code);
}

// ---- Partition Management (SVC 3, 4) ----

#[no_mangle]
pub extern "C" fn GET_PARTITION_STATUS(
    PARTITION_ID: &mut u64,
    OPERATING_MODE: &mut OPERATING_MODE_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let mut pid: u64;
    let mut mode: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 3u64 => err_code,
            lateout("x1") pid,
            lateout("x2") mode,
        );
    }
    *PARTITION_ID = pid;
    *OPERATING_MODE = match mode {
        0 => OPERATING_MODE_TYPE::IDLE,
        1 => OPERATING_MODE_TYPE::COLD_START,
        2 => OPERATING_MODE_TYPE::WARM_START,
        _ => OPERATING_MODE_TYPE::NORMAL,
    };
    *RETURN_CODE = return_code_from(err_code);
}

#[no_mangle]
pub extern "C" fn SET_PARTITION_MODE(
    OPERATING_MODE: OPERATING_MODE_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 4u64 => err_code,
            in("x1") OPERATING_MODE as u64,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
}

// ---- Process Management (SVC 5, 6, 7) ----

#[no_mangle]
pub extern "C" fn CREATE_PROCESS(
    ENTRY_POINT: u64,
    PRIORITY: u64,
    PROCESS_ID: &mut PROCESS_ID_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let mut pid: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 5u64 => err_code,
            inlateout("x1") ENTRY_POINT => pid,
            in("x2") PRIORITY,
        );
    }
    *PROCESS_ID = pid;
    *RETURN_CODE = return_code_from(err_code);
}

#[no_mangle]
pub extern "C" fn START(
    PROCESS_ID: PROCESS_ID_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 6u64 => err_code,
            in("x1") PROCESS_ID,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
}

#[no_mangle]
pub extern "C" fn GET_MY_ID(
    PROCESS_ID: &mut PROCESS_ID_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let mut pid: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 7u64 => err_code,
            lateout("x1") pid,
        );
    }
    *PROCESS_ID = pid;
    *RETURN_CODE = return_code_from(err_code);
}

// ---- Time Management (SVC 8, 9) ----

#[no_mangle]
pub extern "C" fn GET_TIME(
    SYSTEM_TIME: &mut SYSTEM_TIME_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let mut tick: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 8u64 => err_code,
            lateout("x1") tick,
        );
    }
    *SYSTEM_TIME = tick;
    *RETURN_CODE = return_code_from(err_code);
}

#[no_mangle]
pub extern "C" fn TIMED_WAIT(
    DELAY_TIME: SYSTEM_TIME_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 9u64 => err_code,
            in("x1") DELAY_TIME,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
}

// ---- Semaphores (SVC 11, 12, 13) ----

#[no_mangle]
pub extern "C" fn CREATE_SEMAPHORE(
    CURRENT_VALUE: u64,
    MAXIMUM_VALUE: u64,
    SEMAPHORE_ID: &mut SEMAPHORE_ID_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    let mut sid: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 11u64 => err_code,
            inlateout("x1") CURRENT_VALUE => sid,
            in("x2") MAXIMUM_VALUE,
        );
    }
    *SEMAPHORE_ID = sid;
    *RETURN_CODE = return_code_from(err_code);
}

#[no_mangle]
pub extern "C" fn WAIT_SEMAPHORE(
    SEMAPHORE_ID: SEMAPHORE_ID_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 12u64 => err_code,
            in("x1") SEMAPHORE_ID,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
}

#[no_mangle]
pub extern "C" fn SIGNAL_SEMAPHORE(
    SEMAPHORE_ID: SEMAPHORE_ID_TYPE,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 13u64 => err_code,
            in("x1") SEMAPHORE_ID,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
}

// ---- Health Monitoring (SVC 14) ----

#[no_mangle]
pub extern "C" fn REPORT_APPLICATION_MESSAGE(
    MESSAGE_IDENTIFIER: u64,
    RETURN_CODE: &mut RETURN_CODE_TYPE,
) {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 14u64 => err_code,
            in("x1") MESSAGE_IDENTIFIER,
        );
    }
    *RETURN_CODE = return_code_from(err_code);
}

// ---- Convenience wrappers over the raw services ----

/// The system time, in nanoseconds (GET_TIME).
pub fn now() -> u64 {
    let mut time: SYSTEM_TIME_TYPE = 0;
    let mut rc = RETURN_CODE_TYPE::NO_ERROR;
    GET_TIME(&mut time, &mut rc);
    time
}

/// Blocks the calling process for `duration_ns` (TIMED_WAIT). The processor
/// goes to the next partition that may run, and this one comes back in its
/// first window after the deadline.
pub fn timed_wait(duration_ns: u64) {
    let mut rc = RETURN_CODE_TYPE::NO_ERROR;
    TIMED_WAIT(duration_ns, &mut rc);
}

/// Blocks until an absolute time on the same clock, and does nothing when the
/// time already passed.
pub fn timed_wait_until(deadline_ns: u64) {
    let current = now();
    if deadline_ns > current {
        timed_wait(deadline_ns - current);
    }
}

// ---- Debug (SVC 10, not part of ARINC 653) ----

// ---- The link (SVC 15, 16, not part of ARINC 653) ----

/// Writes a byte string to the wire that the kernel owns (the mini UART of the
/// board). One call moves at most [`crate::link::MAX_TRANSFER`] bytes.
pub fn link_write(bytes: &[u8]) -> RETURN_CODE_TYPE {
    let err_code: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 15u64 => err_code,
            in("x1") bytes.as_ptr() as u64,
            in("x2") bytes.len() as u64,
        );
    }
    return_code_from(err_code)
}

/// Takes the bytes that arrived on the wire into `into`, and gives how many.
/// It never waits: a call that finds the receiver empty gives zero.
pub fn link_read(into: &mut [u8]) -> (usize, RETURN_CODE_TYPE) {
    let err_code: u64;
    let count: u64;
    unsafe {
        core::arch::asm!(
            "svc #0",
            inlateout("x0") 16u64 => err_code,
            inlateout("x1") into.as_mut_ptr() as u64 => count,
            in("x2") into.len() as u64,
        );
    }
    (count as usize, return_code_from(err_code))
}

pub fn DEBUG_PRINT(msg: &str) {
    unsafe {
        core::arch::asm!(
            "svc #0",
            in("x0") 10u64,
            in("x1") msg.as_ptr() as u64,
            in("x2") msg.len() as u64,
        );
    }
}

/// C-callable entry point for DEBUG_PRINT (null-terminated string).
#[no_mangle]
pub extern "C" fn DEBUG_PRINT_C(msg: *const u8) {
    if msg.is_null() { return; }
    let mut len = 0usize;
    unsafe { while *msg.add(len) != 0 { len += 1; } }
    let s = unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(msg, len)) };
    DEBUG_PRINT(s);
}

/// Print a u64 value as decimal digits via DEBUG_PRINT SVC.
pub fn debug_print_u64(mut n: u64) {
    if n == 0 {
        DEBUG_PRINT("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut pos = 20usize;
    while n > 0 {
        pos -= 1;
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    let s = unsafe { core::str::from_utf8_unchecked(&buf[pos..]) };
    DEBUG_PRINT(s);
}

/// Print an f32 with a fixed number of decimals via DEBUG_PRINT. The value is
/// truncated toward zero, which is what a console of a demonstration wants.
pub fn debug_print_f32(value: f32, decimals: u32) {
    if value.is_nan() {
        DEBUG_PRINT("nan");
        return;
    }
    let scale: i64 = match decimals {
        0 => 1,
        1 => 10,
        2 => 100,
        _ => 1000,
    };
    let scaled = (value * scale as f32) as i64;
    if scaled < 0 {
        DEBUG_PRINT("-");
    }
    let magnitude = if scaled < 0 { -scaled } else { scaled } as u64;
    debug_print_u64(magnitude / scale as u64);
    if decimals > 0 {
        DEBUG_PRINT(".");
        let fraction = magnitude % scale as u64;
        let mut divisor = scale as u64 / 10;
        while divisor > 0 {
            debug_print_u64(fraction / divisor % 10);
            divisor /= 10;
        }
    }
}

// ---- Helpers ----

fn return_code_from(code: u64) -> RETURN_CODE_TYPE {
    match code {
        0 => RETURN_CODE_TYPE::NO_ERROR,
        1 => RETURN_CODE_TYPE::NO_ACTION,
        2 => RETURN_CODE_TYPE::NOT_AVAILABLE,
        3 => RETURN_CODE_TYPE::INVALID_PARAM,
        4 => RETURN_CODE_TYPE::INVALID_CONFIG,
        5 => RETURN_CODE_TYPE::INVALID_MODE,
        6 => RETURN_CODE_TYPE::TIMED_OUT,
        _ => RETURN_CODE_TYPE::INVALID_PARAM,
    }
}
