// AUTO-GENERATED from system_config.xml
// Do not edit manually.

use crate::sched;

#[cfg(not(feature = "conformity_tests"))]
pub fn load_xml_partitions() {
    // AltSensor on Core 0, 1ms window
    sched::add_partition(0, 0, crate::c_partitions::altitude_sensor_trampoline, 1);
    // FlightDisplay on Core 0, 1ms window
    sched::add_partition(0, 1, crate::flight_display_main, 1);
    // Control on Core 0, 6ms window
    sched::add_partition(0, 2, crate::hil::control_partition, 6);
    // Link on Core 0, 12ms window
    sched::add_partition(0, 3, crate::hil::link_partition, 12);
}

pub const MAX_SAMPLING_PORTS: usize = 11;
