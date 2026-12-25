/* x' = A x + B u, y = C x + D u, with the matrices as parameters. */
#define S_FUNCTION_NAME sf_state
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

#define A_PRM(S) ssGetSFcnParam(S, 0)
#define B_PRM(S) ssGetSFcnParam(S, 1)
#define C_PRM(S) ssGetSFcnParam(S, 2)
#define D_PRM(S) ssGetSFcnParam(S, 3)
#define X0_PRM(S) ssGetSFcnParam(S, 4)
#define NPARAMS 5
#define OK(p) (mxIsDouble(p) && !mxIsComplex(p) && !mxIsSparse(p) && !mxIsEmpty(p))

#define MDL_CHECK_PARAMETERS
#if defined(MDL_CHECK_PARAMETERS) && defined(MATLAB_MEX_FILE)
static void mdlCheckParameters(SimStruct *S)
{
    int_T k;
    for (k = 0; k < NPARAMS; k++) {
        if (!OK(ssGetSFcnParam(S, k))) {
            static char_T msg[80];
            snprintf(msg, sizeof msg, "Parameter %d must be a real matrix.", k + 1);
            ssSetErrorStatus(S, msg);
            return;
        }
    }
    if (mxGetM(A_PRM(S)) != mxGetN(A_PRM(S))) {
        ssSetErrorStatus(S, "The first parameter must be a square matrix.");
        return;
    }
}
#endif

static void mdlInitializeSizes(SimStruct *S)
{
    ssSetNumSFcnParams(S, NPARAMS);
#if defined(MATLAB_MEX_FILE)
    if (ssGetNumSFcnParams(S) == ssGetSFcnParamsCount(S)) {
        mdlCheckParameters(S);
        if (ssGetErrorStatus(S) != NULL) return;
    } else {
        return;
    }
#endif
    ssSetNumContStates(S, (int_T)mxGetM(A_PRM(S)));
    ssSetNumDiscStates(S, 0);
    if (!ssSetNumInputPorts(S, 1)) return;
    ssSetInputPortWidth(S, 0, (int_T)mxGetN(B_PRM(S)));
    {
        int_T k, feeds = 0;
        for (k = 0; k < (int_T)mxGetNumberOfElements(D_PRM(S)); k++) feeds |= mxGetPr(D_PRM(S))[k] != 0;
        ssSetInputPortDirectFeedThrough(S, 0, feeds);
    }
    if (!ssSetNumOutputPorts(S, 1)) return;
    ssSetOutputPortWidth(S, 0, (int_T)mxGetM(C_PRM(S)));
    ssSetNumSampleTimes(S, 1);
    ssSetNumRWork(S, 0);
    ssSetNumIWork(S, 0);
    ssSetNumPWork(S, 0);
    ssSetNumModes(S, 0);
    ssSetNumNonsampledZCs(S, 0);
    ssSetOptions(S, SS_OPTION_EXCEPTION_FREE_CODE);
}

static void mdlInitializeSampleTimes(SimStruct *S)
{
    ssSetSampleTime(S, 0, CONTINUOUS_SAMPLE_TIME);
    ssSetOffsetTime(S, 0, 0.0);
}

#define MDL_INITIALIZE_CONDITIONS
static void mdlInitializeConditions(SimStruct *S)
{
    real_T *x0 = ssGetContStates(S);
    const real_T *p = mxGetPr(X0_PRM(S));
    int_T n = (int_T)mxGetNumberOfElements(X0_PRM(S)), k;
    for (k = 0; k < ssGetNumContStates(S); k++) x0[k] = p[k % n];
}

/* v = M w, added */
static void add(const mxArray *M, const real_T *w, InputRealPtrsType u, real_T *v)
{
    size_t m = mxGetM(M), n = mxGetN(M), i, j;
    for (i = 0; i < m; i++) for (j = 0; j < n; j++) v[i] += mxGetPr(M)[i + j * m] * (w ? w[j] : *u[j]);
}

static void mdlOutputs(SimStruct *S, int_T tid)
{
    real_T *y = ssGetOutputPortRealSignal(S, 0);
    int_T k;
    UNUSED_ARG(tid);
    for (k = 0; k < ssGetOutputPortWidth(S, 0); k++) y[k] = 0;
    add(C_PRM(S), ssGetContStates(S), NULL, y);
    if (ssGetInputPortDirectFeedThrough(S, 0)) add(D_PRM(S), NULL, ssGetInputPortRealSignalPtrs(S, 0), y);
}

#define MDL_DERIVATIVES
static void mdlDerivatives(SimStruct *S)
{
    real_T *dx = ssGetdX(S);
    int_T k;
    for (k = 0; k < ssGetNumContStates(S); k++) dx[k] = 0;
    add(A_PRM(S), ssGetContStates(S), NULL, dx);
    add(B_PRM(S), NULL, ssGetInputPortRealSignalPtrs(S, 0), dx);
}

static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }

#ifdef MATLAB_MEX_FILE
#include "simulink.c"
#else
#include "cg_sfun.h"
#endif
