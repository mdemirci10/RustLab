/* Compiled into every MEX file: the mx and mex functions, and the few entry
   points RustLab calls. Everything allocated during a call is freed after it
   unless it was made persistent. */
#include <float.h>
#include <setjmp.h>
#include <stdarg.h>
#include "mex.h"
#undef printf
#ifdef _WIN32
#define RL_EXPORT __declspec(dllexport)
#else
#define RL_EXPORT __attribute__((visibility("default")))
#endif

/* Known to RustLab: keep in step with mex.rs. */
struct mxArray_tag {
    int cls, complex_, sparse, spare;
    size_t nd, *dims;
    void *re, *im;
    size_t *ir, *jc, nzmax, nf;
    char **names;
    /* Values without an equivalent here are kept by RustLab under a number. */
    size_t id;
    char *cname;
};
typedef struct {
    void *it;
    void (*print)(void *, const char *, size_t);
    void (*warn)(void *, const char *, const char *);
    /* These return 0, or 1 after an error. */
    int (*call)(void *, int, mxArray **, int, mxArray **, const char *);
    int (*eval)(void *, const char *);
    int (*get)(void *, const char *, const char *, mxArray **);
    int (*put)(void *, const char *, const char *, const mxArray *);
    mxArray *(*problem)(void *);
    int (*stopped)(void *);
} Host;

/* ---- memory ---- */

typedef struct Block { struct Block *prev, *next; struct Block **list; size_t n; } Block;
static Block *kept;
typedef struct Call { struct Call *up; Block *mem; jmp_buf out; Host *h; int trap; char id[256], msg[4096]; } Call;
static Call *now;
static int locks;
static void (*leave)(void);
static char fname[256];

static Block *head(void *p) { return (Block *)p - 1; }
static void put_in(Block *b, Block **list) {
    b->list = list; b->prev = NULL; b->next = *list;
    if (*list) (*list)->prev = b;
    *list = b;
}
static void take_out(Block *b) {
    if (b->prev) b->prev->next = b->next; else *b->list = b->next;
    if (b->next) b->next->prev = b->prev;
}
void *mxMalloc(size_t n) {
    Block *b = n > SIZE_MAX - sizeof(Block) ? NULL : (Block *)malloc(sizeof(Block) + n);
    if (!b) { if (now) mexErrMsgIdAndTxt("MATLAB:nomem", "Out of memory."); return NULL; }
    b->n = n;
    put_in(b, now ? &now->mem : &kept);
    return b + 1;
}
void *mxCalloc(size_t n, size_t size) {
    void *p;
    if (size && n > SIZE_MAX / size) { mexErrMsgIdAndTxt("MATLAB:nomem", "Out of memory."); return NULL; }
    p = mxMalloc(n * size);
    if (p) memset(p, 0, n * size);
    return p;
}
void mxFree(void *p) {
    if (p) { take_out(head(p)); free(head(p)); }
}
void *mxRealloc(void *p, size_t n) {
    void *q;
    if (!p) return mxMalloc(n);
    if (!n) { mxFree(p); return NULL; }
    q = mxMalloc(n);
    if (!q) return NULL;
    memcpy(q, p, head(p)->n < n ? head(p)->n : n);
    if (head(p)->list == &kept) mexMakeMemoryPersistent(q);
    mxFree(p);
    return q;
}
void mexMakeMemoryPersistent(void *p) {
    if (p) { take_out(head(p)); put_in(head(p), &kept); }
}
static int pointers(const mxArray *a) { return a->cls == mxCELL_CLASS || a->cls == mxSTRUCT_CLASS; }
static size_t slots(const mxArray *a) { return mxGetNumberOfElements(a) * (a->cls == mxSTRUCT_CLASS ? a->nf : 1); }
void mexMakeArrayPersistent(mxArray *a) {
    size_t k;
    if (!a) return;
    if (pointers(a)) for (k = 0; k < slots(a); k++) mexMakeArrayPersistent(((mxArray **)a->re)[k]);
    for (k = 0; k < a->nf; k++) mexMakeMemoryPersistent(a->names[k]);
    mexMakeMemoryPersistent(a->names); mexMakeMemoryPersistent(a->cname);
    mexMakeMemoryPersistent(a->re); mexMakeMemoryPersistent(a->im);
    mexMakeMemoryPersistent(a->ir); mexMakeMemoryPersistent(a->jc);
    mexMakeMemoryPersistent(a->dims); mexMakeMemoryPersistent(a);
}
static char *copy(const char *s) {
    size_t n = strlen(s) + 1;
    char *p = (char *)mxMalloc(n);
    memcpy(p, s, n);
    return p;
}

/* ---- arrays ---- */

static size_t width(int k) {
    switch (k) {
        case mxCELL_CLASS: case mxSTRUCT_CLASS: return sizeof(void *);
        case mxLOGICAL_CLASS: case mxINT8_CLASS: case mxUINT8_CLASS: return 1;
        case mxCHAR_CLASS: case mxINT16_CLASS: case mxUINT16_CLASS: return 2;
        case mxSINGLE_CLASS: case mxINT32_CLASS: case mxUINT32_CLASS: return 4;
        default: return 8;
    }
}
static mxArray *blank(mwSize nd, const mwSize *d, int k) {
    mxArray *a = (mxArray *)mxCalloc(1, sizeof *a);
    size_t i;
    a->cls = k;
    a->nd = nd < 2 ? 2 : nd;
    a->dims = (size_t *)mxMalloc(a->nd * sizeof(size_t));
    for (i = 0; i < a->nd; i++) a->dims[i] = i < nd ? d[i] : 1;
    while (a->nd > 2 && a->dims[a->nd - 1] == 1) a->nd--;
    return a;
}
static size_t count(const mxArray *a) {
    size_t n = 1, i;
    for (i = 0; i < a->nd; i++) {
        if (a->dims[i] && n > SIZE_MAX / 32 / a->dims[i]) mexErrMsgIdAndTxt("MATLAB:pmaxsize", "Maximum variable size exceeded.");
        n *= a->dims[i];
    }
    return n;
}
mxArray *mxCreateNumericArray(mwSize nd, const mwSize *d, mxClassID k, mxComplexity c) {
    mxArray *a = blank(nd, d, k);
    size_t n = count(a), w = width(k);
    a->complex_ = c == mxCOMPLEX;
#if MX_HAS_INTERLEAVED_COMPLEX
    a->re = mxCalloc(n * (a->complex_ ? 2 : 1) + 1, w);
#else
    a->re = mxCalloc(n + 1, w);
    if (a->complex_) a->im = mxCalloc(n + 1, w);
#endif
    return a;
}
static mxArray *matrix(mwSize m, mwSize n, int k, mxComplexity c) {
    mwSize d[2]; d[0] = m; d[1] = n;
    return mxCreateNumericArray(2, d, (mxClassID)k, c);
}
mxArray *mxCreateNumericMatrix(mwSize m, mwSize n, mxClassID k, mxComplexity c) { return matrix(m, n, k, c); }
mxArray *mxCreateUninitNumericMatrix(size_t m, size_t n, mxClassID k, mxComplexity c) { return matrix(m, n, k, c); }
mxArray *mxCreateUninitNumericArray(size_t nd, size_t *d, mxClassID k, mxComplexity c) { return mxCreateNumericArray(nd, d, k, c); }
mxArray *mxCreateDoubleMatrix(mwSize m, mwSize n, mxComplexity c) { return matrix(m, n, mxDOUBLE_CLASS, c); }
mxArray *mxCreateDoubleScalar(double x) {
    mxArray *a = matrix(1, 1, mxDOUBLE_CLASS, mxREAL);
    *(double *)a->re = x;
    return a;
}
mxArray *mxCreateLogicalMatrix(mwSize m, mwSize n) { return matrix(m, n, mxLOGICAL_CLASS, mxREAL); }
mxArray *mxCreateLogicalArray(mwSize nd, const mwSize *d) { return mxCreateNumericArray(nd, d, mxLOGICAL_CLASS, mxREAL); }
mxArray *mxCreateLogicalScalar(mxLogical x) {
    mxArray *a = mxCreateLogicalMatrix(1, 1);
    *(mxLogical *)a->re = x;
    return a;
}
mxArray *mxCreateCharArray(mwSize nd, const mwSize *d) { return mxCreateNumericArray(nd, d, mxCHAR_CLASS, mxREAL); }
/* UTF-8 to UTF-16; returns the number of units, writing them when `o` is given. */
static size_t widen(const char *s, uint16_t *o) {
    const unsigned char *p = (const unsigned char *)s;
    size_t n = 0;
    while (*p) {
        uint32_t c = *p++;
        int more = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0, k;
        for (k = 0; k < more; k++) if ((p[k] & 0xC0) != 0x80) break;
        if (more && k == more) {
            c &= 0x3F >> more;
            while (more--) c = c << 6 | (*p++ & 0x3F);
        }
        if (c > 0xFFFF) {
            c -= 0x10000;
            if (o) { o[n] = (uint16_t)(0xD800 | c >> 10); o[n + 1] = (uint16_t)(0xDC00 | (c & 0x3FF)); }
            n += 2;
        } else { if (o) o[n] = (uint16_t)c; n++; }
    }
    return n;
}
mxArray *mxCreateString(const char *s) {
    size_t n = s ? widen(s, NULL) : 0;
    mxArray *a = matrix(n ? 1 : 0, n, mxCHAR_CLASS, mxREAL);
    if (n) widen(s, (uint16_t *)a->re);
    return a;
}
mxArray *mxCreateCharMatrixFromStrings(mwSize m, const char **s) {
    size_t w = 0, i, j, n;
    mxArray *a;
    for (i = 0; i < m; i++) { n = widen(s[i], NULL); if (n > w) w = n; }
    a = matrix(m, w, mxCHAR_CLASS, mxREAL);
    for (i = 0; i < m; i++) {
        uint16_t *t = (uint16_t *)mxMalloc((w + 1) * 2);
        n = widen(s[i], t);
        for (j = 0; j < w; j++) ((uint16_t *)a->re)[i + j * m] = j < n ? t[j] : ' ';
        mxFree(t);
    }
    return a;
}
static mxArray *sparse(mwSize m, mwSize n, mwSize nz, int k, mxComplexity c) {
    mwSize d[2]; mxArray *a;
    d[0] = m; d[1] = n;
    a = blank(2, d, k);
    if (!nz) nz = 1;
    a->sparse = 1; a->nzmax = nz; a->complex_ = c == mxCOMPLEX;
    a->ir = (size_t *)mxCalloc(nz, sizeof(size_t));
    a->jc = (size_t *)mxCalloc(n + 1, sizeof(size_t));
#if MX_HAS_INTERLEAVED_COMPLEX
    a->re = mxCalloc(nz * (a->complex_ ? 2 : 1), width(k));
#else
    a->re = mxCalloc(nz, width(k));
    if (a->complex_) a->im = mxCalloc(nz, width(k));
#endif
    return a;
}
mxArray *mxCreateSparse(mwSize m, mwSize n, mwSize nz, mxComplexity c) { return sparse(m, n, nz, mxDOUBLE_CLASS, c); }
mxArray *mxCreateSparseLogicalMatrix(mwSize m, mwSize n, mwSize nz) { return sparse(m, n, nz, mxLOGICAL_CLASS, mxREAL); }
mxArray *mxCreateCellArray(mwSize nd, const mwSize *d) { return mxCreateNumericArray(nd, d, mxCELL_CLASS, mxREAL); }
mxArray *mxCreateCellMatrix(mwSize m, mwSize n) { return matrix(m, n, mxCELL_CLASS, mxREAL); }
mxArray *mxCreateStructArray(mwSize nd, const mwSize *d, int nf, const char **f) {
    mxArray *a = blank(nd, d, mxSTRUCT_CLASS);
    int k;
    a->names = (char **)mxCalloc((size_t)nf + 1, sizeof(char *));
    for (k = 0; k < nf; k++) a->names[k] = copy(f[k]);
    a->nf = (size_t)nf;
    a->re = mxCalloc(count(a) * a->nf + 1, sizeof(void *));
    return a;
}
mxArray *mxCreateStructMatrix(mwSize m, mwSize n, int nf, const char **f) {
    mwSize d[2]; d[0] = m; d[1] = n;
    return mxCreateStructArray(2, d, nf, f);
}
static void *twin(const void *p) {
    void *q;
    if (!p) return NULL;
    q = mxMalloc(head((void *)p)->n);
    memcpy(q, p, head((void *)p)->n);
    return q;
}
mxArray *mxDuplicateArray(const mxArray *a) {
    mxArray *b;
    size_t k;
    if (!a) return NULL;
    b = (mxArray *)twin(a);
    b->dims = (size_t *)twin(a->dims); b->re = twin(a->re); b->im = twin(a->im);
    b->ir = (size_t *)twin(a->ir); b->jc = (size_t *)twin(a->jc);
    b->names = (char **)twin(a->names); b->cname = (char *)twin(a->cname);
    for (k = 0; k < a->nf; k++) b->names[k] = copy(a->names[k]);
    if (pointers(a)) for (k = 0; k < slots(a); k++) ((mxArray **)b->re)[k] = mxDuplicateArray(((mxArray **)a->re)[k]);
    return b;
}
void mxDestroyArray(mxArray *a) {
    size_t k;
    if (!a) return;
    if (pointers(a) && a->re) for (k = 0; k < slots(a); k++) mxDestroyArray(((mxArray **)a->re)[k]);
    for (k = 0; k < a->nf; k++) mxFree(a->names[k]);
    mxFree(a->names); mxFree(a->cname); mxFree(a->re); mxFree(a->im); mxFree(a->ir); mxFree(a->jc); mxFree(a->dims); mxFree(a);
}

mxClassID mxGetClassID(const mxArray *a) { return (mxClassID)a->cls; }
const char *mxGetClassName(const mxArray *a) {
    static const char *n[] = {"unknown", "cell", "struct", "logical", "char", "void", "double", "single", "int8", "uint8", "int16", "uint16", "int32", "uint32", "int64", "uint64", "function_handle", "opaque", "object"};
    return a->cname ? a->cname : n[a->cls];
}
bool mxIsClass(const mxArray *a, const char *name) {
    return !strcmp(mxGetClassName(a), name) || (!strcmp(name, "numeric") && mxIsNumeric(a)) || (!strcmp(name, "float") && (a->cls == mxDOUBLE_CLASS || a->cls == mxSINGLE_CLASS));
}
#define IS(f, k) bool f(const mxArray *a) { return a->cls == k; }
IS(mxIsDouble, mxDOUBLE_CLASS) IS(mxIsSingle, mxSINGLE_CLASS) IS(mxIsInt8, mxINT8_CLASS) IS(mxIsUint8, mxUINT8_CLASS)
IS(mxIsInt16, mxINT16_CLASS) IS(mxIsUint16, mxUINT16_CLASS) IS(mxIsInt32, mxINT32_CLASS) IS(mxIsUint32, mxUINT32_CLASS)
IS(mxIsInt64, mxINT64_CLASS) IS(mxIsUint64, mxUINT64_CLASS) IS(mxIsChar, mxCHAR_CLASS) IS(mxIsLogical, mxLOGICAL_CLASS)
IS(mxIsCell, mxCELL_CLASS) IS(mxIsStruct, mxSTRUCT_CLASS) IS(mxIsFunctionHandle, mxFUNCTION_CLASS) IS(mxIsOpaque, mxOPAQUE_CLASS) IS(mxIsObject, mxOBJECT_CLASS)
bool mxIsNumeric(const mxArray *a) { return a->cls >= mxDOUBLE_CLASS && a->cls <= mxUINT64_CLASS; }
bool mxIsComplex(const mxArray *a) { return a->complex_ != 0; }
bool mxIsSparse(const mxArray *a) { return a->sparse != 0; }
bool mxIsEmpty(const mxArray *a) { return mxGetNumberOfElements(a) == 0; }
bool mxIsScalar(const mxArray *a) { return mxGetNumberOfElements(a) == 1; }
bool mxIsLogicalScalar(const mxArray *a) { return mxIsLogical(a) && mxIsScalar(a); }
bool mxIsLogicalScalarTrue(const mxArray *a) { return mxIsLogicalScalar(a) && mxGetScalar(a) != 0; }
bool mxIsFromGlobalWS(const mxArray *a) { (void)a; return false; }

size_t mxGetM(const mxArray *a) { return a->dims[0]; }
size_t mxGetN(const mxArray *a) {
    size_t n = 1, i;
    for (i = 1; i < a->nd; i++) n *= a->dims[i];
    return n;
}
void mxSetM(mxArray *a, mwSize m) { a->dims[0] = m; }
void mxSetN(mxArray *a, mwSize n) { a->dims[1] = n; a->nd = 2; }
mwSize mxGetNumberOfDimensions(const mxArray *a) { return a->nd; }
const mwSize *mxGetDimensions(const mxArray *a) { return a->dims; }
int mxSetDimensions(mxArray *a, const mwSize *d, mwSize nd) {
    mxArray *b = blank(nd, d, a->cls);
    mxFree(a->dims);
    a->dims = b->dims; a->nd = b->nd;
    mxFree(b);
    return 0;
}
size_t mxGetNumberOfElements(const mxArray *a) {
    size_t n = 1, i;
    for (i = 0; i < a->nd; i++) n *= a->dims[i];
    return n;
}
size_t mxGetElementSize(const mxArray *a) { return width(a->cls) * (MX_HAS_INTERLEAVED_COMPLEX && a->complex_ ? 2 : 1); }
mwIndex mxCalcSingleSubscript(const mxArray *a, mwSize n, const mwIndex *s) {
    size_t k, r = 0, m = 1;
    for (k = 0; k < n; k++) { r += s[k] * m; if (k < a->nd) m *= a->dims[k]; }
    return r;
}
double mxGetScalar(const mxArray *a) {
    if (!a->re || (!a->sparse && mxIsEmpty(a))) return 0;
    if (a->sparse && a->jc[a->dims[1]] == 0) return 0;
    switch (a->cls) {
        case mxDOUBLE_CLASS: return *(double *)a->re;
        case mxSINGLE_CLASS: return *(float *)a->re;
        case mxINT8_CLASS: return *(int8_T *)a->re;
        case mxLOGICAL_CLASS: case mxUINT8_CLASS: return *(uint8_T *)a->re;
        case mxINT16_CLASS: return *(int16_T *)a->re;
        case mxCHAR_CLASS: case mxUINT16_CLASS: return *(uint16_T *)a->re;
        case mxINT32_CLASS: return *(int32_T *)a->re;
        case mxUINT32_CLASS: return *(uint32_T *)a->re;
        case mxINT64_CLASS: return (double)*(int64_T *)a->re;
        case mxUINT64_CLASS: return (double)*(uint64_T *)a->re;
        default: return 0;
    }
}
double *mxGetPr(const mxArray *a) { return (double *)a->re; }
void mxSetPr(mxArray *a, double *p) { a->re = p; }
void *mxGetData(const mxArray *a) { return a->re; }
void mxSetData(mxArray *a, void *p) { a->re = p; }
#if !MX_HAS_INTERLEAVED_COMPLEX
double *mxGetPi(const mxArray *a) { return (double *)a->im; }
void mxSetPi(mxArray *a, double *p) { a->im = p; a->complex_ = p != NULL; }
void *mxGetImagData(const mxArray *a) { return a->im; }
void mxSetImagData(mxArray *a, void *p) { a->im = p; a->complex_ = p != NULL; }
#endif
#define TYPED(f, t, k) t *f(const mxArray *a) { return a->cls == k && !(MX_HAS_INTERLEAVED_COMPLEX && a->complex_) ? (t *)a->re : NULL; }
TYPED(mxGetDoubles, mxDouble, mxDOUBLE_CLASS) TYPED(mxGetSingles, mxSingle, mxSINGLE_CLASS)
TYPED(mxGetInt8s, mxInt8, mxINT8_CLASS) TYPED(mxGetUint8s, mxUint8, mxUINT8_CLASS) TYPED(mxGetInt16s, mxInt16, mxINT16_CLASS)
TYPED(mxGetUint16s, mxUint16, mxUINT16_CLASS) TYPED(mxGetInt32s, mxInt32, mxINT32_CLASS) TYPED(mxGetUint32s, mxUint32, mxUINT32_CLASS)
TYPED(mxGetInt64s, mxInt64, mxINT64_CLASS) TYPED(mxGetUint64s, mxUint64, mxUINT64_CLASS)
int mxSetDoubles(mxArray *a, mxDouble *p) { a->re = p; return 1; }
int mxSetSingles(mxArray *a, mxSingle *p) { a->re = p; return 1; }
#if MX_HAS_INTERLEAVED_COMPLEX
mxComplexDouble *mxGetComplexDoubles(const mxArray *a) { return a->cls == mxDOUBLE_CLASS && a->complex_ ? (mxComplexDouble *)a->re : NULL; }
mxComplexSingle *mxGetComplexSingles(const mxArray *a) { return a->cls == mxSINGLE_CLASS && a->complex_ ? (mxComplexSingle *)a->re : NULL; }
int mxSetComplexDoubles(mxArray *a, mxComplexDouble *p) { a->re = p; a->complex_ = 1; return 1; }
#endif
static size_t stored(const mxArray *a) { return a->sparse ? a->nzmax : mxGetNumberOfElements(a); }
int mxMakeArrayReal(mxArray *a) {
#if MX_HAS_INTERLEAVED_COMPLEX
    size_t w = width(a->cls), n = stored(a), k;
    if (a->complex_) for (k = 1; k < n; k++) memmove((char *)a->re + k * w, (char *)a->re + 2 * k * w, w);
#else
    mxFree(a->im); a->im = NULL;
#endif
    a->complex_ = 0;
    return 1;
}
int mxMakeArrayComplex(mxArray *a) {
    size_t w = width(a->cls), n = stored(a);
    if (a->complex_ || !mxIsNumeric(a)) return a->complex_;
#if MX_HAS_INTERLEAVED_COMPLEX
    {
        char *q = (char *)mxCalloc(2 * n + 1, w);
        size_t k;
        for (k = 0; k < n; k++) memcpy(q + 2 * k * w, (char *)a->re + k * w, w);
        mxFree(a->re); a->re = q;
    }
#else
    a->im = mxCalloc(n + 1, w);
#endif
    a->complex_ = 1;
    return 1;
}
mxLogical *mxGetLogicals(const mxArray *a) { return a->cls == mxLOGICAL_CLASS ? (mxLogical *)a->re : NULL; }
mxChar *mxGetChars(const mxArray *a) { return a->cls == mxCHAR_CLASS ? (mxChar *)a->re : NULL; }
char *mxArrayToUTF8String(const mxArray *a) {
    size_t n, k;
    unsigned char *s, *p;
    const uint16_t *u;
    if (a->cls != mxCHAR_CLASS) return NULL;
    n = mxGetNumberOfElements(a); u = (const uint16_t *)a->re;
    p = s = (unsigned char *)mxMalloc(3 * n + 1);
    for (k = 0; k < n; k++) {
        uint32_t c = u[k];
        if (c >= 0xD800 && c < 0xDC00 && k + 1 < n && u[k + 1] >= 0xDC00 && u[k + 1] < 0xE000) c = 0x10000 + ((c - 0xD800) << 10) + (u[++k] - 0xDC00u);
        if (c < 0x80) *p++ = (unsigned char)c;
        else if (c < 0x800) { *p++ = (unsigned char)(0xC0 | c >> 6); *p++ = (unsigned char)(0x80 | (c & 0x3F)); }
        else if (c < 0x10000) { *p++ = (unsigned char)(0xE0 | c >> 12); *p++ = (unsigned char)(0x80 | (c >> 6 & 0x3F)); *p++ = (unsigned char)(0x80 | (c & 0x3F)); }
        else { *p++ = (unsigned char)(0xF0 | c >> 18); *p++ = (unsigned char)(0x80 | (c >> 12 & 0x3F)); *p++ = (unsigned char)(0x80 | (c >> 6 & 0x3F)); *p++ = (unsigned char)(0x80 | (c & 0x3F)); }
    }
    *p = 0;
    return (char *)s;
}
char *mxArrayToString(const mxArray *a) { return mxArrayToUTF8String(a); }
int mxGetString(const mxArray *a, char *s, mwSize n) {
    char *t = mxArrayToUTF8String(a);
    size_t k;
    if (!t || !n) { if (n) *s = 0; return 1; }
    k = strlen(t);
    if (k < n) { memcpy(s, t, k + 1); mxFree(t); return 0; }
    memcpy(s, t, n - 1); s[n - 1] = 0;
    mxFree(t);
    return 1;
}
mwIndex *mxGetIr(const mxArray *a) { return a->ir; }
mwIndex *mxGetJc(const mxArray *a) { return a->jc; }
void mxSetIr(mxArray *a, mwIndex *p) { a->ir = p; }
void mxSetJc(mxArray *a, mwIndex *p) { a->jc = p; }
mwSize mxGetNzmax(const mxArray *a) { return a->sparse ? a->nzmax : mxGetNumberOfElements(a); }
void mxSetNzmax(mxArray *a, mwSize n) { a->nzmax = n; }

mxArray *mxGetCell(const mxArray *a, mwIndex i) { return a->cls == mxCELL_CLASS && i < mxGetNumberOfElements(a) ? ((mxArray **)a->re)[i] : NULL; }
void mxSetCell(mxArray *a, mwIndex i, mxArray *v) {
    if (a->cls == mxCELL_CLASS && i < mxGetNumberOfElements(a)) ((mxArray **)a->re)[i] = v;
}
int mxGetNumberOfFields(const mxArray *a) { return (int)a->nf; }
const char *mxGetFieldNameByNumber(const mxArray *a, int k) { return k >= 0 && (size_t)k < a->nf ? a->names[k] : NULL; }
int mxGetFieldNumber(const mxArray *a, const char *name) {
    size_t k;
    for (k = 0; k < a->nf; k++) if (!strcmp(a->names[k], name)) return (int)k;
    return -1;
}
mxArray *mxGetFieldByNumber(const mxArray *a, mwIndex i, int k) {
    return a->cls == mxSTRUCT_CLASS && k >= 0 && (size_t)k < a->nf && i < mxGetNumberOfElements(a) ? ((mxArray **)a->re)[i * a->nf + (size_t)k] : NULL;
}
void mxSetFieldByNumber(mxArray *a, mwIndex i, int k, mxArray *v) {
    if (a->cls == mxSTRUCT_CLASS && k >= 0 && (size_t)k < a->nf && i < mxGetNumberOfElements(a)) ((mxArray **)a->re)[i * a->nf + (size_t)k] = v;
}
mxArray *mxGetField(const mxArray *a, mwIndex i, const char *name) { return mxGetFieldByNumber(a, i, mxGetFieldNumber(a, name)); }
void mxSetField(mxArray *a, mwIndex i, const char *name, mxArray *v) { mxSetFieldByNumber(a, i, mxGetFieldNumber(a, name), v); }
static void fields(mxArray *a, size_t nf, char **names, size_t skip) {
    size_t n = mxGetNumberOfElements(a), i, k, j;
    mxArray **q = (mxArray **)mxCalloc(n * nf + 1, sizeof(void *));
    for (i = 0; i < n; i++) for (k = j = 0; k < a->nf; k++) if (k != skip) q[i * nf + j++] = ((mxArray **)a->re)[i * a->nf + k];
    mxFree(a->re); mxFree(a->names);
    a->re = q; a->names = names; a->nf = nf;
}
int mxAddField(mxArray *a, const char *name) {
    int k = mxGetFieldNumber(a, name);
    char **n;
    if (a->cls != mxSTRUCT_CLASS || k >= 0) return k;
    n = (char **)mxCalloc(a->nf + 2, sizeof(char *));
    if (a->nf) memcpy(n, a->names, a->nf * sizeof(char *));
    n[a->nf] = copy(name);
    fields(a, a->nf + 1, n, SIZE_MAX);
    return (int)a->nf - 1;
}
void mxRemoveField(mxArray *a, int k) {
    char **n;
    size_t i, j;
    if (a->cls != mxSTRUCT_CLASS || k < 0 || (size_t)k >= a->nf) return;
    n = (char **)mxCalloc(a->nf + 1, sizeof(char *));
    for (i = j = 0; i < a->nf; i++) if (i != (size_t)k) n[j++] = a->names[i];
    mxFree(a->names[k]);
    fields(a, a->nf - 1, n, (size_t)k);
}
mxArray *mxGetProperty(const mxArray *a, mwIndex i, const char *name) {
    mxArray *in[2], *out[1];
    (void)i;
    in[0] = (mxArray *)a; in[1] = mxCreateString(name);
    return now->h->call(now->h->it, 1, out, 2, in, "#property") ? NULL : out[0];
}
double mxGetInf(void) { return HUGE_VAL; }
double mxGetNaN(void) { return NAN; }
double mxGetEps(void) { return DBL_EPSILON; }
bool mxIsInf(double x) { return isinf(x) != 0; }
bool mxIsNaN(double x) { return isnan(x) != 0; }
bool mxIsFinite(double x) { return isfinite(x) != 0; }

/* ---- talking to RustLab ---- */

static void format(char *s, size_t n, const char *f, va_list a) { vsnprintf(s, n, f, a); }
int mexPrintf(const char *f, ...) {
    va_list a;
    int n;
    char *s;
    va_start(a, f); n = vsnprintf(NULL, 0, f, a); va_end(a);
    if (n <= 0) return n;
    s = (char *)mxMalloc((size_t)n + 1);
    va_start(a, f); vsnprintf(s, (size_t)n + 1, f, a); va_end(a);
    now->h->print(now->h->it, s, (size_t)n);
    mxFree(s);
    return n;
}
static void fail(void) {
    if (!now) abort();
    longjmp(now->out, 1);
}
void mexErrMsgTxt(const char *s) {
    if (now) { now->id[0] = 0; snprintf(now->msg, sizeof now->msg, "%s", s); }
    fail();
}
void mexErrMsgIdAndTxt(const char *id, const char *f, ...) {
    va_list a;
    if (now) {
        /* A text with spaces is a message without an identifier. */
        snprintf(now->id, sizeof now->id, "%s", id);
        va_start(a, f); format(now->msg, sizeof now->msg, f, a); va_end(a);
    }
    fail();
}
void mexWarnMsgTxt(const char *s) { now->h->warn(now->h->it, "", s); }
void mexWarnMsgIdAndTxt(const char *id, const char *f, ...) {
    va_list a;
    char *s = (char *)mxMalloc(4096);
    va_start(a, f); format(s, 4096, f, a); va_end(a);
    now->h->warn(now->h->it, id, s);
    mxFree(s);
}
/* The error stays with RustLab, which goes on with it after the jump. */
static void pass_on(void) { longjmp(now->out, 2); }
int mexCallMATLAB(int nl, mxArray **pl, int nr, mxArray **pr, const char *name) {
    int r = now->h->call(now->h->it, nl, pl, nr, pr, name);
    if (r && !now->trap) pass_on();
    return r;
}
mxArray *mexCallMATLABWithTrap(int nl, mxArray **pl, int nr, mxArray **pr, const char *name) {
    return now->h->call(now->h->it, nl, pl, nr, pr, name) ? now->h->problem(now->h->it) : NULL;
}
int mexEvalString(const char *s) { return now->h->eval(now->h->it, s); }
mxArray *mexEvalStringWithTrap(const char *s) { return now->h->eval(now->h->it, s) ? now->h->problem(now->h->it) : NULL; }
void mexSetTrapFlag(int on) { now->trap = on; }
mxArray *mexGetVariable(const char *space, const char *name) {
    mxArray *a = NULL;
    return now->h->get(now->h->it, space, name, &a) ? NULL : a;
}
const mxArray *mexGetVariablePtr(const char *space, const char *name) { return mexGetVariable(space, name); }
int mexPutVariable(const char *space, const char *name, const mxArray *v) { return now->h->put(now->h->it, space, name, v); }
const char *mexFunctionName(void) { return fname; }
void mexLock(void) { locks++; }
void mexUnlock(void) { if (locks) locks--; }
bool mexIsLocked(void) { return locks > 0; }
int mexAtExit(void (*f)(void)) { leave = f; return 0; }
bool utIsInterruptPending(void) { return now->h->stopped(now->h->it) != 0; }

/* ---- called by RustLab ---- */

RL_EXPORT int rl_version(void) { return 1; }
RL_EXPORT int rl_interleaved(void) { return MX_HAS_INTERLEAVED_COMPLEX; }
RL_EXPORT size_t rl_size(void) { return sizeof(mxArray); }
RL_EXPORT int rl_locked(void) { return locks; }
/* Start a call: everything allocated from here on belongs to it. */
RL_EXPORT void *rl_begin(Host *h, const char *name) {
    Call *c = (Call *)calloc(1, sizeof *c);
    if (!c) return NULL;
    c->up = now; c->h = h;
    now = c;
    snprintf(fname, sizeof fname, "%s", name);
    return c;
}
RL_EXPORT int rl_run(int nl, mxArray **pl, int nr, const mxArray **pr) {
    int r = setjmp(now->out);
    if (!r) mexFunction(nl, pl, nr, pr);
    return r;
}
/* For simulink.c: run part of an S-function between rl_begin and rl_end. */
int rl_try(void (*f)(void *, int), void *p, int k) {
    int r = setjmp(now->out);
    if (!r) f(p, k);
    return r;
}
RL_EXPORT const char *rl_error(int k) { return k ? now->msg : now->id; }
RL_EXPORT void rl_end(void) {
    Call *c = now;
    Block *b, *n;
    for (b = c->mem; b; b = n) { n = b->next; free(b); }
    now = c->up;
    free(c);
}
RL_EXPORT void rl_leave(void) {
    Block *b, *n;
    if (leave) { void (*f)(void) = leave; leave = NULL; f(); }
    for (b = kept; b; b = n) { n = b->next; free(b); }
    kept = NULL;
}
RL_EXPORT mxArray *rl_array(size_t nd, const size_t *d, int k, int complex_) { return mxCreateNumericArray(nd, d, (mxClassID)k, complex_ ? mxCOMPLEX : mxREAL); }
RL_EXPORT mxArray *rl_sparse(size_t m, size_t n, size_t nz, int logical, int complex_) { return sparse(m, n, nz, logical ? mxLOGICAL_CLASS : mxDOUBLE_CLASS, complex_ ? mxCOMPLEX : mxREAL); }
RL_EXPORT mxArray *rl_struct(size_t nd, const size_t *d, int nf, const char **f) { return mxCreateStructArray(nd, d, nf, f); }
RL_EXPORT mxArray *rl_other(int k, size_t id, const char *name) {
    mwSize d[2] = {1, 1};
    mxArray *a = blank(2, d, k);
    a->id = id; a->cname = copy(name);
    return a;
}
