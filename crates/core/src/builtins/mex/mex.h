/* What MEX files need to talk to RustLab. */
#ifndef RL_MEX_H
#define RL_MEX_H
#define MATLAB_MEX_FILE 1
#include <math.h>
#include <stdio.h>
#include "matrix.h"
#ifdef __cplusplus
extern "C" {
#endif
#if defined(__GNUC__) || defined(__clang__)
#define RL_FORMAT(a, b) __attribute__((format(printf, a, b)))
#else
#define RL_FORMAT(a, b)
#endif
void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]);

int mexPrintf(const char *f, ...) RL_FORMAT(1, 2);
void mexErrMsgTxt(const char *s);
void mexErrMsgIdAndTxt(const char *id, const char *f, ...) RL_FORMAT(2, 3);
void mexWarnMsgTxt(const char *s);
void mexWarnMsgIdAndTxt(const char *id, const char *f, ...) RL_FORMAT(2, 3);

int mexCallMATLAB(int nlhs, mxArray *plhs[], int nrhs, mxArray *prhs[], const char *name);
mxArray *mexCallMATLABWithTrap(int nlhs, mxArray *plhs[], int nrhs, mxArray *prhs[], const char *name);
int mexEvalString(const char *s);
mxArray *mexEvalStringWithTrap(const char *s);
void mexSetTrapFlag(int on);
mxArray *mexGetVariable(const char *space, const char *name);
const mxArray *mexGetVariablePtr(const char *space, const char *name);
int mexPutVariable(const char *space, const char *name, const mxArray *v);

const char *mexFunctionName(void);
void mexLock(void);
void mexUnlock(void);
bool mexIsLocked(void);
int mexAtExit(void (*f)(void));
void mexMakeMemoryPersistent(void *p);
void mexMakeArrayPersistent(mxArray *a);
bool utIsInterruptPending(void);
#define printf mexPrintf
#ifdef __cplusplus
}
#endif
#endif
