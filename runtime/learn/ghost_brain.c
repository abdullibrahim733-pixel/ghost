#include "ghost_brain.h"
#include "ghost_learn.h"

/* The host VM defines this as _Thread_local, so programs running on different
 * threads do not share a learner. */
#ifndef GHOST_BRAIN_STORAGE
#define GHOST_BRAIN_STORAGE
#endif

static GHOST_BRAIN_STORAGE ghost_learner learner;
static GHOST_BRAIN_STORAGE int16_t window_buffer[GHOST_MAX_WINDOW];
static GHOST_BRAIN_STORAGE uint32_t filled, window_size;

int brain_init(int window, int actions) {
    filled = window_size = 0;
    if (window < 0 || window > (int)GHOST_MAX_WINDOW || actions < 0 ||
        actions > (int)GHOST_MAX_ACTIONS) {
        ghost_learn_init(&learner, 0); /* leave it unusable */
        return GHOST_ERR_ARG;
    }
    const ghost_config config = {(uint16_t)window, (uint8_t)actions,
                                 0.1f, 0.1f, 0.0f, 1};
    int status = ghost_learn_init(&learner, &config);
    if (status == GHOST_OK) window_size = (uint32_t)window;
    return status;
}

int brain_sample(int value) {
    if (!window_size || filled == window_size) return GHOST_ERR_STATE;
    if (value < INT16_MIN || value > INT16_MAX) return GHOST_ERR_VALUE;
    window_buffer[filled++] = (int16_t)value;
    return filled == window_size;
}

static int decide(int (*fn)(ghost_learner *, const int16_t *)) {
    if (!window_size || filled != window_size) return GHOST_ERR_STATE;
    filled = 0;
    return fn(&learner, window_buffer);
}

int brain_act(void) { return decide(ghost_learn_act); }
int brain_predict(void) { return decide(ghost_learn_predict); }

int brain_reward(int percent) {
    if (percent < -100 || percent > 100) return GHOST_ERR_VALUE;
    return ghost_learn_reward(&learner, (float)percent / 100.0f);
}
