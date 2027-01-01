#include "ghost_learn.h"

#define READY 0x47484F53u /* "GHOS" */

static float absf(float v) { return v < 0.0f ? -v : v; }

static uint32_t next_random(ghost_learner *g) { /* xorshift32 */
    uint32_t r = g->rng;
    r ^= r << 13;
    r ^= r >> 17;
    r ^= r << 5;
    return g->rng = r;
}

/* Piecewise-linear log2 for v >= 1, from the IEEE-754 bit pattern. */
static float log2_approx(float v) {
    union { float f; uint32_t u; } b;
    b.f = v;
    return (float)((int32_t)(b.u >> 23) - 127) +
           (float)(b.u & 0x7FFFFFu) / 8388608.0f;
}

/* Haar wavelet: each pass splits off the energy of one frequency band.
 * Sums stay below 2^24 and band energy below 2^56, so nothing overflows. */
static void extract(ghost_learner *g, const int16_t *s, float *out) {
    uint32_t n = g->cfg.window, f = 0;
    for (uint32_t i = 0; i < n; ++i) g->scratch[i] = s[i];
    while (n > 1) {
        int64_t energy = 0;
        n /= 2;
        for (uint32_t i = 0; i < n; ++i) {
            int32_t a = g->scratch[2 * i], b = g->scratch[2 * i + 1];
            int64_t d = (int64_t)a - b;
            energy += d * d;
            g->scratch[i] = a + b;
        }
        out[f++] = log2_approx(1.0f + (float)energy / (float)n);
    }
    out[f] = (float)g->scratch[0] / (float)g->cfg.window;
}

static void normalise(ghost_learner *g, const float *raw, int adapt) {
    uint32_t n = g->features - 1;
    if (adapt) {
        if (g->seen < 256) g->seen++;
        float rate = 1.0f / (float)g->seen;
        for (uint32_t i = 0; i < n; ++i) {
            g->mean[i] += rate * (raw[i] - g->mean[i]);
            g->spread[i] += rate * (absf(raw[i] - g->mean[i]) - g->spread[i]);
        }
    }
    for (uint32_t i = 0; i < n; ++i) {
        float v = (raw[i] - g->mean[i]) / (g->spread[i] + 0.01f);
        g->x[i] = v > 4.0f ? 4.0f : v < -4.0f ? -4.0f : v;
    }
    g->x[n] = 1.0f;
}

static int best_action(const ghost_learner *g) {
    int best = 0;
    float best_value = 0.0f;
    for (uint32_t a = 0; a < g->cfg.actions; ++a) {
        float value = 0.0f;
        for (uint32_t i = 0; i < g->features; ++i)
            value += g->weight[a][i] * g->x[i];
        if (a == 0 || value > best_value) {
            best = (int)a;
            best_value = value;
        }
    }
    return best;
}

int ghost_learn_init(ghost_learner *g, const ghost_config *c) {
    if (!g) return GHOST_ERR_ARG;
    g->ready = 0;
    if (!c || c->window < 8 || c->window > GHOST_MAX_WINDOW ||
        (c->window & (c->window - 1u)) || c->actions < 2 ||
        c->actions > GHOST_MAX_ACTIONS)
        return GHOST_ERR_ARG;
    /* Written so that NaN fails every check. */
    if (!(c->learn_rate > 0.0f && c->learn_rate <= 1.0f) ||
        !(c->explore >= 0.0f && c->explore <= 1.0f) ||
        !(c->trace_decay >= 0.0f && c->trace_decay < 1.0f))
        return GHOST_ERR_ARG;

    g->cfg = *c;
    g->rng = c->seed ? c->seed : 1u;
    g->seen = g->pending = 0;
    g->features = 2;
    for (uint32_t n = c->window; n > 1; n /= 2) g->features++;
    for (uint32_t i = 0; i < GHOST_MAX_FEATURES; ++i) {
        g->mean[i] = g->spread[i] = g->x[i] = 0.0f;
        for (uint32_t a = 0; a < GHOST_MAX_ACTIONS; ++a)
            g->weight[a][i] = g->trace[a][i] = 0.0f;
    }
    g->ready = READY;
    return GHOST_OK;
}

int ghost_learn_act(ghost_learner *g, const int16_t *samples) {
    float raw[GHOST_MAX_FEATURES];
    if (!g || !samples) return GHOST_ERR_ARG;
    if (g->ready != READY) return GHOST_ERR_STATE;
    extract(g, samples, raw);
    normalise(g, raw, 1);

    int action = best_action(g);
    if ((float)(next_random(g) >> 8) / 16777216.0f < g->cfg.explore)
        action = (int)((next_random(g) >> 8) % g->cfg.actions);

    for (uint32_t a = 0; a < g->cfg.actions; ++a)
        for (uint32_t i = 0; i < g->features; ++i) {
            g->trace[a][i] *= g->cfg.trace_decay;
            if ((int)a == action) g->trace[a][i] += g->x[i];
        }
    g->pending = 1;
    return action;
}

/* Normalised least mean squares on the trace. Dividing by the trace energy
 * means one update can never overshoot its target for learn_rate <= 1. */
int ghost_learn_reward(ghost_learner *g, float reward) {
    if (!g) return GHOST_ERR_ARG;
    if (g->ready != READY || !g->pending) return GHOST_ERR_STATE;
    if (!(reward >= -1.0f && reward <= 1.0f)) return GHOST_ERR_VALUE;

    float expected = 0.0f, energy = 0.01f;
    for (uint32_t a = 0; a < g->cfg.actions; ++a)
        for (uint32_t i = 0; i < g->features; ++i) {
            expected += g->weight[a][i] * g->trace[a][i];
            energy += g->trace[a][i] * g->trace[a][i];
        }
    float step = g->cfg.learn_rate * (reward - expected) / energy;
    for (uint32_t a = 0; a < g->cfg.actions; ++a)
        for (uint32_t i = 0; i < g->features; ++i) {
            g->weight[a][i] += step * g->trace[a][i];
            g->trace[a][i] = 0.0f;
        }
    g->pending = 0;
    return GHOST_OK;
}

int ghost_learn_predict(ghost_learner *g, const int16_t *samples) {
    float raw[GHOST_MAX_FEATURES];
    if (!g || !samples) return GHOST_ERR_ARG;
    if (g->ready != READY) return GHOST_ERR_STATE;
    extract(g, samples, raw);
    normalise(g, raw, 0);
    return best_action(g);
}
