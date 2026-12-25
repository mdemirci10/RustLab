"""Writes mat73.mat and new.h5 with h5py, an implementation independent of ours. Tests only read the results."""
import h5py
import numpy as np

S = np.bytes_
Z = dict(compression="gzip", compression_opts=9)


def mat73(path):
    """The layout MATLAB gives to save -v7.3."""
    f = h5py.File(path, "w", userblock_size=512, libver="earliest")
    refs = f.create_group("#refs#")

    def put(g, name, v, cls, **attrs):
        v = np.asarray(v)
        v = v.reshape((1, 1)) if v.ndim == 0 else v.T
        d = g.create_dataset(name, data=v, **(dict(chunks=tuple(max(1, (n + 1) // 2) for n in v.shape), **Z) if v.size >= 12 and v.dtype != h5py.ref_dtype else {}))
        d.attrs["MATLAB_class"] = S(cls)
        for k, x in attrs.items():
            d.attrs["MATLAB_" + k] = x
        return d

    def char(g, name, s):
        return put(g, name, np.array([[ord(c) for c in s]], np.uint16), "char", int_decode=np.int32(2))

    def names(o, keys):
        o.attrs.create("MATLAB_fields", np.array([np.array(list(k), "S1") for k in keys] + [None], object)[:-1], dtype=h5py.vlen_dtype(np.dtype("S1")))

    put(f, "a", np.arange(1.0, 36).reshape(5, 7), "double")
    for c in ["int8", "uint8", "int16", "uint16", "int32", "uint32", "int64", "uint64"]:
        put(f, c, np.array([[1, 2, 100], [np.iinfo(c).min // 2, 5, 6]], c), c)
    put(f, "single", np.float32([[1.5, -2.5]]), "single")
    z = np.zeros((3, 4), [("real", "<f8"), ("imag", "<f8")])
    z["real"], z["imag"] = np.arange(12).reshape(3, 4), -np.arange(12).reshape(3, 4)
    put(f, "z", z, "double")
    char(f, "text", "metin \u015f\u011f")
    put(f, "flags", np.uint8([[1, 0], [0, 1]]), "logical", int_decode=np.int32(1))
    put(f, "none", np.uint64([0, 3]), "double", empty=np.uint8(1))
    put(f, "nocell", np.uint64([0, 0]), "cell", empty=np.uint8(1))
    nostruct = put(f, "nostruct", np.uint64([1, 0]), "struct", empty=np.uint8(1))
    names(nostruct, ["one", "two"])

    # Cells: references into #refs#, with nesting and the shared empty value.
    put(refs, "a", np.uint64([0, 0]), "canonical empty", empty=np.uint8(1))
    b, c = char(refs, "b", "two"), put(refs, "c", [[1.0, 2.0]], "double")
    R = lambda rows: np.array([[x.ref for x in r] for r in rows], h5py.ref_dtype)
    d = put(refs, "d", R([[b, c]]), "cell")
    put(f, "cells", R([[c, b, d], [refs["a"], d, c]]), "cell")

    # A struct with a struct array inside.
    s = f.create_group("s")
    s.attrs["MATLAB_class"] = S("struct")
    names(s, ["zeta", "alpha", "list"])
    put(s, "zeta", 26.0, "double")
    char(s, "alpha", "first")
    l = s.create_group("list")
    l.attrs["MATLAB_class"] = S("struct")
    names(l, ["n", "t"])
    l["n"] = R([[c, refs["a"], b]]).T
    l["t"] = R([[b, d, c]]).T

    p = f.create_group("sp")
    p.attrs["MATLAB_class"], p.attrs["MATLAB_sparse"] = S("double"), np.uint64(4)
    p["data"], p["ir"], p["jc"] = [5.0, 6.0, 7.0], np.uint64([0, 3, 1]), np.uint64([0, 2, 2, 3])
    p = f.create_group("spnone")
    p.attrs["MATLAB_class"], p.attrs["MATLAB_sparse"], p.attrs["MATLAB_int_decode"] = S("logical"), np.uint64(2), np.int32(1)
    p["jc"] = np.uint64([0, 0, 0])

    # Classes that only MATLAB has.
    h = f.create_group("handle")
    h.attrs["MATLAB_class"], h.attrs["MATLAB_object_decode"] = S("function_handle"), np.int32(1)
    put(f, "str", np.uint32([[3707764736, 2, 1, 1, 1, 1]]), "string", object_decode=np.int32(3))
    f.close()
    with open(path, "r+b") as o:
        o.write(b"MATLAB 7.3 MAT-file, imitated with h5py, HDF5 schema 1.00 .".ljust(116) + bytes(8) + b"\0\2IM")


def new(path):
    """What other programs write: new-style groups, all chunk indexes, odd types."""
    f = h5py.File(path, "w", libver=("v110", "v110"))
    x = np.arange(60, dtype="i4").reshape(6, 10)
    f.create_dataset("single_chunk", data=x, chunks=(6, 10), **Z)
    f.create_dataset("fixed", data=x, chunks=(4, 3), shuffle=True, fletcher32=True, **Z)
    f.create_dataset("paged", data=np.arange(1100, dtype="u1"), chunks=(1,), maxshape=(1100,))
    f.create_dataset("tree", data=x, chunks=(4, 3), maxshape=(None, None), **Z)
    f.create_dataset("grow", data=np.arange(5), chunks=(2,), maxshape=(None,))
    f.create_dataset("grow2", data=np.arange(800, dtype="i4").reshape(4, 200), chunks=(3, 4), maxshape=(4, None), **Z)
    f.create_dataset("filled", shape=(4, 4), chunks=(2, 2), dtype="f4", fillvalue=7)[2:, 2:] = 1
    p = h5py.h5p.create(h5py.h5p.DATASET_CREATE)
    p.set_chunk((4, 3))
    p.set_alloc_time(h5py.h5d.ALLOC_TIME_EARLY)
    h5py.h5d.create(f.id, b"implicit", h5py.h5t.NATIVE_INT32, h5py.h5s.create_simple(x.shape), p).write(h5py.h5s.ALL, h5py.h5s.ALL, x)
    p = h5py.h5p.create(h5py.h5p.DATASET_CREATE)
    p.set_layout(h5py.h5d.COMPACT)
    h5py.h5d.create(f.id, b"compact", h5py.h5t.NATIVE_INT32, h5py.h5s.create_simple(x.shape), p).write(h5py.h5s.ALL, h5py.h5s.ALL, x)
    f["big_endian"] = np.array([1, -2, 300], ">i2")
    f["half"] = np.float16([1.5, -0.25, np.inf, 6e-8])
    f["bool"] = np.array([True, False])
    f["complex"] = np.array([1 + 2j, 3 - 4j])
    f["scalar"] = 2.5
    f["fixed_text"] = np.array([b"ab", b"cde"])
    f["text"] = "h\u00e9llo"
    f.create_dataset("texts", data=["x", "", "yz"], dtype=h5py.string_dtype())
    v = f.create_dataset("ragged", (2,), dtype=h5py.vlen_dtype("i4"))
    v[0], v[1] = [1, 2, 3], [4]
    f["table"] = np.array([(1, 2.5, b"p", [1, 2]), (3, 4.5, b"qq", [3, 4])], [("id", "i4"), ("v", "f8"), ("s", "S2"), ("w", "f4", (2,))])
    f["named_type"] = np.dtype("f8")
    f.create_dataset("committed", data=[1.0, 2.0], dtype=f["named_type"])
    g = f.create_group("many")
    for i in range(60):
        g[f"item{i:03}"] = i
    for i in range(20):
        g.attrs[f"attr{i}"] = np.arange(i + 1)
    g.attrs["unit"] = "m/s"
    f.close()


if __name__ == "__main__":
    mat73("mat73.mat")
    new("new.h5")
