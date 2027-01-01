/* Teach an STM32F411 board to recognise analog signals with two buttons.
 *
 *   PA0   analog sensor, 0..3.3 V (microphone, vibration, light...)
 *   LED   the board's answer: PC13 on Black Pill, PA5 on Nucleo-F411RE
 *   PB0   "right" button to ground
 *   PB1   "wrong" button to ground
 *
 * Each round:
 *   1. LED flickers for 2 seconds: set up the signal you want it to judge.
 *   2. The board samples PA0, then holds the LED on or off as its answer.
 *   3. Press "right" or "wrong". The board learns and starts again.
 * Endless slow blinking (once a second) means a fault.
 *
 * Learned weights live in RAM and are lost on reset.
 * Flash: scripts/flash-stm32-teach.sh. Not yet tested on hardware.
 */
#include "../../runtime/learn/ghost_learn.h"

#define REG(a) (*(volatile uint32_t *)(uintptr_t)(a))
#define RCC_APB2ENR REG(0x40023844u)
#define GPIOA_MODER REG(0x40020000u)
#define GPIOB_PUPDR REG(0x4002040Cu)
#define ADC_SR REG(0x40012000u)
#define ADC_CR2 REG(0x40012008u)
#define ADC_SMPR2 REG(0x40012010u)
#define ADC_SQR1 REG(0x4001202Cu)
#define ADC_SQR3 REG(0x40012034u)
#define ADC_DR REG(0x4001204Cu)
#define WINDOW 64u

int gpio_mode(int pin, int mode);
int gpio_write(int pin, int val);
int gpio_read(int pin);
void ghost_wait_ms(uint32_t ms);

/* On a Nucleo, PC13 is the user button and must not be driven. */
#ifdef BOARD_NUCLEO
enum { LED = 5, LED_ON = 1 };
#else
enum { LED = 32 + 13, LED_ON = 0 };
#endif
enum { RIGHT = 16, WRONG = 17 };

static ghost_learner brain;
static int16_t samples[WINDOW];

static void led(int on) { gpio_write(LED, on ? LED_ON : !LED_ON); }

static void adc_init(void) {
    RCC_APB2ENR |= 1u << 8;
    (void)RCC_APB2ENR;
    GPIOA_MODER |= 3u;  /* PA0 analog */
    ADC_SMPR2 = 7u;     /* channel 0: 480-cycle sample time */
    ADC_SQR1 = 0;       /* one conversion */
    ADC_SQR3 = 0;       /* channel 0 */
    ADC_CR2 = 1u;       /* power on */
    ghost_wait_ms(1);
}

/* Returns 0 if the ADC stops answering, so a fault cannot hang the board. */
static int capture(void) {
    for (uint32_t i = 0; i < WINDOW; ++i) {
        uint32_t limit = 100000u;
        ADC_CR2 |= 1u << 30;
        while (!(ADC_SR & 2u))
            if (--limit == 0) return 0;
        samples[i] = (int16_t)(ADC_DR & 0xFFFu);
        ghost_wait_ms(1); /* next 1 ms tick: 1000 samples per second */
    }
    return 1;
}

static float wait_for_teacher(void) {
    for (;;) {
        int right = !gpio_read(RIGHT), wrong = !gpio_read(WRONG);
        if (right != wrong) {
            ghost_wait_ms(20); /* debounce, then wait for release */
            while (!gpio_read(RIGHT) || !gpio_read(WRONG)) { }
            ghost_wait_ms(20);
            return right ? 1.0f : -1.0f;
        }
    }
}

static void get_ready(void) {
    for (int i = 0; i < 20; ++i) {
        led(i & 1);
        ghost_wait_ms(100);
    }
}

static void fault(void) {
    for (int on = 0;; on = !on) {
        led(on);
        ghost_wait_ms(500);
    }
}

int main(void) {
    const ghost_config config = {WINDOW, 2, 0.1f, 0.1f, 0.0f, 1};
    gpio_mode(LED, 1);
    gpio_mode(RIGHT, 0);
    gpio_mode(WRONG, 0);
    GPIOB_PUPDR = (GPIOB_PUPDR & ~0xFu) | 0x5u; /* pull-ups on PB0, PB1 */
    adc_init();
    if (ghost_learn_init(&brain, &config) != GHOST_OK) fault();
    for (;;) {
        get_ready();
        if (!capture()) fault();
        int action = ghost_learn_act(&brain, samples);
        if (action < 0) fault();
        led(action);
        if (ghost_learn_reward(&brain, wait_for_teacher()) != GHOST_OK) fault();
    }
}
