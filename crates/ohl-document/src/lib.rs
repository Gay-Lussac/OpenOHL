// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The printable document every report of OpenOHL is printed from
//! (roadmap O34): a title, the day it was made, the pre-alpha warning, and
//! blocks — headings, paragraphs, lists (what is NOT ON THE SAFE SIDE
//! marked), tables (rows above a limit flagged) and preformatted text —
//! drawings (SVG written into the page), page breaks (a sheet per
//! structure) —
//! written as **one HTML page with no external resources** (styles inline,
//! no scripts, no image files, no fonts), printed or saved as PDF by any web
//! browser (headings kept with what follows, table headers repeated on
//! every printed page).
//!
//! Why not the drawings' PDF (`ohl_drawing::pdf`): it writes the
//! standard Helvetica of PDF readers without embedding a font, so every
//! character outside Windows-1252 (√, Σ, ≥, μ, →, subscripts) is printed
//! `?`, and it places text on sheets: it has no flowing text, no line
//! breaking and no tables over pages, which a report of thousands of rows
//! needs. A browser's print to PDF has all three.

use std::fmt::Write as _;

/// The warning on every report.
pub const WARNING: &str = "Pre-alpha software: results must be verified by a qualified engineer.";

/// The style of every page (inline: no external resources).
pub const STYLE: &str = "body{font-family:-apple-system,'Segoe UI',Helvetica,Arial,sans-serif;\
font-size:10pt;color:#111;background:#fff;margin:16px auto;max-width:1000px;padding:0 16px}\
h1{font-size:16pt;margin:0 0 4px}h2{font-size:12pt;margin:18px 0 6px;border-bottom:1px solid #999}\
h3{font-size:10.5pt;margin:12px 0 4px}\
table{border-collapse:collapse;margin:4px 0 8px}\
th,td{border:1px solid #bbb;padding:2px 6px;text-align:left;vertical-align:top}\
th{background:#eee}td.n{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}\
.warn{border:2px solid #b00;background:#fee;color:#600;padding:6px 10px;font-weight:bold;margin:8px 0}\
.notsafe{color:#808}.note{color:#555}ul{margin:4px 0 8px 18px;padding:0}\
@media print{body{margin:0;max-width:none}h2{break-after:avoid}tr{break-inside:avoid}\
section{break-before:page}}";

/// What a [`Document`] adds to [`STYLE`]: flagged rows, preformatted
/// text, a table's header repeated on every printed page.
const DOCUMENT_STYLE: &str = "tr.flag td{background:#fdd;font-weight:bold}\
pre{font-size:8.5pt;background:#f6f6f6;border:1px solid #ddd;padding:6px;white-space:pre-wrap}\
caption{text-align:left;font-weight:bold;padding:2px 0}\
figure{margin:4px 0 10px;break-inside:avoid}figure svg{max-width:100%;height:auto;display:block}\
figcaption{font-size:8.5pt;color:#555}\
hr.page{border:0;border-top:1px dashed #999;margin:18px 0}\
@media print{thead{display:table-header-group}h3{break-after:avoid}\
hr.page{break-after:page;border:0;margin:0}}";

/// HTML-escaped `s`.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

/// The page's head and title: `what` (the kind of report) and `title`
/// (what it is of, e.g. the line), the day `date`, the program's version
/// and [`WARNING`].
pub fn head(h: &mut String, title: &str, what: &str, date: &str) {
    head_with(h, title, what, date, "");
}

/// [`head`] with `extra` style after [`STYLE`].
fn head_with(h: &mut String, title: &str, what: &str, date: &str, extra: &str) {
    let _ = write!(
        h,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{what} — {}</title><style>{STYLE}{extra}</style></head><body>\n",
        esc(title)
    );
    let _ = writeln!(h, "<h1>{what} — {}</h1>", esc(title));
    let _ = writeln!(
        h,
        "<p class=\"note\">{} · OpenOHL {}</p>",
        esc(date),
        ohl_core::VERSION
    );
    let _ = writeln!(h, "<p class=\"warn\">{}</p>", esc(WARNING));
}

/// A list of `items`, those starting with NOT ON THE SAFE SIDE or NOT
/// CHECKED marked.
pub fn list(h: &mut String, items: &[String]) {
    h.push_str("<ul>\n");
    for i in items {
        if i.starts_with("NOT ON THE SAFE SIDE") || i.starts_with("NOT CHECKED") {
            let _ = writeln!(h, "<li class=\"notsafe\">{}</li>", esc(i));
        } else {
            let _ = writeln!(h, "<li>{}</li>", esc(i));
        }
    }
    h.push_str("</ul>\n");
}

/// A column of a [`Table`].
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Its heading, with its unit (`Low z (m)`).
    pub name: String,
    /// Numbers (right-aligned).
    pub numeric: bool,
}

impl Column {
    /// A text column.
    pub fn text(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            numeric: false,
        }
    }

    /// A column of numbers.
    pub fn num(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            numeric: true,
        }
    }
}

/// A table: its columns and rows (each a cell per column, as written).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    /// Its caption (none: under the heading before it).
    pub caption: String,
    /// The columns.
    pub columns: Vec<Column>,
    /// The rows: cells, and whether the row is flagged (above a limit).
    pub rows: Vec<(Vec<String>, bool)>,
}

impl Table {
    /// An empty table of `columns`.
    pub fn new(columns: Vec<Column>) -> Self {
        Self {
            caption: String::new(),
            columns,
            rows: Vec::new(),
        }
    }

    /// Adds a row.
    pub fn row(&mut self, cells: Vec<String>) {
        self.rows.push((cells, false));
    }

    /// Adds a row, flagged when `flag`.
    pub fn row_flagged(&mut self, cells: Vec<String>, flag: bool) {
        self.rows.push((cells, flag));
    }

    /// The table as CSV (a header row of the column names, a column
    /// `flagged` when a row is).
    pub fn csv(&self) -> String {
        let flags = self.rows.iter().any(|r| r.1);
        let mut out = self
            .columns
            .iter()
            .map(|c| ohl_core::text::csv_field(&c.name))
            .collect::<Vec<_>>()
            .join(",");
        if flags {
            out.push_str(",flagged");
        }
        out.push('\n');
        for (cells, flag) in &self.rows {
            out.push_str(
                &cells
                    .iter()
                    .map(|c| ohl_core::text::csv_field(c))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            if flags {
                out.push_str(if *flag { ",yes" } else { "," });
            }
            out.push('\n');
        }
        out
    }
}

/// A block of a [`Document`].
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// A heading: level 2 (a part) or 3 (within a part).
    Heading(u8, String),
    /// A paragraph.
    Para(String),
    /// A note, in grey.
    Note(String),
    /// A list; items starting with NOT ON THE SAFE SIDE marked.
    List(Vec<String>),
    /// A table.
    Table(Table),
    /// Text as it is (a file's content).
    Pre(String),
    /// A drawing: SVG markup made by the program (written into the page
    /// as it is: never text from a file or a user), with its caption.
    Figure {
        /// The `<svg>…</svg>` element (no `xmlns` needed in HTML, no
        /// external reference).
        svg: String,
        /// Under it.
        caption: String,
    },
    /// A new printed page: what follows starts on it (a sheet per
    /// structure); on screen a dashed rule.
    PageBreak,
}

/// A printable document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    /// What it is of (the line's name).
    pub title: String,
    /// The kind of report (`Line summary`).
    pub what: String,
    /// The day it was made.
    pub date: String,
    /// Its blocks, in order.
    pub blocks: Vec<Block>,
}

impl Document {
    /// An empty document.
    pub fn new(what: &str, title: &str, date: &str) -> Self {
        Self {
            title: title.to_owned(),
            what: what.to_owned(),
            date: date.to_owned(),
            blocks: Vec::new(),
        }
    }

    /// Adds a part's heading.
    pub fn h2(&mut self, text: impl Into<String>) {
        self.blocks.push(Block::Heading(2, text.into()));
    }

    /// Adds a heading within a part.
    pub fn h3(&mut self, text: impl Into<String>) {
        self.blocks.push(Block::Heading(3, text.into()));
    }

    /// Adds a paragraph.
    pub fn para(&mut self, text: impl Into<String>) {
        self.blocks.push(Block::Para(text.into()));
    }

    /// Adds a grey note.
    pub fn note(&mut self, text: impl Into<String>) {
        self.blocks.push(Block::Note(text.into()));
    }

    /// Adds a list (none when `items` is empty).
    pub fn list(&mut self, items: Vec<String>) {
        if !items.is_empty() {
            self.blocks.push(Block::List(items));
        }
    }

    /// Adds a drawing: `svg` an `<svg>` element made by the program (see
    /// [`Block::Figure`]), `caption` under it.
    pub fn figure(&mut self, svg: String, caption: impl Into<String>) {
        self.blocks.push(Block::Figure {
            svg,
            caption: caption.into(),
        });
    }

    /// Starts a new printed page ([`Block::PageBreak`]).
    pub fn page_break(&mut self) {
        self.blocks.push(Block::PageBreak);
    }

    /// Adds a table.
    pub fn table(&mut self, table: Table) {
        self.blocks.push(Block::Table(table));
    }

    /// The tables, in order.
    pub fn tables(&self) -> impl Iterator<Item = &Table> {
        self.blocks.iter().filter_map(|b| match b {
            Block::Table(t) => Some(t),
            _ => None,
        })
    }

    /// The document as one printable HTML page.
    ///
    /// Expected cost: linear in its cells (about 1.5 s for 400 MB).
    pub fn html(&self) -> String {
        let mut h = String::new();
        head_with(&mut h, &self.title, &self.what, &self.date, DOCUMENT_STYLE);
        for b in &self.blocks {
            match b {
                Block::Heading(level, text) => {
                    let l = (*level).clamp(2, 4);
                    let _ = writeln!(h, "<h{l}>{}</h{l}>", esc(text));
                }
                Block::Para(text) => {
                    let _ = writeln!(h, "<p>{}</p>", esc(text));
                }
                Block::Note(text) => {
                    let _ = writeln!(h, "<p class=\"note\">{}</p>", esc(text));
                }
                Block::List(items) => list(&mut h, items),
                Block::Pre(text) => {
                    let _ = writeln!(h, "<pre>{}</pre>", esc(text));
                }
                Block::Table(t) => table_html(&mut h, t),
                Block::Figure { svg, caption } => {
                    h.push_str("<figure>");
                    h.push_str(svg);
                    if !caption.is_empty() {
                        let _ = write!(h, "<figcaption>{}</figcaption>", esc(caption));
                    }
                    h.push_str("</figure>\n");
                }
                Block::PageBreak => h.push_str("<hr class=\"page\">\n"),
            }
        }
        h.push_str("</body></html>\n");
        h
    }
}

/// A table into `h`.
fn table_html(h: &mut String, t: &Table) {
    h.push_str("<table>");
    if !t.caption.is_empty() {
        let _ = write!(h, "<caption>{}</caption>", esc(&t.caption));
    }
    h.push_str("<thead><tr>");
    for c in &t.columns {
        let _ = write!(h, "<th>{}</th>", esc(&c.name));
    }
    h.push_str("</tr></thead>\n<tbody>\n");
    for (cells, flag) in &t.rows {
        h.push_str(if *flag { "<tr class=\"flag\">" } else { "<tr>" });
        for (k, cell) in cells.iter().enumerate() {
            if t.columns.get(k).is_some_and(|c| c.numeric) {
                let _ = write!(h, "<td class=\"n\">{}</td>", esc(cell));
            } else {
                let _ = write!(h, "<td>{}</td>", esc(cell));
            }
        }
        h.push_str("</tr>\n");
    }
    h.push_str("</tbody></table>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_one_page_without_external_resources() {
        let mut d = Document::new("Line summary", "Example <line>", "2026-12-12");
        d.h2("Statistics");
        d.para("Two & three.");
        d.list(vec![
            "A definition.".into(),
            "NOT ON THE SAFE SIDE — something left out.".into(),
        ]);
        let mut t = Table::new(vec![Column::text("Structure"), Column::num("Height (m)")]);
        t.row(vec!["T1".into(), "30.00".into()]);
        t.row_flagged(vec!["T2".into(), "70.00".into()], true);
        d.table(t);
        d.blocks.push(Block::Pre("a = \"b\"".into()));
        d.figure(
            "<svg viewBox=\"0 0 10 10\"><circle cx=\"5\" cy=\"5\" r=\"2\"/></svg>".into(),
            "A <drawing>",
        );
        d.page_break();
        let h = d.html();
        assert!(h.contains("<hr class=\"page\">"));
        assert!(h.contains("hr.page{break-after:page"));
        assert!(h.starts_with("<!DOCTYPE html>"));
        assert!(h.contains("Line summary — Example &lt;line&gt;"));
        assert!(h.contains(WARNING));
        assert!(h.contains("<li class=\"notsafe\">NOT ON THE SAFE SIDE"));
        assert!(h.contains("<tr class=\"flag\"><td>T2</td><td class=\"n\">70.00</td>"));
        assert!(h.contains("Two &amp; three."));
        assert!(h.contains("<pre>a = &quot;b&quot;</pre>"));
        assert!(h.contains(
            "<figure><svg viewBox=\"0 0 10 10\"><circle cx=\"5\" cy=\"5\" r=\"2\"/></svg>\
             <figcaption>A &lt;drawing&gt;</figcaption></figure>"
        ));
        assert!(!h.contains("http"), "no external resources");
        assert!(!h.contains("<script"), "no scripts");
        assert_eq!(d.tables().count(), 1);
    }

    #[test]
    fn a_table_as_csv_says_its_flagged_rows() {
        let mut t = Table::new(vec![Column::text("Structure"), Column::num("Height (m)")]);
        t.row(vec!["T1".into(), "30.00".into()]);
        t.row_flagged(vec!["T,2".into(), "70.00".into()], true);
        assert_eq!(
            t.csv(),
            "Structure,Height (m),flagged\nT1,30.00,\n\"T,2\",70.00,yes\n"
        );
        let mut u = Table::new(vec![Column::text("A")]);
        u.row(vec!["x".into()]);
        assert_eq!(u.csv(), "A\nx\n");
    }
}
