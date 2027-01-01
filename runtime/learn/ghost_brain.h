/* Integer-only learning API for Ghost programs: one learner per program.
 * Negative results are ghost_status errors. */
#ifndef GHOST_BRAIN_H
#define GHOST_BRAIN_H

int brain_init(int window, int actions); /* window 8..256, power of two */
int brain_sample(int value);  /* 1 when the window is full, otherwise 0 */
int brain_act(void);          /* choose while learning; needs a full window */
int brain_predict(void);      /* best answer, changes nothing learned */
int brain_reward(int percent); /* -100 (wrong) to 100 (right) */

/* The same calls on a learner owned by the caller. The host VM uses these to
 * give every program its own. Provide ghost_brain_size() zeroed bytes, aligned
 * for any type. */
typedef struct ghost_brain ghost_brain;
unsigned ghost_brain_size(void);
int ghost_brain_init(ghost_brain *b, int window, int actions);
int ghost_brain_sample(ghost_brain *b, int value);
int ghost_brain_act(ghost_brain *b);
int ghost_brain_predict(ghost_brain *b);
int ghost_brain_reward(ghost_brain *b, int percent);

#endif
