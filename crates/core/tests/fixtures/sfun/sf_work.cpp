// Counts its steps in an object, an integer and a real vector, and tells when the object goes.
#define S_FUNCTION_NAME sf_work
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"
#include <stdexcept>
#include <vector>

class Counter {
    std::vector<double> v;
public:
    void add(double x) { v.push_back(x); }
    double sum() const { double s = 0; for (size_t k = 0; k < v.size(); k++) s += v[k]; return s; }
};

#ifdef __cplusplus
extern "C" {
#endif
static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, 1);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 0) || !ssSetNumOutputPorts(S, 1)) return;
    ssSetOutputPortWidth(S, 0, 3);
    ssSetNumSampleTimes(S, 1);
    ssSetNumRWork(S, 1);
    ssSetNumIWork(S, 1);
    ssSetNumPWork(S, 1);
}
static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, 1.0);
    ssSetOffsetTime(S, 0, 0.0);
}
#define MDL_START
static void mdlStart(SimStruct *S)
{
    ssGetPWork(S)[0] = static_cast<void *>(new Counter);
    ssSetIWorkValue(S, 0, 100);
    ssSetRWorkValue(S, 0, mxGetScalar(ssGetSFcnParam(S, 0)));
}
static void mdlOutputs(SimStruct *S, int_T)
{
    real_T *y = ssGetOutputPortRealSignal(S, 0);
    if (ssGetT(S) > 1e6) throw std::runtime_error("too late");
    y[0] = static_cast<Counter *>(ssGetPWork(S)[0])->sum();
    y[1] = ssGetIWorkValue(S, 0);
    y[2] = ssGetRWorkValue(S, 0);
}
#define MDL_UPDATE
static void mdlUpdate(SimStruct *S, int_T)
{
    static_cast<Counter *>(ssGetPWork(S)[0])->add(ssGetRWorkValue(S, 0));
    ssGetIWork(S)[0]++;
    ssGetRWork(S)[0] *= 2;
}
static void mdlTerminate(SimStruct *S)
{
    if (ssGetPWork(S)) delete static_cast<Counter *>(ssGetPWork(S)[0]);
    ssPrintf("gone %s\n", ssGetPath(S));
}
#ifdef MATLAB_MEX_FILE
#include "simulink.c"
#else
#include "cg_sfun.h"
#endif
#ifdef __cplusplus
}
#endif
