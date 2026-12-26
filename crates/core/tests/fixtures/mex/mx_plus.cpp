// Tries the C++ interface: numbers, text, cells, structures, sparse matrices, calls back, and errors.
#include "mex.hpp"
#include "mexAdapter.hpp"
using namespace matlab::data;
using matlab::mex::ArgumentList;

class MexFunction : public matlab::mex::Function {
    std::shared_ptr<matlab::engine::MATLABEngine> engine = getEngine();
    ArrayFactory factory;
    int calls = 0;

    void fail(const std::string &text) {
        engine->feval(u"error", 0, std::vector<Array>({factory.createScalar("RustLab:test"), factory.createScalar("%s"), factory.createScalar(text)}));
    }

public:
    void operator()(ArgumentList outputs, ArgumentList inputs) {
        calls++;
        if (inputs.size() < 1 || (inputs[0].getType() != ArrayType::CHAR && inputs[0].getType() != ArrayType::MATLAB_STRING)) fail("A name is needed.");
        const Array first = inputs[0];
        std::string what = first.getType() == ArrayType::CHAR ? CharArray(first).toAscii() : std::string(StringArray(first)[0]);
        if (what == "scale") {
            const double k = inputs[1][0];
            TypedArray<double> a = std::move(inputs[2]);
            for (auto &x : a) x *= k;
            a[1][0] += 100;
            outputs[0] = std::move(a);
        } else if (what == "sum") {
            const TypedArray<double> a = inputs[1];
            ArrayDimensions d = a.getDimensions();
            TypedArray<double> r = factory.createArray<double>({1, d[1]});
            for (size_t j = 0; j < d[1]; j++)
                for (size_t i = 0; i < d[0]; i++) r[0][j] += a[i][j];
            outputs[0] = r;
        } else if (what == "complex") {
            TypedArray<std::complex<double>> a = inputs[1];
            for (auto &z : a) z = std::conj(z) * std::complex<double>(0, 1);
            outputs[0] = a;
        } else if (what == "text") {
            StringArray s = inputs[1];
            CellArray c = factory.createCellArray({1, s.getNumberOfElements()});
            size_t k = 0;
            for (const MATLABString &x : s) c[0][k++] = factory.createCharArray(x ? *x + u"!" : String(u"none"));
            s[0] = MATLABString(u"changed \u011f");
            outputs[0] = c;
            if (outputs.size() > 1) outputs[1] = s;
        } else if (what == "struct") {
            StructArray in = inputs[1];
            auto names = in.getFieldNames();
            StructArray s = factory.createStructArray({1, in.getNumberOfElements()}, {"name", "value", "count"});
            size_t k = 0;
            for (const Struct &e : in) {
                TypedArray<double> v = e["value"];
                s[k]["name"] = e["name"];
                s[k]["value"] = factory.createScalar(v[0] * 2);
                s[k]["count"] = factory.createScalar<int32_t>(int32_t(names.size()));
                k++;
            }
            outputs[0] = s;
        } else if (what == "sparse") {
            SparseArray<double> s = inputs[1];
            size_t n = s.getNumberOfNonZeroElements();
            auto v = factory.createBuffer<double>(n);
            auto r = factory.createBuffer<size_t>(n), c = factory.createBuffer<size_t>(n);
            size_t k = 0;
            for (const double *p = s.begin(); p != s.end(); ++p, ++k) {
                v[k] = *p * 10;
                r[k] = s.getIndex(p).second;
                c[k] = s.getIndex(p).first;
            }
            ArrayDimensions d = s.getDimensions();
            outputs[0] = factory.createSparseArray<double>({d[1], d[0]}, n, std::move(v), std::move(r), std::move(c));
        } else if (what == "call") {
            std::vector<Array> r = engine->feval(u"max", 2, std::vector<Array>{inputs[1]});
            engine->setVariable(u"from_mex", factory.createArray<int16_t>({1, 3}, {1, 2, 3}));
            outputs[0] = r[0];
            if (outputs.size() > 1) outputs[1] = r[1];
            if (outputs.size() > 2) outputs[2] = factory.createScalar(engine->feval<double>(u"hypot", 3.0, 4.0));
            if (outputs.size() > 3) outputs[3] = engine->getVariable(u"from_mex");
        } else if (what == "catch") {
            try {
                engine->feval(u"error", 0, std::vector<Array>({factory.createScalar("a:b"), factory.createScalar("inside")}));
            } catch (const matlab::engine::MATLABException &e) {
                outputs[0] = factory.createCharArray(e.getMessageID() + "|" + e.what());
            }
        } else if (what == "share") {
            // A copy keeps its values when the other one changes.
            TypedArray<double> a = inputs[1], b = a;
            b[0] = -1.0;
            outputs[0] = factory.createCellArray({1, 4}, a, b, 5.0, "word");
        } else if (what == "same") {
            outputs[0] = inputs[1];
        } else if (what == "wrong") {
            TypedArray<float> a = inputs[1];
        } else if (what == "index") {
            TypedArray<double> a = inputs[1];
            outputs[0] = factory.createScalar(double(a[0][99]));
        } else if (what == "calls") {
            outputs[0] = factory.createScalar(double(calls));
        } else {
            fail("Unknown name " + what);
        }
    }
};
