// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tables of millions of rows (2026-12-28): a row's text is made when the
//! row is asked for ([`LongTable`]), never of all of them at once, and
//! every table, held or long, is read a row at a time ([`Reading`]).
//!
//! A row of text takes some 450 bytes; what it is written from is held by
//! the report anyway, in a few.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::io;
use std::sync::Arc;

use crate::{Column, Flag, Table};

/// The rows of a [`LongTable`]: each written when it is asked for, the
/// same way every time.
pub trait Rows: Send + Sync {
    /// How many.
    fn count(&self) -> usize;

    /// How the row is flagged.
    fn flag(&self, row: usize) -> Flag;

    /// The row's cell of a column.
    fn cell(&self, row: usize, column: usize) -> String;

    /// The row's cells of `columns` ([`Rows::cell`] each: for rows where
    /// finding what a row is written from costs more than writing it).
    fn cells(&self, row: usize, columns: &[usize]) -> Vec<String> {
        columns.iter().map(|&c| self.cell(row, c)).collect()
    }

    /// Whether any row is flagged.
    fn any_flagged(&self) -> bool {
        (0..self.count()).any(|k| self.flag(k).is_set())
    }
}

/// A table whose rows are written when they are asked for.
#[derive(Clone)]
pub struct LongTable {
    /// Its columns, no rows.
    head: Table,
    /// Per column its place among those of the rows.
    places: Vec<usize>,
    rows: Arc<dyn Rows>,
}

impl LongTable {
    /// The table of `columns` whose cells are those of `rows`.
    pub fn new(columns: Vec<Column>, rows: Arc<dyn Rows>) -> Self {
        Self {
            places: (0..columns.len()).collect(),
            head: Table::new(columns),
            rows,
        }
    }
}

impl std::fmt::Debug for LongTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LongTable")
            .field("columns", &self.head.columns)
            .field("rows", &self.rows.count())
            .finish()
    }
}

/// A table of a report: held, or written a row at a time.
#[derive(Debug, Clone)]
pub enum Sheet {
    /// Every row held as text.
    Held(Table),
    /// Each row written when it is asked for.
    Long(LongTable),
}

impl From<Table> for Sheet {
    fn from(t: Table) -> Self {
        Self::Held(t)
    }
}

impl Sheet {
    /// How many rows it has.
    pub fn len(&self) -> usize {
        match self {
            Self::Held(t) => t.rows.len(),
            Self::Long(t) => t.rows.count(),
        }
    }

    /// Whether it has no row.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The table, where its rows are held.
    pub fn held(&self) -> Option<&Table> {
        match self {
            Self::Held(t) => Some(t),
            Self::Long(_) => None,
        }
    }

    /// Read a row at a time without the columns called as in `left_out`
    /// (the first stays).
    pub fn reading(&self, left_out: &BTreeSet<String>) -> Reading<'_> {
        match self {
            Self::Held(t) => t.reading(left_out),
            Self::Long(t) => Reading::new(&t.head, RowsOf::Long(t), left_out),
        }
    }

    /// The table without the columns called as in `left_out`, as
    /// [`Table::without`].
    pub fn without(&self, left_out: &BTreeSet<String>) -> Self {
        match self {
            Self::Held(t) => Self::Held(t.without(left_out)),
            Self::Long(t) => {
                let kept = t.head.kept(left_out).into_iter();
                Self::Long(LongTable {
                    places: kept.map(|k| t.places[k]).collect(),
                    head: t.head.without(left_out),
                    rows: Arc::clone(&t.rows),
                })
            }
        }
    }

    /// The table as CSV ([`Table::csv`]), written to `out` a row at a time.
    pub fn csv_to(&self, out: &mut dyn io::Write) -> io::Result<()> {
        self.reading(&BTreeSet::new()).csv_to(out)
    }
}

/// Where a [`Reading`]'s rows are.
#[derive(Clone, Copy)]
pub(crate) enum RowsOf<'a> {
    Held(&'a Table),
    Long(&'a LongTable),
}

/// A table read a row at a time, some of its columns left out: what
/// [`Table::without`] would hold, nothing copied.
#[derive(Clone)]
pub struct Reading<'a> {
    /// The columns shown, in order.
    pub columns: Vec<&'a Column>,
    /// Whether the column [`crate::FLAG_COLUMN`] comes before them: a row
    /// is flagged and no column says it.
    pub flag_column: bool,
    /// Per column shown its place in the rows.
    places: Vec<usize>,
    rows: RowsOf<'a>,
}

impl<'a> Reading<'a> {
    pub(crate) fn new(head: &'a Table, rows: RowsOf<'a>, left_out: &BTreeSet<String>) -> Self {
        let kept = head.kept(left_out);
        let mut out = Self {
            columns: kept.iter().map(|&k| &head.columns[k]).collect(),
            flag_column: false,
            places: match rows {
                RowsOf::Held(_) => kept,
                RowsOf::Long(t) => kept.into_iter().map(|k| t.places[k]).collect(),
            },
            rows,
        };
        out.flag_column = !head.says_without(left_out) && out.any_flagged();
        out
    }

    /// How many rows.
    pub fn len(&self) -> usize {
        match self.rows {
            RowsOf::Held(t) => t.rows.len(),
            RowsOf::Long(t) => t.rows.count(),
        }
    }

    /// Whether there is no row.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How row `row` is flagged.
    pub fn flag(&self, row: usize) -> Flag {
        match self.rows {
            RowsOf::Held(t) => t.rows[row].1,
            RowsOf::Long(t) => t.rows.flag(row),
        }
    }

    fn any_flagged(&self) -> bool {
        match self.rows {
            RowsOf::Held(t) => t.rows.iter().any(|r| r.1.is_set()),
            RowsOf::Long(t) => t.rows.any_flagged(),
        }
    }

    /// The cell of row `row` in the `column`th column shown (none: there is
    /// no such column).
    pub fn cell(&self, row: usize, column: usize) -> Option<Cow<'a, str>> {
        let place = *self.places.get(column)?;
        match self.rows {
            RowsOf::Held(t) => t.rows[row].0.get(place).map(|c| Cow::Borrowed(c.as_str())),
            RowsOf::Long(t) => Some(Cow::Owned(t.rows.cell(row, place))),
        }
    }

    /// The cells of row `row` in the columns shown, in order.
    pub fn cells(&self, row: usize) -> Vec<Cow<'a, str>> {
        match self.rows {
            RowsOf::Held(_) => (0..self.places.len())
                .filter_map(|c| self.cell(row, c))
                .collect(),
            RowsOf::Long(t) => {
                let cells = t.rows.cells(row, &self.places);
                cells.into_iter().map(Cow::Owned).collect()
            }
        }
    }

    /// The columns' names, then the rows, as CSV; the flags in words as a
    /// last column where a row is flagged ([`Table::csv`]).
    pub fn csv_to(&self, out: &mut dyn io::Write) -> io::Result<()> {
        let flags = self.any_flagged();
        let field = |text: &str| ohl_core::text::csv_field(text);
        let mut line = String::new();
        for (k, c) in self.columns.iter().enumerate() {
            if k > 0 {
                line.push(',');
            }
            line.push_str(&field(&c.name));
        }
        if flags {
            line.push_str(",flagged");
        }
        line.push('\n');
        out.write_all(line.as_bytes())?;
        for row in 0..self.len() {
            line.clear();
            for (k, c) in self.cells(row).iter().enumerate() {
                if k > 0 {
                    line.push(',');
                }
                line.push_str(&field(c));
            }
            if flags {
                line.push(',');
                line.push_str(&field(self.flag(row).words()));
            }
            line.push('\n');
            out.write_all(line.as_bytes())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows by number: some flagged, some with a comma.
    struct Numbered(usize);

    impl Rows for Numbered {
        fn count(&self) -> usize {
            self.0
        }

        fn flag(&self, row: usize) -> Flag {
            match row % 3 {
                0 => Flag::None,
                1 => Flag::Beyond,
                _ => Flag::Note("look"),
            }
        }

        fn cell(&self, row: usize, column: usize) -> String {
            match column {
                0 => row.to_string(),
                1 => format!("a \"{row}\", b"),
                _ => format!("{:.2}", row as f64 / 7.0),
            }
        }
    }

    fn columns() -> Vec<Column> {
        vec![
            Column::num("No"),
            Column::text("Name, words"),
            Column::num("Value"),
        ]
    }

    /// The same table with its rows held.
    fn held(of: &Numbered) -> Table {
        let mut t = Table::new(columns());
        for k in 0..of.count() {
            t.row_flagged((0..3).map(|c| of.cell(k, c)).collect(), of.flag(k));
        }
        t
    }

    /// A long table is the held one: its size, its columns, its cells, its
    /// flags and its CSV, whole and with columns left out, once and twice.
    #[test]
    fn a_long_table_reads_as_the_same_one_held() {
        let text = |s: &Sheet| {
            let mut out = Vec::new();
            s.csv_to(&mut out).unwrap();
            String::from_utf8(out).unwrap()
        };
        for n in [0, 1, 2, 50] {
            let long = Sheet::Long(LongTable::new(columns(), Arc::new(Numbered(n))));
            let table = held(&Numbered(n));
            let same = |long: &Sheet, table: &Table, left: &BTreeSet<String>| {
                let cut = table.without(left);
                let read = long.reading(left);
                assert_eq!((long.len(), read.len()), (n, n));
                assert_eq!(read.is_empty(), n == 0);
                assert_eq!(read.flag_column, cut.wants_flag_column());
                assert_eq!(read.columns, cut.columns.iter().collect::<Vec<_>>());
                for (k, (cells, flag)) in cut.rows.iter().enumerate() {
                    assert_eq!(read.flag(k), *flag);
                    for (c, cell) in cells.iter().enumerate() {
                        assert_eq!(read.cell(k, c).as_deref(), Some(cell.as_str()));
                    }
                    assert_eq!(read.cell(k, cells.len()), None);
                    assert_eq!(&read.cells(k), cells);
                }
                assert_eq!(text(&long.without(left)), cut.csv());
            };
            let names = |names: &[&str]| -> BTreeSet<String> {
                names.iter().map(|n| (*n).to_owned()).collect()
            };
            assert_eq!(text(&long), table.csv());
            for left in [&[][..], &["Value"], &["No"], &["Name, words", "Value"]] {
                same(&long, &table, &names(left));
                same(&Sheet::Held(table.clone()), &table, &names(left));
            }
            let first = names(&["Name, words"]);
            same(
                &long.without(&first),
                &table.without(&first),
                &names(&["Value"]),
            );
        }
        assert_eq!(
            text(&Sheet::Long(LongTable::new(
                columns(),
                Arc::new(Numbered(3))
            ))),
            "No,\"Name, words\",Value,flagged\n\
             0,\"a \"\"0\"\", b\",0.00,\n\
             1,\"a \"\"1\"\", b\",0.14,beyond limit\n\
             2,\"a \"\"2\"\", b\",0.29,look\n"
        );
    }
}
