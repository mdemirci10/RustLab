/* Functions on arrays for MEX files; part of RustLab. */
#ifndef RL_MATRIX_H
#define RL_MATRIX_H
#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "tmwtypes.h"
#ifndef MX_HAS_INTERLEAVED_COMPLEX
#define MX_HAS_INTERLEAVED_COMPLEX 0
#endif
#ifdef __cplusplus
extern "C" {
#elif !defined(__bool_true_false_are_defined)
#include <stdbool.h>
#endif
typedef struct mxArray_tag mxArray;
typedef bool mxLogical;
#ifdef __cplusplus
typedef char16_t mxChar;
#else
typedef uint16_t mxChar;
#endif
typedef enum {
    mxUNKNOWN_CLASS, mxCELL_CLASS, mxSTRUCT_CLASS, mxLOGICAL_CLASS, mxCHAR_CLASS, mxVOID_CLASS, mxDOUBLE_CLASS, mxSINGLE_CLASS,
    mxINT8_CLASS, mxUINT8_CLASS, mxINT16_CLASS, mxUINT16_CLASS, mxINT32_CLASS, mxUINT32_CLASS, mxINT64_CLASS, mxUINT64_CLASS,
    mxFUNCTION_CLASS, mxOPAQUE_CLASS, mxOBJECT_CLASS
} mxClassID;
typedef enum { mxREAL, mxCOMPLEX } mxComplexity;
typedef double mxDouble;
typedef float mxSingle;
typedef int8_T mxInt8;
typedef uint8_T mxUint8;
typedef int16_T mxInt16;
typedef uint16_T mxUint16;
typedef int32_T mxInt32;
typedef uint32_T mxUint32;
typedef int64_T mxInt64;
typedef uint64_T mxUint64;
typedef struct { mxDouble real, imag; } mxComplexDouble;
typedef struct { mxSingle real, imag; } mxComplexSingle;

void *mxMalloc(size_t n);
void *mxCalloc(size_t n, size_t size);
void *mxRealloc(void *p, size_t n);
void mxFree(void *p);

mxArray *mxCreateDoubleMatrix(mwSize m, mwSize n, mxComplexity c);
mxArray *mxCreateDoubleScalar(double x);
mxArray *mxCreateNumericMatrix(mwSize m, mwSize n, mxClassID k, mxComplexity c);
mxArray *mxCreateNumericArray(mwSize nd, const mwSize *d, mxClassID k, mxComplexity c);
mxArray *mxCreateUninitNumericMatrix(size_t m, size_t n, mxClassID k, mxComplexity c);
mxArray *mxCreateUninitNumericArray(size_t nd, size_t *d, mxClassID k, mxComplexity c);
mxArray *mxCreateString(const char *s);
mxArray *mxCreateCharArray(mwSize nd, const mwSize *d);
mxArray *mxCreateCharMatrixFromStrings(mwSize m, const char **s);
mxArray *mxCreateLogicalScalar(mxLogical x);
mxArray *mxCreateLogicalMatrix(mwSize m, mwSize n);
mxArray *mxCreateLogicalArray(mwSize nd, const mwSize *d);
mxArray *mxCreateSparse(mwSize m, mwSize n, mwSize nzmax, mxComplexity c);
mxArray *mxCreateSparseLogicalMatrix(mwSize m, mwSize n, mwSize nzmax);
mxArray *mxCreateCellMatrix(mwSize m, mwSize n);
mxArray *mxCreateCellArray(mwSize nd, const mwSize *d);
mxArray *mxCreateStructMatrix(mwSize m, mwSize n, int nf, const char **f);
mxArray *mxCreateStructArray(mwSize nd, const mwSize *d, int nf, const char **f);
mxArray *mxDuplicateArray(const mxArray *a);
void mxDestroyArray(mxArray *a);

mxClassID mxGetClassID(const mxArray *a);
const char *mxGetClassName(const mxArray *a);
bool mxIsClass(const mxArray *a, const char *name);
bool mxIsDouble(const mxArray *a);
bool mxIsSingle(const mxArray *a);
bool mxIsInt8(const mxArray *a);
bool mxIsUint8(const mxArray *a);
bool mxIsInt16(const mxArray *a);
bool mxIsUint16(const mxArray *a);
bool mxIsInt32(const mxArray *a);
bool mxIsUint32(const mxArray *a);
bool mxIsInt64(const mxArray *a);
bool mxIsUint64(const mxArray *a);
bool mxIsNumeric(const mxArray *a);
bool mxIsComplex(const mxArray *a);
bool mxIsChar(const mxArray *a);
bool mxIsLogical(const mxArray *a);
bool mxIsLogicalScalar(const mxArray *a);
bool mxIsLogicalScalarTrue(const mxArray *a);
bool mxIsCell(const mxArray *a);
bool mxIsStruct(const mxArray *a);
bool mxIsSparse(const mxArray *a);
bool mxIsEmpty(const mxArray *a);
bool mxIsScalar(const mxArray *a);
bool mxIsFunctionHandle(const mxArray *a);
bool mxIsOpaque(const mxArray *a);
bool mxIsObject(const mxArray *a);
bool mxIsFromGlobalWS(const mxArray *a);

size_t mxGetM(const mxArray *a);
size_t mxGetN(const mxArray *a);
void mxSetM(mxArray *a, mwSize m);
void mxSetN(mxArray *a, mwSize n);
mwSize mxGetNumberOfDimensions(const mxArray *a);
const mwSize *mxGetDimensions(const mxArray *a);
int mxSetDimensions(mxArray *a, const mwSize *d, mwSize nd);
size_t mxGetNumberOfElements(const mxArray *a);
size_t mxGetElementSize(const mxArray *a);
mwIndex mxCalcSingleSubscript(const mxArray *a, mwSize n, const mwIndex *s);

double mxGetScalar(const mxArray *a);
double *mxGetPr(const mxArray *a);
void mxSetPr(mxArray *a, double *p);
void *mxGetData(const mxArray *a);
void mxSetData(mxArray *a, void *p);
#if !MX_HAS_INTERLEAVED_COMPLEX
double *mxGetPi(const mxArray *a);
void mxSetPi(mxArray *a, double *p);
void *mxGetImagData(const mxArray *a);
void mxSetImagData(mxArray *a, void *p);
#endif
mxDouble *mxGetDoubles(const mxArray *a);
mxSingle *mxGetSingles(const mxArray *a);
mxInt8 *mxGetInt8s(const mxArray *a);
mxUint8 *mxGetUint8s(const mxArray *a);
mxInt16 *mxGetInt16s(const mxArray *a);
mxUint16 *mxGetUint16s(const mxArray *a);
mxInt32 *mxGetInt32s(const mxArray *a);
mxUint32 *mxGetUint32s(const mxArray *a);
mxInt64 *mxGetInt64s(const mxArray *a);
mxUint64 *mxGetUint64s(const mxArray *a);
int mxSetDoubles(mxArray *a, mxDouble *p);
int mxSetSingles(mxArray *a, mxSingle *p);
#if MX_HAS_INTERLEAVED_COMPLEX
mxComplexDouble *mxGetComplexDoubles(const mxArray *a);
mxComplexSingle *mxGetComplexSingles(const mxArray *a);
int mxSetComplexDoubles(mxArray *a, mxComplexDouble *p);
#endif
int mxMakeArrayReal(mxArray *a);
int mxMakeArrayComplex(mxArray *a);
mxLogical *mxGetLogicals(const mxArray *a);
mxChar *mxGetChars(const mxArray *a);
int mxGetString(const mxArray *a, char *s, mwSize n);
char *mxArrayToString(const mxArray *a);
char *mxArrayToUTF8String(const mxArray *a);

mwIndex *mxGetIr(const mxArray *a);
mwIndex *mxGetJc(const mxArray *a);
void mxSetIr(mxArray *a, mwIndex *p);
void mxSetJc(mxArray *a, mwIndex *p);
mwSize mxGetNzmax(const mxArray *a);
void mxSetNzmax(mxArray *a, mwSize n);

mxArray *mxGetCell(const mxArray *a, mwIndex i);
void mxSetCell(mxArray *a, mwIndex i, mxArray *v);
int mxGetNumberOfFields(const mxArray *a);
const char *mxGetFieldNameByNumber(const mxArray *a, int k);
int mxGetFieldNumber(const mxArray *a, const char *name);
mxArray *mxGetField(const mxArray *a, mwIndex i, const char *name);
void mxSetField(mxArray *a, mwIndex i, const char *name, mxArray *v);
mxArray *mxGetFieldByNumber(const mxArray *a, mwIndex i, int k);
void mxSetFieldByNumber(mxArray *a, mwIndex i, int k, mxArray *v);
int mxAddField(mxArray *a, const char *name);
void mxRemoveField(mxArray *a, int k);
mxArray *mxGetProperty(const mxArray *a, mwIndex i, const char *name);

double mxGetInf(void);
double mxGetNaN(void);
double mxGetEps(void);
bool mxIsInf(double x);
bool mxIsNaN(double x);
bool mxIsFinite(double x);
#ifdef NDEBUG
#define mxAssert(test, msg) ((void)0)
#else
#define mxAssert(test, msg) assert(test)
#endif
#define mxAssertS(test, msg) mxAssert(test, msg)
#ifdef __cplusplus
}
#endif
#endif
