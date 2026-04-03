use crate::uart::MiniUart;
use crate::sched;

pub enum FaultType {
    MemoryViolation,
    IllegalRequest,
    MathematicalError,
}

pub fn handle_fault(fault: FaultType, source_partition: usize) {
    MiniUart::send_str("\n!! [HM] CRITICAL FAULT INTERCEPTED IN PARTITION ");
    
    // Quick trick to map 0 -> 'A', 1 -> 'B'
    let part_char = (b'A' + source_partition as u8) as char;
    MiniUart::send_char(part_char);
    MiniUart::send_str(" !!\n[HM] Syndrome: ");

    match fault {
        FaultType::MemoryViolation => MiniUart::send_str("Memory Access Violation (Data/Instruction Abort)\n"),
        FaultType::IllegalRequest => MiniUart::send_str("Illegal Request (Invalid SVC Syscall)\n"),
        FaultType::MathematicalError => MiniUart::send_str("Mathematical Error\n"),
    }

    MiniUart::send_str("[HM] Action: Partition suspended. Releasing execution frame.\n\n");
    sched::suspend_partition(source_partition);
}
