#ifndef GHOST_COMMON_H
#define GHOST_COMMON_H
#include <stdint.h>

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
int print(void);
int println(void);
#endif
