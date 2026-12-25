/* y = b0 u + b1 u[-1] - a1 y[-1] at the sample time given as the last parameter.
   The states live in discrete states or, on demand, in a DWork vector. */
#define S_FUNCTION_NAME sf_filter
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

#define P(S, k) mxGetScalar(ssGetSFcnParam(S, k))

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 5); /* b0, b1, a1, dwork, Ts */
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    ssSetNumContStates(S, 0);
    ssSetNumDiscStates(S, P(S, 3) ? 0 : DYNAMICALLY_SIZED);
    if (!ssSetNumInputPorts(S, 1)) return;
    ssSetInputPortWidth(S, 0, DYNAMICALLY_SIZED);
    ssSetInputPortRequiredContiguous(S, 0, true);
    ssSetInputPortDirectFeedThrough(S, 0, 1);
    if (!ssSetNumOutputPorts(S, 1)) return;
    ssSetOutputPortWidth(S, 0, DYNAMICALLY_SIZED);
    ssSetNumSampleTimes(S, 1);
    ssSetNumDWork(S, P(S, 3) ? 1 : 0);
}
static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, P(S, 4));
    ssSetOffsetTime(S, 0, 0.0);
}
#define MDL_SET_WORK_WIDTHS
static void mdlSetWorkWidths(SimStruct *S)
{
    if (ssGetNumDWork(S)) {
        ssSetDWorkWidth(S, 0, ssGetInputPortWidth(S, 0));
        ssSetDWorkDataType(S, 0, SS_DOUBLE);
        ssSetDWorkName(S, 0, "state");
        ssSetDWorkUsedAsDState(S, 0, 1);
    }
}
static real_T *state(SimStruct *S) { return ssGetNumDWork(S) ? (real_T *)ssGetDWork(S, 0) : ssGetRealDiscStates(S); }
static void mdlOutputs(SimStruct *S, int_T tid)
{
    const real_T *u = ssGetInputPortRealSignal(S, 0);
    real_T *y = ssGetOutputPortRealSignal(S, 0), *x = state(S);
    int_T k;
    UNUSED_ARG(tid);
    for (k = 0; k < ssGetOutputPortWidth(S, 0); k++) y[k] = P(S, 0) * u[k] + x[k];
}
#define MDL_UPDATE
static void mdlUpdate(SimStruct *S, int_T tid)
{
    const real_T *u = ssGetInputPortRealSignal(S, 0);
    real_T *y = ssGetOutputPortRealSignal(S, 0), *x = state(S);
    int_T k;
    UNUSED_ARG(tid);
    for (k = 0; k < ssGetOutputPortWidth(S, 0); k++) x[k] = P(S, 1) * u[k] - P(S, 2) * y[k];
}
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#ifdef MATLAB_MEX_FILE
#include "simulink.c"
#else
#include "cg_sfun.h"
#endif
