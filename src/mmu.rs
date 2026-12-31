use core::arch::asm;
use crate::uart::MiniUart;

// Memory Attribute Indirection Register (MAIR_EL1) encodings
const MAIR_DEVICE_NGNRNE: u64 = 0x00; // Device-nGnRnE: no gathering, no reordering, no early ack
const MAIR_NORMAL_NOCACHE: u64 = 0x44; // Normal memory, non-cacheable

const ATTR_DEVICE: u64 = 0; // MAIR index 0
const ATTR_NORMAL: u64 = 1; // MAIR index 1

// Page table descriptor types
const PT_TABLE: u64 = 3;  // Next-level table descriptor
const PT_BLOCK: u64 = 1;  // Block descriptor (1GB at L1, 2MB at L2)

// Block descriptor attribute bits
const PT_AF: u64 = 1 << 10;       // Access flag (must be set to avoid access-flag faults)
const PT_SH_INNER: u64 = 3 << 8;  // Inner shareable (coherent across cores)
const PT_AP_EL0_RW: u64 = 1 << 6; // AP[1]=1: grant EL0 read/write access
const PT_UXN: u64 = 1u64 << 54;   // User execute-never
const PT_PXN: u64 = 1u64 << 53;   // Privileged execute-never

/// Maximum number of partitions the system supports
pub const MAX_PARTITIONS: usize = 8;
/// Physical base address of partition memory (block 1, right after kernel)
pub const PARTITION_BASE: u64 = 0x20_0000;
/// Size of each partition's memory region (one 2MB block)
pub const PARTITION_SIZE: u64 = 0x20_0000;

/// 4KB-aligned page table with 512 entries (covers 1GB via L2 or 512GB via L1)
#[repr(C, align(4096))]
#[derive(Copy, Clone)]
pub struct PageTable {
    pub entries: [u64; 512],
}

const EMPTY_PT: PageTable = PageTable { entries: [0; 512] };

// Kernel page tables: no EL0 access anywhere
static mut KERNEL_L1: PageTable = EMPTY_PT;
static mut KERNEL_L2: PageTable = EMPTY_PT;

// Per-partition page tables: only own 2MB region allows EL0 data access
static mut PART_L1: [PageTable; MAX_PARTITIONS] = [EMPTY_PT; MAX_PARTITIONS];
static mut PART_L2: [PageTable; MAX_PARTITIONS] = [EMPTY_PT; MAX_PARTITIONS];


/// Initialize the MMU with kernel-only page tables.
/// Called once per core during boot. All memory is EL1-accessible, no EL0 access.
pub fn init() {
    unsafe {
        // 1. Configure memory attribute types
        let mair = (MAIR_DEVICE_NGNRNE << (ATTR_DEVICE * 8))
                 | (MAIR_NORMAL_NOCACHE << (ATTR_NORMAL * 8));
        asm!("msr mair_el1, {}", in(reg) mair);

        // 2. Kernel L1: first entry → L2 table, second entry → ARM local peripherals
        let l2_addr = &raw const KERNEL_L2 as u64;
        KERNEL_L1.entries[0] = l2_addr | PT_TABLE;

        // ARM local peripherals at 0x40000000 (timer IRQ control, mailboxes).
        // Mapped as 1GB device block at L1[1], kernel-only access.
        KERNEL_L1.entries[1] = 0x4000_0000 | PT_AF | PT_BLOCK | PT_SH_INNER
            | (ATTR_DEVICE << 2) | PT_UXN | PT_PXN;

        // 3. Kernel L2: identity-map first 1GB as 512 × 2MB blocks, all EL1-only
        for i in 0..512 {
            let phys = (i as u64) * 0x20_0000;
            let mut attr = PT_AF | PT_BLOCK | PT_SH_INNER | PT_UXN;

            if phys >= 0x3F00_0000 {
                // BCM2710 MMIO region: device memory, no execute at any level
                attr |= (ATTR_DEVICE << 2) | PT_PXN;
            } else {
                // RAM: normal memory, kernel-only
                attr |= ATTR_NORMAL << 2;
            }
            KERNEL_L2.entries[i] = phys | attr;
        }

        // 4. Translation Control Register: 39-bit VA, 4KB granule
        let tcr: u64 = (1 << 20)     // IPS: 32-bit physical addresses
                     | (0b10 << 12)   // TG0: 4KB granule
                     | (0b11 << 8)    // SH0: inner shareable
                     | 25;            // T0SZ: 39-bit virtual addresses
        asm!("msr tcr_el1, {}", in(reg) tcr);

        // 5. Point TTBR0 to kernel page tables
        let ttbr0 = &raw const KERNEL_L1 as u64;
        asm!("msr ttbr0_el1, {}", in(reg) ttbr0);

        // 6. Flush TLB before activating page tables
        asm!("dsb sy");
        asm!("tlbi vmalle1");
        asm!("dsb sy");
        asm!("isb");

        // NOTE: SCTLR_EL1.M (MMU enable) is intentionally left off here.
        // The page tables above are built and ready; hardware enforcement
        // requires cache maintenance before enabling caches + MMU together,
        // which is platform-specific.  For the QEMU teaching demo we run
        // with the firmware's identity map (physical == virtual) so that
        // partition code, stacks, and MMIO are all accessible without any
        // page-table configuration.  Enable the three lines below to turn
        // on full MMU + cache enforcement:
        //
        //   let mut sctlr: u64;
        //   asm!("mrs {}, sctlr_el1", out(reg) sctlr);
        //   sctlr |= 1 | (1 << 2) | (1 << 12);  // M + C + I
        //   asm!("msr sctlr_el1, {}", in(reg) sctlr);
        //   asm!("isb");
    }
    // The tables are the configuration; whether translation is on top of them is a property of
    // this build, and the log says which one it is (OSAVI-HLR-013). A reader of the console must
    // not have to guess whether the absence of a fault means isolation or its absence.
    let mut sctlr: u64;
    unsafe { asm!("mrs {}, sctlr_el1", out(reg) sctlr); }
    if sctlr & 1 == 0 {
        MiniUart::send_str("[KERNEL] MMU: page tables built and TTBR0 loaded; translation is off (SCTLR_EL1.M = 0).\r\n");
    } else {
        MiniUart::send_str("[KERNEL] MMU: page tables built and translation is on (SCTLR_EL1.M = 1).\r\n");
    }
}

/// Build page tables for a partition. Enforces spatial isolation:
/// - Partition's own 2MB block: EL0 read/write/execute (data + code)
/// - Kernel block 0: EL0 execute-only (code lives here, no data access)
/// - All other blocks: EL1-only (other partitions, unused memory)
/// - MMIO: EL1-only (partitions access hardware through APEX services)
pub fn init_partition_tables(partition_id: usize) {
    if partition_id >= MAX_PARTITIONS { return; }

    // This partition's 2MB block index in the L2 table
    // Block 0 = kernel, Block 1 = partition 0, Block 2 = partition 1, ...
    let own_block = 1 + partition_id;

    unsafe {
        // L1[0] → partition's own L2 table
        let l2_addr = &raw const PART_L2[partition_id] as u64;
        PART_L1[partition_id].entries[0] = l2_addr | PT_TABLE;

        // L1[1] = ARM local peripherals, EL1-only
        PART_L1[partition_id].entries[1] = 0x4000_0000 | PT_AF | PT_BLOCK | PT_SH_INNER
            | (ATTR_DEVICE << 2) | PT_UXN | PT_PXN;

        // L2: map first 1GB with per-block permissions
        for i in 0..512 {
            let phys = (i as u64) * 0x20_0000;
            let mut attr = PT_AF | PT_BLOCK | PT_SH_INNER;

            if phys >= 0x3F00_0000 {
                // MMIO: device memory, kernel-only, no execute
                attr |= (ATTR_DEVICE << 2) | PT_UXN | PT_PXN;
            } else if i == own_block {
                // Partition's own memory: normal, EL0 read/write/execute
                attr |= (ATTR_NORMAL << 2) | PT_AP_EL0_RW;
            } else if i == 0 {
                // Kernel code (block 0): EL0 can execute but not read/write data.
                // AP=00 (EL1-only data access), UXN=0 (EL0 execute allowed).
                // This lets partitions call APEX functions whose code is in the kernel
                // binary. A production system would use IBLL to link partition code
                // at partition-specific addresses instead.
                attr |= ATTR_NORMAL << 2;
            } else {
                // Other partitions / unused: kernel-only, no EL0 execute
                attr |= (ATTR_NORMAL << 2) | PT_UXN;
            }

            PART_L2[partition_id].entries[i] = phys | attr;
        }
    }
}

/// Switch TTBR0 to a partition's page tables. Called during context switch
/// to enforce spatial isolation for the next partition.
pub fn switch_to_partition(partition_id: usize) {
    if partition_id >= MAX_PARTITIONS { return; }
    unsafe {
        // Encode ASID in TTBR0[63:48] for TLB tagging
        let ttbr = (&raw const PART_L1[partition_id] as u64)
                 | ((partition_id as u64 + 1) << 48);
        asm!(
            "msr ttbr0_el1, {val}",
            "isb",
            "tlbi vmalle1",  // Invalidate all EL1 TLB entries
            "dsb sy",
            "isb",
            val = in(reg) ttbr
        );
    }
}

/// Switch back to kernel page tables (no EL0 access anywhere).
pub fn switch_to_kernel() {
    unsafe {
        let ttbr = &raw const KERNEL_L1 as u64;
        asm!(
            "msr ttbr0_el1, {val}",
            "isb",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            val = in(reg) ttbr
        );
    }
}
