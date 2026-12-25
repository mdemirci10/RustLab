/* Each port has a sample time of its own; the output shows the last sample of each input. */
#define S_FUNCTION_NAME sf_ports
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

static void mdlInitializeSizes(SimStruct *S)
{
    int_T k;
    ssSetNumSFcnParams(S, 1);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 2) || !ssSetNumOutputPorts(S, 1)) return;
    for (k = 0; k < 2; k++) {
        ssSetInputPortWidth(S, k, 1);
        ssSetInputPortDirectFeedThrough(S, k, 1);
        ssSetInputPortSampleTime(S, k, mxGetPr(ssGetSFcnParam(S, 0))[k]);
        ssSetInputPortOffsetTime(S, k, 0.0);
    }
    ssSetOutputPortWidth(S, 0, 2);
    ssSetOutputPortSampleTime(S, 0, mxGetPr(ssGetSFcnParam(S, 0))[0]);
    ssSetOutputPortOffsetTime(S, 0, 0.0);
    ssSetNumSampleTimes(S, PORT_BASED_SAMPLE_TIMES);
}
static void mdlInitializeSampleTimes(SimStruct *S) { UNUSED_ARG(S); }
static void mdlOutputs(SimStruct *S, int_T tid)
{
    int_T k;
    for (k = 0; k < 2; k++)
        if (ssIsSampleHit(S, ssGetInputPortSampleTimeIndex(S, k), tid)) ssGetOutputPortRealSignal(S, 0)[k] = *ssGetInputPortRealSignalPtrs(S, k)[0];
}
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#include "simulink.c"
