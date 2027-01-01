#include <assert.h>
#include "../runtime/plasticity.h"

extern void train(void);
static unsigned calls;

void ghost_tensor_show(float *values, int len) {
    assert(len == 3);
    if (calls == 0) {
        assert(values[0] == 0.25f && values[1] == 0.25f && values[2] == 0.25f);
    } else {
        assert(values[0] == 0.0f && values[1] == 0.01f && values[2] == 0.02f);
    }
    ++calls;
}

int main(void) {
    train();
    assert(calls == 2);
    return 0;
}
