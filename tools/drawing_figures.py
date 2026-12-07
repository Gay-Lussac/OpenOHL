#!/usr/bin/env python3
"""Write the drawings of the drawing windows' and the views' help pages
(docs/images/plans/*.svg): Profile sheets, the plans, the cross-section.

Standard library only; run from the repository root with

    python3 -I tools/drawing_figures.py            # writes docs/images/plans/
    python3 -I tools/drawing_figures.py OUT --theme light|dark [--fit 760]
                                                   # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale. Palette,
style and helpers are the theory manual's (tools/theory_figures.py, itself on the
glossary's): colours as CSS custom properties switched by `prefers-color-scheme`, every
drawing paints its own background, system fonts only, nothing external loaded. Labels use
the user guide's words for the windows' settings: after a change of a page or a setting's
name, change them here and run the script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig = tf.Fig


# =====================================================================================
# Line width, side profiles and the corridor in the plan
# =====================================================================================
def line_width_band():
    f = Fig("line-width-band", 880, 450, "Line width, side profiles and corridor in the plan",
            "The plan straightened along the route, seen from above, stations increasing to "
            "the right. The line width is the half width shown either side of the axis: "
            "structures beside the line and wires within it are drawn, a wire leaving it is "
            "cut at its edge. A side profile is the ground along a line at a fixed offset, "
            "right of the axis positive looking ahead; the corridor's edges are drawn at "
            "their own half width.")
    f.text(20, 26, "The plan of a sheet: what Line width, Side profiles and the corridor change", "t")
    x0, x1, ax = 70, 820, 215
    lw, cw, so = 110, 70, 40          # line width, corridor, side profile (px)
    f.add(f'<rect class="band" x="{x0}" y="{ax - lw}" width="{x1 - x0}" height="{2 * lw}"/>')
    f.path(f"M{x0},{ax} L{x1},{ax}", "inkl ds")
    f.text(x1 + 6, ax + 4, "axis", "lab")
    for s in (-1, 1):
        f.path(f"M{x0},{ax + s * cw} L{x1},{ax + s * cw}", "acc ds")
        f.path(f"M{x0},{ax + s * so} L{x1},{ax + s * so}", "w2l dt")
    f.text(x1 + 6, ax - cw + 4, "corridor ±", "lab")
    f.text(x1 + 6, ax + so + 4, "side profile +", "lab")
    f.text(x1 + 6, ax - so + 4, "side profile −", "lab")
    f.vdim2(x0 + 18, ax, ax - lw, "Line width ±", left=False)
    # structures on the line
    for x in (150, 360, 570, 760):
        f.add(f'<rect class="box" x="{x - 6}" y="{ax - 6}" width="12" height="12"/>')
    for a, b in ((150, 360), (360, 570), (570, 760)):
        for dy, cls in ((-12, "wire"), (0, "wire2"), (12, "wire3")):
            f.path(f"M{a},{ax + dy} L{b},{ax + dy}", cls)
    # a structure beside the line within the line width, its span drawn
    f.add(f'<rect class="box" x="{456}" y="{ax + 80}" width="12" height="12"/>')
    f.path(f"M360,{ax + 12} L462,{ax + 86}", "wire3")
    f.label(468, ax + 86, 520, ax + 96, "beside the line, within it: drawn", "lab", end=False)
    # a crossing wire cut at the edge
    f.path(f"M640,{ax - lw - 40} L700,{ax + lw + 40}", "dash")
    f.path(f"M{640 + 60 * 40 / (2 * lw + 80):.1f},{ax - lw} "
           f"L{640 + 60 * (2 * lw + 40) / (2 * lw + 80):.1f},{ax + lw}", "wire")
    f.label(690, ax + lw - 4, 660, ax + lw + 40, "a crossing wire: cut at the edge", "lab",
            end=True)
    # a structure beyond the line width
    f.add(f'<rect class="box" x="{250}" y="{ax + lw + 26}" width="12" height="12" '
          f'style="stroke-dasharray:3 2"/>')
    f.label(262, ax + lw + 32, 290, ax + lw + 40, "beyond it: not drawn", "lab", end=False)
    f.arrow(70, 400, 170, 400, "muted", 1.2, 8)
    f.text(176, 404, "ahead", "lab")
    f.text(70, 430, "Right of the axis is positive looking ahead (stations increasing); on "
           "the sheet the right side is the plan's lower edge.", "lab")
    return f


# =====================================================================================
# The ground clearance line and the side profiles in the profile
# =====================================================================================
def clearance_line():
    f = Fig("clearance-line", 880, 360, "The clearance line in the profile",
            "A profile panel: the ground on the axis, the two side profiles dashed, the "
            "wires of a span and the clearance line a distance d above the ground on the "
            "axis. Where the lowest wire comes below the clearance line, the clearance is "
            "short; the check gives the number, the sheet shows where.")
    f.text(20, 26, "Clearance line: the ground + d (typed, or from the ground rule)", "t")
    x0, x1 = 80, 800

    def g(x):
        return 290 - 30 * math.sin((x - x0) / 150) - 0.05 * (x - x0)

    f.poly([(x, g(x)) for x in range(x0, x1 + 1, 6)], "gnd")
    f.poly([(x, g(x) - 12 - 8 * math.sin(x / 60)) for x in range(x0, x1 + 1, 6)], "gnd ds")
    f.poly([(x, g(x) + 8 + 6 * math.cos(x / 70)) for x in range(x0, x1 + 1, 6)], "gnd ds")
    d = 46
    f.poly([(x, g(x) - d) for x in range(x0, x1 + 1, 6)], "acc")
    f.text(x1 + 6, g(x1) - d + 4, "clearance line", "lab")
    f.text(x1 + 6, g(x1) + 4, "ground (axis)", "lab")
    f.text(x1 + 6, g(x1) - 14, "side profiles", "lab")
    a, b = 160, 700
    ta, tb = g(a) - 150, g(b) - 165
    f.path(f"M{a},{g(a)} L{a},{ta - 10}", "st")
    f.path(f"M{b},{g(b)} L{b},{tb - 10}", "st")

    def wire(x):
        t = (x - a) / (b - a)
        return ta + (tb - ta) * t + 4 * 70 * t * (1 - t)

    f.poly([(x, wire(x)) for x in range(a, b + 1, 6)], "wire")
    xm = 440
    f.vdim2(xm, g(xm), g(xm) - d, "d", left=True)
    low = min(range(a, b + 1), key=lambda x: -wire(x))
    f.dot(low, wire(low), 3.5, "acc")
    f.label(low, wire(low), low + 40, wire(low) - 40,
            "the wire's lowest point: above the line, clear", "lab", end=False)
    return f


# =====================================================================================
# Elevations: base offset and angle
# =====================================================================================
def elevation_placement():
    f = Fig("elevation-placement", 880, 460, "Where an elevation is drawn on the plan",
            "The plan of a sheet, the line along it. Each structure's elevation stands with "
            "its base the base offset (mm on paper) above or below the line at the "
            "structure's station, its height at the angle to the line (90 degrees: "
            "perpendicular), pointing away from the line; a dashed leader joins where the "
            "structure stands to the base.")
    f.text(20, 26, "Elevations: above or below, base mm from the line, at ° to the line", "t")
    ax = 220
    f.path(f"M60,{ax} L820,{ax}", "inkl ds")
    f.text(826, ax + 4, "line", "lab")

    def tower(bx, by, ang, h=110, w=36):
        """A stick figure with its base at (bx, by), its height at `ang` degrees
        (screen: 0 along +x, -90 up)."""
        ca, sa = math.cos(math.radians(ang)), math.sin(math.radians(ang))
        nx, ny = -sa, ca

        def at(t, o):
            return (bx + ca * t + nx * o, by + sa * t + ny * o)
        f.poly([at(0, -10), at(h, 0), at(0, 10)], "st")
        for t, half in ((0.62 * h, w / 2), (0.82 * h, w / 2 - 6)):
            f.poly([at(t, -half), at(t, half)], "st")
        return at(h, 0)

    # above, 90 degrees
    sx = 200
    f.add(f'<rect class="box" x="{sx - 5}" y="{ax - 5}" width="10" height="10"/>')
    base = ax - 40
    f.path(f"M{sx},{ax} L{sx},{base}", "dash")
    tower(sx, base, -90)
    f.vdim2(sx - 40, ax, base, "base", left=True)
    f.text(sx + 26, base - 60, "above, at 90°", "lab")
    # below, 90 degrees: turned half a turn
    sx = 440
    f.add(f'<rect class="box" x="{sx - 5}" y="{ax - 5}" width="10" height="10"/>')
    base = ax + 40
    f.path(f"M{sx},{ax} L{sx},{base}", "dash")
    tower(sx, base, 90)
    f.text(sx + 26, base + 70, "below, at 90°: top down the sheet", "lab")
    # above, 60 degrees
    sx = 670
    f.add(f'<rect class="box" x="{sx - 5}" y="{ax - 5}" width="10" height="10"/>')
    base = ax - 40
    f.path(f"M{sx},{ax} L{sx},{base}", "dash")
    tower(sx, base, -60)
    f.arc(sx, base, 46, -60, 0, "thin")
    f.path(f"M{sx},{base} L{sx + 60},{base}", "thin")
    f.text(sx + 52, base - 14, "at 60°", "lab")
    f.text(60, 410, "Drawn at the horizontal scale (or elevations at 1:) and never moved: "
           "two that overlap are warned, not shifted.", "lab")
    f.text(60, 432, "The plan panel grows to hold them; layer OHL_ELEVATIONS.", "lab")
    return f


# =====================================================================================
# The cross-section: plane, depth, width, step
# =====================================================================================
def cross_section_slab():
    f = Fig("cross-section-slab", 880, 420, "The slab of a cross-section",
            "Left, seen from above: the alignment, the plane of the cut square to it at the "
            "station (at a structure, its cross-arm plane), the slab depth before and behind "
            "the plane and width either side of the line; a step moves the cut along the "
            "line. Right, the front view: looking ahead along the line, offsets across "
            "(left of the line on the left), heights up, one scale.")
    f.text(20, 26, "Cross-section: the plane, Depth ± along the line, Width ± across", "t")
    # plan view
    ax = 220
    f.path(f"M40,{ax} L470,{ax}", "inkl ds")
    f.text(40, ax + 40, "alignment (stations →)", "lab")
    px, dep, wid = 250, 34, 120
    f.add(f'<rect class="band" x="{px - dep}" y="{ax - wid}" width="{2 * dep}" height="{2 * wid}"/>')
    f.path(f"M{px},{ax - wid - 14} L{px},{ax + wid + 14}", "acc")
    f.text(px + 4, ax - wid - 18, "plane", "lab")
    f.hdim2(px, px + dep, ax + wid + 26, "Depth ±", above=False)
    f.vdim2(px + dep + 16, ax, ax - wid, "Width ±")
    # the next cut
    f.path(f"M{px + 2 * dep},{ax - wid} L{px + 2 * dep},{ax + wid}", "acc ds")
    f.arrow(px + 4, ax + wid + 60, px + 2 * dep - 2, ax + wid + 60, "muted", 1.2, 8)
    f.text(px + dep + 40, ax + wid + 64, "▶ step (default 2 × depth)", "lab")
    for x in (120, 380):
        f.add(f'<rect class="box" x="{x - 6}" y="{ax - 6}" width="12" height="12"/>')
    for dy, cls in ((-14, "wire"), (0, "wire2"), (14, "wire3")):
        f.path(f"M120,{ax + dy} L380,{ax + dy}", cls)
    # front view
    ox, oy = 560, 330
    f.add(f'<rect class="box" x="{ox}" y="{oy - 250}" width="300" height="270" style="fill:none"/>')
    f.text(ox + 6, oy - 236, "front view (looking ahead)", "lab")
    f.poly([(ox + 10, oy - 8), (ox + 120, oy - 2), (ox + 200, oy - 14), (ox + 290, oy - 6)], "gnd")
    cx = ox + 150
    f.path(f"M{cx},{oy - 230} L{cx},{oy + 10}", "inkl ds")
    for dx, z, col in ((-40, 150, "wire"), (0, 160, "wire2"), (40, 150, "wire3")):
        f.ring(cx + dx, oy - z, 5, col)
    f.dot(cx + 80, oy - 80, 3.5, "acc")
    f.label(cx + 80, oy - 80, cx + 60, oy - 120, "pointer: offset, height,", "lab", end=True)
    f.text(cx + 56, oy - 104, "above ground, to a wire", "lab e")
    f.arrow(ox + 20, oy + 40, ox + 80, oy + 40, "muted", 1.2, 8)
    f.text(ox + 86, oy + 44, "offset (right +)", "lab")
    f.arrow(ox + 20, oy + 40, ox + 20, oy - 10, "muted", 1.2, 8)
    return f


# =====================================================================================
# The phase plan: arrangements, columns, tracks
# =====================================================================================
def phase_plan_columns():
    f = Fig("phase-plan-columns", 880, 430, "How the phase plan groups structures",
            "Above: the wires leaving three structures ahead, seen along the line. Wires "
            "within 1 m of height are one level; each wire's place counts from the left. "
            "T1 and T2 have the same circuit and phase at every place: one column T1–T2. "
            "At T3 phases L1 and L3 change places: a new column, the tracks cross between "
            "the columns. Below: the tracks along the page.")
    f.text(20, 26, "Phase plan: one column per run of structures with the same arrangement", "t")
    cols = {"L1": "wire", "L2": "wire2", "L3": "wire3"}

    def figure(cx, top, order, name):
        f.path(f"M{cx},{top} L{cx},{top + 150}", "st")
        f.path(f"M{cx - 60},{top + 40} L{cx + 60},{top + 40}", "st")
        f.path(f"M{cx - 44},{top + 90} L{cx + 44},{top + 90}", "st")
        places = [(cx - 50, top + 40), (cx + 50, top + 40), (cx - 36, top + 90)]
        for (x, y), ph in zip(places, order):
            f.path(f"M{x},{y} L{x},{y + 22}", "str")
            f.ring(x, y + 26, 6, cols[ph])
            f.text(x, y + 48, ph, "c lab")
        f.text(cx, top + 172, name, "c")

    figure(140, 60, ["L1", "L2", "L3"], "T1")
    figure(330, 60, ["L1", "L2", "L3"], "T2")
    figure(560, 60, ["L3", "L2", "L1"], "T3")
    f.text(64, 104, "level 1", "lab e")
    f.text(64, 154, "level 2", "lab e")
    f.add('<rect class="band" x="74" y="46" width="346" height="200" style="fill:none"/>')
    f.text(245, 262, "column T1–T2 (arrangement unchanged)", "c lab")
    f.text(560, 262, "column T3", "c lab")
    # tracks below
    y0 = 300
    lanes = {"L1": y0, "L2": y0 + 30, "L3": y0 + 60}
    x_a, x_b, x_c, x_d = 70, 420, 480, 820
    for ph, y in lanes.items():
        f.path(f"M{x_a},{y} L{x_b},{y}", cols[ph])
        to = {"L1": y0 + 60, "L2": y0 + 30, "L3": y0}[ph]
        f.path(f"M{x_b},{y} L{x_c},{to} L{x_d},{to}", cols[ph])
        f.text(x_a - 6, y + 4, ph, "e lab")
    f.text(450, y0 + 92, "the tracks cross where the phases change places", "c lab")
    return f


FIGURES = [line_width_band, clearance_line, elevation_placement, cross_section_slab,
           phase_plan_columns]


def main(argv):
    out = "docs/images/plans"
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
