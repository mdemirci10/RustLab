/* Transposes an int16 matrix, and scales a signal of any type by a run-time parameter;
   swaps the parts of a complex signal. */
#define S_FUNCTION_NAME sf_types
#define S_FUNCTION_LEVEL 2
#include "simstruc.h"

static void mdlInitializeSizes(SimStruct *S)
{
    DECL_AND_INIT_DIMSINFO(d);
    int_T dims[2];
    ssSetNumSFcnParams(S, 1);
    if (ssGetNumSFcnParams(S) != ssGetSFcnParamsCount(S)) return;
    if (!ssSetNumInputPorts(S, 3) || !ssSetNumOutputPorts(S, 3)) return;
    ssSetInputPortMatrixDimensions(S, 0, 2, 3);
    ssSetInputPortDataType(S, 0, SS_INT16);
    ssSetInputPortDirectFeedThrough(S, 0, 1);
    ssSetInputPortRequiredContiguous(S, 0, 1);
    dims[0] = 3; dims[1] = 2;
    d.width = 6; d.numDims = 2; d.dims = dims;
    if (!ssSetOutputPortDimensionInfo(S, 0, &d)) return;
    ssSetOutputPortDataType(S, 0, SS_INT16);
    if (!ssSetInputPortDimensionInfo(S, 1, DYNAMIC_DIMENSION)) return;
    if (!ssSetOutputPortDimensionInfo(S, 1, DYNAMIC_DIMENSION)) return;
    ssSetInputPortDataType(S, 1, DYNAMICALLY_TYPED);
    ssSetOutputPortDataType(S, 1, DYNAMICALLY_TYPED);
    ssSetInputPortDirectFeedThrough(S, 1, 1);
    ssSetInputPortWidth(S, 2, 2);
    ssSetInputPortComplexSignal(S, 2, COMPLEX_YES);
    ssSetInputPortDirectFeedThrough(S, 2, 1);
    ssSetOutputPortWidth(S, 2, 2);
    ssSetOutputPortComplexSignal(S, 2, COMPLEX_YES);
    ssSetNumSampleTimes(S, 1);
}
static void mdlInitializeSampleTimes(SimStruct *S) { ssSetSampleTime(S, 0, INHERITED_SAMPLE_TIME); }
#define MDL_SET_WORK_WIDTHS
static void mdlSetWorkWidths(SimStruct *S)
{
    if (!ssSetNumRunTimeParams(S, 1)) return;
    ssRegDlgParamAsRunTimeParam(S, 0, 0, "gain", ssGetInputPortDataType(S, 1));
}
static void mdlOutputs(SimStruct *S, int_T tid)
{
    const int16_T *a = (const int16_T *)ssGetInputPortSignal(S, 0);
    int16_T *b = (int16_T *)ssGetOutputPortSignal(S, 0);
    int_T *d = ssGetInputPortDimensions(S, 0), i, j;
    InputPtrsType u = ssGetInputPortSignalPtrs(S, 2);
    creal_T *y = (creal_T *)ssGetOutputPortSignal(S, 2);
    UNUSED_ARG(tid);
    for (i = 0; i < d[0]; i++) for (j = 0; j < d[1]; j++) b[j + i * d[1]] = a[i + j * d[0]];
    for (i = 0; i < ssGetInputPortWidth(S, 1); i++) {
        const void *p = ssGetInputPortSignalPtrs(S, 1)[i];
        void *q = ssGetOutputPortSignal(S, 1), *g = ssGetRunTimeParamInfo(S, 0)->data;
        switch (ssGetInputPortDataType(S, 1)) {
            case SS_SINGLE: ((real32_T *)q)[i] = *(const real32_T *)p * *(real32_T *)g; break;
            case SS_UINT8: ((uint8_T *)q)[i] = (uint8_T)(*(const uint8_T *)p * *(uint8_T *)g); break;
            default: ssSetErrorStatus(S, "Only single and uint8 are expected here."); return;
        }
    }
    for (i = 0; i < 2; i++) { const creal_T *c = (const creal_T *)u[i]; y[i].re = c->im; y[i].im = c->re; }
}
static void mdlTerminate(SimStruct *S) { UNUSED_ARG(S); }
#ifdef MATLAB_MEX_FILE
#include "simulink.c"
#else
#include "cg_sfun.h"
#endif
