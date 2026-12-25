/* Calls the subsystem at its first output as often as its input says; the second output counts. */
#define S_FUNCTION_NAME sf_calls
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 1);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 1) || !ssSetNumOutputPorts(S, 2)) return;
    ssSetInputPortWidth(S, 0, 1);
    ssSetInputPortDirectFeedThrough(S, 0, 1);
    ssSetOutputPortWidth(S, 0, 1);
    ssSetOutputPortDataType(S, 0, SS_FCN_CALL);
    ssSetOutputPortWidth(S, 1, 1);
    ssSetNumSampleTimes(S, 1);
    ssSetNumIWork(S, 1);
}
static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, 1.0);
    ssSetCallSystemOutput(S, 0);
}
static void mdlOutputs(SimStruct *S, int_T tid)
{
    int_T n = (int_T)*ssGetInputPortRealSignalPtrs(S, 0)[0], k;
    ssGetOutputPortRealSignal(S, 1)[0] = ssGetT(S);
    for (k = 0; k < n; k++) {
        if (mxGetScalar(ssGetSFcnParam(S, 0))) ssGetOutputPortRealSignal(S, 1)[0] = k;
        if (!ssCallSystemWithTid(S, 0, tid)) return;
    }
}
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#include "simulink.c"
