# OSAVI Lab Assignment — Building on an ARINC 653 Kernel

**Course:** Avionics / Safety-Critical Real-Time Systems
**Platform:** OSAVI on QEMU (`raspi3b`) — no hardware required
**Languages:** C and Rust
**Weight:** 3 graded tasks + 1 warm-up

---

## Learning Objectives

By completing this assignment you will be able to:

1. Build and run a bare-metal ARINC 653 kernel and read its boot/scheduling output.
2. Call **APEX Part 4** services from an EL0 partition (time, ports, semaphores, HM).
3. Add a new partition to the system through the **XML configuration** pipeline.
4. Explain and demonstrate the two pillars of ARINC 653 — **spatial** and
   **temporal** partitioning — and the role of the **Health Monitor** in
   fault containment.

---

## Setup

```bash
rustup target add aarch64-unknown-none   # one-time
make qemu                                # build + run (Ctrl-C to quit)
```

The unmodified kernel runs four partitions in a 20 ms major frame. The first pair
is the one you will modify here: a C **altitude sensor** that broadcasts on
Sampling Port 1, and a Rust **flight display** that reads it.

```
[P0:AltSensor]     broadcast ALT=35000 ft -> port 1
[P1:FlightDisplay] received ALT=35000 ft from port 1
...
```

The second pair, **Control** and **Link**, is the flight loop: a control law and
a link that answers a plant on a workstation over the mini UART. It is the
worked example of `docs/user/part4_tutorial.md`, Step 7, and the picture of what
the schedule buys you. Read it, run it (`make hil`), but leave it alone unless an
exercise asks for it.

**Key files you will touch**

| File | What it is |
|------|------------|
| `apps/altitude_sensor.c`   | The C partition (runs at EL0) |
| `src/main.rs`              | Contains `flight_display_main` (the Rust partition) and kernel boot |
| `system_config.xml`        | Declares partitions, time windows, and sampling ports |
| `src/apex.rs`              | Rust APEX wrappers (the SVC calls) |
| `include/arinc653.h`       | C APEX declarations |

**Tip:** the Makefile does not track Rust source changes automatically. Always
build with `make clean && make qemu` when you edit `.rs` files.

---

## Lab 0 — Orientation (warm-up, ungraded)

Run `make qemu` and answer briefly in your report:

1. At which **Exception Level** does the kernel run? At which level do partitions
   run? (Hint: `src/boot.s`, `src/exception.s`.)
2. How does a partition ask the kernel to do something it is not privileged to
   do (e.g. print a string)? Name the instruction.
3. The flight display only prints when the altitude **changes**, yet it reads the
   port far more often. What property of a **sampling port** (vs. a queuing port)
   does this illustrate?

---

## Lab 1 — Timestamped Telemetry *(Easy, 25%)*

**Goal:** Use the `GET_TIME` APEX service to add a timestamp to each reading.

**Task:** Modify `flight_display_main` in `src/main.rs` so that every time it
prints a new altitude, it also prints the current system time obtained from the
kernel via `GET_TIME`.

The Rust wrapper is:

```rust
let mut now: apex::SYSTEM_TIME_TYPE = 0;
let mut rc = apex::RETURN_CODE_TYPE::NO_ERROR;
apex::GET_TIME(&mut now, &mut rc);
```

**Expected output (example):**

```
[P1:FlightDisplay] received ALT=35100 ft from port 1  (t=4180293 ticks)
```

**Deliverables**
- Your modified `src/main.rs`.
- A screenshot or paste of ~10 lines of output showing the timestamp advancing.
- One sentence: is `GET_TIME` reading wall-clock time or a free-running counter?

**Grading**
| Criterion | Pts |
|-----------|-----|
| `GET_TIME` called correctly via the APEX wrapper | 10 |
| Timestamp printed alongside each new altitude | 10 |
| Report question answered | 5 |

---

## Lab 2 — Add a Third Partition *(Medium, 35%)*

**Goal:** Extend the system configuration with a new partition and a new
sampling port, exercising the full XML → kernel pipeline.

**Task:** Add a Rust partition **`CabinPressure`** that broadcasts a simulated
cabin pressure (start at 780 hPa, decrease by 1 hPa each cycle) on a **new
Sampling Port 2**. Then extend `flight_display_main` to also read Port 2 and
display both altitude and cabin pressure.

**Steps**

1. In `src/main.rs`, add a new partition function:
   ```rust
   #[cfg(not(feature = "conformity_tests"))]
   #[no_mangle]
   pub extern "C" fn cabin_pressure_main() {
       let mut hpa: u64 = 780;
       let mut rc = apex::RETURN_CODE_TYPE::NO_ERROR;
       loop {
           apex::WRITE_SAMPLING_MESSAGE(2, &hpa as *const _ as u64, 8, &mut rc);
           // ... print, then decrement, then burn time ...
       }
   }
   ```
2. In `system_config.xml`, declare the new partition and the new port:
   ```xml
   <Partition Id="2" Name="CabinPressure" EntryPoint="cabin_pressure_main"
              WindowDurationMs="10" Core="0" />
   ...
   <SamplingPort Id="2" Name="CabinPressure" MaxMessageSize="64" Direction="SOURCE" />
   ```
   The XML compiler (`tools/xml_compiler.py`, run automatically by `make`)
   regenerates `src/config_gen.rs` and sizes the port table for you.
3. Rebuild: `make clean && make qemu`.

**Expected output (example):**

```
[P2:CabinPressure] broadcast PRESS=779 hPa -> port 2
[P1:FlightDisplay] ALT=35400 ft | PRESS=779 hPa
```

**Deliverables**
- `src/main.rs`, `system_config.xml`.
- Output showing all three partitions active and both values flowing.
- One paragraph: with three 10 ms windows, what is the **major frame** length,
  and how often does each partition run?

**Grading**
| Criterion | Pts |
|-----------|-----|
| New partition declared in XML and scheduled | 10 |
| New sampling port created and written | 10 |
| Flight display reads and shows both ports | 10 |
| Major-frame reasoning correct | 5 |

---

## Lab 3 — Health Monitoring & Fault Containment *(Hard, 40%)*

**Goal:** Demonstrate that a misbehaving partition is detected, contained, and
isolated — the central safety promise of ARINC 653.

### Part A — Graceful application error (15%)

Use `REPORT_APPLICATION_MESSAGE` to have a partition voluntarily report an error
to the Health Monitor when an out-of-range value is detected. For example, in
your `CabinPressure` (or the flight display), if pressure drops below 700 hPa,
report it:

```rust
let mut rc = apex::RETURN_CODE_TYPE::NO_ERROR;
apex::REPORT_APPLICATION_MESSAGE(0xCABB, &mut rc);
```

Show the kernel's `[HM] Application error ...` line in your output. The partition
should **keep running** after a reported message (graceful path).

### Part B — Kernel-detected fault & containment (25%)

Make the flight display partition perform an **illegal APEX request** (an
undefined service number) after a few readings, and observe that the Health
Monitor **suspends only that partition** while the others continue.

```rust
// A deliberately invalid service number (valid services are 1..=14)
unsafe { core::arch::asm!("svc #0", in("x0") 200u64); }
```

**Expected output:**

```
[P1:FlightDisplay] received ALT=35400 ft from port 1

!! [HM] FAULT IN PARTITION B !!
[HM] Syndrome: Illegal Request (Invalid Syscall)
[HM] Action: Partition suspended.

[P0:AltSensor] broadcast ALT=35500 ft -> port 1   <-- still running!
[P0:AltSensor] broadcast ALT=35600 ft -> port 1
```

**Deliverables**
- Modified partition source.
- Output showing: (A) the application-message line with the partition surviving,
  and (B) the fault, the suspension, and the **other partition continuing**.
- Half a page: explain *spatial* vs *temporal* containment, and which one this
  experiment demonstrates. What would the other look like? (Hint: see the
  commented-out `SCTLR_EL1.M` enable in `src/mmu.rs`.)

**Grading**
| Criterion | Pts |
|-----------|-----|
| Part A: application message reported, partition survives | 15 |
| Part B: illegal request triggers HM fault | 10 |
| Part B: faulting partition suspended, others keep running | 10 |
| Written explanation of containment | 5 |

---

## Bonus — Shrink the Window *(optional, +5%)*

`system_config.xml` gives the Link partition 12 ms and the control partition 6,
and the link listens for its answer for 9 ms (`POLL_WINDOW_NS` in
`src/hil/mod.rs`). Change the Link window to 8 ms, rebuild, and run `make hil`
for thirty seconds.

Answer in your report:

1. What do the counters of the module say now (`frames=`, `resync=`) and what
   does `mode=` report? Which partition is losing what?
2. Why is the answer not simply "the plant is too slow"? (It steps every 5 ms.)
3. Which numbers of the geometry have to agree for the loop to work, and which
   of them can the kernel enforce for you?

Restore the file, rebuild, and show that the loop is whole again.

---

## Bonus — Real Spatial Isolation *(optional, +10%)*

The kernel builds per-partition page tables (`src/mmu.rs`) but does **not** yet
enable MMU enforcement (`SCTLR_EL1.M`), so the spatial barrier is configured but
not active. Enable it (handle cache maintenance and the EL1 mapping carefully),
then write a partition that reads another partition's memory region and show the
Health Monitor catching a **Memory Access Violation** (a Data Abort) instead of
an illegal request. Document what you changed and why.

> This is genuinely hard and platform-sensitive — partial progress with a clear
> writeup of where you got stuck earns credit.

---

## Submission

Submit a single archive or repository containing:

- All modified source files.
- A `REPORT.md` (or PDF) with the requested outputs and written answers.
- A note of any AI assistance used, per course policy.

**Reproducibility is graded:** your `make clean && make qemu` must build and run
the behavior you describe.
