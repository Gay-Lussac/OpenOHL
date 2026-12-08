#!/usr/bin/env python3
"""Write the drawings of OHL-Structure's Geometry, Body and Design pages
(docs/images/structure-app/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/structure_app_figures.py            # writes docs/images/structure-app/
    python3 -I tools/structure_app_figures.py OUT --theme light|dark [--fit 760]
                                                         # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale.
Palette, style and helpers are the theory manual's (tools/theory_figures.py, itself on
the glossary's): colours as CSS custom properties switched by `prefers-color-scheme`,
every drawing paints its own background, system fonts only, nothing external loaded.
Labels use the user guide's words for the panels' fields: after a change of a page or a
field's name, change them here and run the script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig = tf.Fig


def node(f, x, y, r=3.2):
    f.dot(x, y, r)


def face(f, x0, w0, x1, w1, yb, yt):
    """The four corners of a face: bottom left, bottom right, top left, top right."""
    return (x0 - w0 / 2, yb), (x0 + w0 / 2, yb), (x1 - w1 / 2, yt), (x1 + w1 / 2, yt)


# =====================================================================================
# Legs and panels: the widths, the panel tops, a width given (the slope changes)
# =====================================================================================
def legs_and_panels():
    f = Fig("legs-and-panels", 860, 490, "Legs and panels: the generator's widths and levels",
            "Left, a body seen across the line: the feet's width at the level of the feet, "
            "four panels each up to its top, the last panel's top the waist with the waist's "
            "width; the second panel's top has a width of its own ticked, so the legs bend "
            "there and the body above is straighter. Horizontals at the panels' tops. Right, "
            "the same in plan: across (x) and along (y) widths at the feet and at the waist.")
    f.text(20, 26, "Legs and panels: widths across and along, a top per panel", "t")
    cx, yb = 250, 420
    levels = [420, 330, 250, 180, 120]
    widths = [260, 170, 120, 100, 80]          # the second panel's top given (170), the rest on lines
    pts = []
    for y, w in zip(levels, widths):
        pts.append(((cx - w / 2, y), (cx + w / 2, y)))
    # legs
    f.poly([p[0] for p in pts], "st")
    f.poly([p[1] for p in pts], "st")
    # horizontals and X bracing
    for k in range(1, len(pts)):
        (l0, r0), (l1, r1) = pts[k - 1], pts[k]
        f.path(f"M{l1[0]:.1f},{l1[1]} L{r1[0]:.1f},{r1[1]}", "inkl")
        f.path(f"M{l0[0]:.1f},{l0[1]} L{r1[0]:.1f},{r1[1]} M{r0[0]:.1f},{r0[1]} L{l1[0]:.1f},{l1[1]}",
               "thin")
        f.text(cx - widths[k] / 2 - 14 - (widths[k - 1] - widths[k]) / 4, (levels[k - 1] + levels[k]) / 2 + 4,
               f"panel {k}", "e lab")
    for (l, r) in pts:
        node(f, *l)
        node(f, *r)
    f.hdim2(cx - 130, cx + 130, yb + 18, "feet: across", above=False)
    f.hdim2(cx - 40, cx + 40, 96, "waist: across")
    f.hdim2(cx - 85, cx + 85, 316, "width (ticked)", above=True)
    # levels on the right
    xr = cx + 190
    for k, y in enumerate(levels):
        f.path(f"M{cx + widths[k] / 2 + 6:.1f},{y} L{xr - 6},{y}", "dash")
        f.text(xr, y + 4, "feet at (level of the feet)" if k == 0 else f"top of panel {k}"
               + (" = the waist" if k == len(levels) - 1 else ""), "lab")
    f.text(cx, 478, "seen across the line (the x–z face)", "c lab")
    # plan
    px, py = 640, 250
    f.text(px, 120, "in plan", "c")
    f.poly([(px - 90, py - 70), (px + 90, py - 70), (px + 90, py + 70), (px - 90, py + 70)], "st", close=True)
    f.poly([(px - 30, py - 22), (px + 30, py - 22), (px + 30, py + 22), (px - 30, py + 22)], "inkl", close=True)
    for sx in (-1, 1):
        for sy in (-1, 1):
            f.path(f"M{px + sx * 90},{py + sy * 70} L{px + sx * 30},{py + sy * 22}", "thin")
    f.hdim2(px - 90, px + 90, py + 92, "feet: across (x)", above=False)
    f.vdim2(px + 112, py - 70, py + 70, "along (y)")
    f.text(px, py + 4, "waist", "c lab")
    f.arrow(px, py + 150, px, py + 120, "muted", 1.2, 7)
    f.text(px + 8, py + 150, "ahead (y)", "lab")
    return f


# =====================================================================================
# Bracing patterns, redundants and plan bracing
# =====================================================================================
def bracing_patterns():
    f = Fig("bracing-patterns", 860, 450, "A panel's bracing, redundants and plan bracing",
            "Top row, one face of a panel with each bracing: single (one diagonal, bottom left "
            "to top right), X (both diagonals, crossing without a joint), K (from the bottom "
            "corners to a joint in the middle of the top), diamond (between joints in the "
            "middle of the four edges) and Warren (one diagonal alternating from panel to "
            "panel, two panels shown). Bottom left, redundants on an X face: one level, a joint "
            "at the crossing braced to the legs' middles; two levels, the halves' middles "
            "braced too. Bottom right, plan bracing at a panel's top: X (corner to corner) and "
            "diamond (between the horizontals' middles, with a cross to a joint at the "
            "centre).")
    f.text(20, 26, "Bracing, redundants and plan bracing", "t")
    w, h, top = 110, 120, 70

    def frame(x0, y0, w=w, h=h, horiz=True):
        f.path(f"M{x0},{y0 + h} L{x0},{y0} M{x0 + w},{y0 + h} L{x0 + w},{y0}", "st")
        if horiz:
            f.path(f"M{x0},{y0} L{x0 + w},{y0}", "inkl")
        f.path(f"M{x0},{y0 + h} L{x0 + w},{y0 + h}", "thin")

    xs = [30, 190, 350, 510, 690]
    names = ["single", "x", "k", "diamond", "warren"]
    for x0, name in zip(xs, names):
        if name == "warren":
            hh = h / 2
            frame(x0, top, w, hh)
            frame(x0, top + hh, w, hh)
            f.path(f"M{x0},{top + h} L{x0 + w},{top + hh} L{x0},{top}", "acc")
        else:
            frame(x0, top)
        if name == "single":
            f.path(f"M{x0},{top + h} L{x0 + w},{top}", "acc")
        elif name == "x":
            f.path(f"M{x0},{top + h} L{x0 + w},{top} M{x0 + w},{top + h} L{x0},{top}", "acc")
        elif name == "k":
            f.path(f"M{x0},{top + h} L{x0 + w / 2},{top} L{x0 + w},{top + h}", "acc")
            node(f, x0 + w / 2, top)
        elif name == "diamond":
            m = [(x0 + w / 2, top), (x0 + w, top + h / 2), (x0 + w / 2, top + h), (x0, top + h / 2)]
            f.poly(m, "acc", close=True)
            for p in m:
                node(f, *p)
        f.text(x0 + w / 2, top + h + 22, name, "c")
    # redundants
    y2 = 260
    for k, (x0, title) in enumerate(((30, "redundants: one"), (190, "redundants: two"))):
        frame(x0, y2)
        f.path(f"M{x0},{y2 + h} L{x0 + w},{y2} M{x0 + w},{y2 + h} L{x0},{y2}", "st")
        c = (x0 + w / 2, y2 + h / 2)
        lm, rm = (x0, y2 + h / 2), (x0 + w, y2 + h / 2)
        f.path(f"M{lm[0]},{lm[1]} L{c[0]},{c[1]} L{rm[0]},{rm[1]}", "acc")
        for p in (c, lm, rm):
            node(f, *p)
        if k == 1:
            for (ax, ay) in ((x0, y2), (x0 + w, y2), (x0, y2 + h), (x0 + w, y2 + h)):
                mx, my = (ax + c[0]) / 2, (ay + c[1]) / 2
                tx = lm[0] if ax == x0 else rm[0]
                f.path(f"M{mx},{my} L{tx},{lm[1]}", "acc")
                node(f, mx, my)
        f.text(x0 + w / 2, y2 + h + 22, title, "c")
    f.text(20, 438, "Redundants cut the main diagonals (and the legs at mid-panel) into shorter "
           "lengths, in their own group.", "lab")
    # plan bracing
    for k, (x0, title) in enumerate(((470, "plan: x"), (650, "plan: diamond"))):
        s = 110
        f.poly([(x0, y2), (x0 + s, y2), (x0 + s, y2 + s), (x0, y2 + s)], "st", close=True)
        if k == 0:
            f.path(f"M{x0},{y2} L{x0 + s},{y2 + s} M{x0 + s},{y2} L{x0},{y2 + s}", "acc")
        else:
            m = [(x0 + s / 2, y2), (x0 + s, y2 + s / 2), (x0 + s / 2, y2 + s), (x0, y2 + s / 2)]
            f.poly(m, "acc", close=True)
            f.path(f"M{m[0][0]},{m[0][1]} L{m[2][0]},{m[2][1]} M{m[1][0]},{m[1][1]} L{m[3][0]},{m[3][1]}", "acc")
            for p in m + [(x0 + s / 2, y2 + s / 2)]:
                node(f, *p)
        f.text(x0 + s / 2, y2 + s + 22, title, "c")
    f.text(560, y2 - 14, "seen from above, at a panel's top", "c lab")
    return f


# =====================================================================================
# Crossarms and the peak
# =====================================================================================
def crossarms():
    f = Fig("crossarms", 860, 410, "Crossarms and the peak",
            "Left, a triangular crossarm: four chords from the body face (the lower and the "
            "upper root joints, ahead and back) to one tip at the attachment point, which is "
            "put on the tip. Middle, a rectangular crossarm: a bottom tip at the point, a top "
            "tip above it at the level of the upper roots, a vertical and diagonals. Right, "
            "several points on one arm: the outermost at the tip, the inner one on a section "
            "of the arm; above, the peak, a tip above the top of the body (or one at each "
            "earth-wire point ticked).")
    f.text(20, 26, "Crossarms (one per point, or several points on one arm) and the peak", "t")
    f.text(20, 392, "Seen across the line: each arm's chords ahead and back lie behind each other.",
           "lab")

    def body(x0, yb, yt, w=60):
        f.path(f"M{x0 - w / 2},{yb} L{x0 - w / 2},{yt} M{x0 + w / 2},{yb} L{x0 + w / 2},{yt}", "st")
        f.path(f"M{x0 - w / 2},{yt} L{x0 + w / 2},{yt}", "inkl")
        return x0 + w / 2

    # triangular
    x0, yb, yt = 80, 340, 120
    face_x = body(x0, yb, yt)
    lo, up = 260, 200
    tip = (face_x + 160, lo)
    f.path(f"M{face_x},{lo} L{tip[0]},{tip[1]} L{face_x},{up}", "acc")
    f.path(f"M{face_x},{up} L{face_x},{lo}", "inkl")
    node(f, face_x, lo)
    node(f, face_x, up)
    tf.gf.ap(f, *tip)
    f.add(f'<path class="str" d="M{tip[0]},{tip[1]} L{tip[0]},{tip[1] + 60}"/>')
    f.label(face_x, lo, face_x + 30, lo + 40, "lower root")
    f.label(face_x, up, face_x + 40, up - 30, "upper root")
    f.label(tip[0], tip[1], tip[0] - 10, tip[1] - 50, "tip = the point", end=True)
    f.text(face_x + 80, 375, "triangular", "c")
    # rectangular
    x0 = 360
    face_x = body(x0, yb, yt)
    tb = (face_x + 160, lo)
    tt = (face_x + 160, up)
    f.path(f"M{face_x},{lo} L{tb[0]},{tb[1]} L{tt[0]},{tt[1]} L{face_x},{up}", "acc")
    f.path(f"M{face_x},{lo} L{tt[0]},{tt[1]}", "acc")
    f.path(f"M{face_x},{up} L{face_x},{lo}", "inkl")
    for p in ((face_x, lo), (face_x, up), tt):
        node(f, *p)
    tf.gf.ap(f, *tb)
    f.add(f'<path class="str" d="M{tb[0]},{tb[1]} L{tb[0]},{tb[1] + 60}"/>')
    f.label(tt[0], tt[1], tt[0] - 20, tt[1] - 40, "top tip", end=True)
    f.label(tb[0], tb[1], tb[0] - 30, tb[1] + 75, "bottom tip = the point", end=True)
    f.text(face_x + 80, 375, "rectangular", "c")
    # one arm, two points; the peak
    x0 = 660
    face_x = body(x0, yb, yt, 40)
    tip = (face_x + 130, lo)
    mid = (face_x + 65, lo)
    f.path(f"M{face_x},{lo} L{tip[0]},{tip[1]} L{face_x},{up}", "acc")
    f.path(f"M{mid[0]},{mid[1]} L{mid[0]},{up + (lo - up) / 2}", "acc")
    tf.gf.ap(f, *tip)
    tf.gf.ap(f, *mid)
    for p in (tip, mid):
        f.add(f'<path class="str" d="M{p[0]},{p[1]} L{p[0]},{p[1] + 45}"/>')
    f.text(face_x + 60, 375, "several points on one arm", "c")
    ptip = (x0, yt - 60)
    f.path(f"M{x0 - 20},{yt} L{ptip[0]},{ptip[1]} L{x0 + 20},{yt}", "acc")
    node(f, *ptip)
    f.label(ptip[0], ptip[1], ptip[0] - 40, ptip[1] - 4, "peak: height above the top", end=True)
    return f


# =====================================================================================
# Extensions: the piece below the feet, a leg extension
# =====================================================================================
def extension_piece():
    f = Fig("extension-piece", 860, 430, "An extension's piece and a leg made longer",
            "Left, a body standing on an extension: under every foot a joint dz lower along "
            "the foot's leg, with the foot's support, a leg member to the foot and the faces "
            "braced (legs only, single diagonal or X bracing; horizontals on request); "
            "everything above the feet rises by dz. Right, a leg extension: one leg one dz "
            "longer than the others, its support lower along its leg.")
    f.text(20, 26, "An extension: its piece below the feet, and one leg longer", "t")
    # left: body + piece
    cx, yf, dz = 260, 250, 80
    wf, wt = 200, 90
    top = 90
    f.path(f"M{cx - wf / 2},{yf} L{cx - wt / 2},{top} L{cx + wt / 2},{top} L{cx + wf / 2},{yf}", "st")
    f.path(f"M{cx - wf / 2},{yf} L{cx + wf / 2},{yf}", "inkl")
    slope = (wf - wt) / 2 / (yf - top)
    wb = wf + 2 * slope * dz
    bl, br = (cx - wb / 2, yf + dz), (cx + wb / 2, yf + dz)
    f.path(f"M{cx - wf / 2},{yf} L{bl[0]:.1f},{bl[1]} M{cx + wf / 2},{yf} L{br[0]:.1f},{br[1]}", "acc")
    f.path(f"M{bl[0]:.1f},{bl[1]} L{cx + wf / 2},{yf} M{br[0]:.1f},{br[1]} L{cx - wf / 2},{yf}", "acc")
    for x, y in ((cx - wf / 2, yf), (cx + wf / 2, yf), bl, br):
        node(f, x, y)
    for x, y in (bl, br):
        f.path(f"M{x:.1f},{y} L{x - 9:.1f},{y + 15} L{x + 9:.1f},{y + 15} Z", "st", "stroke-width:1.8")
    f.vdim2(cx + wb / 2 + 40, yf, yf + dz, "dz")
    f.label(cx - wf / 2, yf, cx - wf / 2 - 30, yf - 40, "the body's foot", end=True)
    f.label(bl[0], bl[1] + 8, bl[0] + 40, bl[1] + 40, "the piece's joint (support)", end=False)
    f.text(cx, 415, "Build the piece: X bracing", "c")
    # right: leg extension
    cx2 = 610
    f.path(f"M{cx2 - wf / 2},{yf} L{cx2 - wt / 2},{top} L{cx2 + wt / 2},{top} L{cx2 + wf / 2},{yf}", "st")
    f.path(f"M{cx2 - wf / 2},{yf} L{cx2 + wf / 2},{yf}", "inkl")
    ldz = 50
    lx = cx2 + wf / 2 + slope * ldz * 2
    f.path(f"M{cx2 + wf / 2},{yf} L{lx:.1f},{yf + ldz}", "acc")
    for x, y in ((cx2 - wf / 2, yf), (lx, yf + ldz)):
        f.path(f"M{x:.1f},{y} L{x - 9:.1f},{y + 15} L{x + 9:.1f},{y + 15} Z", "st", "stroke-width:1.8")
        node(f, x, y)
    node(f, cx2 + wf / 2, yf)
    f.vdim2(lx + 36, yf, yf + ldz, "leg dz")
    f.label(lx, yf + ldz, lx - 70, yf + ldz + 50, "leg A: its support lower along its leg", end=True)
    f.text(cx2, 415, "+ Leg: one leg longer (A: x > 0, y > 0)", "c")
    return f


# =====================================================================================
# The pole's outline
# =====================================================================================
def pole_outline():
    f = Fig("pole-outline", 860, 420, "A pole's outline: a diameter at each height",
            "Left, a pole seen from the side: rows of the outline at z = 0 (the feet, the "
            "ground line), at a height half-way up and at the top, each with its diameter; "
            "the outside lines are straight between them; the embedment below the ground "
            "line. Right, the cross-section: round, or a regular polygon whose diameter is "
            "across the flats; the circumference shown in the table is π D for a round pole "
            "and n D tan(π/n) for a polygon of n sides.")
    f.text(20, 26, "The Outline: a diameter at each height, straight between them", "t")
    cx, g, top = 240, 330, 70
    rows = [(g, 70), ((g + top) / 2, 50), (top, 28)]
    left = [(cx - d / 2, y) for y, d in rows]
    right = [(cx + d / 2, y) for y, d in rows]
    f.poly(left, "st")
    f.poly(right, "st")
    f.path(f"M{cx - 35},{g} L{cx - 35},{g + 50} L{cx + 35},{g + 50} L{cx + 35},{g}", "dash")
    tf.ground(f, cx - 140, cx + 140, g)
    f.vdim2(cx - 70, g, g + 50, "embedment", left=True)
    for k, (y, d) in enumerate(rows):
        f.path(f"M{cx - d / 2},{y} L{cx + d / 2},{y}", "inkl")
        f.path(f"M{cx + d / 2 + 6},{y} L{cx + 144},{y}", "dash")
        f.text(cx + 150, y + 4, ["row 1: z = 0 (the feet)", "row 2: + Height",
                                 "row 3: the top"][k] + f", diameter D_{{{k + 1}}}", "lab")
    f.text(cx, 400, "seen from the side", "c lab")
    # sections
    for k, (px, title) in enumerate(((640, "round: circumference π D"),
                                     (640, "polygon, n sides: n D tan(π/n); D across the flats"))):
        py = 140 if k == 0 else 300
        r = 55
        if k == 0:
            f.arc(px, py, r, 0, 360, "st", n=90)
        else:
            n = 8
            R = r / math.cos(math.pi / n)
            pts = [(px + R * math.cos(2 * math.pi * (i + 0.5) / n), py + R * math.sin(2 * math.pi * (i + 0.5) / n))
                   for i in range(n)]
            f.poly(pts, "st", close=True)
        f.hdim2(px - r, px + r, py, "D", above=True)
        f.text(px, py + r + 26 + (10 if k else 0), title, "c")
    return f


FIGURES = [legs_and_panels, bracing_patterns, crossarms, extension_piece, pole_outline]


def main(argv):
    out = "docs/images/structure-app"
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
