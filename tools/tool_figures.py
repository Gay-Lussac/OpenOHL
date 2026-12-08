#!/usr/bin/env python3
"""Write the drawings of the tool windows' help pages (docs/images/tools/*.svg).

Standard library only; run from the repository root with

    python3 -I tools/tool_figures.py            # writes docs/images/tools/
    python3 -I tools/tool_figures.py OUT --theme light|dark [--fit 760]
                                                # copies with one palette forced

The drawings are invented sketches (no real line), schematic and not to scale.
Palette, style and helpers are the theory manual's (tools/theory_figures.py, itself on the
glossary's): colours as CSS custom properties switched by `prefers-color-scheme`, every
drawing paints its own background, system fonts only, nothing external loaded. Labels use
the user guide's words for the windows' fields: after a change of a page or a field's name,
change them here and run the script again.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glossary_figures as gf  # noqa: E402  (the glossary's helpers: strings, points)
import theory_figures as tf  # noqa: E402  (the theory manual's palette, style and helpers)

Fig, parab = tf.Fig, tf.parab


def tower(f, x, ground_y, top_y, arm=26):
    """A plain structure: a mast and one cross-arm."""
    f.path(f"M{x},{ground_y} L{x},{top_y}", "st")
    f.path(f"M{x - arm},{top_y + 10} L{x + arm},{top_y + 10}", "st")


# =====================================================================================
# Add structure: where it stands and how it is turned
# =====================================================================================
def structure_placement():
    f = Fig("structure-placement", 860, 400, "Where a new structure stands and how it is turned",
            "Left, from the side: an alignment point above or below the ground; with base on "
            "the ground ticked the structure's base is on the terrain under the point, unticked "
            "at the point's own height; a structure type's feet stand the height adjustment "
            "above the base. Right, in plan: a line turning at the structure; along the line, "
            "its cross-arms (its right, the local x axis) lie on the bisector of the line angle "
            "and ahead points along the line; unticked, the angle typed is the direction of its "
            "right counter-clockwise from east.")
    f.text(20, 26, "Where it stands (from the side) and how it is turned (in plan)", "t")
    # --- side view
    gy = 300
    tf.ground(f, 30, 400, gy)
    for x in range(30, 400, 24):
        f.path(f"M{x},{gy} L{x - 7},{gy + 8}", "thin")
    # base on the ground
    x1 = 110
    tower(f, x1, gy, 120)
    f.dot(x1, gy, 4, "acc")
    f.text(x1, gy + 26, "base on the ground", "c lab")
    f.text(x1, gy + 40, "(ticked)", "c lab")
    # at the point's height: the point above the ground (a pile cap)
    x2, py = 300, gy - 40
    f.ring(x2, py, 6, "wire2")
    f.path(f"M{x2 - 40},{py} L{x2 + 40},{py}", "thin ds")
    f.text(x2 + 44, py + 4, "the alignment point's height (z)", "lab")
    foot = py - 34
    f.path(f"M{x2},{py} L{x2},{foot}", "thin")
    tower(f, x2, foot, 120)
    f.vdim2(x2 - 30, py, foot, "height adjustment", left=True)
    f.vdim2(x2 + 36, gy, py, "unticked: z kept")
    f.text(215, 360, "A type's feet stand the height adjustment above the base", "c lab")
    f.text(215, 376, "(foundations; negative: below it).", "c lab")
    # --- plan view: north up; the line comes from the south-east and turns at the
    # structure, going on to the north-west
    cx, cy = 620, 220
    d1 = math.radians(-115.0)            # travel direction of the back segment (screen)
    d2 = math.radians(-155.0)            # travel direction of the segment ahead
    bx, by = cx - 140 * math.cos(d1), cy - 140 * math.sin(d1)
    ax_, ay_ = cx + 150 * math.cos(d2), cy + 150 * math.sin(d2)
    f.path(f"M{bx:.1f},{by:.1f} L{cx},{cy} L{ax_:.1f},{ay_:.1f}", "wire2")
    f.text(bx + 6, by, "back", "lab")
    f.text(ax_ - 4, ay_ - 8, "ahead", "lab")
    mid = math.atan2(math.sin(d1) + math.sin(d2), math.cos(d1) + math.cos(d2))
    L = 70
    f.arrow(cx, cy, cx + L * math.cos(mid), cy + L * math.sin(mid), "wire2", 1.8, 8)
    f.text(cx + (L + 6) * math.cos(mid) - 4, cy + (L + 6) * math.sin(mid) - 4, "y (ahead)", "e lab")
    rgt = mid + math.pi / 2              # the right: a quarter turn clockwise on screen
    arm = 50
    f.path(f"M{cx - arm * math.cos(rgt):.1f},{cy - arm * math.sin(rgt):.1f} "
           f"L{cx + arm * math.cos(rgt):.1f},{cy + arm * math.sin(rgt):.1f}", "st")
    f.arrow(cx, cy, cx + 90 * math.cos(rgt), cy + 90 * math.sin(rgt), "acc", 1.8, 8)
    f.text(cx + 96 * math.cos(rgt), cy + 96 * math.sin(rgt) - 6, "x (right: the cross-arms)", "lab")
    f.add(f'<rect class="box" x="{cx - 6}" y="{cy - 6}" width="12" height="12"/>')
    f.arrow(cx, cy, cx + 150, cy, "muted", 1.2, 7)
    f.text(cx + 154, cy + 4, "east", "lab")
    f.arrow(cx + 210, cy - 60, cx + 210, cy - 110, "muted", 1.2, 7)
    f.text(cx + 210, cy - 44, "north", "c lab")
    a_x = math.degrees(rgt)
    f.arc(cx, cy, 110, 0, a_x, "inkl")
    f.text(cx + 40, cy + 30, "orientation (°): x from east,", "lab")
    f.text(cx + 40, cy + 44, "counter-clockwise", "lab")
    f.text(640, 360, "Along the line: x on the bisector of the line angle,", "c lab")
    f.text(640, 376, "ahead along the line. Unticked: the angle typed.", "c lab")
    return f


# =====================================================================================
# Link attachment point: the offset and its moment arm
# =====================================================================================
def attachment_offset():
    f = Fig("attachment-offset", 760, 380, "An attachment point linked to a joint",
            "A cross-arm's tip with its attach joint; the attachment point where a string hangs "
            "stands a little away from the joint. Move the point onto the joint: the point and "
            "its string move there, no offset. Keep its position: the point stays and its "
            "distance from the joint, x across, y along and z up in the structure's axes, is "
            "its offset: a rigid link whose moment the structure analysis applies at the joint; "
            "the moment arm is the offset's length across the vertical.")
    f.text(20, 26, "Linked at an offset: a rigid link from the joint to the point", "t")
    # cross-arm (side view across the line)
    f.path("M40,110 L360,110", "st")
    f.path("M40,170 L360,110", "thin")
    jx, jy = 320, 110
    f.add(f'<circle cx="{jx}" cy="{jy}" r="7" style="fill:var(--bg);stroke:var(--ink);stroke-width:2"/>')
    f.label(jx, jy - 8, 250, 56, "attach joint", end=True)
    f.text(246, 76, "(ringed while the tool is held)", "e lab")
    px, py = 450, 160
    f.path(f"M{jx},{jy} L{px},{py}", "", "stroke:var(--acc);stroke-width:4;stroke-dasharray:6 3")
    gf.ap(f, px, py)
    gf.string(f, px, py, px, py + 100)
    gf.wp(f, px, py + 100)
    f.label(px + 6, py - 2, 520, 110, "attachment point")
    f.text(524, 130, "(where the string hangs)", "lab")
    f.label((jx + px) / 2, (jy + py) / 2 + 4, 520, 160, "offset x, y, z from the joint")
    f.text(524, 178, "(structure axes, m): the rigid link", "lab")
    f.label(px, py + 50, 520, 220, "string, its wire point below")
    f.arrow(px, py + 108, px, py + 150, "wire", 1.6, 7)
    f.text(px + 8, py + 144, "the string's load", "lab")
    # moment arm: the horizontal distance
    f.path(f"M{jx},{jy + 8} L{jx},{336}", "thin dt")
    f.path(f"M{px},{py + 156} L{px},{336}", "thin dt")
    f.hdim2(jx, px, 330, "moment arm", above=True)
    f.text(20, 362, "Onto the joint: the point (and its string) moves to the joint, offset 0. "
           "Within 1 mm it is linked without asking.", "lab")
    return f


# =====================================================================================
# Add post insulator: the three shapes and the jumper exit angle
# =====================================================================================
def post_shapes():
    f = Fig("post-shapes", 900, 360, "The post insulator shapes",
            "Three structures seen across the line. Upright: a station post standing on a point, "
            "its wire point straight above (down/up 180°). Horizontal: a line post, its wire point "
            "level out to the side (90°), held rigidly as a cantilever; the cantilever rating is "
            "the load across its top. Braced: a hinged horizontal post and a brace string from a "
            "point 1.5 m above its base to its top. A jumper ending at a fixed post leaves its "
            "clamp at the jumper exit angle from the horizontal, negative downwards.")
    f.text(20, 26, "Upright, horizontal, braced (seen across the line)", "t")
    gy = 320
    # upright
    x = 120
    f.path(f"M{x},{gy} L{x},{150}", "st")
    f.add(f'<rect class="box" x="{x - 7}" y="96" width="14" height="54"/>')
    gf.ap(f, x, 150)
    gf.wp(f, x, 92)
    f.text(x, 76, "upright (station post)", "c")
    f.text(x, 340, "down/up 180°: straight up", "c lab")
    # horizontal
    x = 340
    f.path(f"M{x},{gy} L{x},{110}", "st")
    f.add(f'<rect class="box" x="{x}" y="173" width="80" height="14"/>')
    gf.ap(f, x, 180)
    gf.wp(f, x + 84, 180)
    f.text(x + 30, 76, "horizontal (line post)", "c")
    f.arrow(x + 84, 196, x + 84, 236, "wire", 1.6, 7)
    f.text(x + 76, 252, "cantilever rating:", "e lab")
    f.text(x + 76, 266, "the load across its top", "e lab")
    f.text(x + 30, 340, "90°: level, out to the side", "c lab")
    # jumper exit angle at the horizontal post
    tip = (x + 84, 180)
    end = (x + 170, 180 + 86 * math.tan(math.radians(25)))
    f.path(f"M{tip[0]},{tip[1]} L{end[0]:.1f},{end[1]:.1f}", "wire ds")
    f.path(f"M{tip[0]},{tip[1]} L{tip[0] + 90},{tip[1]}", "thin dt")
    f.arc(tip[0], tip[1], 50, 0, 25, "inkl")
    f.text(tip[0] + 96, tip[1] - 22, "jumper exit angle", "lab")
    f.text(tip[0] + 96, tip[1] - 8, "(from the horizontal, − down)", "lab")
    # braced
    x = 700
    f.path(f"M{x},{gy} L{x},{90}", "st")
    f.add(f'<rect class="box" x="{x}" y="213" width="80" height="14"/>')
    gf.ap(f, x, 220)
    gf.ap(f, x, 150)
    gf.string(f, x, 150, x + 84, 220)
    gf.wp(f, x + 84, 220)
    f.text(x + 30, 76, "braced (hinged post)", "c")
    f.vdim2(x - 16, 150, 220, "1.5 m", left=True)
    f.label(x + 42, 185, x + 90, 140, "brace string")
    f.label(x + 30, 228, x + 60, 280, "hinged base: turns,")
    f.text(x + 64, 298, "only pushes or pulls", "lab")
    f.text(x + 30, 340, "a brace must hold it", "c lab")
    return f


# =====================================================================================
# A section: sagged to a tension, a sag or a catenary constant; in the blocks or clipped in
# =====================================================================================
def section_stringing():
    f = Fig("section-stringing", 860, 420, "How a section is sagged and what its status does",
            "Top: a section of three spans between two tension structures, sagged to a "
            "horizontal tension H, to a sag D in the ruling span or a span chosen, or to a "
            "catenary constant C = H / w, the same in every span, at a condition and a "
            "temperature. Bottom left, in the blocks: the wire rolls over the suspension clamps "
            "as over frictionless sheaves, its tension equal on both sides of each. Bottom right, "
            "clipped in: each span keeps its unstressed length; a moved structure changes the "
            "spans next to it and the strings swing to balance them.")
    f.text(20, 26, "Sagged to a tension, a sag or a catenary constant", "t")
    gy = 210
    xs = [60, 300, 520, 800]
    tops = [70, 70, 80, 70]
    tf.ground(f, 30, 830, gy)
    for k, x in enumerate(xs):
        tower(f, x, gy, tops[k])
    att = [(x, tops[k] + 10) for k, x in enumerate(xs)]
    wp = [att[0]] + [(x, y + 34) for x, y in att[1:-1]] + [att[-1]]
    for (x, y), (xw, yw) in zip(att[1:-1], wp[1:-1]):
        gf.string(f, x, y, xw, yw)
        gf.ap(f, x, y)
    f.text(xs[0] + 6, 58, "tension structure", "lab")
    f.text(xs[-1] - 6, 58, "tension structure", "e lab")
    sags = [44, 34, 56]
    for (a, b, s) in zip(wp, wp[1:], sags):
        f.poly(parab(a[0], a[1], b[0], b[1], s), "wire")
    # H at the low point of span 1
    mx = (wp[0][0] + wp[1][0]) / 2
    my = (wp[0][1] + wp[1][1]) / 2 + sags[0]
    f.arrow(mx, my, mx + 60, my, "acc", 1.8, 8)
    f.text(mx + 4, my + 18, "H: horizontal tension", "lab")
    # sag D in span 2
    a, b = wp[1], wp[2]
    cx = (a[0] + b[0]) / 2
    cy = (a[1] + b[1]) / 2
    f.path(f"M{a[0]},{a[1]} L{b[0]},{b[1]}", "thin ds")
    f.vdim2(cx, cy, cy + sags[1], "D: sag")
    f.text(640, 120, "C = H / w (m): the same", "lab")
    f.text(640, 134, "in every span", "lab")
    f.text(430, 240, "at condition: initial, after creep or after load, at a temperature (°C)",
           "c lab")
    # bottom: blocks vs clipped
    y0 = 300
    f.text(40, y0 - 8, "in the blocks", "")
    for k, x in enumerate((90, 250)):
        f.path(f"M{x},{y0 + 10} L{x},{y0 + 40}", "str")
        f.add(f'<circle cx="{x}" cy="{y0 + 46}" r="7" style="fill:var(--bg);stroke:var(--ink);stroke-width:1.6"/>')
    f.poly(parab(40, y0 + 30, 90, y0 + 39, 8, 12), "wire")
    f.poly(parab(90, y0 + 39, 250, y0 + 39, 30, 24), "wire")
    f.poly(parab(250, y0 + 39, 330, y0 + 30, 10, 12), "wire")
    f.text(40, y0 + 100, "rolls over the clamps (frictionless sheaves): the tension is",
           "lab")
    f.text(40, y0 + 114, "the same on both sides of each; a moved structure sags it again", "lab")
    f.text(470, y0 - 8, "clipped in", "")
    for k, (x, sw) in enumerate(((520, -10), (690, 8))):
        f.path(f"M{x},{y0 + 10} L{x + sw},{y0 + 40}", "str")
        f.dot(x + sw, y0 + 42, 3.5, "wire")
    f.poly(parab(470, y0 + 30, 510, y0 + 42, 8, 12), "wire")
    f.poly(parab(510, y0 + 42, 698, y0 + 42, 36, 24), "wire")
    f.poly(parab(698, y0 + 42, 790, y0 + 30, 8, 12), "wire")
    f.text(470, y0 + 100, "each span keeps its unstressed length (m); a moved", "lab")
    f.text(470, y0 + 114, "structure changes the spans next to it, the strings swing", "lab")
    return f


# =====================================================================================
# A jumper: given by length, sag, tension or rigid; its leave angles; its clamps
# =====================================================================================
def jumper_given_by():
    f = Fig("jumper-given-by", 860, 410, "How a jumper is given",
            "Four jumpers between the ends A and B of two sections at a structure. Length: its "
            "unstressed, cut length at its temperature. Sag: its sag in still air below the "
            "chord, cut to that. Tension: a riser pulled taut to a tension at its higher end. "
            "Rigid: a tube straight between its clamps. A slack jumper leaves each clamp at its "
            "angle from the tension string (30° by default); a suspension clamp on a string "
            "holds it at a share 'at' of its length from its first end.")
    f.text(20, 26, "Given by its length, its sag, a tension, or rigid", "t")

    def ends(ox, oy):
        A, B = (ox, oy), (ox + 150, oy)
        gf.wp(f, *A)
        gf.wp(f, *B)
        f.text(A[0] - 6, A[1] - 8, "A", "e lab")
        f.text(B[0] + 6, B[1] - 8, "B", "lab")
        return A, B
    # length
    A, B = ends(40, 90)
    f.path(f"M{A[0]},{A[1]} C{A[0] + 20},{A[1] + 80} {B[0] - 20},{B[1] + 80} {B[0]},{B[1]}", "wire")
    f.text(115, 190, "length: the cut length (m)", "c lab")
    f.text(115, 204, "at its temperature (°C)", "c lab")
    # sag
    A, B = ends(250, 90)
    f.path(f"M{A[0]},{A[1]} C{A[0] + 20},{A[1] + 80} {B[0] - 20},{B[1] + 80} {B[0]},{B[1]}", "wire")
    f.path(f"M{A[0]},{A[1]} L{B[0]},{B[1]}", "thin ds")
    f.vdim2(A[0] + 75, A[1], A[1] + 60, "sag")
    f.text(325, 190, "sag: below the chord, still air,", "c lab")
    f.text(325, 204, "cut to that (m)", "c lab")
    # tension (riser)
    A, B = (470, 160), (600, 70)
    gf.wp(f, *A)
    gf.wp(f, *B)
    f.path(f"M{A[0]},{A[1]} Q{(A[0] + B[0]) / 2 + 6},{(A[1] + B[1]) / 2 + 8} {B[0]},{B[1]}", "wire")
    f.arrow(B[0], B[1], B[0] + 30, B[1] - 21, "acc", 1.6, 7)
    f.text(B[0] + 6, B[1] - 26, "T at the higher end (N)", "lab")
    f.text(535, 190, "tension: a riser, taut", "c lab")
    # rigid
    A, B = ends(680, 90)
    f.path(f"M{A[0]},{A[1]} L{B[0]},{B[1]}", "", "stroke:var(--wire);stroke-width:6")
    f.text(755, 190, "rigid: a tube, straight", "c lab")
    # leave angle: tension strings nearly in line with their conductors
    sx, sy = 260, 250
    f.path(f"M{sx},{sy - 20} L{sx},{sy + 110}", "st")
    f.path(f"M{sx - 70},{sy} L{sx + 70},{sy}", "st")
    A = (sx - 150, sy + 14)
    B = (sx + 150, sy + 14)
    gf.string(f, sx - 70, sy, *A)
    gf.string(f, sx + 70, sy, *B)
    gf.ap(f, sx - 70, sy)
    gf.ap(f, sx + 70, sy)
    f.poly(parab(A[0] - 90, A[1] + 30, A[0], A[1], 12, 12), "wire")
    f.poly(parab(B[0], B[1], B[0] + 90, B[1] + 30, 12, 12), "wire")
    s_dir = math.atan2(sy - A[1], sx - 70 - A[0])
    ex = s_dir + math.radians(30)
    k = 60
    ctrl = (A[0] + k * math.cos(ex), A[1] + k * math.sin(ex))
    ctrl2 = (B[0] - k * math.cos(ex), B[1] + k * math.sin(ex))
    f.path(f"M{A[0]},{A[1]} C{ctrl[0]:.1f},{ctrl[1]:.1f} {sx - 40},{sy + 110} {sx},{sy + 110} "
           f"S{ctrl2[0]:.1f},{ctrl2[1]:.1f} {B[0]},{B[1]}", "wire")
    gf.wp(f, *A)
    gf.wp(f, *B)
    f.arrow(A[0], A[1], A[0] + 56 * math.cos(ex), A[1] + 56 * math.sin(ex), "ink", 1.4, 6)
    f.arc(A[0], A[1], 40, math.degrees(s_dir), math.degrees(ex), "inkl")
    f.text(20, A[1] + 66, "leaves from at: the angle (°)", "lab")
    f.text(20, A[1] + 80, "from its tension string", "lab")
    f.text(20, A[1] + 94, "(default 30°)", "lab")
    # a suspension clamp on a string of the structure
    cx0 = 620
    f.path(f"M{cx0},{sy - 20} L{cx0},{sy + 110}", "st")
    f.path(f"M{cx0 - 80},{sy} L{cx0 + 80},{sy}", "st")
    A2, B2 = (cx0 - 120, sy + 10), (cx0 + 160, sy + 10)
    gf.wp(f, *A2)
    gf.wp(f, *B2)
    f.text(A2[0] - 6, A2[1] - 8, "A", "e lab")
    f.text(B2[0] + 6, B2[1] - 8, "B", "lab")
    c = (cx0 + 40, sy + 74)
    gf.string(f, cx0 + 40, sy, *c)
    gf.ap(f, cx0 + 40, sy)
    f.path(f"M{A2[0]},{A2[1]} Q{A2[0] + 50},{c[1] + 14} {c[0] - 12},{c[1]}", "wire")
    f.path(f"M{c[0] - 12},{c[1]} L{c[0] + 12},{c[1]}", "", "stroke:var(--ink);stroke-width:6")
    f.path(f"M{c[0] + 12},{c[1]} Q{B2[0] - 50},{c[1] + 14} {B2[0]},{B2[1]}", "wire")
    f.text(cx0 + 20, sy + 126, "a suspension clamp: at (its share of the length from A),", "c lab")
    f.text(cx0 + 20, sy + 140, "long (the clamp's length, m)", "c lab")
    return f


# =====================================================================================
# Add on span: where a point goes
# =====================================================================================
def span_place():
    f = Fig("span-place", 860, 360, "Where Add on span puts a point",
            "A span from the back structure to the ahead structure. A point's place is given as "
            "a fraction of the span's horizontal length, as a distance from the back structure, "
            "or as a station of the alignment the two structures stand on. Regular spacing "
            "repeats points from the first to the last every spacing. A spread is a load in N "
            "per metre between its start and its end.")
    f.text(20, 26, "Placed by fraction, distance or station; regular spacing; a spread", "t")
    gy = 300
    tf.ground(f, 30, 830, gy)
    xa, xb = 80, 780
    tower(f, xa, gy, 70)
    tower(f, xb, gy, 90)
    a, b = (xa, 80), (xb, 100)
    pts = parab(a[0], a[1], b[0], b[1], 120, 80)
    f.poly(pts, "wire")

    def y_at(x):
        best = min(pts, key=lambda p: abs(p[0] - x))
        return best[1]
    f.text(xa, gy + 22, "back structure", "c lab")
    f.text(xb, gy + 22, "ahead structure", "c lab")
    # a point at 0.3
    px = xa + 0.3 * (xb - xa)
    f.add(f'<path class="wire2" d="M{px - 6},{y_at(px) - 6} L{px + 6},{y_at(px) + 6} '
          f'M{px - 6},{y_at(px) + 6} L{px + 6},{y_at(px) - 6}"/>')
    f.hdim2(xa, px, 250, "distance (m from the back structure)", above=True)
    f.path(f"M{px},{y_at(px) + 8} L{px},256", "thin dt")
    f.hdim2(xa, xb, 330, "the span's horizontal length: fraction 0 to 1", above=False)
    f.text(px + 8, y_at(px) - 12, "at: 0.3", "lab")
    f.text(px - 4, 60, "station: of the alignment both structures stand on", "c lab")
    f.path(f"M{px},66 L{px},{y_at(px) - 10}", "thin dt")
    # regular spacing: balls from 0.55 to 0.9
    xs = [xa + t * (xb - xa) for t in (0.55, 0.65, 0.75, 0.85)]
    for x in xs:
        f.add(f'<circle cx="{x:.1f}" cy="{y_at(x) + 8:.1f}" r="6" '
              f'style="fill:var(--acc);stroke:none"/>')
    f.hdim2(xs[0], xs[1], y_at(xs[0]) + 40, "spacing")
    f.text(xs[0] - 10, y_at(xs[0]) + 32, "first", "e lab")
    f.text(xs[-1] + 10, y_at(xs[-1]) + 30, "last", "lab")
    # spread from 0.1 to 0.22 (orange stretch with arrows)
    s0, s1 = xa + 0.08 * (xb - xa), xa + 0.2 * (xb - xa)
    seg = [p for p in pts if s0 <= p[0] <= s1]
    f.poly(seg, "", "stroke:var(--acc);stroke-width:6;stroke-opacity:.6;fill:none")
    for x in (s0, (s0 + s1) / 2, s1):
        f.arrow(x, y_at(x) + 6, x, y_at(x) + 30, "acc", 1.3, 6)
    f.text(xa + 10, 196, "spread: from its start to its end, a load in N/m", "lab")
    return f


# =====================================================================================
# The measuring tools: what each one gives
# =====================================================================================
def measure_tools():
    f = Fig("measure-tools", 860, 440, "What the measuring tools give",
            "Distance: from the first point to the second, its horizontal and vertical parts "
            "and the direction: its bearing in plan from grid north clockwise and its elevation "
            "angle from the horizontal. Height above ground: from the bottom of the wire's "
            "lowest subconductor straight down to the ground surface. Stations: each point's "
            "station along the alignment and its offset, positive to the right looking ahead. "
            "Angle between points: the angle at the second point between the lines to the first "
            "and the third. A wire is measured to its surface: the subconductor nearest to the "
            "other end, less its radius.")
    f.text(20, 26, "Distance, height above ground, stations, angle between points", "t")
    # --- distance (side view), top left
    p, q = (60, 190), (330, 90)
    f.dot(*p, 4)
    f.dot(*q, 4)
    f.text(p[0] - 6, p[1] + 18, "first", "lab")
    f.text(q[0] + 6, q[1] - 6, "second", "lab")
    f.arrow(p[0], p[1], q[0], q[1], "ink", 1.8, 8)
    f.path(f"M{p[0]},{p[1]} L{q[0]},{p[1]} L{q[0]},{q[1]}", "thin ds")
    f.text((p[0] + q[0]) / 2 - 20, (p[1] + q[1]) / 2 - 10, "distance", "e")
    f.text((p[0] + q[0]) / 2, p[1] + 16, "horizontal", "c lab")
    f.text(q[0] + 8, (p[1] + q[1]) / 2 + 4, "vertical (second − first)", "lab")
    f.arc(p[0], p[1], 60, -20.3, 0, "inkl")
    f.text(p[0] + 66, p[1] - 6, "elevation angle (up +)", "lab")
    # plan inset: bearing
    cx, cy = 150, 290
    f.arrow(cx, cy + 40, cx, cy - 50, "muted", 1.2, 7)
    f.text(cx + 4, cy - 52, "grid north", "lab")
    f.arrow(cx, cy, cx + 70, cy - 30, "ink", 1.6, 7)
    f.arc(cx, cy, 34, -90, math.degrees(math.atan2(-30, 70)), "inkl")
    f.text(cx + 40, cy - 40, "bearing in plan (clockwise, 0–360°)", "lab")
    f.text(cx - 40, cy + 60, "in plan", "lab")
    # --- height above ground: middle
    gy = 380
    tf.ground(f, 400, 560, gy)
    wy = 200
    f.add(f'<circle cx="470" cy="{wy}" r="9" class="wire"/>')
    f.add(f'<circle cx="494" cy="{wy}" r="9" class="wire"/>')
    f.add(f'<circle cx="470" cy="{wy + 24}" r="9" class="wire"/>')
    f.add(f'<circle cx="494" cy="{wy + 24}" r="9" class="wire"/>')
    f.vdim2(470, wy + 33, gy, "height above ground")
    f.text(420, 160, "the bottom of the lowest", "lab")
    f.text(420, 174, "subconductor, straight down", "lab")
    # --- stations: plan, top right
    ax0, ay0, ax1, ay1 = 600, 120, 840, 70
    f.arrow(ax0, ay0, ax1, ay1, "wire2", 1.8, 9)
    f.text(ax0, ay0 + 18, "alignment", "lab")
    pt = (760, 140)
    f.dot(*pt, 4)
    # foot of perpendicular
    dx, dy = ax1 - ax0, ay1 - ay0
    t = ((pt[0] - ax0) * dx + (pt[1] - ay0) * dy) / (dx * dx + dy * dy)
    fx, fy = ax0 + t * dx, ay0 + t * dy
    f.path(f"M{fx:.1f},{fy:.1f} L{pt[0]},{pt[1]}", "thin ds")
    f.text(pt[0] + 6, pt[1] + 4, "offset (right +)", "lab")
    f.text(fx - 4, fy - 10, "station", "e lab")
    f.dot(fx, fy, 3, "wire2")
    # --- angle between points: bottom right
    o = (690, 330)
    a = (610, 250)
    c = (820, 300)
    for x in (a, o, c):
        f.dot(*x, 4)
    f.path(f"M{a[0]},{a[1]} L{o[0]},{o[1]} L{c[0]},{c[1]}", "inkl")
    a0 = math.degrees(math.atan2(a[1] - o[1], a[0] - o[0]))
    a1 = math.degrees(math.atan2(c[1] - o[1], c[0] - o[0]))
    f.arc(o[0], o[1], 34, a0, a1 + 360 if a1 < a0 else a1, "acc")
    f.text(a[0] - 6, a[1] - 6, "first", "e lab")
    f.text(o[0], o[1] + 20, "second (the vertex)", "c lab")
    f.text(c[0] + 4, c[1] + 18, "third", "e lab")
    f.text(700, 400, "angle at the second point (0–180°),", "c lab")
    f.text(700, 414, "and the same angle in plan", "c lab")
    return f


FIGURES = [structure_placement, attachment_offset, post_shapes, section_stringing,
           jumper_given_by, span_place, measure_tools]


def main(argv):
    out = "docs/images/tools"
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
