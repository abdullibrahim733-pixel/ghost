.section .isr_vector,"ax",%progbits
.globl _start
.type _start, @function
_start:
  j Reset_Handler
  j _trap_handler
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt
  j _bad_interrupt

.section .text.Reset_Handler,"ax",%progbits
.type Reset_Handler, @function
Reset_Handler:
  la sp, _estack

  la a0, _sidata
  la a1, _sdata
  la a2, _edata
  bge a1, a2, .L_zero_bss
.L_copy_data:
  lw a3, 0(a0)
  sw a3, 0(a1)
  addi a0, a0, 4
  addi a1, a1, 4
  blt a1, a2, .L_copy_data

.L_zero_bss:
  la a0, _sbss
  la a1, _ebss
  bge a0, a1, .L_call_main
.L_bss_loop:
  sw zero, 0(a0)
  addi a0, a0, 4
  blt a0, a1, .L_bss_loop

.L_call_main:
  call main
  wfi
  j .L_call_main

.section .text._bad_interrupt,"ax",%progbits
.type _bad_interrupt, @function
_bad_interrupt:
  wfi
  j _bad_interrupt

.section .text._trap_handler,"ax",%progbits
.type _trap_handler, @function
_trap_handler:
  addi sp, sp, -32
  sw ra, 0(sp)
  sw a0, 4(sp)
  sw a1, 8(sp)
  sw a2, 12(sp)
  csrr a0, mcause
  li a1, 7
  bge a0, a1, .L_trap_irq
.L_trap_exception:
  wfi
  j .L_trap_done
.L_trap_irq:
  call irq_handler
.L_trap_done:
  lw ra, 0(sp)
  lw a0, 4(sp)
  lw a1, 8(sp)
  lw a2, 12(sp)
  addi sp, sp, 32
  mret

.section .text.irq_handler,"ax",%progbits
.globl irq_handler
.weak irq_handler
.type irq_handler, @function
irq_handler:
  ret
