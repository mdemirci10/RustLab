/* An integrator whose output is sampled and held: two tasks in one block. */
#define S_FUNCTION_NAME sf_mixed
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 2); /* period and offset of the slow task */
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    ssSetNumContStates(S, 1);
    ssSetNumDiscStates(S, 1);
    if (!ssSetNumInputPorts(S, 1)) return;
    ssSetInputPortWidth(S, 0, 1);
    if (!ssSetNumOutputPorts(S, 2)) return;
    ssSetOutputPortWidth(S, 0, 1);
    ssSetOutputPortWidth(S, 1, 1);
    ssSetNumSampleTimes(S, 2);
    ssSetNumRWork(S, 1);
}
static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, CONTINUOUS_SAMPLE_TIME);
    ssSetSampleTime(S, 1, mxGetScalar(ssGetSFcnParam(S, 0)));
    ssSetOffsetTime(S, 0, 0.0);
    ssSetOffsetTime(S, 1, mxGetScalar(ssGetSFcnParam(S, 1)));
}
#define MDL_INITIALIZE_CONDITIONS
static void mdlInitializeConditions(SimStruct *S)
{
    ssGetContStates(S)[0] = 1.0;
    ssGetRealDiscStates(S)[0] = 1.0;
}
static void mdlOutputs(SimStruct *S, int_T tid)
{
    if (ssIsSampleHit(S, 1, tid)) {
        ssSetRWorkValue(S, 0, ssGetContStates(S)[0]);
        ssGetOutputPortRealSignal(S, 0)[0] = ssGetRealDiscStates(S)[0];
    }
    if (ssIsContinuousTask(S, tid)) ssGetOutputPortRealSignal(S, 1)[0] = ssGetContStates(S)[0];
}
#define MDL_UPDATE
static void mdlUpdate(SimStruct *S, int_T tid)
{
    if (ssIsSampleHit(S, 1, tid)) ssGetRealDiscStates(S)[0] = ssGetRWorkValue(S, 0);
}
#define MDL_DERIVATIVES
static void mdlDerivatives(SimStruct *S)
{
    InputRealPtrsType u = ssGetInputPortRealSignalPtrs(S, 0);
    ssGetdX(S)[0] = *u[0];
}
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#ifdef MATLAB_MEX_FILE
#include "simulink.c"
#else
#include "cg_sfun.h"
#endif
