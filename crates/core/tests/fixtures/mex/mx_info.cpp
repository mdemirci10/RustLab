// s = mx_info(x): a struct that describes any value, written in C++.
#include <string>
#include <vector>
#include "mex.h"
static mxArray *describe(const mxArray *a) {
    const char *f[] = {"class", "size", "kids"};
    mxArray *s = mxCreateStructMatrix(1, 1, 2, f);
    mxSetField(s, 0, "class", mxCreateString(mxGetClassName(a)));
    mxArray *d = mxCreateDoubleMatrix(1, mxGetNumberOfDimensions(a), mxREAL);
    for (mwSize k = 0; k < mxGetNumberOfDimensions(a); k++) mxGetPr(d)[k] = (double)mxGetDimensions(a)[k];
    mxSetField(s, 0, "size", d);
    if (mxIsCell(a) || mxIsStruct(a)) {
        size_t n = mxGetNumberOfElements(a) * (mxIsStruct(a) ? mxGetNumberOfFields(a) : 1);
        mxArray *c = mxCreateCellMatrix(1, n);
        for (size_t k = 0; k < n; k++) {
            const mxArray *x = mxIsCell(a) ? mxGetCell(a, k) : mxGetFieldByNumber(a, k / mxGetNumberOfFields(a), (int)(k % mxGetNumberOfFields(a)));
            mxSetCell(c, k, x ? describe(x) : mxCreateString("none"));
        }
        mxAddField(s, "kids");
        mxSetField(s, 0, "kids", c);
    }
    return s;
}
void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]) {
    std::vector<std::string> names;
    for (int k = 0; k < nrhs; k++) names.push_back(mxGetClassName(prhs[k]));
    plhs[0] = nrhs ? describe(prhs[0]) : mxCreateDoubleMatrix(0, 0, mxREAL);
}
