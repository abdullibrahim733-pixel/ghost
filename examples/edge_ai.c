/* Ghost compiler v0.1 - C Backend */
#include <stdint.h>
#include <stdbool.h>

void main() {
    float weights[3];
    int32_t epoch = 0;
    println("Edge AI Sensor Learning Demo");
    print("Initial weights: ");
    ghost_tensor_show(weights, 3);
    for (;;) {
      /* loop loop_0 */
        if ((epoch >= 5)) {
            break;
        }
        int32_t sensor = random_int(100);
        print("sensor=");
        print(sensor);
        print(" epoch=");
        print(epoch);
        print(" ");
        if ((sensor > 50)) {
            gpio_write(5, 1);
            ghost_reward(weights, 3, 0.1f);
            println("HIGH \u{e2}\u{86}\u{92} reward");
        } else {
            gpio_write(5, 0);
            ghost_punish(weights, 3, 0.05f);
            println("LOW \u{e2}\u{86}\u{92} punish");
        }
        ghost_mutate_lifecycle(weights, 3, 0.02f);
        epoch = (epoch + 1);
        ghost_wait_ms(200);
    }
    print("Final weights: ");
    ghost_tensor_show(weights, 3);
    println("Learning complete!");
    return;
}

