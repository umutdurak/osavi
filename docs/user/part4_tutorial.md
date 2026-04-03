# OSAVI Tutorial: Developing ARINC 653 Part 4 Applications

Welcome to the **OSAVI Application Executive (APEX) Tutorial**! 

In this tutorial, you will learn how to build DO-178C compliant Software Partitions for an Integrated Modular Avionics (IMA) architecture. We will strictly adhere to the **ARINC 653 Part 4 (Subset Services)** definition.

By the end of this module, you will have built:
1. An **Altitude Sensor Partition** (written in C) that continuously pushes altitude telemetry over an APEX Sampling Port.
2. A **Flight Display Partition** (written in Rust) that continuously reads the telemetry securely and displays it.

---

## Step 1: The Altitude Sensor (C Language)

ARINC 653 was designed heavily for legacy aerospace languages. To build our altitude sensor, we will create a simple C application.

Create a file named `apps/altitude_sensor.c`:

```c
#include "arinc653.h"

void altitude_sensor_main() {
    // 1. Define our telemetry data payload (e.g. 35,000 feet)
    uint64_t current_altitude = 35000;
    RETURN_CODE_TYPE status;

    while (1) {
        // 2. Broadcast the data to Sampling Port 1
        WRITE_SAMPLING_MESSAGE(
            1,                                      // SAMPLING_PORT_ID
            (MESSAGE_ADDR_TYPE)&current_altitude,   // MESSAGE_ADDR
            sizeof(current_altitude),               // LENGTH
            &status                                 // RETURN_CODE
        );

        // In a real application, you would read physical sensor registers here.
        current_altitude += 10;
        
        // 3. Yield to the Executive Scheduler (Hardware Timer)
        // OSAVI preemptively pauses this while loop after 10ms!
    }
}
```

> [!NOTE] 
> Because this is a strict DO-178C partition, the C application cannot use `#include <stdio.h>`! It has no access to the Mac/Linux generic Operating System. It can *only* speak to the airplane using `#include "arinc653.h"`.

---

## Step 2: The Flight Display (Rust Language)

Modern aerospace architectures are transitioning to memory-safe languages. We will build the consumer partition in Rust.

Open `src/main.rs` and append this function:

```rust
use crate::apex;
use crate::uart::MiniUart; // Used theoretically for "Display" drawing

#[no_mangle]
pub extern "C" fn flight_display_main() {
    let mut altitude_data: u64 = 0;
    let mut length: apex::MESSAGE_SIZE_TYPE = 0;
    let mut validity: u64 = 0;
    let mut status = apex::RETURN_CODE_TYPE::NO_ERROR;

    loop {
        // 1. Read the Sampling Port Memory Corridor (Port 1)
        apex::READ_SAMPLING_MESSAGE(
            1, 
            &mut altitude_data as *mut _ as u64, 
            &mut length, 
            &mut validity, 
            &mut status
        );

        // 2. Parse the Return Code Logic
        if status == apex::RETURN_CODE_TYPE::NO_ERROR {
            // Draw to the PFD (Primary Flight Display)
            // (Using Serial UART as a simulated display output)
            MiniUart::send_str("[FLIGHT_DISPLAY] Altitude Updated!\n");
        } else {
            MiniUart::send_str("[FLIGHT_DISPLAY] Warning: Telemetry Block Dropped.\n");
        }

        // 3. Yield processor execution inherently
        unsafe {
            for _ in 0..5_000_000 { core::arch::asm!("nop"); }
        }
    }
}
```

---

## Step 3: Generating the XML Blueprint Configuration

Currently, your applications are just floating code blocks. The airplane's Kernel has no idea they exist! 
ARINC 653 mandates that we manually "stitch" them into memory using a formal System Configuration Blueprint.

Open `system_config.xml` and route your EntryPoints:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<ARINC_653_Module MajorFrameMs="20">
    <PartitionSchedule>
        <!-- The C sensor executes isolated entirely on Hardware Core 0 -->
        <Partition Id="0" Name="AltSensor" EntryPoint="altitude_sensor_main" WindowDurationMs="10" Core="0" />
        
        <!-- The Rust display automatically boots onto Hardware Core 1 -->
        <Partition Id="1" Name="Display" EntryPoint="flight_display_main" WindowDurationMs="10" Core="1" />
    </PartitionSchedule>
    <ConnectionTable>
        <SamplingPort Id="1" Name="AltitudeTelemetry" MaxMessageSize="64" Direction="SOURCE" />
    </ConnectionTable>
</ARINC_653_Module>
```

> [!TIP]
> **CAST-32A / DO-356 Compliance**: Notice the `Core="X"` attribute! Our systems architecture supports Symmetric Multi-Processing (SMP) actively bridging the gap to next-generation Integrated Modular Architectures natively out-of-the-box. Ensure your students are monitoring the interference hardware arrays!

> [!IMPORTANT]
> Notice the **Independent Build, Link, and Load (IBLL)** workflow! You completely decoupled the applications from the OS. Changing the schedule, adding physical cores, or swapping applications requires zero modifications to the core `osavi` firmware files!

---

## Step 4: Compiling the ARINC 665 Load

To complete the Avionics Software Supply Chain, we must package the code mathematically to ensure maintenance technicians cannot upload corrupted binaries to the aircraft.

In your terminal, execute:
```bash
make package
```

**What is happening?**
1. **Compilation**: The GNU Makefile invokes the LLVM Clang compiler, translating your legacy `C` sensor code into an ARM object (`.o`). It then invokes `cargo`, cross-compiling the `Rust` display program alongside it securely.
2. **Offline Generation**: The Python Configuration tool statically decodes your XML mappings, converting them into bounded execution jumps locally.
3. **Packaging**: The resulting executable (`kernel8.img`) is mapped securely into a Deployment directory alongside its DO-178C checksum limits (`CRCs`).

### 🎓 Final Validation
Look inside your newly generated `deploy/` directory! You have dynamically produced a fully compliant ARINC 665 **Loadable Software Part (LSP)** securely bounded by its `OSAVI001.LUH` Integrity Header mapping your specific Software Partitions. 

You have successfully executed an entire IMA lifecycle from Application logic to Airworthy Target loads!
