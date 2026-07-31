MEMORY
{
    ROM (rx)    : ORIGIN = 0x00000000, LENGTH = 4K
    IRAM (rwx)  : ORIGIN = 0x40380000, LENGTH = 192K
    DRAM (rw)   : ORIGIN = 0x3FC80000, LENGTH = 200K
    FLASH (rx)  : ORIGIN = 0x42000000, LENGTH = 4M
}

_estack = ORIGIN(DRAM) + LENGTH(DRAM);

SECTIONS
{
    .isr_vector :
    {
        KEEP(*(.isr_vector))
        . = ALIGN(16);
    } > IRAM

    .text :
    {
        . = ALIGN(4);
        *(.text*)
        *(.glue_7)
        *(.glue_7t)
        . = ALIGN(4);
    } > IRAM

    .rodata :
    {
        . = ALIGN(4);
        *(.rodata*)
        *(.ghost.flash*)
        . = ALIGN(4);
    } > IRAM

    .init_array :
    {
        PROVIDE_HIDDEN (__init_array_start = .);
        KEEP (*(SORT(.init_array.*)))
        KEEP (*(.init_array))
        PROVIDE_HIDDEN (__init_array_end = .);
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
        *(.riscv.attributes)
    }
}