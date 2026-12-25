/* Talks to the program in the ways named by its first argument. */
#include "mex.h"
static double *memory;
static int calls;
static void done(void) { if (memory) { mxFree(memory); memory = NULL; } }
void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]) {
    char what[32];
    if (nrhs < 1 || mxGetString(prhs[0], what, sizeof what)) mexErrMsgTxt("Say what to do.");
    if (!strcmp(what, "call")) {
        /* mx_call('call', name or handle, arguments...) */
        if (mxIsChar(prhs[1])) { char *f = mxArrayToString(prhs[1]); mexCallMATLAB(nlhs, plhs, nrhs - 2, (mxArray **)prhs + 2, f); mxFree(f); }
        else mexCallMATLAB(nlhs, plhs, nrhs - 1, (mxArray **)prhs + 1, "feval");
    } else if (!strcmp(what, "trap")) {
        mxArray *e = mexEvalStringWithTrap("error('my:id', 'Went wrong')");
        plhs[0] = e ? mxDuplicateArray(mxGetField(e, 0, "message")) : mxCreateString("fine");
    } else if (!strcmp(what, "print")) {
        printf("%d items, %s\n", 3, "printed");
        mexWarnMsgIdAndTxt("mx:warn", "Careful %g", 1.5);
    } else if (!strcmp(what, "variables")) {
        mxArray *v = mexGetVariable("caller", "input_");
        if (!v) mexErrMsgTxt("no variable");
        mxGetPr(v)[0] += 1;
        mexPutVariable("caller", "output_", v);
        mexEvalString("evaluated_ = input_ * 100;");
    } else if (!strcmp(what, "count")) {
        if (!memory) { memory = (double *)mxCalloc(10, sizeof(double)); mexMakeMemoryPersistent(memory); mexAtExit(done); }
        memory[0]++;
        plhs[0] = mxCreateDoubleScalar(memory[0]);
        calls++;
    } else if (!strcmp(what, "string")) {
        char *s = mxArrayToString(prhs[1]);
        plhs[0] = mxCreateString(s);
        const char *l[] = {"ab", "cde"};
        plhs[1] = mxCreateCharMatrixFromStrings(2, l);
    } else if (!strcmp(what, "types")) {
        mxArray *a = mxCreateNumericMatrix(1, 3, mxINT32_CLASS, mxREAL);
        int k;
        for (k = 0; k < 3; k++) ((int32_T *)mxGetData(a))[k] = -k;
        plhs[0] = a;
        plhs[1] = mxCreateLogicalScalar(mxIsLogicalScalarTrue(prhs[1]));
        plhs[2] = mxCreateNumericMatrix(1, 1, mxUINT8_CLASS, mxREAL);
        *mxGetUint8s(plhs[2]) = 200;
        plhs[3] = mxCreateNumericMatrix(1, 1, mxSINGLE_CLASS, mxREAL);
        *mxGetSingles(plhs[3]) = 0.1f;
    } else mexErrMsgIdAndTxt("mx_call:unknown", "Unknown request '%s'.", what);
}
