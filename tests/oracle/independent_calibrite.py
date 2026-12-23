"""Independent numpy check of icc2lut output (no lcms). Exit 1 if in-gamut diff > 1e-5.

Usage: independent_calibrite.py [profile.icc] [-v]. Default: testdata/synthetic_a.icc.
Uses the debug exe, because only that one can take testdata/ as the Calibrite folder.
"""
import struct, subprocess, sys, tempfile, os, re
import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
ICC = os.path.abspath(next((a for a in sys.argv[1:] if a != "-v"), os.path.join(ROOT, "testdata", "synthetic_a.icc")))
EXE = os.path.join(ROOT, "target", "debug", "icc2lut.exe" if os.name == "nt" else "icc2lut")
LIMIT, N = 1e-5, 33

d = open(ICC, "rb").read()
tags = {}
for i in range(struct.unpack(">I", d[128:132])[0]):
    s, o, z = struct.unpack(">4sII", d[132 + 12 * i:144 + 12 * i])
    tags[s.decode()] = d[o:o + z]

s15 = lambda b: struct.unpack(f">{len(b)//4}i", b)[0:] if False else [v / 65536 for v in struct.unpack(f">{len(b)//4}i", b)]
M = np.array([[s15(tags[t][8:20])[k] for t in ("rXYZ", "gXYZ", "bXYZ")] for k in range(3)])  # columns = primaries

def para(t):
    assert t[:4] == b"para" and struct.unpack(">H", t[8:10])[0] == 3
    return s15(t[12:32])  # g a b c d
P = [para(tags[k]) for k in ("rTRC", "gTRC", "bTRC")]

def fwd_trc(x, p):
    g, a, b, c, dd = p
    return np.where(x >= dd, np.maximum(a * x + b, 0) ** g, c * x)

def inv_trc(y, p):  # closed-form inverse, unclipped
    g, a, b, c, dd = p
    return np.where(y >= c * dd, (np.maximum(y, 0) ** (1 / g) - b) / a, y / c)

def forward_Y(rgb):
    lin = np.stack([fwd_trc(rgb[..., k], P[k]) for k in range(3)], -1)
    return (lin @ M.T)[..., 1]

lb = float(forward_Y(np.zeros(3)) / forward_Y(np.ones(3)))

# vcgt: type 0 table
v = tags["vcgt"]
assert v[:4] == b"vcgt" and struct.unpack(">I", v[8:12])[0] == 0
ch, cnt, sz = struct.unpack(">HHH", v[12:18])
assert (ch, cnt, sz) == (3, 256, 2)
vc = np.frombuffer(v[18:18 + ch * cnt * sz], ">u2").reshape(3, cnt).astype(float) / 65535
def vcgt(rgb):
    xs = np.linspace(0, 1, cnt)
    return np.stack([np.interp(rgb[..., k], xs, vc[k]) for k in range(3)], -1)

# target
def xy_to_xyz(x, y): return np.array([x / y, 1, (1 - x - y) / y])
prim = np.array([xy_to_xyz(.64, .33), xy_to_xyz(.30, .60), xy_to_xyz(.15, .06)]).T
white = xy_to_xyz(.3127, .3290)
R709 = prim * np.linalg.solve(prim, white)
BR = np.array([[.8951, .2664, -.1614], [-.7502, 1.7135, .0367], [.0389, -.0685, 1.0296]])
pcs_w = np.array([0.9642, 1.0, 0.8249])
sw, dw = BR @ white, BR @ pcs_w
A = np.linalg.inv(BR) @ np.diag(dw / sw) @ BR

k = lb ** (1 / 2.4)
ga, gb = (1 - k) ** 2.4, k / (1 - k)
idx = np.arange(N ** 3)
sig = np.stack([idx % N, idx // N % N, idx // N ** 2], -1) / (N - 1)  # r fastest
L = ga * np.maximum(sig + gb, 0) ** 2.4
pcs = (L @ R709.T) @ A.T
lin = pcs @ np.linalg.inv(M).T
enc = np.stack([inv_trc(lin[:, c], P[c]) for c in range(3)], -1)
oog = ((enc < -1e-9) | (enc > 1 + 1e-9)).any(1)
ref_novc = np.clip(enc, 0, 1)
ref_vc = vcgt(ref_novc)

def run(*extra):
    out = os.path.join(tempfile.mkdtemp(), "o.cube")
    subprocess.run([EXE, ICC, "-o", out, "--force", *extra], check=True, capture_output=True,
                   env={**os.environ, "ICC2LUT_TEST_CALIBRITE_DIR": os.path.dirname(ICC)})
    txt = open(out).read().splitlines()
    rows = np.array([[float(x) for x in l.split()] for l in txt if re.match(r"^[-\d.]+ [-\d.]+ [-\d.]+$", l)])
    assert rows.shape == (N ** 3, 3) and "LUT_3D_SIZE 33" in txt
    return rows, txt

a, hdr = run("--no-vcgt")
b, _ = run()
rust_oog = int(re.search(r"out_of_gamut=(\d+)", "\n".join(hdr)).group(1))
dn, dv = np.abs(a - ref_novc).max(1), np.abs(b - ref_vc).max(1)
ig = ~oog
m_n, m_v = dn[ig].max(), dv[ig].max()
print(f"lb={lb:.9f} numpy={np.__version__}")
print(f"max_abs_diff_no_vcgt={m_n:.3e}")
print(f"max_abs_diff_vcgt={m_v:.3e}")
print(f"oog_count={int(oog.sum())} rust_out_of_gamut={rust_oog}" + ("" if int(oog.sum()) == rust_oog else "  MISMATCH"))
print(f"oog_max_abs_diff_no_vcgt={dn[oog].max():.3e}")
print(f"oog_max_abs_diff_vcgt={dv[oog].max():.3e}")
if "-v" in sys.argv or m_n > LIMIT or m_v > LIMIT:
    for name, dd, rr, ref in (("no_vcgt", dn, a, ref_novc), ("vcgt", dv, b, ref_vc)):
        for i in np.argsort(np.where(ig, dd, -1))[::-1][:5]:
            print(f"worst {name} sig={sig[i]} rust={rr[i]} numpy={ref[i]} diff={dd[i]:.3e}")
sys.exit(1 if (m_n > LIMIT or m_v > LIMIT) else 0)
