/* Ghost Runtime Library — ESP32 (Xtensa LX6) */

#include <stdint.h>
#include <stdbool.h>

#define GPIO_OUT_W1TS_REG 0x3FF44008UL
#define GPIO_OUT_W1TC_REG 0x3FF4400CUL
#define GPIO_ENABLE_REG   0x3FF44020UL
#define GPIO_IN_REG       0x3FF4403CUL

static volatile uint64_t sysTickCount = 0;

void SysTick_Handler(void)
{
    sysTickCount++;
}

void ghost_wait_ms(uint32_t ms)
{
    uint32_t start = sysTickCount;
    while ((sysTickCount - start) < ms) { }
}

void ghost_gpio_set(uint32_t pin, uint8_t val)
{
    volatile uint32_t *gpio_out_w1ts = (volatile uint32_t *)GPIO_OUT_W1TS_REG;
    volatile uint32_t *gpio_out_w1tc = (volatile uint32_t *)GPIO_OUT_W1TC_REG;
    if (val)
        *gpio_out_w1ts = (1 << pin);
    else
        *gpio_out_w1tc = (1 << pin);
}

uint8_t ghost_gpio_get(uint32_t pin)
{
    volatile uint32_t *gpio_in = (volatile uint32_t *)GPIO_IN_REG;
    return (*gpio_in >> pin) & 1;
}

/* Plasticity stubs — override with real implementations */
void ghost_reward(float *weights, uint32_t len, float amount) { }
void ghost_punish(float *weights, uint32_t len, float amount) { }
void ghost_mutate_lifecycle(float *weights, uint32_t len, float threshold) { }

/* HAL: GPIO */
int gpio_mode(int pin, int mode) {
    volatile uint32_t *gpio_enable = (volatile uint32_t *)GPIO_ENABLE_REG;
    if (mode == 1) {
        *gpio_enable |= (1 << pin);
    } else {
        *gpio_enable &= ~(1 << pin);
    }
    return 0;
}

int gpio_write(int pin, int val) {
    ghost_gpio_set(pin, val ? 1 : 0);
    return 0;
}

int gpio_read(int pin) {
    return ghost_gpio_get(pin);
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