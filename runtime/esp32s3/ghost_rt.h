/* Ghost Runtime — ESP32-S3 HAL prototypes
 * Declarations for the C FFI builtins callable from Ghost programs.
 * The C backend emits `#include "ghost_rt.h"` for embedded targets.
 */
#ifndef GHOST_RT_H
#define GHOST_RT_H

#include <stdint.h>

/* ---- GPIO ---- */
void    ghost_gpio_mode(int pin, int mode);
void    ghost_gpio_set(int pin, int level);
int     ghost_gpio_get(int pin);

/* ---- Timing ---- */
void    ghost_wait_ms(uint32_t ms);
uint32_t ghost_millis(void);

/* ---- UART (debug console) ---- */
void    uart_init_pins(int tx, int rx);
void    uart_puts(const char *s);
void    uart_putc(char c);
char    uart_getc(void);

/* ---- I2C (bit-bang; MCP23017 keypad expander) ---- */
int     i2c_write(int sda, int scl, uint8_t addr, const uint8_t *data, int len);
int     i2c_read(int sda, int scl, uint8_t addr, uint8_t *buf, int len);

/* ---- SPI / ST7789 display ---- */
void    st7789_init(int mosi, int miso, int sck, int cs, int dc, int rst);
void    st7789_fill(uint16_t color);
void    st7789_draw_char(int x, int y, char c, uint16_t fg, uint16_t bg);
void    st7789_draw_text(int x, int y, const char *s, uint16_t fg, uint16_t bg);

/* ---- Keypad (via MCP23017) ---- */
int     keypad_read(void);

/* ---- Misc ---- */
void    ghost_delay_loop(uint32_t n);

#endif /* GHOST_RT_H */
