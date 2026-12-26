/*
 * e1_data.c
 * Parameters of the model 'e1'.
 */
#include "e1.h"
#include <math.h>

P_e1_T e1_P = {
  5.0, /* Value of 'e1/c' */
  1.0, /* Amplitude of 'e1/s' */
  0.0, /* Bias of 'e1/s' */
  { 1.0, 2.0 }, /* Frequency of 'e1/s' */
  0.0, /* Phase of 'e1/s' */
  2.0, /* Gain of 'e1/g' */
  1.0, /* InitialCondition of 'e1/x' */
};
