/* s = mx_sparse(s, k): every stored element times k. */
#include "mex.h"
void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]) {
    if (!mxIsSparse(prhs[0])) mexErrMsgTxt("Not sparse.");
    plhs[0] = mxDuplicateArray(prhs[0]);
    mwIndex n = mxGetJc(plhs[0])[mxGetN(plhs[0])], k;
    for (k = 0; k < n; k++) mxGetPr(plhs[0])[k] *= mxGetScalar(prhs[1]);
}
