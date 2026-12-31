//! The link service: the wire of the hardware-in-the-loop loop, as a kernel service.
//!
//! The demonstration closes a loop between this module and a plant that runs on
//! a workstation. The two ends exchange frames ([`crate::hil::frame`]) over the
//! mini UART of the board, and the device belongs to the kernel: a partition
//! reaches it through two services, one for each direction of the wire.
//!
//! The services are **not** ARINC 653. They sit next to `DEBUG_PRINT`, the
//! console service, for the same reason: a partition may not touch a register,
//! and the demonstration needs a wire that ARINC 653 Part 4 does not describe.
//! They are the smallest pair that serves the link —
//!
//! | Service | Registers | Meaning |
//! |---|---|---|
//! | 15 `LINK_WRITE` | `x1`=address, `x2`=length → `x0`=return code | writes the bytes to the wire |
//! | 16 `LINK_READ` | `x1`=address, `x2`=capacity → `x0`=return code, `x1`=count | takes the bytes that arrived |
//!
//! — and [`crate::apex::link_write`] / [`crate::apex::link_read`] are their Rust
//! face. A read never waits: it takes what the receive FIFO holds and returns,
//! so the partition decides how long it listens (a partition that blocks in the
//! kernel is a partition that holds the module, which is the one thing a time
//! window must never allow).
//!
//! A production module would have a driver partition, a virtual link with a
//! channel per partition and a health monitor on the wire. A teaching kernel
//! gives a student the shape of that without the machinery: one wire, one
//! owner, and a service boundary that the partition cannot cross.

use crate::auxuart::Uart1;

/// The service number of a write to the wire.
pub const SERVICE_WRITE: u64 = 15;
/// The service number of a read from the wire.
pub const SERVICE_READ: u64 = 16;
/// The longest byte string that one service call moves.
pub const MAX_TRANSFER: usize = 64;

/// Turns the mini UART on. Called once by the kernel before the scheduler starts.
pub fn init() {
    Uart1::init();
}

/// Writes a byte string to the wire, and gives the return code of the call.
pub fn write(bytes: &[u8]) -> u64 {
    if bytes.len() > MAX_TRANSFER {
        return 3; // INVALID_PARAM
    }
    if Uart1::write(bytes) == bytes.len() {
        0 // NO_ERROR
    } else {
        2 // NOT_AVAILABLE: the transmitter did not take the whole frame.
    }
}

/// Takes the bytes that the receiver holds into `into`, and gives how many.
///
/// It stops at the first empty read, so a caller that wants every byte polls
/// again; and it never touches the state of the decoder of the caller.
pub fn read(into: &mut [u8]) -> usize {
    let mut count = 0;
    while count < into.len() {
        match Uart1::get() {
            Some(byte) => {
                into[count] = byte;
                count += 1;
            }
            None => break,
        }
    }
    count
}
