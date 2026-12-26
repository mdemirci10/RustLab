/* An S-function in C: a filter that moves a part of the way to its input at every sample.
   Its parameters are that part, from 0 to 1, and the sample time.
   Compile it with  mex smoother.c ; see s_function.m. */
#define S_FUNCTION_NAME smoother
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

#define PART(S) mxGetScalar(ssGetSFcnParam(S, 0))
#define PERIOD(S) mxGetScalar(ssGetSFcnParam(S, 1))

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 2);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 1) || !ssSetNumOutputPorts(S, 1)) return;
    ssSetInputPortWidth(S, 0, 1);
    ssSetInputPortRequiredContiguous(S, 0, 1);
    ssSetInputPortDirectFeedThrough(S, 0, 0);
    ssSetOutputPortWidth(S, 0, 1);
    ssSetNumDiscStates(S, 1);
    ssSetNumSampleTimes(S, 1);
}
static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, PERIOD(S));
    ssSetOffsetTime(S, 0, 0.0);
}
#define MDL_INITIALIZE_CONDITIONS
static void mdlInitializeConditions(SimStruct *S)
{
    ssGetRealDiscStates(S)[0] = 0.0;
}
static void mdlOutputs(SimStruct *S, int_T tid)
{
    ssGetOutputPortRealSignal(S, 0)[0] = ssGetRealDiscStates(S)[0];
}
#define MDL_UPDATE
static void mdlUpdate(SimStruct *S, int_T tid)
{
    const real_T *u = ssGetInputPortRealSignal(S, 0);
    real_T *x = ssGetRealDiscStates(S);
    x[0] += PART(S) * (u[0] - x[0]);
}
static void mdlTerminate(SimStruct *S)
{
}
#include "simulink.c"
