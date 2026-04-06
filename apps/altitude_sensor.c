#include "arinc653.h"

/*
 * Altitude Sensor Partition (ARINC 653 Application)
 *
 * Simulates a barometric altitude sensor. Reads the "current altitude"
 * and broadcasts it over Sampling Port 1 every scheduling window.
 *
 * This code runs at EL0 (unprivileged). It cannot access UART, GPIO,
 * or any kernel memory directly — all interaction with the outside
 * world goes through APEX services (SVC traps to the kernel).
 */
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

        /* Simulate sensor drift: altitude increases by 10 feet per cycle */
        current_altitude += 10;

        /* Yield: the ARINC 653 scheduler preempts this partition
           at the end of its time window (10ms). The NOP loop
           simulates sensor read latency within the window. */
        for (volatile int i = 0; i < 100000; i++) {}
    }
}
