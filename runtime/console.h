/* Included once by each board's runtime, which defines ghost_putc(). */
#ifndef GHOST_CONSOLE_H
#define GHOST_CONSOLE_H
#include <stdint.h>

static void ghost_putc(char c);

void ghost_print_str(const char *s) {
    while (*s) {
        if (*s == '\n') ghost_putc('\r');
        ghost_putc(*s++);
    }
}

static void print_digits(uint32_t v, int min_digits) {
    char buf[10];
    int n = 0;
    do { buf[n++] = (char)('0' + v % 10u); v /= 10u; } while (v || n < min_digits);
    while (n) ghost_putc(buf[--n]);
}

void ghost_print_int(int v) {
    if (v < 0) ghost_putc('-');
    print_digits(v < 0 ? 0u - (uint32_t)v : (uint32_t)v, 1);
}

void ghost_print_u64(uint64_t v) {
    char buf[20];
    int n = 0;
    do { buf[n++] = (char)('0' + (int)(v % 10u)); v /= 10u; } while (v);
    while (n) ghost_putc(buf[--n]);
}

void ghost_print_i64(int64_t v) {
    if (v < 0) ghost_putc('-');
    ghost_print_u64(v < 0 ? 0u - (uint64_t)v : (uint64_t)v);
}

/* Six decimals, like the host VM. Huge values are marked, not wrapped. */
void ghost_print_float(float v) {
    if (v != v) { ghost_print_str("nan"); return; }
    if (v < 0.0f) { ghost_putc('-'); v = -v; }
    if (v >= 4294967040.0f) { ghost_print_str("(too large)"); return; }
    uint32_t whole = (uint32_t)v;
    uint32_t part = (uint32_t)((v - (float)whole) * 1000000.0f + 0.5f);
    if (part >= 1000000u) { whole++; part -= 1000000u; }
    print_digits(whole, 1);
    ghost_putc('.');
    print_digits(part, 6);
}

int print(void) { return 0; }
int println(void) { ghost_print_str("\n"); return 0; }

void ghost_print_tensor(const float *data, int len) {
    ghost_print_str("Tensor[");
    ghost_print_int(len);
    ghost_print_str("]: [");
    for (int i = 0; i < len; ++i) {
        if (i) ghost_print_str(", ");
        ghost_print_float(data[i]);
    }
    ghost_print_str("]");
}

void ghost_tensor_show(float *data, int len) {
    ghost_print_tensor(data, len);
    ghost_print_str("\n");
}

/* xorshift32. The same sequence on every boot, so runs are repeatable. */
int random(void) {
    static uint32_t state = 2463534242u;
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return (int)(state >> 1);
}

int random_int(int max) { return max > 0 ? random() % max : 0; }

/* Compilers may emit these calls even in freestanding code. */
__attribute__((weak)) void *memset(void *d, int c, __SIZE_TYPE__ n) {
    volatile unsigned char *p = d;
    while (n--) *p++ = (unsigned char)c;
    return d;
}
__attribute__((weak)) void *memcpy(void *d, const void *s, __SIZE_TYPE__ n) {
    volatile unsigned char *p = d;
    const unsigned char *q = s;
    while (n--) *p++ = *q++;
    return d;
}
#endif
