#ifndef GHOST_COMMON_H
#define GHOST_COMMON_H
#include <stdint.h>
#include "learn/ghost_brain.h"

void ghost_wait_ms(uint32_t ms);
void ghost_reward(float *weights, uint32_t len, float amount);
void ghost_punish(float *weights, uint32_t len, float amount);
void ghost_mutate_lifecycle(float *weights, uint32_t len, float threshold);
void ghost_tensor_show(float *data, int len);
int gpio_mode(int pin, int mode);
int gpio_write(int pin, int val);
int gpio_read(int pin);
int random(void);
int random_int(int max);
int millis(void);
int adc_read(int pin); /* 0..4095, or -1 if unsupported or not responding */
int print(void);
int println(void);
void ghost_print_str(const char *s);
void ghost_print_int(int v);
void ghost_print_i64(int64_t v);
void ghost_print_u64(uint64_t v);
void ghost_print_float(float v);
void ghost_print_tensor(const float *data, int len);
#define ghost_print(v) _Generic((v), \
    char *: ghost_print_str, const char *: ghost_print_str, \
    float: ghost_print_float, double: ghost_print_float, \
    long: ghost_print_i64, long long: ghost_print_i64, \
    unsigned: ghost_print_u64, unsigned long: ghost_print_u64, \
    unsigned long long: ghost_print_u64, \
    default: ghost_print_int)(v)
#endif
