/* Ghost compiler v0.1 - C Backend */
#include <stdint.h>
#include <stdbool.h>
#include "ghost_rt.h"

void main() {
    float weights[3] = {0};
    gpio_mode(5, 1);
    int32_t epoch = 0;
    ((void)("Edge AI Sensor Learning Demo"), println());
    ((void)("Initial weights: "), print());
    ghost_tensor_show(weights, 3);
    for (;;) {
      /* loop loop_0 */
        if ((epoch >= 5)) {
            break;
        }
        int32_t sensor = random_int(100);
        ((void)("sensor="), print());
        ((void)(sensor), print());
        ((void)(" epoch="), print());
        ((void)(epoch), print());
        ((void)(" "), print());
        if ((sensor > 50)) {
            gpio_write(5, 1);
            ghost_reward(weights, 3, 0.1f);
            ((void)("HIGH \342\206\222 reward"), println());
        } else {
            gpio_write(5, 0);
            ghost_punish(weights, 3, 0.05f);
            ((void)("LOW \342\206\222 punish"), println());
        }
        ghost_mutate_lifecycle(weights, 3, 0.02f);
        epoch = (epoch + 1);
        ghost_wait_ms(200);
    }
    ((void)("Final weights: "), print());
    ghost_tensor_show(weights, 3);
    ((void)("Learning complete!"), println());
    return;
}
