/* Runs the real STM32 example on a Linux host. Peripheral registers are plain
 * memory at their hardware addresses, and time advances in ghost_wait_ms.
 * A simulated teacher changes the signal 1 s after releasing a button.
 * This checks the teaching loop, not the ADC, clocks, wiring or timing. */
#define _GNU_SOURCE
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#define main teach_main
#include "../examples/stm32_teach/main.c"
#undef main

#define ROUNDS 300
static uint32_t now, change_at, rng = 12345;
static int kind, led_level, pressed = -1, answered = 1, rounds, late_right;

static float uniform(void) {
    rng = rng * 1664525u + 1013904223u;
    return (float)(rng >> 8) / 16777216.0f;
}

static void expect(int ok, const char *what) {
    if (!ok) { printf("FAILED: %s (round %d)\n", what, rounds); exit(1); }
}

int gpio_mode(int pin, int mode) {
    expect(mode == (pin == LED), "only the LED pin may be an output");
    return 0;
}

int gpio_write(int pin, int val) {
    expect(pin == LED, "only the LED may be driven");
    led_level = val;
    return 0;
}

int gpio_read(int pin) {
    if (pressed < 0 && !answered) { /* firmware is waiting: judge its answer */
        int right = (led_level == LED_ON) == kind;
        pressed = right ? RIGHT : WRONG;
        answered = 1;
        if (rounds >= ROUNDS - 100) late_right += right;
        if (++rounds == ROUNDS) {
            printf("simulated teacher: last 100 answers %d%% right "
                   "(10%% of actions are exploration)\n", late_right);
            expect(late_right >= 85, "the board did not learn");
            exit(0);
        }
    }
    return pin != pressed;
}

void ghost_wait_ms(uint32_t ms) {
    now += ms;
    expect(ms != 500, "firmware entered its fault state");
    if (pressed >= 0) {
        pressed = -1;
        change_at = now + 1000;
    }
    if (change_at && now >= change_at) {
        kind = uniform() < 0.5f;
        change_at = 0;
    }
    if (ms == 1) { /* sampling */
        answered = 0;
        expect(!change_at, "sampled before the teacher changed the signal");
    }
    /* 0: quiet input, 1: 100 Hz vibration */
    ADC_DR = (uint32_t)(2048.0f + 60.0f * (uniform() - 0.5f) +
                        (kind ? 400.0f * sinf(0.62832f * (float)now) : 0.0f));
}

int main(void) {
    const uintptr_t pages[] = {0x40012000u, 0x40020000u, 0x40023000u};
    for (int i = 0; i < 3; ++i)
        expect(mmap((void *)pages[i], 4096, PROT_READ | PROT_WRITE,
                    MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0)
                   == (void *)pages[i], "could not map simulated registers");
    ADC_SR = 2u; /* conversion always complete */
    return teach_main();
}
