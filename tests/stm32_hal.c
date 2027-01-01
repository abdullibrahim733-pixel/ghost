/* Runs the real STM32F411 runtime on a Linux host, with registers as plain
 * memory at their hardware addresses. Checks which registers the drivers
 * program, not how a real chip reacts. */
#define _GNU_SOURCE
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/time.h>
#define random ghost_random
#define __asm__(x)
#include "../runtime/ghost_common.h"
#include "../runtime/stm32f411/ghost_rt.c"

#define R(a) (*(volatile uint32_t *)(uintptr_t)(a))
#define CHECK(c) do { if (!(c)) { \
    fprintf(stderr, "FAILED line %d: %s\n", __LINE__, #c); exit(1); } } while (0)

static void tick(int s) { (void)s; SysTick_Handler(); }

int main(void) {
    const uintptr_t pages[] = {0x40004000u, 0x40012000u, 0x40020000u,
                               0x40023000u, 0xE000E000u};
    for (int i = 0; i < 5; ++i)
        CHECK(mmap((void *)pages[i], 4096, PROT_READ | PROT_WRITE,
                   MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0)
              == (void *)pages[i]);
    signal(SIGALRM, tick);
    setitimer(ITIMER_REAL, &(struct itimerval){{0, 1000}, {0, 1000}}, 0);

    ghost_init();
    CHECK(R(0xE000ED88u) == 0xFu << 20);  /* FPU on */
    CHECK(R(0xE000E014u) == 15999u);      /* 1 ms tick at 16 MHz */

    CHECK(adc_read(-1) == -1 && adc_read(8) == -1 && adc_read(38) == -1);
    CHECK(adc_read(0) == -1);             /* never finishes: no hang */
    R(0x40012000u) = 2u;                  /* conversion complete */
    R(0x4001204Cu) = 1234u;
    CHECK(adc_read(17) == 1234);          /* PB1 is channel 9 */
    CHECK(R(0x40012034u) == 9u);
    CHECK((R(0x40020400u) >> 2 & 3u) == 3u);
    CHECK(adc_read(37) == 1234 && R(0x40012034u) == 15u); /* PC5 */
    CHECK(R(0x40023844u) & 1u << 8);

    gpio_mode(16, 2);                     /* PB0 input with pull-up */
    CHECK((R(0x40020400u) & 3u) == 0 && (R(0x4002040Cu) & 3u) == 1u);
    gpio_mode(16, 1);
    CHECK((R(0x40020400u) & 3u) == 1u && (R(0x4002040Cu) & 3u) == 0);

    println();                            /* UART never ready: no hang */
    R(0x40004400u) = 1u << 7;
    ghost_print("x");
    CHECK(R(0x40004404u) == 'x' && R(0x40004408u) == 139u);
    CHECK((R(0x40020000u) >> 4 & 3u) == 2u && (R(0x40020020u) >> 8 & 15u) == 7u);
    for (int i = 0; i < 10000; ++i) {
        int v = random_int(7);
        CHECK(v >= 0 && v < 7);
    }
    CHECK(random_int(0) == 0);
    puts("STM32 driver register checks passed");
    return 0;
}
