/* What S-functions of level 2 need to know about their block; part of RustLab.
   Compile them with mex. The functions declared here are in simulink.c, which
   the S-function includes at its end. */
#ifndef RL_SIMSTRUC_H
#define RL_SIMSTRUC_H
#include "mex.h"
#ifdef __cplusplus
extern "C" {
#endif

typedef real_T time_T;
typedef int_T DTypeId;
typedef int_T CSignal_T;
typedef int_T BuiltInDTypeId;
typedef int_T DimensionsMode_T;
typedef uint_T ssParamTypeId;
#ifndef TRUE
#define TRUE 1
#define FALSE 0
#endif
#ifndef UNUSED_ARG
#define UNUSED_ARG(a) (void)(a)
#endif
#ifndef UNUSED_PARAMETER
#define UNUSED_PARAMETER(a) (void)(a)
#endif

/* Data types of signals. */
enum { SS_DOUBLE, SS_SINGLE, SS_INT8, SS_UINT8, SS_INT16, SS_UINT16, SS_INT32, SS_UINT32, SS_BOOLEAN, SS_FCN_CALL, SS_INTEGER, SS_POINTER };
#define DYNAMICALLY_TYPED (-1)
#define INVALID_DTYPE_ID (-10)
enum { COMPLEX_INHERITED = -1, COMPLEX_NO, COMPLEX_YES };
enum { FRAME_INHERITED = -1, FRAME_NO, FRAME_YES };
enum { INHERIT_DIMS_MODE = -1, FIXED_DIMS_MODE, VARIABLE_DIMS_MODE };
#define DYNAMICALLY_SIZED (-1)
#define DYNAMIC_DIMENSION (&rl_dynamic_dims)
#define INVALID_DIMS_INFO (-1)
#define MATRIX_MAX_DIMS 8

/* Sample times. */
#define INHERITED_SAMPLE_TIME (-1.0)
#define CONTINUOUS_SAMPLE_TIME 0.0
#define VARIABLE_SAMPLE_TIME (-2.0)
#define FIXED_IN_MINOR_STEP_OFFSET 1.0
#define PORT_BASED_SAMPLE_TIMES (-2)
#define BLOCK_AND_PORT_BASED_SAMPLE_TIMES (-3)
#define INVALID_TID (-1)
#define CONSTANT_TID (-2)

/* Kept only so that programs compile. */
#define SS_OPTION_EXCEPTION_FREE_CODE 0x1u
#define SS_OPTION_RUNTIME_EXCEPTION_FREE_CODE 0x2u
#define SS_OPTION_DISCRETE_VALUED_OUTPUT 0x4u
#define SS_OPTION_PLACE_ASAP 0x8u
#define SS_OPTION_ALLOW_INPUT_SCALAR_EXPANSION 0x10u
#define SS_OPTION_DISALLOW_CONSTANT_SAMPLE_TIME 0x20u
#define SS_OPTION_WORKS_WITH_CODE_REUSE 0x40u
#define SS_OPTION_CALL_TERMINATE_ON_EXIT 0x80u
#define SS_OPTION_USE_TLC_WITH_ACCELERATOR 0x100u
#define SS_OPTION_SIM_VIEWING_DEVICE 0x200u
#define SS_OPTION_ASYNCHRONOUS 0x400u
#define SS_OPTION_ASYNC_RATE_TRANSITION 0x800u
#define SS_OPTION_PORT_SAMPLE_TIMES_ASSIGNED 0x1000u
#define SS_OPTION_CAN_BE_CALLED_CONDITIONALLY 0x2000u
#define SS_OPTION_SFUNCTION_INLINED_FOR_RTW 0x4000u
#define SS_OPTION_REQ_INPUT_SAMPLE_TIME_MATCH 0x8000u
#define SS_OPTION_ALLOW_PORT_SAMPLE_TIME_IN_TRIGSS 0x10000u
#define SS_OPTION_ALLOW_CONSTANT_PORT_SAMPLE_TIME 0x20000u
#define SS_OPTION_NONVOLATILE 0x40000u
#define SS_OPTION_ALLOW_PARTIAL_DIMENSIONS_CALL 0x80000u
#define SS_OPTION_SUPPORTS_ALIAS_DATA_TYPES 0x100000u
#define SS_OPTION_SUPPORTS_MULTITASKING 0x200000u
enum { SS_NOT_REUSABLE_AND_GLOBAL, SS_NOT_REUSABLE_AND_LOCAL, SS_REUSABLE_AND_GLOBAL, SS_REUSABLE_AND_LOCAL };
enum { SS_PRM_NOT_TUNABLE, SS_PRM_TUNABLE, SS_PRM_SIM_ONLY_TUNABLE };
enum { SS_DWORK_USED_AS_DWORK, SS_DWORK_USED_AS_DSTATE, SS_DWORK_USED_AS_SCRATCH, SS_DWORK_USED_AS_MODE };
enum { SIM_STATE_COMPLIANCE_UNKNOWN, USE_DEFAULT_SIM_STATE, HAS_NO_SIM_STATE, DISALLOW_SIM_STATE, USE_CUSTOM_SIM_STATE, USE_EMPTY_SIM_STATE };
#define USE_DEFAULT_OPERATING_POINT USE_DEFAULT_SIM_STATE
#define OPERATING_POINT_COMPLIANCE_UNKNOWN SIM_STATE_COMPLIANCE_UNKNOWN
#define USE_CUSTOM_OPERATING_POINT USE_CUSTOM_SIM_STATE
#define DISALLOW_OPERATING_POINT DISALLOW_SIM_STATE
#define USE_EMPTY_OPERATING_POINT USE_EMPTY_SIM_STATE
enum { RUNTIME_THREAD_SAFETY_COMPLIANCE_UNKNOWN, RUNTIME_THREAD_SAFETY_COMPLIANCE_TRUE, RUNTIME_THREAD_SAFETY_COMPLIANCE_FALSE };
enum { USE_DEFAULT_FOR_DISCRETE_INHERITANCE, USE_DEFAULT_FOR_DISCRETE, DISALLOW_SAMPLE_TIME_INHERITANCE, USE_SAMPLE_TIME_INHERITANCE };
enum { SS_SIMMODE_NORMAL, SS_SIMMODE_SIZES_CALL_ONLY, SS_SIMMODE_RTWGEN, SS_SIMMODE_EXTERNAL };
typedef int_T SS_SimMode;
enum { SSWRITE_VALUE_STR, SSWRITE_VALUE_QSTR, SSWRITE_VALUE_VECT_STR, SSWRITE_VALUE_NUM, SSWRITE_VALUE_VECT, SSWRITE_VALUE_2DMAT, SSWRITE_VALUE_DTYPE_NUM, SSWRITE_VALUE_DTYPE_VECT, SSWRITE_VALUE_DTYPE_2DMAT };
#define DTINFO(d, c) (d), (c)

typedef struct DimsInfo_tag { int_T width, numDims; int_T *dims; struct DimsInfo_tag *nextSigDims; } DimsInfo_T;
#define DECL_AND_INIT_DIMSINFO(v) DimsInfo_T v = {-1, -1, NULL, NULL}
extern DimsInfo_T rl_dynamic_dims;

typedef void const *const *InputPtrsType;
typedef real_T const *const *InputRealPtrsType;
typedef real32_T const *const *InputReal32PtrsType;
typedef int8_T const *const *InputInt8PtrsType;
typedef uint8_T const *const *InputUInt8PtrsType;
typedef int16_T const *const *InputInt16PtrsType;
typedef uint16_T const *const *InputUInt16PtrsType;
typedef int32_T const *const *InputInt32PtrsType;
typedef uint32_T const *const *InputUInt32PtrsType;
typedef boolean_T const *const *InputBooleanPtrsType;

/* A parameter kept in the data type the block computes with. */
typedef struct {
    const char_T *name;
    int_T nDimensions, *dimensions;
    DTypeId dataTypeId;
    boolean_T complexSignal;
    void *data;
    const void *dataAttributes;
    int_T nDlgParamIndices, *dlgParamIndices;
    int_T transformed;
    boolean_T outputAsMatrix;
} ssParamRec;

typedef struct {
    int_T width, nd, dims[MATRIX_MAX_DIMS], type, cplx, feed, contiguous, task;
    real_T ts, offset;
    void *data;
    const void **ptrs;
} RlPort;
typedef struct { int_T width, type, cplx, state; void *data; const char_T *name; } RlWork;
typedef struct { int_T n; void *data; } RlVec;
/* Use the macros and functions below, not the members. */
typedef struct SimStruct_tag {
    char_T *path, *model;
    const char_T *error;
    int_T want, have;
    const mxArray **prm;
    int_T nin, nout, ntask, given_tasks, ndwork, nrun;
    RlPort *in, *out;
    real_T *ts, *offset;
    int_T *hit;
    RlWork *dwork;
    ssParamRec *run;
    RlVec x, dx, xd, rw, iw, pw, mode, zc;
    uint_T options;
    time_T t, start, final, next, fixed;
    int_T major, begun, first, stop, variable, solver_reset;
    void *user;
    /* Calls of function-call outputs, and the other outputs at the first call. */
    int_T fcn, calls, changed;
    unsigned char *seen;
} SimStruct;

/* Parameters */
#define ssSetNumSFcnParams(S, n) ((S)->want = (n))
#define ssGetNumSFcnParams(S) ((S)->want)
#define ssGetSFcnParamsCount(S) ((S)->have)
#define ssGetSFcnParam(S, k) ((S)->prm[k])
#define ssSetSFcnParamTunable(S, k, v) ((void)(S))
#define ssSetSFcnParamNotTunable(S, k) ((void)(S))
int_T ssSetNumRunTimeParams(SimStruct *S, int_T n);
#define ssGetNumRunTimeParams(S) ((S)->nrun)
#define ssGetRunTimeParamInfo(S, k) (&(S)->run[k])
int_T ssSetRunTimeParamInfo(SimStruct *S, int_T k, const ssParamRec *p);
void ssRegDlgParamAsRunTimeParam(SimStruct *S, int_T dlg, int_T k, const char_T *name, DTypeId type);
int_T ssRegAllTunableParamsAsRunTimeParams(SimStruct *S, const char_T *names[]);
void ssUpdateDlgParamAsRunTimeParam(SimStruct *S, int_T k);
void ssUpdateAllTunableParamsAsRunTimeParams(SimStruct *S);
#define ssUpdateRunTimeParamData(S, k, p) ((S)->run[k].data = (p))

/* States */
#define ssSetNumContStates(S, k) ((S)->x.n = (k))
#define ssGetNumContStates(S) ((S)->x.n)
#define ssSetNumDiscStates(S, k) ((S)->xd.n = (k))
#define ssGetNumDiscStates(S) ((S)->xd.n)
#define ssGetNumTotalStates(S) ((S)->x.n + (S)->xd.n)
#define ssGetContStates(S) ((real_T *)(S)->x.data)
#define ssGetdX(S) ((real_T *)(S)->dx.data)
#define ssGetDiscStates(S) ((real_T *)(S)->xd.data)
#define ssGetRealDiscStates(S) ((real_T *)(S)->xd.data)
#define ssSetSolverNeedsReset(S) ((S)->solver_reset = 1)

/* Ports */
int_T ssSetNumInputPorts(SimStruct *S, int_T n);
int_T ssSetNumOutputPorts(SimStruct *S, int_T n);
#define ssGetNumInputPorts(S) ((S)->nin)
#define ssGetNumOutputPorts(S) ((S)->nout)
int_T rlSetWidth(RlPort *p, int_T n);
int_T rlSetMatrix(RlPort *p, int_T m, int_T n);
int_T rlSetDims(SimStruct *S, RlPort *p, const DimsInfo_T *d);
int_T rlDim(const RlPort *p, int_T k);
#define ssSetInputPortWidth(S, p, n) rlSetWidth(&(S)->in[p], n)
#define ssSetOutputPortWidth(S, p, n) rlSetWidth(&(S)->out[p], n)
#define ssSetInputPortVectorDimension(S, p, n) rlSetWidth(&(S)->in[p], n)
#define ssSetOutputPortVectorDimension(S, p, n) rlSetWidth(&(S)->out[p], n)
#define ssSetInputPortMatrixDimensions(S, p, m, n) rlSetMatrix(&(S)->in[p], m, n)
#define ssSetOutputPortMatrixDimensions(S, p, m, n) rlSetMatrix(&(S)->out[p], m, n)
#define ssSetInputPortDimensionInfo(S, p, d) rlSetDims(S, &(S)->in[p], d)
#define ssSetOutputPortDimensionInfo(S, p, d) rlSetDims(S, &(S)->out[p], d)
#define ssGetInputPortWidth(S, p) ((S)->in[p].width)
#define ssGetOutputPortWidth(S, p) ((S)->out[p].width)
#define ssGetInputPortNumDimensions(S, p) ((S)->in[p].nd)
#define ssGetOutputPortNumDimensions(S, p) ((S)->out[p].nd)
#define ssGetInputPortDimensions(S, p) ((S)->in[p].dims)
#define ssGetOutputPortDimensions(S, p) ((S)->out[p].dims)
#define ssGetInputPortDimensionSize(S, p, k) rlDim(&(S)->in[p], k)
#define ssGetOutputPortDimensionSize(S, p, k) rlDim(&(S)->out[p], k)
#define ssAllowSignalsWithMoreThan2D(S) ((void)(S))
#define ssSetInputPortDimensionsMode(S, p, m) ((void)(S))
#define ssSetOutputPortDimensionsMode(S, p, m) ((void)(S))
#define ssSetInputPortDataType(S, p, t) ((S)->in[p].type = (t))
#define ssSetOutputPortDataType(S, p, t) ((S)->out[p].type = (t))
#define ssGetInputPortDataType(S, p) ((S)->in[p].type)
#define ssGetOutputPortDataType(S, p) ((S)->out[p].type)
#define ssSetInputPortComplexSignal(S, p, c) ((S)->in[p].cplx = (c))
#define ssSetOutputPortComplexSignal(S, p, c) ((S)->out[p].cplx = (c))
#define ssGetInputPortComplexSignal(S, p) ((S)->in[p].cplx)
#define ssGetOutputPortComplexSignal(S, p) ((S)->out[p].cplx)
#define ssSetInputPortDirectFeedThrough(S, p, f) ((S)->in[p].feed = (f))
#define ssGetInputPortDirectFeedThrough(S, p) ((S)->in[p].feed)
#define ssSetInputPortRequiredContiguous(S, p, f) ((S)->in[p].contiguous = (f))
#define ssGetInputPortRequiredContiguous(S, p) ((S)->in[p].contiguous)
#define ssSetInputPortFrameData(S, p, f) ((void)(S))
#define ssSetOutputPortFrameData(S, p, f) ((void)(S))
#define ssGetInputPortFrameData(S, p) FRAME_NO
#define ssGetOutputPortFrameData(S, p) FRAME_NO
#define ssSetInputPortOptimOpts(S, p, o) ((void)(S))
#define ssSetOutputPortOptimOpts(S, p, o) ((void)(S))
#define ssSetInputPortReusable(S, p, o) ((void)(S))
#define ssSetOutputPortReusable(S, p, o) ((void)(S))
#define ssSetInputPortOverWritable(S, p, o) ((void)(S))
#define ssSetOutputPortOverwritesInputPort(S, p, o) ((void)(S))
#define ssSetInputPortAcceptExprInRTW(S, p, o) ((void)(S))
#define ssSetOutputPortConstOutputExprInRTW(S, p, o) ((void)(S))
#define ssSetOutputPortOutputExprInRTW(S, p, o) ((void)(S))
#define ssGetInputPortBufferDstPort(S, p) (-1)
#define ssGetInputPortConnected(S, p) 1
#define ssGetOutputPortConnected(S, p) 1
#define ssGetInputPortSignal(S, p) ((const void *)(S)->in[p].data)
#define ssGetInputPortRealSignal(S, p) ((const real_T *)(S)->in[p].data)
#define ssGetInputPortSignalPtrs(S, p) ((InputPtrsType)(S)->in[p].ptrs)
#define ssGetInputPortRealSignalPtrs(S, p) ((InputRealPtrsType)(S)->in[p].ptrs)
#define ssGetOutputPortSignal(S, p) ((void *)(S)->out[p].data)
#define ssGetOutputPortRealSignal(S, p) ((real_T *)(S)->out[p].data)

/* Data types */
const char_T *ssGetDataTypeName(SimStruct *S, DTypeId t);
DTypeId ssGetDataTypeId(SimStruct *S, const char_T *name);
int_T ssGetDataTypeSize(SimStruct *S, DTypeId t);
DTypeId ssRegisterDataType(SimStruct *S, const char_T *name);
#define ssGetDTypeIdFromMxArray(a) rlTypeOf(a)
DTypeId rlTypeOf(const mxArray *a);

/* Sample times */
int_T ssSetNumSampleTimes(SimStruct *S, int_T n);
#define ssGetNumSampleTimes(S) ((S)->ntask)
#define ssSetSampleTime(S, k, v) ((S)->ts[k] = (v))
#define ssSetOffsetTime(S, k, v) ((S)->offset[k] = (v))
#define ssGetSampleTime(S, k) ((S)->ts[k])
#define ssGetOffsetTime(S, k) ((S)->offset[k])
#define ssSetInputPortSampleTime(S, p, v) ((S)->in[p].ts = (v))
#define ssSetInputPortOffsetTime(S, p, v) ((S)->in[p].offset = (v))
#define ssSetOutputPortSampleTime(S, p, v) ((S)->out[p].ts = (v))
#define ssSetOutputPortOffsetTime(S, p, v) ((S)->out[p].offset = (v))
#define ssGetInputPortSampleTime(S, p) ((S)->in[p].ts)
#define ssGetInputPortOffsetTime(S, p) ((S)->in[p].offset)
#define ssGetOutputPortSampleTime(S, p) ((S)->out[p].ts)
#define ssGetOutputPortOffsetTime(S, p) ((S)->out[p].offset)
#define ssGetInputPortSampleTimeIndex(S, p) ((S)->in[p].task)
#define ssGetOutputPortSampleTimeIndex(S, p) ((S)->out[p].task)
#define ssIsSampleHit(S, k, tid) ((void)(tid), (S)->hit[k])
#define ssIsSpecialSampleHit(S, k, up, tid) ((void)(tid), (S)->hit[k])
int_T ssIsContinuousTask(SimStruct *S, int_T tid);
#define ssSetTNext(S, v) ((S)->next = (v))
#define ssGetTNext(S) ((S)->next)
#define ssSetModelReferenceSampleTimeDefaultInheritance(S) ((void)(S))
#define ssSetModelReferenceSampleTimeInheritanceRule(S, r) ((void)(S))
#define ssSetModelReferenceSampleTimeDisallowInheritance(S) ((void)(S))
#define ssSetModelReferenceNormalModeSupport(S, r) ((void)(S))

/* Work vectors */
#define ssSetNumRWork(S, k) ((S)->rw.n = (k))
#define ssGetNumRWork(S) ((S)->rw.n)
#define ssGetRWork(S) ((real_T *)(S)->rw.data)
#define ssGetRWorkValue(S, k) (((real_T *)(S)->rw.data)[k])
#define ssSetRWorkValue(S, k, v) (((real_T *)(S)->rw.data)[k] = (v))
#define ssSetNumIWork(S, k) ((S)->iw.n = (k))
#define ssGetNumIWork(S) ((S)->iw.n)
#define ssGetIWork(S) ((int_T *)(S)->iw.data)
#define ssGetIWorkValue(S, k) (((int_T *)(S)->iw.data)[k])
#define ssSetIWorkValue(S, k, v) (((int_T *)(S)->iw.data)[k] = (v))
#define ssSetNumPWork(S, k) ((S)->pw.n = (k))
#define ssGetNumPWork(S) ((S)->pw.n)
#define ssGetPWork(S) ((void **)(S)->pw.data)
#define ssGetPWorkValue(S, k) (((void **)(S)->pw.data)[k])
#define ssSetPWorkValue(S, k, v) (((void **)(S)->pw.data)[k] = (void *)(v))
#define ssSetNumModes(S, k) ((S)->mode.n = (k))
#define ssGetNumModes(S) ((S)->mode.n)
#define ssGetModeVector(S) ((int_T *)(S)->mode.data)
#define ssGetModeVectorValue(S, k) (((int_T *)(S)->mode.data)[k])
#define ssSetModeVectorValue(S, k, v) (((int_T *)(S)->mode.data)[k] = (v))
#define ssSetNumNonsampledZCs(S, k) ((S)->zc.n = (k))
#define ssGetNumNonsampledZCs(S) ((S)->zc.n)
#define ssGetNonsampledZCs(S) ((real_T *)(S)->zc.data)
int_T ssSetNumDWork(SimStruct *S, int_T n);
#define ssGetNumDWork(S) ((S)->ndwork)
#define ssSetDWorkWidth(S, k, v) ((S)->dwork[k].width = (v))
#define ssGetDWorkWidth(S, k) ((S)->dwork[k].width)
#define ssSetDWorkDataType(S, k, v) ((S)->dwork[k].type = (v))
#define ssGetDWorkDataType(S, k) ((S)->dwork[k].type)
#define ssSetDWorkComplexSignal(S, k, v) ((S)->dwork[k].cplx = (v))
#define ssGetDWorkComplexSignal(S, k) ((S)->dwork[k].cplx)
#define ssSetDWorkName(S, k, v) ((S)->dwork[k].name = (v))
#define ssGetDWorkName(S, k) ((S)->dwork[k].name)
#define ssSetDWorkUsedAsDState(S, k, v) ((S)->dwork[k].state = (v))
#define ssGetDWorkUsedAsDState(S, k) ((S)->dwork[k].state)
#define ssSetDWorkUsageType(S, k, v) ((void)(S))
#define ssSetDWorkRTWIdentifier(S, k, v) ((void)(S))
#define ssSetDWorkRTWStorageClass(S, k, v) ((void)(S))
#define ssSetDWorkRTWTypeQualifier(S, k, v) ((void)(S))
#define ssGetDWork(S, k) ((S)->dwork[k].data)
#define ssSetUserData(S, p) ((S)->user = (void *)(p))
#define ssGetUserData(S) ((S)->user)

/* The simulation */
#define ssGetT(S) ((S)->t)
#define ssGetTaskTime(S, tid) ((void)(tid), (S)->t)
#define ssGetTStart(S) ((S)->start)
#define ssGetTFinal(S) ((S)->final)
#define ssIsMajorTimeStep(S) ((S)->major)
#define ssIsMinorTimeStep(S) (!(S)->major)
#define ssIsFirstInitCond(S) ((S)->first)
#define ssIsVariableStepSolver(S) ((S)->fixed == 0)
#define ssGetFixedStepSize(S) ((S)->fixed)
#define ssSetStopRequested(S, v) ((S)->stop = (v))
#define ssGetStopRequested(S) ((S)->stop)
#define ssSetErrorStatus(S, s) ((S)->error = (s))
#define ssSetLocalErrorStatus(S, s) ((S)->error = (s))
#define ssGetErrorStatus(S) ((S)->error)
#define ssGetSimMode(S) SS_SIMMODE_NORMAL
#define ssRTWGenIsCodeGen(S) 0
#define ssGetPath(S) ((const char_T *)(S)->path)
#define ssGetModelName(S) ((const char_T *)(S)->path)
#define ssGetRootSS(S) (S)
#define ssGetParentSS(S) ((SimStruct *)NULL)
#define ssSetOptions(S, o) ((S)->options = (uint_T)(o))
#define ssGetOptions(S) ((S)->options)
#define ssSetSimStateCompliance(S, v) ((void)(S))
#define ssSetOperatingPointCompliance(S, v) ((void)(S))
#define ssSetOperatingPointVisibility(S, v) ((void)(S))
#define ssSetRuntimeThreadSafetyCompliance(S, v) ((void)(S))
#define ssSupportsMultipleExecInstances(S, v) ((void)(S))
#define ssSetZCCacheNeedsReset(S, v) ((void)(S))
#define ssSetBlockReduction(S, v) ((void)(S))
#define ssSetSkipContStatesConsistencyCheck(S, v) ((void)(S))
#define ssSetNeedAbsoluteTime(S, v) ((void)(S))
#define ssPrintf mexPrintf
#define ssWarning(S, s) mexWarnMsgTxt(s)

/* Function calls: the subsystem runs after the outputs of this block are complete. */
int_T ssSetCallSystemOutput(SimStruct *S, int_T k);
int_T ssCallSystemWithTid(SimStruct *S, int_T k, int_T tid);
#define ssSetExplicitFCSSCtrl(S, v) ((void)(S))
#define ssEnableSystemWithTid(S, k, tid) 1
#define ssDisableSystemWithTid(S, k, tid) 1

/* These serve code generation, where they are never called from here. */
int_T ssWriteRTWParameters(SimStruct *S, int_T n, ...);
int_T ssWriteRTWParamSettings(SimStruct *S, int_T n, ...);
int_T ssWriteRTWWorkVect(SimStruct *S, const char_T *name, int_T n, ...);
int_T ssWriteRTWStr(SimStruct *S, const char_T *s);
int_T ssWriteRTWScalarParam(SimStruct *S, const char_T *name, const void *v, DTypeId t);
int_T ssWriteRTWStrParam(SimStruct *S, const char_T *name, const char_T *v);
#ifdef __cplusplus
}
#endif
#endif
