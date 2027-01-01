# OSAVI Tutorial: Developing ARINC 653 Part 4 Applications

Welcome to the OSAVI Application Executive (APEX) Tutorial.

In this tutorial, you will build two isolated software partitions for an Integrated Modular Avionics (IMA) architecture, following the ARINC 653 Part 4 (Subset Services) API. By the end, you will have:

1. An **Altitude Sensor Partition** (C) that broadcasts telemetry over a Sampling Port.
2. A **Flight Display Partition** (Rust) that reads the telemetry and displays it.

Both partitions run at EL0 (unprivileged) with full spatial and temporal isolation enforced by the OSAVI kernel.

The image of the repository boots four partitions, not two: the pair of this
tutorial (one millisecond each), and the pair of the flight loop — a control law
and a link — which Step 7 adds. The tutorial builds the first pair because it is
the clearest example of a sampling port; the second pair is what a demonstration
needs when the plant is a real simulation on a workstation.

---

## Core Software vs Application Software (DO-297)

Before writing application code, it helps to understand the boundary.

**Core software** (OSAVI kernel, `src/`) is the platform. It:
- Boots the hardware and drops to EL1 (kernel mode)
- Enforces **spatial isolation** via per-partition MMU page tables
- Enforces **temporal isolation** via time-window scheduling
- Provides **APEX services** through SVC traps (14 ARINC 653 services, plus the console and the two services of the link)
- Manages **health monitoring** (fault detection, partition suspension)
- Loads configuration from XML at build time

Core software is certified once per platform.

**Application software** (`apps/`, Rust partitions in `src/main.rs`) is the functional code. It:
- Runs at EL0 (unprivileged) inside an isolated partition
- Cannot access UART, GPIO, kernel memory, or other partitions' memory
- Communicates only through APEX services (system calls)
- Is certified independently per function

This separation is the essence of DO-297 Integrated Modular Avionics: the platform provides robust partitioning so that applications of different criticality levels can safely share the same hardware.

---

## Step 1: The Altitude Sensor (C Language)

ARINC 653 was designed for legacy aerospace languages. Create `apps/altitude_sensor.c`:

```c
#include "arinc653.h"

void altitude_sensor_main() {
    uint64_t current_altitude = 35000;  /* feet */
    RETURN_CODE_TYPE status;

    while (1) {
        /* Broadcast altitude to Sampling Port 1 */
        WRITE_SAMPLING_MESSAGE(
            1,                                      /* port ID */
            (MESSAGE_ADDR_TYPE)&current_altitude,   /* message address */
            sizeof(current_altitude),               /* length */
            &status                                 /* return code */
        );

        /* Simulate sensor drift */
        current_altitude += 10;

        /* The ARINC 653 scheduler preempts this partition
           at the end of its 10ms time window. */
        for (volatile int i = 0; i < 100000; i++) {}
    }
}
```

> **Note:** This partition cannot use `#include <stdio.h>`. It has no access to any general-purpose OS. It can only interact with the aircraft through `#include "arinc653.h"`.

---

## Step 2: The Flight Display (Rust Language)

Modern aerospace architectures are adopting memory-safe languages. The consumer partition is written in Rust (in `src/main.rs`):

```rust
#[no_mangle]
pub extern "C" fn flight_display_main() {
    let mut altitude: u64 = 0;
    let mut len: apex::MESSAGE_SIZE_TYPE = 0;
    let mut valid: u64 = 0;
    let mut status = apex::RETURN_CODE_TYPE::NO_ERROR;

    loop {
        apex::READ_SAMPLING_MESSAGE(
            1,
            &mut altitude as *mut _ as u64,
            &mut len,
            &mut valid,
            &mut status,
        );

        if valid == 1 {
            apex::DEBUG_PRINT("[PFD] Altitude updated.\n");
        }

        unsafe { for _ in 0..100_000u64 { core::arch::asm!("nop"); } }
    }
}
```

The `DEBUG_PRINT` service is an SVC trap to the kernel, which owns the UART. Partitions cannot write to UART directly because MMIO memory is mapped as EL1-only in the partition's page tables.

---

## Step 3: The XML System Configuration

ARINC 653 mandates that partitions are bound to the schedule at integration time, not at compile time. Edit `system_config.xml`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<ARINC_653_Module MajorFrameMs="20">
    <PartitionSchedule>
        <Partition Id="0" Name="AltSensor"
                   EntryPoint="c_partitions::altitude_sensor_trampoline"
                   WindowDurationMs="10" Core="0" />
        <Partition Id="1" Name="FlightDisplay"
                   EntryPoint="flight_display_main"
                   WindowDurationMs="10" Core="1" />
    </PartitionSchedule>
    <ConnectionTable>
        <SamplingPort Id="1" Name="AltitudeTelemetry"
                      MaxMessageSize="64" Direction="SOURCE" />
    </ConnectionTable>
</ARINC_653_Module>
```

Key observations:
- **MajorFrameMs="20"**: The full schedule repeats every 20ms.
- **WindowDurationMs="10"**: Each partition gets a guaranteed 10ms CPU budget per major frame.
- **Core="0"/"1"**: Partitions are pinned to specific hardware cores (CAST-32A compliance).
- **ConnectionTable**: Defines the sampling ports available for inter-partition communication.

> **IBLL (Independent Build, Link, and Load):** Changing the schedule, adding partitions, or swapping applications requires zero modifications to the kernel source. Only the XML changes.

---

## Step 4: Building and Running

```bash
# Build the kernel image (compiles C apps, generates config, links everything)
make

# Run in QEMU emulator
make qemu

# Package as ARINC 665 Loadable Software Part (LSP)
make package

# Flash to Raspberry Pi Zero 2 W SD card
make flash
```

**What happens during `make`:**

1. **Clang** compiles the C altitude sensor to an ARM object file (`apps/altitude_sensor.o`).
2. **xml_compiler.py** parses `system_config.xml` and generates `src/config_gen.rs` with the partition schedule and port configuration.
3. **Cargo** cross-compiles the Rust kernel and links in the C object files.
4. **llvm-objcopy** extracts the raw binary (`kernel8.img`).

**What happens during `make package`:**

The ARINC 665 packager creates a Loadable Software Part (LSP) in the `deploy/` directory:
- `OSAVI001.LUP` — the kernel binary
- `OSAVI001.LUS` — the XML system configuration
- `OSAVI001.LUH` — integrity header with CRC-32 checksums

---

## Step 5: Understanding the APEX Services

OSAVI implements 14 APEX Part 4 services, all accessible via SVC system calls:

| # | Service | Category |
|---|---------|----------|
| 1 | WRITE_SAMPLING_MESSAGE | Inter-partition communication |
| 2 | READ_SAMPLING_MESSAGE | Inter-partition communication |
| 3 | GET_PARTITION_STATUS | Partition management |
| 4 | SET_PARTITION_MODE | Partition management |
| 5 | CREATE_PROCESS | Process management |
| 6 | START | Process management |
| 7 | GET_MY_ID | Process management |
| 8 | GET_TIME | Time management |
| 9 | TIMED_WAIT | Time management |
| 11 | CREATE_SEMAPHORE | Intra-partition synchronization |
| 12 | WAIT_SEMAPHORE | Intra-partition synchronization |
| 13 | SIGNAL_SEMAPHORE | Intra-partition synchronization |
| 14 | REPORT_APPLICATION_MESSAGE | Health monitoring |

All of these are defined in `include/arinc653.h` (for C) and `src/apex.rs` (for Rust).

Service 10 is not in the table because it is not ARINC 653: it is
`DEBUG_PRINT`, the console of the kernel, and it exists for the same reason as
every other service — a partition may not touch the UART. The link of Step 7
adds two more services of the same kind, because ARINC 653 Part 4 has no service
that carries a byte stream to a plant outside the module.

---

## Step 6: Running the Conformity Tests

OSAVI includes DO-178C Requirements-Based Tests (RBT) that verify the kernel against its high-level requirements:

```bash
cargo build --release --features conformity_tests
```

This replaces the application partitions with test partitions that verify:
- Sampling port read/write operations (OSAVI-PORT-200, OSAVI-PORT-201)
- Health monitor fault injection (OSAVI-HM-100, OSAVI-HM-101)
- Hardware initialization (OSAVI-HLR-001 through OSAVI-HLR-022)

Each test prints its DO-178C requirement UID for traceability.

---

## Step 7: Close a loop with a plant

The two partitions of this tutorial talk in one direction: the sensor writes, the
display reads. A flight loop needs both directions, and it needs the two halves
to be in **different partitions**, because that is what makes the boundaries of
the module the interesting part.

The repository therefore boots two more partitions, declared in the same
`system_config.xml`:

| Window | Partition | What it does |
|--------|-----------|--------------|
| 1 ms | AltSensor | writes the altitude of the sensor to port 1 |
| 1 ms | FlightDisplay | reads port 1 and prints it |
| 6 ms | Control | reads the state from ports 6-8, runs the law, writes ports 9-10 |
| 12 ms | Link | writes the command frame, listens for the answer, publishes the state |

The four windows add up to the major frame of 20 ms, and the major frame is the
period of the loop. The **control** partition runs an altitude-hold law in
floating point; the **link** partition owns the mini UART. The rotation is the
whole geometry: the link sends what the control wrote in the previous frame, the
plant answers in its next step, and the control flies by that state in the next
major frame.

```text
  window:   Control                          Link
            6 ms                            12 ms
            |                                |
            |  ports 6, 7, 8  (the state)    |
            |<-------------------------------|
            |  ports 9, 10    (elevator, mode)
            |------------------------------->|
            |                                |  frames
            |                                |<--------> plant
  --- one major frame of 20 ms ----------------------------------------------
```

Two things are worth noticing, because they are the lesson of the exercise:

* The signals cross as **sampling ports** (one 64-bit word each today), so the
  two partitions never share a byte of memory. A port is a *state*, not a
  message: the control partition always reads the latest one, and the validity
  of the port says whether anybody has written it at all.
* The frames cross as a **kernel service**. A partition may not touch the UART,
  so services 15 `LINK_WRITE` and 16 `LINK_READ` sit beside `DEBUG_PRINT`, and
  `src/link.rs` owns the device. A read never blocks: the partition decides how
  long it listens, and a partition that blocks in the kernel is a partition that
  holds the module.

The state arrives as three ports (`altitude_ft`, `vs_fpm`, and the system time
of the frame), and the command leaves as two (`elevator_deg`, `mode`). The mode
is the target's own report on itself: 0 while it flies by a state younger than
500 ms, 1 when it does not, and in that case the elevator returns to neutral.

The frames are the frames of the [avio-hil](https://github.com/umutdurak/avio-hil)
project, byte for byte: magic `A6 53`, version, kind, sequence, time, f32
signals and a CRC-16/CCITT-FALSE. The same plant, with the same frames, flies
the Nucleo-144 board of the Sophron demonstration, which is the point: the
simulation does not know which operating system is on the other end of the wire.

Run the loop with the plant of the framework
[r-sim](https://github.com/umutdurak/r-sim) on the other end of a
pseudo-terminal:

```bash
make        # build kernel8.img
make hil    # close the loop for sixty seconds; prints what each end saw
```

`tools/hil_qemu.py` is the bench itself: it starts QEMU with the console on a
file and the mini UART on a pseudo-terminal, starts the plant of
[r-sim](https://github.com/umutdurak/r-sim) on the other end of that terminal,
and prints the verdict. `--seconds`, `--rate` and `--keep` change the length, the
rate of the plant and whether the run directory survives.

The two ends of the bench are not part of this repository. `make hil` runs
`tools/bootstrap.py` first, which clones `r-sim` and `avio-hil` into sibling
directories when they are missing and builds both; `make deps` does that step
alone. A checkout that keeps them somewhere else passes `--r-sim` and
`--plant-project` to the bench instead.

The bench prints the plant's view (the altitude, the frames, the line age) and
the module's console. A passing run looks like this:

```
altitude: 1000 ft -> 1050 ft (target 1050), band 1000..1050 ft over 24000 steps
link: mode 0 at 80 % of the run (0 holds, 1 is stale), line age 4.6 ms, 1958 frames, 0 faults
hil PASS

[Link] cycles=2350 frames=2309 crc=0 resync=0 alt=1050.1 vs=-1 elev=-0.04 mode=0
```

> **QEMU and the clock.** A window is armed with the generic timer and QEMU
> delivers it while the partition is idle, a couple of milliseconds late. The
> loop therefore runs at about 40 cycles a second under QEMU while the
> configuration names 50, and `cycles=` counts what happened, not what was asked.
> The law measures its own period with the APEX time service instead of assuming
> it, so the loop converges either way. The board of the Sophron demonstration
> runs the same frames at 50 cycles a second with a real USART.

## What's Next

This tutorial covers a **single IMA module** (one Raspberry Pi running the OSAVI kernel). In a real aircraft, multiple modules communicate over an AFDX network (ARINC 664).

For multi-module IMA with distributed partitions, AFDX networking, and domain-specific applications (landing gear, fuel management, environmental control), see the companion project **Avio23**.
