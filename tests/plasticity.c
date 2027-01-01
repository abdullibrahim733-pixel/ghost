#include <assert.h>
#include "../runtime/plasticity.h"

int main(void) {
    float w[] = {0.0f, 0.0f, 1.0f, -0.5f, 99.0f};
    ghost_reward(w, 4, 500.0f);
    assert(w[0] == 0.5f && w[2] == 1.5f && w[3] == 0.0f);
    ghost_punish(w, 4, 500.0f);
    assert(w[0] == 0.0f && w[2] == 1.0f && w[3] == -0.5f);
    ghost_mutate_lifecycle(w, 4, 0.5f);
    assert(w[0] == 0.0f && w[1] == 0.01f);
    assert(w[2] == 1.0f && w[3] == -0.5f && w[4] == 99.0f);
    return 0;
}
