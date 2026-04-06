/// Mini-UART driver for BCM2710 (Raspberry Pi Zero 2 W).
/// Used for kernel diagnostic output. Partitions cannot access
/// UART directly — MMIO memory is EL1-only.

const PERIPHERAL_BASE: usize = 0x3F00_0000;
const GPIO_BASE: usize = PERIPHERAL_BASE + 0x0020_0000;
const AUX_BASE: usize = PERIPHERAL_BASE + 0x0021_5000;

const GPFSEL1: *mut u32 = (GPIO_BASE + 0x04) as *mut u32;
const GPPUD: *mut u32 = (GPIO_BASE + 0x94) as *mut u32;
const GPPUDCLK0: *mut u32 = (GPIO_BASE + 0x98) as *mut u32;

const AUX_ENABLES: *mut u32 = (AUX_BASE + 0x04) as *mut u32;
const AUX_MU_IO_REG: *mut u32 = (AUX_BASE + 0x40) as *mut u32;
const AUX_MU_IER_REG: *mut u32 = (AUX_BASE + 0x44) as *mut u32;
const AUX_MU_IIR_REG: *mut u32 = (AUX_BASE + 0x48) as *mut u32;
const AUX_MU_LCR_REG: *mut u32 = (AUX_BASE + 0x4C) as *mut u32;
const AUX_MU_MCR_REG: *mut u32 = (AUX_BASE + 0x50) as *mut u32;
const AUX_MU_LSR_REG: *mut u32 = (AUX_BASE + 0x54) as *mut u32;
const AUX_MU_CNTL_REG: *mut u32 = (AUX_BASE + 0x60) as *mut u32;
const AUX_MU_BAUD_REG: *mut u32 = (AUX_BASE + 0x68) as *mut u32;

#[inline(always)]
fn delay(count: u32) {
    for _ in 0..count {
        unsafe { core::arch::asm!("nop") };
    }
}

pub struct MiniUart;
pub static UART_LOCK: crate::lock::Spinlock = crate::lock::Spinlock::new();

impl MiniUart {
    pub fn init() {
        unsafe {
            core::ptr::write_volatile(AUX_ENABLES, core::ptr::read_volatile(AUX_ENABLES) | 1);
            core::ptr::write_volatile(AUX_MU_CNTL_REG, 0);
            core::ptr::write_volatile(AUX_MU_IER_REG, 0);
            core::ptr::write_volatile(AUX_MU_LCR_REG, 3);   // 8-bit mode
            core::ptr::write_volatile(AUX_MU_MCR_REG, 0);
            core::ptr::write_volatile(AUX_MU_BAUD_REG, 270); // 115200 baud at 250MHz

            // GPIO pins 14 (TX) and 15 (RX) → Alt5 function (Mini UART)
            let mut selector = core::ptr::read_volatile(GPFSEL1);
            selector &= !(7 << 12);
            selector |= 2 << 12;  // Pin 14: Alt5
            selector &= !(7 << 15);
            selector |= 2 << 15;  // Pin 15: Alt5
            core::ptr::write_volatile(GPFSEL1, selector);

            // Disable pull-up/pull-down on pins 14, 15
            core::ptr::write_volatile(GPPUD, 0);
            delay(150);
            core::ptr::write_volatile(GPPUDCLK0, (1 << 14) | (1 << 15));
            delay(150);
            core::ptr::write_volatile(GPPUDCLK0, 0);

            // Clear FIFOs and enable TX/RX
            core::ptr::write_volatile(AUX_MU_IIR_REG, 0xC6);
            core::ptr::write_volatile(AUX_MU_CNTL_REG, 3);
        }
    }

    pub fn send_char(c: char) {
        unsafe {
            // Wait until TX FIFO has space
            while (core::ptr::read_volatile(AUX_MU_LSR_REG) & 0x20) == 0 {
                core::arch::asm!("nop");
            }
            core::ptr::write_volatile(AUX_MU_IO_REG, c as u32);
        }
    }

    pub fn send_str(s: &str) {
        UART_LOCK.lock();
        for c in s.chars() {
            if c == '\n' {
                Self::send_char('\r');
            }
            Self::send_char(c);
        }
        UART_LOCK.unlock();
    }
}
