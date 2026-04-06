# OSAVI — Open Source ARINC 653 Virtualized Infrastructure

OSAVI is an educational bare-metal ARINC 653 operating system kernel targeting the Raspberry Pi Zero 2 W (ARM Cortex-A53). It teaches Computer Science graduates how safety-critical avionics core software is developed, from boot code to certification artifacts.

## Architecture

```
┌─────────────────────────────────────────────────────┐
│                  Hardware (BCM2710)                  │
│           Cortex-A53 × 4 cores, 512MB RAM           │
├─────────────────────────────────────────────────────┤
│              OSAVI Core Software (EL1)              │
│  boot.s → MMU → Timer → Exception → Scheduler      │
│  Per-partition page tables │ Time-window scheduling  │
│  Health Monitor │ Sampling Ports │ Semaphores        │
├────────────┬────────────┬────────────┬──────────────┤
│ Partition 0│ Partition 1│ Partition 2│     ...      │
│   (EL0)    │   (EL0)    │   (EL0)    │    (EL0)     │
│  C or Rust │  C or Rust │  C or Rust │  C or Rust   │
│  via APEX  │  via APEX  │  via APEX  │  via APEX    │
└────────────┴────────────┴────────────┴──────────────┘
     ▲ SVC #0 (system call)        │ ERET (return)
     └─────────────────────────────┘
```

**Core software** (DO-297): boots hardware, enforces spatial/temporal isolation, provides 14 APEX Part 4 services, manages health monitoring, loads configuration from XML.

**Application software**: runs in isolated partitions at EL0. Can only interact with the system through APEX calls. Written in C or Rust.

## APEX Part 4 Services (14)

| Category | Services |
|----------|----------|
| Sampling Ports | WRITE_SAMPLING_MESSAGE, READ_SAMPLING_MESSAGE |
| Partition Mgmt | GET_PARTITION_STATUS, SET_PARTITION_MODE |
| Process Mgmt | CREATE_PROCESS, START, GET_MY_ID |
| Time Mgmt | GET_TIME, TIMED_WAIT |
| Semaphores | CREATE_SEMAPHORE, WAIT_SEMAPHORE, SIGNAL_SEMAPHORE |
| Health Monitoring | REPORT_APPLICATION_MESSAGE |

## Build and Run

**Prerequisites:** Rust (stable), Clang, Python 3, QEMU (for emulation)

```bash
# Build the kernel image
make

# Run in QEMU
make qemu

# Run conformity tests (DO-178C RBT)
cargo build --release --features conformity_tests
```

**Deploy to Raspberry Pi Zero 2 W:**
```bash
make flash    # Packages as ARINC 665 LSP, writes to SD card
```

## Project Structure

```
src/
  boot.s          AArch64 bootstrap (EL2→EL1, per-core stacks)
  mmu.rs          Per-partition page tables (spatial isolation)
  sched.rs        Time-window scheduler (temporal isolation)
  timer.rs        ARM generic timer (per-core, ms-based)
  exception.rs/s  Exception vectors, SVC dispatch for 14 APEX services
  ports.rs        Sampling port implementation with freshness tracking
  process.rs      Intra-partition process management
  semaphore.rs    Counting semaphores
  hm.rs           Health monitor (fault detection, partition suspension)
  apex.rs         APEX Part 4 Rust API (SVC wrappers)
  uart.rs         Mini-UART driver (kernel diagnostics)
  lock.rs         Spinlock (WFE/SEV multi-core sync)
  config_gen.rs   Auto-generated from system_config.xml
  test_harness/   DO-178C Requirements-Based Testing

apps/             C application partitions (ARINC 653 APEX only)
include/          ARINC 653 C header (14 services)
tools/            XML compiler, ARINC 665 packager, SD flasher
docs/software/    DO-178C DAL C artifacts (PSAC, SRD, SDD, SVP, ...)
docs/user/        Application development tutorial
```

## DO-178C Certification Artifacts (DAL C)

```
docs/software/
  plans/        PSAC, SDP, SVP, SQAP, SCMP
  standard/     SRS, SDS, SCS
  requirements/ SRD (14 HLRs), SDD, DD
  verification/ SVCP, SVR
  SAS.sdoc      Software Accomplishment Summary
```

## Tutorial

See [docs/user/part4_tutorial.md](docs/user/part4_tutorial.md) for a step-by-step guide to building ARINC 653 partitions in C and Rust.

## Companion Project: Avio23

OSAVI teaches **core software** (the OS kernel). For **multi-module IMA** with distributed partitions, AFDX networking (ARINC 664), and richer application development, see [Avio23](https://github.com/umutdurak/avio23).

## License

MIT
