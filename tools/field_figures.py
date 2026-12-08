#!/usr/bin/env python3
"""Write the drawings of the Electric field and Magnetic field help pages
(docs/images/fields/*.svg): what each setting of the two windows changes.

Standard library only; run from the repository root with

    python3 -I tools/field_figures.py            # writes docs/images/fields/
    python3 -I tools/field_figures.py OUT --theme light|dark [--fit 760]
                                                  # copies with one palette forced and
                                                  # at most 760 px wide (to look at both,
                                                  # e.g. as PNG with `qlmanage -t`)

The line drawn is invented (no real line): a double circuit of two
three-phase circuits one above the other on each side of a tower, an earth
wire on top. Where a drawing shows numbers, they are computed here, in 2D,
by the textbook cross-section methods the theory pages give — infinite
straight line charges with their images in level, perfectly conducting
ground (q = P^-1 V) for the electric field, infinite straight currents in
free space (mu0 I / (2 pi r)) for the magnetic field — so they show how a
setting acts, not a result of the program. Palette, style and helpers are
the theory drawings' (tools/theory_figures.py, tools/glossary_figures.py):
light and dark alike, system fonts, nothing external loaded.
"""

import cmath
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glossary_figures as gf  # noqa: E402
import theory_figures as tf  # noqa: E402

Fig = tf.Fig
EPS0 = 8.854187817e-12

# -------------------------------------------------------------------------------------
# The invented line: per conductor (offset m, height m above the ground at the profile,
# circuit, phase angle in degrees). Left circuit L1, L2, L3 from the bottom up; the right
# circuit either the same ("alike") or turned over ("reversed": L3, L2, L1 from the
# bottom up, the usual arrangement for a low field away from the line).
# -------------------------------------------------------------------------------------
H_LOW = 15.0                     # lowest phase above the ground at the profile, m
ARMS = ((6.0, 0.0), (8.0, 6.0), (6.0, 12.0))   # (offset, height above the lowest)
EARTH_WIRE = (0.0, 18.0)
ANGLES = (0.0, -120.0, 120.0)
U_KV = 400.0                     # between phases, kV
AMPS = 1000.0                    # per phase, A
R_SUB = 0.016                    # subconductor radius, m
N_SUB, SPACING = 2, 0.40         # a bundle of two, 0.4 m apart
R_EW = 0.008                     # earth wire radius, m


def r_eq(n, r, s):
    """A bundle's equivalent radius (n r R^(n-1))^(1/n), R = s / (2 sin(pi/n))."""
    if n < 2:
        return r
    big = s / (2 * math.sin(math.pi / n))
    return (n * r * big ** (n - 1)) ** (1 / n)


def line(h_low=H_LOW, arrangement="reversed", free_right=False):
    """The conductors: (y, z, radius, voltage to earth phasor V, current phasor A)."""
    out = []
    v = U_KV * 1e3 / math.sqrt(3)
    req = r_eq(N_SUB, R_SUB, SPACING)
    for side in (-1, 1):
        for k, (y, dz) in enumerate(ARMS):
            if side == 1 and arrangement == "reversed":
                ang = ANGLES[2 - k]
            else:
                ang = ANGLES[k]
            ph = cmath.exp(1j * math.radians(ang))
            volts = 0j if (side == 1 and free_right) else v * ph
            out.append((side * y, h_low + dz, req, volts, AMPS * ph))
    out.append((EARTH_WIRE[0], h_low + EARTH_WIRE[1], R_EW, 0j, 0j))
    return out


def solve(a, b):
    """Gaussian elimination with partial pivoting, complex."""
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(m[r][c]))
        m[c], m[p] = m[p], m[c]
        for r in range(c + 1, n):
            f = m[r][c] / m[c][c]
            for k in range(c, n + 1):
                m[r][k] -= f * m[c][k]
    x = [0j] * n
    for r in range(n - 1, -1, -1):
        x[r] = (m[r][n] - sum(m[r][k] * x[k] for k in range(r + 1, n))) / m[r][r]
    return x


def charges(cond):
    """q = P^-1 V with the images in level ground (C/m)."""
    n = len(cond)
    p = [[0.0] * n for _ in range(n)]
    for i, (yi, zi, ri, _, _) in enumerate(cond):
        for j, (yj, zj, _, _, _) in enumerate(cond):
            if i == j:
                p[i][j] = math.log(2 * zi / ri) / (2 * math.pi * EPS0)
            else:
                d = math.hypot(yi - yj, zi - zj)
                dd = math.hypot(yi - yj, zi + zj)
                p[i][j] = math.log(dd / d) / (2 * math.pi * EPS0)
    return solve([[complex(x) for x in row] for row in p], [c[3] for c in cond])


def e_field(cond, q, y, z):
    """|E| (kV/m, rms of the vector) at (y, z): the charges and their images."""
    ey, ez = 0j, 0j
    for (cy, cz, _, _, _), qi in zip(cond, q):
        for sign, zz in ((1, cz), (-1, -cz)):
            dy, dz = y - cy, z - zz
            r2 = dy * dy + dz * dz
            k = sign * qi / (2 * math.pi * EPS0 * r2)
            ey += k * dy
            ez += k * dz
    return math.sqrt(abs(ey) ** 2 + abs(ez) ** 2) / 1e3


def b_field(cond, y, z):
    """|B| (µT, rms of the vector) at (y, z): infinite currents in free space."""
    by, bz = 0j, 0j
    for (cy, cz, _, _, amps) in cond:
        dy, dz = y - cy, z - cz
        r2 = max(dy * dy + dz * dz, 1e-9)
        k = 0.2 * amps / r2           # mu0 / (2 pi) = 0.2 µT m / A
        by += -k * dz
        bz += k * dy
    return math.sqrt(abs(by) ** 2 + abs(bz) ** 2)


def profile(fn, xs):
    return [(x, fn(x)) for x in xs]


def xs_across(w=50.0, step=1.0):
    n = int(round(2 * w / step))
    return [-w + step * i for i in range(n + 1)]


# -------------------------------------------------------------------------------------
# Drawing helpers
# -------------------------------------------------------------------------------------
CURVE = {"wire": "--wire", "wire2": "--wire2", "wire3": "--wire3", "acc": "--acc",
         "ink": "--ink", "muted": "--muted"}


class Plot:
    """A plot frame at (x, y) of size (w, h) for x in [x0, x1], y in [y0, y1]."""

    def __init__(self, f, x, y, w, h, xr, yr, log=False):
        self.f, self.x, self.y, self.w, self.h = f, x, y, w, h
        self.x0, self.x1 = xr
        self.y0, self.y1 = yr
        self.log = log
        f.add(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" '
              'style="fill:none;stroke:var(--muted);stroke-width:1"/>')

    def px(self, xv, yv):
        if self.log:
            tx = (math.log10(xv) - math.log10(self.x0)) / (math.log10(self.x1) - math.log10(self.x0))
            ty = (math.log10(yv) - math.log10(self.y0)) / (math.log10(self.y1) - math.log10(self.y0))
        else:
            tx = (xv - self.x0) / (self.x1 - self.x0)
            ty = (yv - self.y0) / (self.y1 - self.y0)
        return self.x + tx * self.w, self.y + self.h - ty * self.h

    def ticks(self, xt, yt, xfmt="{:g}", yfmt="{:g}"):
        f = self.f
        for v in xt:
            X, _ = self.px(v, self.y0 if not self.log else self.y0)
            f.add(f'<path style="stroke:var(--muted);stroke-width:.5;opacity:.5" '
                  f'd="M{X:.1f},{self.y} L{X:.1f},{self.y + self.h}"/>')
            f.text(X, self.y + self.h + 15, xfmt.format(v), "c sm")
        for v in yt:
            _, Y = self.px(self.x0, v)
            f.add(f'<path style="stroke:var(--muted);stroke-width:.5;opacity:.5" '
                  f'd="M{self.x},{Y:.1f} L{self.x + self.w},{Y:.1f}"/>')
            f.text(self.x - 5, Y + 4, yfmt.format(v), "e sm")

    def curve(self, pts, col="wire", w=2.0, dash=False):
        ds = ";stroke-dasharray:6 4" if dash else ""
        q = [self.px(a, b) for a, b in pts
             if (not self.log or (a > 0 and b > 0)) and self.y0 <= b <= self.y1 * 1.0001]
        if len(q) < 2:
            return
        d = "M" + " L".join(f"{a:.1f},{b:.1f}" for a, b in q)
        self.f.add(f'<path style="stroke:var({CURVE[col]});stroke-width:{w};fill:none{ds};'
                   f'stroke-linejoin:round" d="{d}"/>')

    def key(self, x, y, items):
        for k, (col, text, dash) in enumerate(items):
            yy = y + 18 * k
            ds = ";stroke-dasharray:6 4" if dash else ""
            self.f.add(f'<path style="stroke:var({CURVE[col]});stroke-width:2.5{ds}" '
                       f'd="M{x},{yy} L{x + 26},{yy}"/>')
            self.f.text(x + 32, yy + 4, text, "sm")


def tower(f, px, h_low, scale_free=False):
    """The invented tower and its conductors in a cross-section, `px(y, z)` the mapping."""
    top = h_low + EARTH_WIRE[1]
    f.path(f"M{px(-1.2, 0)[0]:.1f},{px(0, 0)[1]:.1f} L{px(0, top)[0]:.1f},{px(0, top)[1]:.1f} "
           f"L{px(1.2, 0)[0]:.1f},{px(0, 0)[1]:.1f}", "", "stroke:var(--muted);stroke-width:2;fill:none")
    for (y, dz) in ARMS:
        z = h_low + dz
        a, b = px(-y, z), px(y, z)
        f.path(f"M{a[0]:.1f},{a[1] - 6:.1f} L{b[0]:.1f},{b[1] - 6:.1f}", "",
               "stroke:var(--muted);stroke-width:1.6")


# -------------------------------------------------------------------------------------
# 1. What and where: the profile, the cut, the volume, with the windows' names
# -------------------------------------------------------------------------------------
def fields_where():
    f = Fig("fields-where", 760, 430, "What and where: a profile, a cut and a volume",
            "Left, a cross-section of the line: the profile's row of points at a height above the "
            "ground from minus to plus its half width every step; the cut's grid in the same "
            "vertical plane from the lowest ground up to some metres over the highest wire. Right, "
            "in plan: a span between two structures, the profile square to the span's axis at the "
            "span's lowest point, a cut at a station of the alignment, the volume's box over the "
            "span plus and minus its half width.")
    f.text(20, 26, "Where the field is computed — the settings' names as in the window", "t")
    # left: elevation
    S = 4.6
    X0, Y0 = 250.0, 360.0
    px = lambda y, z: (X0 + y * S, Y0 - z * S)
    f.poly([px(-50, 0), px(50, 0), (px(50, 0)[0], Y0 + 10), (px(-50, 0)[0], Y0 + 10)], "fi", close=True)
    f.poly([px(-50, 0), px(50, 0)], "gnd")
    # the cut's grid
    top = H_LOW + EARTH_WIRE[1] + 10
    for yy in range(-48, 49, 6):
        for zz in range(0, int(top) + 1, 6):
            x, y = px(yy, zz)
            f.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="1.1" style="fill:var(--muted)"/>')
    a, b = px(-48, 0), px(48, top)
    f.add(f'<rect x="{a[0]:.1f}" y="{b[1]:.1f}" width="{b[0] - a[0]:.1f}" height="{a[1] - b[1]:.1f}" '
          'style="fill:none;stroke:var(--wire3);stroke-width:1.4;stroke-dasharray:5 4"/>')
    tower(f, px, H_LOW)
    for (y, z, _, _, _) in line():
        f.dot(*px(y, z), 3.4, "wire")
    # the profile's row
    h = 1.0
    for yy in range(-48, 49, 4):
        f.dot(*px(yy, h * 4), 2.4, "acc")
    f.poly([px(-48, h * 4), px(48, h * 4)], "acc")
    f.text(px(-48, 0)[0], Y0 + 26, "Profile: Across ± w [m], every s [m], at h [m] above the ground", "sm")
    f.vdim2(px(50, 0)[0] + 8, px(50, 0)[1], px(50, h * 4)[1], "h", cls="sm")
    f.hdim2(px(0, 0)[0], px(48, 0)[0], Y0 - h * 4 * S - 12, "w", above=True, cls="sm")
    hw = H_LOW + EARTH_WIRE[1]
    f.vdim2(px(48, 0)[0] + 12, px(48, hw)[1], px(48, top)[1], "up to", cls="sm")
    f.path(f"M{px(2, hw)[0]:.1f},{px(0, hw)[1]:.1f} L{px(48, hw)[0] + 16:.1f},{px(0, hw)[1]:.1f}", "",
           "stroke:var(--muted);stroke-width:1;stroke-dasharray:2 3")
    f.text(px(-48, top)[0], px(0, top)[1] - 8, "Cut: Cut size ± [m], every [m], up to [m] over the highest wire",
           "sm")
    f.text(px(-48, 0)[0], Y0 + 44, "(not to scale across and up: the profile drawn 4 times higher)", "lab")
    # right: plan
    ox, oy = 500.0, 70.0
    f.text(ox, oy, "In plan", "")
    ax0, ax1, ay = ox + 20, ox + 210, oy + 160
    f.add(f'<rect x="{ax0:.1f}" y="{ay - 60:.1f}" width="{ax1 - ax0:.1f}" height="120" class="band"/>')
    f.text(ax0 + 4, ay - 66, "Volume size ± [m], every [m]", "sm")
    f.poly([(ax0 - 20, ay), (ax1 + 20, ay)], "wire")
    for x in (ax0, ax1):
        f.ring(x, ay, 6, "ink", 2)
    lx = ax0 + 0.56 * (ax1 - ax0)
    f.poly([(lx, ay - 52), (lx, ay + 52)], "acc")
    f.text(lx + 4, ay + 66, "profile at the", "sm")
    f.text(lx + 4, ay + 80, "lowest point", "sm")
    cx = ax0 + 0.30 * (ax1 - ax0)
    f.poly([(cx, ay - 52), (cx, ay + 52)], "", "stroke:var(--wire3);stroke-width:1.8;stroke-dasharray:5 4")
    f.text(cx - 4, ay + 66, "cut at a", "e sm")
    f.text(cx - 4, ay + 80, "station", "e sm")
    f.text(ax0 - 10, ay + 108, "In the span table: the Profile,", "lab")
    f.text(ax0 - 10, ay + 124, "2D cuts at (+ station) and Volume", "lab")
    f.text(ax0 - 10, ay + 140, "columns", "lab")
    return f


# -------------------------------------------------------------------------------------
# 2. Where along a span: the profiles' and cuts' places; the 2D wires' heights
# -------------------------------------------------------------------------------------
def fields_stations():
    f = Fig("fields-stations", 760, 400, "Where along a span",
            "A span between two structures on sloping ground, its lowest phase conductor sagging: "
            "its lowest point lies off the middle of the span towards the lower structure. The "
            "profiles are taken at the span's lowest point by default, or beside its structures a "
            "distance into the span, or at a place 0 to 1 along one span. Cuts are asked at "
            "mid-span, at the lowest point or a distance from the first structure. The 2D-only "
            "method takes the wires where they cross the profile; the magnetic field's option "
            "takes the span's mean height instead, higher than at the lowest point.")
    f.text(20, 26, "Where along a span: the profiles and cuts asked, and the wires' height in 2D", "t")
    A, B = (90.0, 110.0), (650.0, 170.0)
    sag = 120.0
    curve = tf.parab(*A, *B, sag, 80)
    # ground
    g0, g1 = (40.0, 300.0), (720.0, 350.0)
    f.poly([g0, g1, (720, 370), (40, 370)], "fi", close=True)
    f.poly([g0, g1], "gnd")
    gy = lambda x: g0[1] + (g1[1] - g0[1]) * (x - g0[0]) / (g1[0] - g0[0])
    for (x, y) in (A, B):
        f.path(f"M{x},{gy(x):.1f} L{x},{y - 8}", "", "stroke:var(--muted);stroke-width:3")
    f.poly(curve, "wire")
    # the lowest point: largest y on screen
    low = max(curve, key=lambda p: p[1])
    mid = ((A[0] + B[0]) / 2, None)
    mid_y = min(curve, key=lambda p: abs(p[0] - mid[0]))[1]
    # profile at the lowest point
    f.poly([(low[0], low[1] + 6), (low[0], gy(low[0]))], "acc")
    f.dot(low[0], low[1], 4, "acc")
    f.text(low[0] + 6, gy(low[0]) - 30, "lowest point:", "sm")
    f.text(low[0] + 6, gy(low[0]) - 16, "the profiles' default", "sm")
    # mid-span
    f.poly([(mid[0], mid_y + 6), (mid[0], gy(mid[0]))], "", "stroke:var(--wire3);stroke-width:1.6;stroke-dasharray:5 4")
    f.text(mid[0] - 6, gy(mid[0]) - 44, "cut at mid-span", "e sm")
    # beside the structures
    d = 70
    for x in (A[0] + d, B[0] - d):
        y = min(curve, key=lambda p: abs(p[0] - x))[1]
        f.poly([(x, y + 6), (x, gy(x))], "", "stroke:var(--acc);stroke-width:1.4;stroke-dasharray:2 3")
    f.hdim2(A[0], A[0] + d, gy(A[0] + d) - 70, "d", above=True, cls="sm")
    f.text(A[0] + d + 6, gy(A[0] + d) - 8, "beside its structures: d into the span", "sm")
    # one span at a place 0–1
    f.text(A[0], A[1] - 20, "0", "c sm")
    f.text(B[0], B[1] - 20, "1", "c sm")
    f.text((A[0] + B[0]) / 2, 70, "one span: its lowest point, or a place 0–1 along it from its first structure", "c sm")
    # 2D heights: the wires where they cross, the mean height
    mean = sum(p[1] - (A[1] + (B[1] - A[1]) * (p[0] - A[0]) / (B[0] - A[0])) for p in curve) / len(curve)
    chord_low = A[1] + (B[1] - A[1]) * (low[0] - A[0]) / (B[0] - A[0])
    mean_y = chord_low + mean
    f.path(f"M{low[0] - 60:.1f},{mean_y:.1f} L{low[0] + 60:.1f},{mean_y:.1f}", "", "stroke:var(--wire2);stroke-width:1.8;stroke-dasharray:6 4")
    f.add(f'<path class="ldr" d="M{low[0] + 60:.1f},{mean_y:.1f} L{low[0] + 90:.1f},{mean_y - 60:.1f}"/>')
    f.text(low[0] + 94, mean_y - 72, "the span's mean height", "sm")
    f.text(low[0] + 94, mean_y - 57, "(2D option, magnetic):", "sm")
    f.text(low[0] + 94, mean_y - 42, "higher, a lower field", "sm")
    f.text(20, 392, "2D only: each wire where it crosses the profile — at the lowest point the lowest, the largest field.", "lab")
    return f


# -------------------------------------------------------------------------------------
# 3. The height above the ground
# -------------------------------------------------------------------------------------
def fields_height():
    f = Fig("fields-height", 760, 445, "The profile's height above the ground",
            "Computed for the invented double circuit (2D, level ground): the electric field "
            "and the magnetic flux density across the line at 1 m, 1.5 m and 2 m above the "
            "ground. Higher points lie nearer the wires: both fields grow under the line; far "
            "from it the heights hardly differ.")
    f.text(20, 26, "at h [m] above the ground: nearer the wires, a higher field", "t")
    cond = line()
    q = charges(cond)
    xs = xs_across(50, 1)
    heights = ((1.0, "wire", False), (1.5, "acc", True), (2.0, "wire3", False))
    pe = Plot(f, 70, 60, 290, 230, (-50, 50), (0, 3))
    pe.ticks([-50, -25, 0, 25, 50], [0, 1, 2, 3])
    pb = Plot(f, 440, 60, 290, 230, (-50, 50), (0, 8))
    pb.ticks([-50, -25, 0, 25, 50], [0, 2, 4, 6, 8])
    peaks = []
    for h, col, dash in heights:
        e = profile(lambda x: e_field(cond, q, x, h), xs)
        b = profile(lambda x: b_field(cond, x, h), xs)
        pe.curve(e, col, 2, dash)
        pb.curve(b, col, 2, dash)
        peaks.append((h, max(v for _, v in e), max(v for _, v in b)))
    f.text(70, 52, "E kV/m", "sm")
    f.text(440, 52, "B µT", "sm")
    f.text(215, 322, "m from the axis", "c sm")
    f.text(585, 322, "m from the axis", "c sm")
    pe.key(90, 350, [(c, f"{h:g} m: largest {pk:.2f} kV/m", d) for (h, c, d), (_, pk, _) in zip(heights, peaks)])
    pb.key(460, 350, [(c, f"{h:g} m: {pk:.1f} µT", d) for (h, c, d), (_, _, pk) in zip(heights, peaks)])
    f.text(20, 418, f"Invented double circuit (reversed phases), lowest phase {H_LOW:g} m above level "
           f"ground, {U_KV:g} kV, {AMPS:g} A;", "lab")
    f.text(20, 434, "2D, computed by tools/field_figures.py.", "lab")
    return f


# -------------------------------------------------------------------------------------
# 4. The wires' height (the weather case, Max sag) — the clearance
# -------------------------------------------------------------------------------------
def fields_clearance():
    f = Fig("fields-clearance", 760, 360, "The wires' height: the weather case",
            "Computed for the invented double circuit (2D, level ground): the largest electric "
            "field and magnetic flux density 1 m above the ground against the lowest phase's "
            "height. The weather case and the calculation (Wires by, e.g. Max sag) set where the "
            "wires hang: lower wires, a higher field under the line.")
    f.text(20, 26, "Weather case, Wires by: the lower the wires hang, the higher the field below", "t")
    hs = [10 + 0.5 * i for i in range(31)]
    es, bs = [], []
    for hl in hs:
        cond = line(h_low=hl)
        q = charges(cond)
        xs = xs_across(30, 1)
        es.append((hl, max(e_field(cond, q, x, 1.0) for x in xs)))
        bs.append((hl, max(b_field(cond, x, 1.0) for x in xs)))
    pe = Plot(f, 70, 60, 290, 230, (10, 25), (0, 6))
    pe.ticks([10, 15, 20, 25], [0, 2, 4, 6])
    pe.curve(es, "wire", 2.2)
    pb = Plot(f, 440, 60, 290, 230, (10, 25), (0, 15))
    pb.ticks([10, 15, 20, 25], [0, 5, 10, 15])
    pb.curve(bs, "acc", 2.2)
    f.text(70, 52, "largest E kV/m at 1 m", "sm")
    f.text(440, 52, "largest B µT at 1 m", "sm")
    f.text(215, 320, "lowest phase above the ground, m", "c sm")
    f.text(585, 320, "lowest phase above the ground, m", "c sm")
    e15 = dict(es)[15.0]
    e12 = dict(es)[12.0]
    f.text(350, 90, f"12 m: {e12:.1f} kV/m, 15 m: {e15:.1f} kV/m", "e sm")
    b15 = dict(bs)[15.0]
    b12 = dict(bs)[12.0]
    f.text(720, 90, f"12 m: {b12:.1f} µT, 15 m: {b15:.1f} µT", "e sm")
    f.text(20, 346, f"Invented double circuit (reversed phases), {U_KV:g} kV, {AMPS:g} A per phase; "
           "2D, computed by tools/field_figures.py.", "lab")
    return f


# -------------------------------------------------------------------------------------
# 5. The phase arrangement, the load flow and a circuit voltage-free
# -------------------------------------------------------------------------------------
def fields_phasing():
    f = Fig("fields-phasing", 760, 450, "The phase arrangement and a circuit voltage-free",
            "Computed for the invented double circuit (2D, level ground, 1 m above it). The right "
            "circuit's phases alike to the left's (L1, L2, L3 from the bottom up on both sides) "
            "or reversed (L3, L2, L1 on the right): reversed, the two circuits' fields partly "
            "cancel away from the line, both the magnetic and, with both circuits at voltage, "
            "the electric field. With the right circuit voltage-free (earthed), the left "
            "circuit's electric field is no longer compensated: higher than with both at voltage.")
    f.text(20, 26, "The line's phase arrangement (and load flow), and one circuit voltage-free", "t")
    xs = xs_across(60, 1)
    alike = line(arrangement="alike")
    rev = line(arrangement="reversed")
    free = line(arrangement="reversed", free_right=True)
    qa, qr, qf = charges(alike), charges(rev), charges(free)
    pb = Plot(f, 70, 70, 290, 230, (-60, 60), (0, 10))
    pb.ticks([-60, -30, 0, 30, 60], [0, 2, 4, 6, 8, 10])
    pb.curve(profile(lambda x: b_field(alike, x, 1.0), xs), "wire", 2)
    pb.curve(profile(lambda x: b_field(rev, x, 1.0), xs), "acc", 2, True)
    pe = Plot(f, 440, 70, 290, 230, (-60, 60), (0, 6))
    pe.ticks([-60, -30, 0, 30, 60], [0, 2, 4, 6])
    pe.curve(profile(lambda x: e_field(alike, qa, x, 1.0), xs), "wire", 2)
    pe.curve(profile(lambda x: e_field(rev, qr, x, 1.0), xs), "acc", 2, True)
    pe.curve(profile(lambda x: e_field(free, qf, x, 1.0), xs), "wire3", 2)
    f.text(70, 62, "B µT at 1 m (both circuits along the line)", "sm")
    f.text(440, 62, "E kV/m at 1 m", "sm")
    f.text(215, 332, "m from the axis", "c sm")
    f.text(585, 332, "m from the axis", "c sm")
    b30a, b30r = b_field(alike, 30, 1.0), b_field(rev, 30, 1.0)
    pb.key(90, 358, [("wire", f"alike: {b30a:.1f} µT at 30 m", False),
                     ("acc", f"reversed: {b30r:.1f} µT at 30 m", True)])
    ea = max(e_field(alike, qa, x, 1.0) for x in xs)
    er = max(e_field(rev, qr, x, 1.0) for x in xs)
    ef = max(e_field(free, qf, x, 1.0) for x in xs)
    pe.key(460, 358, [("wire", f"alike: largest {ea:.2f}", False),
                     ("acc", f"reversed: {er:.2f}", True),
                     ("wire3", f"reversed, right free: {ef:.2f}", False)])
    # the arrangement sketch
    sx, sy = 20, 420
    f.text(sx, sy, "alike: L1 L2 L3 | L1 L2 L3 (bottom up)    reversed: L1 L2 L3 | L3 L2 L1    "
           "against the line: every phase of a circuit turned by 180°", "lab")
    f.text(sx, sy + 18, f"Invented double circuit, lowest phase {H_LOW:g} m, {U_KV:g} kV, {AMPS:g} A "
           "per phase; 2D, computed by tools/field_figures.py.", "lab")
    return f


# -------------------------------------------------------------------------------------
# 6. A bundle as one equivalent wire
# -------------------------------------------------------------------------------------
def fields_bundle():
    n, r, s = 4, 0.016, 0.45
    big = s / (2 * math.sin(math.pi / n))
    req = r_eq(n, r, s)
    # the field of the bundle's subconductors against one wire at its centre (same total
    # charge, one wire 15 m above level ground, images included), at 1 m and 5 m
    h = 15.0
    q = 1e-6

    def e_at(y, z, wires):
        ey = ez = 0.0
        for (cy, cz, qq) in wires:
            for sign, zz in ((1, cz), (-1, -cz)):
                dy, dz = y - cy, z - zz
                r2 = dy * dy + dz * dz
                k = sign * qq / (2 * math.pi * EPS0 * r2)
                ey += k * dy
                ez += k * dz
        return math.hypot(ey, ez)

    subs = [(big * math.cos(math.pi / 4 + k * math.pi / 2), h + big * math.sin(math.pi / 4 + k * math.pi / 2),
             q / n) for k in range(n)]
    one = [(0.0, h, q)]
    d1 = abs(e_at(0, h - 1.0, subs) / e_at(0, h - 1.0, one) - 1) * 100
    dg = abs(e_at(0, 1.0, subs) / e_at(0, 1.0, one) - 1) * 100
    f = Fig("fields-bundle", 760, 346, "A bundle as one equivalent wire",
            "Left: a bundle of four subconductors of radius r on a circle of radius R, s apart. "
            "Right: the one wire at its centre that the electric field's charges take, of the "
            "equivalent radius (n r R^(n-1))^(1/n) and the bundle's whole charge. Away from the "
            "bundle the two give the same field; at the subconductors' surface they do not: the "
            "surface gradient is computed round every subconductor.")
    f.text(20, 26, "A bundle: one equivalent wire for the charges, every subconductor for the surface", "t")
    cx, cy, S = 170, 170, 220
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{big * S:.1f}" style="fill:none;stroke:var(--muted);'
          'stroke-width:1;stroke-dasharray:4 3"/>')
    pts = []
    for k in range(n):
        a = math.pi / 4 + k * math.pi / 2
        x, y = cx + big * S * math.cos(a), cy - big * S * math.sin(a)
        pts.append((x, y))
        f.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r * S * 2:.1f}" style="fill:var(--wire);stroke:none"/>')
    f.hdim2(pts[1][0], pts[0][0], pts[0][1] - 18, "s", above=True, cls="sm")
    f.arrow(cx, cy, pts[3][0] - 4, pts[3][1] - 4, "muted", 1.1, 7)
    f.text((cx + pts[3][0]) / 2 + 8, (cy + pts[3][1]) / 2 - 2, "R", "sm")
    f.text(cx, cy + big * S + 40, f"n = {n}, r = {r * 1000:g} mm, s = {s:g} m", "c sm")
    ox = 420
    f.add(f'<circle cx="{ox + 80}" cy="{cy}" r="{req * S:.1f}" style="fill:var(--wire);fill-opacity:.35;'
          'stroke:var(--wire);stroke-width:1.6"/>')
    f.text(ox + 80, cy + req * S + 22, f"r_eq = (n r R^{{n−1}})^{{1/n}} = {req * 1000:.0f} mm", "c sm")
    f.text(ox, 70, "For the charges (q = P⁻¹ V): one wire,", "")
    f.text(ox, 88, "the bundle's whole charge at its centre", "lab")
    f.text(ox, 262, "The bundle 15 m up, the same charge:", "lab")
    small = "under 0.001 %" if dg < 0.001 else f"{dg:.3f} %"
    f.text(ox, 278, f"1 m below it the two differ by {d1:.2f} %,", "lab")
    f.text(ox, 294, f"1 m above the ground by {small}.", "lab")
    f.text(ox, 316, "At the surface they differ: the surface gradient takes", "lab")
    f.text(ox, 332, "every subconductor (a charge simulation round each).", "lab")
    return f


# -------------------------------------------------------------------------------------
# 7. The limit, the margin and the limit line
# -------------------------------------------------------------------------------------
def fields_limit():
    f = Fig("fields-limit", 760, 360, "The limit, the margin and the limit line",
            "A profile of the magnetic flux density across the line with a limit given: the "
            "dashed limit, the margin at a point (the limit minus the value; negative where the "
            "value is above the limit), and the limit line, the stretch of the profile where the "
            "value is at or above the limit, from its left to its right end. Computed for the "
            "invented double circuit, alike phases, 1 m above level ground.")
    f.text(20, 26, "Limit [kV/m] or [µT]: the margin at every point, the limit line on a profile (magnetic)", "t")
    cond = line(arrangement="alike")
    xs = xs_across(100, 0.5)
    b = profile(lambda x: b_field(cond, x, 1.0), xs)
    limit = 3.0
    p = Plot(f, 80, 60, 600, 230, (-100, 100), (0, 10))
    p.ticks([-100, -50, 0, 50, 100], [0, 2, 4, 6, 8, 10])
    p.curve(b, "wire", 2.2)
    X0, Y = p.px(-100, limit)
    X1, _ = p.px(100, limit)
    f.add(f'<path style="stroke:var(--acc);stroke-width:1.6;stroke-dasharray:6 4" d="M{X0},{Y:.1f} L{X1},{Y:.1f}"/>')
    f.text(X1 - 4, Y - 6, f"limit {limit:g} µT", "e sm")
    above = [x for x, v in b if v >= limit]
    left, right = min(above), max(above)
    a, _ = p.px(left, 0)
    c, _ = p.px(right, 0)
    f.hdim2(a, c, p.y + p.h - 18, f"limit line {left:.1f} … {right:.1f} m".replace("-", "−"), above=True, cls="sm")
    for x in (a, c):
        f.add(f'<path style="stroke:var(--acc);stroke-width:1;stroke-dasharray:2 3" d="M{x:.1f},{p.y} L{x:.1f},{p.y + p.h}"/>')
    xm = 60.0
    vm = b_field(cond, xm, 1.0)
    pa = p.px(xm, vm)
    pl = p.px(xm, limit)
    f.arrow(pa[0], pa[1], pl[0], pl[1] + 2, "wire3", 1.4, 7)
    f.text(pa[0] + 8, (pa[1] + pl[1]) / 2 + 4, f"margin at {xm:g} m: {limit:g} − {vm:.1f} = {limit - vm:.1f} µT", "sm")
    f.text(380, 320, "m from the axis", "c sm")
    f.text(80, 52, "B µT at 1 m", "sm")
    f.text(20, 346, "A margin below zero is red in the tables; a limit line reaching the profile's end "
           "says (beyond): widen the profile.", "lab")
    return f


# -------------------------------------------------------------------------------------
# 8. Balanced currents and a net current far from the line
# -------------------------------------------------------------------------------------
def fields_net_current():
    I, s = 1000.0, 8.0
    flat = [(-s, 15.0, 0, 0, I * cmath.exp(1j * math.radians(0))),
            (0.0, 15.0, 0, 0, I * cmath.exp(1j * math.radians(-120))),
            (s, 15.0, 0, 0, I * cmath.exp(1j * math.radians(120)))]
    unbal = [(y, z, r, v, a * (1.05 if k == 0 else 1.0)) for k, (y, z, r, v, a) in enumerate(flat)]
    ds = [10 * 1.12 ** i for i in range(61)]
    bal = [(d, b_field(flat, d, 1.0)) for d in ds]
    unb = [(d, b_field(unbal, d, 1.0)) for d in ds]
    net = abs(sum(c[4] for c in unbal))
    dstar = math.sqrt(3) * I * s / net
    f = Fig("fields-net-current", 760, 380, "Balanced currents and a net current far from the line",
            "Computed: the magnetic flux density 1 m above the ground against the distance from a "
            "flat circuit of 8 m phase spacing, 1000 A per phase, balanced (falling off as one over "
            "the distance squared) and with 5 % more current in one phase (a net current of 50 A, "
            "falling off as one over the distance): beyond a few hundred metres the net current "
            "governs. Balanced input holds no net current.")
    f.text(20, 26, "Currents per phase: a net current governs far from the line (balanced: none)", "t")
    p = Plot(f, 90, 60, 560, 250, (10, 10000), (1e-4, 100), log=True)
    p.ticks([10, 100, 1000, 10000], [1e-4, 1e-3, 1e-2, 1e-1, 1, 10, 100], "{:g} m", "{:g}")
    p.curve(bal, "wire", 2.2)
    p.curve(unb, "acc", 2.2, True)
    p.curve([(d, 0.2 * net / math.hypot(d, 14.0)) for d in ds], "muted", 1.2, True)
    p.curve([(d, math.sqrt(3) * 0.2 * I * s / (d * d)) for d in ds if d > 60], "muted", 1.2, True)
    X, _ = p.px(dstar, 1e-4)
    f.add(f'<path style="stroke:var(--muted);stroke-width:1;stroke-dasharray:2 3" d="M{X:.1f},{p.y} L{X:.1f},{p.y + p.h}"/>')
    f.text(X + 4, p.y + 16, f"d* = √3 I s ⁄ I_{{n}} ≈ {dstar:.0f} m", "sm")
    p.key(400, 150, [("wire", "balanced, 1000 A", False),
                     ("acc", f"one phase +5 %: net current {net:.0f} A", True),
                     ("muted", "far-field forms: √3 μ_{0} I s ⁄ (2π d²), μ_{0} I_{n} ⁄ (2π d)", True)])
    f.text(90, 52, "B µT (log)", "sm")
    f.text(370, 340, "distance from the axis (log)", "c sm")
    f.text(20, 366, "Flat circuit 15 m above level ground, free space; computed by tools/field_figures.py.",
           "lab")
    return f


FIGURES = [fields_where, fields_stations, fields_height, fields_clearance, fields_phasing,
           fields_bundle, fields_limit, fields_net_current]


def main(argv):
    out = "docs/images/fields"
    theme = None
    args = list(argv)
    fit = None
    if "--fit" in args:
        i = args.index("--fit")
        fit = int(args[i + 1])
        del args[i:i + 2]
    if "--theme" in args:
        i = args.index("--theme")
        theme = args[i + 1]
        del args[i:i + 2]
    if args:
        out = args[0]
    os.makedirs(out, exist_ok=True)
    for make in FIGURES:
        fig = make()
        with open(os.path.join(out, fig.name + ".svg"), "w", encoding="utf-8") as fh:
            fh.write(fig.svg(theme, fit))
    print(f"{len(FIGURES)} drawings written to {out}")


if __name__ == "__main__":
    main(sys.argv[1:])
