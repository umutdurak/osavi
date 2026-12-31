//! The mini UART of the BCM2710 (UART1, the "aux" UART), polled.
//!
//! The board of the demonstration has two UARTs. UART0 is the PL011, which the
//! kernel keeps for the console: the boot log and every `DEBUG_PRINT` line go
//! there. UART1 is the mini UART, and the wire of the hardware-in-the-loop loop
//! is the only thing on it.
//!
//! The device belongs to the kernel, like every device on an ARINC 653 module:
//! a partition reaches it through a service, never through a register. The
//! kernel side of that service is [`crate::link`], which drives this UART for
//! the link partition.
//!
//! The UART is polled because the demonstration needs no interrupt: the link
//! partition asks the kernel for the bytes at the time of its own request, and
//! a byte waits in the eight-byte receive FIFO of the part until it does.
//!
//! QEMU `raspi3b` models the mini UART, so `-serial pty` gives a pseudo
//! terminal that the plant of the bench opens as if it were a wire.

/// The base of the auxiliary peripherals of the BCM2710.
const AUX_BASE: usize = 0x3F21_5000;
/// The enable register of the auxiliary peripherals.
const AUX_ENABLES: usize = AUX_BASE + 0x04;
/// The registers of the mini UART.
const MU_IO: usize = AUX_BASE + 0x40;
const MU_IER: usize = AUX_BASE + 0x44;
const MU_LCR: usize = AUX_BASE + 0x4C;
const MU_LSR: usize = AUX_BASE + 0x54;
const MU_CNTL0: usize = AUX_BASE + 0x60;
const MU_CNTL1: usize = AUX_BASE + 0x64;
const MU_BAUD: usize = AUX_BASE + 0x6C;

/// The GPIO function-select register of pins 10 to 19.
const GPFSEL1: usize = 0x3F20_0004;
/// The pull-up/pull-down registers.
const GPPUD: usize = 0x3F20_0094;
const GPPUDCLK0: usize = 0x3F20_0098;

/// The spins that the transmitter gets before a character is a character lost:
/// at the slowest rate of the demonstration (115200 baud, 87 microseconds a
/// character) this is several character times of the emulated processor.
const TX_SPIN_LIMIT: u32 = 100_000;

/// The line status: a byte waits in the receiver.
const LSR_DATA_READY: u32 = 1 << 0;
/// The line status: the transmitter can take a byte.
const LSR_TX_EMPTY: u32 = 1 << 5;
/// Control 0: the UART is on.
const CNTL0_ENABLE: u32 = 1 << 0;
/// Control 0: configuration 1, transmitter on GPIO14 and receiver on GPIO15.
const CNTL0_CONFIG_1: u32 = 1 << 2;

fn read(register: usize) -> u32 {
    unsafe { core::ptr::read_volatile(register as *const u32) }
}

fn write(register: usize, value: u32) {
    unsafe { core::ptr::write_volatile(register as *mut u32, value) }
}

/// The mini UART, polled.
pub struct Uart1;

impl Uart1 {
    /// Routes GPIO14 and GPIO15 to the mini UART and turns it on at 115200 baud.
    pub fn init() {
        // The pins take the alternate function 5 of the mini UART.
        let mut select = read(GPFSEL1);
        select &= !(0b111 << 12 | 0b111 << 15);
        select |= 0b010 << 12 | 0b010 << 15;
        write(GPFSEL1, select);

        // No pull-up and no pull-down, as a UART line wants.
        write(GPPUD, 0);
        for _ in 0..150 {
            core::hint::spin_loop();
        }
        write(GPPUDCLK0, 1 << 14 | 1 << 15);
        for _ in 0..150 {
            core::hint::spin_loop();
        }
        write(GPPUDCLK0, 0);

        write(AUX_ENABLES, read(AUX_ENABLES) | 1);

        write(MU_CNTL0, 0);
        write(MU_CNTL1, 0);
        write(MU_IER, 0);
        write(MU_LCR, 3); // Eight bits per character.
        // 115200 baud from the 250 MHz clock of the UART: 250e6 / 8 / 115200 = 271.
        write(MU_BAUD, 271);
        write(MU_CNTL0, CNTL0_ENABLE | CNTL0_CONFIG_1);
    }

    /// Writes one byte, and waits a bounded time for the transmitter to take it.
    ///
    /// The bound is what makes the service a service: a partition must not be
    /// able to block the module because a wire is not draining, so a byte that
    /// the transmitter has not taken after the time of several characters is a
    /// byte that the frame loses. The plant counts the loss as a fault and the
    /// decoder of the next frame resynchronises; nothing waits.
    pub fn put(byte: u8) -> bool {
        let mut spins = 0u32;
        while read(MU_LSR) & LSR_TX_EMPTY == 0 {
            spins += 1;
            if spins > TX_SPIN_LIMIT {
                return false;
            }
            core::hint::spin_loop();
        }
        write(MU_IO, u32::from(byte));
        true
    }

    /// Writes as much of a byte string as the transmitter takes, and gives how
    /// many bytes went out.
    pub fn write(bytes: &[u8]) -> usize {
        for (index, byte) in bytes.iter().enumerate() {
            if !Uart1::put(*byte) {
                return index;
            }
        }
        bytes.len()
    }

    /// Reads one byte if the receiver holds one.
    pub fn get() -> Option<u8> {
        if read(MU_LSR) & LSR_DATA_READY == 0 {
            return None;
        }
        Some((read(MU_IO) & 0xFF) as u8)
    }
}
