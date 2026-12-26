// The C++ interface of MEX files; part of RustLab.
#ifndef RL_MEX_HPP
#define RL_MEX_HPP
#include "MatlabDataArray.hpp"
namespace matlab {
namespace mex {
/// Inputs or outputs of a function.
class ArgumentList {
    std::vector<data::Array> *v;
    size_t n;

public:
    using iterator = std::vector<data::Array>::iterator;
    ArgumentList(std::vector<data::Array> *a, size_t k) : v(a), n(k) {}
    // The first output may be set even when nobody asked for it.
    data::Array &operator[](size_t i) { if (i >= v->size()) throw data::InvalidArrayIndexException("There is no such argument."); return (*v)[i]; }
    const data::Array &operator[](size_t i) const { if (i >= v->size()) throw data::InvalidArrayIndexException("There is no such argument."); return (*v)[i]; }
    iterator begin() const { return v->begin(); }
    iterator end() const { return v->begin() + std::ptrdiff_t(n); }
    size_t size() const { return n; }
    bool empty() const { return n == 0; }
};
class Function {
    std::shared_ptr<engine::MATLABEngine> e = std::make_shared<engine::MATLABEngine>();

public:
    virtual ~Function() {}
    virtual void operator()(ArgumentList outputs, ArgumentList inputs) { (void)outputs; (void)inputs; }
    std::shared_ptr<engine::MATLABEngine> getEngine() { return e; }
    void mexLock() { ::mexLock(); }
    void mexUnlock() { ::mexUnlock(); }
    engine::String getFunctionName() const { return data::widen(mexFunctionName()); }
};
} // namespace mex
} // namespace matlab
#endif
