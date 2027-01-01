/* Host stand-in for a board: console on stdout, no pins. Lets generated C and
 * LLVM code run with the same console and learning library as the chips. */
#include <unistd.h>
#define random ghost_random
#include "../runtime/ghost_common.h"
static void ghost_putc(char c) { if (write(1, &c, 1) != 1) _exit(1); }
#include "../runtime/console.h"
#include "../runtime/plasticity.h"
extern void ghost_main(void);
int main(void) { ghost_main(); return 0; }
