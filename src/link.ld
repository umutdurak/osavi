ENTRY(_start)

SECTIONS
{
    /* The Raspberry Pi firmware loads kernel8.img at 0x80000 */
    . = 0x80000;

    .text :
    {
        KEEP(*(.text._start))
        *(.text*)
    }

    .rodata :
    {
        *(.rodata*)
    }

    .data :
    {
        *(.data*)
    }

    .bss ALIGN(8):
    {
        __bss_start = .;
        *(.bss*)
        __bss_end = .;
    }
}
