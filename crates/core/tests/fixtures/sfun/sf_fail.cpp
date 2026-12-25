// Goes wrong in the way its parameter says.
#define S_FUNCTION_NAME sf_fail
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"
#include <stdexcept>
extern "C" {
static bool is(SimStruct *S, const char *what)
{
    char s[20];
    mxGetString(ssGetSFcnParam(S, 0), s, sizeof s);
    return !strcmp(s, what);
}
static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 1);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 1) || !ssSetNumOutputPorts(S, 1)) return;
    ssSetInputPortWidth(S, 0, 1);
    ssSetInputPortDirectFeedThrough(S, 0, 1);
    ssSetOutputPortWidth(S, 0, 1);
    ssSetNumSampleTimes(S, 1);
    if (is(S, "sizes")) ssSetErrorStatus(S, "bad sizes");
}
static void mdlInitializeSampleTimes(SimStruct *S) { ssSetSampleTime(S, 0, is(S, "time") ? -7.0 : 0.5); }
#define MDL_START
static void mdlStart(SimStruct *S)
{
    if (is(S, "start")) ssSetErrorStatus(S, "bad start");
}
static void mdlOutputs(SimStruct *S, int_T)
{
    if (ssGetT(S) < 1) return;
    if (is(S, "outputs")) ssSetErrorStatus(S, "bad outputs");
    if (is(S, "mex")) mexErrMsgIdAndTxt("sf:fail", "Stopped at %g.", ssGetT(S));
    if (is(S, "throw")) throw std::runtime_error("oops");
    if (is(S, "matlab")) mexEvalString("error('sf:inner', 'From inside')");
    if (is(S, "call")) { mxArray *o[1], *i[1]; i[0] = mxCreateString("nosuch_function"); mexCallMATLAB(1, o, 1, i, "feval"); }
    if (is(S, "stop")) ssSetStopRequested(S, 1);
}
static void mdlTerminate(SimStruct *S) { ssPrintf("end\n"); }
}
#include "simulink.c"
