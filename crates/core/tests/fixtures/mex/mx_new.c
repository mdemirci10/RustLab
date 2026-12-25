/* z = mx_new(z): conjugate, with the interleaved complex functions. */
#include "mex.h"
void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]) {
    size_t k, n = mxGetNumberOfElements(prhs[0]);
    plhs[0] = mxDuplicateArray(prhs[0]);
    mxComplexDouble *z = mxGetComplexDoubles(plhs[0]);
    if (!z) mexErrMsgTxt("Not complex.");
    for (k = 0; k < n; k++) z[k].imag = -z[k].imag;
}
