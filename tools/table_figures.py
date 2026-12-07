#!/usr/bin/env python3
"""Write the drawings of the Tables page of the user guide (docs/images/tables/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/table_figures.py            # writes docs/images/tables/
    python3 -I tools/table_figures.py OUT --theme light|dark [--fit 760]
                                                 # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale. Palette,
style and helpers are the theory manual's (tools/theory_figures.py, itself on the
glossary's): colours as CSS custom properties switched by `prefers-color-scheme`, every
drawing paints its own background, system fonts only, nothing external loaded. Labels use
the tables' column names as their headers show them: after a change of a column's name,
change them here and run the script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glossary_figures as gf  # noqa: E402
import theory_figures as tf  # noqa: E402

Fig = tf.Fig


def rot(cx, cy, x, y, deg):
    """(x, y) relative to (cx, cy) turned `deg` counter-clockwise as seen (screen y down)."""
    a = math.radians(deg)
    return cx + x * math.cos(a) + y * math.sin(a), cy - x * math.sin(a) + y * math.cos(a)


def on(cx, cy, r, deg):
    """The point at radius r and screen angle `deg` (0 = +x, clockwise) about (cx, cy)."""
    return cx + r * math.cos(math.radians(deg)), cy + r * math.sin(math.radians(deg))


# =====================================================================================
# Structures: E, N, z and the orientation
# =====================================================================================
def structure_place():
    f = Fig("structure-place", 860, 400, "A structure's place: E, N, z and orientation",
            "Left, in plan: the structure's base at its easting E and northing N; its "
            "cross-arm direction, the structure's x axis to the right of the line, at the "
            "orientation in degrees counter-clockwise from east; the line ahead along its "
            "y axis. Right, from the side: the base height z, on the ground when a new row "
            "leaves it empty.")
    f.text(20, 26, "In plan: E, N and Orientation [°]", "t")
    ox, oy = 70, 340
    f.arrow(ox, oy, 420, oy, "muted", 1.2)
    f.arrow(ox, oy, ox, 50, "muted", 1.2)
    f.text(425, oy + 4, "east")
    f.text(ox, 44, "north", "c")
    cx, cy = 260, 190
    f.path(f"M{cx},{oy} L{cx},{cy}", "dash")
    f.path(f"M{ox},{cy} L{cx},{cy}", "dash")
    f.text(cx, oy + 18, "E [m]", "c")
    f.text(ox - 6, cy + 4, "N [m]", "e")
    ang = 30
    # the line ahead: the structure's y axis (90° from x)
    f.poly([rot(cx, cy, -150, 0, ang + 90), rot(cx, cy, 150, 0, ang + 90)], "wire")
    xa = rot(cx, cy, 120, 0, ang)
    xb = rot(cx, cy, -120, 0, ang)
    f.add(f'<path class="st" d="M{xb[0]:.1f},{xb[1]:.1f} L{xa[0]:.1f},{xa[1]:.1f}"/>')
    f.arrow(cx, cy, *rot(cx, cy, 150, 0, ang), "acc", 1.8)
    f.text(*rot(cx, cy, 160, -8, ang), "x (cross-arm, to the right)")
    f.arrow(cx, cy, *rot(cx, cy, 120, 0, ang + 90), "ink", 1.4)
    f.text(*rot(cx, cy, 130, 0, ang + 90), "y: ahead", "e")
    f.path(f"M{cx},{cy} L{cx + 110},{cy}", "dash")
    f.arc(cx, cy, 70, -ang, 0, "acc")
    f.text(cx + 78, cy - 14, "Orientation [°]")
    f.text(cx + 78, cy + 2, "counter-clockwise from east", "lab")
    f.add(f'<rect class="box" x="{cx - 8}" y="{cy - 8}" width="16" height="16"/>')
    # side view
    f.text(500, 26, "From the side: z [m]", "t")
    gx0, gx1, gy = 500, 830, 330
    tf.ground(f, gx0, gx1, gy)
    sx = 665
    f.add(f'<path class="st" d="M{sx - 30},{gy} L{sx},{110} L{sx + 30},{gy} '
          f'M{sx - 70},{150} L{sx + 70},{150}"/>')
    f.dot(sx, gy, 4.5, "acc")
    f.path(f"M{gx0},{gy + 40} L{gx1},{gy + 40}", "dash")
    f.text(gx0, gy + 56, "height datum", "lab")
    f.vdim2(sx + 50, gy + 40, gy, "z [m]")
    f.label(sx, gy, 560, 300, "base (empty in a new row: on the ground)", "e")
    return f


# =====================================================================================
# Sections: the bundle and its angle
# =====================================================================================
def bundle_angle():
    f = Fig("bundle-angle", 860, 330, "Bundle, spacing and bundle angle",
            "A phase's cross-section looking ahead along the line. Bundle: the number of "
            "subconductors; Spacing: the distance between neighbouring subconductors. At a "
            "bundle angle of 0 the two highest subconductors are level (a triple bundle: two "
            "side by side above one); a positive angle turns the bundle counter-clockwise, "
            "looking ahead.")
    f.text(20, 26, "Looking ahead along the line", "t")
    cases = [(2, 0, "Bundle 2, angle 0"), (3, 0, "Bundle 3, angle 0"),
             (4, 0, "Bundle 4, angle 0"), (4, 20, "Bundle 4, angle 20")]
    for k, (n, ang, cap) in enumerate(cases):
        cx, cy = 100 + k * 200, 160
        r = 50 / (2 * math.sin(math.pi / n))
        # angles of the subconductors: at 0 the two highest level
        base = 90 + 180 / n if n > 1 else 90
        pts = []
        for i in range(n):
            a = math.radians(base + 360 * i / n + ang)
            pts.append((cx + r * math.cos(a), cy - r * math.sin(a)))
        f.poly(pts + [pts[0]], "thin")
        for p in pts:
            f.ring(p[0], p[1], 7, "wire")
        f.path(f"M{cx - 70},{cy} L{cx + 70},{cy}", "dash")
        f.dot(cx, cy, 2.5, "muted")
        f.text(cx, 270, cap, "c")
        if k == 0:
            f.hdim2(pts[1][0], pts[0][0], cy - 30, "Spacing [m]")
        if ang:
            f.poly([rot(cx, cy, -70, 0, ang), rot(cx, cy, 70, 0, ang)], "acc", "stroke-dasharray:5 4")
            f.arc(cx, cy, 62, -ang, 0, "acc")
            f.text(cx + 30, cy + 70, "Bundle angle [°]", "c")
            f.text(cx + 30, cy + 86, "counter-clockwise", "c lab")
    f.text(430, 306, "the dashed line: level through the bundle's centre (the section's "
           "wire point)", "c lab")
    return f


# =====================================================================================
# Strings: from, to, clamp and the swing limits
# =====================================================================================
def string_parts():
    f = Fig("string-parts", 940, 400, "A string: From, To, Clamp and its swing limits",
            "Left: a suspension string hangs from its top (From: a point of the structure, "
            "or another string's wire point) to its wire point (To); its length is the "
            "distance between them; the wire runs through. Middle: a strain string at a "
            "dead end, lined up with its conductor. Right: the string's swing limits: Max "
            "swing from straight down in any direction, Max across the line, Max along it.")
    f.text(20, 26, "Clamp: suspension and strain", "t")
    # suspension
    ax, ay = 150, 90
    f.add(f'<path class="st" d="M40,{ay} L260,{ay}"/>')
    gf.ap(f, ax, ay)
    gf.string(f, ax, ay, ax, ay + 120)
    gf.wp(f, ax, ay + 120)
    f.path(gf.sag_path(30, ay + 150, ax, ay + 120, -10), "wire")
    f.path(gf.sag_path(ax, ay + 120, 270, ay + 150, -10), "wire")
    f.label(ax, ay, 190, 55, "From: its top")
    f.label(ax, ay + 120, 190, ay + 175, "To: its wire point")
    f.vdim2(ax + 26, ay, ay + 120, "Length [m]")
    f.text(150, 330, "suspension: the wire runs through", "c lab")
    # strain
    bx, by = 400, 150
    f.add(f'<path class="st" d="M{bx},{60} L{bx},{300} M{bx},{by - 40} L{bx - 30},{by}"/>')
    gf.ap(f, bx, by)
    gf.string(f, bx, by, bx + 90, by + 12)
    gf.wp(f, bx + 90, by + 12)
    f.path(gf.sag_path(bx + 90, by + 12, 560, by + 80, 30), "wire")
    f.text(440, 330, "strain: a dead end, lined up", "c lab")
    f.text(440, 346, "with its conductor", "c lab")
    # limits
    f.text(600, 26, "Max swing, Max across, Max along", "t")
    tx, ty, L = 710, 90, 170
    gf.ap(f, tx, ty)
    f.path(f"M{tx},{ty} L{tx},{ty + L + 20}", "dash")
    sw = 35
    ex, ey = tx + L * math.sin(math.radians(sw)), ty + L * math.cos(math.radians(sw))
    gf.string(f, tx, ty, ex, ey)
    gf.wp(f, ex, ey)
    f.arc(tx, ty, 80, 90, 90 - sw, "acc")
    f.text(tx + 40, ty + 105, "swing", "lab")
    f.text(620, 330, "Max swing [°]: from straight down, any direction", "lab")
    f.text(620, 348, "Max across [°]: seen along the line, either side", "lab")
    f.text(620, 366, "Max along [°]: seen across the line, either way", "lab")
    f.text(620, 388, "String checks compare the swing solved with them", "lab")
    return f


# =====================================================================================
# String shapes: at, sizes, offsets
# =====================================================================================
def string_shapes():
    f = Fig("string-shapes", 860, 450, "The shapes on a string",
            "A string from its top (0) to its wire point (1). At: a shape's centre along "
            "the string, a fraction of the length or metres from the top with m. A cylinder "
            "offset across (an arcing horn) with its diameter and length; a torus (a "
            "grading ring) with its outer diameter and tube; a box (the clamp) with its "
            "length, width and depth; a cone with its diameter at the end nearer the top "
            "and its end diameter.")
    f.text(20, 26, "Library label: one assembly; each row a shape on it", "t")
    tx, ty, L = 330, 70, 300
    f.add(f'<path class="st" d="M200,{ty} L460,{ty}"/>')
    gf.ap(f, tx, ty)
    gf.string(f, tx, ty, tx, ty + L)
    gf.wp(f, tx, ty + L)
    f.text(tx - 14, ty + 18, "0", "e")
    f.text(tx - 14, ty + L + 4, "1", "e")
    f.vdim2(tx - 70, ty, ty + 0.4 * L, "At = 0.4", left=True)
    # horn: cylinder offset across near the top
    hy = ty + 30
    f.add(f'<rect class="box" x="{tx + 55}" y="{hy - 25}" width="8" height="50"/>')
    f.hdim2(tx, tx + 59, hy - 34, "Offset across")
    f.label(tx + 63, hy - 20, 520, 70, "cylinder (a horn): Diameter, Length, State grounded")
    # shape at 0.4
    sy = ty + 0.4 * L
    f.add(f'<circle cx="{tx}" cy="{sy}" r="14" class="box"/>')
    f.label(tx + 14, sy, 520, sy + 10, "sphere: Diameter")
    # torus near the wire point
    ry = ty + 0.9 * L
    f.add(f'<ellipse cx="{tx}" cy="{ry}" rx="60" ry="12" '
          f'style="fill:none;stroke:var(--muted);stroke-width:7;stroke-opacity:.45"/>')
    f.hdim2(tx - 60, tx + 60, ry - 24, "Diameter (outer)")
    f.label(tx + 60, ry, 520, ry - 20, "torus (a grading ring): Diameter, Tube")
    # box clamp at 1
    f.add(f'<rect class="box" x="{tx - 20}" y="{ty + L - 6}" width="40" height="14"/>')
    f.label(tx + 20, ty + L + 2, 520, ty + L + 26, "box (the clamp): Length, Width, Depth")
    # cone at the side
    cx0, cy0 = 120, 200
    f.add(f'<path class="box" d="M{cx0 - 30},{cy0} L{cx0 + 30},{cy0} L{cx0 + 10},{cy0 + 80} '
          f'L{cx0 - 10},{cy0 + 80} Z"/>')
    f.hdim2(cx0 - 30, cx0 + 30, cy0 - 10, "Diameter")
    f.hdim2(cx0 - 10, cx0 + 10, cy0 + 100, "End diameter", above=False)
    f.text(cx0, cy0 + 130, "cone: top end, wire-point end", "c lab")
    f.text(430, 438, "State: grounded (structure's potential), electrified (the line's), "
           "insulated (the insulator: drawn, no clearance target)", "c lab")
    return f


# =====================================================================================
# Jumpers: angle from and angle to
# =====================================================================================
def jumper_angles():
    f = Fig("jumper-angles", 860, 360, "A jumper's ends: Angle from and Angle to",
            "A jumper between the strain strings of two sections at an angle structure, "
            "seen from the side. At each clamp it leaves at its angle from the strain "
            "string's line, turned towards its load (downwards); empty: 30 degrees. Its "
            "sag below its ends or its length, at its temperature; a helping string may hold "
            "it up.")
    f.text(20, 26, "Angle from [°], Angle to [°] (empty: 30)", "t")
    f.add('<path class="st" d="M430,40 L430,320 M330,110 L530,110"/>')
    # left strain string and conductor
    gf.ap(f, 360, 110)
    gf.string(f, 360, 110, 260, 130)
    gf.wp(f, 260, 130)
    f.path(gf.sag_path(30, 170, 260, 130, 30), "wire")
    gf.ap(f, 500, 110)
    gf.string(f, 500, 110, 600, 130)
    gf.wp(f, 600, 130)
    f.path(gf.sag_path(600, 130, 830, 170, 30), "wire")
    # the jumper leaves each clamp 30° from its strain string's line (from the
    # clamp towards the string's top), turned towards its load (down)
    a0 = math.degrees(math.atan2(110 - 130, 360 - 260))      # towards the top, screen
    a1 = math.degrees(math.atan2(110 - 130, 500 - 600)) % 360
    t0, t1 = math.radians(a0 + 30), math.radians(a1 - 30)
    k = 230
    P = [(260, 130), (260 + k * math.cos(t0), 130 + k * math.sin(t0)),
         (600 + k * math.cos(t1), 130 + k * math.sin(t1)), (600, 130)]
    pts = []
    for i in range(41):
        t = i / 40
        c = [(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3]
        pts.append((sum(c[j] * P[j][0] for j in range(4)), sum(c[j] * P[j][1] for j in range(4))))
    f.poly(pts, "wire2")
    f.arc(260, 130, 60, a0, a0 + 30, "acc")
    f.label(*on(260, 130, 60, a0 + 15), 200, 185, "Angle from", "e")
    f.arc(600, 130, 60, a1 - 30, a1, "acc")
    f.label(*on(600, 130, 60, a1 - 15), 660, 185, "Angle to")
    low = max(p[1] for p in pts)
    f.vdim2(400, 130, low, "Sag [m]", left=True)
    f.text(430, low + 30, "the jumper (From: the left wire point, To: the right one)", "c lab")
    f.text(430, 350, "each angle from the strain string's line (clamp to the string's top), "
           "turned towards the load; empty: 30°", "c lab")
    return f


# =====================================================================================
# Span points and loads: at, end, load
# =====================================================================================
def span_point_at():
    f = Fig("span-point-at", 860, 360, "Where a span point is: At",
            "A span from its back structure to the structure ahead, seen from the side. A "
            "point At 0.25 (a fraction of the span), At 120 m (from the back structure, "
            "along the span) or At st. 1520 m (a station on the span's alignment). A body "
            "on a point (a marker ball) with its load in N; a spread from its At point to "
            "its End point with its load in N/m.")
    f.text(20, 26, "At: a fraction, metres from the back structure, or a station", "t")
    x0, y0, x1, y1 = 90, 90, 790, 110
    f.add(f'<path class="st" d="M{x0},{y0 - 50} L{x0},{320} M{x1},{y1 - 50} L{x1},{320}"/>')
    sag = 120
    wire = gf.sag_path(x0, y0, x1, y1, sag)
    f.path(wire, "wire")

    def at(t):
        return x0 + (x1 - x0) * t, y0 + (y1 - y0) * t + 4 * sag * t * (1 - t)

    p = at(0.25)
    f.dot(*p, 4.5, "acc")
    f.label(p[0], p[1], p[0] - 20, p[1] + 50, "At 0.25", "e")
    f.hdim2(x0, p[0], 300, "0.25 of the span", above=False)
    q = at(0.45)
    f.add(f'<circle cx="{q[0]:.1f}" cy="{q[1] + 12:.1f}" r="12" class="box"/>')
    f.dot(*q, 4.5, "acc")
    f.label(q[0], q[1] + 24, q[0] + 10, 270, "At 120 m: a body (marker ball), Load [N]")
    a, b = at(0.62), at(0.8)
    pts = [at(0.62 + 0.18 * k / 20) for k in range(21)]
    f.poly(pts, "w3l", "stroke-width:5;stroke-opacity:.5")
    f.dot(*a, 4.5, "acc")
    f.dot(*b, 4.5, "acc")
    f.label(a[0], a[1], a[0] - 30, a[1] - 60, "At: where the spread starts", "e")
    f.label(b[0], b[1], b[0] + 20, b[1] - 70, "End: where it ends")
    f.text((a[0] + b[0]) / 2, max(a[1], b[1]) + 34, "a spread: Load [N/m]", "c")
    f.text(x0, 340, "back structure", "c lab")
    f.text(x1, 340, "ahead", "c lab")
    return f


# =====================================================================================
# Alignments: start station and station equations
# =====================================================================================
def stations():
    f = Fig("stations", 860, 260, "Start station and station equations",
            "An alignment from its first point. The stations shown along it start at its "
            "start station (here 1250 m) and run on; at a station equation 1500 = 1600 the "
            "station shown jumps from 1500 to 1600 and goes on from there.")
    f.text(20, 26, "Start station [m] and Station equations of an alignment", "t")
    y = 140
    xs = [60, 300, 560, 800]
    f.poly([(xs[0], y), (xs[1], y - 30), (xs[2], y + 10), (xs[3], y - 20)], "acc")
    for x, yy, lab in [(xs[0], y, "1"), (xs[1], y - 30, "2"), (xs[2], y + 10, "3"),
                       (xs[3], y - 20, "4")]:
        f.ring(x, yy, 6, "acc")
        f.text(x, yy - 16, f"point {lab}", "c lab")
    f.text(xs[0], y + 30, "1250 (start station)", "c")
    f.text(xs[1], y + 2, "1500 = 1600", "c")
    f.text(xs[2], y + 40, "1850", "c")
    f.text(xs[3], y + 10, "2090", "c")
    f.text(430, 230, "stations shown along it: 1250 … 1500, then 1600 … ; a place typed as "
           "st. 1550 is in the gap and refused", "c lab")
    return f


# =====================================================================================
# Spacers
# =====================================================================================
def spacer():
    f = Fig("spacer", 860, 300, "An interphase spacer",
            "Two conductors of the same span seen from the side, one above the other. An "
            "interphase spacer joins a span point on each (its ends a and b). Its length: "
            "empty, the distance between its ends where the wires hang at stringing. "
            "Force: its axial force in the weather case shown, tension positive; State: ok, "
            "slack, or over its compression limit.")
    f.text(20, 26, "a and b: a span point on each conductor of one span", "t")
    x0, x1 = 80, 780
    f.add(f'<path class="st" d="M{x0},40 L{x0},280 M{x1},40 L{x1},280"/>')
    f.path(gf.sag_path(x0, 80, x1, 80, 60), "wire")
    f.path(gf.sag_path(x0, 160, x1, 160, 70), "wire2")
    xm = (x0 + x1) / 2
    ya, yb = 80 + 60, 160 + 70
    gf.string(f, xm, ya, xm, yb)
    f.dot(xm, ya, 4.5, "acc")
    f.dot(xm, yb, 4.5, "acc")
    f.label(xm, ya, xm + 60, ya - 30, "a: section, span point")
    f.label(xm, yb, xm + 60, yb + 30, "b: section, span point")
    f.vdim2(xm - 30, ya, yb, "Length [m]", left=True)
    f.text(430, 290, "Force [N]: + tension, − compression; State: ok, slack, or over its "
           "compression limit (Compression [N])", "c lab")
    return f


FIGURES = [structure_place, bundle_angle, string_parts, string_shapes, jumper_angles,
           span_point_at, stations, spacer]


def main(argv):
    out = "docs/images/tables"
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
