// Arrays for MEX files in C++; part of RustLab. Data are copied when a function starts and ends.
#ifndef RL_DATA_HPP
#define RL_DATA_HPP
#ifndef MX_HAS_INTERLEAVED_COMPLEX
#define MX_HAS_INTERLEAVED_COMPLEX 1
#endif
#include <algorithm>
#include <complex>
#include <cstdint>
#include <cstring>
#include <exception>
#include <functional>
#include <future>
#include <initializer_list>
#include <iterator>
#include <memory>
#include <sstream>
#include <streambuf>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>
#include "mex.h"
#undef printf

namespace matlab {
class Exception : public std::exception {
    std::string text;

public:
    explicit Exception(const std::string &s = "") : text(s) {}
    const char *what() const noexcept override { return text.c_str(); }
};
namespace data {
#define RL_EXCEPTION(name, base, words) \
    class name : public base { public: explicit name(const std::string &s = words) : base(s) {} };
RL_EXCEPTION(InvalidArrayTypeException, Exception, "The array has another type.")
RL_EXCEPTION(TypeMismatchException, Exception, "The element has another type.")
RL_EXCEPTION(InvalidArrayIndexException, Exception, "The index is outside the array.")
RL_EXCEPTION(NumberOfElementsExceedsMaximumException, Exception, "The array is too large.")
RL_EXCEPTION(InvalidNumberOfElementsProvidedException, Exception, "The number of elements does not match the dimensions.")
RL_EXCEPTION(InvalidFieldNameException, Exception, "The structure has no such field.")
RL_EXCEPTION(NonAsciiCharInInputDataException, Exception, "The text has characters outside ASCII.")
RL_EXCEPTION(NotEnoughIndicesProvidedException, Exception, "More indices are needed.")
RL_EXCEPTION(InvalidDimensionsInSparseArrayException, Exception, "A sparse array has two dimensions.")
#undef RL_EXCEPTION

enum class ArrayType {
    LOGICAL, CHAR, MATLAB_STRING, DOUBLE, SINGLE, INT8, UINT8, INT16, UINT16, INT32, UINT32, INT64, UINT64,
    COMPLEX_DOUBLE, COMPLEX_SINGLE, COMPLEX_INT8, COMPLEX_UINT8, COMPLEX_INT16, COMPLEX_UINT16, COMPLEX_INT32, COMPLEX_UINT32, COMPLEX_INT64, COMPLEX_UINT64,
    CELL, STRUCT, OBJECT, VALUE_OBJECT, HANDLE_OBJECT_REF, ENUM, SPARSE_LOGICAL, SPARSE_DOUBLE, SPARSE_COMPLEX_DOUBLE, UNKNOWN
};
enum class MemoryLayout { COLUMN_MAJOR, ROW_MAJOR };
enum class InputLayout { COLUMN_MAJOR, ROW_MAJOR };
using ArrayDimensions = std::vector<size_t>;
using String = std::u16string;

inline std::string narrow(const String &s) {
    std::string o;
    for (size_t i = 0; i < s.size(); i++) {
        uint32_t c = s[i];
        if (c >= 0xD800 && c < 0xDC00 && i + 1 < s.size()) c = 0x10000 + ((c - 0xD800) << 10) + (uint32_t(s[++i]) - 0xDC00);
        if (c < 0x80) o += char(c);
        else if (c < 0x800) { o += char(0xC0 | c >> 6); o += char(0x80 | (c & 63)); }
        else if (c < 0x10000) { o += char(0xE0 | c >> 12); o += char(0x80 | (c >> 6 & 63)); o += char(0x80 | (c & 63)); }
        else { o += char(0xF0 | c >> 18); o += char(0x80 | (c >> 12 & 63)); o += char(0x80 | (c >> 6 & 63)); o += char(0x80 | (c & 63)); }
    }
    return o;
}
inline String widen(const std::string &s) {
    String o;
    for (size_t i = 0; i < s.size();) {
        unsigned char c = (unsigned char)s[i++];
        int more = c < 0xC0 ? 0 : c < 0xE0 ? 1 : c < 0xF0 ? 2 : 3;
        uint32_t x = more == 0 ? c : c & (0x3F >> more);
        for (; more > 0 && i < s.size(); more--) x = x << 6 | (uint32_t(s[i++]) & 63);
        if (x < 0x10000) o += char16_t(x);
        else { x -= 0x10000; o += char16_t(0xD800 + (x >> 10)); o += char16_t(0xDC00 + (x & 1023)); }
    }
    return o;
}
/// An element of a string array, which may be missing.
class MATLABString {
    String s;
    bool there;

public:
    MATLABString() : there(false) {}
    MATLABString(const String &x) : s(x), there(true) {}
    MATLABString(const char16_t *x) : s(x), there(true) {}
    MATLABString(const std::string &x) : s(widen(x)), there(true) {}
    MATLABString(const char *x) : s(widen(x)), there(true) {}
    bool has_value() const { return there; }
    explicit operator bool() const { return there; }
    const String &value() const { if (!there) throw Exception("The string is missing."); return s; }
    const String &operator*() const { return value(); }
    const String *operator->() const { return &value(); }
    operator String() const { return value(); }
    operator std::string() const { return narrow(value()); }
    bool operator==(const MATLABString &o) const { return there == o.there && s == o.s; }
    bool operator!=(const MATLABString &o) const { return !(*this == o); }
};
using MATLABFieldIdentifierBase = std::string;
class MATLABFieldIdentifier {
    std::string s;

public:
    MATLABFieldIdentifier() {}
    MATLABFieldIdentifier(std::string x) : s(std::move(x)) {}
    operator std::string() const { return s; }
    bool operator==(const MATLABFieldIdentifier &o) const { return s == o.s; }
};

template <class T> using buffer_deleter_t = void (*)(void *);
template <class T> using buffer_ptr_t = std::unique_ptr<T[], void (*)(void *)>;

class Array;
class Struct;
template <class T> struct TypeOf { static const ArrayType value = ArrayType::UNKNOWN; };
#define RL_TYPE(T, N, C, X) template <> struct TypeOf<T> { static const ArrayType value = ArrayType::N; static const mxClassID id = C; static const mxComplexity part = X; };
RL_TYPE(bool, LOGICAL, mxLOGICAL_CLASS, mxREAL)
RL_TYPE(char16_t, CHAR, mxCHAR_CLASS, mxREAL)
RL_TYPE(double, DOUBLE, mxDOUBLE_CLASS, mxREAL)
RL_TYPE(float, SINGLE, mxSINGLE_CLASS, mxREAL)
RL_TYPE(int8_t, INT8, mxINT8_CLASS, mxREAL)
RL_TYPE(uint8_t, UINT8, mxUINT8_CLASS, mxREAL)
RL_TYPE(int16_t, INT16, mxINT16_CLASS, mxREAL)
RL_TYPE(uint16_t, UINT16, mxUINT16_CLASS, mxREAL)
RL_TYPE(int32_t, INT32, mxINT32_CLASS, mxREAL)
RL_TYPE(uint32_t, UINT32, mxUINT32_CLASS, mxREAL)
RL_TYPE(int64_t, INT64, mxINT64_CLASS, mxREAL)
RL_TYPE(uint64_t, UINT64, mxUINT64_CLASS, mxREAL)
RL_TYPE(std::complex<double>, COMPLEX_DOUBLE, mxDOUBLE_CLASS, mxCOMPLEX)
RL_TYPE(std::complex<float>, COMPLEX_SINGLE, mxSINGLE_CLASS, mxCOMPLEX)
#undef RL_TYPE
template <> struct TypeOf<MATLABString> { static const ArrayType value = ArrayType::MATLAB_STRING; };
template <> struct TypeOf<Array> { static const ArrayType value = ArrayType::CELL; };
template <> struct TypeOf<Struct> { static const ArrayType value = ArrayType::STRUCT; };
template <class T> using GetArrayType = TypeOf<T>;

inline size_t count(const ArrayDimensions &d) {
    size_t n = 1;
    for (size_t x : d) {
        if (x && n > SIZE_MAX / 16 / x) throw NumberOfElementsExceedsMaximumException();
        n *= x;
    }
    return d.empty() ? 0 : n;
}
/// What an array holds. Only the parts that its type needs are used.
struct Rep {
    ArrayType type = ArrayType::DOUBLE;
    ArrayDimensions dims{0, 0};
    void *data = nullptr;
    void (*free)(void *) = nullptr;
    /// Bytes of one element.
    size_t size = sizeof(double);
    /// Number of elements in `data`, for sparse arrays those that are not zero.
    size_t len = 0;
    std::vector<Array> cells;
    std::vector<MATLABString> strings;
    std::vector<std::string> fields;
    std::vector<size_t> rows, cols;
    /// Function handles and objects stay as they are.
    std::shared_ptr<mxArray> other;
    Rep() {}
    Rep(const Rep &o);
    Rep &operator=(const Rep &) = delete;
    ~Rep() { if (data && free) free(data); }
    void room(size_t n, size_t each) {
        len = n;
        size = each;
        data = ::operator new(n * each + 1);
        free = [](void *p) { ::operator delete(p); };
        std::memset(data, 0, n * each);
    }
};

template <class T> class TypedArray;
class Element;
/// Any array. Copies share their data until one of them is changed.
class Array {
protected:
    std::shared_ptr<Rep> rep;

public:
    Array() : rep(std::make_shared<Rep>()) {}
    explicit Array(std::shared_ptr<Rep> r) : rep(std::move(r)) {}
    virtual ~Array() {}
    Array(const Array &) = default;
    Array &operator=(const Array &) = default;
    // What is left behind is an empty array, so that it can still be used.
    Array(Array &&o) : rep(std::move(o.rep)) { o.rep = std::make_shared<Rep>(); }
    Array &operator=(Array &&o) { if (this != &o) { rep = std::move(o.rep); o.rep = std::make_shared<Rep>(); } return *this; }
    /// Outputs that nobody set have no contents.
    bool set() const { return bool(rep); }
    ArrayType getType() const { return rep->type; }
    ArrayDimensions getDimensions() const { return rep->dims; }
    size_t getNumberOfElements() const { return count(rep->dims); }
    bool isEmpty() const { return getNumberOfElements() == 0; }
    MemoryLayout getMemoryLayout() const { return MemoryLayout::COLUMN_MAJOR; }
    const Rep &get() const { return *rep; }
    Rep &own() {
        if (rep.use_count() > 1) rep = std::make_shared<Rep>(*rep);
        return *rep;
    }
    Element operator[](size_t i) const;
};
inline Rep::Rep(const Rep &o) : type(o.type), dims(o.dims), cells(o.cells), strings(o.strings), fields(o.fields), rows(o.rows), cols(o.cols), other(o.other) {
    if (o.data) {
        room(o.len, o.size);
        std::memcpy(data, o.data, o.len * o.size);
    }
}
/// Finds the position that a chain of indices such as [2][0] leads to.
struct Path {
    size_t at, step, dim;
    static Path first(const Rep &r, size_t i) { return Path{0, 1, 0}.next(r, i); }
    Path next(const Rep &r, size_t i) const {
        if (dim >= r.dims.size() && i > 0) throw InvalidArrayIndexException();
        // A single index counts through the whole array.
        if (dim > 0 && dim < r.dims.size() && i >= r.dims[dim]) throw InvalidArrayIndexException();
        return Path{at + i * step, step * (dim < r.dims.size() ? r.dims[dim] : 1), dim + 1};
    }
    size_t end(const Rep &r) const {
        if (at >= count(r.dims)) throw InvalidArrayIndexException();
        return at;
    }
};
/// Where elements of each type are.
template <class T> struct Place {
    static T *from(const Rep &r) { return static_cast<T *>(r.data); }
};
template <> struct Place<Array> {
    static Array *from(const Rep &r) { return const_cast<Array *>(r.cells.data()); }
};
template <> struct Place<MATLABString> {
    static MATLABString *from(const Rep &r) { return const_cast<MATLABString *>(r.strings.data()); }
};
/// An element of an array whose type is only known when the program runs.
class Element {
    Array a;
    Path p;

public:
    Element(const Array &x, Path q) : a(x), p(q) {}
    Element operator[](size_t i) const { return Element(a, p.next(a.get(), i)); }
    template <class T, class = typename std::enable_if<TypeOf<T>::value != ArrayType::UNKNOWN && !std::is_same<T, Struct>::value>::type> operator T() const { return as<T>(); }
    operator std::string() const { return narrow(as<MATLABString>().value()); }
    template <class T> T as() const {
        if (a.getType() != TypeOf<T>::value) throw TypeMismatchException();
        return Place<T>::from(a.get())[p.end(a.get())];
    }
};
inline Element Array::operator[](size_t i) const { return Element(*this, Path::first(*rep, i)); }

/// An element that can be read and changed.
template <class T> class ArrayElementRef {
    TypedArray<T> *a;
    Path p;

public:
    ArrayElementRef(TypedArray<T> *x, Path q) : a(x), p(q) {}
    ArrayElementRef(const ArrayElementRef &) = default;
    ArrayElementRef operator[](size_t i) const;
    T &ref() const;
    operator T &() const { return ref(); }
    template <class U = T, class = typename std::enable_if<std::is_same<U, MATLABString>::value>::type> operator std::string() const { return ref(); }
    template <class U = T, class = typename std::enable_if<std::is_same<U, MATLABString>::value>::type> operator String() const { return ref(); }
    template <class U, class = typename std::enable_if<std::is_same<T, Array>::value && !std::is_same<U, Array>::value>::type> operator TypedArray<U>() const { return TypedArray<U>(ref()); }
    const ArrayElementRef &operator=(const T &v) const { T x = v; ref() = std::move(x); return *this; }
    const ArrayElementRef &operator=(const ArrayElementRef &o) const { T x = o.ref(); ref() = std::move(x); return *this; }
    template <class U> const ArrayElementRef &operator+=(const U &v) const { ref() += v; return *this; }
    template <class U> const ArrayElementRef &operator-=(const U &v) const { ref() -= v; return *this; }
    template <class U> const ArrayElementRef &operator*=(const U &v) const { ref() *= v; return *this; }
    template <class U> const ArrayElementRef &operator/=(const U &v) const { ref() /= v; return *this; }
    const ArrayElementRef &operator++() const { ++ref(); return *this; }
    const ArrayElementRef &operator--() const { --ref(); return *this; }
};
/// Array whose elements have a type known to the compiler.
template <class T> class TypedArray : public Array {
    static_assert(TypeOf<T>::value != ArrayType::UNKNOWN, "An array cannot have elements of this type.");

public:
    using value_type = T;
    using iterator = T *;
    using const_iterator = const T *;
    explicit TypedArray(std::shared_ptr<Rep> r) : Array(std::move(r)) { check(); }
    TypedArray(const Array &a) : Array(a) { check(); }
    TypedArray(Array &&a) : Array(std::move(a)) { check(); }
    TypedArray(const TypedArray &) = default;
    TypedArray(TypedArray &&) = default;
    TypedArray &operator=(const TypedArray &) = default;
    TypedArray &operator=(TypedArray &&) = default;
    TypedArray(const ArrayElementRef<Array> &e) : Array(e.ref()) { check(); }
    TypedArray(const Element &e) : Array(static_cast<Array>(e)) { check(); }
    void check() const { if (rep->type != TypeOf<T>::value) throw InvalidArrayTypeException(); }
    ArrayElementRef<T> operator[](size_t i) { return ArrayElementRef<T>(this, Path::first(*rep, i)); }
    ArrayElementRef<T> operator[](size_t i) const { return ArrayElementRef<T>(const_cast<TypedArray *>(this), Path::first(*rep, i)); }
    T *begin() { return Place<T>::from(own()); }
    T *end() { return begin() + getNumberOfElements(); }
    const T *begin() const { return Place<T>::from(*rep); }
    const T *end() const { return begin() + getNumberOfElements(); }
    const T *cbegin() const { return begin(); }
    const T *cend() const { return end(); }
    /// The data itself; the array is empty afterwards.
    buffer_ptr_t<T> release() {
        Rep &r = own();
        buffer_ptr_t<T> b(static_cast<T *>(r.data), r.free ? r.free : [](void *) {});
        r.data = nullptr;
        r.len = 0;
        r.dims = {0, 0};
        return b;
    }
};
template <class T> ArrayElementRef<T> ArrayElementRef<T>::operator[](size_t i) const { return ArrayElementRef(a, p.next(a->get(), i)); }
template <class T> T &ArrayElementRef<T>::ref() const { return Place<T>::from(a->own())[p.end(a->get())]; }

class CharArray : public TypedArray<char16_t> {
public:
    using TypedArray<char16_t>::TypedArray;
    CharArray(const Array &a) : TypedArray<char16_t>(a) {}
    CharArray(Array &&a) : TypedArray<char16_t>(std::move(a)) {}
    String toUTF16() const { return String(begin(), end()); }
    std::string toUTF8() const { return narrow(toUTF16()); }
    std::string toAscii() const {
        for (char16_t c : *this) if (c > 127) throw NonAsciiCharInInputDataException();
        return toUTF8();
    }
};
using StringArray = TypedArray<MATLABString>;
using CellArray = TypedArray<Array>;

/// One structure of a structure array.
class Struct {
    Array *a;
    size_t at;

public:
    Struct(Array *x, size_t i) : a(x), at(i) {}
    Struct operator[](size_t i) const {
        const ArrayDimensions &d = a->get().dims;
        size_t next = at + i * d[0];
        if (next >= count(d)) throw InvalidArrayIndexException();
        return Struct(a, next);
    }
    Array &operator[](const std::string &f) const {
        Rep &r = a->own();
        auto k = std::find(r.fields.begin(), r.fields.end(), f);
        if (k == r.fields.end()) throw InvalidFieldNameException("The structure has no field '" + f + "'.");
        return r.cells[at * r.fields.size() + size_t(k - r.fields.begin())];
    }
    Array &operator[](const char *f) const { return (*this)[std::string(f)]; }
    Array &operator[](const MATLABFieldIdentifier &f) const { return (*this)[std::string(f)]; }
};
template <> class TypedArray<Struct> : public Array {
public:
    explicit TypedArray(std::shared_ptr<Rep> r) : Array(std::move(r)) { check(); }
    TypedArray(const Array &a) : Array(a) { check(); }
    TypedArray(Array &&a) : Array(std::move(a)) { check(); }
    TypedArray(const ArrayElementRef<Array> &e) : Array(e.ref()) { check(); }
    TypedArray(const Element &e) : Array(static_cast<Array>(e)) { check(); }
    void check() const { if (rep->type != ArrayType::STRUCT) throw InvalidArrayTypeException(); }
    Struct operator[](size_t i) const {
        if (i >= getNumberOfElements()) throw InvalidArrayIndexException();
        return Struct(const_cast<TypedArray *>(this), i);
    }
    std::vector<MATLABFieldIdentifier> getFieldNames() const { return std::vector<MATLABFieldIdentifier>(rep->fields.begin(), rep->fields.end()); }
    size_t getNumberOfFields() const { return rep->fields.size(); }
    class iterator {
        Array *a;
        size_t i;

    public:
        iterator(Array *x, size_t k) : a(x), i(k) {}
        Struct operator*() const { return Struct(a, i); }
        iterator &operator++() { i++; return *this; }
        bool operator!=(const iterator &o) const { return i != o.i; }
        bool operator==(const iterator &o) const { return i == o.i; }
    };
    iterator begin() const { return iterator(const_cast<TypedArray *>(this), 0); }
    iterator end() const { return iterator(const_cast<TypedArray *>(this), getNumberOfElements()); }
};
using StructArray = TypedArray<Struct>;

template <class T> struct SparseType;
template <> struct SparseType<double> { static const ArrayType value = ArrayType::SPARSE_DOUBLE; };
template <> struct SparseType<bool> { static const ArrayType value = ArrayType::SPARSE_LOGICAL; };
template <> struct SparseType<std::complex<double>> { static const ArrayType value = ArrayType::SPARSE_COMPLEX_DOUBLE; };
using SparseIndex = std::pair<size_t, size_t>;
/// The elements that are not zero, column by column.
template <class T> class SparseArray : public Array {
public:
    explicit SparseArray(std::shared_ptr<Rep> r) : Array(std::move(r)) { check(); }
    SparseArray(const Array &a) : Array(a) { check(); }
    SparseArray(Array &&a) : Array(std::move(a)) { check(); }
    void check() const { if (rep->type != SparseType<T>::value) throw InvalidArrayTypeException(); }
    size_t getNumberOfNonZeroElements() const { return rep->len; }
    T *begin() { return static_cast<T *>(own().data); }
    T *end() { return begin() + rep->len; }
    const T *begin() const { return static_cast<const T *>(rep->data); }
    const T *end() const { return begin() + rep->len; }
    SparseIndex getIndex(const T *p) const {
        size_t k = size_t(p - static_cast<const T *>(rep->data));
        if (k >= rep->len) throw InvalidArrayIndexException();
        return SparseIndex(rep->rows[k], rep->cols[k]);
    }
};

class ArrayFactory {
    template <class T> static std::shared_ptr<Rep> blank(ArrayDimensions d) {
        auto r = std::make_shared<Rep>();
        if (d.empty()) d = {0, 0};
        if (d.size() == 1) d.push_back(1);
        size_t n = count(d);
        r->type = TypeOf<T>::value;
        r->dims = d;
        fill(*r, n, static_cast<T *>(nullptr));
        return r;
    }
    static void fill(Rep &r, size_t n, Array *) { r.cells.resize(n); }
    static void fill(Rep &r, size_t n, MATLABString *) { r.strings.assign(n, MATLABString(String())); }
    template <class T> static void fill(Rep &r, size_t n, T *) { r.room(n, sizeof(T)); }
    static Array item(const Array &a) { return a; }
    template <class T, class = typename std::enable_if<!std::is_base_of<Array, T>::value>::type> Array item(const T &v) { return createScalar(v); }
    template <class I, class T> TypedArray<T> copy(ArrayDimensions d, I from, I to) {
        TypedArray<T> a(blank<T>(std::move(d)));
        T *p = a.begin(), *e = a.end();
        for (; from != to; ++from) {
            if (p == e) throw InvalidNumberOfElementsProvidedException();
            *p++ = static_cast<T>(*from);
        }
        if (p != e) throw InvalidNumberOfElementsProvidedException();
        return a;
    }

public:
    template <class T> TypedArray<T> createArray(ArrayDimensions d) { return TypedArray<T>(blank<T>(std::move(d))); }
    template <class I, class T = typename std::remove_cv<typename std::remove_reference<decltype(*std::declval<I>())>::type>::type> TypedArray<T> createArray(ArrayDimensions d, I from, I to) { return copy<I, T>(std::move(d), from, to); }
    template <class T> TypedArray<T> createArray(ArrayDimensions d, const T *from, const T *to) { return copy<const T *, T>(std::move(d), from, to); }
    template <class T> TypedArray<T> createArray(ArrayDimensions d, std::initializer_list<T> v) { return copy<const T *, T>(std::move(d), v.begin(), v.end()); }
    template <class T> TypedArray<T> createScalar(const T &v) { return createArray<T>({1, 1}, {v}); }
    StringArray createScalar(const String &v) { return createArray<MATLABString>({1, 1}, {MATLABString(v)}); }
    StringArray createScalar(const std::string &v) { return createScalar(widen(v)); }
    StringArray createScalar(const char16_t *v) { return createScalar(String(v)); }
    StringArray createScalar(const char *v) { return createScalar(std::string(v)); }
    CharArray createCharArray(const String &s) {
        auto r = blank<char16_t>({s.empty() ? size_t(0) : size_t(1), s.size()});
        if (!s.empty()) std::memcpy(r->data, s.data(), s.size() * sizeof(char16_t));
        return CharArray(Array(r));
    }
    CharArray createCharArray(const std::string &s) { return createCharArray(widen(s)); }
    CharArray createCharArray(const char *s) { return createCharArray(std::string(s)); }
    template <class... A> CellArray createCellArray(ArrayDimensions d, const A &...v) {
        CellArray c(blank<Array>(std::move(d)));
        if (sizeof...(A) == 0) return c;
        std::vector<Array> all{item(v)...};
        if (all.size() != c.getNumberOfElements()) throw InvalidNumberOfElementsProvidedException();
        std::copy(all.begin(), all.end(), c.begin());
        return c;
    }
    StructArray createStructArray(ArrayDimensions d, std::vector<std::string> names) {
        auto r = std::make_shared<Rep>();
        r->type = ArrayType::STRUCT;
        if (d.size() == 1) d.push_back(1);
        r->cells.resize(count(d) * names.size());
        r->dims = d;
        r->fields = std::move(names);
        return StructArray(r);
    }
    Array createEmptyArray() { return createArray<double>({0, 0}); }
    template <class T> buffer_ptr_t<T> createBuffer(size_t n) {
        return buffer_ptr_t<T>(static_cast<T *>(::operator new(n * sizeof(T) + 1)), [](void *p) { ::operator delete(p); });
    }
    template <class T> TypedArray<T> createArrayFromBuffer(ArrayDimensions d, buffer_ptr_t<T> b) {
        auto r = std::make_shared<Rep>();
        if (d.size() == 1) d.push_back(1);
        r->type = TypeOf<T>::value;
        r->len = count(d);
        r->dims = d;
        r->size = sizeof(T);
        r->free = b.get_deleter();
        r->data = b.release();
        return TypedArray<T>(r);
    }
    template <class T> SparseArray<T> createSparseArray(ArrayDimensions d, size_t n, buffer_ptr_t<T> v, buffer_ptr_t<size_t> rows, buffer_ptr_t<size_t> cols) {
        if (d.size() != 2) throw InvalidDimensionsInSparseArrayException();
        auto r = std::make_shared<Rep>();
        r->type = SparseType<T>::value;
        r->dims = d;
        r->room(n, sizeof(T));
        std::vector<size_t> order(n);
        for (size_t i = 0; i < n; i++) {
            order[i] = i;
            if (rows[i] >= d[0] || cols[i] >= d[1]) throw InvalidArrayIndexException();
        }
        std::stable_sort(order.begin(), order.end(), [&](size_t a, size_t b) { return cols[a] != cols[b] ? cols[a] < cols[b] : rows[a] < rows[b]; });
        for (size_t i = 0; i < n; i++) {
            static_cast<T *>(r->data)[i] = v[order[i]];
            r->rows.push_back(rows[order[i]]);
            r->cols.push_back(cols[order[i]]);
        }
        return SparseArray<T>(r);
    }
};
#define RL_ALL(X) X(LOGICAL, bool) X(CHAR, char16_t) X(MATLAB_STRING, MATLABString) X(DOUBLE, double) X(SINGLE, float) X(INT8, int8_t) X(UINT8, uint8_t) X(INT16, int16_t) X(UINT16, uint16_t) \
    X(INT32, int32_t) X(UINT32, uint32_t) X(INT64, int64_t) X(UINT64, uint64_t) X(COMPLEX_DOUBLE, std::complex<double>) X(COMPLEX_SINGLE, std::complex<float>) X(CELL, Array) X(STRUCT, Struct)
/// Calls a function object with the array as one of its own type.
template <class V> auto apply_visitor(const Array &a, V v) -> decltype(v(std::declval<TypedArray<double>>())) {
    switch (a.getType()) {
#define RL_CASE(N, T) case ArrayType::N: return v(TypedArray<T>(a));
        RL_ALL(RL_CASE)
#undef RL_CASE
    default: throw InvalidArrayTypeException();
    }
}

// ---- to and from the arrays of the program ----

[[noreturn]] void rl_fail(mxArray *e);
inline std::vector<mxArray *> rl_call(const char *name, size_t n, std::vector<mxArray *> in) {
    std::vector<mxArray *> out(n + 1, nullptr);
    mxArray *e = mexCallMATLABWithTrap(int(n), out.data(), int(in.size()), in.data(), name);
    for (mxArray *a : in) mxDestroyArray(a);
    if (e) rl_fail(e);
    out.resize(n);
    return out;
}
inline Array wrap(const mxArray *m) {
    auto r = std::make_shared<Rep>();
    if (!m) return Array(r);
    const mwSize *d = mxGetDimensions(m);
    r->dims.assign(d, d + mxGetNumberOfDimensions(m));
    size_t n = count(r->dims);
    auto plain = [&](ArrayType t, size_t size) {
        r->type = t;
        r->room(n, size);
        if (n) std::memcpy(r->data, mxGetData(m), n * size);
        return Array(r);
    };
    if (mxIsSparse(m)) {
        bool z = mxIsComplex(m), l = mxIsLogical(m);
        const mwIndex *ir = mxGetIr(m), *jc = mxGetJc(m);
        size_t k = size_t(jc[r->dims[1]]), size = l ? sizeof(bool) : z ? sizeof(std::complex<double>) : sizeof(double);
        r->type = l ? ArrayType::SPARSE_LOGICAL : z ? ArrayType::SPARSE_COMPLEX_DOUBLE : ArrayType::SPARSE_DOUBLE;
        r->room(k, size);
        if (k) std::memcpy(r->data, mxGetData(m), k * size);
        for (size_t j = 0; j < r->dims[1]; j++)
            for (mwIndex i = jc[j]; i < jc[j + 1]; i++) { r->rows.push_back(size_t(ir[i])); r->cols.push_back(j); }
        return Array(r);
    }
    bool z = mxIsComplex(m);
    switch (mxGetClassID(m)) {
    case mxLOGICAL_CLASS: return plain(ArrayType::LOGICAL, sizeof(bool));
    case mxCHAR_CLASS: return plain(ArrayType::CHAR, sizeof(char16_t));
    case mxDOUBLE_CLASS: return z ? plain(ArrayType::COMPLEX_DOUBLE, 2 * sizeof(double)) : plain(ArrayType::DOUBLE, sizeof(double));
    case mxSINGLE_CLASS: return z ? plain(ArrayType::COMPLEX_SINGLE, 2 * sizeof(float)) : plain(ArrayType::SINGLE, sizeof(float));
#define RL_INT(N, T) case mx##N##_CLASS: if (z) throw InvalidArrayTypeException("Complex arrays of integers are not supported."); return plain(ArrayType::N, sizeof(T));
    RL_INT(INT8, int8_t) RL_INT(UINT8, uint8_t) RL_INT(INT16, int16_t) RL_INT(UINT16, uint16_t) RL_INT(INT32, int32_t) RL_INT(UINT32, uint32_t) RL_INT(INT64, int64_t) RL_INT(UINT64, uint64_t)
#undef RL_INT
    case mxCELL_CLASS:
        r->type = ArrayType::CELL;
        for (size_t i = 0; i < n; i++) r->cells.push_back(wrap(mxGetCell(m, i)));
        return Array(r);
    case mxSTRUCT_CLASS:
        r->type = ArrayType::STRUCT;
        for (int k = 0; k < mxGetNumberOfFields(m); k++) r->fields.push_back(mxGetFieldNameByNumber(m, k));
        for (size_t i = 0; i < n; i++)
            for (int k = 0; k < mxGetNumberOfFields(m); k++) r->cells.push_back(wrap(mxGetFieldByNumber(m, i, k)));
        return Array(r);
    default: break;
    }
    if (mxIsClass(m, "string")) {
        // Text goes through cells, and what is missing through a mask.
        std::vector<mxArray *> gone = rl_call("ismissing", 1, {mxDuplicateArray(m)}), c = rl_call("cellstr", 1, {mxDuplicateArray(m)});
        r->type = ArrayType::MATLAB_STRING;
        const mwSize *e = mxGetDimensions(c[0]);
        r->dims.assign(e, e + mxGetNumberOfDimensions(c[0]));
        n = count(r->dims);
        const mxLogical *g = mxGetLogicals(gone[0]);
        for (size_t i = 0; i < n; i++) {
            const mxArray *t = mxGetCell(c[0], i);
            const char16_t *p = reinterpret_cast<const char16_t *>(mxGetChars(t));
            r->strings.push_back(g[i] ? MATLABString() : MATLABString(String(p, p + mxGetNumberOfElements(t))));
        }
        mxDestroyArray(gone[0]);
        mxDestroyArray(c[0]);
        return Array(r);
    }
    r->type = ArrayType::OBJECT;
    r->other = std::shared_ptr<mxArray>(mxDuplicateArray(m), mxDestroyArray);
    mexMakeArrayPersistent(r->other.get());
    return Array(r);
}
/// A new array of the program with the same contents.
inline mxArray *unwrap(const Array &a) {
    const Rep &r = a.get();
    std::vector<mwSize> d(r.dims.begin(), r.dims.end());
    size_t n = count(r.dims);
    auto plain = [&](mxArray *m) {
        if (r.len) std::memcpy(mxGetData(m), r.data, r.len * r.size);
        return m;
    };
    switch (r.type) {
    case ArrayType::LOGICAL: return plain(mxCreateLogicalArray(d.size(), d.data()));
    case ArrayType::CHAR: return plain(mxCreateCharArray(d.size(), d.data()));
#define RL_NUM(N, T) case ArrayType::N: return plain(mxCreateNumericArray(d.size(), d.data(), TypeOf<T>::id, TypeOf<T>::part));
    RL_NUM(DOUBLE, double) RL_NUM(SINGLE, float) RL_NUM(INT8, int8_t) RL_NUM(UINT8, uint8_t) RL_NUM(INT16, int16_t) RL_NUM(UINT16, uint16_t) RL_NUM(INT32, int32_t) RL_NUM(UINT32, uint32_t)
    RL_NUM(INT64, int64_t) RL_NUM(UINT64, uint64_t) RL_NUM(COMPLEX_DOUBLE, std::complex<double>) RL_NUM(COMPLEX_SINGLE, std::complex<float>)
#undef RL_NUM
    case ArrayType::CELL: {
        mxArray *m = mxCreateCellArray(d.size(), d.data());
        for (size_t i = 0; i < n; i++) mxSetCell(m, i, unwrap(r.cells[i]));
        return m;
    }
    case ArrayType::STRUCT: {
        std::vector<const char *> f;
        for (const std::string &s : r.fields) f.push_back(s.c_str());
        mxArray *m = mxCreateStructArray(d.size(), d.data(), int(f.size()), f.data());
        for (size_t i = 0; i < n; i++)
            for (size_t k = 0; k < f.size(); k++) mxSetFieldByNumber(m, i, int(k), unwrap(r.cells[i * f.size() + k]));
        return m;
    }
    case ArrayType::MATLAB_STRING: {
        mxArray *m = mxCreateCellArray(d.size(), d.data());
        for (size_t i = 0; i < n; i++) {
            // Text that cannot be there marks what is missing.
            const String s = r.strings[i] ? *r.strings[i] : widen("<missing>");
            mwSize e[2] = {1, s.size()};
            mxArray *t = mxCreateCharArray(2, e);
            if (!s.empty()) std::memcpy(mxGetData(t), s.data(), s.size() * 2);
            mxSetCell(m, i, t);
        }
        return rl_call("string", 1, {m})[0];
    }
    case ArrayType::SPARSE_DOUBLE: case ArrayType::SPARSE_LOGICAL: case ArrayType::SPARSE_COMPLEX_DOUBLE: {
        mwSize k = r.len ? r.len : 1;
        mxArray *m = r.type == ArrayType::SPARSE_LOGICAL ? mxCreateSparseLogicalMatrix(d[0], d[1], k) : mxCreateSparse(d[0], d[1], k, r.type == ArrayType::SPARSE_DOUBLE ? mxREAL : mxCOMPLEX);
        plain(m);
        mwIndex *ir = mxGetIr(m), *jc = mxGetJc(m);
        for (size_t j = 0; j <= d[1]; j++) jc[j] = 0;
        for (size_t i = 0; i < r.len; i++) { ir[i] = r.rows[i]; jc[r.cols[i] + 1]++; }
        for (size_t j = 0; j < d[1]; j++) jc[j + 1] += jc[j];
        return m;
    }
    default:
        if (!r.other) throw InvalidArrayTypeException();
        return mxDuplicateArray(r.other.get());
    }
}
} // namespace data

namespace engine {
using String = data::String;
using StreamBuffer = std::basic_streambuf<char16_t>;
enum class WorkspaceType { BASE = 0, GLOBAL = 1 };
inline String convertUTF8StringToUTF16String(const std::string &s) { return data::widen(s); }
inline std::string convertUTF16StringToUTF8String(const String &s) { return data::narrow(s); }
class EngineException : public Exception { public: explicit EngineException(const std::string &s = "") : Exception(s) {} };
class MATLABException : public EngineException {
    std::string id;
    String words;

public:
    explicit MATLABException(const std::string &i = "", const String &s = String()) : EngineException(data::narrow(s)), id(i), words(s) {}
    std::string getMessageID() const { return id; }
    String getMessageText() const { return words; }
};
class MATLABExecutionException : public MATLABException { public: using MATLABException::MATLABException; };
class MATLABSyntaxException : public MATLABException { public: using MATLABException::MATLABException; };

/// Functions and variables of the program that called the MEX function.
class MATLABEngine {
    static data::Array array(const data::Array &a) { return a; }
    template <class T> static data::Array array(const T &v) { return data::ArrayFactory().createScalar(v); }
    template <class T> static T result(const data::Array &a, T *) { return data::TypedArray<T>(a)[0]; }
    static data::Array result(const data::Array &a, data::Array *) { return a; }

public:
    std::vector<data::Array> feval(const String &f, size_t n, const std::vector<data::Array> &args) {
        std::vector<mxArray *> in;
        for (const data::Array &a : args) in.push_back(data::unwrap(a));
        std::vector<data::Array> o;
        for (mxArray *a : data::rl_call(data::narrow(f).c_str(), n, in)) {
            if (!a) throw MATLABExecutionException("MATLAB:maxlhs", u"The function did not return all outputs.");
            o.push_back(data::wrap(a));
            mxDestroyArray(a);
        }
        return o;
    }
    std::vector<data::Array> feval(const std::string &f, size_t n, const std::vector<data::Array> &args) { return feval(data::widen(f), n, args); }
    std::vector<data::Array> feval(const char16_t *f, size_t n, const std::vector<data::Array> &args) { return feval(String(f), n, args); }
    data::Array feval(const String &f, const std::vector<data::Array> &args) { return feval(f, 1, args)[0]; }
    data::Array feval(const std::string &f, const std::vector<data::Array> &args) { return feval(f, 1, args)[0]; }
    data::Array feval(const char16_t *f, const std::vector<data::Array> &args) { return feval(String(f), 1, args)[0]; }
    data::Array feval(const String &f, const data::Array &a) { return feval(f, 1, {a})[0]; }
    data::Array feval(const char16_t *f, const data::Array &a) { return feval(String(f), 1, {a})[0]; }
    data::Array feval(const std::string &f, const data::Array &a) { return feval(f, 1, {a})[0]; }
    /// With plain values: double r = engine->feval<double>(u"hypot", 3.0, 4.0).
    template <class R, class... A> R feval(const String &f, const A &...v) {
        return result(feval(f, 1, std::vector<data::Array>{array(v)...})[0], static_cast<R *>(nullptr));
    }
    void eval(const String &s) {
        mxArray *e = mexEvalStringWithTrap(data::narrow(s).c_str());
        if (e) data::rl_fail(e);
    }
    data::Array getVariable(const String &name, WorkspaceType w = WorkspaceType::BASE) {
        mxArray *a = mexGetVariable(w == WorkspaceType::BASE ? "base" : "global", data::narrow(name).c_str());
        if (!a) throw MATLABExecutionException("MATLAB:UndefinedFunction", u"Unrecognized variable '" + name + u"'.");
        data::Array r = data::wrap(a);
        mxDestroyArray(a);
        return r;
    }
    void setVariable(const String &name, const data::Array &v, WorkspaceType w = WorkspaceType::BASE) {
        mxArray *a = data::unwrap(v);
        int bad = mexPutVariable(w == WorkspaceType::BASE ? "base" : "global", data::narrow(name).c_str(), a);
        mxDestroyArray(a);
        if (bad) throw MATLABExecutionException("MATLAB:putVariable", u"Unable to set the variable '" + name + u"'.");
    }
};
} // namespace engine

inline void data::rl_fail(mxArray *e) {
    auto text = [&](const char *f) {
        String s;
        mxArray *a = mxIsStruct(e) ? mxGetField(e, 0, f) : mxGetProperty(e, 0, f);
        if (a && mxIsChar(a)) {
            const char16_t *p = reinterpret_cast<const char16_t *>(mxGetChars(a));
            s.assign(p, p + mxGetNumberOfElements(a));
        }
        return s;
    };
    engine::MATLABExecutionException x(narrow(text("identifier")), text("message"));
    mxDestroyArray(e);
    throw x;
}
} // namespace matlab
#endif
