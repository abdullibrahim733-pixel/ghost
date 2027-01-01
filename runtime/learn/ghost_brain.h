/* Integer-only learning API for Ghost programs: one learner per program.
 * Negative results are ghost_status errors. */
#ifndef GHOST_BRAIN_H
#define GHOST_BRAIN_H

int brain_init(int window, int actions); /* window 8..256, power of two */
int brain_sample(int value);  /* 1 when the window is full, otherwise 0 */
int brain_act(void);          /* choose while learning; needs a full window */
int brain_predict(void);      /* best answer, changes nothing learned */
int brain_reward(int percent); /* -100 (wrong) to 100 (right) */

#endif
