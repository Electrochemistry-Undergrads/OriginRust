"""Hand-made NASA CDF (version 3.0, single file, uncompressed, IBM PC encoding) files for probing Origin 2016's
impCDF (T670), written from the published CDF Internal Format Description: magic numbers, CDR, GDR, zVDRs with a VXR
and a VVR each, ADRs with zEntry AEDRs. Record fields are big-endian; values use the file's encoding (little-endian)."""
import struct
import sys

d = sys.argv[1] if len(sys.argv) > 1 else "."
CDF_INT4, CDF_REAL4, CDF_REAL8, CDF_FLOAT, CDF_DOUBLE, CDF_CHAR = 4, 21, 22, 44, 45, 51
FMT = {CDF_INT4: "i", CDF_REAL4: "f", CDF_FLOAT: "f", CDF_REAL8: "d", CDF_DOUBLE: "d"}


def name256(s):
    return s.encode().ljust(256, b"\0")


def build(path, variables, attributes, rvars=False):
    """variables: [(name, type, values)]; attributes: [(name, {var index: text})] (variable scope, CDF_CHAR)."""
    parts = []  # (offset placeholder) built in two passes

    def cdr(gdr):
        body = struct.pack(">qiqiiiiiiiii", 0, 1, gdr, 3, 0, 6, 3, 0, 0, 0, -1, -1) + b"(c) hand made".ljust(256, b"\0")
        return struct.pack(">q", len(body)) + body[8:]

    # Layout pass: compute sizes.
    CDR = 312
    GDR = 84
    VDR = 344
    VXR = 44
    ADR = 324
    off = 8 + CDR
    gdr_off = off
    off += GDR
    vdr_offs, vxr_offs, vvr_offs = [], [], []
    for name, t, values, *dims in variables:
        vdr_offs.append(off)
        off += VDR + 8 * len(dims[0] if dims else [])
        vxr_offs.append(off)
        off += VXR
        vvr_offs.append(off)
        off += 12 + struct.calcsize("<%d%s" % (len(values), FMT[t]))
    adr_offs, aedr_offs = [], []
    for aname, entries in attributes:
        adr_offs.append(off)
        off += ADR
        offs = []
        for vi, text in sorted(entries.items()):
            offs.append(off)
            off += 56 + len(text.encode())
        aedr_offs.append(offs)
    eof = off

    out = bytearray(b"\xcd\xf3\x00\x01\x00\x00\xff\xff")
    out += cdr(gdr_off)
    vtype = 3 if rvars else 8
    nz = 0 if rvars else len(variables)
    nr = len(variables) if rvars else 0
    head = vdr_offs[0] if variables else 0
    variables = [v if len(v) == 4 else (*v, []) for v in variables]
    out += struct.pack(">qiqqqqiiiiiqiii", GDR, 2, head if rvars else 0, 0 if rvars else head,
                       adr_offs[0] if attributes else 0, eof, nr, len(attributes),
                       (max(len(v[2]) for v in variables) - 1) if rvars else -1, 0, nz, 0, 0, -1, -1)
    for i, (name, t, values, dims) in enumerate(variables):
        nxt = vdr_offs[i + 1] if i + 1 < len(variables) else 0
        per = 1
        for x in dims:
            per *= x
        nrec = len(values) // per
        out += struct.pack(">qiqiiqqiiiiiiiqi", VDR + 8 * len(dims), vtype, nxt, t, nrec - 1, vxr_offs[i], vxr_offs[i], 1,
                           0, 0, -1, -1, 1, i, -1, 0) + name256(name) + (b"" if rvars else struct.pack(">i", len(dims)))
        out += b"".join(struct.pack(">i", x) for x in dims) + b"".join(struct.pack(">i", -1) for x in dims)
        if rvars:
            out += struct.pack(">i", 0)  # keep the record size the same; rNumDims is 0 so no DimVarys
        out += struct.pack(">qiqiiiiq", VXR, 6, 0, 1, 1, 0, nrec - 1, vvr_offs[i])
        data = struct.pack("<%d%s" % (len(values), FMT[t]), *values)
        out += struct.pack(">qi", 12 + len(data), 7) + data
    for a, (aname, entries) in enumerate(attributes):
        nxt = adr_offs[a + 1] if a + 1 < len(attributes) else 0
        ent = sorted(entries.items())
        first = aedr_offs[a][0] if ent else 0
        maxe = max(entries) if entries else -1
        if rvars:
            out += struct.pack(">qiqqiiiiiqiii", ADR, 4, nxt, first, 2, a, len(ent), maxe, 0, 0, 0, -1, -1) + name256(aname)
        else:
            out += struct.pack(">qiqqiiiiiqiii", ADR, 4, nxt, 0, 2, a, 0, -1, 0, first, len(ent), maxe, -1) + name256(aname)
        for k, (vi, text) in enumerate(ent):
            b = text.encode()
            nxe = aedr_offs[a][k + 1] if k + 1 < len(ent) else 0
            out += struct.pack(">qiqiiiiiiiii", 56 + len(b), 5 if rvars else 9, nxe, a, CDF_CHAR, vi, len(b), 0, 0, 0,
                               -1, -1) + b
    assert len(out) == eof, (len(out), eof)
    open(path, "wb").write(bytes(out))


build(d + "/a.cdf", [("time", CDF_DOUBLE, [0.0, 0.5, 1.0, 1.5]), ("volt", CDF_DOUBLE, [1.25, -2.5, 3.0, 4.75]),
                     ("count", CDF_INT4, [7, -3, 70000])],
      [("FIELDNAM", {1: "Voltage", 2: "Counts"}), ("UNITS", {0: "s", 1: "V"})])
build(d + "/c.cdf", [("t", CDF_DOUBLE, [1.0, 2.0]), ("vec", CDF_DOUBLE, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], [3])],
      [("UNITS", {1: "nT"})])
build(d + "/b.cdf", [("x", CDF_REAL4, [0.5, 1.5]), ("y", CDF_REAL8, [10.0, 20.0])], [])
print("ok")
