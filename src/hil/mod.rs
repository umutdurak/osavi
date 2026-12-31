//! The hardware-in-the-loop demonstration: two partitions that close a loop with
//! a plant on a workstation.
//!
//! The board of the Sophron demonstration closes the same loop with four tasks of
//! one process, a manifest, and the scheduler of an RTOS. Here the loop is closed
//! by two **partitions** of an ARINC 653 module, and the difference is the point
//! of the exercise: the two halves of the control loop no longer share an
//! address space, so they can only reach each other through sampling ports, and
//! they no longer share a schedule, so each of them gets its window.
//!
//! ```text
//!   window:   Control                          Link
//!             6 ms                             12 ms
//!             |                                 |
//!             |  ports 6, 7, 8  (the state)     |
//!             |<--------------------------------|
//!             |  ports 9, 10    (elevation, mode)
//!             |-------------------------------->|
//!             |                                 |  frames
//!             |                                 |<---------> plant
//!   --- one major frame of 20 ms -----------------------------------------------
//! ```
//!
//! The remaining two milliseconds of the major frame belong to the pair of the
//! tutorial, the C altitude sensor and the Rust flight display on port 1.
//!
//! The rotation is the whole geometry: the **link** partition sends the command
//! of the control partition and listens for the answer in its own window; the
//! **control** partition runs the altitude-hold law in the next major frame, on
//! the state that the link published. One exchange per major frame, and the
//! major frame is the period of the loop.
//!
//! The four signals of the plan cross the two boundaries differently on purpose:
//!
//! * `elevator_deg` and `mode` go through sampling ports, because a partition
//!   may not write the memory of another one;
//! * the state of the plant goes through the same ports, in the other direction;
//! * the frames go through the kernel's link service, because a partition may
//!   not touch the UART.
//!
//! Nothing here knows about time windows: a partition runs until the timer takes
//! the processor away, and a partition that has finished waits for that timer.
//! The period of the law comes from the clock (`apex::now`), not from a constant,
//! so the law follows the schedule instead of assuming it.

pub mod frame;
pub mod law;

use crate::apex;
use crate::sampling::SamplingPort;
use frame::{Decoder, Frame, KIND_STATE, LEN_MAX};
use law::{AltitudeHold, DEFAULT_TARGET_FT, ELEVATOR_LIMIT_DEG, NEUTRAL_ELEVATOR_DEG};

/// The sampling port that carries the altitude of the plant, in feet.
///
/// The loop starts at port 6 and leaves the first ports to the exercises of the
/// course: port 1 is the altitude of the sensor partition and port 2 is the
/// cabin pressure that Lab 2 adds.
pub const PORT_ALTITUDE: u64 = 6;
/// The sampling port that carries the vertical speed of the plant, in feet per minute.
pub const PORT_VS: u64 = 7;
/// The sampling port that carries the system time of the last whole state frame.
pub const PORT_STATE_TIME: u64 = 8;
/// The sampling port that carries the elevator command, in degrees.
pub const PORT_ELEVATOR: u64 = 9;
/// The sampling port that carries the mode of the target: 0 fresh, 1 stale.
pub const PORT_MODE: u64 = 10;

/// The major frame of the schedule, in nanoseconds: the period of the loop.
pub const LOOP_PERIOD_NS: u64 = 20_000_000;
/// How long the link partition listens for the answer, in nanoseconds. It has to
/// fit in its window with room for the frame it writes: twelve milliseconds of
/// window carry a request, five milliseconds of plant and one answer.
pub const POLL_WINDOW_NS: u64 = 9_000_000;
/// A state older than this is not a state to fly by, in nanoseconds.
pub const STALE_NS: u64 = 500_000_000;
/// The throttle of the demonstration: the plant is a model of an aircraft on an
/// approach, and the loop controls the elevator only.
pub const THROTTLE: f32 = 0.62;
/// The mode of a target that flies by a fresh state.
pub const MODE_NOMINAL: u32 = 0;
/// The mode of a target that has stopped hearing the plant.
pub const MODE_STALE: u32 = 1;
/// The cycles between two lines of the console of the link partition.
const REPORT_EVERY: u32 = 50;

/// The poll window has to fit in the period of the loop, and the schedule is
/// built from the same number: a window longer than the loop is a loop that
/// cannot work.
const _: () = assert!(POLL_WINDOW_NS < LOOP_PERIOD_NS);

/// Waits for the timer that ends the window of this partition.
///
/// A partition that has done its work has nothing to do until the timer hands
/// the processor to the next one: `wfi` at EL0 sleeps until an interrupt, and the
/// only interrupt of this module is the timer of the scheduler. It is the
/// partition's own way of saying "I am done with this window", and it costs
/// nothing instead of a spin that burns the window that the schedule gave to
/// somebody else.
fn wait_for_window_end() {
    unsafe { core::arch::asm!("wfi") };
}

/// The control partition: the altitude-hold law, one step per major frame.
#[no_mangle]
pub extern "C" fn control_partition() {
    let altitude = SamplingPort::<f32>::new(PORT_ALTITUDE);
    let vs = SamplingPort::<f32>::new(PORT_VS);
    let state_time = SamplingPort::<u64>::new(PORT_STATE_TIME);
    let elevator = SamplingPort::<f32>::new(PORT_ELEVATOR);
    let mode = SamplingPort::<u32>::new(PORT_MODE);

    let mut law = AltitudeHold::new();
    let mut last = apex::now();
    let mut steps: u32 = 0;

    apex::DEBUG_PRINT("[Control] altitude hold: target ");
    apex::debug_print_f32(DEFAULT_TARGET_FT, 0);
    apex::DEBUG_PRINT(" ft, elevator limit ");
    apex::debug_print_f32(ELEVATOR_LIMIT_DEG, 0);
    apex::DEBUG_PRINT(" deg\n");

    loop {
        // The period is measured, not assumed: the law advances its integral by
        // the time that the schedule actually gave it.
        let now = apex::now();
        let dt_s = (now.saturating_sub(last)) as f32 / 1e9;
        last = now;

        // A state is fresh when the link partition published the time of the
        // frame that it came from and that frame is young enough. A port that
        // nobody wrote is not a state: the validity of the port says so and
        // `read` gives None.
        let fresh = match state_time.read() {
            Ok(Some(written)) => now.saturating_sub(written) < STALE_NS,
            _ => false,
        };

        let altitude_ft = altitude.read().ok().flatten();
        let vs_fpm = vs.read().ok().flatten();

        let command = match (fresh, altitude_ft, vs_fpm) {
            (true, Some(altitude_ft), Some(vs_fpm)) => {
                law.step(altitude_ft, vs_fpm, DEFAULT_TARGET_FT, dt_s)
            }
            _ => {
            // No state to fly by: forget the integral and hold the elevator
            // neutral, and say so in the mode, because a target that cannot say
            // that it is stale is a target that a student cannot tell from a
            // healthy one.
                law.reset();
                NEUTRAL_ELEVATOR_DEG
            }
        };

        // The first steps of the law, for the console: the inputs, the period
        // that the schedule gave, and the command that came out. Three lines are
        // enough to see the law work, and a demonstration that prints every step
        // would be a demonstration that polls the console instead of the wire.
        if steps < 3 {
            apex::DEBUG_PRINT("[Control] alt=");
            apex::debug_print_f32(altitude_ft.unwrap_or(f32::NAN), 1);
            apex::DEBUG_PRINT(" vs=");
            apex::debug_print_f32(vs_fpm.unwrap_or(f32::NAN), 0);
            apex::DEBUG_PRINT(" dt=");
            apex::debug_print_f32(dt_s * 1000.0, 2);
            apex::DEBUG_PRINT(" ms -> elev=");
            apex::debug_print_f32(command, 2);
            apex::DEBUG_PRINT(fresh_mode(fresh));
            steps += 1;
        }

        let _ = elevator.write(command);
        let _ = mode.write(if fresh { MODE_NOMINAL } else { MODE_STALE });

        wait_for_window_end();
    }
}

/// The tail of the line of the console of the control partition.
fn fresh_mode(fresh: bool) -> &'static str {
    if fresh {
        " mode=0\n"
    } else {
        " mode=1 (stale)\n"
    }
}

/// The link partition: the wire, the frames, and the freshness of the state.
#[no_mangle]
pub extern "C" fn link_partition() {
    let altitude = SamplingPort::<f32>::new(PORT_ALTITUDE);
    let vs = SamplingPort::<f32>::new(PORT_VS);
    let state_time = SamplingPort::<u64>::new(PORT_STATE_TIME);
    let elevator = SamplingPort::<f32>::new(PORT_ELEVATOR);
    let mode = SamplingPort::<u32>::new(PORT_MODE);

    let mut decoder = Decoder::new();
    let mut seq: u32 = 0;
    let mut bytes = [0u8; LEN_MAX];
    let mut chunk = [0u8; 32];
    let mut cycles: u32 = 0;

    apex::DEBUG_PRINT("[Link] mini UART, 115200 baud, the frames of avio-hil\n");

    loop {
        // 1. The command of the control partition goes out as one frame. The
        //    link reads the ports and nothing else: it does not know the law, and
        //    the law does not know the frame.
        let mut out = Frame::new(seq, (apex::now() / 1_000) as u32, KIND_STATE);
        out.push(elevator.read_or(NEUTRAL_ELEVATOR_DEG));
        out.push(THROTTLE);
        out.push(mode.read_or(MODE_STALE) as f32);
        seq = seq.wrapping_add(1);
        if let Some(length) = out.encode(&mut bytes) {
            let _ = apex::link_write(&bytes[..length]);
        }

        // 2. The answer, until the end of the poll window. The plant answers the
        //    frame that it heard, in its next step, so the answer arrives within
        //    one step of the plant (five milliseconds) of the request.
        let deadline = apex::now() + POLL_WINDOW_NS;
        let mut heard = false;
        while apex::now() < deadline {
            let (count, _) = apex::link_read(&mut chunk);
            for index in 0..count {
                if let Some(state) = decoder.push(chunk[index]) {
                    if state.count >= 2 {
                        let _ = altitude.write(state.values[0]);
                        let _ = vs.write(state.values[1]);
                    }
                    // The time of the frame, on the clock of the module: the
                    // control partition ages the state against its own clock.
                    let _ = state_time.write(apex::now());
                    heard = true;
                }
            }
            if heard {
                break;
            }
        }

        // 3. One line per second, after the state is published: the console is
        //    charged to the rest of the window, never to the poll.
        cycles = cycles.wrapping_add(1);
        if cycles % REPORT_EVERY == 0 {
            report(&decoder, cycles, &altitude, &vs, &elevator, &mode);
        }

        wait_for_window_end();
    }
}

/// One line of the console of the link partition: what the loop did in a second.
fn report(
    decoder: &Decoder,
    cycles: u32,
    altitude: &SamplingPort<f32>,
    vs: &SamplingPort<f32>,
    elevator: &SamplingPort<f32>,
    mode: &SamplingPort<u32>,
) {
    apex::DEBUG_PRINT("[Link] cycles=");
    apex::debug_print_u64(u64::from(cycles));
    apex::DEBUG_PRINT(" frames=");
    apex::debug_print_u64(u64::from(decoder.frames));
    apex::DEBUG_PRINT(" crc=");
    apex::debug_print_u64(u64::from(decoder.crc_errors));
    apex::DEBUG_PRINT(" resync=");
    apex::debug_print_u64(u64::from(decoder.resyncs));
    apex::DEBUG_PRINT(" alt=");
    apex::debug_print_f32(altitude.read_or(f32::NAN), 1);
    apex::DEBUG_PRINT(" vs=");
    apex::debug_print_f32(vs.read_or(f32::NAN), 0);
    apex::DEBUG_PRINT(" elev=");
    apex::debug_print_f32(elevator.read_or(f32::NAN), 2);
    apex::DEBUG_PRINT(" mode=");
    apex::debug_print_u64(u64::from(mode.read_or(MODE_STALE)));
    apex::DEBUG_PRINT("\n");
}
