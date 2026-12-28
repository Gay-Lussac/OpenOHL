// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Where a results table ([`crate::check_ui::ResultTable`]) has its rows
//! (2026-12-28): held, or made when they are asked for ([`ReadRows`]), so
//! that a table of millions of rows holds the text of those in view only.
//! Which rows are shown and in what order takes nothing while every row is
//! shown as given, else four bytes a row ([`Order`]).

use std::borrow::Cow;
use std::collections::HashMap;
use std::io;
use std::ops::Range;

use crate::check_ui::{Cell, Key, Row};

/// Rows made when they are asked for, the same each time.
pub trait ReadRows: Sync {
    /// How many.
    fn count(&self) -> usize;

    /// The row.
    fn row(&self, k: usize) -> Row;

    /// Its cell of a column (none: it has none there).
    fn cell(&self, k: usize, column: usize) -> Option<Cell>;

    /// Whether it is a violation.
    fn violation(&self, k: usize) -> bool;
}

/// The rows of a table.
pub enum RowsOf<'a> {
    /// Held.
    Held(Cow<'a, [Row]>),
    /// Made when asked for.
    Read(&'a dyn ReadRows),
}

/// The rows worked out together by one thread.
const PART: usize = 16_384;

impl RowsOf<'_> {
    /// How many.
    pub fn len(&self) -> usize {
        match self {
            Self::Held(r) => r.len(),
            Self::Read(r) => r.count(),
        }
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The row.
    pub fn row(&self, k: usize) -> Cow<'_, Row> {
        match self {
            Self::Held(r) => Cow::Borrowed(&r[k]),
            Self::Read(r) => Cow::Owned(r.row(k)),
        }
    }

    /// Whether it is a violation.
    pub fn violation(&self, k: usize) -> bool {
        match self {
            Self::Held(r) => r[k].violation,
            Self::Read(r) => r.violation(k),
        }
    }

    /// How many are violations.
    pub fn violations(&self) -> usize {
        (0..self.len()).filter(|&k| self.violation(k)).count()
    }

    /// Its cell of a column.
    pub fn cell(&self, k: usize, column: usize) -> Option<Cow<'_, Cell>> {
        match self {
            Self::Held(r) => r[k].cells.get(column).map(Cow::Borrowed),
            Self::Read(r) => r.cell(k, column).map(Cow::Owned),
        }
    }

    /// The rows kept: only the violations when `only`, only those with a
    /// cell holding `search` (in small letters; empty: any).
    ///
    /// Expected cost of a search: some 2 µs a row made, on every core.
    pub fn kept(&self, only: bool, search: &str) -> Order {
        if !only && search.is_empty() {
            return Order::All(self.len());
        }
        let holds = |k: usize| {
            search.is_empty()
                || (self.row(k).cells.iter()).any(|c| c.text.to_lowercase().contains(search))
        };
        let parts = ohl_core::parallel::each_part(&parts(self.len()), |part| {
            (part.clone())
                .filter(|&k| (!only || self.violation(k)) && holds(k))
                .map(|k| k as u32)
                .collect::<Vec<u32>>()
        });
        Order::Some(parts.concat())
    }

    /// `rows` sorted by a column, those alike in the order given.
    ///
    /// Expected cost: a cell a row made on every core, then the sort; 16
    /// bytes a row meanwhile.
    pub fn sorted(&self, rows: Order, column: usize, ascending: bool) -> Order {
        let mut of: Vec<u32> = rows.iter().map(|k| k as u32).collect();
        let keys = self.keys(&of, column);
        // By their places in `of`: a key a row, read once.
        let mut at: Vec<u32> = (0..of.len() as u32).collect();
        at.sort_by(|&a, &b| {
            let o = keys[a as usize].cmp(&keys[b as usize]);
            if ascending { o } else { o.reverse() }
        });
        for a in &mut at {
            *a = of[*a as usize];
        }
        of.clear();
        Order::Some(at)
    }

    /// How each of `rows` sorts by a column, as whole numbers in the same
    /// order: by value (as [`f64::total_cmp`]), then by text, then those
    /// without a cell there.
    fn keys(&self, rows: &[u32], column: usize) -> Vec<i64> {
        // Per part its keys, a text's being its place among the part's.
        let parts = ohl_core::parallel::each_part(&parts(rows.len()), |part| {
            let mut texts: Vec<String> = Vec::new();
            let mut met: HashMap<String, i64> = HashMap::new();
            let keys: Vec<i64> = rows[part.clone()]
                .iter()
                .map(|&k| match self.cell(k as usize, column) {
                    None => i64::MAX,
                    Some(c) => match &c.key {
                        Key::Num(x) => of_value(*x),
                        Key::Text(t) => {
                            TEXT + *met.entry(t.clone()).or_insert_with(|| {
                                texts.push(t.clone());
                                texts.len() as i64 - 1
                            })
                        }
                    },
                })
                .collect();
            (keys, texts)
        });
        // The texts of every part in their order, each once.
        let mut all: Vec<&str> = (parts.iter())
            .flat_map(|p| p.1.iter().map(String::as_str))
            .collect();
        all.sort_unstable();
        all.dedup();
        let mut out = Vec::with_capacity(rows.len());
        for (keys, texts) in &parts {
            let place: Vec<i64> = (texts.iter())
                .map(|t| TEXT + all.partition_point(|a| *a < t.as_str()) as i64)
                .collect();
            out.extend(keys.iter().map(|&k| match k {
                i64::MAX => k,
                k if k >= TEXT => place[(k - TEXT) as usize],
                k => k,
            }));
        }
        out
    }
}

/// `0..n` in parts.
fn parts(n: usize) -> Vec<Range<usize>> {
    (0..n).step_by(PART).map(|a| a..(a + PART).min(n)).collect()
}

/// The first key of a text: above the bits of every value, not a number
/// ones included ([`of_value`]).
const TEXT: i64 = 0x7ff8_0000_0000_0001;

/// `x` as a whole number in the order of [`f64::total_cmp`].
fn of_value(x: f64) -> i64 {
    let bits = x.to_bits() as i64;
    (bits ^ (((bits >> 63) as u64) >> 1) as i64).min(TEXT - 1)
}

/// Rows in the order shown (their numbers in the rows given).
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    /// Every one of so many, as given.
    All(usize),
    /// These.
    Some(Vec<u32>),
}

impl Order {
    /// How many.
    pub fn len(&self) -> usize {
        match self {
            Self::All(n) => *n,
            Self::Some(v) => v.len(),
        }
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `i`th.
    pub fn get(&self, i: usize) -> usize {
        match self {
            Self::All(_) => i,
            Self::Some(v) => v[i] as usize,
        }
    }

    /// Them, in order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }
}

/// Writes the rows of `order` as CSV under `cols`, with the export-only
/// columns (`export`: the column each follows, its header) after the
/// columns they follow; a few thousand rows at a time.
pub fn csv_to(
    rows: &RowsOf<'_>,
    order: &Order,
    cols: &[&str],
    export: &[(usize, String)],
    out: &mut dyn io::Write,
) -> io::Result<()> {
    let field = |s: &str| {
        if s.contains([',', '"', '\n']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_owned()
        }
    };
    // The export-only columns after column `j` (their index among them,
    // their header).
    let after = |j: usize| {
        (export.iter().enumerate())
            .filter(move |(_, (a, _))| *a == j)
            .map(|(e, (_, head))| (e, head))
    };
    let mut heads = Vec::new();
    for (j, c) in cols.iter().enumerate() {
        heads.push(field(c));
        heads.extend(after(j).map(|(_, h)| field(h)));
    }
    let head = heads.join(",") + "\n";
    out.write_all(head.as_bytes())?;
    let text = |part: &Range<usize>| {
        let mut text = String::new();
        for i in part.clone() {
            let row = rows.row(order.get(i));
            let mut cells = Vec::new();
            for j in 0..cols.len().max(row.cells.len()) {
                if let Some(c) = row.cells.get(j) {
                    cells.push(field(&c.text));
                }
                cells.extend(
                    after(j).map(|(e, _)| field(row.export.get(e).map_or("", String::as_str))),
                );
            }
            text.push_str(&cells.join(","));
            text.push('\n');
        }
        text
    };
    // (As many parts at once as there are threads: the text of no more.)
    for some in parts(order.len()).chunks(ohl_core::parallel::count()) {
        for t in ohl_core::parallel::each_part(some, text) {
            out.write_all(t.as_bytes())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values order as [`f64::total_cmp`], every one below the texts.
    #[test]
    fn keys_order_as_the_values_do() {
        let v = [
            f64::NEG_INFINITY,
            -2.5,
            -0.0,
            0.0,
            1e-300,
            3.0,
            f64::INFINITY,
            f64::NAN,
            -f64::NAN,
        ];
        for a in v {
            assert!(of_value(a) < TEXT);
            for b in v {
                assert_eq!(of_value(a).cmp(&of_value(b)), a.total_cmp(&b), "{a} {b}");
            }
        }
    }

    /// Rows made one at a time from held ones.
    pub struct OneByOne(pub Vec<Row>);

    impl ReadRows for OneByOne {
        fn count(&self) -> usize {
            self.0.len()
        }

        fn row(&self, k: usize) -> Row {
            self.0[k].clone()
        }

        fn cell(&self, k: usize, column: usize) -> Option<Cell> {
            self.0[k].cells.get(column).cloned()
        }

        fn violation(&self, k: usize) -> bool {
            self.0[k].violation
        }
    }

    /// More rows than one part, with values, words, "-" and rows without a
    /// last cell: kept, sorted and written as when each row was compared
    /// with each other, held or made one at a time.
    #[test]
    fn rows_are_kept_and_sorted_as_when_compared_one_by_one() {
        let n = 2 * PART + 77;
        let rows: Vec<Row> = (0..n)
            .map(|k| {
                let r = (k * 7919) % 1009;
                let value = match r % 5 {
                    0 => Cell::text("-"),
                    _ => Cell::num(Some(500.0 - r as f64), 2),
                };
                let cells = vec![
                    Cell::num(Some(k as f64), 0),
                    value,
                    Cell::text(format!("Span \"{}\", b", r % 13)),
                ];
                Row::new(cells, r % 3 == 0)
            })
            .collect();
        // As it was done: a key against a key.
        let before = |only: bool, q: &str, sort: Option<(usize, bool)>| -> Vec<usize> {
            let mut idx: Vec<usize> = (0..n)
                .filter(|&k| !only || rows[k].violation)
                .filter(|&k| {
                    let mut cells = rows[k].cells.iter();
                    q.is_empty() || cells.any(|c| c.text.to_lowercase().contains(q))
                })
                .collect();
            if let Some((c, asc)) = sort {
                idx.sort_by(|&a, &b| {
                    let o = match (&rows[a].cells[c].key, &rows[b].cells[c].key) {
                        (Key::Num(x), Key::Num(y)) => x.total_cmp(y),
                        (Key::Text(x), Key::Text(y)) => x.cmp(y),
                        (Key::Num(_), Key::Text(_)) => std::cmp::Ordering::Less,
                        (Key::Text(_), Key::Num(_)) => std::cmp::Ordering::Greater,
                    };
                    if asc { o } else { o.reverse() }
                });
            }
            idx
        };
        let made = OneByOne(rows.clone());
        for of in [RowsOf::Held(Cow::Borrowed(&rows[..])), RowsOf::Read(&made)] {
            assert_eq!(of.violations(), before(true, "", None).len());
            for only in [false, true] {
                for q in ["", "-", "span \"1", "nothing"] {
                    let kept = of.kept(only, q);
                    for sort in [None, Some((1, true)), Some((1, false)), Some((2, true))] {
                        let shown = match sort {
                            Some((c, asc)) => of.sorted(kept.clone(), c, asc),
                            None => kept.clone(),
                        };
                        let want = before(only, q, sort);
                        assert_eq!(
                            shown.iter().collect::<Vec<_>>(),
                            want,
                            "{only} {q} {sort:?}"
                        );
                    }
                }
            }
            let mut text = Vec::new();
            let order = of.sorted(of.kept(true, "\"12"), 1, false);
            csv_to(&of, &order, &["No", "Value", "Span, words"], &[], &mut text).unwrap();
            let mut want = String::from("No,Value,\"Span, words\"\n");
            for k in before(true, "\"12", Some((1, false))) {
                let c = &rows[k].cells;
                let span = c[2].text.replace('"', "\"\"");
                want.push_str(&format!("{},{},\"{span}\"\n", c[0].text, c[1].text));
            }
            assert!(want.lines().count() > 100);
            assert_eq!(String::from_utf8(text).unwrap(), want);
        }
        assert!(RowsOf::Read(&made).kept(false, "") == Order::All(n));
    }
}
