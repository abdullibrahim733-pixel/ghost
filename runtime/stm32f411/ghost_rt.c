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

/* HAL: GPIO */
#define GPIOA_BASE 0x40020000UL
#define GPIOB_BASE 0x40020400UL
#define GPIOC_BASE 0x40020800UL

static uint32_t gpio_port_base(uint32_t pin) {
    if (pin < 16) return GPIOA_BASE;
    if (pin < 32) return GPIOB_BASE;
    return GPIOC_BASE;
}

static uint16_t gpio_pin_num(uint32_t pin) {
    return pin % 16;
}

int gpio_mode(int pin, int mode) {
    volatile uint32_t *moder = (volatile uint32_t *)(gpio_port_base(pin) + 0x00);
    uint16_t p = gpio_pin_num(pin);
    *moder = (*moder & ~(3UL << (p * 2))) | ((uint32_t)(mode & 3) << (p * 2));
    return 0;
}

int gpio_write(int pin, int val) {
    ghost_gpio_set(gpio_port_base(pin), gpio_pin_num(pin), val ? 1 : 0);
    return 0;
}

int gpio_read(int pin) {
    return ghost_gpio_get(gpio_port_base(pin), gpio_pin_num(pin));
}

/* HAL: I2C stubs */
int i2c_init(int sda, int scl, int speed) { return 0; }
int i2c_write(int addr, int data, int len) { return 0; }
int i2c_read(int addr, int reg, int len) { return 0; }

/* HAL: SPI stubs */
int spi_init(int sck, int mosi, int miso, int cs, int speed) { return 0; }
int spi_transfer(int data) { return 0; }

/* HAL: UART stubs */
int uart_init(int tx, int rx, int baud) { return 0; }
int uart_write(int data) { return 0; }
int uart_read(void) { return -1; }

/* Tensor debug print (no-op on bare-metal) */
void ghost_tensor_show(float *data, int len) { }

/* Builtin stubs for bare-metal */
int println(void) { return 0; }
int print(void) { return 0; }
int random(void) { return 42; }
int random_int(int max) { return max / 2; }
int tensor(int n) { return n; }
int millis(void) { return 0; }