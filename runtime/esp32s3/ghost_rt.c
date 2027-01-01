/* Ghost Runtime Library — ESP32-S3 (Xtensa LX7)
 *
 * GPIO registers (base: 0x60004000)
 * SPI2 (FSPI) for display (base: 0x60002000)
 * I2C0 for MCP23017 (base: 0x60013000)
 * UART0 for debug (base: 0x60000000)
 */

#include "ghost_rt.h"
#include <stdbool.h>

/* =============================================================
 * GPIO Register Map (ESP32-S3)
 * Base: 0x60004000
 * ============================================================= */
#define GPIO_BASE           0x60004000UL
#define GPIO_OUT_REG        (*(volatile uint32_t *)(GPIO_BASE + 0x04))
#define GPIO_OUT_W1TS_REG   (*(volatile uint32_t *)(GPIO_BASE + 0x08))
#define GPIO_OUT_W1TC_REG   (*(volatile uint32_t *)(GPIO_BASE + 0x0C))
#define GPIO_ENABLE_REG     (*(volatile uint32_t *)(GPIO_BASE + 0x20))
#define GPIO_ENABLE_W1TS_REG (*(volatile uint32_t *)(GPIO_BASE + 0x24))
#define GPIO_ENABLE_W1TC_REG (*(volatile uint32_t *)(GPIO_BASE + 0x28))
#define GPIO_IN_REG         (*(volatile uint32_t *)(GPIO_BASE + 0x3C))
#define GPIO_STRAP_REG      (*(volatile uint32_t *)(GPIO_BASE + 0x38))

/* =============================================================
 * System Timer
 * ============================================================= */
static volatile uint64_t sysTickCount = 0;

void SysTick_Handler(void)
{
    sysTickCount++;
}

uint64_t ghost_millis(void)
{
    return sysTickCount;
}

void ghost_wait_ms(uint32_t ms)
{
    uint64_t start = sysTickCount;
    while ((sysTickCount - start) < (uint64_t)ms) { }
}

/* =============================================================
 * GPIO API
 * ============================================================= */
void ghost_gpio_set(uint32_t pin, uint8_t val)
{
    if (pin > 48) return;
    if (val)
        GPIO_OUT_W1TS_REG = (1 << pin);
    else
        GPIO_OUT_W1TC_REG = (1 << pin);
}

uint8_t ghost_gpio_get(uint32_t pin)
{
    if (pin > 48) return 0;
    return (GPIO_IN_REG >> pin) & 1;
}

void ghost_gpio_mode(uint32_t pin, uint8_t output)
{
    if (pin > 48) return;
    if (output)
        GPIO_ENABLE_W1TS_REG = (1 << pin);
    else
        GPIO_ENABLE_W1TC_REG = (1 << pin);
}

/* =============================================================
 * I2C Bit-Bang (for MCP23017 GPIO expander)
 * ESP32-S3 I2C0: SDA=GPIO1, SCL=GPIO2 (configurable)
 * ============================================================= */
#define I2C_DELAY 5

static void i2c_delay(void)
{
    volatile int i;
    for (i = 0; i < I2C_DELAY; i++) { }
}

void i2c_init_pins(int sda, int scl)
{
    ghost_gpio_mode(sda, 1);
    ghost_gpio_mode(scl, 1);
    ghost_gpio_set(sda, 1);
    ghost_gpio_set(scl, 1);
}

static void i2c_start(int sda, int scl)
{
    ghost_gpio_set(sda, 1);
    i2c_delay();
    ghost_gpio_set(scl, 1);
    i2c_delay();
    ghost_gpio_set(sda, 0);
    i2c_delay();
    ghost_gpio_set(scl, 0);
    i2c_delay();
}

static void i2c_stop(int sda, int scl)
{
    ghost_gpio_set(scl, 0);
    i2c_delay();
    ghost_gpio_set(sda, 0);
    i2c_delay();
    ghost_gpio_set(scl, 1);
    i2c_delay();
    ghost_gpio_set(sda, 1);
    i2c_delay();
}

static void i2c_write_bit(int sda, int scl, uint8_t bit)
{
    ghost_gpio_set(sda, bit ? 1 : 0);
    i2c_delay();
    ghost_gpio_set(scl, 1);
    i2c_delay();
    ghost_gpio_set(scl, 0);
    i2c_delay();
}

static uint8_t i2c_read_bit(int sda, int scl)
{
    uint8_t bit;
    ghost_gpio_set(sda, 1);  /* release SDA */
    ghost_gpio_mode(sda, 0); /* input */
    i2c_delay();
    ghost_gpio_set(scl, 1);
    i2c_delay();
    bit = ghost_gpio_get(sda);
    ghost_gpio_set(scl, 0);
    i2c_delay();
    ghost_gpio_mode(sda, 1); /* back to output */
    return bit;
}

int i2c_write_byte(int sda, int scl, uint8_t byte)
{
    int i;
    for (i = 7; i >= 0; i--) {
        i2c_write_bit(sda, scl, (byte >> i) & 1);
    }
    /* ACK bit */
    return i2c_read_bit(sda, scl);
}

uint8_t i2c_read_byte(int sda, int scl, uint8_t ack)
{
    uint8_t byte = 0;
    int i;
    for (i = 7; i >= 0; i--) {
        byte = (byte << 1) | i2c_read_bit(sda, scl);
    }
    i2c_write_bit(sda, scl, ack ? 0 : 1);
    return byte;
}

int i2c_write(int sda, int scl, uint8_t addr, const uint8_t *data, int len)
{
    int i;
    i2c_start(sda, scl);
    /* Write address byte (8 bits), then read ACK bit */
    i2c_write_byte(sda, scl, (addr << 1) | 0);
    if (i2c_read_bit(sda, scl) != 0) { /* check ACK */
        i2c_stop(sda, scl);
        return -1;
    }
    for (i = 0; i < len; i++) {
        if (i2c_write_byte(sda, scl, data[i]) != 0) {
            i2c_stop(sda, scl);
            return -1;
        }
    }
    i2c_stop(sda, scl);
    return 0;
}

/* =============================================================
 * SPI Bit-Bang (for ST7789 display + MicroSD)
 * ESP32-S3 FSPI: MOSI=GPIO11, MISO=GPIO13, SCK=GPIO12, CS=GPIO10
 * ============================================================= */
#define SPI_DELAY 2

static void spi_delay(void)
{
    volatile int i;
    for (i = 0; i < SPI_DELAY; i++) { }
}

void spi_init_pins(int mosi, int miso, int sck, int cs)
{
    ghost_gpio_mode(mosi, 1);
    ghost_gpio_mode(miso, 0); /* input */
    ghost_gpio_mode(sck, 1);
    ghost_gpio_mode(cs, 1);
    ghost_gpio_set(cs, 1);
    ghost_gpio_set(sck, 0);
}

void spi_cs_set(int cs, int val)
{
    ghost_gpio_set(cs, val ? 1 : 0);
    spi_delay();
}

uint8_t spi_transfer_byte(int mosi, int miso, int sck, uint8_t byte)
{
    uint8_t rx = 0;
    int i;
    for (i = 7; i >= 0; i--) {
        ghost_gpio_set(mosi, (byte >> i) & 1);
        spi_delay();
        ghost_gpio_set(sck, 1);
        spi_delay();
        rx = (rx << 1) | ghost_gpio_get(miso);
        ghost_gpio_set(sck, 0);
        spi_delay();
    }
    return rx;
}

void spi_write_bytes(int mosi, int miso, int sck, const uint8_t *data, int len)
{
    int i;
    for (i = 0; i < len; i++) {
        spi_transfer_byte(mosi, miso, sck, data[i]);
    }
}

/* =============================================================
 * UART0 (for debug output, serial flashing)
 * Base: 0x60000000
 * TX = GPIO43, RX = GPIO44 (default ESP32-S3)
 * ============================================================= */
#define UART_BASE      0x60000000UL
#define UART_FIFO      (*(volatile uint32_t *)(UART_BASE + 0x00))
#define UART_STATUS    (*(volatile uint32_t *)(UART_BASE + 0x1C))

#define UART_TXFIFO_CNT_MASK 0xFF

void uart_init_pins(int tx, int rx)
{
    /* Configure GPIOs for UART function via IOMUX */
    /* For bare-metal, we just use GPIO output mode */
    ghost_gpio_mode(tx, 1);
    ghost_gpio_mode(rx, 0);
    ghost_gpio_set(tx, 1);
}

void uart_putc(char c)
{
    /* Wait for TX FIFO to have space */
    while ((UART_STATUS & UART_TXFIFO_CNT_MASK) >= 128) { }
    UART_FIFO = (uint32_t)c;
}

void uart_puts(const char *s)
{
    while (*s) {
        if (*s == '\n') uart_putc('\r');
        uart_putc(*s++);
    }
}

/* =============================================================
 * MCP23017 GPIO Expander (I2C, addr 0x20)
 * ============================================================= */
#define MCP23017_ADDR   0x20
#define MCP23017_IODIRA 0x00
#define MCP23017_IODIRB 0x01
#define MCP23017_GPIOA  0x12
#define MCP23017_GPIOB  0x13
#define MCP23017_GPPUA  0x0C
#define MCP23017_GPPUB  0x0D

static int mcp_sda, mcp_scl;

void mcp23017_init(int sda, int scl)
{
    mcp_sda = sda;
    mcp_scl = scl;
    i2c_init_pins(sda, scl);
    /* Set all pins as inputs, no pull-ups by default */
    uint8_t cmd;
    cmd = MCP23017_IODIRA;
    uint8_t val = 0xFF;
    i2c_write(sda, scl, MCP23017_ADDR, (uint8_t[]){cmd, val}, 2);
    cmd = MCP23017_IODIRB;
    i2c_write(sda, scl, MCP23017_ADDR, (uint8_t[]){cmd, val}, 2);
}

void mcp23017_pin_mode(int pin, int output)
{
    uint8_t reg = pin < 8 ? MCP23017_IODIRA : MCP23017_IODIRB;
    uint8_t bit = 1 << (pin & 7);
    /* Read current direction */
    uint8_t cmd = reg;
    i2c_write(mcp_sda, mcp_scl, MCP23017_ADDR, &cmd, 1);
    uint8_t val = 0;
    /* Need to read back — simplified: just write */
    val = output ? (0xFF & ~bit) : 0xFF;
    i2c_write(mcp_sda, mcp_scl, MCP23017_ADDR, (uint8_t[]){reg, val}, 2);
}

void mcp23017_digital_write(int pin, int val)
{
    uint8_t reg = pin < 8 ? MCP23017_GPIOA : MCP23017_GPIOB;
    uint8_t bit = 1 << (pin & 7);
    /* Read-modify-write not implemented for bare-metal. 
       For simplicity, track state in a shadow register. */
    static uint8_t shadow[2] = {0, 0};
    uint8_t port = pin < 8 ? 0 : 1;
    if (val) shadow[port] |= bit;
    else     shadow[port] &= ~bit;
    i2c_write(mcp_sda, mcp_scl, MCP23017_ADDR, (uint8_t[]){reg, shadow[port]}, 2);
}

int mcp23017_digital_read(int pin)
{
    uint8_t reg = pin < 8 ? MCP23017_GPIOA : MCP23017_GPIOB;
    uint8_t bit = 1 << (pin & 7);
    uint8_t cmd = reg;
    i2c_write(mcp_sda, mcp_scl, MCP23017_ADDR, &cmd, 1);
    /* Simplified: can't do I2C repeated start here. Read back. */
    return 0; /* Stub — needs proper I2C read */
}

/* =============================================================
 * ST7789 Display Driver (240x240)
 * SPI: 3-wire (MOSI, SCK, CS) + DC pin
 * ============================================================= */
#define ST7789_WIDTH  240
#define ST7789_HEIGHT 240

static int tft_mosi, tft_miso, tft_sck, tft_cs, tft_dc, tft_rst;

void st7789_send_cmd(uint8_t cmd)
{
    ghost_gpio_set(tft_dc, 0);  /* command mode */
    spi_transfer_byte(tft_mosi, tft_miso, tft_sck, cmd);
}

void st7789_send_data(uint8_t data)
{
    ghost_gpio_set(tft_dc, 1);  /* data mode */
    spi_transfer_byte(tft_mosi, tft_miso, tft_sck, data);
}

void st7789_init(int mosi, int miso, int sck, int cs, int dc, int rst)
{
    tft_mosi = mosi;
    tft_miso = miso;
    tft_sck  = sck;
    tft_cs   = cs;
    tft_dc   = dc;
    tft_rst  = rst;

    spi_init_pins(mosi, miso, sck, cs);
    ghost_gpio_mode(dc, 1);
    ghost_gpio_mode(rst, 1);

    /* Hardware reset */
    ghost_gpio_set(rst, 0);
    ghost_wait_ms(10);
    ghost_gpio_set(rst, 1);
    ghost_wait_ms(120);

    spi_cs_set(cs, 0);

    /* ST7789 initialization sequence */
    st7789_send_cmd(0x01);  /* SWRESET */
    ghost_wait_ms(150);
    st7789_send_cmd(0x11);  /* SLPOUT */
    ghost_wait_ms(500);
    st7789_send_cmd(0x36);  /* MADCTL */
    st7789_send_data(0x70); /* RGB, flip X/Y */
    st7789_send_cmd(0x3A);  /* COLMOD */
    st7789_send_data(0x05); /* 16-bit color */
    st7789_send_cmd(0x21);  /* INVON */
    st7789_send_cmd(0x13);  /* NORON */
    st7789_send_cmd(0x29);  /* DISPON */
    ghost_wait_ms(100);

    spi_cs_set(cs, 1);
}

void st7789_set_window(uint16_t x0, uint16_t y0, uint16_t x1, uint16_t y1)
{
    spi_cs_set(tft_cs, 0);

    st7789_send_cmd(0x2A);  /* CASET */
    st7789_send_data(x0 >> 8);
    st7789_send_data(x0 & 0xFF);
    st7789_send_data(x1 >> 8);
    st7789_send_data(x1 & 0xFF);

    st7789_send_cmd(0x2B);  /* RASET */
    st7789_send_data(y0 >> 8);
    st7789_send_data(y0 & 0xFF);
    st7789_send_data(y1 >> 8);
    st7789_send_data(y1 & 0xFF);

    spi_cs_set(tft_cs, 1);
}

void st7789_fill_rect(uint16_t x0, uint16_t y0, uint16_t x1, uint16_t y1, uint16_t color)
{
    st7789_set_window(x0, y0, x1, y1);

    spi_cs_set(tft_cs, 0);
    st7789_send_cmd(0x2C);  /* RAMWR */
    ghost_gpio_set(tft_dc, 1);  /* data mode */

    int total = (x1 - x0 + 1) * (y1 - y0 + 1);
    int i;
    for (i = 0; i < total; i++) {
        spi_transfer_byte(tft_mosi, tft_miso, tft_sck, color >> 8);
        spi_transfer_byte(tft_mosi, tft_miso, tft_sck, color & 0xFF);
    }

    spi_cs_set(tft_cs, 1);
}

void st7789_fill(uint16_t color)
{
    st7789_fill_rect(0, 0, ST7789_WIDTH - 1, ST7789_HEIGHT - 1, color);
}

void st7789_draw_pixel(uint16_t x, uint16_t y, uint16_t color)
{
    if (x >= ST7789_WIDTH || y >= ST7789_HEIGHT) return;
    st7789_set_window(x, y, x, y);

    spi_cs_set(tft_cs, 0);
    st7789_send_cmd(0x2C);  /* RAMWR */
    ghost_gpio_set(tft_dc, 1);

    spi_transfer_byte(tft_mosi, tft_miso, tft_sck, color >> 8);
    spi_transfer_byte(tft_mosi, tft_miso, tft_sck, color & 0xFF);

    spi_cs_set(tft_cs, 1);
}

/* =============================================================
 * Shared on-device learning rules
 * ============================================================= */
#include "../plasticity.h"

/* =============================================================
 * Tensor debug print
 * ============================================================= */
void ghost_tensor_show(float *data, int len)
{
    int i;
    for (i = 0; i < len && i < 16; i++) {
        /* Would need sprintf for formatted output */
    }
}

/* =============================================================
 * Builtin stubs (minimal implementations)
 * ============================================================= */
int println(void) { return 0; }
int print(void) { return 0; }

/* Xorshift PRNG for random() */
static uint32_t prng_state = 1;

int random(void)
{
    uint32_t x = prng_state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    prng_state = x;
    return (int)(x & 0x7FFFFFFF);
}

int random_int(int max)
{
    if (max <= 0) return 0;
    return random() % max;
}

int tensor(int n) { return n; }

int millis(void) { return (int)ghost_millis(); }

/* Weak main — allows user code to override */
__attribute__((weak)) int main(void) { return 0; }


int gpio_mode(int pin, int mode) { ghost_gpio_mode(pin, mode); return 0; }
int gpio_write(int pin, int val) { ghost_gpio_set(pin, val); return 0; }
int gpio_read(int pin) { return ghost_gpio_get(pin); }
