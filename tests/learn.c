/* Host test on synthetic raw signals. The learner never receives a label,
 * only +1 or -1 after it acts. Accuracy is measured on fresh windows. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include "../runtime/learn/ghost_learn.h"

#define CHECK(c) do { if (!(c)) { \
    printf("FAILED line %d: %s\n", __LINE__, #c); exit(1); } } while (0)
#define N 64

static uint32_t lcg;
static float uniform(void) {
    lcg = lcg * 1664525u + 1013904223u;
    return (float)(lcg >> 8) / 16777216.0f;
}

/* 0: idle noise, 1: slow vibration, 2: fast vibration.
 * Amplitude, phase, frequency and offset vary on every window. */
static void signal(int kind, int16_t *s) {
    float amp = 300.0f + 500.0f * uniform(), phase = 6.2832f * uniform();
    float cycles = kind == 1 ? 2.0f + uniform() : 14.0f + 4.0f * uniform();
    float offset = 2048.0f + 100.0f * (uniform() - 0.5f);
    for (int i = 0; i < N; ++i) {
        float v = offset + 200.0f * (uniform() - 0.5f);
        if (kind) v += amp * sinf(phase + 6.2832f * cycles * (float)i / N);
        s[i] = (int16_t)v;
    }
}

static int pick(void) { return (int)(uniform() * 3.0f) % 3; }

static float accuracy(ghost_learner *g, int shift) {
    int16_t s[N];
    int right = 0;
    for (int i = 0; i < 1000; ++i) {
        int k = pick();
        signal(k, s);
        right += ghost_learn_predict(g, s) == (k + shift) % 3;
    }
    return (float)right / 1000.0f;
}

/* distractors: unrelated decisions between the cue and its reward */
static void train(ghost_learner *g, int trials, int shift, int random_reward,
                  int distractors) {
    int16_t s[N];
    for (int t = 0; t < trials; ++t) {
        int k = pick();
        signal(k, s);
        int good = ghost_learn_act(g, s) == (k + shift) % 3;
        for (int d = 0; d < distractors; ++d) {
            signal(pick(), s);
            CHECK(ghost_learn_act(g, s) >= 0);
        }
        if (random_reward) good = uniform() < 0.333f;
        CHECK(ghost_learn_reward(g, good ? 1.0f : -1.0f) == GHOST_OK);
    }
}

static void test_bad_input(void) {
    static ghost_learner g;
    int16_t s[N] = {0};
    const ghost_config ok = {N, 3, 0.1f, 0.1f, 0.0f, 1};
    ghost_config c = ok;
    CHECK(ghost_learn_act(&g, s) == GHOST_ERR_STATE);
    CHECK(ghost_learn_init(0, &ok) == GHOST_ERR_ARG);
    CHECK(ghost_learn_init(&g, 0) == GHOST_ERR_ARG);
    c.window = 48; CHECK(ghost_learn_init(&g, &c) == GHOST_ERR_ARG);
    c.window = 512; CHECK(ghost_learn_init(&g, &c) == GHOST_ERR_ARG);
    c = ok; c.actions = 9; CHECK(ghost_learn_init(&g, &c) == GHOST_ERR_ARG);
    c = ok; c.learn_rate = NAN; CHECK(ghost_learn_init(&g, &c) == GHOST_ERR_ARG);
    CHECK(ghost_learn_act(&g, s) == GHOST_ERR_STATE);
    CHECK(ghost_learn_init(&g, &ok) == GHOST_OK);
    CHECK(ghost_learn_reward(&g, 1.0f) == GHOST_ERR_STATE);
    CHECK(ghost_learn_act(&g, 0) == GHOST_ERR_ARG);
    CHECK(ghost_learn_act(&g, s) >= 0);
    CHECK(ghost_learn_reward(&g, NAN) == GHOST_ERR_VALUE);
    CHECK(ghost_learn_reward(&g, 2.0f) == GHOST_ERR_VALUE);
    CHECK(ghost_learn_reward(&g, 1.0f) == GHOST_OK);
}

/* Largest window, full-scale samples, highest rate: weights stay finite. */
static void test_extremes(void) {
    static ghost_learner g;
    int16_t s[GHOST_MAX_WINDOW];
    const ghost_config c = {GHOST_MAX_WINDOW, 8, 1.0f, 0.5f, 0.99f, 0};
    CHECK(ghost_learn_init(&g, &c) == GHOST_OK);
    for (int t = 0; t < 20000; ++t) {
        int mode = (int)(uniform() * 4.0f);
        for (unsigned i = 0; i < GHOST_MAX_WINDOW; ++i)
            s[i] = mode == 0 ? 0 : mode == 1 ? INT16_MIN
                 : mode == 2 ? ((i & 1) ? INT16_MAX : INT16_MIN)
                 : (int16_t)((i & 128) ? INT16_MAX : INT16_MIN);
        CHECK(ghost_learn_act(&g, s) >= 0);
        if (t % 3 == 0)
            CHECK(ghost_learn_reward(&g, uniform() < 0.5f ? 1.0f : -1.0f) == 0);
    }
    for (unsigned a = 0; a < GHOST_MAX_ACTIONS; ++a)
        for (unsigned i = 0; i < GHOST_MAX_FEATURES; ++i)
            CHECK(isfinite(g.weight[a][i]) && fabsf(g.weight[a][i]) < 1000.0f);
}

int main(void) {
    static ghost_learner g;
    float worst[5] = {1, 1, 1, 1, 1}, sum[5] = {0}, control_max = 0;
    const int seeds = 20;
    test_bad_input();
    test_extremes();
    for (int seed = 1; seed <= seeds; ++seed) {
        float r[5];
        ghost_config c = {N, 3, 0.1f, 0.1f, 0.0f, (uint32_t)seed};
        lcg = (uint32_t)seed * 7919u;
        CHECK(ghost_learn_init(&g, &c) == GHOST_OK);
        train(&g, 300, 0, 0, 0);
        r[0] = accuracy(&g, 0);
        train(&g, 1200, 0, 0, 0);
        r[1] = accuracy(&g, 0);
        train(&g, 1500, 1, 0, 0); /* same signals, new correct answers */
        r[2] = accuracy(&g, 1);

        c.trace_decay = 0.8f;
        c.learn_rate = 0.05f;
        CHECK(ghost_learn_init(&g, &c) == GHOST_OK);
        train(&g, 5000, 0, 0, 2);
        r[3] = accuracy(&g, 0);

        c.trace_decay = 0.0f;
        CHECK(ghost_learn_init(&g, &c) == GHOST_OK);
        train(&g, 1500, 0, 1, 0);
        r[4] = accuracy(&g, 0);
        if (r[4] > control_max) control_max = r[4];
        for (int i = 0; i < 5; ++i) {
            sum[i] += r[i];
            if (r[i] < worst[i]) worst[i] = r[i];
        }
    }
    const char *name[] = {"300 rewards", "1500 rewards", "rules changed",
                          "delayed reward", "random reward (control)"};
    printf("state: %u bytes, chance: 33%%, seeds: %d\n",
           (unsigned)sizeof g, seeds);
    for (int i = 0; i < 5; ++i)
        printf("%-24s mean %5.1f%%  worst %5.1f%%\n", name[i],
               100.0 * sum[i] / seeds, 100.0 * worst[i]);
    printf("control best %.1f%%\n", 100.0 * control_max);
    CHECK(worst[1] > 0.9f);
    CHECK(worst[2] > 0.9f);
    CHECK(worst[3] > 0.8f);
    CHECK(sum[4] / seeds < 0.5f);
    return 0;
}
