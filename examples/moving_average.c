/* y = moving_average(x, n): the mean of every value and the n - 1 before it.
   A function written in C; mex_function.m compiles and calls it. */
#include "mex.h"

void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[])
{
    size_t k, count, n;
    double sum = 0, *y;
    const double *x;

    if (nrhs != 2)
        mexErrMsgIdAndTxt("moving_average:inputs", "Two inputs are required.");
    if (!mxIsDouble(prhs[0]) || mxIsComplex(prhs[0]) || mxGetScalar(prhs[1]) < 1)
        mexErrMsgIdAndTxt("moving_average:inputs", "Give real values and a positive length.");

    count = mxGetNumberOfElements(prhs[0]);
    n = (size_t)mxGetScalar(prhs[1]);
    x = mxGetPr(prhs[0]);
    plhs[0] = mxCreateDoubleMatrix(mxGetM(prhs[0]), mxGetN(prhs[0]), mxREAL);
    y = mxGetPr(plhs[0]);
    for (k = 0; k < count; k++) {
        sum += x[k];
        if (k >= n)
            sum -= x[k - n];
        y[k] = sum / (double)(k + 1 < n ? k + 1 : n);
    }
}
