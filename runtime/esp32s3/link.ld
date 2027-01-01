/* Ghost Runtime — ESP32-S3 Linker Script */

ENTRY(_start)

MEMORY
{
    /* SRAM1 is one memory seen at two addresses: instruction 0x40378000 is
     * the same byte as data 0x3FC88000. Code takes the first 128 KB and data
     * the next 160 KB, so they cannot overwrite each other. Everything above
     * 0x3FCD0000 is left to the boot ROM, which is still using it while it
     * loads this image.
     * PSRAM needs a driver that Ghost does not have yet.
     */
    IRAM  (rx)  : ORIGIN = 0x40378000, LENGTH = 128K
    DRAM  (rw)  : ORIGIN = 0x3FCA8000, LENGTH = 160K
    PSRAM (rw)  : ORIGIN = 0x3C000000, LENGTH = 8M
}

/* Top of DRAM stack */
_estack = ORIGIN(DRAM) + LENGTH(DRAM);

SECTIONS
{
    /* Interrupt vectors — must be first in IRAM */
    .isr_vector :
    {
        . = ALIGN(4);
        KEEP(*(.isr_vector))
        . = ALIGN(4);
    } > IRAM

    /* Code only. Constants go to DRAM: byte reads from IRAM fault. */
    .text :
    {
        . = ALIGN(4);
        *(.literal .literal* .text .text*)
        . = ALIGN(4);
    } > IRAM

    /* The boot ROM loads this straight to its final address. */
    .data :
    {
        . = ALIGN(4);
        *(.data .data*)
        . = ALIGN(4);
        *(.rodata .rodata*)
        . = ALIGN(4);
        *(.ghost.flash*)
        . = ALIGN(4);
    } > DRAM

    /* BSS — zeroed at startup */
    .bss (NOLOAD) :
    {
        . = ALIGN(4);
        _sbss = .;
        *(.bss .bss*)
        *(COMMON)
        . = ALIGN(4);
        _ebss = .;
    } > DRAM

    /* Ghost memory regions */
    .ghost.sram (NOLOAD) :
    {
        . = ALIGN(4);
        *(.ghost.sram*)
        . = ALIGN(4);
    } > DRAM

    .ghost.psram (NOLOAD) :
    {
        . = ALIGN(4);
        *(.ghost.psram*)
        . = ALIGN(4);
    } > PSRAM

    .ghost.heap (NOLOAD) :
    {
        . = ALIGN(4);
        *(.ghost.heap*)
        . = ALIGN(4);
    } > DRAM

    /DISCARD/ :
    {
        *(.comment)
        *(.note.gnu.*)
    }
}
