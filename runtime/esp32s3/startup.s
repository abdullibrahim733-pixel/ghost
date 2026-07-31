/* Ghost Runtime — ESP32-S3 Startup (Xtensa LX7)
 *
 * Minimal bare-metal startup for the call0 ABI:
 *   - Set up stack pointer from _estack (top of DRAM)
 *   - Disable interrupts
 *   - Copy .data from load address to VMA
 *   - Zero .bss
 *   - Call Ghost main()
 *
 * NOTE: 32-bit addresses must be loaded with l32r (literal pool) —
 * movi only supports ±128 range immediates on Xtensa.
 */

    .section .isr_vector, "ax"
    .align 4
    .globl _start
    .type _start, @function
_start:
    j Reset_Handler

    /* Placeholder exception vectors (bare-metal: loop forever) */
    .align 4
    .word _bad_interrupt    /* DebugVector   */
    .word _bad_interrupt    /* NMI           */
    .word _bad_interrupt    /* KernelInt     */
    .word _bad_interrupt    /* UserInt       */
    .word _bad_interrupt    /* DoubleExcl    */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */
    .word _bad_interrupt    /* Reserved      */

/* Literal pool for 32-bit addresses */
    .section .literal, "a"
    .align 4
.L_estack:  .word _estack
.L_sdata:   .word _sdata
.L_edata:   .word _edata
.L_sidata:  .word _sidata
.L_sbss:    .word _sbss
.L_ebss:    .word _ebss

    .section .text.Reset_Handler, "ax"
    .type Reset_Handler, @function
    .align 4
Reset_Handler:
    /* Set up stack pointer: a1 = _estack */
    l32r a1, .L_estack

    /* Disable interrupts (clear PS.INTLEVEL + EXCM) */
    rsr a0, PS
    movi a2, -16              /* ~0x00000F */
    and a0, a0, a2
    wsr a0, PS
    isync

    /* Copy .data from load address (IRAM/flash) to VMA (DRAM) */
    l32r a2, .L_sdata
    l32r a3, .L_edata
    l32r a4, .L_sidata
    bgeu a2, a3, .L_zero_bss

.L_copy_data:
    l32i a5, a4, 0
    s32i a5, a2, 0
    addi a2, a2, 4
    addi a4, a4, 4
    bltu a2, a3, .L_copy_data

    /* Zero .bss */
.L_zero_bss:
    l32r a2, .L_sbss
    l32r a3, .L_ebss
    bgeu a2, a3, .L_call_main
    movi a5, 0

.L_bss_loop:
    s32i a5, a2, 0
    addi a2, a2, 4
    bltu a2, a3, .L_bss_loop

    /* Call Ghost main() (call0 ABI) */
.L_call_main:
    call0 main

    /* Halt if main returns */
.L_halt:
    waiti 0
    j .L_halt

/* Bad interrupt handler — catches unhandled interrupts/exceptions */
    .section .text._bad_interrupt, "ax"
    .type _bad_interrupt, @function
    .align 4
_bad_interrupt:
    waiti 0
    j _bad_interrupt
