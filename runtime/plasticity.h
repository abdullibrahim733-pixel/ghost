/* Included once by each board's runtime. No heap, libc or random state. */
#ifndef GHOST_PLASTICITY_H
#define GHOST_PLASTICITY_H
#include <stdint.h>

void ghost_reward(float *weights, uint32_t len, float amount) {
    const float delta = 0.001f * amount;
    for (uint32_t i = 0; i < len; ++i) weights[i] += delta;
}

void ghost_punish(float *weights, uint32_t len, float amount) {
    ghost_reward(weights, len, -amount);
}

void ghost_mutate_lifecycle(float *weights, uint32_t len, float threshold) {
    for (uint32_t i = 0; i < len; ++i) {
        if (-threshold < weights[i] && weights[i] < threshold)
            weights[i] = (float)(i % 100u) / 100.0f;
    }
}
#endif
