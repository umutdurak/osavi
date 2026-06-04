// AUTO-GENERATED from system_config.xml
// Do not edit manually.

use crate::sched;

#[cfg(not(feature = "conformity_tests"))]
pub fn load_xml_partitions() {
    // AltSensor on Core 0, 10ms window
    sched::add_partition(0, 0, crate::c_partitions::altitude_sensor_trampoline, 10);
    // FlightDisplay on Core 0, 10ms window
    sched::add_partition(0, 1, crate::flight_display_main, 10);
}

pub const MAX_SAMPLING_PORTS: usize = 2;
