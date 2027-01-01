/* Runs the real ESP32-S3 runtime on a Linux host, with registers as plain
 * memory at their hardware addresses. Checks which registers are programmed,
 * not how a real chip reacts. */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#define random ghost_random
#include "../runtime/esp32s3/ghost_rt.c"

#define CHECK(c) do { if (!(c)) { \
    fprintf(stderr, "FAILED line %d: %s\n", __LINE__, #c); exit(1); } } while (0)

int main(void) {
    void *base = (void *)0x60000000u;
    CHECK(mmap(base, 0x24000, PROT_READ | PROT_WRITE,
               MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0) == base);

    uart_init_pins(43, 44);               /* boot ROM set-up stays as it is */
    CHECK(REG(0x60004600u) == 0 && REG(0x60004184u) == 0);
    CHECK(REG(0x600090B0u) == 0);

    uart_init_pins(17, 18);
    CHECK(REG(0x60004554u + 4 * 17) == 12u);      /* U0TXD drives GPIO17 */
    CHECK(REG(0x60004024u) == 1u << 17);          /* output enabled */
    CHECK(REG(0x60004184u) == ((1u << 7) | 18u)); /* U0RXD reads GPIO18 */
    CHECK(REG(0x60009004u + 4 * 18) & 1u << 9);   /* input buffer on */

    uart_init_pins(-1, 99);               /* ignored */
    CHECK(REG(0x60004184u) == ((1u << 7) | 18u));

    ghost_gpio_mode(40, 1);
    CHECK(REG(0x60004030u) == 1u << 8 && REG(0x600045F4u) == 256u);
    CHECK(adc_read(0) == -1 && adc_read(11) == -1);
    CHECK(adc_read(1) == -1);             /* never finishes: no hang */
    puts("ESP32-S3 driver register checks passed");
    return 0;
}
