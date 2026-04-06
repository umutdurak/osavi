use crate::uart::MiniUart;
use crate::sched;

pub enum FaultType {
    MemoryViolation,
    IllegalRequest,
    MathematicalError,
}

/// Handle a fault detected by the exception handler.
/// Logs the fault details and suspends the offending partition.
pub fn handle_fault(fault: FaultType, source_partition: usize) {
    MiniUart::send_str("\n!! [HM] FAULT IN PARTITION ");

    let part_char = (b'A' + source_partition as u8) as char;
    MiniUart::send_char(part_char);
    MiniUart::send_str(" !!\n[HM] Syndrome: ");

    match fault {
        FaultType::MemoryViolation => MiniUart::send_str("Memory Access Violation\n"),
        FaultType::IllegalRequest => MiniUart::send_str("Illegal Request (Invalid Syscall)\n"),
        FaultType::MathematicalError => MiniUart::send_str("Mathematical Error\n"),
    }

    MiniUart::send_str("[HM] Action: Partition suspended.\n\n");
    sched::suspend_partition(source_partition);
}
