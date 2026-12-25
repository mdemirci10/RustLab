/* The absolute value; the mode vector keeps the sign within a step. */
#define S_FUNCTION_NAME sf_abs
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 0);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 1) || !ssSetNumOutputPorts(S, 1)) return;
    ssSetInputPortWidth(S, 0, DYNAMICALLY_SIZED);
    ssSetInputPortDirectFeedThrough(S, 0, 1);
    ssSetOutputPortWidth(S, 0, DYNAMICALLY_SIZED);
    ssSetNumSampleTimes(S, 1);
    ssSetNumModes(S, DYNAMICALLY_SIZED);
    ssSetNumNonsampledZCs(S, DYNAMICALLY_SIZED);
}
static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, CONTINUOUS_SAMPLE_TIME);
    ssSetOffsetTime(S, 0, 0.0);
}
static void mdlOutputs(SimStruct *S, int_T tid)
{
    InputRealPtrsType u = ssGetInputPortRealSignalPtrs(S, 0);
    real_T *y = ssGetOutputPortRealSignal(S, 0);
    int_T *mode = ssGetModeVector(S), k;
    UNUSED_ARG(tid);
    if (ssIsMajorTimeStep(S)) for (k = 0; k < ssGetInputPortWidth(S, 0); k++) mode[k] = *u[k] >= 0.0;
    for (k = 0; k < ssGetInputPortWidth(S, 0); k++) y[k] = mode[k] ? *u[k] : -(*u[k]);
}
#define MDL_ZERO_CROSSINGS
static void mdlZeroCrossings(SimStruct *S)
{
    InputRealPtrsType u = ssGetInputPortRealSignalPtrs(S, 0);
    int_T k;
    for (k = 0; k < ssGetNumNonsampledZCs(S); k++) ssGetNonsampledZCs(S)[k] = *u[k];
}
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#ifdef MATLAB_MEX_FILE
#include "simulink.c"
#else
#include "cg_sfun.h"
#endif
