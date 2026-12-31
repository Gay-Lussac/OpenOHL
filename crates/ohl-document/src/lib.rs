// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The printable document every report of OpenOHL is printed from
//! (roadmap O34): a title, the day it was made, the pre-alpha warning, and
//! blocks — headings, paragraphs, lists (what is NOT ON THE SAFE SIDE
//! marked), the headline with its [`Judgement`], tables (rows beyond a
//! limit or not checked flagged, [`Flag`]) and preformatted text —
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

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub mod limit;
mod long;
mod marks;
pub mod notes;
pub use long::{LongTable, Reading, Rows, Sheet};
pub use marks::{Typed, without_marks};

use notes::{Category, Weight};

/// The warning on every report.
pub const WARNING: &str = "Pre-alpha software: results must be verified by a qualified engineer.";

/// The style of every page (inline: no external resources). What warns
/// ([`is_warning`]) is red as in the applications (2026-12-27) and has a bar at
/// its side: printed in black and white, its words and the bar say it.
pub const STYLE: &str = "body{font-family:-apple-system,'Segoe UI',Helvetica,Arial,sans-serif;\
font-size:10pt;color:#111;background:#fff;margin:16px auto;max-width:1000px;padding:0 16px}\
h1{font-size:16pt;margin:0 0 4px}h2{font-size:12pt;margin:18px 0 6px;border-bottom:1px solid #999}\
h3{font-size:10.5pt;margin:12px 0 4px}\
table{border-collapse:collapse;margin:4px 0 8px}\
th,td{border:1px solid #bbb;padding:2px 6px;text-align:left;vertical-align:top}\
th{background:#eee}td.n{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}\
.warn{border:2px solid #b00;background:#fee;color:#600;padding:6px 10px;font-weight:bold;margin:8px 0}\
.note{color:#555}ul{margin:4px 0 8px 18px;padding:0}\
@media print{body{margin:0;max-width:none}h2{break-after:avoid}tr{break-inside:avoid}\
section{break-before:page}}\
.notsafe{color:#b00}li.notsafe,p.notsafe{border-left:3px solid #b00;padding-left:6px}";

/// What a [`Document`] adds to [`STYLE`]: flagged rows, preformatted
/// text, a table's header repeated on every printed page. A headline NOT ALL
/// CHECKED is as red as one beyond a limit and has a broken frame, that one an
/// unbroken one: told apart without colours too.
const DOCUMENT_STYLE: &str = "tr.flag td{background:#fdd;font-weight:bold}tr.open td{background:#fff4dc}\
.judged{border:2px solid #777;background:#f4f4f4;padding:6px 10px;margin:8px 0}\
.judged.open{border:2px dashed #b00;background:#fff;color:#b00}\
.judged.holds{border-color:#070;background:#eaf7ea}\
.judged.over{border-color:#b00;background:#fee}\
pre{font-size:8.5pt;background:#f6f6f6;border:1px solid #ddd;padding:6px;white-space:pre-wrap}\
caption{text-align:left;font-weight:bold;padding:2px 0}\
div.notes{border-left:3px solid #999;padding:2px 10px;margin:8px 0}div.notes h2{border:0;margin:4px 0}\
h1.part{break-before:page;margin-top:32px;border-top:3px solid #999;padding-top:8px}\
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
         <title>{what} — {}</title><style>{STYLE}{NOTED_STYLE}{extra}</style></head><body>\n",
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

/// What a note says of what is left out on the unsafe side.
pub const NOT_SAFE: &str = "NOT ON THE SAFE SIDE";

/// What a note says of what was not checked.
pub const NOT_CHECKED: &str = "NOT CHECKED";

/// What a note says of a result of which a part was not checked.
pub const NOT_ALL_CHECKED: &str = "NOT ALL CHECKED";

/// Whether `note` says that something was not checked, at its start or
/// after what it is about: with one, nothing passes plainly.
pub fn is_open(note: &str) -> bool {
    note.contains(NOT_CHECKED) || note.contains(NOT_ALL_CHECKED)
}

/// Whether `note` says what is not on the safe side or not checked: marked
/// in every report, red and first in every box of notes of the
/// applications. The one place these words are decided (2026-12-26).
pub fn is_warning(note: &str) -> bool {
    note.contains(NOT_SAFE) || is_open(note)
}

/// The style of [`noted`]'s headings, after a page's own style.
pub const NOTED_STYLE: &str = "\
p.group{font-weight:bold;margin:8px 0 2px}p.type{font-weight:bold;margin:4px 0 2px 14px}\
p.group,p.type{break-after:avoid}p.type+ul{margin-left:32px}";

/// A list of `items`, those that warn ([`is_warning`]) marked, and those
/// saying NOT COUNTED (a bill's, which no check counts). Where one of several
/// does, under the headings the windows have ([`noted`]; 2026-12-29).
pub fn list(h: &mut String, items: &[String]) {
    let of: Vec<(Category, &str)> = (items.iter())
        .map(|i| (printed_as(i), i.as_str()))
        .collect();
    match items.len() > 1 && of.iter().any(|(c, _)| c.is_red()) {
        true => noted(h, &of, "notsafe", esc),
        false => items_html(h, of, "notsafe", &esc),
    }
}

/// The category of an item of a printed list, as a window's box has it.
pub fn printed_as(item: &str) -> Category {
    let weight = match (is_warning(item), item.contains(NOT_COUNTED)) {
        (true, _) => Weight::Red,
        (_, true) => Weight::Warning,
        // (A definition may speak of limits: only what warns is judged.)
        _ => Weight::Plain,
    };
    notes::category(item, weight)
}

/// What an item of a bill says that no check counts.
const NOT_COUNTED: &str = "NOT COUNTED";

/// `items` under the headings of the windows with their numbers, the worst first,
/// and with more than [`notes::FEW`] red ones those not on the safe side by what
/// they are about: the same headings in the same order as there, but every text
/// whole, for on paper nothing can be opened. What warns has the class `red`;
/// `text` writes a text as HTML.
pub fn noted(h: &mut String, items: &[(Category, &str)], red: &str, text: impl Fn(&str) -> String) {
    let mut by: BTreeMap<Category, Vec<&str>> = Default::default();
    for (c, i) in items {
        by.entry(*c).or_default().push(i);
    }
    let many = items.iter().filter(|(c, _)| c.is_red()).count() > notes::FEW;
    let headings: BTreeMap<Category, &str> = by.keys().map(|c| (*c, c.heading())).collect();
    let mut left: Vec<(Category, Vec<&str>)> = by.into_iter().collect();
    while !left.is_empty() {
        let title = headings[&left[0].0];
        let (under, rest): (Vec<_>, Vec<_>) =
            left.into_iter().partition(|(c, _)| headings[c] == title);
        left = rest;
        let class = match under[0].0.is_red() {
            true => format!(" {red}"),
            false => String::new(),
        };
        let n: usize = under.iter().map(|(_, of)| of.len()).sum();
        let _ = writeln!(h, "<p class=\"group{class}\">{title} ({n})</p>");
        if many && matches!(under[0].0, Category::NotSafe(_)) {
            for (c, of) in under {
                let n = of.len();
                let _ = writeln!(h, "<p class=\"type{class}\">{} ({n})</p>", c.title());
                items_html(h, of.into_iter().map(|i| (c, i)), red, &text);
            }
        } else {
            let of = |(c, of): (Category, Vec<_>)| of.into_iter().map(move |i| (c, i));
            items_html(h, under.into_iter().flat_map(of), red, &text);
        }
    }
}

/// `items` as a list, those that warn, by their category or their words, with the
/// class `red`.
fn items_html<'a>(
    h: &mut String,
    items: impl IntoIterator<Item = (Category, &'a str)>,
    red: &str,
    text: &impl Fn(&str) -> String,
) {
    h.push_str("<ul>\n");
    for (c, i) in items {
        if c.is_red() || is_warning(i) || i.contains(NOT_COUNTED) {
            let _ = writeln!(h, "<li class=\"{red}\">{}</li>", text(i));
        } else {
            let _ = writeln!(h, "<li>{}</li>", text(i));
        }
    }
    h.push_str("</ul>\n");
}

/// How a report's headline may be read. Green is kept for the one case in
/// which every value was compared with its limit and holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Judgement {
    /// Values only: nothing was compared with a limit, and nothing had to
    /// be.
    #[default]
    ValuesOnly,
    /// Something is not checked, not solved or out of date; of what was
    /// compared, nothing is beyond its limit.
    NotAllChecked,
    /// Every value was compared with its limit and holds.
    Holds,
    /// Something is beyond its limit (whatever else is not checked).
    Over,
}

impl Judgement {
    /// The judgement of a report: `over` something is beyond its limit,
    /// `compared` its values are compared with limits, `said` its headline
    /// and what it says is not on the safe side or not checked — with NOT
    /// CHECKED or NOT ALL CHECKED in one of them it never holds.
    pub fn of<S: AsRef<str>>(
        over: bool,
        compared: bool,
        said: impl IntoIterator<Item = S>,
    ) -> Self {
        let open = || said.into_iter().any(|s| is_open(s.as_ref()));
        if over {
            Self::Over
        } else if open() {
            Self::NotAllChecked
        } else if compared {
            Self::Holds
        } else {
            Self::ValuesOnly
        }
    }

    /// In words, before the headline (a page printed without colours says
    /// it too).
    pub fn words(self) -> &'static str {
        match self {
            Self::ValuesOnly => "Values only, nothing judged",
            Self::NotAllChecked => "NOT ALL CHECKED",
            Self::Holds => "Every value compared is within its limit",
            Self::Over => "Beyond a limit",
        }
    }

    /// Its class in the page's style.
    fn class(self) -> &'static str {
        match self {
            Self::ValuesOnly => "judged",
            Self::NotAllChecked => "judged open",
            Self::Holds => "judged holds",
            Self::Over => "judged over",
        }
    }
}

/// How a row of a [`Table`] is flagged: by its colour and always in words
/// too (a page printed without colours, a CSV file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flag {
    /// Not flagged.
    #[default]
    None,
    /// Not checked, no verdict or out of date (amber).
    NotChecked,
    /// Worth a look, with its word: no limit is exceeded (amber).
    Note(&'static str),
    /// Beyond a limit (red).
    Beyond,
}

impl Flag {
    /// Beyond a limit when `beyond`, else not checked when `open`.
    pub fn of(beyond: bool, open: bool) -> Self {
        match (beyond, open) {
            (true, _) => Self::Beyond,
            (_, true) => Self::NotChecked,
            _ => Self::None,
        }
    }

    /// In words (empty: not flagged).
    pub fn words(self) -> &'static str {
        match self {
            Self::None => "",
            Self::NotChecked => "not checked",
            Self::Note(word) => word,
            Self::Beyond => "beyond limit",
        }
    }

    /// Whether the row is flagged at all.
    pub fn is_set(self) -> bool {
        self != Self::None
    }

    /// The graver of two (rows merged into one).
    pub fn worse(self, other: Self) -> Self {
        let grave = |f: Self| match f {
            Self::None => 0,
            Self::Note(_) => 1,
            Self::NotChecked => 2,
            Self::Beyond => 3,
        };
        if grave(other) > grave(self) {
            other
        } else {
            self
        }
    }
}

/// `true`: beyond a limit.
impl From<bool> for Flag {
    fn from(beyond: bool) -> Self {
        Self::of(beyond, false)
    }
}

/// Whether it is flagged at all.
impl PartialEq<bool> for Flag {
    fn eq(&self, flagged: &bool) -> bool {
        self.is_set() == *flagged
    }
}

/// The heading of the column that says a row's flag in words.
pub const FLAG_COLUMN: &str = "Flag";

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
    /// The rows: cells, and how the row is flagged.
    pub rows: Vec<(Vec<String>, Flag)>,
    /// A column of its own says each flagged row's flag in words
    /// (`Status`): the page and the window add none.
    pub says: bool,
}

impl Table {
    /// An empty table of `columns`.
    pub fn new(columns: Vec<Column>) -> Self {
        Self {
            caption: String::new(),
            columns,
            rows: Vec::new(),
            says: false,
        }
    }

    /// The same table, a column of its own saying each flagged row's flag
    /// in words ([`Self::says`]).
    pub fn saying(mut self) -> Self {
        self.says = true;
        self
    }

    /// Whether the page and the window put a column [`FLAG_COLUMN`] before
    /// the others: a row is flagged and no column says it.
    pub fn wants_flag_column(&self) -> bool {
        !self.says && self.rows.iter().any(|r| r.1.is_set())
    }

    /// The places of the columns that stay when those called as in
    /// `left_out` are left out: the first always does (what the row is of).
    pub fn kept(&self, left_out: &BTreeSet<String>) -> Vec<usize> {
        (0..self.columns.len())
            .filter(|&k| k == 0 || !left_out.contains(&self.columns[k].name))
            .collect()
    }

    /// Whether a column of its own still says why a row is flagged without
    /// those `left_out`: not when one of words is among them (which it was
    /// is not known: the Flag column then says it, perhaps twice).
    fn says_without(&self, left_out: &BTreeSet<String>) -> bool {
        let kept = self.kept(left_out);
        self.says && (0..self.columns.len()).all(|k| self.columns[k].numeric || kept.contains(&k))
    }

    /// The table without the columns called as in `left_out` (the first
    /// stays). A flagged row still says why.
    pub fn without(&self, left_out: &BTreeSet<String>) -> Table {
        let kept = self.kept(left_out);
        Table {
            caption: self.caption.clone(),
            columns: kept.iter().map(|&k| self.columns[k].clone()).collect(),
            rows: self
                .rows
                .iter()
                .map(|(cells, flag)| {
                    let cells = kept.iter().filter_map(|&k| cells.get(k).cloned());
                    (cells.collect(), *flag)
                })
                .collect(),
            says: self.says_without(left_out),
        }
    }

    /// Adds a row.
    pub fn row(&mut self, cells: Vec<String>) {
        self.rows.push((cells, Flag::None));
    }

    /// Adds a row flagged `flag` (`true`: beyond a limit).
    pub fn row_flagged(&mut self, cells: Vec<String>, flag: impl Into<Flag>) {
        self.rows.push((cells, flag.into()));
    }

    /// The table as CSV (a header row of the column names; when a row is
    /// flagged a last column `flagged` with the flag in words, empty for a
    /// row that is not).
    pub fn csv(&self) -> String {
        let mut out = Vec::new();
        // (Writing to memory does not fail, and only text is written.)
        let _ = self.csv_to(&mut out);
        String::from_utf8(out).unwrap_or_default()
    }

    /// [`Table::csv`] written to `out` a row at a time.
    pub fn csv_to(&self, out: &mut dyn std::io::Write) -> std::io::Result<()> {
        self.reading(&BTreeSet::new()).csv_to(out)
    }

    /// The table read a row at a time without the columns called as in
    /// `left_out`.
    pub fn reading(&self, left_out: &BTreeSet<String>) -> Reading<'_> {
        Reading::new(self, long::RowsOf::Held(self), left_out)
    }
}

/// A block of a [`Document`].
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// A heading: level 2 (a part) or 3 (within a part).
    Heading(u8, String),
    /// A paragraph.
    Para(String),
    /// The headline: what was found, in a box of its judgement's colour
    /// and frame with the judgement in words.
    Verdict(Judgement, String),
    /// A note, in grey: it explains; what warns is a paragraph or a list.
    Note(String),
    /// A list; items that warn marked, and under the windows' headings
    /// ([`list`]).
    List(Vec<String>),
    /// Notes whose categories are known from more than their words, under the
    /// windows' headings ([`noted`]).
    Noted(Vec<(Category, String)>),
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
    /// A report of a document of several ([`Document::several`]): its
    /// number and its name; on a new printed page.
    Part(usize, String),
    /// The contents of a document of several reports: each one's name, how
    /// it is judged and its headline, linked to its part.
    Contents(Vec<(String, Judgement, String)>),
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

    /// One document of `reports` (their order is kept): how all of them are
    /// judged together, the contents, then each report as it is, on a new
    /// printed page. One beyond a limit makes the whole so, one not all
    /// checked keeps it from holding.
    pub fn several(title: &str, date: &str, reports: Vec<Document>) -> Self {
        use Judgement::{Holds, NotAllChecked, Over, ValuesOnly};
        let count = |j: Judgement| reports.iter().filter(|d| d.judgement() == j).count();
        let overall = [Over, NotAllChecked, Holds]
            .into_iter()
            .find(|j| count(*j) > 0)
            .unwrap_or_default();
        let words: Vec<String> = [
            (Over, "beyond a limit"),
            (NotAllChecked, "not all checked"),
            (Holds, "with every value compared within its limit"),
            (ValuesOnly, "values only"),
        ]
        .into_iter()
        .filter(|(j, _)| count(*j) > 0)
        .map(|(j, w)| format!("{} {w}", count(j)))
        .collect();
        let mut out = Self::new("Reports", title, date);
        let n = reports.len();
        out.verdict(
            overall,
            format!(
                "{n} report{}: {}",
                if n == 1 { "" } else { "s" },
                words.join(", ")
            ),
        );
        let name = |d: &Document| {
            if d.title == title {
                d.what.clone()
            } else {
                format!("{} — {}", d.what, d.title)
            }
        };
        let headline = |d: &Document| {
            d.blocks
                .iter()
                .find_map(|b| match b {
                    Block::Verdict(_, text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default()
        };
        out.blocks.push(Block::Contents(
            reports
                .iter()
                .map(|d| (name(d), d.judgement(), headline(d)))
                .collect(),
        ));
        for (k, d) in reports.into_iter().enumerate() {
            out.blocks.push(Block::Part(k + 1, name(&d)));
            if d.date != date {
                out.note(format!("Made {}", d.date));
            }
            out.blocks.extend(d.blocks);
        }
        out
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

    /// Adds the headline `text`, judged `j`.
    pub fn verdict(&mut self, j: Judgement, text: impl Into<String>) {
        self.blocks.push(Block::Verdict(j, text.into()));
    }

    /// How the headline is judged (none: values only).
    pub fn judgement(&self) -> Judgement {
        self.blocks
            .iter()
            .find_map(|b| match b {
                Block::Verdict(j, _) => Some(*j),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Something else is not checked (the check is out of date): the
    /// headline no longer holds; one beyond a limit stays so.
    pub fn not_all_checked(&mut self) {
        for b in &mut self.blocks {
            if let Block::Verdict(j, _) = b
                && *j != Judgement::Over
            {
                *j = Judgement::NotAllChecked;
            }
        }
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

    /// Adds notes of known categories (none when `items` is empty).
    pub fn noted(&mut self, items: Vec<(Category, String)>) {
        if !items.is_empty() {
            self.blocks.push(Block::Noted(items));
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

    /// The names of the columns that can be left out, each once, in order
    /// (the first of a table is not one of them).
    pub fn columns(&self) -> Vec<&str> {
        let mut seen = BTreeSet::new();
        self.tables()
            .flat_map(|t| t.columns.iter().skip(1))
            .map(|c| c.name.as_str())
            .filter(|n| seen.insert(*n))
            .collect()
    }

    /// Leaves the columns called as in `left_out` out of every table, said
    /// under each table that had one.
    pub fn leave_out(&mut self, left_out: &BTreeSet<String>) {
        if left_out.is_empty() {
            return;
        }
        let mut out = Vec::with_capacity(self.blocks.len());
        for b in std::mem::take(&mut self.blocks) {
            let Block::Table(t) = b else {
                out.push(b);
                continue;
            };
            let kept = t.kept(left_out);
            let gone: Vec<&str> = (0..t.columns.len())
                .filter(|k| !kept.contains(k))
                .map(|k| t.columns[k].name.as_str())
                .collect();
            if gone.is_empty() {
                out.push(Block::Table(t));
            } else {
                out.push(Block::Table(t.without(left_out)));
                out.push(Block::Note(format!(
                    "Columns left out: {}",
                    gone.join(", ")
                )));
            }
        }
        self.blocks = out;
    }

    /// Takes the marks of Markdown out of its words ([`without_marks`]):
    /// called by what writes a page of the programs' notes. `typed`: what
    /// somebody typed, asked for only where there is a mark; texts as they
    /// are ([`Block::Pre`]), titles and the project's notes are left alone.
    pub fn take_marks_out(&mut self, typed: impl FnOnce() -> Typed) {
        let marked = |t: &String| t.contains(['`', '*']);
        if !self.words().any(|t| marked(t)) {
            return;
        }
        let typed = typed();
        for t in self.words().filter(|t| marked(t)) {
            if let std::borrow::Cow::Owned(plain) = without_marks(t, &typed) {
                *t = plain;
            }
        }
    }

    /// The words of its blocks that a program may have written.
    fn words(&mut self) -> impl Iterator<Item = &mut String> {
        self.blocks.iter_mut().flat_map(|b| -> Vec<&mut String> {
            match b {
                Block::Heading(_, t) | Block::Para(t) | Block::Verdict(_, t) | Block::Note(t) => {
                    vec![t]
                }
                Block::Figure { caption, .. } => vec![caption],
                Block::List(all) => all.iter_mut().collect(),
                Block::Noted(all) => all.iter_mut().map(|(_, t)| t).collect(),
                Block::Table(t) => std::iter::once(&mut t.caption)
                    .chain(t.columns.iter_mut().map(|c| &mut c.name))
                    .chain(t.rows.iter_mut().flat_map(|r| r.0.iter_mut()))
                    .collect(),
                Block::Pre(_) | Block::Part(..) | Block::Contents(_) | Block::PageBreak => {
                    Vec::new()
                }
            }
        })
    }

    /// The document as one printable HTML page.
    ///
    /// Expected cost: linear in its cells (about 1.5 s for 400 MB).
    pub fn html(&self) -> String {
        self.html_with_notes("")
    }

    /// The page with the project's `notes` (none: empty) on its first
    /// page: under the headline, before everything else where it has none.
    pub fn html_with_notes(&self, notes: &str) -> String {
        let mut h = String::new();
        head_with(&mut h, &self.title, &self.what, &self.date, DOCUMENT_STYLE);
        let under = self
            .blocks
            .iter()
            .position(|b| matches!(b, Block::Verdict(..)));
        if under.is_none() {
            notes_html(&mut h, notes);
        }
        for (k, b) in self.blocks.iter().enumerate() {
            match b {
                Block::Heading(level, text) => {
                    let l = (*level).clamp(2, 4);
                    let class = marked(text);
                    let _ = writeln!(h, "<h{l}{class}>{}</h{l}>", esc(text));
                }
                Block::Para(text) => {
                    let _ = writeln!(h, "<p{}>{}</p>", marked(text), esc(text));
                }
                Block::Verdict(j, text) => {
                    let _ = writeln!(
                        h,
                        "<p class=\"{}\"><strong>{}.</strong> {}</p>",
                        j.class(),
                        esc(j.words()),
                        esc(text)
                    );
                }
                Block::Note(text) => {
                    let _ = writeln!(h, "<p class=\"note\">{}</p>", esc(text));
                }
                Block::List(items) => list(&mut h, items),
                Block::Noted(items) => {
                    let of: Vec<(Category, &str)> =
                        items.iter().map(|(c, t)| (*c, t.as_str())).collect();
                    noted(&mut h, &of, "notsafe", esc);
                }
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
                Block::Part(n, name) => {
                    let _ = writeln!(
                        h,
                        "<h1 class=\"part\" id=\"part-{n}\">{n} {}</h1>",
                        esc(name)
                    );
                }
                Block::Contents(parts) => contents_html(&mut h, parts),
                Block::PageBreak => h.push_str("<hr class=\"page\">\n"),
            }
            if under == Some(k) {
                notes_html(&mut h, notes);
            }
        }
        h.push_str("</body></html>\n");
        h
    }
}

/// The contents of a document of several reports into `h`.
fn contents_html(h: &mut String, parts: &[(String, Judgement, String)]) {
    h.push_str(
        "<h2>Contents</h2>\n<table><thead><tr><th>No.</th><th>Report</th><th>Result</th>\
         <th>In one line</th></tr></thead>\n<tbody>\n",
    );
    for (k, (name, j, headline)) in parts.iter().enumerate() {
        let n = k + 1;
        let class = match j {
            Judgement::Over => " class=\"flag\"",
            Judgement::NotAllChecked => " class=\"open\"",
            _ => "",
        };
        let _ = write!(
            h,
            "<tr{class}><td class=\"n\">{n}</td><td><a href=\"#part-{n}\">{}</a></td>",
            esc(name)
        );
        cell_html(h, j.words());
        cell_html(h, headline);
        h.push_str("</tr>\n");
    }
    h.push_str("</tbody></table>\n");
}

/// The project's notes into `h` (nothing when empty): paragraphs parted by
/// empty lines, lines starting with `- ` as a list.
fn notes_html(h: &mut String, notes: &str) {
    if notes.trim().is_empty() {
        return;
    }
    h.push_str("<div class=\"notes\"><h2>Project notes</h2>\n");
    let (mut in_list, mut in_para) = (false, false);
    let close = |h: &mut String, list: &mut bool, para: &mut bool| {
        if std::mem::take(list) {
            h.push_str("</ul>\n");
        }
        if std::mem::take(para) {
            h.push_str("</p>\n");
        }
    };
    for line in notes.lines().map(str::trim) {
        if line.is_empty() {
            close(h, &mut in_list, &mut in_para);
        } else if let Some(item) = line.strip_prefix("- ") {
            if !in_list {
                close(h, &mut in_list, &mut in_para);
                h.push_str("<ul>\n");
                in_list = true;
            }
            let _ = writeln!(h, "<li>{}</li>", esc(item));
        } else {
            if in_para {
                h.push_str("<br>");
            } else {
                close(h, &mut in_list, &mut in_para);
                h.push_str("<p>");
                in_para = true;
            }
            h.push_str(&esc(line));
        }
    }
    close(h, &mut in_list, &mut in_para);
    h.push_str("</div>\n");
}

/// The class of an element with `text`: that of what warns, else none.
fn marked(text: &str) -> &'static str {
    if is_warning(text) {
        " class=\"notsafe\""
    } else {
        ""
    }
}

/// A cell of text into `h`, marked where it warns.
fn cell_html(h: &mut String, text: &str) {
    // (Most cells are shorter than the shortest words that warn.)
    let warns = text.len() >= NOT_CHECKED.len() && is_warning(text);
    h.push_str(if warns {
        "<td class=\"notsafe\">"
    } else {
        "<td>"
    });
    h.push_str(&esc(text));
    h.push_str("</td>");
}

/// A table into `h`.
fn table_html(h: &mut String, t: &Table) {
    h.push_str("<table>");
    if !t.caption.is_empty() {
        let _ = write!(h, "<caption>{}</caption>", esc(&t.caption));
    }
    h.push_str("<thead><tr>");
    let say = t.wants_flag_column();
    if say {
        let _ = write!(h, "<th>{FLAG_COLUMN}</th>");
    }
    for c in &t.columns {
        let _ = write!(h, "<th>{}</th>", esc(&c.name));
    }
    h.push_str("</tr></thead>\n<tbody>\n");
    for (cells, flag) in &t.rows {
        h.push_str(match flag {
            Flag::None => "<tr>",
            Flag::Beyond => "<tr class=\"flag\">",
            Flag::NotChecked | Flag::Note(_) => "<tr class=\"open\">",
        });
        if say {
            let _ = write!(h, "<td>{}</td>", esc(flag.words()));
        }
        for (k, cell) in cells.iter().enumerate() {
            if t.columns.get(k).is_some_and(|c| c.numeric) {
                let _ = write!(h, "<td class=\"n\">{}</td>", esc(cell));
            } else {
                cell_html(h, cell);
            }
        }
        h.push_str("</tr>\n");
    }
    h.push_str("</tbody></table>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words are found wherever they stand; NOT COUNTED is marked in a
    /// page's list only.
    #[test]
    fn the_words_that_warn() {
        for (note, warning, open) in [
            ("NOT ON THE SAFE SIDE: a part left out", true, false),
            ("S1: a part left out, NOT ON THE SAFE SIDE", true, false),
            ("S2: NOT CHECKED", true, true),
            ("NOT ALL CHECKED: 3 cases", true, true),
            ("NOT COUNTED: a bolt", false, false),
            ("Checked, on the safe side", false, false),
        ] {
            assert_eq!((is_warning(note), is_open(note)), (warning, open), "{note}");
        }
        let mut h = String::new();
        list(
            &mut h,
            &["NOT COUNTED: a bolt".into(), "A definition".into()],
        );
        assert_eq!(h.matches("notsafe").count(), 1);
    }

    /// A list with what warns has the windows' headings in their order, by
    /// what it is about when there are many, and every text whole.
    #[test]
    fn a_printed_list_has_the_headings_of_the_windows() {
        let page = |items: &[String]| {
            let mut h = String::new();
            list(&mut h, items);
            for i in items {
                assert_eq!(h.matches(&format!(">{}</li>", esc(i))).count(), 1, "{i}");
            }
            let of = |l: &str| {
                l.strip_suffix("</p>")
                    .and_then(|l| Some(l.split_once('>')?.1.to_owned()))
            };
            h.lines().filter_map(of).collect::<Vec<_>>()
        };
        let mut items = vec![
            "A definition".to_owned(),
            "NOT ON THE SAFE SIDE: the jumpers' pull is left out".to_owned(),
            "S2: NOT CHECKED: no ground".to_owned(),
        ];
        assert!(page(&items[..2][1..]).is_empty(), "one alone");
        assert!(page(&items[..1]).is_empty(), "nothing warns");
        let few = ["Not checked (1)", "Not on the safe side (1)", "Notes (1)"];
        assert_eq!(page(&items), few);
        items
            .extend((0..8).map(|k| format!("NOT ON THE SAFE SIDE: insulator string {k} left out")));
        let many = page(&items);
        assert_eq!(
            many,
            [
                "Not checked (1)",
                "Not on the safe side (9)",
                "Jumpers (1)",
                "Strings and posts (8)",
                "Notes (1)"
            ]
        );
        // Red under a red heading also where the words alone do not say it.
        let mut h = String::new();
        noted(
            &mut h,
            &[(Category::NotChecked, "no stiffness")],
            "warns",
            esc,
        );
        assert!(h.contains("<li class=\"warns\">no stiffness</li>"), "{h}");
        // The same headings as the box of a window.
        let told: Vec<(Weight, &String)> = (items.iter())
            .map(|i| match is_warning(i) {
                true => (Weight::Red, i),
                false => (Weight::Plain, i),
            })
            .collect();
        let window: Vec<String> = (notes::headings(&told).iter())
            .map(|h| format!("{} ({})", h.title, h.count()))
            .collect();
        let printed: Vec<&String> = many.iter().filter(|l| window.contains(l)).collect();
        assert_eq!(printed, window.iter().collect::<Vec<_>>());
    }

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
        assert!(h.contains(
            "<tr class=\"flag\"><td>beyond limit</td><td>T2</td><td class=\"n\">70.00</td>"
        ));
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

    /// Green only where every value was compared and holds: NOT CHECKED in
    /// the headline or in a note takes it away, a check found out of date
    /// afterwards too; beyond a limit stays so. The page says it in words.
    #[test]
    fn a_headline_holds_only_where_everything_was_compared() {
        use Judgement::*;
        for (over, compared, said, want) in [
            (false, false, "30 structures", ValuesOnly),
            (false, false, "no limit: NOT CHECKED", NotAllChecked),
            (false, true, "every span keeps it", Holds),
            (false, true, "NOT ALL CHECKED: 1 span", NotAllChecked),
            (true, true, "2 below; NOT ALL CHECKED", Over),
        ] {
            let j = Judgement::of(over, compared, [said]);
            assert_eq!(j, want, "{said}");
            let mut d = Document::new("x", "y", "z");
            assert_eq!(d.judgement(), ValuesOnly);
            d.verdict(j, said);
            assert_eq!(d.judgement(), want);
            let h = d.html();
            assert!(h.contains(&format!("<strong>{}.</strong> {said}</p>", want.words())));
            assert_eq!(h.contains("class=\"judged holds\""), want == Holds);
            d.not_all_checked();
            let after = if want == Over { Over } else { NotAllChecked };
            assert_eq!(d.judgement(), after);
        }
    }

    /// What warns is red wherever it stands on the page (2026-12-27: amber
    /// in the headline, purple in a list, plain elsewhere), and said without
    /// colours: by its words, a bar at its side, and a frame that is broken
    /// where not all is checked and unbroken where something is beyond.
    #[test]
    fn what_warns_is_red_on_the_page_and_said_without_colours() {
        let mut d = Document::new("x", "y", "z");
        d.verdict(Judgement::NotAllChecked, "1 span");
        d.para("NOT CHECKED: a");
        d.para("plain");
        d.h3("NOT ON THE SAFE SIDE here: 1");
        d.note("grey");
        d.list(vec!["NOT ALL CHECKED: c".into(), "d".into()]);
        let mut t = Table::new(vec![Column::text("What"), Column::num("m")]);
        t.row(vec!["NOT CHECKED".into(), "1".into()]);
        t.row(vec!["checked in full".into(), "2".into()]);
        d.table(t);
        let h = d.html();
        for want in [
            "<p class=\"judged open\"><strong>NOT ALL CHECKED.</strong> 1 span</p>",
            "<p class=\"notsafe\">NOT CHECKED: a</p>\n<p>plain</p>",
            "<h3 class=\"notsafe\">NOT ON THE SAFE SIDE here: 1</h3>\n<p class=\"note\">grey</p>",
            "<p class=\"group notsafe\">Not checked (1)</p>\n<ul>\n\
             <li class=\"notsafe\">NOT ALL CHECKED: c</li>\n</ul>\n\
             <p class=\"group\">Notes (1)</p>\n<ul>\n<li>d</li>\n</ul>",
            "<td class=\"notsafe\">NOT CHECKED</td><td class=\"n\">1</td>",
            "<td>checked in full</td>",
            ".notsafe{color:#b00}li.notsafe,p.notsafe{border-left:3px solid #b00",
            ".judged.open{border:2px dashed #b00;",
            ".judged{border:2px solid",
            ".judged.over{border-color:#b00;",
        ] {
            assert!(h.contains(want), "{want}\n{h}");
        }
        let d = Document::several("y", "z", vec![d]);
        assert!(
            d.html()
                .contains("<td class=\"notsafe\">NOT ALL CHECKED</td><td>1 span</td>")
        );
    }

    #[test]
    fn a_table_as_csv_says_its_flagged_rows() {
        let mut t = Table::new(vec![Column::text("Structure"), Column::num("Height (m)")]);
        t.row(vec!["T1".into(), "30.00".into()]);
        t.row_flagged(vec!["T,2".into(), "70.00".into()], true);
        assert_eq!(
            t.csv(),
            "Structure,Height (m),flagged\nT1,30.00,\n\"T,2\",70.00,beyond limit\n"
        );
        let mut u = Table::new(vec![Column::text("A")]);
        u.row(vec!["x".into()]);
        assert_eq!(u.csv(), "A\nx\n");
    }

    /// A row not checked is amber, one beyond a limit red, each with its
    /// word in the page and the CSV file; no column more where one of the
    /// table's own says it.
    #[test]
    fn a_row_not_checked_is_not_shown_as_one_beyond_a_limit() {
        let table = || {
            let mut t = Table::new(vec![Column::text("Span")]);
            for (span, flag) in [
                ("A", Flag::None),
                ("B", Flag::Beyond),
                ("C", Flag::NotChecked),
                ("D", Flag::Note("uplift")),
            ] {
                t.row_flagged(vec![span.into()], flag);
            }
            t
        };
        let html = |t: Table| {
            let mut d = Document::new("x", "y", "z");
            d.table(t);
            d.html()
        };
        let h = html(table());
        for row in [
            "<th>Flag</th><th>Span</th>",
            "<tr><td></td><td>A</td>",
            "<tr class=\"flag\"><td>beyond limit</td><td>B</td>",
            "<tr class=\"open\"><td>not checked</td><td>C</td>",
            "<tr class=\"open\"><td>uplift</td><td>D</td>",
        ] {
            assert!(h.contains(row), "{row}");
        }
        assert_eq!(
            table().csv(),
            "Span,flagged\nA,\nB,beyond limit\nC,not checked\nD,uplift\n"
        );
        let h = html(table().saying());
        assert!(!h.contains("<th>Flag</th>") && h.contains("<tr class=\"open\"><td>C</td>"));
        assert_eq!(Flag::NotChecked.worse(Flag::Beyond), Flag::Beyond);
        assert_eq!(Flag::NotChecked.worse(Flag::Note("x")), Flag::NotChecked);
        assert_eq!(Flag::from(true), Flag::Beyond);
        assert!(Flag::NotChecked == true && Flag::None == false);
    }

    /// The project's notes stand under the headline (at the start where
    /// there is none), as text only, once.
    #[test]
    fn the_projects_notes_stand_on_the_first_page() {
        let mut d = Document::new("x", "y", "z");
        d.para("first");
        let notes = "Client: A & B\nBasis <b>\n\n- one\n- two\nafter";
        let h = d.html_with_notes(notes);
        let want = "<p>Client: A &amp; B<br>Basis &lt;b&gt;</p>\n<ul>\n<li>one</li>\n\
                    <li>two</li>\n</ul>\n<p>after</p>\n</div>\n<p>first</p>";
        assert!(h.contains(want), "{h}");
        d.verdict(Judgement::Holds, "all well");
        d.h2("Part");
        d.verdict(Judgement::Over, "another");
        let h = d.html_with_notes(notes);
        assert_eq!(h.matches("<div class=\"notes\">").count(), 1);
        let at = |s: &str| h.find(s).unwrap();
        assert!(at("all well") < at("<div class=\"notes\">"));
        assert!(at("<div class=\"notes\">") < at("<h2>Part"));
        assert_eq!(d.html(), d.html_with_notes(" \n"));
        assert!(!d.html().contains("Project notes"));
    }

    /// Several reports are one page: judged together by the worst, the
    /// contents linked to each, the notes once, before the contents.
    #[test]
    fn several_reports_are_one_document_with_contents() {
        use Judgement::*;
        let report = |what: &str, j: Option<Judgement>, date: &str| {
            let mut d = Document::new(what, "Line", date);
            if let Some(j) = j {
                d.verdict(j, format!("said of {what}"));
            }
            d.h2("Rows");
            d
        };
        for (of, want) in [
            (vec![Some(Holds), Some(Over), Some(NotAllChecked)], Over),
            (vec![Some(Holds), Some(NotAllChecked), None], NotAllChecked),
            (vec![Some(Holds), None], Holds),
            (vec![None, Some(ValuesOnly)], ValuesOnly),
        ] {
            let all = of.iter().map(|j| report("x", *j, "d")).collect();
            assert_eq!(Document::several("Line", "d", all).judgement(), want);
        }
        let d = Document::several(
            "Line",
            "today",
            vec![
                report("A & B", Some(Over), "today"),
                report("C", None, "yesterday"),
            ],
        );
        let h = d.html_with_notes("the client");
        assert!(
            h.contains("2 reports: 1 beyond a limit, 1 values only"),
            "{h}"
        );
        assert!(h.contains("<a href=\"#part-1\">A &amp; B</a>"));
        assert!(h.contains("<h1 class=\"part\" id=\"part-1\">1 A &amp; B</h1>"));
        assert!(h.contains(
            "<h1 class=\"part\" id=\"part-2\">2 C</h1>\n<p class=\"note\">Made yesterday"
        ));
        assert_eq!(h.matches("Made ").count(), 1);
        assert_eq!(h.matches("the client").count(), 1);
        let at = |s: &str| h.find(s).unwrap();
        assert!(at("the client") < at("<h2>Contents"));
        assert!(at("<h2>Contents") < at("id=\"part-1\""));
        // One of them no longer holds: the whole neither.
        let mut d = Document::several("Line", "d", vec![report("x", Some(Holds), "d")]);
        d.not_all_checked();
        assert_eq!(d.judgement(), NotAllChecked);
    }

    /// Columns left out: said under the table; the first stays; a flagged
    /// row keeps its word when the column that said it is gone.
    #[test]
    fn columns_left_out_are_said_and_a_flag_keeps_its_word() {
        let mut t = Table::new(vec![
            Column::text("Structure"),
            Column::num("Height (m)"),
            Column::text("Above the limit"),
        ])
        .saying();
        t.row_flagged(vec!["T1".into(), "70.00".into(), "yes".into()], true);
        t.row(vec!["T2".into(), "30.00".into(), String::new()]);
        let mut d = Document::new("x", "y", "z");
        d.table(t.clone());
        d.table(Table::new(vec![Column::text("Other")]));
        assert_eq!(d.columns(), ["Height (m)", "Above the limit"]);
        let whole = d.clone();
        d.leave_out(&BTreeSet::new());
        assert_eq!(d, whole);
        let set = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|n| (*n).to_owned()).collect()
        };
        // Numbers only: the table's own column still says it.
        d.leave_out(&set(&["Height (m)", "Structure"]));
        let h = d.html();
        assert!(
            h.contains("<th>Structure</th><th>Above the limit</th>"),
            "{h}"
        );
        assert!(h.contains("Columns left out: Height (m)</p>"));
        assert_eq!(h.matches("Columns left out").count(), 1);
        assert!(!h.contains("70.00"));
        // The column that says it: the Flag column instead.
        let gone = set(&["Above the limit"]);
        let cut = t.without(&gone);
        assert_eq!(
            cut.csv(),
            "Structure,Height (m),flagged\nT1,70.00,beyond limit\nT2,30.00,\n"
        );
        assert!(cut.wants_flag_column() && t.reading(&gone).flag_column);
        let mut d = whole;
        d.leave_out(&gone);
        assert!(d.html().contains("<td>beyond limit</td><td>T1</td>"));
    }
}
