#!/usr/bin/env python3
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.
"""The drawings' labels stay inside the drawing and off each other.

Every committed SVG under docs/images (or the paths given) is read without
a browser: each label's width is the sum of its characters' widths from a
table measured in a browser (2026-12-07: the canvas widths of system-ui,
Helvetica and Arial for sans-serif, of the default serif and Times New
Roman, of Menlo and ui-monospace, normal and italic, at 400 and at 600/700
— the widest of them per character, at 1000 px and at the drawings'
sizes of 10 to 20 px, where system-ui draws wider; so a label is never
taken narrower than it is drawn there; kerning, which narrows, left out).
Measured against the browser's own boxes of every committed drawing
(2026-12-07): no label taken narrower by more than 0.3, but for an italic
letter's overhang (1.4 at most) and the sheet templates' tiny 2-unit text
in scaled viewports, which a browser's minimum font size draws larger
than its size. A label is
placed by its x, y, text-anchor, font size (CSS of the drawing's <style>,
its attributes and style), its tspans and the transforms and nested
viewports above it; one clipped away entirely is not drawn and not
checked.

Reported:
  OUT   a label past the drawing's edge (its viewBox), by more than 0.5;
  OVER  two labels drawn over each other (their boxes overlapping by more
        than 1 across and 40 % of the smaller one's height).

Usage: check_svg_labels.py [--json OUT] [PATH ...]  (exit 1 when any is
reported). --json writes every label's box (root viewBox units, in
document order of the <text> elements; null: not drawn) per file, to
compare with a browser's boxes.
"""

import json
import os
import re
import sys
import unicodedata
import xml.etree.ElementTree as ET

SVG = '{http://www.w3.org/2000/svg}'

# The characters measured and their widths per 1000 units of font size:
# sans-serif and serif, normal (n) and bold (b, 600 and 700).
CHARS = (' "#%&\'()*+,-./0123456789:;=?ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]_'
         'abcdefghijklmnopqrstuvwxyz{|}~°±²µ·¹×âûŵ̂ΔΣΩαβδεηθλμπρσφ–—•…′›⁄⁻₀ℓ→↗↙−√≈≤≥⌈⌉'
         '①②③④⑤⑥■●✖!<>$@^`')
WIDTHS = {
    'sansn': '278,403,604,889,669,254,333,333,400,604,278,429,278,322,627,556,582,596,604,585,'
             '617,556,607,617,278,278,604,556,667,667,722,722,667,611,778,722,278,501,667,556,'
             '833,722,778,667,778,722,667,611,722,667,944,667,667,617,322,322,322,556,556,556,'
             '503,562,556,304,557,556,222,222,500,222,833,556,556,556,556,341,500,301,556,500,'
             '722,500,500,500,334,322,334,604,400,604,333,576,333,333,604,556,556,722,0,722,'
             '618,778,611,611,611,556,611,612,556,611,690,611,617,722,556,1000,429,1000,333,403,'
             '216,324,336,500,1000,1000,1000,604,674,604,604,604,602,602,1000,1000,1000,1000,1000,1000,'
             '907,925,761,278,604,604,604,1015,604,500',
    'sansb': '278,474,639,933,722,270,382,382,449,647,278,441,278,359,668,556,611,632,648,625,'
             '652,572,653,652,333,333,647,611,722,722,722,722,667,611,778,734,278,558,722,611,'
             '868,722,778,667,778,722,667,615,722,678,965,686,667,631,382,359,382,576,556,611,'
             '556,611,561,356,611,611,278,278,556,278,889,611,611,611,611,389,556,364,611,556,'
             '790,556,556,507,389,359,389,647,449,647,343,627,333,333,647,556,611,790,0,722,'
             '626,802,636,621,611,561,640,610,569,627,766,619,684,747,576,1000,449,1000,333,420,'
             '245,366,377,516,1000,1000,1000,647,724,647,647,647,602,602,1000,1000,1000,1000,1000,1000,'
             '933,951,761,333,647,647,647,975,647,500',
    'serifn': '250,420,500,833,778,214,333,333,500,675,250,333,250,278,500,500,500,500,500,500,'
              '500,500,500,500,333,333,675,500,722,667,667,722,611,611,722,722,333,444,722,611,'
              '889,722,722,611,722,667,556,611,722,722,944,722,722,611,389,278,389,500,500,500,'
              '444,500,444,333,500,500,278,278,500,278,778,500,500,500,500,389,389,278,500,500,'
              '722,500,500,444,480,275,480,541,400,549,300,576,333,300,675,500,500,722,0,722,'
              '678,768,611,556,556,444,556,556,500,569,549,556,556,667,500,1000,350,1000,219,333,'
              '167,422,422,479,1000,1000,1000,675,549,549,549,549,602,602,1000,1000,1000,1000,1000,1000,'
              '604,604,761,333,675,675,500,921,469,333',
    'serifb': '250,555,500,1000,833,278,333,333,500,570,250,333,250,278,500,500,500,500,500,500,'
              '500,500,500,500,333,333,570,500,722,667,722,722,667,667,778,778,389,500,778,667,'
              '944,722,778,611,778,722,556,667,722,722,1000,722,722,667,333,278,333,500,500,556,'
              '444,556,444,333,500,556,278,333,556,278,833,556,500,556,556,444,389,333,556,500,'
              '722,500,500,444,394,220,394,570,400,549,300,576,333,300,570,500,556,722,0,778,'
              '667,801,611,556,556,444,611,556,500,611,549,556,556,667,500,1000,350,1000,281,333,'
              '167,482,482,427,1000,1000,1000,606,549,549,549,549,602,602,1000,1000,1000,1000,1000,1000,'
              '604,604,761,389,570,570,500,930,581,333',
}
# The same at the drawings' sizes, 10-20 px (system-ui's optical size
# draws small text wider: up to 8 % at 13 px), of 20 copies of each.
WIDTHS_SMALL = {
    'sansn': '294,490,645,938,724,309,394,394,484,661,309,484,309,375,642,487,616,639,656,631,'
             '649,601,651,650,309,309,661,557,686,669,728,739,667,611,778,755,281,550,671,581,'
             '887,754,784,667,784,723,667,646,756,686,980,691,668,674,394,375,394,559,564,627,'
             '572,630,586,374,622,606,264,264,555,265,882,597,604,625,623,402,526,375,596,554,'
             '787,539,555,551,394,375,394,661,484,661,403,634,334,334,661,564,596,787,0,723,'
             '674,798,623,628,611,557,622,613,567,634,691,611,636,738,625,1012,484,1000,334,458,'
             '288,434,426,500,1000,1000,1000,661,782,661,661,661,603,603,1000,1000,1000,1000,1000,1000,'
             '919,938,762,323,661,661,661,1016,642,512',
    'sansb': '278,581,684,1048,757,360,441,441,497,703,360,497,360,411,697,525,656,681,702,677,'
             '699,636,706,696,360,360,703,611,745,723,761,762,667,615,778,796,331,613,723,611,'
             '930,780,802,686,802,723,688,672,776,733,1021,742,721,688,441,411,441,603,602,667,'
             '602,667,623,425,660,647,305,305,614,307,944,640,646,664,665,456,569,430,640,595,'
             '859,594,609,579,441,411,441,703,497,703,439,679,360,361,703,602,640,859,0,748,'
             '681,822,674,660,617,600,667,647,610,679,766,646,685,806,640,1012,497,1000,360,469,'
             '331,472,469,517,1000,1000,1000,703,809,703,703,703,603,603,1000,1000,1000,1000,1000,1000,'
             '945,963,762,369,703,703,703,976,684,512',
    'serifn': '250,420,500,834,778,214,334,334,500,675,250,334,250,278,500,466,500,500,500,500,'
              '500,500,500,500,334,334,675,500,723,667,667,723,611,611,723,723,334,444,723,611,'
              '890,723,723,611,723,667,557,611,723,723,944,723,723,611,390,278,390,500,500,500,'
              '444,500,444,317,500,500,278,278,500,278,778,500,500,500,500,390,390,278,500,500,'
              '723,500,500,444,480,275,480,542,400,549,300,577,334,300,675,500,500,723,0,723,'
              '678,769,611,557,557,444,557,557,500,570,549,557,557,667,500,1000,351,1000,219,334,'
              '167,422,422,480,1000,1000,1000,675,549,549,549,549,603,603,1000,1000,1000,1000,1000,1000,'
              '605,605,762,334,675,675,500,921,470,334',
    'serifb': '250,556,500,1000,834,278,334,334,500,570,250,334,250,278,500,449,500,500,500,500,'
              '500,500,500,500,334,334,570,500,723,667,723,723,667,667,778,778,390,500,778,667,'
              '944,723,778,611,778,723,557,667,723,723,1000,723,723,667,334,278,334,500,500,557,'
              '444,557,444,334,500,557,278,334,557,278,834,557,500,557,557,444,390,334,557,500,'
              '723,500,500,444,395,221,395,570,400,549,300,577,334,300,570,500,557,723,0,778,'
              '667,801,611,557,557,444,611,557,500,611,549,557,557,667,500,1000,351,1000,282,334,'
              '167,482,482,428,1000,1000,1000,606,549,549,549,549,603,603,1000,1000,1000,1000,1000,1000,'
              '605,605,762,390,570,570,500,931,582,334',
}
TABLE = {
    k: {c: max(a, b) for c, a, b in zip(CHARS, map(int, v.split(',')), map(int, WIDTHS_SMALL[k].split(',')))}
    for k, v in WIDTHS.items()
}
assert all(len(v.split(',')) == len(CHARS) for w in (WIDTHS, WIDTHS_SMALL) for v in w.values()), \
    'the width tables and their characters'
# Monospace: one width, the circled digits and marks wider, the combining
# mark none.
MONO = {c: 1000 for c in '①②③④⑤⑥■●'} | {'̂': 0, '⁄': 167}
# A character not measured: the widest of the font's.
UNKNOWN = 1015

TOL = 0.5


def width(text, size, family, bold):
    if family == 'mono':
        return sum(MONO.get(c, 602) for c in text) * size / 1000
    t = TABLE[family + ('b' if bold else 'n')]
    # A letter with a combining mark (t̂) is drawn by a fallback font,
    # wider than the font's own letter: 0.6 em more for each mark. A
    # format character (a zero-width space) takes none.
    return sum(600 if unicodedata.combining(c) else 0 if unicodedata.category(c) == 'Cf' else t.get(c, UNKNOWN)
               for c in text) * size / 1000


# --------------------------------------------------------------- the CSS


def css_rules(root):
    """The rules of the drawing's <style> elements (outside @media):
    (selector parts, specificity, order, declarations)."""
    rules = []
    for st in root.iter(SVG + 'style'):
        text = st.text or ''
        # Drop @media blocks (nested braces).
        out, i = [], 0
        while i < len(text):
            if text.startswith('@', i):
                j = text.index('{', i)
                depth, j = 1, j + 1
                while depth and j < len(text):
                    depth += {'{': 1, '}': -1}.get(text[j], 0)
                    j += 1
                i = j
            else:
                out.append(text[i])
                i += 1
        text = ''.join(out)
        for m in re.finditer(r'([^{}]+)\{([^{}]*)\}', text):
            decls = {}
            for d in m.group(2).split(';'):
                if ':' in d:
                    k, v = d.split(':', 1)
                    decls[k.strip()] = v.strip()
            for sel in m.group(1).split(','):
                parts = [parse_compound(p) for p in sel.split()]
                if not parts or any(p is None for p in parts):
                    continue
                spec = (sum(len(p[1]) for p in parts), sum(1 for p in parts if p[0]))
                rules.append((parts, spec, len(rules), decls))
    rules.sort(key=lambda r: (r[1], r[2]))
    return rules


def parse_compound(s):
    m = re.fullmatch(r'([a-zA-Z]*)((?:\.[\w-]+)*)', s.strip())
    if not m:
        return None
    return (m.group(1), [c for c in m.group(2).split('.') if c])


def matches(compound, el):
    tag, classes = compound
    if tag and el.tag != SVG + tag:
        return False
    have = (el.get('class') or '').split()
    return all(c in have for c in classes)


def rule_matches(parts, chain):
    """`chain`: the element and its ancestors, nearest first."""
    if not matches(parts[-1], chain[0]):
        return False
    k = 1
    for p in reversed(parts[:-1]):
        while k < len(chain) and not matches(p, chain[k]):
            k += 1
        if k >= len(chain):
            return False
        k += 1
    return True


# --------------------------------------------------------------- styles


def number(v, default=None):
    m = re.match(r'\s*(-?[\d.]+(?:e-?\d+)?)', v or '')
    return float(m.group(1)) if m else default


def font_size(v, parent):
    if v is None:
        return parent
    v = v.strip()
    if v.endswith('%'):
        return parent * float(v[:-1]) / 100
    if v.endswith('em'):
        return parent * float(v[:-2])
    return number(v, parent)


def family_of(v, parent):
    if v is None:
        return parent
    v = v.lower()
    if any(k in v for k in ('mono', 'menlo', 'consolas', 'courier')):
        return 'mono'
    if any(k in v for k in ('sans', 'helvetica', 'arial', 'system-ui', 'apple-system', 'segoe')):
        return 'sans'
    return 'serif'


def style_of(el, chain, rules, parent):
    """The computed font size, family, weight and anchor of `el`."""
    decl = {}
    for k in ('font-size', 'font-family', 'font-weight', 'text-anchor', 'display', 'visibility'):
        if el.get(k) is not None:
            decl[k] = el.get(k)
    for parts, _, _, d in rules:
        if rule_matches(parts, chain):
            decl.update(d)
    for d in (el.get('style') or '').split(';'):
        if ':' in d:
            k, v = d.split(':', 1)
            decl[k.strip()] = v.strip()
    if 'font' in decl:
        # The shorthand: [style] [weight] size family.
        toks = decl['font'].split()
        for i, t in enumerate(toks):
            if re.match(r'^[\d.]+(px|%|em)?$', t) and (t[0].isdigit() or t[0] == '.') and \
                    (t.endswith(('px', '%', 'em')) or i + 1 < len(toks)):
                if t.isdigit() and int(t) in (100, 200, 300, 400, 500, 600, 700, 800, 900) and i + 1 < len(toks) \
                        and re.match(r'^[\d.]+(px|%|em)$', toks[i + 1]):
                    decl.setdefault('font-weight', t)
                    continue
                decl.setdefault('font-size', t)
                decl.setdefault('font-family', ' '.join(toks[i + 1:]))
                break
            if t in ('bold', 'bolder') or (t.isdigit() and int(t) >= 600):
                decl.setdefault('font-weight', t)
    s = dict(parent)
    s['size'] = font_size(decl.get('font-size'), parent['size'])
    s['family'] = family_of(decl.get('font-family'), parent['family'])
    w = decl.get('font-weight')
    if w is not None:
        s['bold'] = w in ('bold', 'bolder') or (w.isdigit() and int(w) >= 600)
    if decl.get('text-anchor'):
        s['anchor'] = decl['text-anchor']
    if decl.get('display') == 'none':
        s['hidden'] = True
    return s


# ----------------------------------------------------------- transforms


def mul(a, b):
    return (a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1],
            a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3],
            a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5])


ID = (1, 0, 0, 1, 0, 0)


def parse_transform(t):
    m = ID
    for name, args in re.findall(r'(\w+)\s*\(([^)]*)\)', t or ''):
        v = [float(x) for x in re.split(r'[\s,]+', args.strip()) if x]
        if name == 'translate':
            m = mul(m, (1, 0, 0, 1, v[0], v[1] if len(v) > 1 else 0))
        elif name == 'scale':
            m = mul(m, (v[0], 0, 0, v[1] if len(v) > 1 else v[0], 0, 0))
        elif name == 'matrix':
            m = mul(m, tuple(v))
        elif name == 'rotate':
            import math
            a = math.radians(v[0])
            c, s = math.cos(a), math.sin(a)
            cx, cy = (v[1], v[2]) if len(v) > 2 else (0, 0)
            m = mul(m, (1, 0, 0, 1, cx, cy))
            m = mul(m, (c, s, -s, c, 0, 0))
            m = mul(m, (1, 0, 0, 1, -cx, -cy))
    return m


def apply(m, x, y):
    return (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])


def rect_of(m, x0, y0, x1, y1):
    pts = [apply(m, x, y) for x in (x0, x1) for y in (y0, y1)]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return (min(xs), min(ys), max(xs), max(ys))


def view_box(el):
    vb = el.get('viewBox')
    if vb:
        return [float(v) for v in re.split(r'[\s,]+', vb.strip())]
    return [0, 0, number(el.get('width'), 0), number(el.get('height'), 0)]


# ----------------------------------------------------------- the labels


def collapse(s):
    return re.sub(r'\s+', ' ', s)


def label_box(text, style, chain, rules):
    """The text's box in its own user space and the size it is drawn at:
    each line (a tspan with its own x starts one) placed by its anchor."""
    x = number((text.get('x') or '0').split()[0] if text.get('x') else '0', 0)
    y = number((text.get('y') or '0').split()[0] if text.get('y') else '0', 0)
    x += number(text.get('dx'), 0)
    y += number(text.get('dy'), 0)
    lines = []  # [start x, anchor, width, top, bottom]
    line = [x, style['anchor'], 0.0, y, y]

    def add(s, st):
        if not s:
            return
        line[2] += width(s, st['size'], st['family'], st['bold'])
        line[3] = min(line[3], y - 0.75 * st['size'])
        line[4] = max(line[4], y + 0.2 * st['size'])

    parts = [(text.text or '', style)]
    for t in text:
        if t.tag != SVG + 'tspan':
            continue
        st = style_of(t, [t] + chain, rules, style)
        parts.append((t, st))
        parts.append((t.tail or '', style))
    # Collapse white space as SVG does (xml:space default): runs to one
    # space, the label's leading and trailing ones dropped.
    texts = []
    for p, st in parts:
        if isinstance(p, str):
            texts.append([collapse(p), st, None])
        else:
            texts.append([collapse(p.text or ''), st, p])
    joined = ''.join(t[0] for t in texts)
    lead = len(joined) - len(joined.lstrip())
    trail = len(joined) - len(joined.rstrip())
    for t in texts:
        if lead:
            cut = min(lead, len(t[0]))
            t[0], lead = t[0][cut:], lead - cut
    for t in reversed(texts):
        if trail:
            cut = min(trail, len(t[0]))
            t[0], trail = t[0][:len(t[0]) - cut], trail - cut
    for s, st, el in texts:
        if el is not None:
            if el.get('x') is not None:
                lines.append(line)
                line = [number(el.get('x').split()[0], 0), st['anchor'], 0.0, y, y]
            if el.get('y') is not None:
                y = number(el.get('y').split()[0], y)
            line[2] += number(el.get('dx'), 0)
            y += number(el.get('dy'), 0)
        add(s, st)
    lines.append(line)
    boxes = []
    for x0, anchor, w, top, bottom in lines:
        if w <= 0:
            continue
        if anchor == 'middle':
            x0 -= w / 2
        elif anchor == 'end':
            x0 -= w
        boxes.append((x0, top, x0 + w, bottom))
    return boxes


def labels(path):
    """Every <text> of the drawing in document order: its box in the root's
    viewBox units (None: not drawn) and its words; and the viewBox."""
    root = ET.parse(path).getroot()
    rules = css_rules(root)
    vb = view_box(root)
    out = []
    base = {'size': 16.0, 'family': 'serif', 'bold': False, 'anchor': 'start'}

    def walk(el, chain, style, m, clip, hidden):
        st = style_of(el, chain, rules, style)
        hide = hidden or st.get('hidden') or el.tag in (
            SVG + 'defs', SVG + 'clipPath', SVG + 'mask', SVG + 'symbol', SVG + 'pattern',
            SVG + 'marker', SVG + 'title', SVG + 'desc')
        mm = mul(m, parse_transform(el.get('transform')))
        cl = clip
        if el.tag == SVG + 'svg' and chain[1:]:
            x, y = number(el.get('x'), 0), number(el.get('y'), 0)
            w, h = number(el.get('width'), 0), number(el.get('height'), 0)
            r = rect_of(mm, x, y, x + w, y + h)
            cl = intersect(cl, r)
            v = view_box(el)
            if el.get('viewBox') and v[2] and v[3]:
                s = min(w / v[2], h / v[3])
                mm = mul(mm, (1, 0, 0, 1, x + (w - v[2] * s) / 2, y + (h - v[3] * s) / 2))
                mm = mul(mm, (s, 0, 0, s, -v[0] * s, -v[1] * s))
            else:
                mm = mul(mm, (1, 0, 0, 1, x, y))
        cp = el.get('clip-path')
        if cp:
            ref = re.search(r'#([^)\s]+)', cp)
            node = ref and root.find(".//*[@id='%s']" % ref.group(1))
            if node is not None:
                for r in node.iter(SVG + 'rect'):
                    x, y = number(r.get('x'), 0), number(r.get('y'), 0)
                    cl = intersect(cl, rect_of(mm, x, y, x + number(r.get('width'), 0),
                                               y + number(r.get('height'), 0)))
        if el.tag == SVG + 'text':
            words = collapse(''.join(el.itertext())).strip()
            box = None
            if words and not hide:
                bs = [rect_of(mm, *b) for b in label_box(el, st, chain, rules)]
                if bs:
                    box = (min(b[0] for b in bs), min(b[1] for b in bs),
                           max(b[2] for b in bs), max(b[3] for b in bs))
                    if cl is not None:
                        if box[2] <= cl[0] or box[0] >= cl[2] or box[3] <= cl[1] or box[1] >= cl[3]:
                            box = None  # clipped away: not drawn
                        else:
                            box = intersect(box, cl)
            out.append((box, words))
            return
        for c in el:
            walk(c, [c] + chain, st, mm, cl, hide)

    walk(root, [root], base, ID, None, False)
    return out, vb


def intersect(a, b):
    if a is None:
        return b
    return (max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3]))


def problems(path):
    found, vb = labels(path)
    said = []
    drawn = [(i, b, w) for i, (b, w) in enumerate(found) if b is not None]
    for i, b, w in drawn:
        if b[0] < vb[0] - TOL or b[2] > vb[0] + vb[2] + TOL or b[1] < vb[1] - TOL \
                or b[3] > vb[1] + vb[3] + TOL:
            said.append('OUT  "%s": %.1f..%.1f × %.1f..%.1f, the drawing %g..%g × %g..%g'
                        % (w[:50], b[0], b[2], b[1], b[3], vb[0], vb[0] + vb[2], vb[1], vb[1] + vb[3]))
    for k, (i, a, wa) in enumerate(drawn):
        for j, b, wb in drawn[k + 1:]:
            w = min(a[2], b[2]) - max(a[0], b[0])
            h = min(a[3], b[3]) - max(a[1], b[1])
            if w > 1 and h > 0.4 * min(a[3] - a[1], b[3] - b[1]):
                said.append('OVER "%s" and "%s"' % (wa[:40], wb[:40]))
    return said, found


def main(argv):
    out_json = None
    if argv[:1] == ['--json']:
        out_json, argv = argv[1], argv[2:]
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    paths = argv or [os.path.join(here, 'docs', 'images')]
    files = []
    for p in paths:
        if os.path.isdir(p):
            for d, _, fs in os.walk(p):
                files += [os.path.join(d, f) for f in fs if f.endswith('.svg')]
        else:
            files.append(p)
    bad, boxes = 0, {}
    for f in sorted(files):
        said, found = problems(f)
        if paths and os.path.isdir(paths[0]):
            boxes[os.path.relpath(f, paths[0])] = [
                None if b is None else [round(v, 2) for v in b] for b, _ in found]
        for s in said:
            print('%s: %s' % (os.path.relpath(f), s))
        bad += len(said)
    if out_json:
        with open(out_json, 'w') as fh:
            json.dump(boxes, fh)
    print('%d drawings, %d labels past the edge or over each other' % (len(files), bad))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
