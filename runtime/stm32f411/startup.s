.syntax unified
.cpu cortex-m4
.fpu softvfp
.thumb
.arch armv7e-m

.global  _estack
.global  Reset_Handler
.global  Default_Handler

.section .isr_vector,"ax",%progbits
.type g_pfnVectors, %object
g_pfnVectors:
.word _estack
.word Reset_Handler
.word Default_Handler      @ NMI
.word Default_Handler      @ HardFault
.word Default_Handler      @ MemManage
.word Default_Handler      @ BusFault
.word Default_Handler      @ UsageFault
.word 0, 0, 0, 0          @ Reserved
.word Default_Handler      @ SVC
.word Default_Handler      @ DebugMon
.word 0                    @ Reserved
.word Default_Handler      @ PendSV
.word SysTick_Handler      @ SysTick

@ External interrupts (STM32F411)
.rept 82
.word Default_Handler
.endr
.size g_pfnVectors, . - g_pfnVectors

.section .text.Default_Handler,"ax",%progbits
.thumb_func
Default_Handler:
    b Default_Handler

.section .text.Reset_Handler,"ax",%progbits
.type Reset_Handler, %function
Reset_Handler:
    ldr r0, =_estack
    mov sp, r0

    @ Copy .data from flash to SRAM
    ldr r1, =_sidata
    ldr r2, =_sdata
    ldr r3, =_edata
    subs r3, r2
    beq .L_zero_bss
.L_copy_data:
    subs r3, #4
    ldr r0, [r1, r3]
    str r0, [r2, r3]
    bne .L_copy_data

.L_zero_bss:
    ldr r1, =_sbss
    ldr r2, =_ebss
    subs r2, r1
    beq .L_call_main
    mov r0, #0
.L_zero_loop:
    str r0, [r1], #4
    subs r2, #4
    bne .L_zero_loop

.L_call_main:
    bl ghost_init
    bl main
    b .

.end
