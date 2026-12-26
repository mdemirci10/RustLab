/*
 * Runs the model and prints a table with its outputs: time, then one column for each signal.
 * An argument gives another stop time. On a device, call m_step from a timer instead.
 */
#include "m.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv)
{
  const real_T stop = argc > 1 ? atof(argv[1]) : M_STOP;
  m_initialize();
  puts("time,o_1,o_2");
  for (;;) {
    const real_T t = m_M.t;
    if (t > stop + 1e-9 * M_STEP) {
      break;
    }
    m_step();
    printf("%.17g", t);
    printf(",%.17g", m_Y.o_1);
    printf(",%.17g", m_Y.o_2);
    putchar('\n');
    if (m_M.error != NULL) {
      fprintf(stderr, "%s (time %g)\n", m_M.error, t);
      return 1;
    }
    if (m_M.stop) {
      break;
    }
  }
  m_terminate();
  return 0;
}
