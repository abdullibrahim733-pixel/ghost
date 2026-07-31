.section .isr_vector,"ax",%progbits
.globl _start
.type _start, @function
_start:
  j Reset_Handler
  .align 4
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt
  .word _bad_interrupt

.section .text.Reset_Handler,"ax",%progbits
.type Reset_Handler, @function
Reset_Handler:
  movi a0, 0
  wsr a0, WINDOWSTART
  rsr a0, PS
  movi a1, 0x00010
  wsr a1, PS
  isync

  movi a1, _estack

  movi a2, _sdata
  movi a3, _edata
  movi a4, _sidata
  bgeu a2, a3, .L_zero_bss
.L_copy_data:
  l32i a5, a4, 0
  s32i a5, a2, 0
  addi a2, a2, 4
  addi a4, a4, 4
  bltu a2, a3, .L_copy_data

.L_zero_bss:
  movi a2, _sbss
  movi a3, _ebss
  bgeu a2, a3, .L_call_main
.L_bss_loop:
  s32i a0, a2, 0
  addi a2, a2, 4
  bltu a2, a3, .L_bss_loop

.L_call_main:
  call0 main
.L_halt:
  waiti 0
  j .L_halt

.section .text._bad_interrupt,"ax",%progbits
.type _bad_interrupt, @function
_bad_interrupt:
  waiti 0
  j _bad_interrupt
