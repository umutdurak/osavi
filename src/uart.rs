/// PL011 UART driver for BCM2710 (Raspberry Pi Zero 2 W).
/// GPIO14 = TXD0 (Alt0), GPIO15 = RXD0 (Alt0).
/// UART clock = 48 MHz (set by firmware when enable_uart=1).
/// Baud 115200: IBRD=26, FBRD=3  (48 MHz / (16 * 26.047) = 115174 ≈ 115200)

const PERIPHERAL_BASE: usize = 0x3F000000;
const GPIO_BASE:  usize = PERIPHERAL_BASE + 0x0020_0000;
const UART0_BASE: usize = PERIPHERAL_BASE + 0x0020_1000;

// GPIO
const GPFSEL1:    *mut u32 = (GPIO_BASE + 0x04) as *mut u32;
const GPPUD:      *mut u32 = (GPIO_BASE + 0x94) as *mut u32;
const GPPUDCLK0:  *mut u32 = (GPIO_BASE + 0x98) as *mut u32;

// PL011
const UARTDR:     *mut u32 = (UART0_BASE + 0x00) as *mut u32;
const UARTFR:     *mut u32 = (UART0_BASE + 0x18) as *mut u32; // bit5=TXFF, bit3=BUSY
const UARTIBRD:   *mut u32 = (UART0_BASE + 0x24) as *mut u32;
const UARTFBRD:   *mut u32 = (UART0_BASE + 0x28) as *mut u32;
const UARTLCRH:   *mut u32 = (UART0_BASE + 0x2C) as *mut u32;
const UARTCR:     *mut u32 = (UART0_BASE + 0x30) as *mut u32;
const UARTIMSC:   *mut u32 = (UART0_BASE + 0x38) as *mut u32;
const UARTICR:    *mut u32 = (UART0_BASE + 0x44) as *mut u32;

#[inline(always)]
fn delay(count: u32) {
    for _ in 0..count {
        unsafe { core::arch::asm!("nop") };
    }
}

pub struct Uart0;
pub static UART_LOCK: crate::lock::Spinlock = crate::lock::Spinlock::new();

impl Uart0 {
    pub fn init() {
        unsafe {
            // 1. Disable UART
            core::ptr::write_volatile(UARTCR, 0);

            // 2. Wait for any ongoing transmission to finish
            while core::ptr::read_volatile(UARTFR) & (1 << 3) != 0 {}

            // 3. Clear all pending interrupts
            core::ptr::write_volatile(UARTICR, 0x7FF);

            // 4. Set baud rate: 48 MHz / (16 * 26.047) ≈ 115200
            //    IBRD = 26, FBRD = 3
            core::ptr::write_volatile(UARTIBRD, 26);
            core::ptr::write_volatile(UARTFBRD, 3);

            // 5. 8-bit, FIFO enabled, no parity, 1 stop bit
            //    LCR_H: WLEN=11 (bits 6:5), FEN=1 (bit 4) → 0x70
            core::ptr::write_volatile(UARTLCRH, 0x70);

            // 6. Disable all interrupts
            core::ptr::write_volatile(UARTIMSC, 0);

            // 7. GPIO14 = Alt0 (TXD0), GPIO15 = Alt0 (RXD0)
            let mut sel = core::ptr::read_volatile(GPFSEL1);
            sel &= !(7 << 12);   // clear GPIO14
            sel |= 4 << 12;      // Alt0 = 100
            sel &= !(7 << 15);   // clear GPIO15
            sel |= 4 << 15;      // Alt0 = 100
            core::ptr::write_volatile(GPFSEL1, sel);

            // 8. Disable pull-up/down on GPIO14, GPIO15
            core::ptr::write_volatile(GPPUD, 0);
            delay(150);
            core::ptr::write_volatile(GPPUDCLK0, (1 << 14) | (1 << 15));
            delay(150);
            core::ptr::write_volatile(GPPUDCLK0, 0);

            // 9. Enable UART, TX, RX
            core::ptr::write_volatile(UARTCR, (1 << 0) | (1 << 8) | (1 << 9));
        }
    }

    pub fn send_char(c: char) {
        unsafe {
            // Wait until TX FIFO is not full (TXFF bit 5 = 0)
            while core::ptr::read_volatile(UARTFR) & (1 << 5) != 0 {}
            core::ptr::write_volatile(UARTDR, c as u32);
        }
    }

    /// Writes an unsigned number as decimal digits.
    pub fn send_u64(mut n: u64) {
        if n == 0 {
            MiniUart::send_char('0');
            return;
        }
        let mut digits = [0u8; 20];
        let mut count = 0;
        while n > 0 {
            digits[count] = b'0' + (n % 10) as u8;
            n /= 10;
            count += 1;
        }
        while count > 0 {
            count -= 1;
            MiniUart::send_char(digits[count] as char);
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

// Keep the old name so existing callers compile unchanged
pub use Uart0 as MiniUart;
