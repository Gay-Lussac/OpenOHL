#!/usr/bin/env python3
"""Write the drawings of the clearance windows' help pages (docs/images/clearances/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/clearance_figures.py            # writes docs/images/clearances/
    python3 -I tools/clearance_figures.py OUT --theme light|dark [--fit 760]
                                                     # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale.
Palette, style and helpers are the theory manual's (tools/theory_figures.py, itself on the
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

Fig, pol, band_pts, parab = tf.Fig, tf.pol, tf.band_pts, tf.parab


def tower(f, x, y_ground, y_top, arm=26):
    """A plain structure: a mast from the ground to its top with one arm to the right."""
    f.path(f"M{x},{y_ground} L{x},{y_top}", "st")
    f.path(f"M{x - arm},{y_top + 14} L{x + arm},{y_top + 14}", "st")


# =====================================================================================
# The weather cases a clearance is checked in (vertical, radial, wire clearances)
# =====================================================================================
def clearance_cases():
    f = Fig("clearance-cases", 860, 450, "The wire in the weather cases of a clearance rule",
            "Left, a span in profile: the wire at a cold temperature, at its maximum operating "
            "temperature and with ice, sagging lower in each; the vertical clearance c from the "
            "lowest wire to the ground, compared with the rule's distance. Right, the cut at "
            "mid-span: the wire in still air and blown to the right by a wind from the left, "
            "the swing angle and the swing arc between still air and the blowouts; the radial "
            "clearance is the shortest distance in any direction.")
    f.text(20, 26, "A rule names its weather cases: each one moves the wire", "t")
    # profile
    gy = 330
    tf.ground(f, 30, 520, gy)
    for x in range(40, 520, 22):
        f.path(f"M{x},{gy} L{x - 8},{gy + 8}", "thin")
    xa, xb, ya, yb = 70, 480, 92, 110
    tower(f, xa, gy, ya - 14)
    tower(f, xb, gy, yb - 14)
    ax, bx = xa + 26, xb + 26 - 52
    for sag, cls in ((70, "w3l ds"), (120, "wire"), (150, "w2l")):
        f.poly(parab(ax, ya, bx, yb, sag), cls)
    # labels on the curves' left halves, each at its own height
    for sag, k, txt, ty in ((70, 13, "cold, still air", 250), (120, 9, "maximum temperature", 272),
                            (150, 5, "with ice", 294)):
        x, y = parab(ax, ya, bx, yb, sag)[k]
        f.label(x, y, 130, ty, txt, end=False)
    # lowest point and clearance
    low = parab(ax, ya, bx, yb, 150)
    lx, ly = max(low, key=lambda p: p[1])
    f.dot(lx, ly, 3.5, "wire2")
    f.vdim2(lx, ly + 4, gy - 2, "c: vertical clearance")
    # cut at mid-span
    cx, cy = 700, 70
    f.text(cx, 52, "the cut at mid-span, looking ahead", "c lab")
    R0, R1 = 150, 160
    pl, pr = 0, 40
    f.poly(band_pts(cx, cy, R0 - 3, R1 + 3, pl, pr), "",
           "fill:var(--acc);fill-opacity:.15;stroke:var(--acc);stroke-width:1.2", close=True)
    f.path(f"M{cx},{cy} L{cx},{gy}", "thin dt")
    x0, y0 = pol(cx, cy, R0, 0)
    x1, y1 = pol(cx, cy, R1, pr)
    f.path(f"M{cx},{cy} L{x1:.1f},{y1:.1f}", "thin")
    f.ring(x0, y0, 7, "wire")
    f.ring(x1, y1, 7, "wire")
    f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" class="ap"/>')
    f.text(cx - 10, cy + 4, "attachment", "e lab")
    f.arc(cx, cy, 60, 90 - pr, 90, "thin")
    f.text(cx + 26, cy + 80, "swing angle φ")
    f.text(x0 - 12, y0 + 4, "still air", "e")
    f.text(x1 + 12, y1 + 4, "blown")
    f.arrow(565, 120, 625, 120, "acc", 2.0, 10)
    f.text(565, 108, "wind from the left", "lab")
    f.label(*pol(cx, cy, (R0 + R1) / 2, 26), 728, 272, "swing arc (band)", end=False)
    tf.ground(f, 560, 840, gy)
    f.vdim2(x0 - 20, y0 + 2, gy - 2, "vertical", left=True)
    f.text(20, 362, "EN 50341-1:2001: 5.4.2.2.1 (p. 82) vertical clearances at the maximum "
           "continuous service temperature; 5.4.2.2.2 and 5.4.2.2.4 with ice,", "lab")
    f.text(20, 380, "and wind with ice, as the national annex says; 5.4.2.2.3 (p. 83) external "
           "clearances from still air up to the design wind;", "lab")
    f.text(20, 398, "5.4.1 (p. 81) a clearance not said to be horizontal or vertical is the "
           "smallest distance. The rule's distance is yours to give.", "lab")
    return f


# =====================================================================================
# The swing band: three positions or with band levels (band level every … Pa)
# =====================================================================================
def band_levels():
    f = Fig("band-levels", 860, 420, "The swing band with and without band levels",
            "Two cuts square to a span's axis. Left, a band of still air and the two blowouts "
            "alone: the wire at an intermediate pressure passes nearer the axis than all "
            "three and lies outside the band. Right, with band levels: the wire is also solved "
            "at pressures between, at most s pascals apart, and the band from the smallest to "
            "the largest radius of all of them holds it; the band margin m widens it on every "
            "side.")
    f.text(20, 26, "band level every … Pa: the band also holds the wire between still air "
           "and the blowouts", "t")

    def panel(cx, title, levels):
        cy = 90
        f.text(cx, 56, title, "c")
        # radii: still air, blowouts and the wire between (smaller radius at mid pressure)
        pos = [(-40, 180), (0, 176), (40, 182)]
        mid = [(-20, 160), (20, 162)]
        allp = pos + (mid + [(-30, 166), (-10, 166), (10, 168), (30, 170)] if levels else [])
        r = min(p[1] for p in allp)
        R = max(p[1] for p in allp)
        m = 9
        if levels:
            f.poly(band_pts(cx, cy, r - m, R + m, -43.5, 43.5), "dash", close=True)
        f.poly(band_pts(cx, cy, r, R, -40, 40), "",
               "fill:var(--acc);fill-opacity:.15;stroke:var(--acc);stroke-width:1.3", close=True)
        f.path(f"M{cx},{cy} L{cx},{cy + R + 30}", "thin dt")
        f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" class="ap"/>')
        for phi, rho in pos:
            x, y = pol(cx, cy, rho, phi)
            f.ring(x, y, 6.5, "wire")
        if levels:
            for phi, rho in allp[3:]:
                x, y = pol(cx, cy, rho, phi)
                f.ring(x, y, 5, "wire3", 1.8)
        # the wire as solved between (dotted path through the true positions)
        true = [pol(cx, cy, rho, phi) for phi, rho in
                [(-40, 180), (-30, 166), (-20, 160), (-10, 165), (0, 176)]]
        true += [pol(cx, cy, rho, phi) for phi, rho in [(10, 168), (20, 162), (30, 170), (40, 182)]]
        f.poly(tf.catmull(true, 8), "w2l dt")
        return cx, cy, r, R, m

    cx, cy, r, R, m = panel(220, "still air and the blowouts only (0 Pa: no levels)", False)
    x, y = pol(cx, cy, 160, -20)
    f.dot(x, y, 4, "wire2")
    f.label(x - 3, y + 3, 70, 330, "the wire solved at a pressure between:", end=False)
    f.text(74, 348, "outside the band", "lab")
    f.text(30, 384, "NOT ON THE SAFE SIDE: a clearance can be smaller than shown", "")
    f.text(30, 402, "(up to 0.69 m outside at 1300 Pa, measured on a real line).", "lab")
    x, y = pol(cx, cy, 180, -40)
    f.text(x - 30, y - 16, "blown, from the right", "lab")
    x, y = pol(cx, cy, 182, 40)
    f.text(x + 10, y + 4, "blown, from the left", "lab")

    cx, cy, r, R, m = panel(640, "with a band level at least every s Pa (default 200)", True)
    x, y = pol(cx, cy, 166, -30)
    f.label(x - 4, y + 2, 480, 330, "levels: the wire solved at k·P/(n + 1),", end=False)
    f.text(484, 348, "n = ⌈P / s⌉ − 1 a side, each a whole 10 Pa", "lab")
    f.label(*pol(cx, cy, R + m, 36), 800, 120, "band margin m", end=True)
    f.text(460, 384, "Conservative (measured): with s = 200 Pa the wire lies at most", "")
    f.text(460, 402, "0.063 m outside the band; the margin of 0.15 m holds it.", "lab")
    return f


# =====================================================================================
# The wind steps, the swing arc and the sides (swing arc, wind stepped, step, from)
# =====================================================================================
def wind_choice():
    f = Fig("wind-choice", 860, 380, "The wind positions checked: steps, swing arc and sides",
            "Left, in plan: the line with its direction ahead; a wind from the left blows the "
            "wires to the right, a wind from the right to the left. Middle, the cut at a span: "
            "the wind steps solve the wire at 0, step, 2 step … up to the case's pressure, each "
            "exactly, and nothing between them. Right, the swing arc: every angle between still "
            "air and the blowouts, as a band.")
    f.text(20, 26, "swing arc, wind stepped, step and from", "t")
    # plan
    f.text(130, 56, "in plan", "c lab")
    f.path("M130,330 L130,90", "st")
    f.arrow(130, 120, 130, 80, "ink", 2, 10)
    f.text(140, 86, "ahead (the line's direction)", "")
    for y in (180, 260):
        f.arrow(40, y, 100, y, "acc", 2, 9)
    f.text(40, 168, "from the left", "lab")
    f.path("M130,150 Q170,220 130,290", "wire")
    f.text(176, 224, "blown to the right", "")
    f.text(20, 362, "Left and right looking ahead along the line.", "lab")
    # steps
    cx, cy = 440, 80
    f.text(cx, 56, "wind stepped (step Δp)", "c lab")
    f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" class="ap"/>')
    f.path(f"M{cx},{cy} L{cx},{cy + 210}", "thin dt")
    P = 600.0
    step = 100.0
    for k in range(0, 7):
        p = k * step
        phi = math.degrees(math.atan(0.9 * p / P))
        for s in ((1, -1) if k else (1,)):
            x, y = pol(cx, cy, 150, s * phi)
            f.ring(x, y, 5, "wire", 1.8)
    x, y = pol(cx, cy, 150, 0)
    f.text(x, y + 22, "0 Pa", "c lab")
    x, y = pol(cx, cy, 150, math.degrees(math.atan(0.9)))
    f.text(x, y + 22, "P (the case's)", "c lab")
    x, y = pol(cx, cy, 150, math.degrees(math.atan(0.9 * 100 / P)))
    f.text(x + 8, y + 26, "Δp", "lab")
    f.text(cx, 330, "one solve per step and side,", "c lab")
    f.text(cx, 346, "exact there, blind between", "c lab")
    # arc
    cx = 710
    f.text(cx, 56, "swing arc", "c lab")
    a = math.degrees(math.atan(0.9))
    f.poly(band_pts(cx, cy, 143, 157, -a, a), "",
           "fill:var(--acc);fill-opacity:.15;stroke:var(--acc);stroke-width:1.3", close=True)
    f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" class="ap"/>')
    f.path(f"M{cx},{cy} L{cx},{cy + 210}", "thin dt")
    for phi in (-a, 0, a):
        x, y = pol(cx, cy, 150, phi)
        f.ring(x, y, 6, "wire")
    f.text(cx, 330, "3 solves per windy case (and the", "c lab")
    f.text(cx, 346, "band levels): every angle between", "c lab")
    return f


# =====================================================================================
# How far LiDAR points are read (Ignore LiDAR points farther than … m)
# =====================================================================================
def search_distance():
    f = Fig("search-distance", 760, 350, "How far from the wires LiDAR points are read",
            "A cut at a span: the wire's positions (still air, the blowouts and the swing band "
            "between) and the distance around them within which the LiDAR points of the rules' "
            "classes are read and compared. Points farther away are not read. Unticked, the "
            "distance is as far as the rules' largest distance reaches.")
    f.text(20, 26, "Ignore LiDAR points farther than … m from the wires", "t")
    cx, cy = 300, 56
    a = 35
    D = 60
    r, R = 150, 165
    # the band offset by D: its arcs and round corners (as a safety volume's section)
    out = [pol(cx, cy, R + D, -a + 2 * a * k / 60) for k in range(61)]
    c = pol(cx, cy, R, a)
    out += [pol(c[0], c[1], D, a + 90 * k / 12) for k in range(13)]
    c = pol(cx, cy, r, a)
    out += [pol(c[0], c[1], D, a + 90 + 90 * k / 12) for k in range(13)]
    out += [pol(cx, cy, r - D, a - 2 * a * k / 60) for k in range(61)]
    c = pol(cx, cy, r, -a)
    out += [pol(c[0], c[1], D, -a - 180 + 90 * k / 12) for k in range(13)]
    c = pol(cx, cy, R, -a)
    out += [pol(c[0], c[1], D, -a - 90 + 90 * k / 12) for k in range(13)]
    f.poly(out, "",
           "fill:var(--wire2);fill-opacity:.08;stroke:var(--wire2);stroke-width:1.4;stroke-dasharray:6 4",
           close=True)
    f.poly(band_pts(cx, cy, 150, 165, -a, a), "",
           "fill:var(--acc);fill-opacity:.18;stroke:var(--acc);stroke-width:1.2", close=True)
    f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" class="ap"/>')
    for phi in (-a, 0, a):
        x, y = pol(cx, cy, 158, phi)
        f.ring(x, y, 5.5, "wire")
    pts_in = [(-20, 200), (15, 205), (40, 110), (0, 215), (-45, 120)]
    pts_out = [(-30, 270), (25, 262), (60, 140), (-65, 150), (5, 268)]
    for phi, rho in pts_in:
        f.dot(*pol(cx, cy, rho, phi), 3.5, "ink")
    for phi, rho in pts_out:
        x, y = pol(cx, cy, rho, phi)
        f.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="3.5" style="fill:none;stroke:var(--muted);stroke-width:1.3"/>')
    bx, by = pol(cx, cy, 165, -12)
    ox, oy = pol(cx, cy, 165 + D, -12)
    f.arrow(bx, by, ox, oy, "muted", 1.2, 7, both=True)
    f.text(ox - 10, oy + 4, "the distance", "e lab")
    x = 520
    f.dot(x, 120, 3.5, "ink")
    f.text(x + 12, 124, "read and compared")
    f.add(f'<circle cx="{x}" cy="150" r="3.5" style="fill:none;stroke:var(--muted);stroke-width:1.3"/>')
    f.text(x + 12, 154, "not read")
    f.text(x - 4, 190, "Smaller: fewer points read, faster.", "lab")
    f.text(x - 4, 208, "Within it, never a different clearance.", "lab")
    f.text(x - 4, 226, "Keep it above the rules' largest distance.", "lab")
    return f


# =====================================================================================
# Wire clearances: case pairs and exclusion zones
# =====================================================================================
def case_pairs():
    f = Fig("case-pairs", 860, 360, "Case pairs and exclusion zones of a wire rule",
            "Left, two wires of one span seen from the side: the upper wire in the first case "
            "of a case pair (with ice, it sags more) and the lower in the second (without "
            "ice): the distance between them is smaller than in either case alone. Right, the "
            "exclusion near the ends: the wire within the horizontal distance e of its clamp is "
            "not checked, nor the spans at the structures named.")
    f.text(20, 26, "Case pairs and exclusion zones (rules between wires)", "t")
    gy = 320
    tf.ground(f, 30, 420, gy)
    xa, xb = 60, 400
    tower(f, xa, gy, 70)
    tower(f, xb, gy, 70)
    up = parab(xa + 20, 84, xb - 20, 84, 105)
    lo = parab(xa + 20, 150, xb - 20, 150, 60)
    up_same = parab(xa + 20, 84, xb - 20, 84, 70)
    f.poly(up_same, "thin ds")
    f.poly(up, "w2l")
    f.poly(lo, "wire")
    f.path(f"M{xa - 26},164 L{xa + 26},164 M{xb - 26},164 L{xb + 26},164", "st")
    mid = len(up) // 2
    f.vdim2(up[mid][0] + 30, up[mid][1] + 3, lo[mid][1] - 3, "c")
    f.label(up[mid - 8][0], up[mid - 8][1], 120, 260, "upper wire: first case of the pair (ice)", end=False)
    f.label(lo[mid + 10][0], lo[mid + 10][1], 300, 290, "lower wire: second case (no ice)", end=False)
    f.label(up_same[mid + 12][0], up_same[mid + 12][1], 250, 112, "the same wire without ice", end=False)
    f.text(30, 346, "Each case at its own full wind; case pairs are not swung nor stepped.", "lab")
    # exclusion zones
    x0 = 500
    tf.ground(f, x0, 840, gy)
    tower(f, x0 + 40, gy, 70)
    f.path(f"M{x0 + 40 - 26},84 L{x0 + 40 + 26},84", "st")
    w = parab(x0 + 66, 84, 900, 84, 150)
    w = [p for p in w if p[0] <= 840]
    e = 90
    near = [p for p in w if p[0] <= x0 + 66 + e]
    f.poly(w, "wire")
    f.poly(near, "", "stroke:var(--muted);stroke-width:6;stroke-opacity:.35;fill:none")
    f.hdim2(x0 + 66, x0 + 66 + e, 60, "e: near the ends [m]")
    f.path(f"M{x0 + 66 + e},64 L{x0 + 66 + e},{near[-1][1] + 10:.1f}", "thin dt")
    f.text(x0 + 20, 290, "the wire within e of its clamp, in plan: not checked", "lab")
    f.text(x0 - 30, 346, "spans at …: the spans ending at the structures named: left out", "lab")
    return f


# =====================================================================================
# Internal clearances: the reach along a span
# =====================================================================================
def internal_reach():
    f = Fig("internal-reach", 760, 370, "How far along a span the conductor is measured",
            "Seen from above: a structure, a suspension string's clamp and the conductor leaving "
            "into the span. The conductor is measured to the structure's members only within the "
            "rule's reach, a horizontal distance along the span from the clamp; farther out it is "
            "not checked by the internal clearances.")
    f.text(20, 26, "Reach [m]: the conductor near the structure, measured to its members", "t")
    # plan: the line runs left to right; the body a square, its arm upwards to the clamp
    sx, sy = 380, 220
    f.add(f'<rect x="{sx - 36}" y="{sy - 36}" width="72" height="72" class="box"/>')
    f.path(f"M{sx - 36},{sy - 36} L{sx + 36},{sy + 36} M{sx + 36},{sy - 36} L{sx - 36},{sy + 36}", "thin")
    f.text(sx, sy + 56, "the body (detail 2 or 3)", "c lab")
    cy = sy - 100
    f.path(f"M{sx},{sy - 36} L{sx},{cy - 6}", "st")
    f.text(sx + 10, (sy - 36 + cy) / 2, "arm", "lab")
    f.path(f"M30,{cy + 14} L{sx},{cy} L730,{cy + 10}", "wire")
    reach = 220
    f.path(f"M{sx - reach},{cy + 14 * reach / (sx - 30):.1f} L{sx},{cy} "
           f"L{sx + reach},{cy + 10 * reach / (730 - sx):.1f}", "",
           "stroke:var(--wire);stroke-width:8;stroke-opacity:.28;fill:none")
    f.dot(sx, cy, 4.5, "wire")
    f.text(sx, cy - 14, "clamp", "c lab")
    f.hdim2(sx, sx + reach, cy - 30, "reach")
    f.hdim2(sx - reach, sx, cy - 30, "reach")
    for x in (sx - reach, sx + reach):
        f.path(f"M{x},{cy - 26} L{x},{cy + 30}", "thin dt")
    for x, cls in ((sx + reach + 10, "lab"), (sx - reach - 10, "e lab")):
        f.text(x, cy + 30, "beyond:", cls)
        f.text(x, cy + 45, "not checked here", cls)
    f.text(40, cy + 66, "seen from above: the conductor, each span from its clamp", "lab")
    f.text(20, 330, "Within the reach (default 20 m, along the solved wire in plan) the conductor "
           "(each subconductor of a bundle) is measured", "lab")
    f.text(20, 348, "to every member's surface and to the grounded fittings. Longer: more of it "
           "measured, findings never fewer.", "lab")
    return f


# =====================================================================================
# Distance between conductors: stations and wind levels
# =====================================================================================
def stations_levels():
    f = Fig("stations-levels", 860, 400, "Stations along a conductor and wind levels",
            "Left, in the span: the distance d is measured from stations every Δs along the "
            "first conductor to the closest point of the second, searched continuously; between "
            "two stations the true closest approach can be smaller by at most Δs/2. Right, under "
            "unequal wind: one conductor at a level p, the other at a level from the share of p "
            "up to p, every combination, the closest approach measured exactly between the two "
            "wires.")
    f.text(20, 26, "Stations every … m (in the span) and Wind step … Pa (under unequal wind)", "t")
    f.text(40, 56, "in the span, seen from the side", "lab")
    a = parab(40, 80, 420, 80, 120)
    b = parab(40, 150, 420, 150, 90)
    f.poly(a, "wire")
    f.poly(b, "w2l")
    for k in range(0, len(a), 4):
        x, y = a[k]
        f.dot(x, y, 3, "wire")
    k = 28
    px, py = a[k]
    qx, qy = b[k]
    f.path(f"M{px:.1f},{py:.1f} L{qx:.1f},{qy:.1f}", "inkl")
    f.text(px + 8, (py + qy) / 2 + 4, "d")
    f.label(a[6][0], a[6][1], 120, 70, "first conductor: a station every Δs", end=False)
    f.label(b[6][0], b[6][1], 60, 270, "second: its closest point searched continuously", end=False)
    f.hdim2(a[12][0], a[16][0], a[12][1] - 22, "Δs")
    f.text(40, 330, "Between two stations the true minimum is at most Δs/2 smaller", "")
    f.text(40, 348, "(0.05 m at the default 0.1 m): d changes no faster than", "lab")
    f.text(40, 364, "the station moves along the first conductor.", "lab")
    # unequal wind: two conductors side by side, the same wind side
    cx1, cx2, cy = 560, 700, 80
    f.text(630, 56, "under unequal wind, seen along the span", "c lab")
    for cx in (cx1, cx2):
        f.add(f'<circle cx="{cx}" cy="{cy}" r="4.5" class="ap"/>')
        f.path(f"M{cx},{cy} L{cx},{cy + 150}", "thin dt")
    x, y = pol(cx1, cy, 130, 40)
    f.path(f"M{cx1},{cy} L{x:.1f},{y:.1f}", "thin")
    f.ring(x, y, 6, "wire")
    f.text(x - 12, y + 24, "first: level p", "c lab")
    for phi in (26, 30, 35, 40):
        x2, y2 = pol(cx2, cy, 130, phi)
        f.ring(x2, y2, 5, "wire2", 1.8)
    x2, y2 = pol(cx2, cy, 130, 26)
    f.path(f"M{cx2},{cy} L{x2:.1f},{y2:.1f}", "thin")
    f.path(f"M{x:.1f},{y:.1f} L{x2:.1f},{y2:.1f}", "inkl")
    f.text((x + x2) / 2 + 6, (y + y2) / 2 - 22, "closest approach", "c")
    f.text(x2 + 30, y2 + 28, "other: share · p … p", "c lab")
    f.arrow(520, 290, 580, 290, "acc", 2, 9)
    f.text(590, 294, "the wind, the same side for both", "lab")
    f.text(500, 330, "levels 0, Δp, 2Δp … P and the share of each;", "lab")
    f.text(500, 348, "every combination, the closest approach exact", "lab")
    f.text(500, 364, "between the two wires (segment to segment).", "lab")
    return f


FIGURES = [clearance_cases, band_levels, wind_choice, search_distance, case_pairs,
           internal_reach, stations_levels]


def main(argv):
    out = "docs/images/clearances"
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
