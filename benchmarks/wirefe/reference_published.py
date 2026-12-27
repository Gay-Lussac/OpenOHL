# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
# License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

"""Independent calculation of the published cable cases
(benchmarks/wirefe/published.toml).

The expected values of the cases are the numbers PRINTED in the papers. This
script computes the same cases without any OpenOHL code: a cable is the
integral of its tangent F/|F| (1 + |F|/EA) along its unstressed length, by
Gauss-Legendre quadrature (benchmarks/reference/textbook_reference.py), the
unknowns by Newton with a difference quotient. It gives

- the two unstressed lengths of pubcable-001, from the state the papers
  describe (they print them rounded, it seems to whole feet:
  413 and 613 ft);
- what separates the two columns of positions printed for pubcable-002...004
  (the weight per metre of unstressed or of stretched cable);
- all three balances of a cable over a pulley on a level slot, and which of
  them are stable (not a case yet: docs/validation/textbook.md, "Not covered yet");
- two published cases which are NOT used, and why (docs/validation/textbook.md).

Run: python3 -I benchmarks/wirefe/reference_published.py  (standard library only)
"""

import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "reference"))
import textbook_reference as tr  # noqa: E402


def end(F0, q, L, EA):
    """Where a piece ends (x, z) and its tension vector there."""
    X, _, _ = tr.cable_integrals(F0, [0.0, -q], L, EA)
    return X, [F0[0], F0[1] + q * L]


def newton(f, x, scale):
    """Root of f; the unknowns are x[i] * scale[i]."""
    at = lambda y: f([a * s for a, s in zip(y, scale)])
    for _ in range(100):
        r = at(x)
        if max(map(abs, r)) < 1e-10:
            return [a * s for a, s in zip(x, scale)]
        J = [[0.0] * len(x) for _ in x]
        for j in range(len(x)):
            y = list(x)
            y[j] += 1e-6
            for i, v in enumerate(at(y)):
                J[i][j] = (v - r[i]) / 1e-6
        dx = tr.solve_linear(J, [-v for v in r])
        step = min(1.0, 0.2 / max(map(abs, dx)))
        x = [a + step * d for a, d in zip(x, dx)]
    raise RuntimeError(f"no convergence, {r}")


# --------------------------------------- pubcable-001: a load on a cable
def point_load():
    EA, w, S, P = 548.4e-6 * 131e9, 46.12, 304.8, 35586.0

    def ends(F0, a, b, load):
        X1, F1 = end(F0, w, a, EA)
        X2, _ = end([F1[0], F1[1] + load], w, b, EA)
        return X1, [X1[0] + X2[0] - S, X1[1] + X2[1]]

    def loaded(a, b, load):
        H = 18000.0 + load * 1.6
        F = newton(lambda u: ends(u, a, b, load)[1], [1.0, -0.4 - load / 9e4], [H, H])
        return ends(F, a, b, load)[0]

    print("pubcable-001, printed: vertical -5.626 m, horizontal -0.859 m")
    for sag in (29.276, 29.262):
        def state(u):
            X1, r = ends(u[:2], u[2], u[3], 0.0)
            return [X1[0] - 121.92, X1[1] + sag] + r

        u = newton(state, [1.0, -0.4, 1.2588, 1.8685], [18000.0, 18000.0, 100.0, 100.0])
        a, b = u[2:]
        p0, p1 = loaded(a, b, 0.0), loaded(a, b, P)
        print(f"  sag {sag} m at 121.92 m: lengths {a:.6f} + {b:.6f} m, "
              f"moved {p1[1] - p0[1]:.5f}, {p1[0] - p0[0]:.5f} m; "
              f"the middle of the cable {end(u[:2], w, (a + b) / 2, EA)[0][1]:.4f} m")
    p0, p1 = loaded(125.88, 186.85, 0.0), loaded(125.88, 186.85, P)
    print(f"  lengths as printed 125.88 + 186.85 m: moved {p1[1] - p0[1]:.5f}, {p1[0] - p0[0]:.5f} m")


# ------------------------------- pubcable-002...004: supports apart in height
def heavy_cable():
    EA, q, L0, S = 1.31e11 * 548.4e-6, 5000.0, 308.8, 304.8

    def march(H, V, stretched, share, n=1500):
        """Runge-Kutta along the unstressed length; the weight per metre of
        unstressed or of stretched cable."""
        def d(v):
            T = math.hypot(H, v)
            k = 1 + T / EA
            return H / T * k, v / T * k, q * (k if stretched else 1.0)

        x, z, v, h = 0.0, 0.0, V, L0 * share / n
        for _ in range(n):
            a = d(v)
            b = d(v + h / 2 * a[2])
            c = d(v + h / 2 * b[2])
            e = d(v + h * c[2])
            x, z, v = (o + h / 6 * (a[i] + 2 * b[i] + 2 * c[i] + e[i]) for i, o in enumerate((x, z, v)))
        return x, z, v

    print("pubcable-002...004: point of half the unstressed length; H, V at the far support")
    for h in (0.0, 50.0, 100.0):
        for stretched in (False, True):
            f = lambda u: [a - b for a, b in zip(march(u[0], u[1], stretched, 1.0), (S, h))]
            H, V = newton(f, [1.7 + h / 90, -0.77 + h / 85], [1e6, 1e6])
            x, z, _ = march(H, V, stretched, 0.5)
            print(f"  {h:5.0f} m up, weight per metre {'stretched' if stretched else 'unstressed'}: "
                  f"({x:.5f}, {z:.4f}) m, H {H / 1e3:.3f} kN, V {march(H, V, stretched, 1.0)[2] / 1e3:.3f} kN")

    # What the rounding of the printed modulus and area can move in case C.
    def place(modulus, area):
        ea = modulus * area
        F = newton(lambda u: [a - b for a, b in zip(end(u, q, L0, ea)[0], (S, 100.0))], [3.18, 0.29], [1e6, 1e6])
        return end(F, q, L0 / 2, ea)[0] + [F[0]]

    b = place(1.31e11, 548.4e-6)
    for what, r in (("modulus +0.05 GPa", place(1.3105e11, 548.4e-6)), ("area +0.05 mm2", place(1.31e11, 548.45e-6))):
        print(f"  100 m up, {what}: x {(r[0] - b[0]) * 1e3:+.2f} mm, z {(r[1] - b[1]) * 1e3:+.2f} mm, "
              f"H {(r[2] - b[2]) / 1e3:+.3f} kN")


# --------------------------------- not a case yet: a pulley on a slot
def pulley():
    EA, w, total = 8.05e-4 * 1.6e10, 62.0679, 500.0
    print("not a case yet: pulley at 100 m, supports at (0, 0) and (300, 50) m")

    def sides(x, s, H, V):
        """The pulley held at x with the length s before it: the pull of the
        two sides along the slot (first less second) and the tension of the
        second side less the first's: how the energy grows with x and s."""
        a = newton(lambda u: [p - o for p, o in zip(end(u, w, s, EA)[0], (x, 100.0))], [H / 1e4, V / 1e4], [1e4, 1e4])
        b = newton(lambda u: [p - o for p, o in zip(end(u, w, total - s, EA)[0], (300.0 - x, -50.0))],
                   [H / 1e4, -(V + w * s) / 1e4], [1e4, 1e4])
        return a[0] - b[0], math.hypot(*b) - math.hypot(a[0], a[1] + w * s)

    for start in ([0.47, 1.11, 0.47, 0.69], [1.37, 2.22, 0.27, -0.35], [2.83, 4.47, 0.52, -1.0]):
        def f(u):
            x, s, H, V = u
            X1, F1 = end([H, V], w, s, EA)
            # Equal tension and no force along the slot: the vertical part
            # turns over.
            X2, _ = end([H, -F1[1]], w, total - s, EA)
            return [X1[0] - x, X1[1] - 100.0, X2[0] - (300.0 - x), X2[1] + 50.0]

        x, s, H, V = newton(f, start, [100.0, 100.0, 1e4, 1e4])
        print(f"  x {x:.4f} m, first length {s:.4f} m, tension {math.hypot(H, V + w * s) / 1e3:.5f} kN")
        d = 1e-3
        by_x = [(p - o) / 2 / d for p, o in zip(sides(x + d, s, H, V), sides(x - d, s, H, V))]
        by_s = [(p - o) / 2 / d for p, o in zip(sides(x, s + d, H, V), sides(x, s - d, H, V))]
        m, q = (by_x[0] + by_s[1]) / 2, math.hypot((by_x[0] - by_s[1]) / 2, (by_x[1] + by_s[0]) / 2)
        print(f"    least stiffness about {m - q:.0f} N/m: {'stable' if m > q else 'unstable'}; "
              f"of the length alone, the pulley held: {by_s[1]:.0f} N/m")


# ------------------------------------------------------------- not used
def moved_end():
    """Demir & Polat's case 2 (Peyrot & Goulois): the positions of the
    moved end taken 20 m apart, which the text does not say."""
    print("not used, case 2: EA 3e7 N, the end at (x, -60) m under the fixed one, +100 K")
    k = 1 + 0.65e-3
    for x in (20.0, 40.0, 60.0, 80.0):
        F = tr.solve_piece([x, -60.0], 100.0 * k, [0.0, -1.0 / k], 3e7)
        print(f"  x {x:.0f} m: {F[0]:.3f}, {F[1] + 100.0:.3f} N")


def rollers():
    """Demir & Polat's case 3 with the inputs printed, and with the cable
    lengthened by 1.2e-5 / K times 40 K, which the paper does not mention."""
    EA, w = 7.854e-5 * 200e9, 6.0482

    def lowest(F, pieces):
        x = z = 0.0
        best = (0.0, 0.0)
        for L, q, P in pieces:
            s = -F[1] / q
            if 0 < s < L:
                X, _ = end(F, q, s, EA)
                best = min(best, (z + X[1], x + X[0]))
            X, F = end(F, q, L, EA)
            x, z = x + X[0], z + X[1]
            best = min(best, (z, x))
            F = [F[0], F[1] + P]
        return best

    print("not used, case 3; printed: -25.867 (-25.925) m; -22.279...-22.287, -11.510, -10.493...-10.496 m")
    for dt in (0.0, 40.0):
        k = 1 + 1.2e-5 * dt

        def spans(u, share):
            a, b = u[0], u[1]
            g = lambda L, q, P=0.0: (L * k, q / k, P)
            return ([g(63.0, w, 5080.488 * share), g(a - 63.0, w)],
                    [g(126.0 - a, w), g(63.0, w + 60.482), g(a + b - 189.0, w)],
                    [g(252.0 - a - b, w, 2540.488 * share), g(63.0, w)])

        def f(u, share):
            r, T = [], []
            for i, pieces in enumerate(spans(u, share)):
                F = list(u[2 + 2 * i: 4 + 2 * i])
                T.append(math.hypot(*F))
                x = z = 0.0
                for L, q, P in pieces:
                    X, F = end(F, q, L, EA)
                    x, z, last = x + X[0], z + X[1], math.hypot(*F)
                    F = [F[0], F[1] + P]
                T.append(last)
                r += [x - 100.0, z]
            return r + [(T[1] - T[2]) / 1e3, (T[3] - T[4]) / 1e3]

        scale = [100.0, 100.0] + [1e3] * 6
        u = newton(lambda v: f(v, 0.0), [1.001, 1.148, 3.6, -0.3, 1.7, -3.3, 3.6, -0.3], scale)
        first = lowest(u[4:6], spans(u, 0.0)[1])
        for i in range(1, 11):
            u = newton(lambda v: f(v, i / 10), [a / s for a, s in zip(u, scale)], scale)
        last = [lowest(u[2 + 2 * i: 4 + 2 * i], p) for i, p in enumerate(spans(u, 1.0))]
        print(f"  {dt:.0f} K: middle span {first[0]:.4f} m; loaded " + ", ".join(f"{z:.4f} m" for z, _ in last))


if __name__ == "__main__":
    point_load()
    heavy_cable()
    pulley()
    moved_end()
    rollers()
