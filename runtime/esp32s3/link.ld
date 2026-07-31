/* Ghost Runtime — ESP32-S3 Linker Script */

ENTRY(_start)

MEMORY
{
    /* ESP32-S3 memory map (verified against TRM):
     *   IRAM: SRAM1 instruction bus  — 0x4037_8000, 416KB total (use 192K)
     *   DRAM: SRAM1 data bus         — 0x3FC8_8000, 416KB total (use 328K)
     *   PSRAM: octal SPI PSRAM (N16R8) — 0x3C00_0000, 8MB
     *   SRAM0 (0x4037_C000, 16KB) reserved for cache/RF — do not use
     */
    IRAM  (rwx) : ORIGIN = 0x40378000, LENGTH = 192K
    DRAM  (rw)  : ORIGIN = 0x3FC88000, LENGTH = 328K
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

    /* Code + read-only data */
    .text :
    {
        . = ALIGN(4);
        *(.literal .literal* .text .text*)
        . = ALIGN(4);
        *(.rodata .rodata*)
        . = ALIGN(4);
        *(.ghost.flash*)
        . = ALIGN(4);
    } > IRAM

    /* Data section — stored in IRAM, copied to DRAM */
    _sidata = LOADADDR(.data);

    .data :
    {
        . = ALIGN(4);
        _sdata = .;
        *(.data .data*)
        . = ALIGN(4);
        _edata = .;
    } > DRAM AT > IRAM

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
