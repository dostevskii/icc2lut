"""Writes the two synthetic monitor profiles used by the tests (Python standard library only).

They are not measurements of a real monitor and were not made by Calibrite PROFILER. The `meta`
entry Calibrite=ccProfiler is there only because icc2lut accepts nothing else.
Run: python testdata/make_profiles.py
"""
import os, struct

D50 = (0.9642, 1.0, 0.8249)
BRADFORD = ((.8951, .2664, -.1614), (-.7502, 1.7135, .0367), (.0389, -.0685, 1.0296))

def mul(a, b): return [[sum(a[r][k] * b[k][c] for k in range(3)) for c in range(3)] for r in range(3)]
def vec(a, v): return [sum(a[r][k] * v[k] for k in range(3)) for r in range(3)]
def inv(m):
    (a, b, c), (d, e, f), (g, h, i) = m
    t = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    return [[x / t for x in r] for r in ((e*i - f*h, c*h - b*i, b*f - c*e), (f*g - d*i, a*i - c*g, c*d - a*f), (d*h - e*g, b*g - a*h, a*e - b*d))]
def xyz(x, y): return [x / y, 1.0, (1 - x - y) / y]
def diag(v): return [[v[r] if r == c else 0.0 for c in range(3)] for r in range(3)]
def s15(*v): return b"".join(struct.pack(">i", round(x * 65536)) for x in v)
def mluc(s): t = s.encode("utf-16-be"); return b"mluc" + bytes(4) + struct.pack(">II2s2sII", 1, 12, b"en", b"US", len(t), 28) + t

def profile(name, white, primaries, func, params, curve_gammas):
    w = xyz(*white)
    chad = mul(mul(inv(BRADFORD), diag([d / s for d, s in zip(vec(BRADFORD, D50), vec(BRADFORD, w))])), BRADFORD)
    p = [list(r) for r in zip(*(xyz(*q) for q in primaries))]
    col = mul(chad, mul(p, diag(vec(inv(p), w))))          # columns = adapted primaries, sum = D50
    para = b"para" + bytes(4) + struct.pack(">HH", func, 0) + s15(*params)
    table = b"".join(struct.pack(">H", round(65535 * (k / 255) ** g)) for g in curve_gammas for k in range(256))
    n, v = "Calibrite".encode("utf-16-be"), "ccProfiler".encode("utf-16-be")
    tags = [
        (b"desc", mluc(name)), (b"chad", b"sf32" + bytes(4) + s15(*sum(chad, []))),
        (b"wtpt", b"XYZ " + bytes(4) + s15(*D50)), (b"lumi", b"XYZ " + bytes(4) + s15(*(100 * c for c in w))),
        *((t, b"XYZ " + bytes(4) + s15(*(col[r][c] for r in range(3)))) for c, t in enumerate((b"rXYZ", b"gXYZ", b"bXYZ"))),
        (b"rTRC", para), (b"gTRC", para), (b"bTRC", para),
        (b"vcgt", b"vcgt" + bytes(8) + struct.pack(">HHH", 3, 256, 2) + table),
        (b"meta", b"dict" + bytes(4) + struct.pack(">IIIIII", 1, 16, 32, len(n), 32 + len(n), len(v)) + n + v),
        (b"cprt", mluc("Synthetic test data, not a real monitor.")),
    ]
    off, table_, body = 132 + 12 * len(tags), b"", b""
    for sig, d in tags:
        table_ += sig + struct.pack(">II", off + len(body), len(d))
        body += d + bytes(-len(d) % 4)
    head = struct.pack(">I4sI4s4s4s6H4s", off + len(body), bytes(4), 0x04400000, b"mntr", b"RGB ", b"XYZ ", 2026, 1, 1, 0, 0, 0, b"acsp")
    head += bytes(28) + s15(*D50)
    return head + bytes(128 - len(head)) + struct.pack(">I", len(tags)) + table_ + body

if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    for name, args in {
        "synthetic_a": ((.308, .319), ((.685, .312), (.235, .700), (.148, .052)), 3, (2.4, 1 / 1.055, .055 / 1.055, 1 / 12.92, .04045), (1.02, 1.0, 1.05)),
        "synthetic_b": ((.309, .323), ((.660, .325), (.270, .650), (.149, .055)), 0, (2.2,), (1.0, 1.03, 1.06)),
    }.items():
        with open(os.path.join(here, name + ".icc"), "wb") as f:
            f.write(profile(name, *args))
