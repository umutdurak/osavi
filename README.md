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

You should see the kernel boot, load four partitions from `system_config.xml`,
and watch the two partitions of the flight-loop demonstration: a **control**
partition that runs an altitude-hold law in floating point, and a **link**
partition that owns the mini UART. The other pair is the one of the tutorial —
the C altitude sensor and the Rust flight display on sampling port 1. With no
plant on the other end of the wire, the link hears nothing, and the target says
so:

```
============================================================
  OSAVI — Open Source ARINC 653 Virtual Integrator
  Educational Bare-Metal RTOS  |  BCM2710 Cortex-A53
============================================================

[KERNEL] Initializing exception vectors (VBAR_EL1)...
[KERNEL] Initializing MMU: kernel identity map, EL0 isolation...
[KERNEL] MMU: page tables built and TTBR0 loaded; translation is off (SCTLR_EL1.M = 0).
[KERNEL] Initializing the system timer (ARM generic timer)...
[KERNEL] System timer: CNTFRQ_EL0 = 62500000 Hz.
[KERNEL] Initializing the link: mini UART, 115200 baud...
[KERNEL] Loading partition schedule from system_config.xml:
  Partition 0  AltitudeSensor   Core 0   Window  1ms   [C]
  Partition 1  FlightDisplay    Core 0   Window  1ms   [Rust]
  Partition 2  Control          Core 0   Window  6ms   [Rust]
  Partition 3  Link             Core 0   Window 12ms   [Rust]
  Major frame 20ms: one period of the hardware-in-the-loop loop.
[KERNEL] All partitions registered. Starting scheduler.
------------------------------------------------------------
[P0:AltSensor] broadcast ALT=35000 ft -> port 1
[P1:FlightDisplay] received ALT=35000 ft from port 1
[Control] altitude hold: target 1050 ft, elevator limit 10 deg
[Control] alt=nan vs=nan dt=0.26 ms -> elev=0.00 mode=1 (stale)
[Link] mini UART, 115200 baud, the frames of avio-hil
[Link] cycles=50 frames=0 crc=0 resync=0 alt=nan vs=nan elev=0.00 mode=1
```

Add the plant on the other end of the wire (`make hil`, see below) and the same
kernel flies:

```
[Link] cycles=2200 frames=2164 crc=0 resync=0 alt=1052.0 vs=-1 elev=-0.50 mode=0
```

The two loop partitions never call each other and never touch each other's
memory: the signals cross as **sampling ports** and the frames cross as a
**kernel service**, and the scheduler gives each partition its window. That is
ARINC 653 in miniature, closing a loop with a simulation on a workstation.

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

**Core software** (DO-297): boots hardware, enforces spatial/temporal isolation, provides 14 APEX Part 4 services, the console and the link, manages health monitoring, loads configuration from XML.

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

Three services sit beside them and are **not** ARINC 653, for the same reason:
a partition may not touch a device, and Part 4 describes no console and no wire.

| Service | Meaning |
|---------|---------|
| 10 `DEBUG_PRINT` | writes a byte string to the console of the kernel |
| 15 `LINK_WRITE` | writes a byte string to the mini UART that the kernel owns |
| 16 `LINK_READ` | takes the bytes that arrived, never blocking |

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
  exception.rs/s  Exception vectors, SVC dispatch: 14 APEX services, the console and the link
  ports.rs        Sampling port implementation with freshness tracking
  process.rs      Intra-partition process management
  semaphore.rs    Counting semaphores
  hm.rs           Health monitor (fault detection, partition suspension)
  apex.rs         APEX Part 4 Rust API (SVC wrappers), plus the console and the link
  sampling.rs     Typed sampling ports (the Rust face of services 1 and 2)
  link.rs         The link service: the wire, owned by the kernel
  auxuart.rs      Mini UART driver (the wire of the demonstration)
  hil/            The two partitions of the loop: control law, frames, ports
  uart.rs         PL011 UART driver (kernel console / QEMU serial)
  lock.rs         Spinlock (WFE/SEV multi-core sync)
  config_gen.rs   Auto-generated from system_config.xml
  test_harness/   DO-178C Requirements-Based Testing

apps/             C application partitions (ARINC 653 APEX only)
include/          ARINC 653 C header (14 services)
tools/            XML compiler, ARINC 665 packager, SD flasher, the HIL bench and its bootstrap
docs/software/    DO-178C DAL C artifacts (PSAC, SRD, SDD, SVP, ...)
docs/user/        Application development tutorial
```

## DO-178C Certification Artifacts (DAL C)

```
docs/software/
  plans/        PSAC, SDP, SVP, SQAP, SCMP
  standard/     SRS, SDS, SCS
  requirements/ SRD (high-level requirements), SDD, DD
  verification/ SVCP, SVR
  SAS.sdoc      Software Accomplishment Summary
```

## The loop: OSAVI against a plant (M2.5)

`make hil` closes the loop with the plant of the
[avio-hil](https://github.com/umutdurak/avio-hil) project: QEMU runs the module,
its console on a file and its mini UART on a pseudo-terminal, and the simulation
framework ([r-sim](https://github.com/umutdurak/r-sim)) runs the plant at 200 Hz
on the other end of that terminal. The frames are the frames of the board
demonstration — magic, version, sequence, time, f32 signals and a
CRC-16/CCITT-FALSE — so the same plant flies the Nucleo-144 and the emulated
module.

```bash
make                                    # build kernel8.img
make hil                                # close the loop: 60 s, then the verdict
python3 tools/hil_qemu.py --seconds 60 --keep  # the same, and the run directory stays
```

The bench is a program of this repository, but the two ends of it are not: it
runs the framework `r-sim` and the plant of `avio-hil`, and it looks for their
builds next to this checkout. One command puts them there, cloning whichever is
missing into a sibling directory and building both:

```bash
make deps   # clone and build r-sim and avio-hil, once
```

`make hil` runs the same script before the bench, so a fresh checkout closes the
loop with `make hil` alone. To keep the two elsewhere, give the bench their
paths:

```bash
python3 tools/hil_qemu.py --seconds 60 \
    --r-sim /path/to/r-sim/target/release/r-sim \
    --plant-project /path/to/avio-hil
```

`--seconds`, `--rate` and `--keep` change the length, the rate of the plant and
whether the run directory survives.

The geometry is the schedule, not a constant of the code:

| Window | Partition | What it does |
|--------|-----------|--------------|
| 1 ms | AltSensor | writes the altitude of the sensor to port 1 |
| 1 ms | FlightDisplay | reads port 1 and prints it |
| 6 ms | Control | reads the state from ports 6-8, runs the law, writes ports 9-10 |
| 12 ms | Link | writes the command frame, listens for the answer, publishes the state |

One exchange per major frame: the link sends what the control wrote in the
previous window, the plant answers in its next step (at most 5 ms), and the
control flies by that state in the next major frame. The law measures its own
period with the APEX time service instead of assuming it, so a stalled window
advances the integral by what actually elapsed.

The state crosses as three ports (`altitude_ft`, `vs_fpm`, and the system time
of the frame), and the command as two (`elevator_deg`, `mode`). A partition
writes a port with one word, so the demonstration gives each signal its own port
— which is also the clearer lesson. The loop keeps to ports 6 to 10 because
ports 1 and 2 belong to the exercises of the course. The `mode` is the target's
own report on itself: 0 while it flies by a state younger than 500 ms, 1 when it
does not, and in that case the elevator returns to neutral.

The counters of the link partition are the health of the wire, and a healthy run
keeps two of them at zero:

```
[Link] cycles=2350 frames=2309 crc=0 resync=0 alt=1050.1 vs=-1 elev=-0.04 mode=0
```

`frames` counts the states that passed their CRC, `crc` the ones that did not,
and `resync` the bytes that the decoder had to drop to find the magic of the next
frame. A frame that arrives cut in half would show up in both; the plant therefore
writes a frame whole or not at all (its queue keeps the bytes that the wire
refused, and it finishes them in the steps that follow), and the decoder of the
link is never asked to make sense of a prefix.

> **QEMU and the clock.** A window is armed with the generic timer and QEMU
> delivers it while the partition is idle, a couple of milliseconds late. The
> loop therefore runs at about 40 cycles a second under QEMU while the
> configuration names 50, and `cycles=` in the console counts what happened, not
> what was asked. The law uses the measured period, so the loop converges either
> way; the board of the Sophron demonstration runs the same frames at 50 cycles a
> second with a real USART.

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
