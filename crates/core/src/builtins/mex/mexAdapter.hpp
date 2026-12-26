// Connects the class MexFunction of a file with the program; part of RustLab. Include it in one file only.
#ifndef RL_MEX_ADAPTER_HPP
#define RL_MEX_ADAPTER_HPP
#include "mex.hpp"
class MexFunction;
template <class F> struct RlAdapter {
    static F *&object() { static F *f = nullptr; return f; }
    static void gone() { delete object(); object() = nullptr; }
    /// Returns false after an error, whose words are then in the buffers.
    static bool run(int nlhs, mxArray **plhs, int nrhs, const mxArray **prhs, char (&id)[256], char (&text)[4096]) {
        auto keep = [&](const std::string &i, const std::string &s) {
            std::strncpy(id, i.c_str(), sizeof id - 1);
            std::strncpy(text, s.c_str(), sizeof text - 1);
            return false;
        };
        try {
            // One object lives as long as the function is loaded.
            if (!object()) { object() = new F(); mexAtExit(gone); }
            std::vector<matlab::data::Array> in, out(size_t(nlhs > 1 ? nlhs : 1));
            for (int i = 0; i < nrhs; i++) in.push_back(matlab::data::wrap(prhs[i]));
            for (auto &a : out) a = matlab::data::Array(std::shared_ptr<matlab::data::Rep>());
            (*object())(matlab::mex::ArgumentList(&out, size_t(nlhs)), matlab::mex::ArgumentList(&in, size_t(nrhs)));
            for (size_t i = 0; i < out.size(); i++) if (out[i].set()) plhs[i] = matlab::data::unwrap(out[i]);
            return true;
        } catch (const matlab::engine::MATLABException &e) {
            return keep(e.getMessageID(), e.what());
        } catch (const std::exception &e) {
            return keep("MATLAB:mex:CppMexException", e.what());
        } catch (...) {
            return keep("MATLAB:mex:CppMexException", "The function threw an unknown exception.");
        }
    }
};
extern "C" void mexFunction(int nlhs, mxArray *plhs[], int nrhs, const mxArray *prhs[]) {
    // The error is raised here, when all objects of C++ are gone.
    static char id[256], text[4096];
    std::memset(id, 0, sizeof id);
    std::memset(text, 0, sizeof text);
    if (!RlAdapter<MexFunction>::run(nlhs, plhs, nrhs, prhs, id, text)) mexErrMsgIdAndTxt(id, "%s", text);
}
#endif
