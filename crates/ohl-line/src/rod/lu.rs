// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The linear system of a rod's Newton step, solved by the band it is.
//!
//! The matrix (the Lagrangian's Hessian beside the constraints' rows and
//! columns) is mostly zeros, and where they are is known before it is
//! worked out ([`Band`]): two unknowns per piece, each piece bending against
//! its neighbours alone; the pieces up to a point held by a string beside
//! one another; the far end's and the strings' rows and columns beside all
//! of them.
//!
//! [`solve`] is an LU decomposition with partial pivoting that does
//! exactly the operations of nalgebra's `m.lu().solve(b)`, in the same
//! order, but those multiplying by a zero (O17's question 28, decided
//! 2026-12-11); since 2026-12-16 the places that are zero by the band are
//! not even looked at. Every entry gets the same updates in the same
//! order, so every number of the result is the same bit for bit, but for
//! the sign of a zero against nalgebra's (−0 + 0 is +0); against the solve
//! that looked at every entry the sign is the same too (tested).

use nalgebra::{DMatrix, DVector};

/// Where a Newton step's matrix can have entries other than zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Band {
    /// The pieces' unknowns, two per piece: the band. The rows and columns
    /// after them (the far end's, the taut strings') are the border,
    /// anything anywhere.
    pub(super) pieces: usize,
    /// The first so many of the pieces' unknowns may each stand beside
    /// every other of them (the pieces up to the last point a string
    /// holds); the others beside their own piece's and its neighbours'
    /// alone. 0 without strings.
    pub(super) full: usize,
}

impl Band {
    /// The last of the pieces' rows with an entry in the pieces' column
    /// `k`; by symmetry the last of the pieces' columns in row `k`. Never
    /// smaller for a larger `k`.
    fn reach(self, k: usize) -> usize {
        // (The next piece's second unknown.)
        let neighbour = (k / 2 * 2 + 3).min(self.pieces - 1);
        if k < self.full {
            neighbour.max(self.full - 1)
        } else {
            neighbour
        }
    }

    /// Whether `m` is zero everywhere but where the band allows.
    fn holds(self, m: &DMatrix<f64>) -> bool {
        (0..self.pieces)
            .all(|c| (self.reach(c) + 1..self.pieces).all(|r| m[(r, c)] == 0.0 && m[(c, r)] == 0.0))
    }
}

/// A number not finite came in or up: what is skipped, products of nought,
/// may then not be nought (nalgebra's own solve is to be taken).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NotFinite;

/// Whether every number is finite (none let out early: the compiler looks
/// at several at once).
fn finite(x: &[f64]) -> bool {
    x.iter().fold(true, |all, v| all & v.is_finite())
}

/// Solves `m x = b` for a square `m` with zeros where `band` says. None as
/// nalgebra's: a pivot of zero (a singular matrix).
///
/// Changing rows and filling in keep every column within its rows: in the
/// pieces' column `i` a row goes down no further than the column reaches
/// ([`Band::reach`]) or into the border, and no later column reaches less
/// far. A row's last column does change (a border row moved up reaches
/// through the whole band), so it is kept for each row.
///
/// The products of the two triangles with the right-hand side are all made
/// (a product of nought can still turn −0 into +0).
///
/// Expected cost: about 9 µs at 40 pieces (47 µs looking at every entry).
pub(super) fn solve(
    mut m: DMatrix<f64>,
    b: &DVector<f64>,
    band: Band,
) -> Result<Option<DVector<f64>>, NotFinite> {
    let size = m.nrows();
    let nb = band.pieces;
    debug_assert!(band.holds(&m), "entries outside {band:?}");
    let mut x = b.clone();
    let x_ = x.as_mut_slice();
    let a = m.as_mut_slice();
    if !finite(a) || !finite(x_) {
        return Err(NotFinite);
    }
    // Each row's last column of the band with an entry (the border's
    // columns are always looked at).
    let mut last: Vec<usize> = (0..size)
        .map(|r| if r < nb { band.reach(r) } else { nb - 1 })
        .collect();
    let mut rows: Vec<usize> = Vec::with_capacity(size);
    for i in 0..size {
        let col = i * size;
        // The rows below i that can have an entry in column i: the band's
        // up to its reach, then the border's.
        let reach = if i < nb { band.reach(i) + 1 } else { i + 1 };
        let border = nb.max(i + 1);
        let below = (i + 1..reach).chain(border..size);
        // The pivot: the first entry of largest magnitude from row i down
        // (nalgebra's `icamax`).
        let mut piv = i;
        let mut most = a[col + i].abs();
        for r in below.clone() {
            let y = a[col + r].abs();
            if y > most {
                most = y;
                piv = r;
            }
        }
        let diag = a[col + piv];
        // (No pivot in this column: left as it is, nalgebra's `continue`.)
        if diag != 0.0 {
            if piv != i {
                // The columns done (the triangle below the diagonal) are
                // not read again: the right-hand side goes along, below.
                a.swap(col + i, col + piv);
                let end = last[i].max(last[piv]) + 1;
                for c in (i + 1..end).chain(border..size) {
                    a.swap(c * size + i, c * size + piv);
                }
                last.swap(i, piv);
                x_.swap(i, piv);
            }
            let inv = 1.0 / diag;
            rows.clear();
            for r in below {
                if a[col + r] != 0.0 {
                    a[col + r] *= inv;
                    rows.push(r);
                    last[r] = last[r].max(last[i]);
                }
            }
            let (done, rest) = a.split_at_mut(col + size);
            let l = &done[col..];
            for c in (i + 1..last[i] + 1).chain(border..size) {
                let column = &mut rest[(c - i - 1) * size..(c - i) * size];
                let u = column[i];
                if u != 0.0 {
                    for &r in &rows {
                        column[r] += -u * l[r];
                    }
                }
            }
        }
        // The right-hand side: the lower triangle's column i taken from it
        // (nalgebra's `solve_lower_triangular_with_diag_mut` after all the
        // row changes: each number gets the same products in the same
        // order).
        let coeff = x_[i];
        for (y, l) in x_[i + 1..].iter_mut().zip(&a[col + i + 1..col + size]) {
            *y += -coeff * l;
        }
    }
    if !finite(a) {
        return Err(NotFinite);
    }
    // The upper triangle (nalgebra's `solve_upper_triangular_mut`).
    for i in (0..size).rev() {
        let column = &a[i * size..(i + 1) * size];
        let diag = column[i];
        if diag == 0.0 {
            return Ok(None);
        }
        let coeff = x_[i] / diag;
        x_[i] = coeff;
        for (y, u) in x_[..i].iter_mut().zip(column) {
            *y += -coeff * u;
        }
    }
    Ok(Some(x))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    thread_local! {
        /// The Newton steps compared on this thread (none: not asked).
        static COMPARED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    }

    /// `f` with the linear solve of every Newton step on this thread
    /// compared with the full one ([`full`]), bit for bit; how many there
    /// were.
    pub(crate) fn compared<R>(f: impl FnOnce() -> R) -> (R, usize) {
        COMPARED.with(|c| c.set(Some(0)));
        let r = f();
        (r, COMPARED.with(std::cell::Cell::take).unwrap_or(0))
    }

    /// A Newton step's linear solve `solved` against the full one, where
    /// asked ([`compared`]).
    pub(in crate::rod) fn check(
        m: impl Fn() -> DMatrix<f64>,
        b: &DVector<f64>,
        solved: &Option<DVector<f64>>,
    ) {
        if let Some(n) = COMPARED.with(std::cell::Cell::get) {
            assert!(same(solved, &full(&m(), b)), "Newton step {n}");
            COMPARED.with(|c| c.set(Some(n + 1)));
        }
    }

    /// The solve before 2026-12-16, every entry looked at and those of
    /// nought left out: what [`solve`] is compared with.
    pub(in crate::rod) fn full(m: &DMatrix<f64>, b: &DVector<f64>) -> Option<DVector<f64>> {
        let dense = || m.clone().lu().solve(b);
        let size = m.nrows();
        if m.ncols() != size || b.len() != size {
            return dense();
        }
        if !m.iter().chain(b.iter()).all(|x| x.is_finite()) {
            return dense();
        }
        let mut a = m.clone();
        let mut swaps: Vec<(usize, usize)> = Vec::new();
        let mut rows: Vec<usize> = Vec::with_capacity(size);
        let mut cols: Vec<usize> = Vec::with_capacity(size);
        for i in 0..size {
            // The pivot: the first entry of largest magnitude from row i down
            // (nalgebra's `icamax`).
            let mut piv = i;
            let mut most = a[(i, i)].abs();
            for r in i + 1..size {
                let x = a[(r, i)].abs();
                if x > most {
                    most = x;
                    piv = r;
                }
            }
            let diag = a[(piv, i)];
            if diag == 0.0 {
                // No pivot in this column: left as it is (nalgebra's `continue`).
                continue;
            }
            if piv != i {
                swaps.push((i, piv));
                a.swap_rows(i, piv);
            }
            let inv = 1.0 / diag;
            rows.clear();
            for r in i + 1..size {
                if a[(r, i)] != 0.0 {
                    a[(r, i)] *= inv;
                    rows.push(r);
                }
            }
            cols.clear();
            for c in i + 1..size {
                if a[(i, c)] != 0.0 {
                    cols.push(c);
                }
            }
            for &c in &cols {
                let u = a[(i, c)];
                for &r in &rows {
                    let l = a[(r, i)];
                    a[(r, c)] += -u * l;
                }
            }
        }
        if !a.iter().all(|x| x.is_finite()) {
            return dense();
        }
        // The right-hand side permuted, then the two triangles (as nalgebra's
        // `solve_lower_triangular_with_diag_mut` and
        // `solve_upper_triangular_mut`, every product made).
        let mut x = b.clone();
        for &(i, p) in &swaps {
            x.swap_rows(i, p);
        }
        for i in 0..size.saturating_sub(1) {
            let coeff = x[i] / 1.0;
            for r in i + 1..size {
                x[r] += -coeff * a[(r, i)];
            }
        }
        for i in (0..size).rev() {
            let diag = a[(i, i)];
            if diag == 0.0 {
                return None;
            }
            let coeff = x[i] / diag;
            x[i] = coeff;
            for r in 0..i {
                x[r] += -coeff * a[(r, i)];
            }
        }
        Some(x)
    }

    /// The same numbers bit for bit, the signs of the zeros too.
    pub(in crate::rod) fn same(x: &Option<DVector<f64>>, y: &Option<DVector<f64>>) -> bool {
        match (x, y) {
            (Some(x), Some(y)) => {
                x.len() == y.len() && x.iter().zip(y).all(|(a, b)| a.to_bits() == b.to_bits())
            }
            (None, None) => true,
            _ => false,
        }
    }

    /// The same numbers bit for bit, but for the sign of a zero.
    pub(in crate::rod) fn same_but_zeros(
        x: &Option<DVector<f64>>,
        y: &Option<DVector<f64>>,
    ) -> bool {
        // (−0 + 0 is +0, anything else unchanged.)
        let plain = |x: &Option<DVector<f64>>| x.as_ref().map(|x| x.map(|v| v + 0.0));
        same(&plain(x), &plain(y))
    }

    /// Numbers between −1 and 1, the same every time.
    fn random() -> impl FnMut() -> f64 {
        let mut seed: u64 = 0x2812_2026;
        move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        }
    }

    /// A matrix with entries wherever `band` and `border` rows and columns
    /// allow; `edge` times larger in the border.
    fn banded(
        band: Band,
        border: usize,
        edge: f64,
        rand: &mut impl FnMut() -> f64,
    ) -> DMatrix<f64> {
        let size = band.pieces + border;
        let mut m = DMatrix::zeros(size, size);
        for r in 0..size {
            for c in 0..size {
                let outside = r < band.pieces && c < band.pieces && band.reach(r.min(c)) < r.max(c);
                // (The far end's and the strings' own corner is nought.)
                let corner = r >= band.pieces && c >= band.pieces;
                if !outside && !corner {
                    let in_border = r >= band.pieces || c >= band.pieces;
                    m[(r, c)] = rand()
                        * match (r == c, in_border) {
                            (true, _) => 10.0,
                            (_, true) => edge,
                            _ => 1.0,
                        };
                }
            }
        }
        m
    }

    /// The solve looking at the band alone gives the one looking at every
    /// entry bit for bit, and nalgebra's but for the sign of a zero: on
    /// random matrices of every size and border, strings holding none, some
    /// or all of the pieces; the pivots in the diagonal, beside it and in
    /// the border; right-hand sides with zeros of both signs.
    #[test]
    fn the_band_alone_gives_the_full_solve_bit_for_bit() {
        let mut rand = random();
        let mut moved = 0;
        for case in 0..1500 {
            let n = 4 + case % 39;
            let band = Band {
                pieces: 2 * n,
                full: if case % 3 == 0 {
                    2 * (case / 3 % n + 1)
                } else {
                    0
                },
            };
            let border = 3 + case % 4;
            let edge = [1.0, 100.0, 0.01][case / 2 % 3];
            let mut m = banded(band, border, edge, &mut rand);
            let size = m.nrows();
            if case % 4 == 1 {
                // No heavy diagonal: rows change all along the band.
                for k in 0..size {
                    m[(k, k)] *= 0.01;
                }
            }
            if case % 7 == 3 {
                // Gaps within the band.
                for k in 0..size {
                    let c = (k * 5 + case) % size;
                    m[(k, c)] = 0.0;
                }
            }
            let mut b = DVector::from_fn(size, |_, _| rand());
            for k in 0..size {
                match (k + case) % 9 {
                    0 => b[k] = 0.0,
                    4 => b[k] = -0.0,
                    _ => {}
                }
            }
            let ours = solve(m.clone(), &b, band).expect("finite");
            assert!(same(&ours, &full(&m, &b)), "case {case}");
            assert!(
                same_but_zeros(&ours, &m.clone().lu().solve(&b)),
                "case {case}, nalgebra's"
            );
            assert!(ours.is_some(), "case {case}");
            let mut still = DVector::from_fn(size, |r, _| r as f64);
            m.lu().p().permute_rows(&mut still);
            moved += usize::from((0..size).any(|r| still[r] != r as f64));
        }
        // Most of them changed rows (the diagonal alone needs none).
        assert!(moved > 700, "{moved}");
    }

    /// The numbers of a planar rod: nought across its plane, in the matrix
    /// and on the right, with either sign.
    #[test]
    fn zeros_keep_their_sign() {
        let mut rand = random();
        for case in 0..200 {
            let band = Band {
                pieces: 2 * (4 + case % 20),
                full: 0,
            };
            let mut m = banded(band, 3, 1.0, &mut rand);
            let size = m.nrows();
            for r in 0..size {
                for c in 0..size {
                    if r % 2 != c % 2 {
                        m[(r, c)] = if (r + case) % 3 == 0 { -0.0 } else { 0.0 };
                    }
                }
            }
            let b = DVector::from_fn(size, |r, _| match (r % 2, (r + case) % 4) {
                (0, _) => rand(),
                (_, 0) => -0.0,
                _ => 0.0,
            });
            let ours = solve(m.clone(), &b, band).expect("finite");
            assert!(same(&ours, &full(&m, &b)), "case {case}");
        }
    }

    /// A singular matrix: none, as the full solve and nalgebra say — a
    /// column of zeros anywhere, a piece that nothing holds, nothing at
    /// all; with two equal rows whatever they say (rounding decides).
    #[test]
    fn singular_matrices_are_none_both_ways() {
        let mut rand = random();
        for case in 0..400 {
            let band = Band {
                pieces: 2 * (3 + case % 17),
                full: if case % 2 == 0 { 4 } else { 0 },
            };
            let mut m = banded(band, 3 + case % 3, 1.0, &mut rand);
            let size = m.nrows();
            let at = case * 7 % size;
            match case % 4 {
                0 => m.fill_column(at, 0.0),
                1 => m.fill_row(at, 0.0),
                2 if case % 16 == 2 => m.fill(0.0),
                2 => {
                    m.fill_row(at, 0.0);
                    m.fill_column(at, 0.0);
                }
                _ => {
                    let twin = m.row(size - 1).into_owned();
                    m.set_row(size - 2, &twin);
                }
            }
            let b = DVector::from_fn(size, |_, _| rand());
            let ours = solve(m.clone(), &b, band).expect("finite");
            assert!(same(&ours, &full(&m, &b)), "case {case}");
            assert!(
                same_but_zeros(&ours, &m.clone().lu().solve(&b)),
                "case {case}"
            );
            assert!(case % 4 == 3 || ours.is_none(), "case {case}");
        }
    }

    /// A number not finite in the matrix, on the right, or coming up in the
    /// decomposition is said, where the full solve takes nalgebra's.
    #[test]
    fn numbers_not_finite_are_said() {
        let mut rand = random();
        let band = Band {
            pieces: 24,
            full: 6,
        };
        let m = banded(band, 4, 1.0, &mut rand);
        let b = DVector::from_fn(28, |_, _| rand());
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for at in [(0, 0), (3, 5), (23, 22), (27, 1), (1, 27), (27, 27)] {
                let mut m = m.clone();
                m[at] = bad;
                assert_eq!(solve(m, &b, band), Err(NotFinite), "{bad} at {at:?}");
            }
            let mut b = b.clone();
            b[13] = bad;
            assert_eq!(solve(m.clone(), &b, band), Err(NotFinite), "{bad} right");
        }
        // Finite at first: the products run over.
        let mut large = m.clone();
        large *= 1e200;
        large[(0, 0)] = 1e-200;
        for r in 1..28 {
            large[(r, 0)] = 0.0;
        }
        large[(1, 0)] = 0.9e-200;
        large[(0, 1)] = 1e308;
        large[(1, 1)] = -1.7e308;
        assert_eq!(solve(large.clone(), &b, band), Err(NotFinite));
        assert!(!finite(large.lu().lu_internal().as_slice()));
    }
}
