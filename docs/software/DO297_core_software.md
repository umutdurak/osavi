# DO-297 Core Software Mapping

DO-297 (Integrated Modular Avionics Development Guidance) defines **core software** as the platform software that provides robust partitioning for IMA systems. Core software is certified once per platform and provides the foundation on which independently-developed application software runs safely.

## The Five Core Software Objectives

DO-297 Section 3.3 identifies five key objectives for core software. This document maps each to the OSAVI module that implements it.

### 1. Robust Spatial Partitioning

**Objective:** Prevent one partition from accessing another partition's memory or the kernel's memory.

**OSAVI Implementation:**
- `src/mmu.rs` — Per-partition page tables. Each partition gets its own L1/L2 translation tables that only map its 2MB memory region as EL0-accessible. Kernel memory, MMIO, and other partitions' memory are EL1-only.
- `src/sched.rs` — On context switch, `schedule()` calls `mmu::switch_to_partition()` to change TTBR0_EL1, enforcing spatial isolation at the hardware level.
- `src/exception.rs` — Data/Instruction Aborts (memory violations) trigger the health monitor, which suspends the faulting partition.

### 2. Robust Temporal Partitioning

**Objective:** Guarantee each partition receives its configured CPU time, regardless of other partitions' behavior.

**OSAVI Implementation:**
- `system_config.xml` — Defines `WindowDurationMs` per partition and `MajorFrameMs` for the schedule.
- `tools/xml_compiler.py` — Emits window durations into `src/config_gen.rs`.
- `src/sched.rs` — Time-window scheduling: each partition runs for exactly its configured window. The timer fires at window boundaries, and the scheduler switches to the next partition.
- `src/timer.rs` — ARM generic timer configured per-core with ms-based timeouts derived from CNTFRQ_EL0.

### 3. Inter-Partition Communication

**Objective:** Provide controlled, deterministic communication channels between partitions.

**OSAVI Implementation:**
- `src/ports.rs` — Sampling ports with freshness tracking. Write-overwrites semantics (latest sample always available). Validity flag indicates whether the port has been written.
- `src/apex.rs` / `include/arinc653.h` — WRITE_SAMPLING_MESSAGE and READ_SAMPLING_MESSAGE services accessible from both C and Rust partitions via SVC.
- `system_config.xml` — ConnectionTable defines available ports at integration time.

### 4. Health Monitoring and Fault Containment

**Objective:** Detect faults, contain them within the faulting partition, and take recovery action.

**OSAVI Implementation:**
- `src/hm.rs` — Health monitor handles three fault types: MemoryViolation, IllegalRequest, MathematicalError. Action: suspend the faulting partition.
- `src/exception.rs` — Exception handler routes Data Aborts, Instruction Aborts, and invalid SVCs to the health monitor.
- `src/apex.rs` — REPORT_APPLICATION_MESSAGE allows partitions to report application-level errors to the health monitor.

### 5. Configuration Management

**Objective:** System configuration is defined externally and loaded at integration time, not hard-coded into the kernel.

**OSAVI Implementation:**
- `system_config.xml` — ARINC 653 system configuration blueprint.
- `tools/xml_compiler.py` — Parses XML, generates `src/config_gen.rs` at build time.
- `tools/arinc665_packager.py` — Packages the kernel + configuration as an ARINC 665 Loadable Software Part (LSP) with CRC-32 integrity.
- `tools/sd_flasher.py` — Physical data loader for deployment to target hardware.

## Core Software vs Application Software

| Aspect | Core Software (OSAVI kernel) | Application Software (partitions) |
|--------|------------------------------|-----------------------------------|
| Privilege | EL1 (kernel mode) | EL0 (user mode) |
| Memory | Full access to all RAM + MMIO | Own 2MB region only |
| Hardware | Direct register access | APEX services only (SVC) |
| Certification | Once per platform | Per function, independently |
| Source | `src/` directory | `apps/` directory + partition functions |
| Configuration | Builds from XML | Bound to schedule via XML |

## CAST-32A (Multi-Core) Compliance

OSAVI runs on a quad-core Cortex-A53. CAST-32A (DO-356) guidance for multi-core processors is addressed:

- `src/boot.s` — Per-core stack isolation, master/secondary core synchronization
- `src/lock.rs` — WFE/SEV spinlocks prevent bus contention
- `src/timer.rs` — Per-core timer initialization and IRQ routing
- `system_config.xml` — Partitions pinned to specific cores via `Core` attribute
