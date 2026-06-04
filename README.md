# OSAVI — Open Source ARINC 653 Virtual Integrator

OSAVI is an educational bare-metal ARINC 653 operating system kernel for the
ARM Cortex-A53 (Raspberry Pi Zero 2 W / QEMU `raspi3b`). In roughly 1,800 lines
it shows Computer Science graduates how safety-critical avionics **core software**
is built — from the first boot instruction to spatial/temporal partitioning,
APEX system calls, health monitoring, and DO-178C artifacts.

It is small enough to read in an afternoon and runs out of the box in QEMU:
no hardware required.

## Quick Start

```bash
make qemu        # build + boot in QEMU; Ctrl-C to quit
```

You should see the kernel boot, load two partitions from `system_config.xml`,
and then watch a C partition (altitude sensor) stream data through an ARINC 653
**sampling port** to a Rust partition (flight display):

```
============================================================
  OSAVI — Open Source ARINC 653 Virtual Integrator
  Educational Bare-Metal RTOS  |  BCM2710 Cortex-A53
============================================================

[KERNEL] Initializing exception vectors (VBAR_EL1)...
[KERNEL] Initializing MMU: kernel identity map, EL0 isolation...
[KERNEL] Initializing system timer: 10ms major frame...
[KERNEL] Loading partition schedule from system_config.xml:
  Partition 0  AltitudeSensor   Core 0   Window 10ms   [C]
  Partition 1  FlightDisplay    Core 0   Window 10ms   [Rust]
[KERNEL] All partitions registered. Starting scheduler.
------------------------------------------------------------
[P0:AltSensor]   broadcast ALT=35000 ft -> port 1
[P1:FlightDisplay] received ALT=35000 ft from port 1
[P0:AltSensor]   broadcast ALT=35100 ft -> port 1
[P1:FlightDisplay] received ALT=35100 ft from port 1
...
```

The two partitions never call each other and never touch each other's memory —
they communicate only through the kernel-mediated sampling port, and the
scheduler gives each a fixed 10 ms time window. That is ARINC 653 in miniature.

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

**Prerequisites:** Rust (stable, with the `aarch64-unknown-none` target),
Clang, Python 3, and `qemu-system-aarch64`.

```bash
rustup target add aarch64-unknown-none   # one-time setup

make            # build kernel8.img
make qemu       # build + run in QEMU  (Ctrl-C to quit)
make clean      # remove build artifacts
```

**Conformity tests** (DO-178C Requirements-Based Testing) run the kernel with a
test harness instead of the demo partitions:

```bash
cargo build --release --features conformity_tests
```

> **Note — real hardware.** OSAVI targets the Pi Zero 2 W and `make flash`
> packages the image as an ARINC 665 load and writes it to an SD card. The QEMU
> path is the supported, reproducible way to run and grade the labs; bare-metal
> serial bring-up on a physical Pi is hardware-dependent and considered
> experimental.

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
  uart.rs         PL011 UART driver (kernel console / QEMU serial)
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

## Lab Assignment

See [docs/labs/assignment.md](docs/labs/assignment.md) for a graded, QEMU-based
lab: timestamped telemetry (APEX time service), adding a partition through the
XML pipeline, and demonstrating Health Monitor fault containment.

## Companion Project: Avio23

OSAVI teaches **core software** (the OS kernel). For **multi-module IMA** with distributed partitions, AFDX networking (ARINC 664), and richer application development, see [Avio23](https://github.com/umutdurak/avio23).

## License

MIT
