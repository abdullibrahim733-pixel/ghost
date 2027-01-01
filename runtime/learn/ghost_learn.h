/* Ghost Learn: on-device learning from raw samples and a reward signal.
 *
 * Plain C99. No heap, no libc, no libm, no training on a PC.
 *
 *   raw window -> wavelet band energies -> adaptive normalisation
 *              -> one value per action  -> chosen action
 *   reward     -> prediction error      -> weight change
 *
 * Ideas borrowed from the brain, as engineering approximations:
 *   - reward prediction error (dopamine-like): only surprise changes weights
 *   - eligibility traces: recently used weights receive credit for late reward
 *   - habituation: each input is measured against its own recent history
 * This is a linear learner. It is not a simulation of a brain.
 */
#ifndef GHOST_LEARN_H
#define GHOST_LEARN_H
#include <stdint.h>

#define GHOST_MAX_WINDOW 256u
#define GHOST_MAX_ACTIONS 8u
/* log2(GHOST_MAX_WINDOW) wavelet bands + signal level + constant bias */
#define GHOST_MAX_FEATURES 10u

typedef enum {
    GHOST_OK = 0,
    GHOST_ERR_ARG = -1,   /* null pointer or setting outside its range */
    GHOST_ERR_STATE = -2, /* not initialised, or reward before any action */
    GHOST_ERR_VALUE = -3  /* reward is NaN or outside [-1, 1] */
} ghost_status;

typedef struct {
    uint16_t window;    /* samples per decision: power of two, 8..256 */
    uint8_t actions;    /* number of choices: 2..8 */
    float learn_rate;   /* (0, 1]; 0.1 is a good start */
    float explore;      /* [0, 1]: chance of trying a random action */
    float trace_decay;  /* [0, 1): 0 when reward follows each action */
    uint32_t seed;      /* any value */
} ghost_config;

/* Treat the contents as private. Allocate statically: about 2 KB. */
typedef struct {
    ghost_config cfg;
    uint32_t ready, rng, seen, pending;
    uint32_t features;
    float mean[GHOST_MAX_FEATURES], spread[GHOST_MAX_FEATURES];
    float x[GHOST_MAX_FEATURES];
    float weight[GHOST_MAX_ACTIONS][GHOST_MAX_FEATURES];
    float trace[GHOST_MAX_ACTIONS][GHOST_MAX_FEATURES];
    int32_t scratch[GHOST_MAX_WINDOW];
} ghost_learner;

/* Returns GHOST_OK or an error. A rejected config leaves *g unusable. */
int ghost_learn_init(ghost_learner *g, const ghost_config *cfg);

/* Training step. Reads cfg.window raw samples, returns an action >= 0
 * (sometimes exploratory) or a negative error. */
int ghost_learn_act(ghost_learner *g, const int16_t *samples);

/* Reward in [-1, 1] for the actions since the previous reward. */
int ghost_learn_reward(ghost_learner *g, float reward);

/* Best known action. Never explores and changes no learned state. */
int ghost_learn_predict(ghost_learner *g, const int16_t *samples);

#endif
