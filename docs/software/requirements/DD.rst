Data Dictionary (DD)
====================

Type definitions used across the ARINC 653 APEX interface and kernel internals.

APEX Return Codes (RETURN_CODE_TYPE)
------------------------------------
* ``NO_ERROR (0)``: Service completed successfully.
* ``NO_ACTION (1)``: Request valid but no action was taken.
* ``NOT_AVAILABLE (2)``: Requested resource not available (e.g., semaphore at zero).
* ``INVALID_PARAM (3)``: Invalid parameter (e.g., port ID out of range).
* ``INVALID_CONFIG (4)``: Configuration error.
* ``INVALID_MODE (5)``: Operation not permitted in current mode.
* ``TIMED_OUT (6)``: Operation timed out.

Operating Modes (OPERATING_MODE_TYPE)
-------------------------------------
* ``IDLE (0)``: Partition is not executing.
* ``COLD_START (1)``: Partition initialization (full reset).
* ``WARM_START (2)``: Partition initialization (partial state preserved).
* ``NORMAL (3)``: Partition is running normally.

Type Aliases
------------
* ``SYSTEM_TIME_TYPE (u64)``: System tick count from the ARM virtual timer counter.
* ``MESSAGE_SIZE_TYPE (u64)``: Size of a sampling port message in bytes.
* ``MESSAGE_ADDR_TYPE (u64)``: Address of a message buffer.
* ``SAMPLING_PORT_ID_TYPE (u64)``: Sampling port identifier (matches XML ConnectionTable).
* ``PROCESS_ID_TYPE (u64)``: Process identifier within a partition.
* ``SEMAPHORE_ID_TYPE (u64)``: Semaphore identifier.

Hardware Constants
------------------
* ``PARTITION_BASE (0x200000)``: Physical base address of partition memory regions.
* ``PARTITION_SIZE (0x200000)``: Size of each partition's memory region (2MB).
* ``MAX_PARTITIONS (8)``: Maximum partitions supported per system.
* ``MAX_PROCESSES_PER_PARTITION (4)``: Maximum processes within one partition.
* ``MAX_SEMAPHORES (16)``: Maximum semaphores in the system.
* ``MAX_SAMPLING_PORTS``: Derived from XML configuration at build time.
