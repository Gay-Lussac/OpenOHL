// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A table's rows copied for a spreadsheet, and rows pasted from one
//! (ROADMAP Part A, the tables' copy and paste, ordered 2026-11-14 after
//! the post insulators): text with a tab between cells and a line per
//! row, as spreadsheets copy and paste.
//!
//! **Copy** gives the column names, then the rows shown (filtered and
//! sorted as on the page, the changes not applied yet included).
//! **Paste** reads such text: a first line naming columns (capitals and
//! units ignored: `E`, `e`, `E (m)`) places each pasted column under its
//! own, else the pasted columns fill the table's from its first; an empty
//! pasted cell changes nothing. A pasted
//! row is the row whose leading cells it repeats (the id; a string's
//! structure and label), else a new row where the table adds rows. Only
//! the cells that can be typed are taken; the others, a row no table row
//! matches where rows cannot be added, and a row matching several are
//! counted and said. Nothing is applied: the cells become changes waiting
//! for **Apply** (one command, one undo), as if typed.

use super::Edit;

/// The text of `rows` (cells in the order of `columns`) for a spreadsheet:
/// the column names, then a line per row, a tab between cells (a tab or a
/// line break inside a cell becomes a space).
pub fn copy_text<'a>(columns: &[&str], rows: impl Iterator<Item = &'a [String]>) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let mut out = columns
        .iter()
        .map(|c| clean(c))
        .collect::<Vec<_>>()
        .join("\t");
    out.push('\n');
    for r in rows {
        out.push_str(&r.iter().map(|c| clean(c)).collect::<Vec<_>>().join("\t"));
        out.push('\n');
    }
    out
}

/// What a paste does to the table.
#[derive(Debug, Default, PartialEq)]
pub struct Pasted {
    /// Cells of existing rows: (row key, column, text).
    pub edits: Vec<(String, usize, String)>,
    /// New rows, their cells in the table's columns.
    pub added: Vec<Vec<String>>,
    /// The pasted columns read: the table's columns, in the pasted order.
    pub columns: Vec<usize>,
    /// Whether the first line named the columns.
    pub header: bool,
    /// Cells left out: of columns that cannot be typed (with their names).
    pub not_typed: Vec<String>,
    /// Pasted columns beyond the table's or not among its names.
    pub unknown: Vec<String>,
    /// Rows no table row matches where the table adds no rows (their first
    /// cells).
    pub unmatched: Vec<String>,
    /// Rows matching several table rows (their first cells).
    pub ambiguous: Vec<String>,
}

impl Pasted {
    /// The paste in words: what it changes, and every part left out.
    pub fn words(&self) -> String {
        let cells: usize = self.edits.len();
        let mut out = format!(
            "{cells} cell{} of existing rows and {} new row{} pasted, waiting for Apply \
             (one change, one undo){}",
            if cells == 1 { "" } else { "s" },
            self.added.len(),
            if self.added.len() == 1 { "" } else { "s" },
            if self.header {
                " — the columns by the names on the first line"
            } else {
                " — the columns in the table's order (no names on the first line)"
            }
        );
        let list = |v: &[String]| {
            let shown: Vec<&str> = v.iter().take(8).map(String::as_str).collect();
            let more = v.len().saturating_sub(8);
            if more > 0 {
                format!("{} and {more} more", shown.join(", "))
            } else {
                shown.join(", ")
            }
        };
        if !self.not_typed.is_empty() {
            out.push_str(&format!(
                "; left out, not typed in this table: {}",
                list(&self.not_typed)
            ));
        }
        if !self.unknown.is_empty() {
            out.push_str(&format!(
                "; left out, no such column: {}",
                list(&self.unknown)
            ));
        }
        if !self.unmatched.is_empty() {
            out.push_str(&format!(
                "; left out, no row of the table and this table adds none: {}",
                list(&self.unmatched)
            ));
        }
        if !self.ambiguous.is_empty() {
            out.push_str(&format!(
                "; left out, several rows match (paste more of the leading columns): {}",
                list(&self.ambiguous)
            ));
        }
        out
    }
}

/// A column's name for matching a pasted name: its words before a unit in
/// brackets, lower case, `°` and spaces trimmed.
fn plain(name: &str) -> String {
    name.split(['(', '['])
        .next()
        .unwrap_or_default()
        .replace('°', "")
        .trim()
        .to_lowercase()
}

/// Reads `text` pasted into a table of `columns` (name, how typed) and
/// `rows` (key, cells), new rows made by `new_row` where `adds_rows`.
pub fn paste(
    text: &str,
    columns: &[(&str, Edit)],
    rows: &[(&str, &[String])],
    adds_rows: bool,
    mut new_row: impl FnMut(&[Vec<String>]) -> Vec<String>,
) -> Result<Pasted, String> {
    let lines: Vec<Vec<String>> = text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split('\t').map(|c| c.trim().to_owned()).collect())
        .collect();
    let Some(first) = lines.first() else {
        return Err(
            "Nothing to paste: copy rows from a spreadsheet (cells separated by tabs)".into(),
        );
    };
    let names: Vec<String> = columns.iter().map(|c| plain(c.0)).collect();
    let named: Vec<Option<usize>> = first
        .iter()
        .map(|p| {
            let p = plain(p);
            names.iter().position(|n| !p.is_empty() && *n == p)
        })
        .collect();
    let mut out = Pasted::default();
    // The first line names columns when most of its cells are names.
    let hits = named.iter().filter(|n| n.is_some()).count();
    out.header = hits > 0 && hits * 2 >= first.len();
    let (mapping, body): (Vec<Option<usize>>, &[Vec<String>]) = if out.header {
        for (k, n) in named.iter().enumerate() {
            if n.is_none() && !first[k].is_empty() {
                out.unknown.push(first[k].clone());
            }
        }
        (named, &lines[1..])
    } else {
        let width = lines.iter().map(Vec::len).max().unwrap_or(0);
        if width > columns.len() {
            out.unknown.push(format!(
                "{} column(s) beyond the table's",
                width - columns.len()
            ));
        }
        (
            (0..width)
                .map(|k| (k < columns.len()).then_some(k))
                .collect(),
            &lines[..],
        )
    };
    out.columns = mapping.iter().flatten().copied().collect();
    let mut seen_not_typed = std::collections::BTreeSet::new();
    // The table's columns pasted, in the table's order: a row is matched
    // on them one after the other until one row is left.
    let mut leading: Vec<(usize, usize)> = mapping
        .iter()
        .enumerate()
        .filter_map(|(p, c)| c.map(|c| (c, p)))
        .collect();
    leading.sort_unstable();
    for line in body {
        let cell = |p: usize| line.get(p).map_or("", String::as_str);
        let mut candidates: Vec<usize> = (0..rows.len()).collect();
        for (k, &(c, p)) in leading.iter().enumerate() {
            if candidates.len() <= 1 {
                break;
            }
            let narrowed: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|&r| rows[r].1.get(c).is_some_and(|x| x == cell(p)))
                .collect();
            // None repeats the first leading cell: a new row; none
            // repeats a later one (a value being changed): the rows found
            // so far stay (several: said).
            if narrowed.is_empty() {
                if k == 0 {
                    candidates.clear();
                }
                break;
            }
            candidates = narrowed;
        }
        // One left: it must repeat the first leading cell (else a new row).
        if candidates.len() == 1
            && let Some(&(c, p)) = leading.first()
            && rows[candidates[0]].1.get(c).is_none_or(|x| x != cell(p))
        {
            candidates.clear();
        }
        let first_cell = leading
            .first()
            .map_or(String::new(), |&(_, p)| cell(p).to_owned());
        match candidates.len() {
            1 => {
                let (key, cells) = rows[candidates[0]];
                for &(c, p) in &leading {
                    // An empty pasted cell changes nothing (a value is
                    // cleared by typing).
                    let Some(text) = line.get(p).filter(|t| !t.is_empty()) else {
                        continue;
                    };
                    if cells.get(c) == Some(text) {
                        continue;
                    }
                    if columns[c].1 != Edit::Yes {
                        if seen_not_typed.insert(c) {
                            out.not_typed.push(columns[c].0.to_owned());
                        }
                        continue;
                    }
                    out.edits.push((key.to_owned(), c, text.clone()));
                }
            }
            0 if adds_rows => {
                let mut cells = new_row(&out.added);
                cells.resize(columns.len(), String::new());
                for &(c, p) in &leading {
                    // An empty pasted cell keeps the new row's default
                    // (its next free id…).
                    if let Some(text) = line.get(p)
                        && !text.is_empty()
                        && columns[c].1 != Edit::Derived
                    {
                        cells[c] = text.clone();
                    }
                }
                out.added.push(cells);
            }
            0 => out.unmatched.push(first_cell),
            _ => out.ambiguous.push(first_cell),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Edit::{Derived, New, Yes};

    const COLUMNS: [(&str, Edit); 5] = [
        ("id", Yes),
        ("type", Yes),
        ("E", Yes),
        ("strings", Derived),
        ("routes", New),
    ];

    fn table() -> Vec<(String, Vec<String>)> {
        vec![
            (
                "T1".into(),
                ["T1", "type-01", "100.000", "3", "A"]
                    .map(String::from)
                    .into(),
            ),
            (
                "T2".into(),
                ["T2", "type-02", "200.000", "6", "A"]
                    .map(String::from)
                    .into(),
            ),
        ]
    }

    fn run(text: &str, adds: bool) -> Pasted {
        let t = table();
        let rows: Vec<(&str, &[String])> = t.iter().map(|(k, c)| (k.as_str(), &c[..])).collect();
        paste(text, &COLUMNS, &rows, adds, |added| {
            vec![format!("T{}", 3 + added.len()), String::new(), "0".into()]
        })
        .unwrap()
    }

    /// Copied rows read back unchanged; a tab in a cell becomes a space.
    #[test]
    fn copied_rows_paste_back_to_no_change() {
        let t = table();
        let names: Vec<&str> = COLUMNS.iter().map(|c| c.0).collect();
        let text = copy_text(&names, t.iter().map(|(_, c)| &c[..]));
        assert!(text.starts_with("id\ttype\tE\tstrings\troutes\nT1\ttype-01\t"));
        let p = run(&text, true);
        assert!(p.header);
        assert_eq!(p.edits, vec![]);
        assert_eq!(p.added, Vec::<Vec<String>>::new());
        assert!(p.not_typed.is_empty() && p.unknown.is_empty());
        let odd = ["a\tb".to_owned(), "c\nd".to_owned()];
        assert_eq!(
            copy_text(&["x", "y"], [&odd[..]].into_iter()),
            "x\ty\na b\tc d\n"
        );
    }

    /// Named columns in another order: each under its own; a changed
    /// derived cell is said, not typed; a new id makes a new row (or is
    /// said where the table adds none).
    #[test]
    fn named_columns_existing_and_new_rows() {
        let p = run(
            "E (m)\tID\tstrings\nT2\t\t\n250.5\tT2\t7\n300\tT9\t1\n",
            true,
        );
        // The first line names columns (E (m), ID, strings): "T2" row is
        // one with an empty id (a new row).
        assert!(p.header);
        assert_eq!(p.columns, vec![2, 0, 3]);
        assert_eq!(p.edits, vec![("T2".to_owned(), 2, "250.5".to_owned())]);
        assert_eq!(p.not_typed, vec!["strings".to_owned()]);
        assert_eq!(p.added.len(), 2);
        assert_eq!(p.added[1][0], "T9");
        assert_eq!(p.added[1][2], "300");
        assert_eq!(p.added[1][3], "", "a derived cell is not put in a new row");
        let q = run("id\tE\nT9\t1\n", false);
        assert_eq!(q.unmatched, vec!["T9".to_owned()]);
        assert!(q.words().contains("this table adds none: T9"));
    }

    /// Without names the pasted columns fill the table's from the first;
    /// columns beyond it are said; an empty paste is refused.
    #[test]
    fn unnamed_columns_in_order() {
        let p = run("T1\ttype-02\t100.000\t3\tA\textra\n", true);
        assert!(!p.header);
        assert_eq!(p.edits, vec![("T1".to_owned(), 1, "type-02".to_owned())]);
        assert_eq!(p.unknown, vec!["1 column(s) beyond the table's".to_owned()]);
        let t = table();
        let rows: Vec<(&str, &[String])> = t.iter().map(|(k, c)| (k.as_str(), &c[..])).collect();
        assert!(paste(" \n", &COLUMNS, &rows, true, |_| Vec::new()).is_err());
    }

    /// Rows found on their leading cells together (a string: its
    /// structure and its label); several rows matching are said.
    #[test]
    fn rows_found_on_several_leading_cells() {
        let cols = [("structure", New), ("label", New), ("insulator", Yes)];
        let data = [
            ("T1\tL1", ["T1", "L1", "a"]),
            ("T1\tL2", ["T1", "L2", "a"]),
            ("T2\tL1", ["T2", "L1", "a"]),
        ]
        .map(|(k, c)| (k.to_owned(), c.map(String::from).to_vec()));
        let rows: Vec<(&str, &[String])> = data.iter().map(|(k, c)| (k.as_str(), &c[..])).collect();
        let p = paste(
            "structure\tlabel\tinsulator\nT1\tL2\tb\nT2\tL1\tc\n",
            &cols,
            &rows,
            false,
            |_| Vec::new(),
        )
        .unwrap();
        assert_eq!(
            p.edits,
            vec![
                ("T1\tL2".to_owned(), 2, "b".to_owned()),
                ("T2\tL1".to_owned(), 2, "c".to_owned())
            ]
        );
        let q = paste("structure\tinsulator\nT1\tb\n", &cols, &rows, false, |_| {
            Vec::new()
        })
        .unwrap();
        assert_eq!(q.ambiguous, vec!["T1".to_owned()]);
    }
}
