/* y = mx_scale(k, x): the usual first example, for real and complex arrays. */
#include "mex.h"
void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]) {
    if (nrhs != 2) mexErrMsgIdAndTxt("mx_scale:nrhs", "Two inputs required, not %d.", nrhs);
    if (!mxIsDouble(prhs[0]) || mxGetNumberOfElements(prhs[0]) != 1) mexErrMsgTxt("The first input must be a scalar.");
    double k = mxGetScalar(prhs[0]);
    size_t n = mxGetNumberOfElements(prhs[1]), i;
    plhs[0] = mxCreateNumericArray(mxGetNumberOfDimensions(prhs[1]), mxGetDimensions(prhs[1]), mxDOUBLE_CLASS, mxIsComplex(prhs[1]) ? mxCOMPLEX : mxREAL);
    for (i = 0; i < n; i++) {
        mxGetPr(plhs[0])[i] = k * mxGetPr(prhs[1])[i];
        if (mxIsComplex(prhs[1])) mxGetPi(plhs[0])[i] = k * mxGetPi(prhs[1])[i];
    }
}
