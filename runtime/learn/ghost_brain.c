#include "ghost_brain.h"
#include "ghost_learn.h"

struct ghost_brain {
    ghost_learner learner;
    int16_t samples[GHOST_MAX_WINDOW];
    uint32_t filled, window;
};

unsigned ghost_brain_size(void) { return sizeof(ghost_brain); }

int ghost_brain_init(ghost_brain *b, int window, int actions) {
    b->filled = b->window = 0;
    if (window < 0 || window > (int)GHOST_MAX_WINDOW || actions < 0 ||
        actions > (int)GHOST_MAX_ACTIONS) {
        ghost_learn_init(&b->learner, 0); /* leave it unusable */
        return GHOST_ERR_ARG;
    }
    const ghost_config config = {(uint16_t)window, (uint8_t)actions,
                                 0.1f, 0.1f, 0.0f, 1};
    int status = ghost_learn_init(&b->learner, &config);
    if (status == GHOST_OK) b->window = (uint32_t)window;
    return status;
}

int ghost_brain_sample(ghost_brain *b, int value) {
    if (!b->window || b->filled == b->window) return GHOST_ERR_STATE;
    if (value < INT16_MIN || value > INT16_MAX) return GHOST_ERR_VALUE;
    b->samples[b->filled++] = (int16_t)value;
    return b->filled == b->window;
}

static int decide(ghost_brain *b, int (*fn)(ghost_learner *, const int16_t *)) {
    if (!b->window || b->filled != b->window) return GHOST_ERR_STATE;
    b->filled = 0;
    return fn(&b->learner, b->samples);
}

int ghost_brain_act(ghost_brain *b) { return decide(b, ghost_learn_act); }
int ghost_brain_predict(ghost_brain *b) { return decide(b, ghost_learn_predict); }

int ghost_brain_reward(ghost_brain *b, int percent) {
    if (percent < -100 || percent > 100) return GHOST_ERR_VALUE;
    return ghost_learn_reward(&b->learner, (float)percent / 100.0f);
}

/* The one learner of a program on a board. */
static ghost_brain program;

int brain_init(int window, int actions) {
    return ghost_brain_init(&program, window, actions);
}
int brain_sample(int value) { return ghost_brain_sample(&program, value); }
int brain_act(void) { return ghost_brain_act(&program); }
int brain_predict(void) { return ghost_brain_predict(&program); }
int brain_reward(int percent) { return ghost_brain_reward(&program, percent); }
