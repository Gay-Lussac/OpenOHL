#!/usr/bin/env python3
"""Write the theory manual's drawings (docs/images/theory/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/theory_figures.py            # writes docs/images/theory/
    python3 -I tools/theory_figures.py OUT --theme light|dark [--fit 760]
                                                   # copies with one palette forced and
                                                   # at most 760 px wide (to look at both,
                                                   # e.g. as PNG with `qlmanage -t`)

The drawings are invented sketches (no real line), schematic and not to scale
unless a page's own numbers are drawn. Palette, style and helpers are the
glossary's (tools/glossary_figures.py): colours as CSS custom properties
switched by `prefers-color-scheme`, every drawing paints its own background,
system fonts only, nothing external loaded. Labels use the theory pages' own
terms and symbols: after a change of a page, change them here and run the
script again.
"""

import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glossary_figures as gf  # noqa: E402  (the glossary's palette, style and helpers)

EXTRA = (
    "<style>"
    ".fw{fill:var(--wire);fill-opacity:.16;stroke:none}"
    ".fa{fill:var(--acc);fill-opacity:.14;stroke:none}"
    ".f2{fill:var(--wire2);fill-opacity:.16;stroke:none}"
    ".f3{fill:var(--wire3);fill-opacity:.16;stroke:none}"
    ".fi{fill:var(--ink);fill-opacity:.10;stroke:none}"
    ".gnd{stroke:var(--muted);stroke-width:1.6;fill:none}"
    ".acc{stroke:var(--acc);stroke-width:1.8;fill:none}"
    ".w2l{stroke:var(--wire2);stroke-width:1.8;fill:none}"
    ".w3l{stroke:var(--wire3);stroke-width:1.8;fill:none}"
    ".inkl{stroke:var(--ink);stroke-width:1.4;fill:none}"
    ".ds{stroke-dasharray:5 4}"
    ".dt{stroke-dasharray:2 3}"
    ".i{font-style:italic}"
    ".sm{font-size:11px}"
    "</style>"
)

STROKE = {"ink": "--ink", "muted": "--muted", "acc": "--acc", "wire": "--wire",
          "wire2": "--wire2", "wire3": "--wire3"}


def rich(s):
    """Plain text with `_{sub}` and `^{sup}` made into tspans; &, <, > escaped."""
    s = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    out, i, shift = [], 0, 0
    while i < len(s):
        if s[i] in "_^" and i + 1 < len(s) and s[i + 1] == "{":
            j = s.index("}", i)
            dy = 4 if s[i] == "_" else -6
            out.append(f'<tspan dy="{dy - shift}" style="font-size:78%">{s[i + 2:j]}</tspan>')
            shift = dy
            i = j + 1
            continue
        k = i
        while k < len(s) and not (s[k] in "_^" and k + 1 < len(s) and s[k + 1] == "{"):
            k += 1
        chunk = s[i:k]
        if shift:
            out.append(f'<tspan dx="1.5" dy="{-shift}">{chunk}</tspan>')
            shift = 0
        else:
            out.append(chunk)
        i = k
    return "".join(out)


class Fig(gf.Fig):
    def text(self, x, y, s, cls=""):
        c = f' class="{cls}"' if cls else ""
        self.add(f'<text x="{x:.1f}" y="{y:.1f}"{c}>{rich(s)}</text>')

    def svg(self, theme, fit=None):
        return super().svg(theme, fit).replace("</style>", "</style>" + EXTRA, 1)

    def path(self, d, cls="", style=""):
        c = f' class="{cls}"' if cls else ""
        st = f' style="{style}"' if style else ""
        self.add(f'<path{c}{st} d="{d}"/>')

    def poly(self, pts, cls="", style="", close=False):
        d = "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in pts) + (" Z" if close else "")
        self.path(d, cls, style)

    def arrow(self, x0, y0, x1, y1, col="ink", w=1.6, head=8.0, both=False, dash=False):
        """A straight arrow from (x0, y0) to (x1, y1), its head(s) filled."""
        a = math.atan2(y1 - y0, x1 - x0)
        ca, sa = math.cos(a), math.sin(a)
        sx, sy = (x0 + head * 0.7 * ca, y0 + head * 0.7 * sa) if both else (x0, y0)
        ex, ey = x1 - head * 0.7 * ca, y1 - head * 0.7 * sa
        ds = ";stroke-dasharray:5 4" if dash else ""
        self.add(f'<path style="stroke:var({STROKE[col]});stroke-width:{w};fill:none{ds}" '
                 f'd="M{sx:.1f},{sy:.1f} L{ex:.1f},{ey:.1f}"/>')
        heads = [(x1, y1, a)] + ([(x0, y0, a + math.pi)] if both else [])
        for hx, hy, b in heads:
            cb, sb = math.cos(b), math.sin(b)
            p1 = (hx - head * cb + head * 0.42 * sb, hy - head * sb - head * 0.42 * cb)
            p2 = (hx - head * cb - head * 0.42 * sb, hy - head * sb + head * 0.42 * cb)
            self.add(f'<path style="fill:var({STROKE[col]});stroke:none" d="M{hx:.1f},{hy:.1f} '
                     f'L{p1[0]:.1f},{p1[1]:.1f} L{p2[0]:.1f},{p2[1]:.1f} Z"/>')

    def dot(self, x, y, r=3.5, col="ink"):
        self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" style="fill:var({STROKE[col]});stroke:none"/>')

    def ring(self, x, y, r=5, col="wire", w=2.2):
        self.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{r}" '
                 f'style="fill:var(--bg);stroke:var({STROKE[col]});stroke-width:{w}"/>')

    def arc(self, cx, cy, r, a0, a1, cls="thin", style="", n=40):
        """An arc about (cx, cy), angles in degrees as on screen (0 = +x, clockwise)."""
        self.poly(arc_pts(cx, cy, r, a0, a1, n), cls, style)

    def vdim2(self, x, y0, y1, s, left=False, cls=""):
        """A vertical dimension with arrowheads at both ends and its text beside it."""
        self.arrow(x, y0, x, y1, "muted", 1.1, 7, both=True)
        self.text(x + (-7 if left else 7), (y0 + y1) / 2 + 4, s, ("e " + cls if left else cls).strip())

    def hdim2(self, x0, x1, y, s, above=True, cls=""):
        self.arrow(x0, y, x1, y, "muted", 1.1, 7, both=True)
        self.text((x0 + x1) / 2, y - 6 if above else y + 15, s, ("c " + cls).strip())


def arc_pts(cx, cy, r, a0, a1, n=40):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * k / n)),
             cy + r * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]


def pol(cx, cy, rho, phi):
    """A point at radius rho and angle phi (degrees) from the downward vertical, positive to
    the right, about (cx, cy) on screen: the swing angle convention of the theory pages."""
    p = math.radians(phi)
    return cx + rho * math.sin(p), cy + rho * math.cos(p)


def band_pts(cx, cy, r, R, pl, pr, n=48):
    """The outline of the annular sector from radius r to R between angles pl and pr."""
    outer = [pol(cx, cy, R, pl + (pr - pl) * k / n) for k in range(n + 1)]
    inner = [pol(cx, cy, r, pr - (pr - pl) * k / n) for k in range(n + 1)]
    return outer + inner


def parab(x0, y0, x1, y1, sag, n=40):
    return [(x0 + (x1 - x0) * k / n, y0 + (y1 - y0) * k / n + 4 * sag * (k / n) * (1 - k / n))
            for k in range(n + 1)]


def catmull(pts, n=20):
    """A Catmull-Rom curve through the points (the end tangents along the first and last
    chords), `n` samples a piece."""
    ext = [pts[0]] + list(pts) + [pts[-1]]
    out = [pts[0]]
    for i in range(1, len(ext) - 2):
        p0, p1, p2, p3 = ext[i - 1], ext[i], ext[i + 1], ext[i + 2]
        for k in range(1, n + 1):
            t = k / n
            out.append(tuple(0.5 * (2 * p1[j] + (-p0[j] + p2[j]) * t
                                    + (2 * p0[j] - 5 * p1[j] + 4 * p2[j] - p3[j]) * t * t
                                    + (-p0[j] + 3 * p1[j] - 3 * p2[j] + p3[j]) * t ** 3)
                             for j in (0, 1)))
    return out


def resample(pts, n):
    """`n` + 1 points at equal arc lengths along a polyline."""
    d = [0.0]
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        d.append(d[-1] + math.hypot(x1 - x0, y1 - y0))
    out, j = [], 0
    for k in range(n + 1):
        s = d[-1] * k / n
        while j < len(d) - 2 and d[j + 1] < s:
            j += 1
        t = (s - d[j]) / max(d[j + 1] - d[j], 1e-12)
        out.append((pts[j][0] + t * (pts[j + 1][0] - pts[j][0]), pts[j][1] + t * (pts[j + 1][1] - pts[j][1])))
    return out


def ground(f, x0, x1, y, cls="gnd"):
    f.path(f"M{x0},{y} L{x1},{y}", cls)


# =====================================================================================
# Sag-tension
# =====================================================================================
def catenary_span():
    f = Fig("catenary-span", 760, 430, "One span: the catenary and its quantities",
            "An inclined span from the left support at (0, 0) to the right one at (S, h): the "
            "chord, the low point at x_m, the point x* where the wire is parallel to the chord "
            "and the sag there, the horizontal tension H at the low point and the support "
            "tensions T_A and T_B along the wire.")
    f.text(20, 26, "One span: the catenary and its quantities", "t")
    S, h, C = 560.0, 110.0, 420.0
    x0, y0 = 90.0, 300.0
    a = S / (2 * C)
    xm = S / 2 - C * math.asinh(h / (2 * C * math.sinh(a)))

    def y(x):
        return 2 * C * math.sinh((x - 2 * xm) / (2 * C)) * math.sinh(x / (2 * C))

    def P(x):
        return x0 + x, y0 - y(x)

    g = 385
    ground(f, 40, 720, g)
    f.path(f"M{x0},{g} L{x0},{y0} M{x0 + S},{g} L{x0 + S},{y0 - h}", "st")
    f.path(f"M{x0},{y0} L{x0 + S},{y0 - h}", "thin ds")
    f.poly([P(S * k / 80) for k in range(81)], "wire")
    f.add(f'<circle class="ap" cx="{x0}" cy="{y0}" r="4.5"/>')
    f.add(f'<circle class="ap" cx="{x0 + S}" cy="{y0 - h}" r="4.5"/>')
    f.text(x0 - 10, y0 + 18, "(0, 0)", "e")
    f.text(x0 + S - 12, y0 - h - 12, "(S, h)", "e")
    # low point and H
    lx, ly = P(xm)
    f.dot(lx, ly, 4)
    f.arrow(lx, ly, lx - 62, ly, "acc", 2)
    f.arrow(lx, ly, lx + 62, ly, "acc", 2)
    f.text(lx + 68, ly + 4, "H (horizontal tension)")
    f.label(lx, ly, lx - 50, ly - 30, "low point", "lab", end=True)
    # x_m and S
    f.path(f"M{lx},{ly + 6} L{lx},{g - 8}", "thin dt")
    f.hdim2(x0, lx, g - 14, "x_{m}")
    f.hdim2(x0, x0 + S, g + 26, "S")
    # x*: the wire parallel to the chord, the sag there
    xs = xm + C * math.asinh(h / S)
    sx, sy = P(xs)
    cy_ = y0 - h * xs / S
    f.path(f"M{sx},{cy_} L{sx},74", "thin dt")
    f.path(f"M{x0},{y0 - 4} L{x0},74", "thin dt")
    f.hdim2(x0, sx, 80, "x*  (wire parallel to the chord)")
    f.vdim2(sx, cy_, sy, "sag")
    tx = 40 * math.cos(math.atan(h / S))
    f.path(f"M{sx - tx},{sy + 40 * h / S * math.cos(math.atan(h / S))} "
           f"L{sx + tx},{sy - 40 * h / S * math.cos(math.atan(h / S))}", "thin ds")
    # h
    f.path(f"M{x0 + S + 6},{y0} L{x0 + S + 50},{y0}", "thin dt")
    f.vdim2(x0 + S + 40, y0, y0 - h, "h")
    # chord angle
    f.arc(x0, y0, 80, -math.degrees(math.atan(h / S)), 0, "thin")
    f.path(f"M{x0},{y0} L{x0 + 95},{y0}", "thin dt")
    f.text(x0 + 86, y0 - 5, "θ")
    f.text(x0 + 150, y0 - 52, "chord", "lab")
    # support tensions along the wire
    for x, name, sgn in ((0.0, "T_{A}", -1), (S, "T_{B}", 1)):
        sl = math.sinh((x - xm) / C)
        n = math.hypot(1, sl)
        ux, uy = sgn / n, -sgn * sl / n
        px, py = P(x)
        f.arrow(px, py, px + 58 * ux, py + 58 * uy, "acc", 2)
        f.text(px + 64 * ux + (6 if sgn > 0 else -6), py + 58 * uy + 4, name, "" if sgn > 0 else "e")
    # the load per unit wire length
    for t in (0.74, 0.85):
        px, py = P(S * t)
        f.arrow(px, py + 4, px, py + 30, "wire", 1.4, 6)
    px, py = P(S * 0.74)
    f.text(px + 8, py + 30, "w per unit wire length", "lab")
    f.text(20, 424, "C = H/w;  T(x) = H cosh((x − x_{m})/C);  T_{B} − T_{A} = w h", "lab")
    return f


def weather_loads():
    f = Fig("weather-loads", 760, 350, "Ice, wind and the resultant load",
            "Left: the conductor of diameter d with radial ice of thickness t, the wind "
            "pressure q on the iced diameter. Right: the vertical load of the conductor and the "
            "ice, the horizontal wind load, their resultant and the angle the plane swings by.")
    f.text(20, 26, "Weather loads on a wire: ice, wind, the resultant", "t")
    cx, cy = 200, 175
    rd, rt = 38, 64
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{rt}" class="fa" style="stroke:var(--acc);stroke-width:1.4"/>')
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{rd}" style="fill:var(--fill);stroke:var(--wire);stroke-width:2.5"/>')
    f.hdim2(cx - rd, cx + rd, cy + 4, "d")
    f.path(f"M{cx - rt},{cy - rt - 20} L{cx - rt},{cy - 4} M{cx + rt},{cy - rt - 20} L{cx + rt},{cy - 4}",
           "thin dt")
    f.hdim2(cx - rt, cx + rt, cy - rt - 12, "d + 2t")
    f.vdim2(cx + 92, cy + rd, cy + rt, "t", cls="")
    f.path(f"M{cx},{cy + rd} L{cx + 96},{cy + rd} M{cx},{cy + rt} L{cx + 96},{cy + rt}", "thin dt")
    f.label(cx - 40, cy + 48, cx - 30, cy + 112, "radial ice, density ρ_{i}", end=False)
    for k in range(5):
        yy = cy - 48 + 24 * k
        f.arrow(cx - 150, yy, cx - rt - 14, yy, "acc", 1.6, 7)
    f.text(cx - 150, cy + 76, "wind pressure q")
    f.text(20, 336, "w_{i} = ρ_{i} g (π/4)[(d + 2t)² − d²];   w_{h} = q (d + 2t)", "lab")
    # the vector triangle
    ox, oy = 470, 70
    wv, wh = 190, 120
    f.arrow(ox, oy, ox, oy + wv, "wire", 2.2, 9)
    f.arrow(ox, oy + wv, ox + wh, oy + wv, "acc", 2.2, 9)
    f.arrow(ox, oy, ox + wh, oy + wv, "ink", 2.4, 10)
    f.text(ox - 10, oy + wv / 2, "w_{v} = w_{c} + w_{i}", "e")
    f.text(ox - 10, oy + wv / 2 + 17, "(conductor and ice)", "e lab")
    f.text(ox + wh / 2, oy + wv + 22, "w_{h}", "c")
    f.text(ox + wh / 2 + 22, oy + wv / 2 - 4, "√((w_{c} + w_{i})² + w_{h}²)")
    a = math.degrees(math.atan2(wv, wh))
    f.arc(ox, oy, 52, 90, a, "thin")
    f.text(ox - 10, oy + 40, "arctan(w_{h}/w_{v})", "e lab")
    f.text(ox + wh / 2, oy + wv + 46, "the resultant's plane: swung by arctan(w_{h}/w_{v})", "c lab")
    return f


def wind_angles():
    f = Fig("wind-angles", 820, 420, "The wind's direction, relative to the line",
            "Plan view of an angle structure: the line deviates by 20° at the structure; the "
            "angles are counted from the line's direction ahead, the bisector at the structure, "
            "clockwise: 0° from ahead, 90° from the right, 180° from behind, 270° from the "
            "left. A wind from 45° comes from ahead right and blows back and to the left. Each "
            "span takes the direction of its own route segment.")
    f.text(20, 26, "Where the wind comes from: θ, clockwise from ahead", "t")
    cx, cy = 250, 215
    dev = math.radians(20)
    half = dev / 2

    def sp(a, r):
        # screen point at bearing a (radians, clockwise from up) and distance r
        return cx + r * math.sin(a), cy - r * math.cos(a)

    # the route: up the page to the structure, then turned 20° right
    f.poly([sp(math.pi, 175), (cx, cy)], "inkl")
    f.poly([(cx, cy), sp(dev, 175)], "inkl")
    xb, yb = sp(math.pi, 175)
    f.text(xb, yb + 16, "route (back span)", "c lab")
    x2, y2 = sp(dev, 182)
    f.text(x2 + 6, y2 - 4, "route (span ahead)", "lab")
    # the bisector (ahead at the structure) and right
    f.arrow(cx, cy, *sp(half, 120), "acc", 1.8, 9)
    f.arrow(cx, cy, *sp(half + math.pi / 2, 120), "muted", 1.3, 8, dash=True)
    xa, ya = sp(half, 132)
    f.text(xa, ya - 4, "ahead â (bisector)", "c lab")
    xr, yr = sp(half + math.pi / 2, 128)
    f.text(xr + 4, yr + 4, "right r̂", "lab")
    # the compass of θ
    R = 92
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{R}" class="thin dt" style="fill:none"/>')
    for deg, name in [(0, "0° from ahead"), (90, "90° from the right"),
                      (180, "180° from behind"), (270, "270° from the left")]:
        a = half + math.radians(deg)
        x0, y0 = sp(a, R - 6)
        x1, y1 = sp(a, R + 6)
        f.path(f"M{x0:.1f},{y0:.1f} L{x1:.1f},{y1:.1f}", "inkl")
    lx, ly = sp(half + math.pi / 2, R + 12)
    f.text(lx + 2, ly + 22, "90° from the right", "lab")
    lx, ly = sp(half + math.pi, R + 18)
    f.text(lx + 8, ly + 6, "180° from behind", "lab")
    lx, ly = sp(half + 1.5 * math.pi, R + 12)
    f.text(lx - 6, ly - 8, "270° from the left", "e lab")
    # clockwise
    f.poly(arc_pts(cx, cy, R + 30, -90 + math.degrees(half) + 8,
                   -90 + math.degrees(half) + 70, 30), "thin")
    ex, ey = arc_pts(cx, cy, R + 30, 0, -90 + math.degrees(half) + 70, 1)[-1]
    px, py = arc_pts(cx, cy, R + 30, 0, -90 + math.degrees(half) + 64, 1)[-1]
    f.arrow(px, py, ex, ey, "muted", 1.2, 7)
    # a wind from 45°: comes from ahead right, blows towards the structure
    a45 = half + math.radians(45)
    x0, y0 = sp(a45, 170)
    x1, y1 = sp(a45, 30)
    f.arrow(x0, y0, x1, y1, "wire", 2.4, 10)
    f.text(x0, y0 - 10, "wind from θ = 45°", "c")
    f.arc(cx, cy, 58, -90 + math.degrees(half), -90 + math.degrees(a45), "acc")
    tx, ty = sp(half + math.radians(22), 70)
    f.text(tx, ty, "θ", "c i")
    f.dot(cx, cy, 4.5)
    # the right panel: the rules in words
    x = 500
    for k, s in enumerate([
        "θ names where the wind comes FROM:",
        "  0° from ahead (blowing back along the line)",
        "  90° from the right (old \"right\": the across rule)",
        "  180° from behind (blowing ahead, \"forward\")",
        "  270° from the left (old \"left\": the across rule)",
        "relative to the line at each place:",
        "  a span: its route segment's direction",
        "  a structure: the bisector of its line angle",
        "no direction, 90° or 270°: the across rule —",
        "  every span the full q·D square to itself",
        "old structure angles θ_{old} (0° right, 90° ahead):",
        "  θ = 90° − θ_{old}",
    ]):
        f.text(x, 70 + 22 * k, s, "lab" if s.startswith("  ") else "")
    return f


def wind_normal():
    f = Fig("wind-normal", 800, 360, "A span at an angle to the wind",
            "A span's chord with its unit tangent t; the wind blows towards w at the angle θ to "
            "the wire. Its part normal to the wire, w_n = w − (w·t) t, of length sin θ, gives "
            "the normal force: q·D·sin θ by the projected area (the default) or q·D·sin² θ by "
            "the cross-flow principle; the friction option adds c_t·q·D·cos² θ along the wire.")
    f.text(20, 26, "The span's share of a wind at an angle θ to it", "t")
    x0, y0, x1, y1 = 30, 250, 400, 250
    f.poly([(x0, y0), (x1, y1)], "wire")
    f.dot(x0, y0, 4.5, "wire")
    f.dot(x1, y1, 4.5, "wire")
    f.text(x1, y1 - 12, "span chord, tangent t̂", "e lab")
    th = math.radians(35)
    ox, oy = 150, 250
    L = 160
    wx, wy = ox + L * math.cos(th), oy - L * math.sin(th)
    f.arrow(ox, oy, wx, wy, "ink", 2.4, 10)
    f.text(wx - 8, wy - 8, "ŵ: where the wind blows (unit)", "e")
    # along part and normal part
    ax = ox + L * math.cos(th)
    f.arrow(ox, oy + 2, ax, oy + 2, "acc", 2.0, 9)
    f.text((ox + ax) / 2, oy + 22, "(ŵ·t̂) t̂ = cos θ: along the wire", "c lab")
    f.arrow(ax, oy, ax, wy, "wire", 2.2, 9)
    f.text(ax + 8, (oy + wy) / 2, "ŵ_{n}: |ŵ_{n}| = sin θ", "")
    f.arc(ox, oy, 52, -math.degrees(th), 0, "acc")
    f.text(ox + 62, oy - 12, "θ", "i")
    x = 470
    for k, s in enumerate([
        "normal force per metre:",
        "  projected area (default):  q·D·ŵ_{n}  (q·D·sin θ)",
        "  cross-flow (option):  q·D·|ŵ_{n}|·ŵ_{n}  (q·D·sin² θ)",
        "friction (option, off by default):",
        "  c_{t}·q·D·cos² θ along t̂, with the wind",
        "an inclined span: ŵ_{n} has a vertical part",
        "  (down blowing uphill, up blowing downhill)",
    ]):
        f.text(x, 70 + 22 * k, s, "lab" if s.startswith("  ") else "")
    f.text(20, 340, "500 Pa on 30 mm, 300 m: across 4500 N; at 45° 3182 N (projected), 2250 N "
           "(cross-flow); along the wire 0 N (friction: c_{t}·4500 N)", "lab")
    return f


def transit():
    f = Fig("transit", 760, 340, "Sagging by transit",
            "A level span seen from the side: the instrument a below one support, the line of "
            "sight tangent to the wire at x_t, reaching the far support's vertical b below "
            "that support; the sag D at mid-span.")
    f.text(20, 26, "Transit (angle of sight), a level span", "t")
    x0, x1, yt, D = 110.0, 650.0, 80.0, 120.0
    a, b = 0.64 * D, 1.44 * D
    S = x1 - x0
    g = 320
    ground(f, 40, 720, g)
    f.path(f"M{x0},{g} L{x0},{yt} M{x1},{g} L{x1},{yt}", "st")
    f.path(f"M{x0},{yt} L{x1},{yt}", "thin ds")
    f.poly(parab(x0, yt, x1, yt, D, 60), "wire")
    f.vdim2((x0 + x1) / 2, yt, yt + D, "D (sag)")
    xt = x0 + S * math.sqrt(a / (4 * D))
    ytt = yt + 4 * D * ((xt - x0) / S) * (1 - (xt - x0) / S)
    f.path(f"M{x0},{yt + a} L{x1 + 30},{yt + a + (b - a) * (S + 30) / S}", "acc")
    f.add(f'<rect x="{x0 - 7}" y="{yt + a - 7}" width="14" height="14" '
          f'style="fill:var(--bg);stroke:var(--acc);stroke-width:2"/>')
    f.dot(xt, ytt, 4, "acc")
    f.add(f'<path style="fill:var(--acc);stroke:none" d="M{x1},{yt + b - 8} L{x1 + 8},{yt + b} '
          f'L{x1},{yt + b + 8} L{x1 - 8},{yt + b} Z"/>')
    f.vdim2(x0 - 26, yt, yt + a, "a", left=True)
    f.vdim2(x1 + 52, yt, yt + b, "b")
    f.path(f"M{x1 + 6},{yt + b} L{x1 + 58},{yt + b}", "thin dt")
    f.label(x0 + 8, yt + a + 4, x0 + 40, yt + a + 50, "instrument (x_{i}, z_{i})")
    f.label(xt, ytt, xt + 50, ytt + 50, "tangent point x_{t}")
    f.label(x1 - 4, yt + b + 4, x1 - 60, yt + b + 44, "target", end=True)
    f.path(f"M{xt},{ytt} L{xt},{g - 8}", "thin dt")
    f.hdim2(x0, xt, g - 14, "x_{t} = S √(a/4D)")
    f.text(20, 50, "Level span, parabola: √a + √b = 2√D; the angle of sight is arctan y′(x_{t}).", "lab")
    return f


# =====================================================================================
# Finite-element wire systems
# =====================================================================================
def catenary_element():
    f = Fig("catenary-element", 760, 340, "The elastic catenary element",
            "One span as one element from node i to node j, in the plane of the chord and the "
            "load q: the tension at node i has the components H and V_0 along the wire, at node "
            "j H and V_1 = V_0 + W, with W = w L_0 the load of the unstressed length L_0.")
    f.text(20, 26, "One span, one exact elastic catenary element", "t")
    xi, yi, xj, yj, sag = 140.0, 120.0, 610.0, 175.0, 120.0
    pts = parab(xi, yi, xj, yj, sag, 60)
    f.poly(pts, "wire")
    f.add(f'<circle class="ap" cx="{xi}" cy="{yi}" r="5"/><circle class="ap" cx="{xj}" cy="{yj}" r="5"/>')
    f.text(xi - 12, yi + 4, "node i", "e")
    f.text(xj + 12, yj + 4, "node j")

    # the tension's components along the wire, from node i towards node j
    def slope(t):
        return ((yj - yi) + 4 * sag * (1 - 2 * t)) / (xj - xi)
    for (x, y_, t, hn, vn) in ((xi, yi, 0, "H", "V_{0}"), (xj, yj, 1, "H", "V_{1} = V_{0} + W")):
        m = slope(t)
        L = 72
        ex, ey = x + L / math.hypot(1, m), y_ + L * m / math.hypot(1, m)
        bx, by = x, y_ - 46
        ex, ey = bx + (ex - x), by + (ey - y_)
        f.arrow(bx, by, ex, ey, "acc", 2.2)
        f.path(f"M{bx},{by} L{ex},{by} L{ex},{ey}", "thin ds")
        f.text((bx + ex) / 2, by + (16 if ey < by else -7), hn, "c")
        f.text(ex + 8, (by + ey) / 2 + 4, vn)
    f.text(xi + 90, yi - 34, "(H, V_{0}): the tension at node i,", "lab")
    f.text(xi + 90, yi - 19, "along the wire towards node j", "lab")
    f.text(xj - 14, yj - 30, "at node j: (H, V_{1})", "e lab")
    for t in (0.2, 0.4, 0.6, 0.8):
        x, y_ = pts[int(60 * t)]
        f.arrow(x, y_ + 6, x, y_ + 34, "wire", 1.4, 6)
    x, y_ = pts[48]
    f.text(x + 10, y_ + 34, "q per unit unstressed length (w = |q|)", "lab")
    f.text(260, 312, "unstressed length L_{0}, axial stiffness EA;  W = w L_{0}", "lab")
    # the plane's axes
    ox, oy = 60, 300
    f.arrow(ox, oy, ox + 50, oy, "muted", 1.3, 7)
    f.arrow(ox, oy, ox, oy - 50, "muted", 1.3, 7)
    f.text(ox + 54, oy + 4, "x", "lab")
    f.text(ox - 4, oy - 56, "z (opposite to the load)", "lab")
    return f


def fe_section():
    f = Fig("fe-section", 760, 345, "A section as finite elements",
            "Side view of a section: at its ends strain assemblies, a string from a fixed "
            "attachment point to a free clamp; in the middle suspension strings to free clamps; "
            "between the clamps one elastic catenary element per span.")
    f.text(20, 26, "A section in the finite-element model (side view)", "t")
    g = 305
    ground(f, 20, 740, g)
    xs = [70, 260, 470, 690]
    top = 100
    for x in xs:
        f.path(f"M{x},{g} L{x},{top - 20}", "st")
    clamps = [(xs[0] + 40, top + 6), (xs[1], top + 45), (xs[2], top + 45), (xs[3] - 40, top + 6)]
    gf.string(f, xs[0], top, *clamps[0])
    gf.string(f, xs[3], top, *clamps[3])
    gf.string(f, xs[1], top, *clamps[1])
    gf.string(f, xs[2], top, *clamps[2])
    for (x0, y0), (x1, y1) in zip(clamps, clamps[1:]):
        f.poly(parab(x0, y0, x1, y1, 70, 40), "wire")
    for x in xs:
        gf.ap(f, x, top)
    for x, y in clamps:
        gf.wp(f, x, y)
    f.label(xs[1], top, xs[1] + 60, 62, "fixed node: attachment point")
    f.label(xs[1], top + 25, xs[1] - 60, 70, "truss element: string", end=True)
    f.label(xs[2], top + 45, xs[2] + 30, 205, "free node: clamp")
    f.label(xs[0] + 20, top + 3, 110, 240, "strain assembly (free clamp)", end=False)
    f.label(xs[3] - 20, top + 3, 650, 240, "strain assembly", end=True)
    mx, my = parab(*clamps[1], *clamps[2], 70, 40)[20]
    f.text(mx, 128, "one elastic catenary element per span", "c lab")
    f.text(20, 335, "Free nodes found by Newton–Raphson in 3D; strings tension-only "
           "(unless they may take compression).", "lab")
    return f


def span_cases():
    f = Fig("span-cases", 760, 345, "A weather case per span",
            "Two spans either side of a suspension string, the left one iced: the string swings "
            "by the angle φ into the iced span, whose horizontal tension H_0 is larger than the "
            "other's H_1 by T sin φ at the clamp.")
    f.text(20, 26, "A weather case per span: one span iced, its string swings into it", "t")
    g = 305
    ground(f, 20, 740, g)
    xs = [60, 380, 700]
    for x in xs:
        f.path(f"M{x},{g} L{x},{82}", "st")
    L = 110
    phi = 14.0
    cx, cy = xs[1] - L * math.sin(math.radians(phi)), 90 + L * math.cos(math.radians(phi))
    f.path(f"M{xs[1]},90 L{xs[1]},{90 + L}", "thin ds")
    gf.string(f, xs[1], 90, cx, cy)
    f.poly(parab(xs[0], 100, cx, cy, 110, 40), "wire")
    f.poly(parab(cx, cy, xs[2], 100, 60, 40), "wire")
    for p in parab(xs[0], 100, cx, cy, 110, 40)[4:-3:4]:
        f.add(f'<circle cx="{p[0]:.1f}" cy="{p[1]:.1f}" r="3.2" class="fa" '
              f'style="stroke:var(--acc);stroke-width:1"/>')
    gf.ap(f, xs[1], 90)
    gf.wp(f, cx, cy)
    f.arc(xs[1], 90, 60, 90, 90 + phi, "thin")
    f.text(xs[1] - 6, 168, "φ", "e")
    f.arrow(cx, cy, cx - 70, cy, "acc", 2)
    f.arrow(cx, cy, cx + 50, cy, "acc", 2)
    f.text(cx - 76, cy + 4, "H_{0}", "e")
    f.text(cx + 56, cy + 4, "H_{1}")
    f.text(xs[1] + 10, 80, "string tension T")
    f.text(210, 62, "span 0: its own case (iced)", "c")
    f.text(560, 62, "span 1: the section's case", "c")
    f.text(380, 334, "at the clamp:  H_{0} − H_{1} = T sin φ", "c")
    return f


# =====================================================================================
# Jumpers
# =====================================================================================
def jumper_rod():
    f = Fig("jumper-rod", 760, 380, "A clamped jumper as an elastic rod",
            "Two sections end at a structure on tension strings; the jumper leaves each clamp at "
            "the angle alpha from its string's line, turned towards the load, and is solved as an "
            "inextensible rod of short straight pieces between its ends A and B; its sag is "
            "measured below the end-to-end chord.")
    f.text(20, 26, "A clamped jumper: an inextensible rod of short pieces", "t")
    sx, sy = 380.0, 92.0
    A, B = (250.0, 112.0), (510.0, 112.0)
    f.path(f"M{sx},{sy - 40} L{sx},330", "st")
    f.path(f"M{sx - 40},{sy} L{sx + 40},{sy}", "st")
    gf.string(f, sx - 30, sy, *A)
    gf.string(f, sx + 30, sy, *B)
    gf.ap(f, sx - 30, sy)
    gf.ap(f, sx + 30, sy)
    f.poly(parab(20, 150, A[0], A[1], 20, 20), "wire")
    f.poly(parab(B[0], B[1], 740, 150, 20, 20), "wire")
    al = math.radians(30)
    # the rod: a cubic leaving A and B at 30 degrees from the strings' lines, turned down
    dA = (math.cos(math.atan2(sy - A[1], sx - 30 - A[0])), math.sin(math.atan2(sy - A[1], sx - 30 - A[0])))
    angA = math.atan2(dA[1], dA[0]) + al
    angB = math.pi - angA
    k = 45
    ctrl = [A, (A[0] + k * math.cos(angA), A[1] + k * math.sin(angA)), ((A[0] + B[0]) / 2, A[1] + 92),
            (B[0] + k * math.cos(angB), B[1] + k * math.sin(angB)), B]
    pts = resample(catmull(ctrl, 30), 18)
    f.poly(catmull(ctrl, 30), "wire")
    for x, y in pts[1:-1]:
        f.dot(x, y, 2.4, "wire")
    gf.wp(f, *A)
    gf.wp(f, *B)
    f.text(A[0] - 10, A[1] - 8, "A", "e")
    f.text(B[0] + 10, B[1] - 8, "B")
    # the string's line and the exit direction at A
    L = 70
    f.arrow(A[0], A[1] - 14, A[0] + L * dA[0], A[1] - 14 + L * dA[1], "acc", 1.8, 7)
    f.label(A[0] + 40, A[1] - 22, 190, 62, "s: towards the string's top", end=True)
    ex, ey = A[0] + L * math.cos(angA), A[1] + L * math.sin(angA)
    f.arrow(A[0], A[1], ex, ey, "ink", 1.8, 7)
    f.arc(A[0], A[1], 46, math.degrees(math.atan2(dA[1], dA[0])), math.degrees(angA), "thin")
    f.label(A[0] + 44, A[1] + 6, A[0] - 4, A[1] + 48, "α (default 30°)", "lab", end=True)
    f.label(ex, ey, 290, 222, "exit direction s cos α + n sin α", end=True)
    f.arrow(110, 230, 110, 275, "wire", 1.6, 7)
    f.text(118, 262, "load q", "lab")
    f.text(20, 296, "n: the part of q square to s", "lab")
    # chord and sag
    f.path(f"M{A[0]},{A[1]} L{B[0]},{B[1]}", "thin ds")
    lo = max(pts, key=lambda p: p[1])
    f.vdim2(lo[0] + 70, A[1], lo[1], "sag below the chord")
    f.path(f"M{lo[0]},{lo[1]} L{lo[0] + 76},{lo[1]}", "thin dt")
    i = 12
    f.label((pts[i][0] + pts[i + 1][0]) / 2, (pts[i][1] + pts[i + 1][1]) / 2, 560, 300,
            "piece ℓ ≈ 0.12 m, direction d_{i}")
    f.label(pts[6][0], pts[6][1], 230, 330, "node m = A + ℓ Σ_{i<m} d_{i}", end=True)
    f.text(20, 360, "Bending c (1 − d_{i} · d_{i+1}) at every inner node, 2c (1 − d · e) at a "
           "clamped end, c = EI/ℓ; the far end held at B.", "lab")
    return f


def jumper_support():
    f = Fig("jumper-support", 760, 360, "Support clamps on a jumper",
            "Left: a jumper passing through a support clamp, one straight piece of the clamp's "
            "length, held at its middle by a string from its top. Right: across the line, a "
            "clamp on two strings in wind; the leg on the lee side goes slack.")
    f.text(20, 26, "Support clamps: a rigid piece held at its middle", "t")
    # left: side view
    A, B = (60.0, 110.0), (420.0, 110.0)
    top = (240.0, 70.0)
    cl = 34
    p = (240.0, 185.0)
    c0 = (p[0] - cl / 2, p[1] + 2)
    c1 = (p[0] + cl / 2, p[1] - 2)
    f.path(f"M{A[0]},{A[1]} C{A[0] + 60},{A[1] + 120} {c0[0] - 70},{c0[1] + 10} {c0[0]},{c0[1]}", "wire")
    f.path(f"M{c1[0]},{c1[1]} C{c1[0] + 70},{c1[1] - 6} {B[0] - 50},{B[1] + 120} {B[0]},{B[1]}", "wire")
    f.path(f"M{c0[0]},{c0[1]} L{c1[0]},{c1[1]}", "", "stroke:var(--ink);stroke-width:7;stroke-linecap:butt")
    gf.string(f, top[0], top[1], *p)
    gf.ap(f, *top)
    f.dot(*p, 3, "acc")
    gf.wp(f, *A)
    gf.wp(f, *B)
    f.text(A[0] - 8, A[1] - 8, "A", "")
    f.text(B[0] - 8, B[1] - 8, "B", "e")
    f.label(top[0], top[1], top[0] + 40, 52, "string's top (attachment point)")
    f.label(p[0] + 6, p[1] - 1, 290, 240, "p: the clamp's middle,")
    f.text(294, 256, "where the string holds")
    f.label(c0[0] + 4, c0[1], 200, 250, "clamp: one straight piece", end=True)
    f.text(196, 266, "(clamp_length, default 0.1 m)", "e lab")
    f.text(20, 330, "The wire runs straight through the clamp: it leaves in the direction it enters.",
           "lab")
    # right: across the line, wind
    ox = 600
    t1, t2 = (ox - 60, 80.0), (ox + 60, 80.0)
    f.path(f"M{t1[0] - 20},80 L{t2[0] + 20},80", "st")
    q = (ox + 40, 170.0)
    gf.string(f, *t1, *q)
    f.path(f"M{t2[0]},{t2[1]} Q{t2[0] + 18},{(t2[1] + q[1]) / 2} {q[0]},{q[1]}", "acc ds")
    gf.ap(f, *t1)
    gf.ap(f, *t2)
    f.add(f'<circle cx="{q[0]}" cy="{q[1]}" r="8" class="wire" style="stroke-width:3"/>')
    for k in range(3):
        f.arrow(ox - 140, 150 + 18 * k, ox - 90, 150 + 18 * k, "acc", 1.6, 7)
    f.text(ox - 140, 138, "wind", "lab")
    f.label(t1[0] + 30, (t1[1] + q[1]) / 2 - 10, 560, 235, "taut (windward)", end=False)
    f.label(t2[0] + 12, 120, 690, 268, "slack (lee side)", end=True)
    f.text(ox, 300, "across the line", "c lab")
    return f


# =====================================================================================
# Thermal rating
# =====================================================================================
def wave(x0, y0, x1, y1, amp=4, waves=3, n=36):
    a = math.atan2(y1 - y0, x1 - x0)
    L = math.hypot(x1 - x0, y1 - y0)
    pts = []
    for k in range(n + 1):
        s = L * k / n
        o = amp * math.sin(2 * math.pi * waves * k / n)
        pts.append((x0 + s * math.cos(a) - o * math.sin(a), y0 + s * math.sin(a) + o * math.cos(a)))
    return pts


def heat_balance():
    f = Fig("heat-balance", 760, 412, "The conductor's heat balance",
            "A conductor cut across: Joule heating inside it, solar heating from the sun, "
            "convective cooling by the wind and radiative cooling outwards; the balance per "
            "unit length and, in plan, the angle between the wind and the conductor's axis.")
    f.text(20, 26, "Heat balance per unit length of conductor", "t")
    cx, cy, r = 200, 195, 52
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{r}" style="fill:var(--fill);stroke:var(--wire);stroke-width:3"/>')
    f.text(cx, cy + 5, "P_{J}", "c t")
    f.label(cx + 26, cy + 30, 262, 300, "Joule heating P_{J} = I² R_{ac}(T)")
    # the sun
    sx, sy = 70, 72
    f.add(f'<circle cx="{sx}" cy="{sy}" r="14" style="fill:var(--wire);fill-opacity:.35;stroke:var(--wire);stroke-width:2"/>')
    for k in range(8):
        a = math.radians(45 * k)
        f.path(f"M{sx + 19 * math.cos(a):.1f},{sy + 19 * math.sin(a):.1f} "
               f"L{sx + 26 * math.cos(a):.1f},{sy + 26 * math.sin(a):.1f}", "", "stroke:var(--wire);stroke-width:2")
    for d in (-14, 0, 14):
        f.arrow(sx + 30 + d, sy + 30 - d, cx - r * 0.72 + d * 0.6, cy - r * 0.72 - d * 0.6, "wire", 1.6, 7)
    f.text(sx + 34, sy - 10, "solar heating P_{S}")
    # wind
    for k in range(3):
        y = cy + 18 + 22 * k
        f.arrow(24, y, cx - r - 12 + (k == 0) * 6, y, "acc", 1.6, 7)
    f.text(24, cy + 100, "convective cooling P_{C}:", "")
    f.text(24, cy + 116, "forced by the wind, or natural", "lab")
    # radiation
    for ang in (-40, -5, 30):
        a = math.radians(ang)
        f.poly(wave(cx + (r + 6) * math.cos(a), cy + (r + 6) * math.sin(a),
                    cx + (r + 52) * math.cos(a), cy + (r + 52) * math.sin(a)), "w3l")
    f.text(cx + r + 30, cy - 62, "radiative cooling P_{R}")
    # the balance (right of the radiative cooling's label)
    x = 420
    f.text(x, 80, "m c_{p} dT/dt = P_{J} + P_{S} − P_{C} − P_{R}", "t")
    f.text(x, 108, "steady state: the left side is zero; the ampacity", "lab")
    f.text(x, 124, "for a maximum temperature T_{max}:", "lab")
    f.text(x, 148, "I = √((P_{C} + P_{R} − P_{S}) / R_{ac}(T_{max}))")
    f.text(x, 176, "P_{R} = π D σ ε [(T + 273)^{4} − (T_{a} + 273)^{4}]", "lab")
    # plan: the wind's angle to the axis
    px, py = 505, 318
    f.text(x, 270, "in plan:", "lab")
    f.path(f"M{px - 60},{py} L{px + 150},{py}", "", "stroke:var(--wire);stroke-width:5;stroke-linecap:round")
    f.text(px + 156, py + 4, "conductor axis", "lab")
    f.arrow(px - 80, py + 52, px - 2, py + 1, "acc", 1.8, 8)
    f.text(px - 86, py + 58, "wind", "e lab")
    f.arc(px, py, 40, 180 - math.degrees(math.atan2(52, 80)), 180, "thin")
    f.text(px - 48, py + 18, "φ", "e")
    f.text(400, 404, "K_{angle}: 1 with the wind across the conductor, 0.388 along it", "lab")
    return f


def temperature_limit():
    f = Fig("temperature-limit", 760, 400, "The maximum operating temperature from clearance",
            "The governing clearance falls as the conductor temperature rises. The search starts "
            "at the lowest temperature of the range, steps up by 10 degrees until a check fails, "
            "then bisects between the last pass and the first failure until they are 0.5 degrees "
            "apart; the limit is the last temperature that passed.")
    f.text(20, 26, "Maximum operating temperature from clearance: the search", "t")
    X0, X1, Y0, Y1 = 100, 700, 345, 60

    def X(t):
        return X0 + (X1 - X0) * t / 150

    def Y(t):
        return 90 + 1.0 * t + 0.004 * t * t

    req = Y(87.0)
    f.arrow(X0, Y0, X1 + 20, Y0, "muted", 1.2, 8)
    f.arrow(X0, Y0, X0, Y1 - 10, "muted", 1.2, 8)
    f.text(X1 + 20, Y0 + 34, "conductor temperature", "e lab")
    f.text(X0 + 8, Y1 - 4, "governing clearance (falls as the sag grows)", "lab")
    f.text(X0, Y0 + 18, "range start", "c lab")
    f.text(X(150), Y0 + 18, "range end", "c lab")
    f.path(f"M{X(150)},{Y0 - 4} L{X(150)},{Y0 + 4}", "thin")
    f.path(f"M{X0},{req:.1f} L{X1},{req:.1f}", "acc ds")
    f.text(X1, req - 8, "required clearance", "e")
    f.poly([(X(t), Y(t)) for t in range(0, 151, 3)], "wire")
    for t in range(0, 81, 10):
        f.dot(X(t), Y(t), 4.5, "wire2")
    f.add(f'<circle cx="{X(90):.1f}" cy="{Y(90):.1f}" r="5" style="fill:var(--bg);stroke:var(--wire);stroke-width:2.2"/>')
    f.label(X(0) + 3, Y(0) + 4, X(0) + 24, 192, "1: the lowest temperature of the range")
    f.label(X(40), Y(40), X(40) + 40, Y(40) - 40, "2: up in steps of 10 °C ...")
    f.label(X(90) + 4, Y(90) + 4, X(90) + 40, Y(90) + 50, "... until a check fails")
    # the bisection, enlarged
    bx0, bx1, by = 150, 450, 300
    f.add(f'<rect class="box" x="{bx0 - 16}" y="{by - 58}" width="{bx1 - bx0 + 32}" height="86" rx="6"/>')
    f.text(bx0 - 6, by - 40, "3: bisection between the last pass and the first", "lab")
    f.text(bx0 - 6, by - 25, "failure, until they are 0.5 °C apart", "lab")
    ok = {80: True, 90: False}
    lo, hi = 80.0, 90.0
    while hi - lo > 0.5:
        mid = (lo + hi) / 2
        ok[mid] = Y(mid) <= req
        lo, hi = (mid, hi) if ok[mid] else (lo, mid)
    tt = list(ok)

    def BX(t):
        return bx0 + (bx1 - bx0) * (t - 80) / 10

    f.path(f"M{bx0},{by} L{bx1},{by}", "thin")
    for t in tt:
        if ok[t]:
            f.dot(BX(t), by, 4.5, "wire2")
        else:
            f.add(f'<circle cx="{BX(t):.1f}" cy="{by}" r="5" style="fill:var(--bg);stroke:var(--wire);stroke-width:2.2"/>')
    f.text(BX(80), by + 20, "pass", "c lab")
    f.text(BX(90), by + 20, "fails", "c lab")
    f.arrow(BX(lo) - 30, by - 16, BX(lo) - 4, by - 4, "ink", 1.3, 6)
    f.text(BX(lo) - 34, by - 7, "limit: the last that passed", "e sm")
    f.path(f"M{X(80)},{Y(80) + 6} L{bx0},{by - 58}", "thin dt")
    f.path(f"M{X(90)},{Y(90) + 6} L{bx1},{by - 58}", "thin dt")
    f.text(20, 392, "Conservative: the limit lies up to 0.5 °C below the exact one.", "lab")
    return f


# =====================================================================================
# Optimum structure spotting
# =====================================================================================
def spotting_profile():
    f = Fig("spotting-profile", 760, 400, "Spotting on a ground profile",
            "A ground profile g(s) with candidate stations every step, a forbidden zone without "
            "stations and a required station; structures of candidate heights at chosen stations, "
            "the wire between their lowest wire points, the required clearance c and the point "
            "of a ground piece where the wire comes closest.")
    f.text(20, 26, "Spotting: candidate stations, spans and the clearance", "t")
    G = [(30, 300), (120, 295), (200, 275), (270, 262), (340, 214), (400, 250), (450, 300),
         (520, 292), (580, 272), (660, 276), (730, 284)]

    def g(x):
        for (x0, y0), (x1, y1) in zip(G, G[1:]):
            if x0 <= x <= x1:
                return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
        return G[-1][1]

    fz = (405, 470)
    f.add(f'<rect x="{fz[0]}" y="40" width="{fz[1] - fz[0]}" height="310" class="fw"/>')
    f.text((fz[0] + fz[1]) / 2, 54, "forbidden", "c lab")
    f.text((fz[0] + fz[1]) / 2, 68, "zone", "c lab")
    f.poly(G, "gnd")
    f.text(34, 316, "g(s)", "lab")
    clr = 20
    f.poly([(x, y - clr) for x, y in G], "acc ds")
    # candidate stations
    for x in range(40, 721, 20):
        if fz[0] <= x <= fz[1]:
            continue
        f.path(f"M{x},342 L{x},350", "thin")
    f.text(40, 368, "candidate stations s_{0} < s_{1} < … every step", "lab")
    req = 580
    f.add(f'<path style="fill:var(--acc);stroke:none" d="M{req},334 L{req - 6},344 L{req + 6},344 Z"/>')
    f.label(req, 338, 560, 382, "required station (alignment point)", end=True)
    # structures and spans
    hk = {40: 92, 240: 112, 580: 104, 720: 92}
    xs = sorted(hk)
    wp_ = [(x, g(x) - hk[x]) for x in xs]
    for x in xs:
        f.path(f"M{x},{g(x)} L{x},{g(x) - hk[x] - 16}", "st")
        f.dot(x, g(x) - hk[x], 4, "wire")
    best = None
    for (x0, y0), (x1, y1) in zip(wp_, wp_[1:]):
        L = x1 - x0
        sag = L * L / (8 * 400)
        pts = parab(x0, y0, x1, y1, sag, 60)
        f.poly(pts, "wire")
        for (gx0, gy0), (gx1, gy1) in zip(G, G[1:]):
            lo, hi = max(gx0, x0), min(gx1, x1)
            if lo >= hi:
                continue
            m = (gy1 - gy0) / (gx1 - gx0)
            # wire: y = y0 + (y1-y0) t + 4 sag t (1-t); dy/dx = ((y1-y0) + 4 sag (1 - 2t)) / L = m
            t = 0.5 * (1 - (m * L - (y1 - y0)) / (4 * sag))
            xx = min(max(x0 + L * t, lo), hi)
            tt = (xx - x0) / L
            wy = y0 + (y1 - y0) * tt + 4 * sag * tt * (1 - tt)
            gap = g(xx) - wy
            if best is None or gap < best[0]:
                best = (gap, xx, wy, (gx0, gy0, gx1, gy1))
    f.vdim2(xs[0] - 16, g(xs[0]), g(xs[0]) - hk[xs[0]], "h_{k}", left=True)
    f.text(xs[0] - 16, g(xs[0]) - hk[xs[0]] - 26, "lowest wire point", "lab")
    f.path(f"M{xs[1]},{g(xs[1]) - hk[xs[1]] - 22} L{xs[1]},94 M{xs[2]},{g(xs[2]) - hk[xs[2]] - 22} "
           f"L{xs[2]},94", "thin dt")
    f.hdim2(xs[1], xs[2], 100, "span L = s_{j} − s_{i}  (L_{min} ≤ L ≤ L_{max})")
    gap, xx, wy, (gx0, gy0, gx1, gy1) = best
    f.vdim2(xx, wy, g(xx), "")
    f.label(xx + 2, (wy + g(xx)) / 2, xx + 40, 132, "least clearance: on each ground piece where the")
    f.text(xx + 44, 148, "wire's slope equals the piece's slope m (clamped to it)", "")
    f.path(f"M{gx0},{gy0} L{gx1},{gy1}", "", "stroke:var(--ink);stroke-width:2.6")
    f.label(500, g(500) - clr, 506, 232, "required clearance c above the ground")
    return f


def wind_weight_span():
    f = Fig("wind-weight-span", 760, 400, "Wind span and weight span",
            "Structure j between its back span L_b and its span ahead L_a: the wind span runs "
            "from the middle of one to the middle of the other, the weight span from the low "
            "point of one to the low point of the other.")
    f.text(20, 26, "Wind span and weight span of structure j", "t")
    g = 320
    ground(f, 30, 740, g)
    S = [(80, 120.0), (390, 175.0), (700, 112.0)]
    sag = 90
    for x, y in S:
        f.path(f"M{x},{g} L{x},{y - 18}", "st")
        f.dot(x, y, 4, "wire")
    lows = []
    for (x0, y0), (x1, y1) in zip(S, S[1:]):
        f.poly(parab(x0, y0, x1, y1, sag, 60), "wire")
        t = 0.5 + (y1 - y0) / (8 * sag)
        lx = x0 + (x1 - x0) * t
        ly = y0 + (y1 - y0) * t + 4 * sag * t * (1 - t)
        lows.append((lx, ly))
        f.dot(lx, ly, 4)
    f.text(S[1][0], g + 18, "j", "c t")
    f.text(S[0][0], g + 18, "back", "c lab")
    f.text(S[2][0], g + 18, "ahead", "c lab")
    f.hdim2(S[0][0], S[1][0], g + 42, "L_{b}")
    f.hdim2(S[1][0], S[2][0], g + 42, "L_{a}")
    for lx, ly in lows:
        f.path(f"M{lx},{ly + 6} L{lx},{g + 76}", "thin dt")
        f.path(f"M{lx},{ly - 6} L{lx},80", "thin dt")
    f.hdim2(S[0][0], lows[0][0], g + 70, "x_{b}")
    f.hdim2(S[1][0], lows[1][0], g + 70, "x_{a}")
    m0, m1 = (S[0][0] + S[1][0]) / 2, (S[1][0] + S[2][0]) / 2
    f.path(f"M{m0},{g - 4} L{m0},54 M{m1},{g - 4} L{m1},54", "thin dt")
    f.add(f'<rect x="{m0}" y="54" width="{m1 - m0}" height="10" class="fa"/>')
    f.hdim2(m0, m1, 59, "")
    f.text((m0 + m1) / 2, 50, "wind span (L_{b} + L_{a})/2", "c")
    f.add(f'<rect x="{lows[0][0]:.1f}" y="80" width="{lows[1][0] - lows[0][0]:.1f}" height="10" class="fw"/>')
    f.hdim2(lows[0][0], lows[1][0], 85, "")
    f.text((lows[0][0] + lows[1][0]) / 2, 108, "weight span (L_{b} − x_{b}) + x_{a}", "c")
    f.text(lows[0][0] + 8, lows[0][1] + 18, "low point", "lab")
    return f


# =====================================================================================
# Structure analysis
# =====================================================================================
def capped_law():
    f = Fig("capped-law", 760, 360, "A tension-only member: the capped law",
            "Axial force N against the stretch: active, the member follows EA/L in tension and in "
            "compression down to its buckling load; shortened further it is bowed and carries "
            "N_cr; without a second moment it is slack in compression.")
    f.text(20, 26, "A tension-only member: compression up to its buckling load", "t")
    ox, oy = 400, 175
    f.arrow(110, oy, 700, oy, "muted", 1.2, 8)
    f.arrow(ox, 282, ox, 50, "muted", 1.2, 8)
    f.text(700, oy + 20, "stretch δ", "e lab")
    f.text(ox + 8, 56, "N (tension positive)", "lab")
    k = 130 / 240
    ncr = 58
    xcr = ox - ncr / k
    f.path(f"M{xcr:.1f},{oy + ncr} L{ox + 250},{oy - 250 * k:.1f}", "", "stroke:var(--wire);stroke-width:2.8")
    f.path(f"M120,{oy + ncr} L{xcr:.1f},{oy + ncr}", "", "stroke:var(--wire);stroke-width:2.8")
    f.path(f"M120,{oy + 2} L{ox},{oy + 2}", "", "stroke:var(--wire3);stroke-width:2.4;stroke-dasharray:6 4")
    f.path(f"M{ox - 6},{oy + ncr} L{ox + 6},{oy + ncr}", "thin")
    f.text(ox + 10, oy + ncr + 4, "−N_{cr}")
    f.text(ox + 140, oy - 40, "active: N = (EA/L) δ")
    f.text(130, oy + ncr + 22, "bowed: N = −N_{cr}, no stiffness", "")
    f.text(130, oy - 10, "slack (I_{min} = 0, N_{cr} = 0): N = 0", "")
    f.text(20, 300, "N_{cr} = π² E I_{min} / L_{k}²,  L_{k} = lk, else k × length (k = 1: pinned ends)", "lab")
    f.text(20, 318, "A member out of the active set has no stiffness and carries its constant force; "
           "the set is found by repeated solves.", "lab")
    # little members
    f.path(f"M560,250 L690,250", "", "stroke:var(--ink);stroke-width:3")
    f.text(700, 254, "active", "lab")
    f.path(f"M560,275 Q625,262 690,275", "", "stroke:var(--ink);stroke-width:3;fill:none")
    f.text(700, 279, "bowed", "lab")
    f.poly(wave(560, 300, 690, 300, 3, 4), "", "stroke:var(--wire3);stroke-width:2.4;fill:none")
    f.text(700, 304, "slack", "lab")
    return f


def x_panel():
    f = Fig("x-panel", 760, 340, "An X-braced panel with tension-only diagonals",
            "A panel four wide and three high, pinned at its feet, loaded by H across at a top "
            "corner. Left, diagonals without a second moment: one carries 5H/4 in tension, the "
            "other is slack. Right, with a second moment: the compressed one is bowed at N_cr, "
            "the other carries 5H/4 − N_cr.")
    f.text(20, 26, "An X-braced panel under a horizontal load H", "t")
    for k, (x0, title) in enumerate(((100, "diagonals without a second moment"),
                                     (440, "diagonals with a second moment"))):
        w, h, top = 200, 150, 100
        bl, br, tl, tr = (x0, top + h), (x0 + w, top + h), (x0, top), (x0 + w, top)
        f.text(x0 + w / 2, 70, title, "c")
        f.path(f"M{bl[0]},{bl[1]} L{tl[0]},{tl[1]} L{tr[0]},{tr[1]} L{br[0]},{br[1]}", "st")
        f.path(f"M{bl[0]},{bl[1]} L{tr[0]},{tr[1]}", "", "stroke:var(--acc);stroke-width:3.2")
        if k == 0:
            f.path(f"M{tl[0]},{tl[1]} L{br[0]},{br[1]}", "", "stroke:var(--wire3);stroke-width:2;stroke-dasharray:6 4")
            f.text(x0 + w * 0.70, top + h * 0.52, "slack", "")
            f.text(x0 + 78, top + h - 22, "5H/4")
        else:
            mx, my = (tl[0] + br[0]) / 2, (tl[1] + br[1]) / 2
            f.path(f"M{tl[0]},{tl[1]} Q{mx + 16},{my - 20} {br[0]},{br[1]}", "",
                   "stroke:var(--wire);stroke-width:2.6;fill:none")
            f.label(mx + 30, my - 6, x0 + w + 14, top + h / 2 - 30, "bowed: N_{cr}")
            f.text(x0 + 78, top + h - 22, "5H/4 − N_{cr}")
        for x, y in (bl, br):
            f.path(f"M{x},{y} L{x - 9},{y + 15} L{x + 9},{y + 15} Z", "st", "stroke-width:1.8")
        for x, y in (bl, br, tl, tr):
            f.dot(x, y, 3.5)
        f.arrow(x0 - 70, top, x0 - 6, top, "ink", 2.2, 9)
        f.text(x0 - 72, top - 8, "H", "")
        f.text(x0 + w / 2, top + h + 34, "4", "c lab")
        f.text(x0 - 14, top + h / 2 + 4, "3", "e lab")
    f.text(20, 318, "By the method of joints: the stretched diagonal (length 5) takes the load "
           "H across; with the bowed one at N_{cr}, the rest.", "lab")
    return f


def pole_check():
    f = Fig("pole-check", 760, 420, "The pole check",
            "A tapered pole from the ground-line diameter D_0 to the top diameter D_1 over the "
            "height H = l − e above the ground, embedded e: the attachment loads F_i at their "
            "points r_i, the wind on the shaft and the bending moment M(h) at a height h.")
    f.text(20, 26, "Pole check: moment at every height h", "t")
    cx, g, top, bot = 260, 330, 70, 395
    d0, d1 = 34, 16
    f.add(f'<path class="box" d="M{cx - d0 / 2},{bot} L{cx - d1 / 2},{top} L{cx + d1 / 2},{top} '
          f'L{cx + d0 / 2},{bot} Z"/>')
    f.add(f'<rect x="{cx - 120}" y="{g}" width="240" height="{bot - g + 8}" class="fi"/>')
    ground(f, 80, 440, g)
    f.path(f"M{cx - 90},90 L{cx + 90},90", "st")
    for x in (cx - 82, cx + 82):
        gf.string(f, x, 90, x, 108)
        gf.ap(f, x, 108)
        f.arrow(x, 108, x, 150, "wire", 2, 8)
        f.arrow(x, 108, x + 44, 108, "wire", 2, 8)
    f.text(cx + 82 + 50, 112, "F_{i} (factored)")
    f.path(f"M{cx},{g} L{cx + 82},108", "thin ds")
    f.label(cx + 60, 150, cx + 100, 175, "r_{i}", "lab")
    # wind on the shaft
    for y in range(140, 320, 30):
        dw = d1 + (d0 - d1) * (y - top) / (bot - top)
        f.arrow(cx - dw / 2 - 52, y, cx - dw / 2 - 4, y, "acc", 1.4, 6)
    f.text(cx - 60, 166, "p c_{d} D(z)", "e")
    f.text(cx - 60, 182, "across the line", "e lab")
    # the section at h
    hy = 230
    f.path(f"M{cx - 60},{hy} L{cx + 140},{hy}", "thin ds")
    f.arc(cx, hy, 30, -150, 150, "", "stroke:var(--ink);stroke-width:1.8;fill:none")
    f.arrow(cx + 30 * math.cos(math.radians(140)), hy + 30 * math.sin(math.radians(140)),
            cx + 30 * math.cos(math.radians(152)), hy + 30 * math.sin(math.radians(152)), "ink", 1.8, 8)
    f.text(cx + 40, hy - 6, "M(h)")
    f.vdim2(cx + 130, g, hy, "h")
    # dimensions
    f.vdim2(cx + 160, g, top, "H = ℓ − e")
    f.vdim2(cx + 160, bot, g, "e")
    f.path(f"M{cx + d1 / 2 + 4},{top} L{cx + 166},{top} M{cx + d0 / 2 + 4},{bot} L{cx + 166},{bot}", "thin dt")
    f.label(cx - d1 / 2, top + 4, cx - 70, top + 4, "D_{1}", end=True)
    f.label(cx - d0 / 2 + 2, g - 4, cx - 70, g - 20, "D_{0} (ground line)", end=True)
    x = 505
    f.text(x, 210, "M(h): the attachment loads above h", "lab")
    f.text(x, 226, "(horizontal loads × height, vertical", "lab")
    f.text(x, 242, "loads × their offset from the axis)", "lab")
    f.text(x, 258, "and the wind on the shaft above h;", "lab")
    f.text(x, 274, "at 41 heights, ground line to top.", "lab")
    f.text(x, 300, "usage max_{h} M(h) / (φ M_{c}(h))", "")
    f.text(x, 330, "P-Delta: M(h) times the ratio of", "lab")
    f.text(x, 346, "the ground-line moments (second /", "lab")
    f.text(x, 362, "first order), when the pole gives E.", "lab")
    return f


# =====================================================================================
# Wind on lattice structures
# =====================================================================================
def member_wind():
    f = Fig("member-wind", 760, 350, "The wind on a member",
            "A member at an angle to the wind: the wind's unit vector w, the member's axis x, the "
            "angle theta between them, the wind's part normal to the member w_n of length sin "
            "theta, and the force F along w_n, times the inclination factor k(beta), half at "
            "each joint.")
    f.text(20, 26, "The wind on one inclined member", "t")
    a = math.radians(-58)
    ox, oy = 290, 190
    L = 125
    p0 = (ox - L * math.cos(a), oy - L * math.sin(a))
    p1 = (ox + L * math.cos(a), oy + L * math.sin(a))
    f.path(f"M{p0[0]:.1f},{p0[1]:.1f} L{p1[0]:.1f},{p1[1]:.1f}", "", "stroke:var(--ink);stroke-width:7;stroke-linecap:round")
    for p in (p0, p1):
        f.add(f'<circle cx="{p[0]:.1f}" cy="{p[1]:.1f}" r="6" style="fill:var(--bg);stroke:var(--ink);stroke-width:2"/>')
    ux, uy = math.cos(a), math.sin(a)
    W = 130
    f.arrow(ox - W, oy, ox, oy, "acc", 2.2, 9)
    f.text(ox - W, oy - 10, "wind w (unit)")
    dp = 1.0 * ux
    nx, ny = 1 - dp * ux, 0 - dp * uy
    qx, qy = ox + 16 * uy, oy - 16 * ux
    f.arrow(qx, qy, qx + 90 * ux, qy + 90 * uy, "muted", 1.6, 8)
    f.text(qx + 90 * ux - 8, qy + 90 * uy + 4, "member axis x", "e")
    # w_n from the origin, scaled as w
    f.path(f"M{ox + W * dp * ux:.1f},{oy + W * dp * uy:.1f} L{ox + W:.1f},{oy}", "thin ds")
    f.path(f"M{ox},{oy} L{ox + W},{oy}", "thin ds")
    f.arrow(ox, oy, ox + W * nx, oy + W * ny, "wire", 2.4, 9)
    f.text(ox + W * nx + 10, oy + W * ny + 18, "w_{n} = w − (w · x) x,  length sin θ")
    f.arc(ox, oy, 40, math.degrees(a), 0, "thin")
    f.text(ox + 46, oy - 12, "θ")
    x = 470
    f.text(x, 90, "F = q c η d L k(β)  w_{n} / sin θ", "t")
    f.text(x, 112, "|F| = q c η d L k(β),  β = 90° − θ", "")
    f.text(x, 140, "q: the wind pressure; c: the drag factor;", "lab")
    f.text(x, 156, "η: the shielding factor (1 unless", "lab")
    f.text(x, 172, "behind a face); d: the profile's width", "lab")
    f.text(x, 188, "across w_{n}; L: the length; k: the", "lab")
    f.text(x, 204, "inclination factor (SIA 261 Tab. 74).", "lab")
    f.text(x, 230, "Half of F at each joint.", "lab")
    for p in (p0, p1):
        f.arrow(p[0], p[1], p[0] + 40 * nx, p[1] + 40 * ny, "wire", 1.8, 7)
        f.text(p[0] + 46 * nx + 6, p[1] + 46 * ny + 4, "F/2", "lab")
    return f


def face_solidity():
    f = Fig("face-solidity", 760, 400, "A face, its outline and its solidity ratio",
            "Left: one face of a lattice body, its outline the convex hull of its joints with the "
            "area A_o, its extent h along z and its breadth b = A_o/h; the solidity ratio sums "
            "the members' silhouettes over A_o. Right: a waisted face, whose convex hull is "
            "larger than the face.")
    f.text(20, 26, "A face of the lattice: outline, breadth and solidity ratio", "t")
    bl, br, tl, tr = (90, 340), (370, 340), (170, 80), (290, 80)
    levels = [0, 0.32, 0.6, 0.82, 1.0]

    def at(t, side):
        p, q = (bl, tl) if side == 0 else (br, tr)
        return p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t

    f.add(f'<path class="fa" d="M{bl[0]},{bl[1]} L{tl[0]},{tl[1]} L{tr[0]},{tr[1]} L{br[0]},{br[1]} Z"/>')
    f.add(f'<path class="dash" d="M{bl[0] - 6},{bl[1] + 5} L{tl[0] - 5},{tl[1] - 5} L{tr[0] + 5},{tr[1] - 5} '
          f'L{br[0] + 6},{br[1] + 5} Z"/>')
    f.path(f"M{bl[0]},{bl[1]} L{tl[0]},{tl[1]} M{br[0]},{br[1]} L{tr[0]},{tr[1]}", "st")
    for t0, t1 in zip(levels, levels[1:]):
        a0, b0, a1, b1 = at(t0, 0), at(t0, 1), at(t1, 0), at(t1, 1)
        f.path(f"M{a0[0]:.1f},{a0[1]:.1f} L{b0[0]:.1f},{b0[1]:.1f} M{a0[0]:.1f},{a0[1]:.1f} "
               f"L{b1[0]:.1f},{b1[1]:.1f} M{b0[0]:.1f},{b0[1]:.1f} L{a1[0]:.1f},{a1[1]:.1f}",
               "", "stroke:var(--ink);stroke-width:1.6")
    f.path(f"M{tl[0]:.1f},{tl[1]} L{tr[0]},{tr[1]}", "", "stroke:var(--ink);stroke-width:1.6")
    a0, b1 = at(0.32, 0), at(0.6, 1)
    f.path(f"M{a0[0]:.1f},{a0[1]:.1f} L{b1[0]:.1f},{b1[1]:.1f}", "", "stroke:var(--wire);stroke-width:4")
    mx, my = (a0[0] + b1[0]) / 2, (a0[1] + b1[1]) / 2
    f.label(a0[0] + 0.75 * (b1[0] - a0[0]), a0[1] + 0.75 * (b1[1] - a0[1]), 410, 150, "member m: its silhouette")
    f.text(414, 168, "d_{m} L_{m} sin θ_{m}")
    f.label(tl[0] - 2, tl[1] - 4, 120, 56, "outline: convex hull of the joints, area A_{o}", end=False)
    f.vdim2(60, bl[1], tl[1], "h", left=True)
    f.text(410, 228, "φ = Σ d_{m} L_{m} sin θ_{m} / A_{o}", "t")
    f.text(410, 254, "breadth b = A_{o} / h", "")
    f.text(410, 272, "(h: the extent along z, in the plane)", "lab")
    # a waisted face
    ox = 655
    W = [(ox - 60, 340), (ox - 25, 210), (ox - 48, 80), (ox + 48, 80), (ox + 25, 210), (ox + 60, 340)]
    f.add(f'<path class="dash" d="M{W[0][0] - 6},{W[0][1] + 5} L{W[2][0] - 5},{W[2][1] - 5} '
          f'L{W[3][0] + 5},{W[3][1] - 5} L{W[5][0] + 6},{W[5][1] + 5} Z"/>')
    f.poly(W[:3], "st")
    f.poly(W[3:], "st")
    f.path(f"M{W[2][0]},{W[2][1]} L{W[3][0]},{W[3][1]} M{W[1][0]},{W[1][1]} L{W[4][0]},{W[4][1]} "
           f"M{W[0][0]},{W[0][1]} L{W[4][0]},{W[4][1]} M{W[5][0]},{W[5][1]} L{W[1][0]},{W[1][1]} "
           f"M{W[1][0]},{W[1][1]} L{W[3][0]},{W[3][1]} M{W[4][0]},{W[4][1]} L{W[2][0]},{W[2][1]}",
           "", "stroke:var(--ink);stroke-width:1.4")
    f.text(ox, 368, "a waisted face: the hull", "c lab")
    f.text(ox, 384, "is larger, φ lower (Conservative)", "c lab")
    return f


def shielding_plan():
    f = Fig("shielding-plan", 760, 400, "Which members are shielded",
            "Plan of a square lattice body. Left, the wind normal to two faces: the far face is "
            "shielded by the near one at the spacing e, the two side faces are edge-on. Right, "
            "the wind at 45 degrees: the two far faces and the far corner leg are shielded, the "
            "other legs not.")
    f.text(20, 26, "Shielding seen in plan", "t")

    def face(x0, y0, x1, y1, kind):
        st = {"near": "stroke:var(--ink);stroke-width:3",
              "far": "stroke:var(--wire3);stroke-width:3;stroke-dasharray:7 4",
              "edge": "stroke:var(--muted);stroke-width:1.6"}[kind]
        f.path(f"M{x0},{y0} L{x1},{y1}", "", st)

    # left: wind along +x
    x0, y0, s = 150, 110, 160
    face(x0, y0, x0, y0 + s, "near")
    face(x0 + s, y0, x0 + s, y0 + s, "far")
    face(x0, y0, x0 + s, y0, "edge")
    face(x0, y0 + s, x0 + s, y0 + s, "edge")
    for x, y in ((x0, y0), (x0 + s, y0), (x0, y0 + s), (x0 + s, y0 + s)):
        f.dot(x, y, 5)
    for k in range(3):
        f.arrow(40, y0 + 30 + 50 * k, 100, y0 + 30 + 50 * k, "acc", 1.8, 8)
    f.text(40, y0 - 8, "wind", "lab")
    my = y0 + s / 2 + 22
    f.arrow(x0 + s, my, x0 + 4, my, "muted", 1.2, 7, dash=True)
    f.dot(x0 + s, my, 3.5, "wire3")
    f.text(x0 + s / 2, my - 8, "ray back against the wind", "c lab")
    f.hdim2(x0, x0 + s, y0 + s + 30, "e (spacing)", above=False)
    f.vdim2(x0 - 22, y0, y0 + s, "b", left=True)
    f.text(x0 + s / 2, y0 - 14, "edge-on: neither", "c lab")
    f.text(x0 + s + 12, y0 + 40, "far face:", "lab")
    f.text(x0 + s + 12, y0 + 56, "shielded", "lab")
    f.text(x0 + s / 2, y0 + s + 70, "η(φ_{front}, e/b), φ_{front}: the near face's", "c lab")
    # right: wind at 45 degrees from the lower left
    x0 = 520
    face(x0, y0, x0, y0 + s, "near")
    face(x0, y0 + s, x0 + s, y0 + s, "near")
    face(x0 + s, y0, x0 + s, y0 + s, "far")
    face(x0, y0, x0 + s, y0, "far")
    for x, y in ((x0, y0), (x0, y0 + s), (x0 + s, y0 + s)):
        f.dot(x, y, 5)
    f.add(f'<circle cx="{x0 + s}" cy="{y0}" r="6" style="fill:var(--wire3);stroke:none"/>')
    for k in range(3):
        bx, by = 420 + 28 * k, 262 + 28 * k
        f.arrow(bx, by, bx + 40, by - 40, "acc", 1.8, 8)
    f.text(420, 352, "wind at 45°", "lab")
    f.label(x0 + s - 3, y0 - 4, x0 + s - 24, y0 - 30, "far corner leg: shielded", end=True)
    f.text(x0 + s + 12, y0 + s / 2, "far faces:", "lab")
    f.text(x0 + s + 12, y0 + s / 2 + 16, "shielded", "lab")
    f.text(x0 - 12, y0 + s / 2 - 8, "near faces:", "e lab")
    f.text(x0 - 12, y0 + s / 2 + 8, "not shielded", "e lab")
    # legend
    f.path("M30,385 L60,385", "", "stroke:var(--ink);stroke-width:3")
    f.text(66, 389, "faces the wind, in front", "lab")
    f.path("M230,385 L260,385", "", "stroke:var(--wire3);stroke-width:3;stroke-dasharray:7 4")
    f.text(266, 389, "shielded", "lab")
    f.path("M350,385 L380,385", "", "stroke:var(--muted);stroke-width:1.6")
    f.text(386, 389, "edge-on", "lab")
    return f


# =====================================================================================
# Galloping
# =====================================================================================
def ellipse_pts(cx, cy, A, B, theta, n=72):
    """An ellipse of full axes A (tilted theta degrees from the vertical, top to the right)
    and B about (cx, cy)."""
    t = math.radians(theta)
    ax, ay = math.sin(t), -math.cos(t)
    bx, by = math.cos(t), math.sin(t)
    return [(cx + A / 2 * math.cos(2 * math.pi * k / n) * ax + B / 2 * math.sin(2 * math.pi * k / n) * bx,
             cy + A / 2 * math.cos(2 * math.pi * k / n) * ay + B / 2 * math.sin(2 * math.pi * k / n) * by)
            for k in range(n)]


def galloping_ellipse():
    f = Fig("galloping-ellipse", 760, 380, "The galloping ellipse",
            "Across the span, looking from its first structure to its last: the wire at rest, "
            "the ellipse's major axis A tilted by theta from the vertical, its minor axis B and "
            "its centre c A above the wire at rest along the major axis.")
    f.text(20, 26, "The galloping ellipse (across the span)", "t")
    rx, ry = 240, 300
    A, B, th, c = 230, 110, 18, 0.4
    t = math.radians(th)
    ux, uy = math.sin(t), -math.cos(t)
    cx, cy = rx + c * A * ux, ry + c * A * uy
    f.poly(ellipse_pts(cx, cy, A, B, th), "acc", "fill:var(--acc);fill-opacity:.10", close=True)
    f.path(f"M{cx - A / 2 * ux:.1f},{cy - A / 2 * uy:.1f} L{cx + A / 2 * ux:.1f},{cy + A / 2 * uy:.1f}", "thin ds")
    f.path(f"M{cx - B / 2 * -uy:.1f},{cy - B / 2 * ux:.1f} L{cx + B / 2 * -uy:.1f},{cy + B / 2 * ux:.1f}", "thin ds")
    f.path(f"M{rx},{ry + 20} L{rx},{ry - A * 0.95}", "thin dt")
    f.add(f'<circle cx="{rx}" cy="{ry}" r="7" class="wire" style="stroke-width:3;fill:var(--bg)"/>')
    f.dot(cx, cy, 3.5, "acc")
    f.arc(rx, ry, 150, -90, -90 + th, "thin")
    f.text(rx + 26, ry - 156, "θ", "")
    # dimensions along the axes, offset to the side
    off = B / 2 + 26
    p0 = (cx - A / 2 * ux - off * -uy, cy - A / 2 * uy - off * ux)
    p1 = (cx + A / 2 * ux - off * -uy, cy + A / 2 * uy - off * ux)
    f.arrow(*p0, *p1, "muted", 1.1, 7, both=True)
    f.text((p0[0] + p1[0]) / 2 - 10, (p0[1] + p1[1]) / 2, "A", "e")
    f.label(rx - 6, ry + 4, rx - 60, ry + 40, "wire at rest", end=True)
    f.label(cx, cy, cx + 90, cy + 70, "centre: c A above the wire at rest")
    f.label(cx + B / 2 * -uy * 0.6, cy + B / 2 * ux * 0.6, cx + 110, cy + 20, "B (minor axis)")
    f.text(rx + 34, 62, "θ positive: the top to the right", "lab")
    f.text(20, 362, "Looking from the span's first structure to its last; A, B full lengths.", "lab")
    x = 430
    f.text(x, 80, "A = k_{D} D + k_{L} L + k_{√D} √D + k_{d} d", "")
    f.text(x + 20, 100, "+ k_{ln} n d ln(s D / n² d) + k_{0}", "")
    f.text(x, 126, "B = (the same terms) + k_{A} A", "")
    f.text(x, 156, "D: the sag; L: the span; d: the conductor's", "lab")
    f.text(x, 172, "diameter; n: the number of loops.", "lab")
    f.text(x, 198, "Every coefficient from the user's", "lab")
    f.text(x, 214, "parameter file; none built in.", "lab")
    return f


def galloping_loops():
    f = Fig("galloping-loops", 760, 330, "The ellipse along the span",
            "A span from the side with two loops: the ellipse's size scaled by |sin(n pi t)| at "
            "the fraction t of the span, largest in the middle of each loop and nothing at the "
            "supports; the ellipses compared at the inner stations.")
    f.text(20, 26, "The ellipse along the span: two loops (n = 2)", "t")
    x0, x1, y0, sag = 70.0, 690.0, 90.0, 80.0
    g = 300
    ground(f, 30, 730, g)
    f.path(f"M{x0},{g} L{x0},{y0 - 14} M{x1},{g} L{x1},{y0 - 14}", "st")
    A, c, n = 90.0, 0.4, 2
    up, lo = [], []
    for k in range(121):
        t = k / 120
        x = x0 + (x1 - x0) * t
        y = y0 + 4 * sag * t * (1 - t)
        sc = abs(math.sin(n * math.pi * t))
        up.append((x, y - (c + 0.5) * A * sc))
        lo.append((x, y - (c - 0.5) * A * sc))
    f.poly(up + lo[::-1], "", "fill:var(--acc);fill-opacity:.12;stroke:var(--acc);stroke-width:1.2", close=True)
    f.poly(parab(x0, y0, x1, y0, sag, 80), "wire")
    for k in range(1, 20):
        t = k / 20
        x = x0 + (x1 - x0) * t
        y = y0 + 4 * sag * t * (1 - t)
        sc = abs(math.sin(n * math.pi * t))
        f.path(f"M{x:.1f},{y - (c + 0.5) * A * sc:.1f} L{x:.1f},{y - (c - 0.5) * A * sc:.1f}", "",
               "stroke:var(--acc);stroke-width:1.6")
        f.path(f"M{x:.1f},{g - 4} L{x:.1f},{g + 4}", "thin")
    f.text(x0, g + 20, "t = 0", "c lab")
    f.text(x1, g + 20, "t = 1", "c lab")
    f.text((x0 * 3 + x1) / 4, 58, "loop 1", "c")
    f.text((x0 + 3 * x1) / 4, 58, "loop 2", "c")
    f.text((x0 + x1) / 2, g + 20, "19 inner stations (default): the ellipses compared there", "c lab")
    f.label(x0 + (x1 - x0) * 0.5, y0 + sag, x0 + (x1 - x0) * 0.5 + 40, y0 + sag + 50,
            "nothing between the loops and at the supports", "lab")
    f.text(90, g - 40, "size × |sin(nπt)| at the fraction t of the span", "")
    f.text(90, g - 24, "(or kept the same: along = \"constant\")", "lab")
    return f


def galloping_sag():
    f = Fig("galloping-sag", 760, 360, "The sag the ellipse is sized from",
            "Left: a span from the side, its supports at different heights, the chord between "
            "the clamps, the horizontal span length L and the sag D, the largest vertical "
            "distance of the wire below the chord. Right: across the span at mid-span, the wire "
            "at rest and its ellipse, whose axes come from D, L and the conductor diameter d.")
    f.text(20, 26, "The sag D the ellipse is sized from", "t")
    x0, y0, x1, y1, sag = 50.0, 90.0, 430.0, 130.0, 95.0
    g = 300
    ground(f, 30, 450, g)
    f.path(f"M{x0},{g} L{x0},{y0 - 12} M{x1},{g} L{x1},{y1 - 12}", "st")
    f.path(f"M{x0},{y0} L{x1},{y1}", "dash")
    f.poly(parab(x0, y0, x1, y1, sag, 80), "wire")
    xm = (x0 + x1) / 2
    ym = (y0 + y1) / 2
    f.vdim2(xm, ym, ym + sag, "D")
    f.dim(x0, x1, g + 26, "L (horizontal)")
    f.label(x0 + 70, y0 + 7.4, 120, 62, "chord between the clamps", "lab")
    f.label(xm + 90, ym + sag - 30, 330, 250, "the wire in the weather case", "lab")
    f.text(30, 346, "D: the largest vertical distance below the chord, as solved in the case.", "lab")
    # across the span at mid-span
    rx, ry = 600, 250
    A, B, th, c = 170, 80, 10, 0.3
    t = math.radians(th)
    ux, uy = math.sin(t), -math.cos(t)
    cx, cy = rx + c * A * ux, ry + c * A * uy
    f.poly(ellipse_pts(cx, cy, A, B, th), "acc", "fill:var(--acc);fill-opacity:.10", close=True)
    f.ring(rx, ry, 6)
    f.text(rx, 330, "across the span, at mid-span", "c lab")
    f.text(500, 62, "A = k_{D} D + k_{L} L + … (the file's terms)", "")
    f.text(500, 80, "B = … + k_{A} A", "")
    f.label(rx + 5, ry + 3, 690, 300, "wire at rest", "lab")
    f.text(490, 346, "With wind: the wire swung, D its vertical sag.", "lab")
    return f


def galloping_steps():
    f = Fig("galloping-steps", 900, 300, "The galloping check, step by step",
            "Five steps of one Run: the weather case solved and each span's sag; an ellipse "
            "around each wire by each method; the ellipses along the span at the stations; "
            "the pairs of wires between the same two structures and the distance between their "
            "ellipses; the smallest per pair and method against the requirement, worst first.")
    f.text(20, 26, "The galloping check, step by step", "t")
    boxes = [
        ("1  The case solved", ["the weather case chosen;", "each span's wires at rest", "and their sag D"]),
        ("2  The ellipses", ["per wire and method:", "A and B from D, L, d;", "tilt θ, centre c A up"]),
        ("3  Along the span", ["at stations − 1 inner", "points; size × |sin(nπt)|", "or constant"]),
        ("4  The pairs", ["wires between the same", "two structures: the gap", "less the outer radii"]),
        ("5  The verdict", ["the smallest gap per", "pair and method against", "the requirement"]),
    ]
    w, gap, top = 160, 15, 50
    for k, (head, lines) in enumerate(boxes):
        x = 20 + k * (w + gap)
        f.add(f'<rect x="{x}" y="{top}" width="{w}" height="230" class="box"/>')
        f.text(x + 8, top + 20, head, "")
        for j, s in enumerate(lines):
            f.text(x + 8, top + 186 + 16 * j, s, "lab")
        if k < len(boxes) - 1:
            f.arrow(x + w + 1, top + 115, x + w + gap - 1, top + 115, "muted", 1.2, 6)
    # 1: a span with its sag
    x = 20
    f.path(f"M{x + 20},{top + 150} L{x + 20},{top + 50} M{x + 140},{top + 150} L{x + 140},{top + 50}", "st")
    f.path(f"M{x + 20},{top + 56} L{x + 140},{top + 56}", "dash")
    f.poly(parab(x + 20, top + 56, x + 140, top + 56, 50, 40), "wire")
    f.vdim2(x + 80, top + 56, top + 106, "D")
    # 2: an ellipse around a wire
    x = 20 + (w + gap)
    rx, ry = x + 70, top + 150
    A, B, th = 100, 46, 12
    t = math.radians(th)
    cx, cy = rx + 0.3 * A * math.sin(t), ry - 0.3 * A * math.cos(t)
    f.poly(ellipse_pts(cx, cy, A, B, th), "acc", "fill:var(--acc);fill-opacity:.10", close=True)
    f.ring(rx, ry, 5)
    # 3: the envelope along a span
    x = 20 + 2 * (w + gap)
    xa, xb, ya = x + 15, x + 145, top + 70
    up, lo = [], []
    for k in range(61):
        tt = k / 60
        xx = xa + (xb - xa) * tt
        yy = ya + 4 * 30 * tt * (1 - tt)
        s = abs(math.sin(math.pi * tt))
        up.append((xx, yy - 0.8 * 40 * s))
        lo.append((xx, yy + 0.2 * 40 * s))
    f.poly(up + lo[::-1], "", "fill:var(--acc);fill-opacity:.12;stroke:var(--acc);stroke-width:1", close=True)
    f.poly(parab(xa, ya, xb, ya, 30, 40), "wire")
    for k in range(1, 10):
        xx = xa + (xb - xa) * k / 10
        f.path(f"M{xx:.1f},{top + 150} L{xx:.1f},{top + 158}", "thin")
    # 4: two ellipses and the gap
    x = 20 + 3 * (w + gap)
    pts = []
    for rx in (x + 45, x + 115):
        ry = top + 150
        cx, cy = rx + 0.3 * 90 * math.sin(math.radians(10)), ry - 0.3 * 90 * math.cos(math.radians(10))
        e = ellipse_pts(cx, cy, 90, 40, 10)
        f.poly(e, "acc", close=True)
        f.ring(rx, ry, 4)
        pts.append(e)
    d, p, q = poly_dist(*pts)
    f.path(f"M{p[0]:.1f},{p[1]:.1f} L{q[0]:.1f},{q[1]:.1f}", "", "stroke:var(--ink);stroke-width:2")
    # 5: a small table
    x = 20 + 4 * (w + gap)
    rows = [("pair", "gap", "req."), ("S1–S2", "0.21", "0.30"), ("S1–S3", "1.40", "0.30")]
    for j, (a, b, c_) in enumerate(rows):
        y = top + 60 + 24 * j
        cls = "" if j == 0 else "lab"
        f.text(x + 8, y, a, cls)
        f.text(x + 92, y, b, "e " + cls if cls else "e")
        f.text(x + 132, y, c_, "e " + cls if cls else "e")
    f.text(x + 138, top + 84, "✖", "")
    f.text(x + 10, top + 150, "worst first", "lab")
    return f


def poly_dist(P, Q):
    """The shortest vertex-to-edge distance between two polygons, and its two points."""
    best = None
    for A_, B_ in ((P, Q), (Q, P)):
        for (px, py) in A_:
            for i in range(len(B_)):
                (ax, ay), (bx, by) = B_[i], B_[(i + 1) % len(B_)]
                dx, dy = bx - ax, by - ay
                t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
                qx, qy = ax + t * dx, ay + t * dy
                d = math.hypot(px - qx, py - qy)
                if best is None or d < best[0]:
                    best = (d, (px, py), (qx, qy))
    return best


def galloping_gap():
    f = Fig("galloping-gap", 760, 390, "Clearance between two ellipses",
            "Two wires of one span side by side with their galloping ellipses, each drawn as a "
            "circumscribed polygon; the clearance is the distance between the polygons less "
            "each wire's outer radius.")
    f.text(20, 26, "Clearance between the ellipses of two wires", "t")
    A, B, th = 210, 110, 14
    polys = []
    for rx in (210, 480):
        ry = 270
        cx, cy = rx + 0.4 * A * math.sin(math.radians(th)), ry - 0.4 * A * math.cos(math.radians(th))
        f.poly(ellipse_pts(cx, cy, A, B, th, 96), "thin")
        # a circumscribed polygon: the regular n-gon about the unit circle, stretched
        n = 12
        k = 1 / math.cos(math.pi / n)
        pts = []
        for i in range(n):
            a = 2 * math.pi * (i + 0.5) / n
            t = math.radians(th)
            ax, ay = math.sin(t), -math.cos(t)
            bx, by = math.cos(t), math.sin(t)
            pts.append((cx + k * A / 2 * math.cos(a) * ax + k * B / 2 * math.sin(a) * bx,
                        cy + k * A / 2 * math.cos(a) * ay + k * B / 2 * math.sin(a) * by))
        f.poly(pts, "acc", close=True)
        polys.append(pts)
        f.add(f'<circle cx="{rx}" cy="{ry}" r="9" class="wire" style="stroke-width:3;fill:var(--bg)"/>')
    d, p, q = poly_dist(*polys)
    f.path(f"M{p[0]:.1f},{p[1]:.1f} L{q[0]:.1f},{q[1]:.1f}", "", "stroke:var(--ink);stroke-width:2")
    f.dot(*p, 3)
    f.dot(*q, 3)
    f.label((p[0] + q[0]) / 2, (p[1] + q[1]) / 2, 360, 60, "distance between the polygons", "")
    f.label(210 + 9, 274, 300, 318, "wire at rest: its outer radius is taken off", "")
    f.label(polys[1][1][0], polys[1][1][1], 690, 60, "circumscribed polygon", end=True)
    f.text(686, 78, "(72 sides; 12 drawn)", "e lab")
    f.text(20, 348, "Clearance: the distance less each wire's outer radius (bundle radius, conductor "
           "radius, iced in a case with", "lab")
    f.text(20, 364, "ice, the polyline's bound); 0 when they overlap. Conservative: the polygons hold "
           "the ellipses, so the", "lab")
    f.text(20, 380, "gap found is never more than between the true ellipses.", "lab")
    return f


# =====================================================================================
# LiDAR analyses
# =====================================================================================
def lidar_classes():
    f = Fig("lidar-classes", 760, 420, "Ground filter and height classes",
            "Left: the lowest point of each grid cell, the surface opened with a window wider "
            "than a building, and the cells standing above it by more than the threshold holding "
            "no ground. Right: the classes by height above the ground's TIN.")
    f.text(20, 26, "Classification: ground, then heights above it", "t")
    # left: the morphological filter
    gy = lambda x: 300 - 0.12 * (x - 30)  # noqa: E731
    f.poly([(30, gy(30)), (350, gy(350))], "gnd")
    f.add(f'<rect x="150" y="{gy(150) - 70:.1f}" width="70" height="70" class="box"/>')
    f.text(185, gy(150) - 78, "building", "c lab")
    for k in range(17):
        x0 = 30 + 20 * k
        f.path(f"M{x0},{gy(x0) + 6:.1f} L{x0},{gy(x0) + 22:.1f}", "thin")
        xm = x0 + 10
        if 150 <= xm <= 220:
            y = gy(150) - 70
            f.add(f'<circle cx="{xm}" cy="{y:.1f}" r="4" style="fill:var(--bg);stroke:var(--wire);stroke-width:2"/>')
        elif xm < 350:
            f.dot(xm, gy(xm) - 2, 3.5, "wire2")
    f.poly([(30, gy(30) - 3), (350, gy(350) - 3)], "acc ds")
    f.label(300, gy(300) - 3, 300, 160, "opened surface (window w_{k} c)", end=True)
    f.vdim2(232, gy(232) - 3, gy(150) - 70, "> Δh_{k}")
    f.label(160, gy(150) - 70, 100, 196, "no ground", end=True)
    f.text(30, 340, "lowest point of each cell (size c);", "lab")
    f.text(30, 356, "w_{k} = 2r_{k} + 1 cells, r_{k} = 1, 2, 4, 8, …", "lab")
    f.text(30, 372, "Δh_{k} = s (w_{k} − w_{k−1}) c + Δh_{0}, at most Δh_{max}", "lab")
    # right: height bands above the TIN (heights not to scale)
    x0, x1, gl = 400, 560, 270
    bands = [(gl + 16, gl + 50, "7  low noise (below the ground)", "f3"),
             (gl - 8, gl + 8, "2  ground (within ± 0.3 m)", "f2"),
             (gl - 30, gl - 8, "3  low vegetation (up to 0.5 m)", "fw"),
             (gl - 66, gl - 30, "4  medium (up to 2 m)", "fa"),
             (gl - 186, gl - 66, "5  high (up to 60 m)", "f2"),
             (50, gl - 186, "18  high noise (above the last band)", "f3")]
    for ya, yb, name, cls in bands:
        f.add(f'<rect x="{x0}" y="{min(ya, yb)}" width="{x1 - x0}" height="{abs(yb - ya)}" class="{cls}"/>')
        f.text(x1 + 10, (ya + yb) / 2 + 4, name, "sm")
    f.path(f"M{x0 - 10},{gl} L{x1 + 4},{gl}", "gnd")
    f.text(x0 - 12, gl + 4, "TIN", "e lab")
    # a tree and a building as points
    for k in range(40):
        a = 2 * math.pi * k / 40
        f.dot(450 + 20 * math.cos(a) * (0.4 + 0.6 * (k % 3) / 2), 140 + 30 * math.sin(a) * (0.4 + 0.6 * (k % 2)), 1.8, "wire2")
    f.path(f"M450,{gl} L450,170", "", "stroke:var(--wire2);stroke-width:2")
    f.add(f'<rect x="500" y="{gl - 60}" width="40" height="60" style="fill:none;stroke:var(--ink);stroke-width:1.2;stroke-dasharray:3 2"/>')
    f.text(520, gl - 66, "building", "c sm")
    f.text(20, 412, "Heights not to scale. A building, pole or wire above the ground gets a "
           "vegetation class too.", "lab")
    return f


def swing_band():
    f = Fig("swing-band", 760, 470, "The swing arc as a band",
            "The plane square to the span's axis at a place along it: the wire blown left, in "
            "still air and blown right at their angles and radii; the band from the smallest to "
            "the largest radius between the outermost angles, widened by its margin m; a point q "
            "at radius rho_q and angle phi_q and its distance to the band.")
    f.text(20, 26, "The swing arc: a band about the span's axis", "t")
    cx, cy = 300, 66
    rl, r0, rr = 248, 222, 262
    pl, p0, pr = -38, 5, 42
    r, R = min(rl, r0, rr), max(rl, r0, rr)
    m = 14
    f.poly(band_pts(cx, cy, r - m, R + m, pl - 3.2, pr + 3.2), "dash", close=True)
    f.poly(band_pts(cx, cy, r, R, pl, pr), "", "fill:var(--acc);fill-opacity:.15;stroke:var(--acc);stroke-width:1.4", close=True)
    f.path(f"M{cx},{cy} L{cx},{cy + R + 40}", "thin dt")
    for rho, phi, col in ((rl, pl, "L"), (r0, p0, "0"), (rr, pr, "R")):
        x, y = pol(cx, cy, rho, phi)
        f.path(f"M{cx},{cy} L{x:.1f},{y:.1f}", "thin")
        f.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="7" class="wire" style="stroke-width:3;fill:var(--bg)"/>')
    f.add(f'<circle cx="{cx}" cy="{cy}" r="5" style="fill:var(--bg);stroke:var(--ink);stroke-width:2"/>')
    f.text(cx + 12, cy - 6, "C(s): on the axis A_{1}A_{2}, seen along u")
    x, y = pol(cx, cy, rl, pl)
    f.text(x - 14, y + 4, "blown left: φ_{L}, R_{L}", "e")
    x, y = pol(cx, cy, r0, p0)
    f.label(x - 4, y + 6, x - 40, y + 66, "still air: φ_{0}, R_{0}", end=True)
    x, y = pol(cx, cy, rr, pr)
    f.text(x + 14, y + 4, "blown right: φ_{R}, R_{R}")
    f.arc(cx, cy, 70, 90, 90 - pl, "thin")
    f.text(cx - 34, cy + 92, "φ_{L}", "e")
    f.arc(cx, cy, 82, 90 - pr, 90, "thin")
    f.text(cx + 40, cy + 98, "φ_{R}")
    # r and R
    f.label(*pol(cx, cy, r, -14), 150, 205, "inner radius r", end=True)
    f.text(146, 221, "= min(R_{L}, R_{0}, R_{R})", "e")
    f.label(*pol(cx, cy, R, -24), 110, 376, "outer radius R = max(R_{L}, R_{0}, R_{R})", end=False)
    f.label(*pol(cx, cy, R + m, 30), 560, 356, "band margin m (dashed)", end=False)
    f.text(20, 462, "Angles from the downward vertical, positive to the right.", "lab")
    # a point and its distance
    qx, qy = pol(cx, cy, R + 66, 12)
    bx, by = pol(cx, cy, R, 12)
    f.path(f"M{bx:.1f},{by:.1f} L{qx:.1f},{qy:.1f}", "", "stroke:var(--ink);stroke-width:2")
    f.dot(qx, qy, 4.5)
    f.text(qx + 10, qy + 4, "q at ρ_{q}, φ_{q}")
    f.text(qx + 10, qy + 20, "d_{arc} = ρ_{q} − R (outside)", "lab")
    ex, ey = pol(cx, cy, (r + R) / 2, pr)
    f.label(ex + 4, ey - 4, 610, 150, "end edge E_{R}", end=False)
    ex, ey = pol(cx, cy, (r + R) / 2, pl)
    f.label(ex - 4, ey - 4, 90, 150, "end edge E_{L}", end=True)
    f.text(545, 414, "clearance: d_{arc} − r_{c} − m", "")
    f.text(545, 430, "(d_{arc} 0 inside the band; beyond its", "lab")
    f.text(545, 446, "angles, to the nearer end edge)", "lab")
    return f


def fall_in():
    f = Fig("fall-in", 760, 420, "A tree falling about its root ball",
            "In the vertical plane through the tree's base B and the wire point q: the grown "
            "tree of height h' on a straight trunk, the hinge H at the root-ball radius from the "
            "trunk, the trunk's length L from the hinge, the sector it sweeps from its start "
            "angle down to its resting angle on the ground, and the distance from q to the "
            "swept trunk.")
    f.text(20, 26, "Fall-in: a tree pivoting about its root ball", "t")
    g = 340
    bx = 170
    hp = 230.0
    br = 26.0
    Hx = bx + br
    L = math.hypot(hp, br)
    th0 = math.degrees(math.atan2(hp, -br))
    thmin = -6.0
    # ground: level, then falling away beyond the reach
    G = [(30, g), (Hx, g), (740, g - (740 - Hx) * math.tan(math.radians(thmin)))]
    f.poly(G, "gnd")
    pts = [(Hx, g)] + [(Hx + L * math.cos(math.radians(a)), g - L * math.sin(math.radians(a)))
                       for a in [thmin + (th0 - thmin) * k / 60 for k in range(61)]]
    f.poly(pts, "", "fill:var(--wire2);fill-opacity:.13;stroke:var(--wire2);stroke-width:1.2", close=True)
    # the trunk, standing and at rest
    f.path(f"M{bx},{g} L{bx},{g - hp}", "", "stroke:var(--wire2);stroke-width:4")
    rx, ry = Hx + L * math.cos(math.radians(thmin)), g - L * math.sin(math.radians(thmin))
    f.path(f"M{Hx},{g} L{rx:.1f},{ry:.1f}", "", "stroke:var(--wire2);stroke-width:2;stroke-dasharray:6 4")
    f.dot(bx, g, 4)
    f.dot(Hx, g, 4, "wire3")
    f.text(bx - 8, g + 18, "B (base)", "e")
    f.label(Hx, g, Hx + 30, g + 36, "H: hinge, b_{r} = k h′ from the trunk", "")
    f.dot(bx, g - hp + 22, 4, "acc")
    f.label(bx, g - hp + 22, bx - 40, g - hp + 50, "the point:", end=True)
    f.text(bx - 44, g - hp + 70, "h above the ground", "e")
    f.vdim2(bx - 26, g - hp + 22, g - hp, "g", left=True)
    f.text(bx + 8, g - hp - 6, "T: top of the grown tree, h′ = h + g")
    f.path(f"M{Hx},{g} L{bx},{g - hp}", "thin ds")
    f.text(Hx + 10, g - hp / 2 + 30, "L = √(h′² + b_{r}²)", "")
    f.arc(Hx, g, 44, -th0, 0, "thin")
    f.text(Hx + 34, g - 44, "θ_{0}", "")
    f.label(rx - 40, ry - 3, rx + 20, g - 70, "at rest on the ground: θ_{min}", "")
    # the wire point
    qx, qy = 520, 150
    f.add(f'<circle cx="{qx}" cy="{qy}" r="8" class="wire" style="stroke-width:3;fill:var(--bg)"/>')
    f.text(qx + 14, qy - 8, "q: a wire point")
    d = math.hypot(qx - Hx, g - qy)
    ux, uy = (qx - Hx) / d, (qy - g) / d
    ax, ay = Hx + L * ux, g + L * uy
    f.path(f"M{Hx},{g} L{ax:.1f},{ay:.1f}", "thin dt")
    f.path(f"M{ax:.1f},{ay:.1f} L{qx - 8 * ux:.1f},{qy - 8 * uy:.1f}", "", "stroke:var(--ink);stroke-width:2.2")
    f.label((ax + qx) / 2, (ay + qy) / 2, 590, 220, "d_{fall} = |q − H| − L")
    f.text(594, 238, "(within the sector's angles)", "lab")
    f.text(420, 60, "A danger tree when d_{fall} − r < A", "t")
    f.text(420, 78, "(r: the conductor's radius and the polyline's bound;", "lab")
    f.text(420, 94, " A: the clearance allowance)", "lab")
    f.text(20, 412, "x towards q, z up, from B. With k = 0 on level ground: a sphere of radius h′ about the base.",
           "lab")
    return f


# =====================================================================================
# Safety volumes
# =====================================================================================
def safety_section():
    f = Fig("safety-section", 760, 340, "A safety volume cut at mid-span",
            "The section of a safety volume at mid-span about a level axis: the band from r = 8 "
            "m to R = 10 m between −40° and +40°, and the volume within D = 2.15 m of it, "
            "reaching 8.578 m to each side, 12.15 m below the axis and up to 3.978 m below "
            "it at the band's inner corners.")
    f.text(20, 26, "A safety volume at mid-span (the page's check by hand, to scale)", "t")
    s = 20.0
    cx, cy = 290, 62
    r, R, D, a = 8 * s, 10 * s, 2.15 * s, 40.0
    out = []
    out += [pol(cx, cy, R + D, -a + 2 * a * k / 60) for k in range(61)]
    cr = pol(cx, cy, R, a)
    out += [pol(cr[0], cr[1], D, a + 90 * k / 12) for k in range(13)]
    ci = pol(cx, cy, r, a)
    out += [pol(ci[0], ci[1], D, a + 90 + 90 * k / 12) for k in range(13)]
    out += [pol(cx, cy, r - D, a - 2 * a * k / 60) for k in range(61)]
    ci = pol(cx, cy, r, -a)
    out += [pol(ci[0], ci[1], D, -a - 180 + 90 * k / 12) for k in range(13)]
    cr = pol(cx, cy, R, -a)
    out += [pol(cr[0], cr[1], D, -a - 90 + 90 * k / 12) for k in range(13)]
    f.poly(out, "", "fill:var(--wire2);fill-opacity:.12;stroke:var(--wire2);stroke-width:1.8", close=True)
    f.poly(band_pts(cx, cy, r, R, -a, a), "", "fill:var(--acc);fill-opacity:.25;stroke:var(--acc);stroke-width:1.2", close=True)
    for rho, phi in ((R, -a), (r, 0), (R, a)):
        x, y = pol(cx, cy, rho, phi)
        f.path(f"M{cx},{cy} L{x:.1f},{y:.1f}", "thin")
        f.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="5" class="wire" style="stroke-width:2.5;fill:var(--bg)"/>')
    f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" style="fill:var(--bg);stroke:var(--ink);stroke-width:2"/>')
    f.text(cx - 10, cy - 8, "axis", "e")
    # the page's numbers
    ry_ = cy + R * math.cos(math.radians(a))
    f.path(f"M{cx},{cy} L{cx},{cy + R + D + 12}", "thin dt")
    f.hdim2(cx, cx + (R * math.sin(math.radians(a)) + D), ry_, "")
    f.text(cx + (R * math.sin(math.radians(a)) + D) + 8, ry_ + 4, "8.578 m")
    f.vdim2(cx - 200, cy, cy + R + D, "12.15 m", left=True)
    f.path(f"M{cx - 206},{cy} L{cx - 6},{cy} M{cx - 206},{cy + R + D} L{cx},{cy + R + D}", "thin dt")
    tx = cx + r * math.sin(math.radians(a))
    f.vdim2(tx + 28, cy, cy + r * math.cos(math.radians(a)) - D, "3.978 m")
    f.path(f"M{tx},{cy + r * math.cos(math.radians(a)) - D:.1f} L{tx + 34},{cy + r * math.cos(math.radians(a)) - D:.1f}", "thin dt")
    x = 536
    f.text(x, 110, "band: r = 8 m (still air)", "")
    f.text(x, 128, "to R = 10 m (blown), −40° to +40°", "")
    f.text(x, 156, "D = 2.15 m: d = 2 m and", "")
    f.text(x, 174, "the band's margin", "")
    f.add(f'<rect x="{x}" y="200" width="22" height="12" style="fill:var(--acc);fill-opacity:.25;stroke:var(--acc)"/>')
    f.text(x + 30, 210, "the band", "lab")
    f.add(f'<rect x="{x}" y="222" width="22" height="12" style="fill:var(--wire2);fill-opacity:.12;stroke:var(--wire2)"/>')
    f.text(x + 30, 232, "the volume: within D of it", "lab")
    return f


def jumper_gap():
    f = Fig("safety-jumper", 760, 340, "The jumper closes the gap",
            "Two sections end at dead-end clamps 6 m apart either side of a structure, d = 1 m: "
            "alone their tubes leave a gap of 4 m; with a jumper sagging 1.5 m between the "
            "clamps the volume is one closed piece.")
    f.text(20, 26, "The safety volume at a dead end (side view, to scale)", "t")
    s = 30.0
    for k, (y, with_j) in enumerate(((110, False), (250, True))):
        cl, cr = 380 - 3 * s, 380 + 3 * s
        pieces = [[(30, y), (cl, y)], [(cr, y), (730, y)]]
        if with_j:
            pieces.append(parab(cl, y, cr, y, 1.5 * s, 30))
        f.path(f"M380,{y - 40} L380,{y + 74}", "st")
        for col, wd in (("--muted", 2 * s + 2), ("--fill", 2 * s - 1.5)):
            for pts in pieces:
                d = "M" + " L".join(f"{x:.1f},{yy:.1f}" for x, yy in pts)
                f.add(f'<path d="{d}" style="fill:none;stroke:var({col});stroke-width:{wd};'
                      f'stroke-linecap:round;stroke-linejoin:round"/>')
        for pts in pieces:
            f.poly(pts, "wire")
        for x in (cl, cr):
            f.dot(x, y, 4, "wire")
        if not with_j:
            f.hdim2(cl + s, cr - s, y + 4, "")
            f.text(cl + s + 10, y + 22, "gap 6 − 2 = 4 m", "")
            f.hdim2(cl, cr, y - 44, "clamps 6 m apart")
            f.vdim2(120, y, y - s, "d = 1 m")
            f.text(30, y - 46, "without the jumper: two pieces", "lab")
        else:
            f.text(30, y - 46, "with a jumper (sag 1.5 m): one closed piece", "lab")
    return f


# =====================================================================================
# Drawings
# =====================================================================================
def sheet_ranges():
    f = Fig("sheet-ranges", 760, 330, "The profile's height range on a sheet",
            "Three profile panels of the same vertical scale: everything fits; only the "
            "essentials fit, the structures' tops cut with break marks; not even the essentials "
            "fit, the datum stepped at a structure with a double line and its own height labels "
            "each side.")
    f.text(20, 26, "The profile's height range (the vertical scale never changes)", "t")
    W, H, top = 220, 200, 60
    for k in range(3):
        x0 = 20 + k * 250
        f.add(f'<rect x="{x0}" y="{top}" width="{W}" height="{H}" style="fill:none;stroke:var(--muted);stroke-width:1.2"/>')
        if k == 0:
            G = [(x0, 210), (x0 + 110, 200), (x0 + W, 214)]
            S = [(x0 + 30, 205, 120), (x0 + 190, 211, 120)]
            cut = False
        elif k == 1:
            G = [(x0, 220), (x0 + 110, 232), (x0 + W, 214)]
            S = [(x0 + 30, 222, 190), (x0 + 190, 216, 190)]
            cut = True
        else:
            G = []
            S = None
            cut = False
        if S is not None:
            f.poly(G, "gnd")
            f.poly([(x, y - 18) for x, y in G], "acc ds")
            for x, gy_, h in S:
                yt = max(top, gy_ - h)
                f.path(f"M{x},{gy_ - 2} L{x},{yt}", "st")
                if cut and gy_ - h < top:
                    f.path(f"M{x - 8},{top + 8} L{x - 3},{top + 4} L{x + 3},{top + 12} L{x + 8},{top + 8}", "",
                           "stroke:var(--ink);stroke-width:1.6;fill:none")
            (xa, ga, ha), (xb, gb, hb) = S
            ya, yb = ga - ha + 14, gb - hb + 14
            pts = parab(xa, ya, xb, yb, 60, 40)
            pts = [(x, max(y, top)) for x, y in pts]
            f.poly(pts, "wire")
        else:
            xs = x0 + 110
            # each part its own height range: the ground at about the same place on the paper
            for (xa, ga, xb, gb, ha, hb) in ((x0, 236, xs - 3, 222, 120, 126), (xs + 3, 238, x0 + W, 226, 126, 118)):
                f.poly([(xa, ga), (xb, gb)], "gnd")
                f.poly([(xa, ga - 18), (xb, gb - 18)], "acc ds")
                pa = xa + 22 if xa == x0 else xs + 8
                pb = xb - 8 if xb == xs - 3 else x0 + W - 22
                gpa = ga + (gb - ga) * (pa - xa) / (xb - xa)
                gpb = ga + (gb - ga) * (pb - xa) / (xb - xa)
                f.path(f"M{pa:.1f},{gpa:.1f} L{pa:.1f},{gpa - ha:.1f} M{pb:.1f},{gpb:.1f} L{pb:.1f},{gpb - hb:.1f}", "st")
                f.poly(parab(pa, gpa - ha + 12, pb, gpb - hb + 12, 46, 20), "wire")
                for yy in (top + 30, top + 80, top + 130):
                    f.path(f"M{xa},{yy} L{xa + 6},{yy}", "thin")
            f.path(f"M{xs - 3},{top} L{xs - 3},{top + H} M{xs + 3},{top} L{xs + 3},{top + H}", "",
                   "stroke:var(--ink);stroke-width:1.2")
        f.text(x0, top + H + 22, ["1  everything fits", "2  only the essentials fit", "3  the datum stepped"][k], "t")
        for i, line in enumerate([["ground, clearance line, wires,", "structures and their names"],
                                  ["ground, clearance line, lowest", "points; tops cut, break marks"],
                                  ["split at a structure: a double", "line, own height labels"]][k]):
            f.text(x0, top + H + 40 + 16 * i, line, "lab")
    return f


def lowest_line():
    f = Fig("lowest-line", 760, 470, "The line below the lowest conductor",
            "Above, the plan: the corridor of half width w about the centreline, its near side "
            "on the right looking along increasing stations, and the LiDAR points kept within "
            "it. Below, the profile: the circuit's wires, their lower envelope, and the line d "
            "below it.")
    f.text(20, 26, "Plan: the corridor; profile: the line below the lowest conductor", "t")
    # plan
    f.text(20, 50, "plan", "lab")
    f.path("M30,95 L640,95", "thin")
    f.path("M30,62 L640,62 M30,128 L640,128", "dash")
    f.text(648, 66, "− w (left)", "lab")
    f.text(648, 99, "centreline", "lab")
    f.text(648, 132, "+ w (right)", "lab")
    f.text(30, 156, "near side: the right, looking along increasing stations (the plan's lower edge); "
           "points kept within w", "lab")
    rnd = random.Random(7)
    for _ in range(64):
        x, y = rnd.uniform(40, 630), rnd.uniform(48, 142)
        if 62 <= y <= 128:
            f.dot(x, y, 2.2, "wire2")
        else:
            f.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="2.2" style="fill:none;stroke:var(--muted);stroke-width:1"/>')
    # profile
    f.text(20, 190, "profile", "lab")
    G = [(30, 430), (150, 422), (260, 402), (380, 412), (480, 386), (600, 402), (730, 416)]
    f.poly(G, "gnd")
    xs = [60, 380, 700]

    def gat(x):
        for (a, b), (c, d) in zip(G, G[1:]):
            if a <= x <= c:
                return b + (d - b) * (x - a) / (c - a)
        return G[-1][1]

    up = [(xs[0], 214), (xs[1], 220), (xs[2], 210)]
    lo = [(xs[0], 246), (xs[1], 252), (xs[2], 242)]
    for x in xs:
        f.path(f"M{x},{gat(x)} L{x},200", "st")
    env = []
    for (p, q), (r_, t_) in zip(zip(up, up[1:]), zip(lo, lo[1:])):
        a = parab(*p, *q, 92, 40)
        b = parab(*r_, *t_, 44, 40)
        f.poly(a, "wire")
        f.poly(b, "wire")
        env += [(x, max(y1, y2)) for (x, y1), (_, y2) in zip(a, b)]
    d = 46
    f.poly([(x, y + d) for x, y in env], "", "stroke:var(--wire3);stroke-width:2.4;fill:none")
    f.poly(env, "", "stroke:var(--ink);stroke-width:2;fill:none;stroke-dasharray:2 3")
    xm, ym = env[20]
    f.vdim2(xm, ym, ym + d, "d")
    f.label(env[52][0], env[52][1] + d, 470, 362, "z(s) = min z_{wire}(s) − d", "")
    f.label(env[8][0], env[8][1], 170, 200, "lower envelope of the circuit's wires", end=False)
    f.text(30, 460, "d: the ground rule's vertical clearance at the circuit's voltage; jumpers left out", "lab")
    return f


def vertical_radial():
    f = Fig("vertical-radial", 760, 380, "Vertical and radial",
            "Left, across the line: a vertical rule checks the targets within the zone's half "
            "width w of the wire in plan and measures straight up to the wire; a target farther "
            "out is left out, though a radial rule measures to it. Right, along the line: over "
            "the slice of depth d the wire rising by m per metre is taken m d/2 lower.")
    f.text(20, 26, "Vertical and radial (left: across the line; right: along it)", "t")
    s = 80
    wx, wy = 190, 90
    g = 340
    ground(f, 30, 380, g)
    f.add(f'<rect x="{wx - s}" y="{wy + 10}" width="{2 * s}" height="{g - wy - 10}" class="fa"/>')
    f.path(f"M{wx - s},{wy + 10} L{wx - s},{g} M{wx + s},{wy + 10} L{wx + s},{g}", "acc ds")
    f.add(f'<circle cx="{wx}" cy="{wy}" r="8" class="wire" style="stroke-width:3;fill:var(--bg)"/>')
    f.hdim2(wx, wx + s, wy + 30, "w")
    p1 = (wx + 0.9 * s, 300)
    p2 = (wx + 1.1 * s, 210)
    f.path(f"M{p1[0]},{p1[1]} L{p1[0]},{wy}", "", "stroke:var(--ink);stroke-width:2")
    f.path(f"M{wx + 8},{wy} L{p1[0] + 6},{wy}", "thin dt")
    f.dot(*p1, 4.5)
    f.add(f'<circle cx="{p2[0]}" cy="{p2[1]}" r="4.5" style="fill:var(--bg);stroke:var(--ink);stroke-width:1.6"/>')
    dx, dy = p2[0] - wx, p2[1] - wy
    n = math.hypot(dx, dy)
    f.path(f"M{wx + 9 * dx / n:.1f},{wy + 9 * dy / n:.1f} L{p2[0]:.1f},{p2[1]:.1f}", "", "stroke:var(--wire3);stroke-width:1.8;stroke-dasharray:6 4")
    f.label(p1[0], p1[1], 300, 300, "0.9 m beside:")
    f.text(304, 316, "checked, drawn vertical")
    f.label(p2[0], p2[1], 300, 196, "1.1 m beside:")
    f.text(304, 212, "left out of the vertical")
    f.text(304, 228, "(a radial rule: the shortest", "lab")
    f.text(304, 244, "3D distance)", "lab")
    f.text(30, 362, "the zone of a vertical rule (rule 10 m, w = 1 m)", "lab")
    # right: along the line
    x0, x1 = 430, 730
    ground(f, x0, x1, g)
    m = 0.22
    xa, xb = 520, 660
    xt = (xa + xb) / 2
    y = lambda x: 160 - m * (x - x0)  # noqa: E731
    f.path(f"M{x0},{y(x0):.1f} L{x1},{y(x1):.1f}", "wire")
    f.add(f'<rect x="{xa}" y="70" width="{xb - xa}" height="{g - 70}" class="fa"/>')
    f.path(f"M{xa},70 L{xa},{g} M{xb},70 L{xb},{g}", "acc ds")
    f.hdim2(xa, xb, 82, "depth d")
    f.dot(xt, 300, 4.5)
    f.text(xt + 8, 318, "target")
    f.path(f"M{xa},{y(xa):.1f} L{xt + 30},{y(xa):.1f}", "thin dt")
    f.path(f"M{xt},{y(xt):.1f} L{xt + 30},{y(xt):.1f}", "thin dt")
    f.vdim2(xt + 26, y(xt), y(xa), "")
    f.text(xt + 34, (y(xt) + y(xa)) / 2 + 2, "m d/2", "sm")
    f.path(f"M{xt},300 L{xt},{y(xa):.1f}", "", "stroke:var(--ink);stroke-width:2")
    f.text(x0, 112, "wire rising m per metre", "lab")
    f.label(xa, y(xa), 456, 236, "the wire's lowest point", "lab", end=False)
    f.text(460, 252, "over the slice", "lab")
    return f


def vertical_arc():
    f = Fig("vertical-arc", 760, 420, "The vertical distance to the arc",
            "The page's check by hand at mid-span, to scale: the axis 20 m up, the band from r = "
            "4 m to R = 5 m between −40° and +40°; for a point 4 m right at 10 m, the band's "
            "lowest point within w = 1 m across is at 36.87° and 16 m high, 6 m above it; for "
            "a point 2 m below the axis, the band's highest point within the strip is on the "
            "inner circle at 16.127 m, 1.873 m below it.")
    f.text(20, 26, "The vertical distance to the band (the page's check by hand, to scale)", "t")
    s = 26.0
    cx, cy = 330, 66

    def P(xm, zm):
        return cx + xm * s, cy + (20 - zm) * s

    for (xl, xr) in ((3, 5), (-1, 1)):
        f.add(f'<rect x="{P(xl, 0)[0]:.1f}" y="{cy}" width="{(xr - xl) * s:.1f}" height="{11 * s:.1f}" class="fa"/>')
    f.poly(band_pts(cx, cy, 4 * s, 5 * s, -40, 40), "", "fill:var(--wire);fill-opacity:.18;stroke:var(--wire);stroke-width:1.6", close=True)
    f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" style="fill:var(--bg);stroke:var(--ink);stroke-width:2"/>')
    f.text(cx - 10, cy + 4, "axis, 20 m", "e")
    # q1
    q1 = P(4, 10)
    low = P(3, 16)
    f.dot(*q1, 4.5)
    f.text(q1[0] - 10, q1[1] + 4, "q: 4 m right, at 10 m", "e")
    f.path(f"M{low[0]:.1f},{low[1]:.1f} L{q1[0] + 20:.1f},{low[1]:.1f}", "thin dt")
    f.dot(*low, 3.5, "ink")
    f.path(f"M{q1[0]},{q1[1]} L{q1[0]},{low[1]}", "", "stroke:var(--ink);stroke-width:2")
    f.text(q1[0] + 8, (q1[1] + low[1]) / 2, "6 m")
    f.label(low[0] - 2, low[1] + 2, 200, 250, "lowest point in the strip:", end=True)
    f.text(196, 266, "36.87°, 16 m", "e")
    # q2
    q2 = P(0, 18)
    hi = P(1, 20 - 4 * math.cos(math.asin(0.25)))
    f.dot(*q2, 4.5)
    f.label(q2[0] - 3, q2[1], 220, 116, "q: 2 m below the axis, at 18 m", end=True)
    f.path(f"M{hi[0]:.1f},{hi[1]:.1f} L{q2[0]:.1f},{hi[1]:.1f}", "thin dt")
    f.dot(*hi, 3.5, "ink")
    f.path(f"M{q2[0]},{q2[1]} L{q2[0]},{hi[1]:.1f}", "", "stroke:var(--ink);stroke-width:2")
    f.text(q2[0] - 8, (q2[1] + hi[1]) / 2 + 8, "1.873 m", "e sm")
    f.hdim2(*[P(x, 0)[0] for x in (3, 5)], cy + 11 * s + 14, "2w", above=False)
    f.hdim2(*[P(x, 0)[0] for x in (-1, 1)], cy + 11 * s + 14, "2w", above=False)
    x = 490
    f.text(x, 220, "band: r = 4 m (still air) to R = 5 m", "")
    f.text(x, 238, "(blown ±40°); w = 1 m", "")
    f.text(x, 268, "q at 10 m: sin φ in [0.6, 1], the lowest", "lab")
    f.text(x, 284, "point at 36.87°: vertical 6 m", "lab")
    f.text(x, 300, "(radially 5.770 m)", "lab")
    f.text(x, 328, "q at 18 m: above the band; its highest", "lab")
    f.text(x, 344, "point within 1 m across on the inner", "lab")
    f.text(x, 360, "circle at sin φ = 1/4, 16.127 m:", "lab")
    f.text(x, 376, "vertical 1.873 m (radially 2.0 m)", "lab")
    return f


# =====================================================================================
# Wire tensions
# =====================================================================================
def max_tension():
    f = Fig("max-tension", 760, 370, "The most tensioned support",
            "An inclined span: the horizontal tension H at the low point z_0, and the tension at "
            "the higher support z_s, T = H + w (z_s − z_0), the larger of the span's two end "
            "tensions, checked against f R.")
    f.text(20, 26, "The maximum tension of a span: at its most tensioned support", "t")
    A, B = (90.0, 210.0), (640.0, 90.0)
    g = 300
    ground(f, 40, 720, g)
    f.path(f"M{A[0]},{g} L{A[0]},{A[1]} M{B[0]},{g} L{B[0]},{B[1]}", "st")
    sag = 80
    pts = parab(*A, *B, sag, 80)
    f.poly(pts, "wire")
    t = 0.5 + (B[1] - A[1]) / (8 * sag)
    lx = A[0] + (B[0] - A[0]) * t
    ly = A[1] + (B[1] - A[1]) * t + 4 * sag * t * (1 - t)
    f.dot(lx, ly, 4)
    f.arrow(lx, ly, lx - 60, ly, "acc", 2)
    f.arrow(lx, ly, lx + 60, ly, "acc", 2)
    f.text(lx + 66, ly + 4, "H")
    f.text(lx - 6, ly + 22, "low point z_{0}", "c lab")
    f.path(f"M{lx + 84},{ly} L{B[0] + 60},{ly}", "thin dt")
    f.path(f"M{B[0]},{B[1]} L{B[0] + 60},{B[1]}", "thin dt")
    f.vdim2(B[0] + 50, ly, B[1], "z_{s} − z_{0}")
    f.add(f'<circle cx="{B[0]}" cy="{B[1]}" r="11" style="fill:none;stroke:var(--wire3);stroke-width:2.5"/>')
    gf.ap(f, *B)
    gf.ap(f, *A)
    f.text(B[0] - 16, B[1] - 16, "most tensioned support (the higher end)", "e")
    f.text(20, 336, "T = H + w (z_{s} − z_{0})   (by finite elements: the largest element end tension)", "")
    f.text(20, 356, "checked: T ≤ f R, usage T / (f R); R: the wire type's RTS, f: the rule's factor", "lab")
    return f


# =====================================================================================
# Magnetic field
# =====================================================================================
def bs_segment():
    f = Fig("bs-segment", 760, 360, "The field of one straight piece",
            "A straight piece of wire from a to b carrying the current I, a point p beside it: "
            "the piece's direction u, the perpendicular d from the piece's line to p of length "
            "rho, the vectors r_a and r_b from the ends to p and the angles alpha_1 and alpha_2 "
            "they make with u; the field at p is perpendicular to the plane of the piece and p.")
    f.text(20, 26, "Biot–Savart for one straight piece, in closed form", "t")
    a, b, p = (110.0, 270.0), (430.0, 270.0), (330.0, 110.0)
    foot = (p[0], a[1])
    f.path(f"M{a[0]},{a[1]} L{b[0]},{b[1]}", "", "stroke:var(--wire);stroke-width:5;stroke-linecap:round")
    f.arrow(170, 296, 260, 296, "wire", 1.8)
    f.text(215, 316, "current I", "c lab")
    f.arrow(a[0], a[1], a[0] + 60, a[1], "ink", 2)
    f.text(a[0] + 30, a[1] - 10, "û", "c")
    gf.ap(f, *a)
    gf.ap(f, *b)
    f.text(a[0] - 10, a[1] + 20, "a", "e")
    f.text(b[0] + 10, b[1] + 20, "b")
    f.arrow(a[0], a[1], p[0] - 4, p[1] + 2, "muted", 1.2, 8, dash=True)
    f.arrow(b[0], b[1], p[0] + 3, p[1] + 3, "muted", 1.2, 8, dash=True)
    f.text(205, 175, "r_{a}", "lab")
    f.text(395, 185, "r_{b}", "lab")
    f.arrow(foot[0], foot[1], p[0], p[1] + 8, "acc", 2)
    f.text(p[0] - 8, 215, "d,  |d| = ρ", "e")
    f.path(f"M{foot[0] - 12},{foot[1]} L{foot[0] - 12},{foot[1] - 12} L{foot[0]},{foot[1] - 12}", "thin")
    al1 = math.degrees(math.atan2(a[1] - p[1], p[0] - a[0]))
    f.arc(a[0], a[1], 42, -al1, 0)
    f.text(a[0] + 50, a[1] - 14, "α_{1}")
    al2 = math.degrees(math.atan2(b[1] - p[1], b[0] - p[0]))
    f.arc(b[0], b[1], 34, -180 + al2, 0)
    f.text(b[0] - 2, b[1] - 42, "α_{2}", "c")
    # B out of the page at p
    f.add(f'<circle cx="{p[0]}" cy="{p[1]}" r="11" style="fill:var(--bg);stroke:var(--wire3);stroke-width:2.2"/>')
    f.dot(p[0], p[1], 3.5, "wire3")
    f.text(p[0] + 16, p[1] - 10, "p:  B out of the page (along û × d)")
    x = 480
    f.text(x, 236, "|B| = μ_{0} I ⁄ (4π ρ) · (cos α_{1} − cos α_{2})", "")
    f.text(x, 258, "exact for the straight piece;", "lab")
    f.text(x, 276, "a long piece: cos α_{1} → 1, cos α_{2} → −1,", "lab")
    f.text(x, 294, "the infinite wire's μ_{0} I ⁄ (2π ρ).", "lab")
    f.text(20, 334, "The line: every piece of every subconductor, its current a phasor;", "lab")
    f.text(20, 350, "the pieces' fields summed per component, B = √(|B_{x}|² + |B_{y}|² + |B_{z}|²).",
           "lab")
    return f


def field_pieces():
    f = Fig("field-pieces", 760, 400, "The wire as straight pieces",
            "Left: a sagging wire and the chords between the solver's points; the most a chord "
            "lies off the wire is the sagitta e = L squared over 8 R, with R = H over w the "
            "catenary's smallest radius of curvature. Right: one piece cut into three, the new "
            "points on the curve through the piece's ends and a neighbouring point; at a kink "
            "the two neighbours' curves differ and the piece is cut on its chord.")
    f.text(20, 26, "The wire as straight pieces (exaggerated)", "t")
    # left: a span and its chords
    A, B = (40.0, 110.0), (380.0, 110.0)
    curve = parab(*A, *B, 150, 80)
    f.poly(curve, "", "stroke:var(--wire);stroke-width:2.2;fill:none;opacity:.55")
    pts = parab(*A, *B, 150, 6)
    f.poly(pts, "inkl")
    for q in pts:
        f.dot(*q, 3.2)
    k = 2
    (x0, y0), (x1, y1) = pts[k], pts[k + 1]
    mx = (x0 + x1) / 2
    cy = (y0 + y1) / 2
    t = (mx - A[0]) / (B[0] - A[0])
    wy = A[1] + 4 * 150 * t * (1 - t)
    f.vdim2(mx, cy, wy, "")
    f.text(mx + 10, (cy + wy) / 2 + 26, "e (sagitta)", "")
    f.text(130, 300, "solver's points: 64 per span or part of it", "lab")
    f.text(40, 330, "e ≈ L² ⁄ (8 R),   R = H ⁄ w  (smallest at the low point)", "")
    f.text(40, 352, "e.g. L = 7 m, R = 1700 m:  e ≈ 4 mm", "lab")
    f.text(40, 370, "the field moves by about e over the distance to the wire", "lab")
    # right: refining one piece
    ox = 430
    f.text(ox, 60, "Shorter pieces: each piece cut into n,", "")
    f.text(ox, 78, "the new points on the curve through the solver's", "lab")
    f.text(ox, 94, "points (two quadratics averaged); e falls as 1 ⁄ n².", "lab")
    sp = [(ox + 10 + 90 * i, 262 - 40 * (i - 1.5) ** 2) for i in range(4)]
    smooth = catmull(sp, 20)
    f.poly(smooth, "", "stroke:var(--wire);stroke-width:2.2;fill:none;opacity:.55")
    f.poly(sp, "inkl")
    for q in sp:
        f.dot(*q, 3.4)
    for j in (1, 2):
        q = smooth[20 + int(20 * j / 3)]
        f.ring(q[0], q[1], 4, "acc", 2)
    f.text(sp[1][0] - 6, sp[1][1] + 22, "k", "c lab")
    f.text(sp[2][0] + 6, sp[2][1] + 22, "k + 1", "c lab")
    f.text(sp[0][0], sp[0][1] - 12, "k − 1", "c lab")
    f.text(sp[3][0], sp[3][1] - 12, "k + 2", "c lab")
    f.ring(ox + 10, 306, 4, "acc", 2)
    f.text(ox + 22, 310, "new point on the curve", "lab")
    f.text(ox, 336, "At a kink (a spacer, a clamp, a span point) the two", "lab")
    f.text(ox, 352, "neighbours' curves disagree by more than the solver's", "lab")
    f.text(ox, 368, "bound: the piece is cut on its chord, no worse.", "lab")
    return f


def _field_2d(conductors, y, z):
    """|B| (µT) of infinite conductors (offset, height, amps, angle °) at (y, z)."""
    bx = [0j, 0j]
    for (cy, cz, amps, ang) in conductors:
        dy, dz = y - cy, z - cz
        r2 = max(dy * dy + dz * dz, 1e-6)
        i = amps * complex(math.cos(math.radians(ang)), math.sin(math.radians(ang)))
        k = 0.2 / r2  # µ0/(2π) in µT·m/A = 0.2
        bx[0] += -dz * k * i
        bx[1] += dy * k * i
    return math.sqrt(abs(bx[0]) ** 2 + abs(bx[1]) ** 2)


def _segments(vals, nc, nr, level):
    """Marching squares: the level's segments in grid coordinates (log placing)."""
    def cross(va, vb):
        t = (math.log(level) - math.log(va)) / (math.log(vb) - math.log(va))
        return min(max(t, 0.0), 1.0)
    out = []
    for r in range(nr - 1):
        for c in range(nc - 1):
            q = [vals[r][c], vals[r][c + 1], vals[r + 1][c + 1], vals[r + 1][c]]
            if any(v is None for v in q):
                continue
            ins = [v >= level for v in q]
            if all(ins) or not any(ins):
                continue
            corners = [(c, r), (c + 1, r), (c + 1, r + 1), (c, r + 1)]
            pts = []
            for e in range(4):
                if ins[e] != ins[(e + 1) % 4]:
                    t = cross(q[e], q[(e + 1) % 4])
                    (xa, ya), (xb, yb) = corners[e], corners[(e + 1) % 4]
                    pts.append((xa + t * (xb - xa), ya + t * (yb - ya)))
            for i in range(0, len(pts) - 1, 2):
                out.append((pts[i], pts[i + 1]))
    return out


def field_cut():
    f = Fig("field-cut", 760, 430, "A vertical cut across the line near a building",
            "A double-circuit line in a vertical plane across it, a house beside it: the field "
            "computed at every point of a grid in the plane, its isolines of 3, 10 and 30 "
            "microtesla drawn between the points and cut at the ground.")
    f.text(20, 26, "A vertical cut across the line: what reaches a building", "t")
    cond = []
    for side in (-1, 1):
        for (y, z, ang) in ((6.5, 22.0, 0), (8.5, 28.0, -120), (6.5, 34.0, 120)):
            cond.append((side * y, z, 1000.0, ang))
    cond.append((0.0, 40.0, 0.0, 0))
    y0, y1, z0, z1, step = -50.0, 50.0, 0.0, 60.0, 1.0
    nc, nr = int((y1 - y0) / step) + 1, int((z1 - z0) / step) + 1
    X0, Y0, S = 60.0, 395.0, 5.0
    gz = lambda y: 0.04 * y  # a gentle slope across
    vals = [[_field_2d(cond, y0 + c * step, z0 + r * step) for c in range(nc)] for r in range(nr)]
    px = lambda y, z: (X0 + (y - y0) * S, Y0 - (z - z0) * S)
    # ground and the house
    g = [px(y, gz(y)) for y in (y0, y1)]
    f.poly(g + [(g[1][0], Y0 + 12), (g[0][0], Y0 + 12)], "fi", close=True)
    f.poly(g, "gnd")
    hx0, hx1, hz = 24.0, 36.0, 9.0
    base = gz(30.0)
    house = [px(hx0, base), px(hx0, base + hz), px(30.0, base + hz + 5), px(hx1, base + hz), px(hx1, base)]
    f.poly(house, "", "fill:var(--fill);stroke:var(--ink);stroke-width:1.6", close=True)
    f.text(*px(30.0, base + 3), "house", "c lab")
    # the grid's points (a few shown)
    for r in range(0, nr, 5):
        for c in range(0, nc, 5):
            y, z = y0 + c * step, z0 + r * step
            in_house = 24.0 <= y <= 36.0 and z <= gz(30.0) + 14.0
            if z >= gz(y) and not in_house:
                x, yy = px(y, z)
                f.add(f'<circle cx="{x:.1f}" cy="{yy:.1f}" r="1.1" style="fill:var(--muted)"/>')
    # isolines, cut at the ground
    levels = ((3.0, "acc"), (10.0, "wire"), (30.0, "wire3"))
    for level, col in levels:
        d = []
        for (ca, ra), (cb, rb) in _segments(vals, nc, nr, level):
            ya, za = y0 + ca * step, z0 + ra * step
            yb, zb = y0 + cb * step, z0 + rb * step
            if za < gz(ya) and zb < gz(yb):
                continue
            (xa, pa), (xb, pb) = px(ya, za), px(yb, zb)
            d.append(f"M{xa:.1f},{pa:.1f} L{xb:.1f},{pb:.1f}")
        f.path(" ".join(d), "", f"stroke:var({STROKE[col]});stroke-width:2;fill:none;stroke-linecap:round")
    # tower and conductors
    f.path(f"M{px(0, gz(0))[0]},{px(0, gz(0))[1]} L{px(0, 40)[0]},{px(0, 40)[1]}", "", "stroke:var(--muted);stroke-width:3")
    for (y, z, amps, _) in cond:
        x, yy = px(y, z)
        if amps > 0:
            f.dot(x, yy, 3.6)
        else:
            f.ring(x, yy, 3, "ink", 1.5)
    x = 590
    f.text(x, 70, "1000 A per phase,", "lab")
    f.text(x, 86, "both circuits alike", "lab")
    for k, (level, col) in enumerate(levels):
        yy = 120 + 22 * k
        f.path(f"M{x},{yy} L{x + 26},{yy}", "", f"stroke:var({STROKE[col]});stroke-width:2.5")
        f.text(x + 34, yy + 4, f"{level:g} µT")
    f.text(x, 200, "· grid point (every 5th", "lab")
    f.text(x, 216, "shown; computed exactly)", "lab")
    f.text(x, 244, "Isolines: straight", "lab")
    f.text(x, 260, "between the points,", "lab")
    f.text(x, 276, "placed by log B;", "lab")
    f.text(x, 292, "cut at the ground.", "lab")
    f.text(x, 320, "Each run says how far", "lab")
    f.text(x, 336, "they lie off their level.", "lab")
    f.text(20, 422, "Drawn here with infinite conductors (2D, to scale); the program computes the "
           "cut from the solved 3D wires.", "lab")
    return f


def field_volume():
    f = Fig("field-volume", 760, 430, "Where a volume is computed fine",
            "A slice of a volume's lattice: the coarse points four fine steps apart, the coarse "
            "cells a level passes through or comes within 10 percent of, those within a coarse "
            "step of a wire, and those reached by following the surface across a face, all "
            "computed fine; the rest stays coarse.")
    f.text(20, 26, "A volume: coarse first, fine only where a surface can pass (a slice)", "t")
    X0, Y0, C = 40.0, 60.0, 28.0
    nx, ny = 16, 12
    wires = [(150.0, 150.0, 1.0), (330.0, 210.0, 1.0)]
    thin = (380.0, 300.0, 0.6)
    def val(x, y):
        v = sum(a / max(math.hypot(x - wx, y - wy), 1.0) for wx, wy, a in wires)
        v += thin[2] / max(math.hypot(x - thin[0], y - thin[1]), 0.5)
        return v
    level = 1 / 70.0 + 1 / 400.0
    tube = 1 / 14.0
    gx = lambda i: X0 + i * C
    gy = lambda j: Y0 + j * C
    cv = [[val(gx(i), gy(j)) for i in range(nx + 1)] for j in range(ny + 1)]
    levels = (level, tube)
    flag = {}
    for j in range(ny):
        for i in range(nx):
            q = [cv[j][i], cv[j][i + 1], cv[j + 1][i], cv[j + 1][i + 1]]
            if any(min(q) / 1.03 <= l <= max(q) * 1.03 for l in levels):
                flag[(i, j)] = "level"
    for wx, wy in [(w[0], w[1]) for w in wires] + [thin[:2]]:
        for j in range(ny):
            for i in range(nx):
                cx, cy = gx(i) + C / 2, gy(j) + C / 2
                if abs(cx - wx) <= 1.5 * C and abs(cy - wy) <= 1.5 * C and (i, j) not in flag:
                    flag[(i, j)] = "wire"
    # follow across faces (fine values sampled on the face)
    todo = list(flag)
    while todo:
        nxt = []
        for (i, j) in todo:
            for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                a, b = i + di, j + dj
                if not (0 <= a < nx and 0 <= b < ny) or (a, b) in flag:
                    continue
                if di:
                    xf = gx(i + (1 if di > 0 else 0))
                    face = [val(xf, gy(j) + C * k / 4) for k in range(5)]
                else:
                    yf = gy(j + (1 if dj > 0 else 0))
                    face = [val(gx(i) + C * k / 4, yf) for k in range(5)]
                if any(min(face) < l <= max(face) for l in levels):
                    flag[(a, b)] = "follow"
                    nxt.append((a, b))
        todo = nxt
    fills = {"level": "fa", "wire": "f3", "follow": "f2"}
    fine_pts = set()
    for (i, j), why in flag.items():
        f.add(f'<rect x="{gx(i):.1f}" y="{gy(j):.1f}" width="{C}" height="{C}" class="{fills[why]}"/>')
        fine_pts.update((4 * i + a, 4 * j + b) for a in range(5) for b in range(5))
    f.path(" ".join(f"M{X0 + a * C / 4:.1f},{Y0 + b * C / 4:.1f}h0" for a, b in sorted(fine_pts)), "",
           "stroke:var(--muted);stroke-width:1.8;stroke-linecap:round")
    for j in range(ny + 1):
        f.path(f"M{gx(0)},{gy(j)} L{gx(nx)},{gy(j)}", "thin", "opacity:.45")
    for i in range(nx + 1):
        f.path(f"M{gx(i)},{gy(0)} L{gx(i)},{gy(ny)}", "thin", "opacity:.45")
    for j in range(ny + 1):
        for i in range(nx + 1):
            f.dot(gx(i), gy(j), 2.2)
    # the surfaces (fine, for the eye)
    fine = 4
    vals = [[val(X0 + i * C / fine, Y0 + j * C / fine) for i in range(nx * fine + 1)] for j in range(ny * fine + 1)]
    for l in levels:
        d = []
        for (ca, ra), (cb, rb) in _segments(vals, nx * fine + 1, ny * fine + 1, l):
            d.append(f"M{X0 + ca * C / fine:.1f},{Y0 + ra * C / fine:.1f} L{X0 + cb * C / fine:.1f},{Y0 + rb * C / fine:.1f}")
        f.path(" ".join(d), "", "stroke:var(--wire);stroke-width:2.2;fill:none;stroke-linecap:round")
    for wx, wy, _ in wires + [thin]:
        f.dot(wx, wy, 4)
    x = 510
    f.dot(x + 6, 74, 2.2)
    f.text(x + 18, 78, "coarse point (4 steps apart)", "lab")
    f.add(f'<circle cx="{x + 6}" cy="96" r="0.9" style="fill:var(--muted)"/>')
    f.text(x + 18, 100, "fine point", "lab")
    for k, (cls, t1, t2) in enumerate((("fa", "a level between or near", "the corners' values"),
                                       ("f3", "within a coarse step", "of a wire (thin tubes)"),
                                       ("f2", "a surface crosses a face", "of a fine cell: followed"))):
        yy = 126 + 46 * k
        f.add(f'<rect x="{x}" y="{yy}" width="16" height="16" class="{cls}"/>')
        f.text(x + 24, yy + 12, t1, "")
        f.text(x + 24, yy + 28, t2, "lab")
    f.path(f"M{x},272 L{x + 26},272", "", "stroke:var(--wire);stroke-width:2.2")
    f.text(x + 34, 276, "the levels' surfaces", "")
    f.dot(x + 6, 296, 4)
    f.text(x + 18, 300, "a wire", "")
    f.text(x, 330, "Every point computed exactly;", "lab")
    f.text(x, 346, "the surface between them", "lab")
    f.text(x, 362, "interpolated (marching", "lab")
    f.text(x, 378, "tetrahedra, by log B).", "lab")
    f.text(20, 420, "In 3D the same with cubes: about half the fine lattice computed on a real span.", "lab")
    return f


def field_blocks():
    f = Fig("field-blocks", 760, 330, "Points in blocks",
            "Point by point, every point reads all the line's pieces from memory; in blocks of 64 "
            "points, each wire's pieces are read once and stay in the processor's cache for the "
            "64 points; the threads take the next block in turn, so a quicker core takes more.")
    f.text(20, 26, "Why points are computed in blocks (the same sums, read once)", "t")
    def wires(x, y):
        for k in range(4):
            f.add(f'<rect x="{x}" y="{y + 26 * k}" width="120" height="18" class="box"/>')
            f.text(x + 60, y + 13 + 26 * k, f"wire {k + 1}: pieces" if k < 3 else "…  (7 MB in all)", "c sm")
    f.text(40, 64, "Point by point", "")
    wires(40, 80)
    for k in range(3):
        px_, py_ = 300, 92 + 40 * k
        f.dot(px_, py_, 4, "acc")
        f.text(px_ + 10, py_ + 4, f"point {k + 1}", "sm")
        for w in range(4):
            f.path(f"M160,{89 + 26 * w} L{px_ - 6},{py_}", "thin", "opacity:.5")
    f.text(40, 216, "every point reads all 7 MB again:", "lab")
    f.text(40, 232, "memory, not arithmetic, sets the pace", "lab")
    ox = 420
    f.text(ox, 64, "In blocks of 64 points", "")
    wires(ox, 80)
    f.add(f'<rect x="{ox + 160}" y="76" width="130" height="110" class="band"/>')
    f.text(ox + 225, 70, "one block", "c sm")
    for k in range(8):
        f.dot(ox + 176 + (k % 4) * 30, 100 + (k // 4) * 50, 3.2, "acc")
    f.arrow(ox + 124, 89, ox + 160, 110, "wire", 1.8)
    f.text(ox, 216, "wire 1's pieces read once, used for all 64,", "lab")
    f.text(ox, 232, "then wire 2's…: they stay in the cache", "lab")
    # the queue
    y = 262
    for k in range(10):
        f.add(f'<rect x="{40 + 36 * k}" y="{y}" width="30" height="20" class="box"/>')
        f.text(55 + 36 * k, y + 14, f"{k + 1}", "c sm")
    f.text(420, y + 8, "blocks waiting: each thread takes the next", "lab")
    f.text(420, y + 24, "one in turn (quick cores take more)", "lab")
    f.text(20, 318, "Measured: per polyline 4.7 ns a piece and point (9.4 ns piece by piece); "
           "blocks and the queue: 85 s → 67 s for one volume.", "lab")
    return f


def field_cutoff():
    f = Fig("field-cutoff", 760, 346, "The wires modelled within a distance",
            "In plan: a line of five spans and a cut across its middle span. With Modelled "
            "within d, only the wire pieces within d of the cut (the band) are summed; the "
            "pieces beyond are left out, and the run says how much that changes the cut, "
            "measured against the whole line at some 200 of its points.")
    f.text(20, 26, "A cut-off: only the wires within d of the cut or volume are summed", "t")
    y = 170
    xs = [40, 170, 300, 430, 560, 690]
    cx = 365
    d = 150
    f.add(f'<rect x="{cx - d}" y="70" width="{2 * d}" height="200" class="band"/>')
    for a, b in zip(xs, xs[1:]):
        f.path(f"M{a},{y - 12} L{b},{y - 12} M{a},{y} L{b},{y} M{a},{y + 12} L{b},{y + 12}", "wire")
    for k, x in enumerate(xs):
        f.add(f'<rect x="{x - 4}" y="{y - 4}" width="8" height="8" class="ap"/>')
    f.path(f"M{cx},60 L{cx},280", "acc")
    f.text(cx + 6, 58, "the cut", "sm")
    f.hdim2(cx - d, cx, 290, "d", above=True)
    f.hdim2(cx, cx + d, 290, "d", above=True)
    for a, b in [(xs[0], cx - d), (cx + d, xs[-1])]:
        f.path(f"M{a},{y - 12} L{b},{y - 12} M{a},{y} L{b},{y} M{a},{y + 12} L{b},{y + 12}",
               "thin", "opacity:.35")
    f.text(60, 110, "left out", "lab")
    f.text(620, 110, "left out", "lab")
    f.text(cx, 96, "summed (within d)", "c sm")
    f.text(20, 318, "Measured (magnetic, a cut at the lowest point of a 2-span example): within 100 m "
           "9 % off, within 200 m 1.6 %;", "lab")
    f.text(20, 334, "on a 28 km line, within 2 km 0.03 % off and ten times quicker.", "lab")
    return f


def field_grid_step():
    f = Fig("field-grid-step", 760, 356, "A cut's grid and its isolines",
            "Left: a coarse grid around a wire; the field is computed exactly at every point, "
            "the isoline is drawn straight between the points where it crosses the cells, so "
            "near the wire, where the level's circle is small, it cuts the corners. Right: a "
            "finer grid follows the circle closely; far from the wire the isoline is gentle and "
            "a coarse grid already follows it.")
    f.text(20, 26, "Every point exact; an isoline drawn straight between points", "t")
    def panel(ox, step, title):
        f.text(ox, 56, title, "")
        cx, cy, r = ox + 150, 190, 70
        n = int(300 / step)
        for i in range(n + 1):
            f.path(f"M{ox + i * step},{70} L{ox + i * step},{310}", "thin", "opacity:.25")
        for j in range(int(240 / step) + 1):
            f.path(f"M{ox},{70 + j * step} L{ox + 300},{70 + j * step}", "thin", "opacity:.25")
        f.arc(cx, cy, r, 0, 360, "acc")
        pts = []
        for k in range(int(2 * math.pi * r / step) + 1):
            a = 2 * math.pi * k / max(1, int(2 * math.pi * r / step))
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
        f.poly(pts, "wire", close=True)
        f.dot(cx, cy, 4, "ink")
        f.text(cx + 8, cy + 4, "wire", "sm")
        f.arc(cx, cy, 30, 0, 360, "acc", "opacity:.5")
    panel(40, 40, "coarse grid (2 m): corners cut near the wire")
    panel(420, 12, "fine grid (0.5 m): the circle followed")
    f.text(20, 330, "Measured (a magnetic cut on the example line): a 1 m grid keeps the 1 and 3 µT "
           "isolines within 0.03 %,", "lab")
    f.text(20, 346, "those of 10 µT near the wires within 7 % (0.5 m: 1.5 %, four times the points).",
           "lab")
    return f


def field_parts():
    f = Fig("field-parts", 760, 350, "A long volume in parts",
            "Along a long run: the volume's lattice computed part after part, two parts "
            "sharing the plane where they meet; in the electric field, a run too large for one "
            "floor has a floor per part, each over the ground within the margin m of its part "
            "(an angle's other leg included); each point takes its part's floor.")
    f.text(20, 26, "A long volume: computed in parts, each with its own floor (electric)", "t")
    y0, y1 = 120, 220
    xs = [60, 230, 400, 570, 720]
    for k, (a, b) in enumerate(zip(xs, xs[1:])):
        f.add(f'<rect x="{a}" y="{y0}" width="{b - a}" height="{y1 - y0}" class="band"/>')
        f.text((a + b) / 2, y0 + 18, f"part {k + 1}", "c sm")
    for x in xs[1:-1]:
        f.path(f"M{x},{y0 - 10} L{x},{y1 + 10}", "acc")
    f.text(xs[1] + 4, y1 + 24, "shared plane", "sm")
    f.path(f"M40,{(y0 + y1) / 2} L740,{(y0 + y1) / 2}", "wire")
    m = 50
    a, b = xs[1], xs[2]
    f.add(f'<rect x="{a - m}" y="{y0 - m}" width="{b - a + 2 * m}" height="{y1 - y0 + 2 * m}" rx="40" class="fa"/>')
    f.text(a - m + 6, y0 - m + 14, "part 2's floor: the ground within m", "sm")
    f.hdim2(b, b + m, y0 - 20, "m", above=True)
    f.text(20, 300, "Memory: a part's lattice at most some 20 M points (160 MB); a part's floor",
           "lab")
    f.text(20, 318, "a few thousand tiles (tens of MB) instead of one floor's gigabytes.", "lab")
    f.text(20, 336, "The same surfaces as one piece (tested); the floors as close to the exact field "
           "as one floor (measured).", "lab")
    return f


# =====================================================================================
# Ice shedding
# =====================================================================================
def ice_jump():
    f = Fig("ice-jump", 760, 400, "The conductor jump when the ice drops",
            "A span seen from the side: the wire above stays iced; the lower wire iced, its bare "
            "position at rest (the static rise Delta), and its jumped position, k Delta above the "
            "iced one; the clearance c between the jumped wire and the wire above.")
    f.text(20, 26, "The jump when the ice drops (simplified method, side view)", "t")
    A, B = 80.0, 680.0
    g = 330
    ground(f, 40, 720, g)
    f.path(f"M{A},{g} L{A},{70} M{B},{g} L{B},{70}", "st")
    up, lo = 90.0, 150.0
    f.poly(parab(A, up, B, up, 90, 80), "w2l")
    f.text(B - 6, up - 8, "wire above (iced, stays)", "e lab")
    sag_i, sag_b, k = 120.0, 80.0, 1.6
    f.poly(parab(A, lo, B, lo, sag_i, 80), "wire")
    f.poly(parab(A, lo, B, lo, sag_b, 80), "inkl ds")
    f.poly(parab(A, lo, B, lo, sag_i - k * (sag_i - sag_b), 80), "acc")
    m = (A + B) / 2
    yi, yb = lo + sag_i, lo + sag_b
    yj = lo + sag_i - k * (sag_i - sag_b)
    ya = up + 4 * 90 * 0.25 * 0.75
    f.vdim2(m + 40, yi, yb, "Δ (static rise)")
    f.vdim2(m - 40, yi, yj, "k Δ", left=True)
    yq = lo + 4 * (sag_i - k * (sag_i - sag_b)) * 0.25 * 0.75
    f.arrow(m + 150, yq - 1, m + 150, ya + 1, "acc", 1.4, 7, both=True)
    f.text(m + 158, (yq + ya) / 2 + 4, "c", "i")
    f.label(m - 200, lo + 4 * sag_i * 0.18 * 0.82, m - 260, 300, "iced")
    f.label(m + 230, lo + 4 * sag_b * 0.88 * 0.12, m + 250, 300, "bare, at rest")
    f.label(m - 200, lo + 4 * (sag_i - k * (sag_i - sag_b)) * 0.18 * 0.82, m - 290, 120, "jumped")
    f.text(20, 362, "p_{jump}(x) = p_{iced}(x) + k Δ(x);   k: the rule's rebound factor (published), "
           "Δ: bare less iced at rest", "")
    f.text(20, 382, "checked: c ≥ the rule's distance; c to the surfaces, the other wire iced", "lab")
    return f


def ice_jump_over_time():
    f = Fig("ice-jump-over-time", 860, 420, "The jump followed over time",
            "A section of three spans seen from the side, as point masses joined by straight bars, "
            "hung on strings that swing. The middle span sheds its ice and jumps; the strings lean "
            "towards the spans that keep their ice. The wire at the moment it comes nearest to the "
            "wire above, at the distance d, and dashed the greatest height of each place.")
    f.text(20, 26, "The jump followed over time (side view)", "t")
    g, top = 350, 70.0
    X = [70.0, 310.0, 550.0, 790.0]
    ground(f, 30, 830, g)
    for x in X:
        f.path(f"M{x},{g} L{x},{top}", "st")
    L, h = 46.0, 120.0
    lean = [0.0, -13.0, 13.0, 0.0]
    clamps = [(x + d, h + (L * L - d * d) ** 0.5) for x, d in zip(X, lean)]
    for x, c in zip(X, clamps):
        f.path(f"M{x},{h} L{c[0]:.1f},{c[1]:.1f}", "str")
    f.poly(parab(X[1], top + 10, X[2], top + 10, 70, 60), "w2l")
    f.text((X[1] + X[2]) / 2, top + 4, "wire above, at rest with its ice", "c lab")
    for k, (sag, cls, col) in enumerate([(118, "wire", "wire"), (28, "acc", "acc"), (118, "wire", "wire")]):
        a, b = clamps[k], clamps[k + 1]
        pts = parab(a[0], a[1], b[0], b[1], sag, 12)
        f.poly(pts, cls)
        for p in pts[1:-1]:
            f.dot(p[0], p[1], 3.2, col)
    a, b = clamps[1], clamps[2]
    f.poly(parab(a[0], a[1], b[0], b[1], 12, 40), "inkl ds")
    f.poly(parab(a[0], a[1], b[0], b[1], 118, 40), "wire dt")
    m = (a[0] + b[0]) / 2
    f.arrow(m, a[1] + 27, m, top + 81, "acc", 1.4, 7, both=True)
    f.text(m + 9, a[1] + 2, "d", "i")
    f.text(m, a[1] + 48, "the wire when it is nearest", "c")
    f.label(m + 78, a[1] + 7, X[2] + 40, 112, "greatest height of each place")
    f.text(m, a[1] + 134, "before: with its ice", "c lab")
    f.text((X[0] + X[1]) / 2 - 8, 320, "keeps its ice", "c lab")
    f.text((X[2] + X[3]) / 2 + 8, 320, "keeps its ice", "c lab")
    f.text(20, 384, "each span shedding alone, then every span at once: for each distance, height and pull "
           "the worst of them counts", "")
    f.text(20, 404, "● a point mass; between two of them a straight elastic bar; each string one bar", "lab")
    return f


def ice_jump_aside():
    f = Fig("ice-jump-aside", 860, 400, "A wire that jumps also swings aside",
            "Two wires side by side, seen along the line at mid-span. The simplified method moves "
            "the wire straight up. Followed over time the wire runs along a looping path; it comes "
            "nearest to the wire beside it lower down than its greatest height.")
    f.text(20, 26, "Two wires side by side, seen along the line at mid-span", "t")
    x0, y0 = 330.0, 300.0
    ox = 720.0
    import math
    path = []
    for k in range(0, 721):
        s = k / 720 * 6 * math.pi
        grow = min(1.0, k / 520)
        x = x0 + 185 * grow * math.sin(0.41 * s) * (0.75 + 0.25 * math.cos(s))
        y = y0 - 105 * (1 - math.cos(s)) * (0.8 + 0.2 * math.cos(0.3 * s))
        path.append((x, y))
    f.poly(path, "thin")
    f.poly([(x0, y0), (x0, y0 - 208)], "inkl ds")
    near = max(path, key=lambda p: -math.hypot(p[0] - ox, p[1] - y0))
    top = min(path, key=lambda p: p[1])
    f.arrow(near[0] + 6, near[1], ox - 7, y0, "acc", 1.6, 8, both=True)
    f.dot(near[0], near[1], 5, "acc")
    f.dot(ox, y0, 6, "wire2")
    f.dot(x0, y0, 6, "wire")
    f.label(top[0], top[1], 200, 64, "greatest height")
    f.label(x0, y0 - 150, 190, 150, "simplified: straight up")
    f.text(x0, y0 + 24, "with its ice", "c lab")
    f.text(ox, y0 + 24, "the wire beside it, at rest", "c lab")
    f.text((near[0] + ox) / 2 + 8, (near[1] + y0) / 2 - 12, "nearest, at some other moment", "c")
    f.text(20, 368, "The greatest heights alone can stay clear of a wire that the swing nearly touches: "
           "the 3D view draws both.", "")
    f.text(20, 388, "schematic", "lab")
    return f


# =====================================================================================
# Conventions
# =====================================================================================
def conventions_axes():
    f = Fig("conventions-axes", 960, 470, "Coordinates, stations, offsets and angles",
            "Left, in plan: the project axes x east and y north; a route's alignment through "
            "the structures T1, T2 and T3, ahead towards the upper left, with the station s "
            "measured along it and a point at a positive offset o to the right looking ahead; at "
            "T2 the structure's axes, x to the right of the line and y ahead, and orientation_deg, "
            "the direction of its x axis counter-clockwise from east; the wind from the left or "
            "the right looking ahead. Right: the angles around a structure as the application "
            "shows them, clockwise seen from above: ahead at ahead_deg, right at ahead + 90°, back "
            "at + 180°, left at + 270°.")
    f.text(20, 26, "In plan (north up)", "t")
    ox, oy = 40, 440
    f.arrow(ox, oy, ox + 70, oy, "ink", 1.6, 8)
    f.arrow(ox, oy, ox, oy - 70, "ink", 1.6, 8)
    f.text(ox + 76, oy + 4, "x (east)")
    f.text(ox + 8, oy - 66, "y (north)")
    T1, T2, T3 = (560, 400), (360, 270), (130, 200)
    f.poly([T1, T2, T3], "inkl")
    for name, (x, y), dx in (("T1", T1, 14), ("T2", T2, -30), ("T3", T3, -12)):
        f.add(f'<rect x="{x - 6}" y="{y - 6}" width="12" height="12" class="ap"/>')
        f.text(x + dx, y + 24, name)
    L1, L2 = math.dist(T1, T2), math.dist(T2, T3)

    def along(d):
        if d <= L1:
            u = d / L1
            return (T1[0] + u * (T2[0] - T1[0]), T1[1] + u * (T2[1] - T1[1])), ((T2[0] - T1[0]) / L1, (T2[1] - T1[1]) / L1)
        u = (d - L1) / L2
        return (T2[0] + u * (T3[0] - T2[0]), T2[1] + u * (T3[1] - T2[1])), ((T3[0] - T2[0]) / L2, (T3[1] - T2[1]) / L2)

    # station s, drawn just left of the alignment (looking ahead)
    def left_of(d, k):
        (x, y), (ux, uy) = along(d)
        return (x + k * uy, y - k * ux)
    st = [left_of(L1 * 1.3 * t / 40, 16) for t in range(41)]
    f.poly(st, "acc")
    f.arrow(st[-3][0], st[-3][1], st[-1][0], st[-1][1], "acc", 1.8, 9)
    f.text(st[12][0] - 8, st[12][1] + 22, "station s", "e")
    # a point at offset o > 0, to the right looking ahead
    (ex, ey), (ux, uy) = along(L1 * 1.3)
    rx, ry = -uy, ux
    P = (ex + 80 * rx, ey + 80 * ry)
    f.path(f"M{ex:.1f},{ey:.1f} L{P[0]:.1f},{P[1]:.1f}", "thin ds")
    f.dot(ex, ey, 3.5, "acc")
    f.dot(P[0], P[1], 4.5, "wire")
    f.text(P[0] + 10, P[1] - 6, "offset o > 0: to the right")
    f.text(P[0] + 10, P[1] + 10, "looking ahead", "lab")
    # the structure's axes at T2: y ahead (the bisector), x to the right
    a1 = math.atan2(T2[1] - T1[1], T2[0] - T1[0])
    a2 = math.atan2(T3[1] - T2[1], T3[0] - T2[0])
    ab = (a1 + a2) / 2
    yx, yy = math.cos(ab), math.sin(ab)
    xx, xy = -yy, yx
    f.arrow(T2[0], T2[1], T2[0] + 64 * yx, T2[1] + 64 * yy, "wire", 2.0, 9)
    f.text(T2[0] + 68 * yx - 2, T2[1] + 68 * yy - 16, "y (ahead)", "e")
    f.arrow(T2[0], T2[1], T2[0] + 64 * xx, T2[1] + 64 * xy, "wire", 2.0, 9)
    f.text(T2[0] + 68 * xx + 4, T2[1] + 68 * xy - 4, "x (right)")
    f.path(f"M{T2[0]},{T2[1]} L{T2[0] + 96},{T2[1]}", "thin dt")
    phi = -math.degrees(math.atan2(xy, xx))   # counter-clockwise from east
    f.arc(T2[0], T2[1], 46, -phi, 0, "", "stroke:var(--acc);stroke-width:1.6;fill:none")
    f.text(T2[0] + 54, T2[1] - 30, "orientation_deg")
    f.text(T2[0] + 54, T2[1] - 14, "(counter-clockwise", "lab")
    f.text(T2[0] + 54, T2[1] + 2, "from east to x)", "lab")
    # wind from either side, looking ahead
    (mx, my), (ux2, uy2) = along(L1 * 0.35)
    rx2, ry2 = -uy2, ux2
    for side, lab in ((1, "wind from the right"), (-1, "wind from the left")):
        sx, sy = mx + side * (120 if side > 0 else 90) * rx2, my + side * (120 if side > 0 else 90) * ry2
        f.arrow(sx, sy, mx + side * 34 * rx2, my + side * 34 * ry2, "muted", 1.6, 8, dash=True)
        f.text(sx + 6, sy + (-8 if side > 0 else -6), lab, "lab" if side > 0 else "lab e")
    # the display angles
    cx, cy, r = 800, 250, 90
    f.text(660, 26, "Angles around a structure", "t")
    f.text(660, 44, "(display only, clockwise seen from above)", "lab")
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{r}" class="thin"/>')
    for name, deg in (("ahead = ahead_deg", -90), ("right = + 90°", 0), ("back = + 180°", 90), ("left = + 270°", 180)):
        x, y = cx + r * math.cos(math.radians(deg)), cy + r * math.sin(math.radians(deg))
        f.arrow(cx, cy, x, y, "wire" if deg == -90 else "ink", 1.6, 8)
        if deg == -90:
            f.text(cx, cy - r - 12, name, "c")
        elif deg == 90:
            f.text(cx, cy + r + 22, name, "c")
        elif deg == 0:
            f.text(cx + r + 8, cy + 20, name, "e")
        else:
            f.text(cx - r - 8, cy + 20, name)
    f.arc(cx, cy, 52, -80, -12, "", "stroke:var(--acc);stroke-width:1.6;fill:none")
    a0, a = math.radians(-18), math.radians(-10)
    f.arrow(cx + 52 * math.cos(a0), cy + 52 * math.sin(a0), cx + 52 * math.cos(a), cy + 52 * math.sin(a), "acc", 1.6, 8)
    f.text(cx + 30, cy - 58, "clockwise", "lab")
    return f

# =====================================================================================
# Steel members: an angle's axes and widths
# =====================================================================================
def angle_section():
    f = Fig("angle-section", 790, 430, "An angle's axes and widths",
            "An equal-leg angle in cross-section, legs b, thickness t, root radius r: the flat "
            "width w = b − t − r from the edge of the root fillet to the leg's tip (local "
            "buckling); the centroid G with the geometric axes y and z parallel to the legs; the "
            "principal axes, u the major across the axis of symmetry and v the minor along it "
            "through the heel, about which the radius of gyration r_v is the smallest.")
    f.text(20, 26, "A single angle in cross-section", "t")
    k = 3.0                       # px per mm
    b, t, r = 80.0, 9.0, 10.0     # mm (invented)
    hx, hy = 150, 360             # the heel
    X = lambda mm: hx + mm * k
    Y = lambda mm: hy - mm * k
    # the outline with the root fillet
    fillet = [(t + r - r * math.sin(math.radians(a)), t + r - r * math.cos(math.radians(a))) for a in range(0, 91, 10)]
    outline = [(0, 0), (b, 0), (b, t), (t + r, t)] + fillet + [(t, b), (0, b)]
    f.poly([(X(x), Y(y)) for x, y in outline], "box", close=True)
    # centroid of the equal angle without its fillet (a sketch)
    e = (b * b + b * t - t * t) / (2 * (2 * b - t))
    G = (X(e), Y(e))
    f.dot(G[0], G[1], 3.5)
    f.text(G[0] - 10, G[1] - 8, "G", "e")
    # geometric axes
    f.arrow(G[0] - 60, G[1], X(b) + 50, G[1], "muted", 1.2, 7)
    f.text(X(b) + 56, G[1] + 4, "y")
    f.arrow(G[0], G[1] + 60, G[0], Y(b) - 40, "muted", 1.2, 7)
    f.text(G[0] + 6, Y(b) - 44, "z")
    # principal axes: v along the symmetry line through the heel, u across it
    L = 150
    c = math.cos(math.radians(45))
    f.arrow(G[0] - L * c, G[1] + L * c, G[0] + L * c * 1.15, G[1] - L * c * 1.15, "wire", 1.8, 9)
    f.text(G[0] + L * c * 1.15 + 6, G[1] - L * c * 1.15 - 4, "v (minor)")
    f.text(G[0] + L * c * 1.15 + 6, G[1] - L * c * 1.15 + 12, "the axis of symmetry", "lab")
    f.arrow(G[0] - L * c, G[1] - L * c, G[0] + L * c, G[1] + L * c, "acc", 1.8, 9)
    f.text(G[0] + L * c + 6, G[1] + L * c + 4, "u (major)")
    # dimensions
    f.hdim2(X(0), X(b), Y(0) + 26, "b", above=False)
    f.vdim2(X(0) - 26, Y(0), Y(b), "b", left=True)
    f.vdim2(X(b) + 22, Y(0), Y(t), "t")
    f.hdim2(X(t + r), X(b), Y(t) - 22, "w = b − t − r")
    f.label(X(t + r * 0.3), Y(t + r * 0.3), X(t + 34), Y(t + 34), "root radius r")
    # what each page measures
    x = 500
    f.text(x, 80, "Slenderness: L/r about y, z and v", "")
    f.text(x, 98, "(r_v the smallest radius of gyration)", "lab")
    f.text(x, 130, "Local buckling of a leg: w/t", "")
    f.text(x, 148, "(ASCE 10-97 3.7.3, the longer leg)", "lab")
    f.text(x, 180, "Section class: the leg's outstand", "")
    f.text(x, 198, "(SIA 263 Table 5b, the larger leg h/t)", "lab")
    f.text(x, 230, "An angle bolted by one leg is loaded", "")
    f.text(x, 248, "off its centroid G (eccentric end)", "lab")
    return f


# =====================================================================================
# Joints: a gusset plate's bolt group and a fillet weld
# =====================================================================================
def joint_plate():
    f = Fig("joint-plate", 900, 430, "A gusset plate's bolt group and a fillet weld",
            "Left: a member bolted onto a gusset plate by two gauge lines of three bolts, the "
            "member in tension pulling away from the joint: the pitch p between bolts on a "
            "line, the span between the outer lines, the end distance e_1 from the bolts to "
            "the plate's edge in the force's direction, the edge distance e_2 across, and the "
            "block that tears out: two shear planes along the outer gauge lines from the "
            "edge to the innermost bolt and the tension plane between them. Right: a fillet "
            "weld between two plates at the angle θ, its throat a (the height of the inscribed "
            "triangle) and its contact width s = a / cos(θ/2).")
    f.text(20, 26, "The bolt group in the plate", "t")
    # the plate (a polygon) and the member arriving from the right
    plate = [(70, 330), (70, 120), (200, 70), (420, 110), (420, 330)]
    f.poly(plate, "box", close=True)
    f.text(84, 316, "gusset plate", "lab")
    # the member: two lines, coming from the right, over the plate up to x = 160
    y0, y1 = 170, 280
    f.add(f'<rect x="150" y="{y0}" width="330" height="{y1 - y0}" '
          'style="fill:var(--wire);fill-opacity:.12;stroke:var(--wire);stroke-width:1.6"/>')
    f.arrow(440, (y0 + y1) / 2, 520, (y0 + y1) / 2, "wire", 2.2, 10)
    f.text(526, (y0 + y1) / 2 + 4, "N (tension)")
    # bolts: two gauge lines, three a line
    gl = [195, 255]
    xs = [215, 275, 335]
    for g in gl:
        f.path(f"M150,{g} L480,{g}", "thin dt")
        for x in xs:
            f.add(f'<circle cx="{x}" cy="{g}" r="7" style="fill:var(--bg);stroke:var(--ink);stroke-width:1.8"/>')
    # dimensions: pitch, span, e1 (bolt to the plate edge in the force direction), e2
    f.hdim2(xs[0], xs[1], gl[0] - 16, "p")
    f.vdim2(xs[2] + 50, gl[0], gl[1], "span")
    f.hdim2(xs[-1], 420, gl[1] + 34, "e_{1}", above=False)
    f.vdim2(xs[0] - 30, 330, gl[1], "e_{2}", left=True)
    # block shear: shear planes along the outer gauge lines, edge to innermost bolt; tension plane
    for g in gl:
        f.path(f"M{xs[0]},{g} L420,{g}", "", "stroke:var(--acc);stroke-width:2.6;fill:none")
    f.path(f"M{xs[0]},{gl[0]} L{xs[0]},{gl[1]}", "", "stroke:var(--acc);stroke-width:2.6;fill:none;stroke-dasharray:6 4")
    f.text(240, 372, "block shear: two shear planes (along the", "lab")
    f.text(240, 388, "outer gauge lines) and the tension plane", "lab")
    f.text(240, 404, "(dashed) between them", "lab")
    # the weld
    x0, y0w = 640, 300
    f.text(620, 26, "A fillet weld (in section)", "t")
    f.path(f"M{x0},{y0w} L{x0 + 210},{y0w}", "st")
    f.path(f"M{x0},{y0w} L{x0},{y0w - 210}", "st")
    f.add(f'<rect x="{x0 - 14}" y="{y0w - 210}" width="14" height="224" class="box"/>')
    f.add(f'<rect x="{x0 - 14}" y="{y0w}" width="224" height="14" class="box"/>')
    leg = 90
    f.poly([(x0, y0w), (x0 + leg, y0w), (x0, y0w - leg)], "", "fill:var(--acc);fill-opacity:.25;stroke:var(--acc);stroke-width:1.6", close=True)
    # throat: from the root, square to the face
    f.path(f"M{x0},{y0w} L{x0 + leg / 2},{y0w - leg / 2}", "", "stroke:var(--ink);stroke-width:1.6")
    f.text(x0 + leg / 2 + 6, y0w - leg / 2 - 4, "a (throat)")
    f.hdim2(x0, x0 + leg, y0w + 34, "s", above=False)
    f.vdim2(x0 - 30, y0w, y0w - leg, "s", left=True)
    f.arc(x0, y0w, 30, -90, 0, "", "stroke:var(--muted);stroke-width:1.2;fill:none")
    f.text(x0 + 36, y0w - 26, "θ", "i")
    f.text(620, 370, "s = a / cos(θ/2); at θ = 90°: s = a√2", "")
    f.text(620, 388, "(the inscribed triangle taken isosceles)", "lab")
    return f


def laps_splices():
    f = Fig("laps-splices", 900, 500, "Laps, splices and continuous members",
            "Top, in section: a member end lapped onto another angle's leg on its outside face, "
            "on its inside face out along the leg, or nested heel into heel inside it. Bottom: "
            "the plies a bolt passes through and its shear planes: a lap, two legs, one plane; "
            "a splice, a leg between an outer and an inner cover, two planes; a continuous "
            "member runs on through the joint with no bolt.")
    f.text(20, 26, "How an end meets the other member (in section)", "t")
    f.text(20, 46, "grey: the member bolted onto; orange: the end lapped onto it; black: a bolt", "lab")

    def angle(x, y, b, t, fx=1, fy=1, cls="box", style=""):
        pts = [(0, 0), (b, 0), (b, t), (t, t), (t, b), (0, b)]
        f.poly([(x + fx * px, y - fy * py) for px, py in pts], cls, style, close=True)

    other = "fill:var(--wire);fill-opacity:.18;stroke:var(--wire);stroke-width:1.6"
    bolt = "stroke:var(--ink);stroke-width:3"
    # outside face: B's leg under A's horizontal leg (B hangs below)
    angle(50, 190, 100, 10)
    angle(66, 200, 80, 10, 1, -1, "", other)
    f.path("M126,170 L126,220", "", bolt)
    f.text(110, 310, "on its outside face", "c")
    # inside face: B on A's horizontal leg, out along it, turned away from the heel
    angle(330, 190, 100, 10)
    angle(425, 180, 60, 10, -1, 1, "", other)
    f.path("M405,160 L405,200", "", bolt)
    f.text(390, 310, "on its inside face", "c")
    # nested: B inside A, heel into heel
    angle(620, 190, 100, 10)
    angle(630, 180, 80, 10, 1, 1, "", other)
    f.path("M690,160 L690,200", "", bolt)
    f.text(670, 310, "nested, heel into heel", "c")
    # plies and shear planes
    f.text(20, 350, "The plies a bolt passes through, and its shear planes", "t")

    def stack(x, plies, label, bolted):
        y = 378
        for name, h, st in plies:
            f.add(f'<rect x="{x}" y="{y}" width="140" height="{h}" style="{st}"/>')
            f.text(x + 150, y + h / 2 + 4, name, "lab")
            y += h
        if bolted:
            f.path(f"M{x + 70},368 L{x + 70},{y + 10}", "", "stroke:var(--ink);stroke-width:4")
            yy = 378
            for _, h, _ in plies[:-1]:
                yy += h
                f.path(f"M{x - 12},{yy} L{x + 152},{yy}", "", "stroke:var(--acc);stroke-width:2;stroke-dasharray:6 4")
        f.text(x + 70, 456, label, "c")
    grey = "fill:var(--fill);stroke:var(--muted);stroke-width:1"
    stack(40, [("leg of the end", 18, other), ("leg bolted onto", 18, grey)], "lap: one shear plane", True)
    stack(330, [("outer cover", 14, grey), ("leg", 18, other), ("inner cover", 14, grey)], "splice: two shear planes", True)
    stack(620, [("running on", 18, other)], "continuous: no bolt", False)
    f.text(330, 480, "dashed: a shear plane", "lab")
    return f

def polygon_shaft():
    f = Fig("polygon-shaft", 820, 452, "A polygonal pole shaft in section",
            "A 12-sided steel pole shaft in cross-section: D across the flats (outside), the wall "
            "t, the inside bend radius r at each corner, the flat width w of the inside face less "
            "the bends, and c, the farthest fibre at a corner, D / (2 cos(π/n)).")
    f.text(20, 26, "A polygonal shaft in section (n = 12)", "t")
    n, cx, cy = 12, 250, 230
    R_flat = 160.0          # half of D across flats, px
    t = 16.0
    def poly_pts(half_flat):
        rc = half_flat / math.cos(math.pi / n)
        return [(cx + rc * math.cos(math.pi / n * (2 * k + 1)), cy + rc * math.sin(math.pi / n * (2 * k + 1))) for k in range(n)]
    outer, inner = poly_pts(R_flat), poly_pts(R_flat - t)
    d = "M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in outer) + " Z M" + " L".join(f"{x:.1f},{y:.1f}" for x, y in reversed(inner)) + " Z"
    f.add(f'<path d="{d}" style="fill:var(--fill);stroke:var(--ink);stroke-width:1.6;fill-rule:evenodd"/>')
    # D across flats
    f.hdim2(cx - R_flat, cx + R_flat, cy + R_flat + 34, "D (across flats, outside)", above=False)
    f.path(f"M{cx - R_flat},{cy} L{cx - R_flat},{cy + R_flat + 40} M{cx + R_flat},{cy} L{cx + R_flat},{cy + R_flat + 40}", "thin dt")
    # wall t at the right flat
    f.hdim2(cx + R_flat - t, cx + R_flat, cy - 10, "t")
    # c to a corner
    corner = outer[0]
    f.path(f"M{cx},{cy} L{corner[0]:.1f},{corner[1]:.1f}", "acc")
    f.dot(cx, cy, 3)
    f.text((cx + corner[0]) / 2 - 30, (cy + corner[1]) / 2 + 30, "c = D / (2 cos(π/n))")
    # the flat width w on one inside face (the upper right one), less the bends
    a, b = inner[9], inner[10]
    mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
    ux, uy = (b[0] - a[0]), (b[1] - a[1])
    L = math.hypot(ux, uy); ux, uy = ux / L, uy / L
    nx, ny = (mx - cx), (my - cy); nl = math.hypot(nx, ny); nx, ny = nx / nl, ny / nl
    bend = 12
    p0 = (a[0] + ux * bend - nx * 18, a[1] + uy * bend - ny * 18)
    p1 = (b[0] - ux * bend - nx * 18, b[1] - uy * bend - ny * 18)
    f.arrow(p0[0], p0[1], p1[0], p1[1], "muted", 1.1, 7, both=True)
    f.text(p1[0] + 8, p1[1] + 22, "w: the flat less the bends")
    f.label(a[0] + 2, a[1] + 2, a[0] - 60, a[1] - 40, "inside bend radius r", end=True)
    x = 520
    f.text(x, 90, "w = (D − 2t) tan(π/n) − 2 r tan(π/n)", "")
    f.text(x, 108, "(r at most 4t; none given: corners", "lab")
    f.text(x, 124, "sharp, the widest flat: conservative)", "lab")
    f.text(x, 160, "Local buckling of the flats: w/t", "")
    f.text(x, 178, "(5.2.3.2.1, the permitted stresses)", "lab")
    f.text(x, 214, "c, the farthest fibre: the bending", "")
    f.text(x, 232, "stress Mc/I at a corner", "lab")
    return f


def line_parameters():
    f = Fig("line-parameters", 900, 470, "Wires, images and bundles",
            "Left: a span's cross-section with two wires i and j at their offsets and heights "
            "h_i, h_j above the ground, the image j′ of wire j as far below the ground surface "
            "as j is above it, the distance d_ij between the wires and D′_ij from i to the "
            "image; dashed, the plane at the complex depth p of the complex-depth method. "
            "Right: a bundle of four subconductors on a circle of radius R, spacing s, replaced "
            "by one equivalent wire at its centre.")
    f.text(20, 26, "A span's cross-section (looking along the line)", "t")
    g = 250                     # the ground surface
    f.path(f"M40,{g} L560,{g}", "gnd")
    f.text(548, g - 6, "ground", "e lab")
    i, j = (180, 90), (420, 150)
    jp = (j[0], 2 * g - j[1])
    f.ring(i[0], i[1], 7)
    f.ring(j[0], j[1], 7)
    f.text(i[0] - 12, i[1] - 10, "i", "e i")
    f.text(j[0] + 12, j[1] - 10, "j", "i")
    f.add(f'<circle cx="{jp[0]}" cy="{jp[1]}" r="7" style="fill:none;stroke:var(--wire);stroke-width:1.6;stroke-dasharray:3 3"/>')
    f.text(jp[0] + 12, jp[1] + 4, "j′ (image)", "i")
    f.path(f"M{i[0]},{i[1]} L{j[0]},{j[1]}", "acc")
    f.text((i[0] + j[0]) / 2, (i[1] + j[1]) / 2 - 10, "d_{ij}", "c")
    f.path(f"M{i[0]},{i[1]} L{jp[0]},{jp[1]}", "acc ds")
    f.text((i[0] + jp[0]) / 2 - 16, (i[1] + jp[1]) / 2 + 4, "D′_{ij}", "e")
    f.vdim2(i[0] - 40, g, i[1], "h_{i}", left=True)
    f.vdim2(j[0] + 50, g, j[1], "h_{j}")
    f.vdim2(j[0] + 50, g, jp[1], "h_{j}")
    f.path(f"M40,{g + 160} L560,{g + 160}", "thin ds")
    f.text(548, g + 154, "complex depth p (complex-depth method)", "e lab")
    # a bundle
    bx, by, R = 750, 170, 60
    f.text(640, 26, "A bundle of n = 4", "t")
    f.add(f'<circle cx="{bx}" cy="{by}" r="{R}" class="thin" style="stroke-dasharray:4 3"/>')
    pts = [(bx + R * math.cos(math.radians(45 + 90 * k)), by + R * math.sin(math.radians(45 + 90 * k))) for k in range(4)]
    for x, y in pts:
        f.ring(x, y, 6)
    f.path(f"M{pts[2][0]},{pts[2][1] - 14} L{pts[3][0]},{pts[3][1] - 14}", "thin")
    f.hdim2(pts[2][0], pts[3][0], pts[2][1] - 22, "s")
    f.path(f"M{bx},{by} L{pts[0][0]},{pts[0][1]}", "inkl")
    f.text(bx + 30, by + 14, "R", "i")
    f.dot(bx, by, 4, "acc")
    f.text(bx, by + R + 40, "R = s / (2 sin(π/n))", "c")
    f.text(bx, by + R + 60, "one equivalent wire at the centre:", "c lab")
    f.text(bx, by + R + 78, "GMR_{eq} = (n GMR R^{n−1})^{1/n}", "c")
    return f


def charge_simulation():
    f = Fig("charge-simulation", 900, 440, "The charge simulation",
            "Left: one subconductor of radius r in cross-section, n = 8 line charges q_j inside "
            "it on a circle of radius a = 0.3 r and 8 collocation points on its surface at the "
            "same angles, where the potential is made equal to the wire's voltage; the field is "
            "then evaluated at 360 points round the surface. Right: the subconductors of a "
            "bundle over perfectly conducting ground, each charge's image as far below the "
            "ground as the charge is above it.")
    f.text(20, 26, "One subconductor (n = 8 charges)", "t")
    cx, cy, r = 220, 230, 140
    a = 0.3 * r
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{r}" style="fill:var(--fill);stroke:var(--ink);stroke-width:1.8"/>')
    f.add(f'<circle cx="{cx}" cy="{cy}" r="{a}" class="thin" style="stroke-dasharray:3 3"/>')
    for k in range(8):
        t = 2 * math.pi * k / 8
        f.dot(cx + a * math.cos(t), cy + a * math.sin(t), 4, "acc")
        px, py = cx + r * math.cos(t), cy + r * math.sin(t)
        f.add(f'<path d="M{px - 6:.1f},{py - 6:.1f} L{px + 6:.1f},{py + 6:.1f} M{px - 6:.1f},{py + 6:.1f} L{px + 6:.1f},{py - 6:.1f}" style="stroke:var(--wire);stroke-width:2"/>')
    for k in range(0, 360, 6):
        t = math.radians(k)
        f.add(f'<circle cx="{cx + (r + 9) * math.cos(t):.1f}" cy="{cy + (r + 9) * math.sin(t):.1f}" r="1.1" style="fill:var(--muted)"/>')
    f.path(f"M{cx},{cy} L{cx + r},{cy}", "thin")
    f.text(cx + r * 0.65, cy + 16, "r", "i")
    f.path(f"M{cx},{cy} L{cx + a * math.cos(math.radians(-45)):.1f},{cy + a * math.sin(math.radians(-45)):.1f}", "thin")
    f.text(cx - a - 10, cy - a - 8, "a = 0.3 r", "e")
    f.text(400, 120, "● line charge q_{j} (inside)", "")
    f.text(400, 142, "× collocation point (surface):", "")
    f.text(400, 160, "potential = the wire's voltage", "lab")
    f.text(400, 186, "· the 360 points where the", "")
    f.text(400, 204, "gradient is evaluated", "lab")
    # bundle over ground with images
    gx, g = 620, 250
    f.text(600, 26, "A bundle over the ground", "t")
    f.path(f"M{gx},{g} L{gx + 260},{g}", "gnd")
    f.text(gx + 256, g - 6, "ground (perfect conductor)", "e lab")
    for dx in (-30, 30):
        x, y = gx + 130 + dx, 110
        f.ring(x, y, 9)
        f.add(f'<circle cx="{x}" cy="{2 * g - y}" r="9" style="fill:none;stroke:var(--wire);stroke-width:1.4;stroke-dasharray:3 3"/>')
    f.text(gx + 130, 90, "subconductors", "c")
    f.text(gx + 130, 2 * g - 110 + 32, "their images (−q)", "c lab")
    f.vdim2(gx + 220, g, 110, "h")
    f.vdim2(gx + 220, g, 2 * g - 110, "h")
    return f


def internal_clearance():
    f = Fig("internal-clearance", 900, 470, "Internal clearances at a structure",
            "A structure's body and crossarm seen along the line: a suspension string swung by "
            "the wind towards the body, its live end and the conductor at the clamp, an "
            "electrified grading ring there (a torus) and grounded fittings at its top. Each "
            "electrified part's smallest distance to the nearest "
            "member of the body, against the rule's required distance; the grounded fittings "
            "are measured against the electrified parts, not against the body.")
    f.text(20, 26, "At a structure, in a weather case (seen along the line)", "t")
    # body: two legs and bracing, a crossarm to the right
    lx, rx, top, bot = 150, 250, 70, 440
    f.path(f"M{lx},{bot} L{lx + 20},{top} M{rx},{bot} L{rx - 20},{top}", "st")
    for y0 in range(100, 440, 60):
        f.path(f"M{lx + 18 - (y0 - top) * 0.054},{y0} L{rx - 18 + (y0 + 60 - top) * 0.054},{y0 + 60}", "thin")
        f.path(f"M{rx - 18 + (y0 - top) * 0.054},{y0} L{lx + 18 - (y0 + 60 - top) * 0.054},{y0 + 60}", "thin")
    ay = 130
    f.path(f"M{rx - 22},{ay} L560,{ay} L{rx - 22},{ay + 40}", "st")
    f.text(568, ay + 4, "crossarm")
    # the string, swung towards the body by the wind
    sx, sy = 500, ay
    ang = math.radians(28)
    Ls = 150
    ex, ey = sx - Ls * math.sin(ang), sy + Ls * math.cos(ang)
    gf.string(f, sx, sy, ex, ey)
    f.add(f'<rect x="{sx - 7}" y="{sy}" width="14" height="10" class="box"/>')
    f.text(sx + 12, sy + 22, "grounded fittings", "lab")
    f.ring(ex, ey, 6)
    f.add(f'<ellipse cx="{ex:.1f}" cy="{ey - 6:.1f}" rx="26" ry="8" style="fill:none;stroke:var(--acc);stroke-width:2.4"/>')
    f.text(ex + 32, ey - 2, "grading ring (electrified)")
    f.text(ex + 32, ey + 18, "live end, conductor at the clamp", "lab")
    f.text(ex + 32, ey + 34, "(the string swung by the wind)", "lab")
    f.arrow(700, 330, 600, 330, "muted", 1.6, 8, dash=True)
    f.text(706, 334, "wind")
    # distances to the nearest member
    def near(px, py, qx, qy, s, dy=0):
        f.arrow(px, py, qx, qy, "acc", 1.4, 7, both=True)
        f.text((px + qx) / 2, (py + qy) / 2 - 8 + dy, s, "c")
    near(ex - 26, ey - 6, rx - 4, ey - 6, "")
    f.text(ex - 40, ey - 22, "d ≥ required?", "e")
    f.text(600, 380, "One row per structure, case and part:", "")
    f.text(600, 398, "its smallest distance, the member it is", "lab")
    f.text(600, 414, "nearest, the required distance", "lab")
    return f


def pole_buckling():
    f = Fig("pole-buckling", 760, 430, "A pole's buckling length",
            "A tapered wood pole fixed at the ground line, free at its top, height H above the "
            "ground: it buckles as half of a pin-ended column twice as long, so its buckling "
            "length is L_K = 2H; the slenderness takes the radius of gyration i = D/4 of the "
            "diameter D at mid-height.")
    f.text(20, 26, "A cantilever pole: L_{K} = 2H", "t")
    cx, g, top = 200, 380, 90
    d0, d1 = 30, 16
    f.add(f'<path class="box" d="M{cx - d0 / 2},{g} L{cx - d1 / 2},{top} L{cx + d1 / 2},{top} L{cx + d0 / 2},{g} Z"/>')
    ground(f, 80, 360, g)
    f.add(f'<rect x="{cx - 60}" y="{g}" width="120" height="30" class="fi"/>')
    f.text(cx + 66, g + 22, "fixed at the ground line", "lab")
    # the buckled shape (a quarter sine) and its mirrored continuation
    pts = [(cx + 60 * (1 - math.cos(math.pi / 2 * (g - y) / (g - top))), y) for y in range(g, top - 1, -6)]
    f.poly(pts, "acc")
    f.vdim2(cx - 70, g, top, "H", left=True)
    mid = (g + top) / 2
    f.path(f"M{cx - 50},{mid} L{cx + 50},{mid}", "thin dt")
    f.text(cx + 56, mid + 4, "mid-height: D, i = D/4", "lab")
    x = 420
    f.text(x, 120, "Fixed at the foot, free at the top:", "")
    f.text(x, 138, "half of a pin-ended column 2H long", "lab")
    f.text(x, 176, "L_{K} = 2H,  λ = L_{K} / i,  i = D/4", "")
    f.text(x, 194, "(D at mid-height: a tapered pole,", "lab")
    f.text(x, 210, "approximate either way)", "lab")
    return f


# =====================================================================================
# Load cases from the line to a structure
# =====================================================================================
def load_cases_flow():
    f = Fig("load-cases-flow", 910, 660, "How load cases reach a structure",
            "Left, OHL-Design: the weather cases feed the load case library; each structure "
            "takes the cases of its groups (the union of its groups' cases; in no group every "
            "case; in groups ticking none, none); the wires are solved in each case and the "
            "forces at the attachment points go to the line's own check. One arrow leaves the "
            "line: the structure's library cases, with their unfactored forces and the "
            "library's factors, in the line-values file. Right, OHL-Structure: the library "
            "cases, and the extra load cases taking a library case's unfactored forces with "
            "your factors, and the typed values all go into the load table, which is solved "
            "and checked.")
    f.text(20, 26, "How load cases reach a structure", "t")
    f.text(295, 52, "OHL-Design — the line", "c t")
    f.text(740, 52, "OHL-Structure — one placed structure", "c t")
    f.path("M585,40 L585,600", "dash")
    edge = {"box": "muted", "acc": "acc", "wire": "wire", "wire2": "wire2"}

    def box(x, y, w, title, a, b, kind="box"):
        f.add(f'<rect x="{x}" y="{y}" width="{w}" height="62" rx="6" class="box" '
              f'style="stroke:var({STROKE[edge[kind]]});stroke-width:{1 if kind == "box" else 1.6}"/>')
        cx = x + w / 2
        f.text(cx, y + 20, title, "c t")
        f.text(cx, y + 38, a, "c lab")
        f.text(cx, y + 54, b, "c lab")

    box(20, 66, 270, "Weather cases (.ohlwc)", "wind, ice, temperature", "no factors")
    box(20, 156, 270, "Load case library (.ohllc)", "a weather case + the wires + factors",
        "+ broken, removed wires, ice, snow…", "acc")
    box(20, 246, 270, "① Groups of structures", "each structure: its groups' cases",
        "(in no group: every case)")
    box(20, 336, 270, "② Wires solved in each case", "the force at every attachment point",
        "of every structure taking the case")
    box(20, 426, 270, "③ The line's check", "Checks › Structure loads: spans,",
        "allowable loads, fe, pole → usage")
    for y in (128, 218, 308, 398):
        f.arrow(155, y, 155, y + 26, "muted", 1.4)
    box(600, 246, 280, "Extra load cases (yours)", "1. a library case's forces × your factors",
        "2. loads on the structure itself")
    box(600, 336, 280, "④ Library cases", "its groups' cases, the library's",
        "factors (read-only here)", "acc")
    box(600, 426, 280, "Typed values", "numbers typed over the table,",
        "kept for this placed structure")
    box(600, 530, 280, "⑥ Load table → structure check", "every case: finite elements,",
        "members, pole, joints", "wire2")
    # (Drawn as the committed drawing has it: the head's corners the other way round.)
    f.path("M740.0,336.0 L740.0,313.6", "", "stroke:var(--acc);stroke-width:1.4;fill:none")
    f.path("M740.0,308.0 L743.4,316.0 L736.6,316.0 Z", "", "fill:var(--acc);stroke:none")
    f.text(748, 326, "unfactored forces", "sm")
    f.arrow(290, 367, 600, 367, "acc", 1.8)
    f.text(445, 358, "line-values file", "c sm")
    f.text(445, 386, "(Open in OHL-Structure…)", "c sm")
    f.path("M880,277 L896,277 M880,367 L896,367 M880,457 L896,457 M896,277 L896,561", "thin")
    f.arrow(896, 561, 880, 561, "muted", 1.4)
    f.text(20, 622, "Factors: a library case takes the library's (③ for the line, ④ in OHL-Structure: "
           "the same numbers). An extra case takes a library case's", "lab")
    f.text(20, 640, "unfactored forces and gives its own factors. Typed values replace the computed "
           "value as typed. The two checks (③ and ⑥) are made apart.", "lab")
    return f


FIGURES = [conventions_axes, angle_section, joint_plate, laps_splices, polygon_shaft, line_parameters, charge_simulation, internal_clearance, pole_buckling, catenary_span, weather_loads, wind_angles, wind_normal, transit, catenary_element, fe_section, span_cases,
           jumper_rod, jumper_support, heat_balance, temperature_limit, spotting_profile,
           wind_weight_span, capped_law, x_panel, pole_check, member_wind, face_solidity,
           shielding_plan, galloping_ellipse, galloping_loops, galloping_gap, galloping_sag,
           galloping_steps, lidar_classes,
           swing_band, fall_in, safety_section, jumper_gap, sheet_ranges, lowest_line,
           vertical_radial, vertical_arc, max_tension, bs_segment, field_pieces, field_cut,
           field_volume, field_blocks, field_cutoff, field_grid_step, field_parts,
           ice_jump, ice_jump_over_time, ice_jump_aside, load_cases_flow]


def main(argv):
    out = "docs/images/theory"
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
