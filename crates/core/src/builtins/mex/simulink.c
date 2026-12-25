/* Included at the end of S-functions: connects them to RustLab. The numbers in
   rl_sf_call, rl_sf_get and rl_sf_put are known to mex/block.rs. */
#ifndef RL_SIMULINK_C
#define RL_SIMULINK_C
#ifndef S_FUNCTION_NAME
#error "S_FUNCTION_NAME is not defined."
#endif
#if !defined(S_FUNCTION_LEVEL) || S_FUNCTION_LEVEL != 2
#error "Only S-functions with S_FUNCTION_LEVEL 2 are supported."
#endif
#include "simstruc.h"
#ifdef _WIN32
#define RL_SF_EXPORT __declspec(dllexport)
#else
#define RL_SF_EXPORT __attribute__((visibility("default")))
#endif
#ifdef __cplusplus
extern "C" {
#endif

DimsInfo_T rl_dynamic_dims = {DYNAMICALLY_SIZED, DYNAMICALLY_SIZED, NULL, NULL};
/* From glue.c: runs f and returns 0, or how it was left. */
int rl_try(void (*f)(void *, int), void *p, int k);

/* ---- used by the functions of simstruc.h ---- */

static void *rl_room(size_t n, size_t size) {
    void *p = calloc(n ? n : 1, size ? size : 1);
    if (!p) mexErrMsgIdAndTxt("MATLAB:nomem", "Out of memory.");
    return p;
}
static int_T rl_count(SimStruct *S, int_T n) {
    if (n >= 0 && n <= 100000) return 1;
    if (!S->error) S->error = "A number of ports, sample times or work vectors is out of range.";
    return 0;
}
static RlPort *rl_ports(int_T n) {
    RlPort *p = (RlPort *)rl_room((size_t)n, sizeof *p);
    int_T k;
    for (k = 0; k < n; k++) { p[k].width = p[k].nd = p[k].dims[0] = 1; p[k].ts = INHERITED_SAMPLE_TIME; }
    return p;
}
int_T ssSetNumInputPorts(SimStruct *S, int_T n) {
    if (!rl_count(S, n)) return 0;
    free(S->in); S->in = rl_ports(n); S->nin = n;
    return 1;
}
int_T ssSetNumOutputPorts(SimStruct *S, int_T n) {
    if (!rl_count(S, n)) return 0;
    free(S->out); S->out = rl_ports(n); S->nout = n;
    return 1;
}
int_T rlSetWidth(RlPort *p, int_T n) { p->width = p->dims[0] = n; p->nd = 1; return 1; }
int_T rlSetMatrix(RlPort *p, int_T m, int_T n) {
    p->dims[0] = m; p->dims[1] = n; p->nd = 2;
    p->width = m < 0 || n < 0 ? DYNAMICALLY_SIZED : m * n;
    return 1;
}
int_T rlSetDims(SimStruct *S, RlPort *p, const DimsInfo_T *d) {
    int_T k;
    if (d->numDims > MATRIX_MAX_DIMS) { S->error = "A signal has too many dimensions."; return 0; }
    p->width = d->width;
    if (d->numDims < 1 || !d->dims) { p->nd = d->numDims < 1 ? DYNAMICALLY_SIZED : d->numDims; p->dims[0] = p->dims[1] = DYNAMICALLY_SIZED; return 1; }
    p->nd = d->numDims;
    for (k = 0, p->width = 1; k < p->nd; k++) {
        p->dims[k] = d->dims[k];
        p->width = p->dims[k] < 0 || p->width < 0 ? DYNAMICALLY_SIZED : p->width * p->dims[k];
    }
    return 1;
}
int_T rlDim(const RlPort *p, int_T k) { return k < p->nd ? p->dims[k] : 1; }
int_T ssSetNumSampleTimes(SimStruct *S, int_T n) {
    int_T k, m = n < 0 ? 1 : n;
    S->given_tasks = n;
    if (!rl_count(S, m)) return 0;
    if (!m) m = 1;
    free(S->ts); free(S->offset); free(S->hit);
    S->ts = (real_T *)rl_room((size_t)m, sizeof(real_T));
    S->offset = (real_T *)rl_room((size_t)m, sizeof(real_T));
    S->hit = (int_T *)rl_room((size_t)m, sizeof(int_T));
    S->ntask = m;
    for (k = 0; k < m; k++) S->ts[k] = INHERITED_SAMPLE_TIME;
    return 1;
}
int_T ssIsContinuousTask(SimStruct *S, int_T tid) {
    int_T k;
    (void)tid;
    for (k = 0; k < S->ntask; k++) if (S->ts[k] == CONTINUOUS_SAMPLE_TIME && S->hit[k]) return 1;
    return 0;
}
int_T ssSetNumDWork(SimStruct *S, int_T n) {
    int_T k;
    if (!rl_count(S, n)) return 0;
    free(S->dwork);
    S->dwork = (RlWork *)rl_room((size_t)n, sizeof(RlWork)); S->ndwork = n;
    for (k = 0; k < n; k++) S->dwork[k].width = 1;
    return 1;
}
static const char_T *const rl_types[] = {"double", "single", "int8", "uint8", "int16", "uint16", "int32", "uint32", "boolean", "fcn_call"};
static const int_T rl_sizes[] = {8, 4, 1, 1, 2, 2, 4, 4, 1, 8};
const char_T *ssGetDataTypeName(SimStruct *S, DTypeId t) { (void)S; return t >= 0 && t < 10 ? rl_types[t] : NULL; }
int_T ssGetDataTypeSize(SimStruct *S, DTypeId t) { (void)S; return t >= 0 && t < 10 ? rl_sizes[t] : -1; }
DTypeId ssGetDataTypeId(SimStruct *S, const char_T *name) {
    int_T k;
    (void)S;
    for (k = 0; k < 10; k++) if (!strcmp(name, rl_types[k])) return k;
    return INVALID_DTYPE_ID;
}
DTypeId ssRegisterDataType(SimStruct *S, const char_T *name) {
    DTypeId t = ssGetDataTypeId(S, name);
    if (t == INVALID_DTYPE_ID && !S->error) S->error = "Data types of an S-function's own are not supported.";
    return t;
}
DTypeId rlTypeOf(const mxArray *a) {
    switch (mxGetClassID(a)) {
        case mxDOUBLE_CLASS: return SS_DOUBLE;
        case mxSINGLE_CLASS: return SS_SINGLE;
        case mxINT8_CLASS: return SS_INT8;
        case mxUINT8_CLASS: return SS_UINT8;
        case mxINT16_CLASS: return SS_INT16;
        case mxUINT16_CLASS: return SS_UINT16;
        case mxINT32_CLASS: return SS_INT32;
        case mxUINT32_CLASS: return SS_UINT32;
        case mxLOGICAL_CLASS: return SS_BOOLEAN;
        default: return INVALID_DTYPE_ID;
    }
}

int_T ssSetCallSystemOutput(SimStruct *S, int_T k) {
    if (S->nout < 1 || k < 0) { S->error = "ssSetCallSystemOutput needs an element of the first output port."; return 0; }
    S->fcn = 1;
    return 1;
}
/* Compare the other outputs with those at the first call. */
static void rl_look(SimStruct *S) {
    size_t n = 0, w;
    int_T k;
    for (k = 1; k < S->nout; k++) n += (size_t)S->out[k].width * (size_t)ssGetDataTypeSize(S, S->out[k].type) * (S->out[k].cplx > 0 ? 2 : 1);
    if (!S->seen) S->seen = (unsigned char *)rl_room(n, 1);
    for (k = 1, n = 0; k < S->nout; k++, n += w) {
        w = (size_t)S->out[k].width * (size_t)ssGetDataTypeSize(S, S->out[k].type) * (S->out[k].cplx > 0 ? 2 : 1);
        if (!S->calls) memcpy(S->seen + n, S->out[k].data, w);
        else if (memcmp(S->seen + n, S->out[k].data, w)) S->changed = 1;
    }
}
int_T ssCallSystemWithTid(SimStruct *S, int_T k, int_T tid) {
    (void)tid;
    if (!S->fcn || !S->out[0].data || k < 0 || k >= S->out[0].width) {
        S->error = "ssCallSystemWithTid needs an output prepared by ssSetCallSystemOutput.";
        return 0;
    }
    rl_look(S);
    S->calls++;
    ((real_T *)S->out[0].data)[k] += 1;
    return 1;
}

/* ---- parameters in the data type of the block ---- */

int_T ssSetNumRunTimeParams(SimStruct *S, int_T n) {
    if (!rl_count(S, n)) return 0;
    S->run = (ssParamRec *)rl_room((size_t)n, sizeof(ssParamRec)); S->nrun = n;
    return 1;
}
int_T ssSetRunTimeParamInfo(SimStruct *S, int_T k, const ssParamRec *p) {
    if (k < 0 || k >= S->nrun) return 0;
    S->run[k] = *p;
    return 1;
}
static real_T rl_number(const void *p, DTypeId t, size_t i) {
    switch (t) {
        case SS_SINGLE: return ((const real32_T *)p)[i];
        case SS_INT8: return ((const int8_T *)p)[i];
        case SS_UINT8: case SS_BOOLEAN: return ((const uint8_T *)p)[i];
        case SS_INT16: return ((const int16_T *)p)[i];
        case SS_UINT16: return ((const uint16_T *)p)[i];
        case SS_INT32: return ((const int32_T *)p)[i];
        case SS_UINT32: return ((const uint32_T *)p)[i];
        default: return ((const real_T *)p)[i];
    }
}
static real_T rl_within(real_T v, real_T lo, real_T hi) { v = floor(v + 0.5); return v > lo ? (v < hi ? v : hi) : lo; }
void ssUpdateDlgParamAsRunTimeParam(SimStruct *S, int_T k) {
    ssParamRec *r = &S->run[k];
    const mxArray *a = S->prm[r->dlgParamIndices[0]];
    size_t i, n = mxGetNumberOfElements(a);
    DTypeId from = rlTypeOf(a);
    for (i = 0; i < n; i++) {
        real_T v = rl_number(mxGetData(a), from, i);
        switch (r->dataTypeId) {
            case SS_SINGLE: ((real32_T *)r->data)[i] = (real32_T)v; break;
            case SS_INT8: ((int8_T *)r->data)[i] = (int8_T)rl_within(v, -128, 127); break;
            case SS_UINT8: ((uint8_T *)r->data)[i] = (uint8_T)rl_within(v, 0, 255); break;
            case SS_BOOLEAN: ((boolean_T *)r->data)[i] = v != 0; break;
            case SS_INT16: ((int16_T *)r->data)[i] = (int16_T)rl_within(v, -32768, 32767); break;
            case SS_UINT16: ((uint16_T *)r->data)[i] = (uint16_T)rl_within(v, 0, 65535); break;
            case SS_INT32: ((int32_T *)r->data)[i] = (int32_T)rl_within(v, -2147483648.0, 2147483647.0); break;
            case SS_UINT32: ((uint32_T *)r->data)[i] = (uint32_T)rl_within(v, 0, 4294967295.0); break;
            default: ((real_T *)r->data)[i] = v;
        }
    }
}
void ssRegDlgParamAsRunTimeParam(SimStruct *S, int_T dlg, int_T k, const char_T *name, DTypeId type) {
    const mxArray *a;
    ssParamRec *r;
    int_T i;
    if (k < 0 || k >= S->nrun || dlg < 0 || dlg >= S->have) { S->error = "A run-time parameter has a number that does not exist."; return; }
    a = S->prm[dlg]; r = &S->run[k];
    if (type < 0) type = rlTypeOf(a);
    if (rlTypeOf(a) < 0 || mxIsComplex(a) || mxIsSparse(a) || type > SS_BOOLEAN) { S->error = "A run-time parameter must be a real numeric array."; return; }
    /* Freed with the block, as rl_sf_free expects them from calloc. */
    r->name = name; r->dataTypeId = type; r->nDimensions = (int_T)mxGetNumberOfDimensions(a);
    r->dimensions = (int_T *)rl_room((size_t)r->nDimensions, sizeof(int_T));
    for (i = 0; i < r->nDimensions; i++) r->dimensions[i] = (int_T)mxGetDimensions(a)[i];
    r->data = rl_room(mxGetNumberOfElements(a), 8);
    r->nDlgParamIndices = 1; r->dlgParamIndices = (int_T *)rl_room(1, sizeof(int_T)); r->dlgParamIndices[0] = dlg;
    r->dataAttributes = S;
    ssUpdateDlgParamAsRunTimeParam(S, k);
}
int_T ssRegAllTunableParamsAsRunTimeParams(SimStruct *S, const char_T *names[]) {
    int_T k;
    if (!ssSetNumRunTimeParams(S, S->have)) return 0;
    for (k = 0; k < S->have; k++) ssRegDlgParamAsRunTimeParam(S, k, k, names[k], DYNAMICALLY_TYPED);
    return S->error == NULL;
}
void ssUpdateAllTunableParamsAsRunTimeParams(SimStruct *S) {
    int_T k;
    for (k = 0; k < S->nrun; k++) if (S->run[k].dataAttributes == S) ssUpdateDlgParamAsRunTimeParam(S, k);
}
int_T ssWriteRTWParameters(SimStruct *S, int_T n, ...) { (void)S; (void)n; return 1; }
int_T ssWriteRTWParamSettings(SimStruct *S, int_T n, ...) { (void)S; (void)n; return 1; }
int_T ssWriteRTWWorkVect(SimStruct *S, const char_T *name, int_T n, ...) { (void)S; (void)name; (void)n; return 1; }
int_T ssWriteRTWStr(SimStruct *S, const char_T *s) { (void)S; (void)s; return 1; }
int_T ssWriteRTWScalarParam(SimStruct *S, const char_T *name, const void *v, DTypeId t) { (void)S; (void)name; (void)v; (void)t; return 1; }
int_T ssWriteRTWStrParam(SimStruct *S, const char_T *name, const char_T *v) { (void)S; (void)name; (void)v; return 1; }

/* ---- entry points ---- */

/* Everything the signals and work vectors need, once their sizes are known. */
static void rl_allocate(SimStruct *S) {
    int_T k, i, d = S->nin ? S->in[0].width : S->nout ? S->out[0].width : 1;
    size_t w;
    RlVec *v[8];
    size_t size[8];
    v[0] = &S->x; v[1] = &S->dx; v[2] = &S->xd; v[3] = &S->rw; v[4] = &S->iw; v[5] = &S->pw; v[6] = &S->mode; v[7] = &S->zc;
    size[0] = size[1] = size[2] = size[3] = size[7] = sizeof(real_T); size[4] = size[6] = sizeof(int_T); size[5] = sizeof(void *);
    if (S->x.n < 0) S->x.n = d;
    S->dx.n = S->x.n;
    for (k = 0; k < 8; k++) {
        if (v[k]->n < 0) v[k]->n = d;
        free(v[k]->data);
        v[k]->data = NULL;
        /* Vectors nobody asked for stay NULL, which programs test for. */
        if (v[k]->n) v[k]->data = rl_room((size_t)v[k]->n, size[k]);
    }
    for (k = 0; k < S->ndwork; k++) {
        RlWork *q = &S->dwork[k];
        if (q->width < 0) q->width = d;
        if (q->type < 0 || q->type > SS_BOOLEAN) { S->error = "A DWork vector has an unknown data type."; return; }
        free(q->data);
        q->data = rl_room((size_t)q->width * (q->cplx > 0 ? 2 : 1), 8);
    }
    for (k = 0; k < S->nin; k++) {
        RlPort *p = &S->in[k];
        w = (size_t)ssGetDataTypeSize(S, p->type) * (p->cplx > 0 ? 2 : 1);
        free(p->data); free((void *)p->ptrs);
        p->data = rl_room((size_t)p->width, w);
        p->ptrs = (const void **)rl_room((size_t)p->width, sizeof(void *));
        for (i = 0; i < p->width; i++) p->ptrs[i] = (char *)p->data + (size_t)i * w;
    }
    for (k = 0; k < S->nout; k++) {
        RlPort *p = &S->out[k];
        free(p->data);
        p->data = rl_room((size_t)p->width, (size_t)ssGetDataTypeSize(S, p->type) * (p->cplx > 0 ? 2 : 1));
    }
}
/* The distinct sample times of ports, in the order of the ports. */
static void rl_port_times(SimStruct *S) {
    int_T k, i, n = S->nin + S->nout;
    real_T *ts, *off;
    if (S->given_tasks != PORT_BASED_SAMPLE_TIMES) {
        if (S->given_tasks < 0) S->error = "Sample times of both the block and its ports are not supported.";
        return;
    }
    ts = (real_T *)rl_room((size_t)n, sizeof(real_T)); off = (real_T *)rl_room((size_t)n, sizeof(real_T));
    S->ntask = 0;
    for (k = 0; k < n; k++) {
        RlPort *p = k < S->nin ? &S->in[k] : &S->out[k - S->nin];
        if (p->ts < 0) S->error = "Every port needs a sample time of its own that is not inherited.";
        for (i = 0; i < S->ntask; i++) if (ts[i] == p->ts && off[i] == p->offset) break;
        if (i == S->ntask) { ts[i] = p->ts; off[i] = p->offset; S->ntask++; }
        p->task = i;
    }
    free(S->ts); free(S->offset); free(S->hit);
    S->ts = ts; S->offset = off; S->hit = (int_T *)rl_room((size_t)n, sizeof(int_T));
}
static void rl_method(void *q, int k) {
    SimStruct *S = (SimStruct *)q;
    int_T i = S->calls;
    (void)i;
#ifdef __cplusplus
    try {
#endif
    switch (k) {
        case 0: mdlInitializeSizes(S); break;
        case 1:
#ifdef MDL_CHECK_PARAMETERS
            mdlCheckParameters(S);
#endif
            break;
        case 2: mdlInitializeSampleTimes(S); if (!S->error) rl_port_times(S); break;
        case 3:
#ifdef MDL_SET_WORK_WIDTHS
            mdlSetWorkWidths(S);
#endif
            if (!S->error) rl_allocate(S);
            break;
        case 4:
#ifdef MDL_SETUP_RUNTIME_RESOURCES
            mdlSetupRuntimeResources(S);
            if (S->error) break;
#endif
#ifdef MDL_START
            mdlStart(S);
#endif
            break;
        case 5:
#ifdef MDL_INITIALIZE_CONDITIONS
            mdlInitializeConditions(S);
#endif
            break;
        case 6:
            S->calls = S->changed = 0;
            if (S->fcn) memset(S->out[0].data, 0, (size_t)S->out[0].width * sizeof(real_T));
            mdlOutputs(S, 0);
            if (S->calls) rl_look(S);
            if (S->changed && !S->error) S->error = "the S-function changes its outputs after it called a subsystem. RustLab runs the subsystem after the S-function, so this is not supported.";
            break;
        case 7:
#ifdef MDL_UPDATE
            mdlUpdate(S, 0);
#endif
            break;
        case 8:
#ifdef MDL_DERIVATIVES
            mdlDerivatives(S);
#endif
            break;
        case 9:
#ifdef MDL_ZERO_CROSSINGS
            mdlZeroCrossings(S);
#endif
            break;
        case 10:
#ifdef MDL_GET_TIME_OF_NEXT_VAR_HIT
            mdlGetTimeOfNextVarHit(S);
#endif
            break;
        case 11:
            mdlTerminate(S);
#ifdef MDL_CLEANUP_RUNTIME_RESOURCES
            mdlCleanupRuntimeResources(S);
#endif
            break;
        default: break;
    }
#ifdef __cplusplus
    } catch (...) {
        S->error = "the S-function threw an exception.";
    }
#endif
}
/* Tell the S-function what its ports are connected to; `port` counts from 0. */
typedef struct { SimStruct *S; int_T port, *dims, nd, width, type, cplx; } RlOffer;
static void rl_offer(void *q, int k) {
    RlOffer *o = (RlOffer *)q;
    SimStruct *S = o->S;
    int_T p = o->port;
    DimsInfo_T d;
    d.width = o->width; d.numDims = o->nd; d.dims = o->dims; d.nextSigDims = NULL;
    (void)p;
#ifdef __cplusplus
    try {
#endif
    switch (k) {
        case 0:
#if defined(MDL_SET_INPUT_PORT_DIMENSION_INFO)
            mdlSetInputPortDimensionInfo(S, p, &d);
#elif defined(MDL_SET_INPUT_PORT_WIDTH)
            mdlSetInputPortWidth(S, p, o->width);
#else
            if (S->in[p].nd < 0) rlSetDims(S, &S->in[p], &d); else rlSetWidth(&S->in[p], o->width);
#endif
            break;
        case 1:
#if defined(MDL_SET_OUTPUT_PORT_DIMENSION_INFO)
            mdlSetOutputPortDimensionInfo(S, p, &d);
#elif defined(MDL_SET_OUTPUT_PORT_WIDTH)
            mdlSetOutputPortWidth(S, p, o->width);
#else
            if (S->out[p].nd < 0) rlSetDims(S, &S->out[p], &d); else rlSetWidth(&S->out[p], o->width);
#endif
            break;
        case 2:
#ifdef MDL_SET_DEFAULT_PORT_DIMENSION_INFO
            mdlSetDefaultPortDimensionInfo(S);
#endif
            break;
        case 3:
#ifdef MDL_SET_INPUT_PORT_DATA_TYPE
            mdlSetInputPortDataType(S, p, o->type);
#else
            S->in[p].type = o->type;
#endif
            break;
        case 4:
#ifdef MDL_SET_OUTPUT_PORT_DATA_TYPE
            mdlSetOutputPortDataType(S, p, o->type);
#else
            S->out[p].type = o->type;
#endif
            break;
        case 5:
#ifdef MDL_SET_DEFAULT_PORT_DATA_TYPES
            mdlSetDefaultPortDataTypes(S);
#endif
            break;
        case 6:
#ifdef MDL_SET_INPUT_PORT_COMPLEX_SIGNAL
            mdlSetInputPortComplexSignal(S, p, o->cplx);
#else
            S->in[p].cplx = o->cplx;
#endif
            break;
        case 7:
#ifdef MDL_SET_OUTPUT_PORT_COMPLEX_SIGNAL
            mdlSetOutputPortComplexSignal(S, p, o->cplx);
#else
            S->out[p].cplx = o->cplx;
#endif
            break;
        default: break;
    }
#ifdef __cplusplus
    } catch (...) {
        S->error = "the S-function threw an exception.";
    }
#endif
}
RL_SF_EXPORT int rl_sf_offer(SimStruct *S, int k, int port, int *dims, int nd, int type, int cplx) {
    RlOffer o;
    int_T i;
    o.S = S; o.port = port; o.dims = dims; o.nd = nd; o.type = type; o.cplx = cplx; o.width = 1;
    for (i = 0; i < nd; i++) o.width *= dims[i];
    return rl_try(rl_offer, &o, k);
}
RL_SF_EXPORT int rl_sf_call(SimStruct *S, int k) { return rl_try(rl_method, S, k); }
RL_SF_EXPORT int rl_sf_has(int k) {
    switch (k) {
#ifdef MDL_UPDATE
        case 7: return 1;
#endif
#ifdef MDL_DERIVATIVES
        case 8: return 1;
#endif
#ifdef MDL_ZERO_CROSSINGS
        case 9: return 1;
#endif
#ifdef MDL_GET_TIME_OF_NEXT_VAR_HIT
        case 10: return 1;
#endif
#ifdef MDL_PROJECTION
        case 12: return 1;
#endif
        default: return 0;
    }
}
RL_SF_EXPORT void *rl_sf_new(const char *path, int n) {
    SimStruct *S = (SimStruct *)calloc(1, sizeof *S);
    if (!S) return NULL;
    S->path = (char_T *)calloc(strlen(path) + 1, 1);
    S->prm = (const mxArray **)calloc((size_t)n + 1, sizeof(mxArray *));
    if (!S->path || !S->prm) { free(S->path); free((void *)S->prm); free(S); return NULL; }
    strcpy(S->path, path);
    S->have = n; S->major = 1; S->final = HUGE_VAL; S->next = HUGE_VAL;
    return S;
}
RL_SF_EXPORT void rl_sf_param(SimStruct *S, int k, mxArray *a) { mexMakeArrayPersistent(a); S->prm[k] = a; }
RL_SF_EXPORT void rl_sf_free(SimStruct *S) {
    RlVec *v[8];
    int_T k;
    v[0] = &S->x; v[1] = &S->dx; v[2] = &S->xd; v[3] = &S->rw; v[4] = &S->iw; v[5] = &S->pw; v[6] = &S->mode; v[7] = &S->zc;
    for (k = 0; k < 8; k++) free(v[k]->data);
    for (k = 0; k < S->nin; k++) { free(S->in[k].data); free((void *)S->in[k].ptrs); }
    for (k = 0; k < S->nout; k++) free(S->out[k].data);
    for (k = 0; k < S->ndwork; k++) free(S->dwork[k].data);
    for (k = 0; k < S->nrun; k++) if (S->run[k].dataAttributes == S) { free(S->run[k].data); free(S->run[k].dimensions); free(S->run[k].dlgParamIndices); }
    for (k = 0; k < S->have; k++) mxDestroyArray((mxArray *)S->prm[k]);
    free(S->run); free(S->in); free(S->out); free(S->dwork); free(S->ts); free(S->offset); free(S->hit); free(S->seen); free((void *)S->prm); free(S->path); free(S);
}
RL_SF_EXPORT const char *rl_sf_error(SimStruct *S) { return S->error; }
RL_SF_EXPORT double rl_sf_get(SimStruct *S, int what, int i, int j) {
    const RlPort *p = what >= 40 ? &S->out[i] : what >= 20 ? &S->in[i] : NULL;
    switch (what) {
        case 0: return S->want;
        case 1: return S->nin;
        case 2: return S->nout;
        case 3: return S->x.n;
        case 4: return S->zc.n;
        case 5: return S->ntask;
        case 6: return S->ts[i];
        case 7: return S->offset[i];
        case 8: return S->next;
        case 9: return S->stop;
        case 10: return S->fcn;
        case 11: return S->options & SS_OPTION_ALLOW_INPUT_SCALAR_EXPANSION ? 1 : 0;
        case 12: return S->mode.n;
        case 20: case 40: return p->width;
        case 21: case 41: return p->nd;
        case 22: case 42: return p->dims[j];
        case 23: case 43: return p->type;
        case 24: case 44: return p->cplx;
        case 25: return p->feed;
        default: return 0;
    }
}
RL_SF_EXPORT void rl_sf_put(SimStruct *S, int what, int i, double v) {
    switch (what) {
        case 0: S->t = v; break;
        case 1: S->major = v != 0; break;
        case 2: S->hit[i] = v != 0; break;
        case 3: S->start = v; break;
        case 4: S->final = v; break;
        case 5: S->fixed = v; break;
        case 6: S->first = v != 0; break;
        case 7: S->ts[i] = v; break;
        case 8: S->in[i].type = (int_T)v; break;
        case 9: S->next = v; break;
        case 10: S->stop = v != 0; break;
        default: break;
    }
}
RL_SF_EXPORT void *rl_sf_data(SimStruct *S, int what, int i) {
    switch (what) {
        case 0: return S->x.data;
        case 1: return S->dx.data;
        case 2: return S->zc.data;
        case 3: return S->in[i].data;
        case 4: return S->out[i].data;
        default: return NULL;
    }
}
/* Called as a function, an S-function has nothing to do. */
void mexFunction(int nl, mxArray *pl[], int nr, const mxArray *pr[]) {
    (void)nl; (void)pl; (void)nr; (void)pr;
    mexErrMsgIdAndTxt("Simulink:SFunctions:Direct", "This is an S-function. Use it in an S-Function block of a block diagram.");
}
#ifdef __cplusplus
}
#endif
#endif
