/* Ghost Runtime Library — STM32F411 */

#include <stdint.h>

/* SysTick timer for ghost_wait_ms */
static volatile uint32_t sysTickCount = 0;

/* Reset clock is the 16 MHz internal oscillator. Enable GPIO A-C and
 * generate a 1 ms tick before the first Ghost task starts. */
void ghost_init(void) {
    /* Ghost code uses the FPU. It is off at reset and would fault. */
    *(volatile uint32_t *)0xE000ED88u |= 0xFu << 20;
    __asm__("dsb\n\tisb");
    volatile uint32_t *ahb1enr = (volatile uint32_t *)0x40023830u;
    *ahb1enr |= 7u;
    (void)*ahb1enr;
    volatile uint32_t *systick = (volatile uint32_t *)0xE000E010u;
    systick[1] = 16000u - 1u;
    systick[2] = 0u;
    systick[0] = 7u;
}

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

/* Shared on-device learning rules */
#include "../plasticity.h"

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
    volatile uint32_t *pupdr = (volatile uint32_t *)(gpio_port_base(pin) + 0x0C);
    /* 0: input, 1: output, 2: input with pull-up */
    *pupdr = (*pupdr & ~(3UL << (p * 2))) | ((uint32_t)(mode == 2) << (p * 2));
    *moder = (*moder & ~(3UL << (p * 2))) | ((uint32_t)(mode == 1) << (p * 2));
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

/* Console: USART2 TX on PA2, 115200 baud, set up on first use. On Nucleo
 * boards this is the ST-Link virtual serial port. */
static void ghost_putc(char c) {
    volatile uint32_t *usart = (volatile uint32_t *)0x40004400u;
    static uint8_t ready;
    if (!ready) {
        volatile uint32_t *gpioa = (volatile uint32_t *)GPIOA_BASE;
        volatile uint32_t *apb1enr = (volatile uint32_t *)0x40023840u;
        *apb1enr |= 1u << 17;
        (void)*apb1enr;
        gpioa[8] = (gpioa[8] & ~(15u << 8)) | (7u << 8); /* PA2 = AF7 */
        gpioa[0] = (gpioa[0] & ~(3u << 4)) | (2u << 4);
        usart[2] = 139u;                  /* 16 MHz / 115200 */
        usart[3] = (1u << 13) | (1u << 3); /* enable, transmit */
        ready = 1;
    }
    for (uint32_t limit = 100000u; !(usart[0] & (1u << 7)); )
        if (--limit == 0) return;
    usart[1] = (uint8_t)c;
}
#include "../console.h"

/* ADC1, 12 bit: pins 0-7 (PA0-PA7), 16-17 (PB0-PB1), 32-37 (PC0-PC5). */
int adc_read(int pin) {
    volatile uint32_t *adc = (volatile uint32_t *)0x40012000u;
    volatile uint32_t *apb2enr = (volatile uint32_t *)0x40023844u;
    int channel = pin >= 0 && pin <= 7 ? pin
                : pin == 16 || pin == 17 ? pin - 8
                : pin >= 32 && pin <= 37 ? pin - 22 : -1;
    if (channel < 0) return -1;
    if (!(adc[2] & 1u)) {
        *apb2enr |= 1u << 8;
        (void)*apb2enr;
        adc[3] = 0x07FFFFFFu; /* longest sample time on every channel */
        adc[4] = 0x3FFFFFFFu;
        adc[11] = 0;          /* one conversion per start */
        adc[2] = 1u;
        ghost_wait_ms(1);
    }
    volatile uint32_t *moder = (volatile uint32_t *)gpio_port_base((uint32_t)pin);
    *moder |= 3u << (gpio_pin_num((uint32_t)pin) * 2);
    adc[13] = (uint32_t)channel;
    adc[2] |= 1u << 30;
    for (uint32_t limit = 100000u; !(adc[0] & 2u); )
        if (--limit == 0) return -1;
    return (int)(adc[19] & 0xFFFu);
}

/* Builtin stubs for bare-metal */
int tensor(int n) { return n; }
int millis(void) { return (int)sysTickCount; }