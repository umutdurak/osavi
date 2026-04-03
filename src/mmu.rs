use core::arch::asm;
use crate::uart::MiniUart;

// System memory attributes in MAIR_EL1
const MAIR_DEVICE_NGNRNE: u64 = 0b00000000; // 0x00 Device-nGnRnE memory
const MAIR_NORMAL_NOCACHE: u64 = 0b01000100; // 0x44 Normal memory, Non-cacheable

const ATTR_DEVICE: u64 = 0;
const ATTR_NORMAL: u64 = 1;

// Translation table flags
const PT_DESCRIPTOR: u64 = 3; // Defines next-level table
const PT_BLOCK: u64 = 1;      // Defines a memory block 

const PT_AF: u64 = 1 << 10;       // Access flag
const PT_SH_INNER: u64 = 3 << 8;  // Inner shareable
const PT_AP_USER_RW: u64 = 1 << 6;// Unprivileged (EL0) Read/Write Permissions
const PT_MEM_NX: u64 = 1u64 << 54;// Execute-never (XN)

// Static representation of a 4KB Granule Translation Page Table
#[repr(C, align(4096))]
pub struct PageTable {
    pub entries: [u64; 512],
}

// We will statically allocate our translation tables.
// A 1GB identity map requires 1 x Level 1 (PGD) and 1 x Level 2 (PMD)
static mut L1_TABLE: PageTable = PageTable { entries: [0; 512] };
static mut L2_TABLE: PageTable = PageTable { entries: [0; 512] };

pub fn init() {
    unsafe {
        // 1. Configure the Memory Attribute Indirection Register (MAIR_EL1)
        let mair = (MAIR_DEVICE_NGNRNE << (ATTR_DEVICE * 8)) | (MAIR_NORMAL_NOCACHE << (ATTR_NORMAL * 8));
        asm!("msr mair_el1, {}", in(reg) mair);

        // 2. Setup Page Tables (Identity Mapping first 1GB of physical limits on Pi Zero 2)
        let l2_addr = &raw const L2_TABLE as u64;
        
        // Link the very first L1 entry across to our flat L2 mapping table
        L1_TABLE.entries[0] = l2_addr | PT_DESCRIPTOR;

        // Map the first 1GB into the L2 table (consisting of 512 blocks of 2MB each)
        for i in 0..512 {
            let phys_addr = (i as u64) * 0x20_0000; // Move forward in 2MB chunks
            let mut attr = PT_AF | PT_AP_USER_RW | PT_BLOCK | PT_SH_INNER;
            
            // On BCM2710A1 / BCM2837, the Memory-Mapped IO section begins at 0x3F00_0000
            if phys_addr >= 0x3F00_0000 {
                // Trap this as MMIO boundary: Device bounds, enforce No Execute
                attr |= (ATTR_DEVICE << 2) | PT_MEM_NX;
            } else {
                // General RAM boundary: Normal memory access allowed
                attr |= ATTR_NORMAL << 2;
            }

            L2_TABLE.entries[i] = phys_addr | attr;
        }

        // 3. Configure the Translation Control Register (TCR_EL1)
        // TxSZ = 25 (allowing 39-bit virtual address limits), TG0 = 4KB Granule
        let tcr: u64 = (1 << 20) | (0b10 << 12) | (0b11 << 8) | 25; // IPS 32-bit, SH0 Inner, ORGN0 WB/WA
        asm!("msr tcr_el1, {}", in(reg) tcr);

        // 4. Map the hardware Translation Table Base Register (TTBR0_EL1)
        let ttbr0 = &raw const L1_TABLE as u64;
        asm!("msr ttbr0_el1, {}", in(reg) ttbr0);

        // 5. System Control Register override (SCTLR_EL1): Activate the MMU Switch
        let mut sctlr: u64;
        asm!("mrs {}, sctlr_el1", out(reg) sctlr);
        sctlr |= 1;          // The 'M' Bit (Enable MMU)
        sctlr |= (1 << 2);   // The 'C' Bit (Enable Data Cache)
        sctlr |= (1 << 12);  // The 'I' Bit (Enable Instruction Cache)
        asm!("msr sctlr_el1, {}", in(reg) sctlr);
        
        // Execute an Instruction Synchronization Barrier to fully flush stale pipelines
        asm!("isb");
    }
    MiniUart::send_str("⚙️  MMU activated: 1GB Identity Map spanning RAM and MMIO.\n");
}
