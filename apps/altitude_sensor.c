/*
 * Altitude Sensor Partition  (ARINC 653 Application, EL0)
 *
 * Simulates a barometric altitude sensor.  Each scheduling window it
 * broadcasts the current altitude over Sampling Port 1 and prints a
 * status line via the DEBUG_PRINT APEX service.
 *
 * This partition runs at EL0 (unprivileged).  It has no direct access
 * to UART, GPIO, or kernel memory.  All I/O goes through APEX SVCs.
 */
#include "arinc653.h"

/* Simple integer-to-decimal helper (no libc available at EL0). */
static void print_u64(uint64_t n) {
    if (n == 0) { DEBUG_PRINT("0"); return; }
    char buf[20];
    int pos = 20;
    while (n > 0) { buf[--pos] = '0' + (n % 10); n /= 10; }
    /* Pass as pointer + length via inline SVC — abuse DEBUG_PRINT's str path */
    for (int i = pos; i < 20; i++) {
        char tmp[2] = { buf[i], '\0' };
        DEBUG_PRINT(tmp);
    }
}

void altitude_sensor_main(void) {
    uint64_t altitude = 35000;   /* initial cruise altitude in feet */
    RETURN_CODE_TYPE status;
    uint64_t cycle = 0;

    DEBUG_PRINT("[P0:AltSensor] NORMAL mode. Broadcasting on port 1.\n");

    while (1) {
        /* Write altitude to Sampling Port 1 */
        WRITE_SAMPLING_MESSAGE(1,
            (MESSAGE_ADDR_TYPE)&altitude,
            sizeof(altitude),
            &status);

        /* Report each new broadcast */
        DEBUG_PRINT("[P0:AltSensor] broadcast ALT=");
        print_u64(altitude);
        DEBUG_PRINT(" ft -> port 1\n");

        /* Simulate sensor drift: +100 ft per broadcast */
        altitude += 100;
        cycle++;

        /* Burn time so the demo is human-readable (the scheduler still
           preempts us at the end of our 10ms window regardless). */
        for (volatile int i = 0; i < 4000000; i++) {}
    }
}
