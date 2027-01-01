/* Ghost Runtime — ESP32-S3 startup (Xtensa LX7, windowed ABI)
 *
 * The boot ROM loads the image into RAM and jumps to _start. Code and data
 * are already in place, so this sets up the CPU, clears .bss and calls main.
 * The boot ROM's exception vectors stay active. They spill and refill register
 * windows, and print a register dump if the program crashes.
 */
    .section .isr_vector, "ax"
    .align 4
    .globl _start
    .type _start, @function
_start:
    j Reset_Handler

    .section .text.Reset_Handler, "ax"
    /* l32r reaches backwards only: constants must come before the code. */
    .align 4
.L_estack:  .word _estack
.L_sbss:    .word _sbss
.L_ebss:    .word _ebss
.L_init:    .word ghost_init
.L_main:    .word main
.L_ps:      .word 0x4002F     /* windows on, user mode, interrupts masked */

    .align 4
    .type Reset_Handler, @function
Reset_Handler:
    /* Forget the boot ROM's call frames: one live window, number 0. */
    movi a2, 0x2F            /* interrupts masked, windows off */
    wsr.ps a2
    rsync
    movi a2, 1
    movi a3, 0
    wsr.windowstart a2
    wsr.windowbase a3
    rsync
    l32r a1, .L_estack
    addi a1, a1, -32         /* room for the window spill area */
    movi a0, 0               /* end of backtrace */
    l32r a2, .L_ps
    wsr.ps a2
    rsync

    /* Enable the floating-point unit (coprocessor 0). */
    movi a2, 1
    wsr.cpenable a2
    rsync

    l32r a2, .L_sbss
    l32r a3, .L_ebss
    movi a4, 0
.L_bss_loop:
    bgeu a2, a3, .L_bss_done
    s32i a4, a2, 0
    addi a2, a2, 4
    j .L_bss_loop
.L_bss_done:

    l32r a8, .L_init
    callx8 a8
    l32r a8, .L_main
    callx8 a8

.L_halt:
    waiti 15
    j .L_halt
