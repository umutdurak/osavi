# OSAVI Tutorial: Developing ARINC 653 Part 4 Applications

Welcome to the OSAVI Application Executive (APEX) Tutorial.

In this tutorial, you will build two isolated software partitions for an Integrated Modular Avionics (IMA) architecture, following the ARINC 653 Part 4 (Subset Services) API. By the end, you will have:

1. An **Altitude Sensor Partition** (C) that broadcasts telemetry over a Sampling Port.
2. A **Flight Display Partition** (Rust) that reads the telemetry and displays it.

Both partitions run at EL0 (unprivileged) with full spatial and temporal isolation enforced by the OSAVI kernel.

---

## Core Software vs Application Software (DO-297)

Before writing application code, it helps to understand the boundary.

**Core software** (OSAVI kernel, `src/`) is the platform. It:
- Boots the hardware and drops to EL1 (kernel mode)
- Enforces **spatial isolation** via per-partition MMU page tables
- Enforces **temporal isolation** via time-window scheduling
- Provides **APEX services** through SVC traps (14 services)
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

## What's Next

This tutorial covers a **single IMA module** (one Raspberry Pi running the OSAVI kernel). In a real aircraft, multiple modules communicate over an AFDX network (ARINC 664).

For multi-module IMA with distributed partitions, AFDX networking, and domain-specific applications (landing gear, fuel management, environmental control), see the companion project **Avio23**.
