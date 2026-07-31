MEMORY
{
    IRAM (rwx)  : ORIGIN = 0x40080000, LENGTH = 192K
    DRAM (rw)   : ORIGIN = 0x3FFB0000, LENGTH = 192K
}

_estack = ORIGIN(DRAM) + LENGTH(DRAM);

SECTIONS
{
    .text :
    {
        . = ALIGN(4);
        KEEP(*(.isr_vector))
        . = ALIGN(4);
        *(.literal .literal* .text .text*)
        . = ALIGN(4);
        *(.rodata*)
        *(.ghost.flash*)
        . = ALIGN(4);
    } > IRAM

    _sidata = LOADADDR(.data);

    .data :
    {
        . = ALIGN(4);
        _sdata = .;
        *(.data*)
        . = ALIGN(4);
        _edata = .;
    } > DRAM AT > IRAM

    . = ALIGN(4);
    .bss :
    {
        _sbss = .;
        *(.bss*)
        *(COMMON)
        . = ALIGN(4);
        _ebss = .;
    } > DRAM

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
    } > DRAM

    /DISCARD/ :
    {
        *(.comment)
    }
}
