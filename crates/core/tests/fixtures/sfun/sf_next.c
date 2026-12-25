/* A variable sample time: the time to the next sample doubles. */
#define S_FUNCTION_NAME sf_next
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 0);
    if (!ssSetNumInputPorts(S, 0) || !ssSetNumOutputPorts(S, 1)) return;
    ssSetOutputPortWidth(S, 0, 1);
    ssSetNumSampleTimes(S, 1);
    ssSetNumDiscStates(S, 1);
}
static void mdlInitializeSampleTimes(SimStruct *S) { ssSetSampleTime(S, 0, VARIABLE_SAMPLE_TIME); }
#define MDL_INITIALIZE_CONDITIONS
static void mdlInitializeConditions(SimStruct *S) { ssGetRealDiscStates(S)[0] = 0.125; }
#define MDL_GET_TIME_OF_NEXT_VAR_HIT
static void mdlGetTimeOfNextVarHit(SimStruct *S) { ssSetTNext(S, ssGetT(S) + ssGetRealDiscStates(S)[0]); }
static void mdlOutputs(SimStruct *S, int_T tid) { UNUSED_ARG(tid); ssGetOutputPortRealSignal(S, 0)[0] = ssGetT(S); }
#define MDL_UPDATE
static void mdlUpdate(SimStruct *S, int_T tid) { UNUSED_ARG(tid); ssGetRealDiscStates(S)[0] *= 2; }
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#include "simulink.c"
