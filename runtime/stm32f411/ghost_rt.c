/* Ghost Runtime Library — STM32F411 */

#include <stdint.h>

/* SysTick timer for ghost_wait_ms */
static volatile uint32_t sysTickCount = 0;

void SysTick_Handler(void)
{
    sysTickCount++;
}

void ghost_wait_ms(uint32_t ms)
{
    uint32_t start = sysTickCount;
    while ((sysTickCount - start) < ms) { }
}

void ghost_gpio_set(uint32_t port_base, uint16_t pin, uint8_t val)
{
    volatile uint32_t *bsrr = (volatile uint32_t *)(port_base + 0x18);
    if (val)
        *bsrr = (1 << pin);
    else
        *bsrr = (1 << (pin + 16));
}

uint8_t ghost_gpio_get(uint32_t port_base, uint16_t pin)
{
    volatile uint32_t *idr = (volatile uint32_t *)(port_base + 0x10);
    return (*idr >> pin) & 1;
}

/* Plasticity stubs — override with real implementations */
void ghost_reward(float *weights, uint32_t len, float amount) { }
void ghost_punish(float *weights, uint32_t len, float amount) { }
void ghost_mutate_lifecycle(float *weights, uint32_t len, float threshold) { }

/* Builtin stubs for bare-metal — override with real implementations */
int println(void) { return 0; }
int print(void) { return 0; }
int random(void) { return 42; }
int random_int(int max) { return max / 2; }
int tensor(int n) { return n; }
int millis(void) { return 0; }
