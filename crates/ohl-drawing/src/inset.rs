// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Tables placed on the sheets as insets (roadmap O26 item 2): a sheet
//! annotation of shape [`Shape::Table`] — two opposite corners on the
//! paper, its text the table's [`Source`] — whose rows are made by the
//! program drawing the sheets ([`SheetTable`], in [`crate::Options::tables`])
//! from the line as saved and the check reports kept with it, and drawn
//! here, beside the revision and stringing tables, as they are drawn
//! (layer [`Layer::Tables`], `OHL_TABLES`, the text in the template's
//! colour).
//!
//! - A table **of the sheet's structures** (the bill of materials, the
//!   heights) is drawn on every sheet of its route, each with the rows of
//!   the structures it holds (a structure on a match line on the sheet
//!   it starts, the route's last one on the last sheet) — rows that do not
//!   fit are cut, the count left out said in the table and in the
//!   sheet's warnings.
//! - A table **of the whole line** (a check report) is drawn on the sheet
//!   it was placed on; rows that do not fit continue in the same place on
//!   the next sheets ("continued on sheet n"), and on the route's last
//!   sheet are cut, the count left out said.
//! - **Never a stale table printed silently**: a report saved before the
//!   line changed says "OUT OF DATE" and what changed on the sheet, a
//!   source that cannot be read says why ("NOT AVAILABLE"); both are in
//!   the sheet's warnings too.
//!
//! The table is framed down to its last row, on a white ground (a filled
//! rectangle under it: the plan's grid, wires or photo under a table do
//! not show through; DXF R12 cannot fill and says so); the rectangle
//! placed is the room it may take. Columns get their widths from their widest text over
//! every row (the same on each continued sheet), scaled to the room; a
//! text still too wide is made smaller, then shortened with "…". A cell that
//! says something is not on the safe side or not checked is red with a bar
//! at its left, as on every printed page.

use std::collections::BTreeMap;

use ohl_document::{Flag, Table, is_warning};

use crate::annotation::{Shape, SheetAnnotation, SheetPlace, Source};
use crate::furniture::fit_line;
use crate::model::{Anchor, Color, Fill, Item, Layer, Path, Pen, Text};
use crate::template::SheetTemplate;

/// The colour of what a table says about itself (out of date, not
/// available, rows left out) and of a cell that says something is not on
/// the safe side or not checked ([`ohl_document::is_warning`], 2026-12-27).
pub const WARN_COLOR: Color = Color(0xcc, 0x00, 0x00);

/// The colour of a table's ground.
pub const GROUND: Color = Color(255, 255, 255);

/// The white ground under a table framed by `r` (left, top, width,
/// height), put under the items drawn from `start` on.
fn ground(items: &mut Vec<Item>, start: usize, r: [f64; 4]) {
    items.insert(start, Item::Fill(Fill::rect(Layer::Tables, r, GROUND)));
}

/// The bar left of what warns, from `at` (left, top) down `height`: said
/// without colours too. On paper only, so that a DXF has the texts and
/// rules it had, in another colour.
fn bar(items: &mut Vec<Item>, at: [f64; 2], height: f64) {
    let r = [at[0] + 0.2, at[1] + 0.3, 0.5, height - 0.6];
    items.push(Item::Fill(Fill::on_paper(Layer::Tables, r, WARN_COLOR)));
}

/// A row's height for text size `s`, mm.
pub(crate) fn row_height(s: f64) -> f64 {
    1.7 * s
}

/// A table to place on the sheets, made by the program that draws them.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetTable {
    /// Its title (its first row).
    pub title: String,
    /// Its columns and rows (a flagged row is written in bold).
    pub table: Table,
    /// Each row's structure: a table of the sheet's structures, each
    /// sheet showing the rows of those it holds; none: of the whole line.
    pub structures: Option<Vec<String>>,
    /// Rows of the sheet's structures alike but in these columns are
    /// merged: (a column of counts added up, a column of structures
    /// listed).
    pub merge: Option<(usize, usize)>,
    /// Out of date, in words (a report saved before the line changed):
    /// said on the sheet.
    pub out_of_date: Option<String>,
    /// How many of its notes say that something is not on the safe side, not
    /// checked or not counted: said under its title on a sheet, which has
    /// no room for the notes (the appendix has them, as the table's caption).
    pub notes: Option<String>,
}

/// The tables for the sheets by source key ([`Source::key`]): the table,
/// or why it could not be made (said on the sheet).
pub type Tables = BTreeMap<String, Result<SheetTable, String>>;

/// The keys of the sources the tables of `list` and a set's `appendix`
/// ([`crate::pages`]) take, each once.
pub fn sources_with(list: &[SheetAnnotation], appendix: &[String]) -> Vec<String> {
    let mut keys = sources(list);
    keys.extend(appendix.iter().map(|k| k.trim().to_owned()));
    keys.sort();
    keys.dedup();
    keys
}

/// The keys of the sources the tables of `list` take, each once.
pub fn sources(list: &[SheetAnnotation]) -> Vec<String> {
    let mut keys: Vec<String> = list
        .iter()
        .filter_map(SheetAnnotation::source)
        .map(|s| s.key())
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

/// What one sheet shows of a table: its rows, whether continued from an
/// earlier sheet, and its last line (rows following or left out).
struct Shown {
    /// The rows (cells, flagged).
    rows: Vec<(Vec<String>, Flag)>,
    /// Continued from an earlier sheet.
    continued: bool,
    /// The last line: "continued on sheet n", "… n rows left out".
    footer: Option<String>,
    /// Rows left out (cut).
    left_out: usize,
}

/// The rows of `t` the sheet holding `held` shows: those of its
/// structures, merged as `t` says.
pub(crate) fn sheet_rows(t: &SheetTable, held: &[&str]) -> Vec<(Vec<String>, Flag)> {
    let Some(of) = &t.structures else {
        return t.table.rows.clone();
    };
    let rows = t
        .table
        .rows
        .iter()
        .zip(of)
        .filter(|(_, s)| held.contains(&s.as_str()))
        .map(|(r, _)| r.clone());
    let Some((sum, list)) = t.merge else {
        return rows.collect();
    };
    let mut out: Vec<(Vec<String>, Flag)> = Vec::new();
    for (cells, flag) in rows {
        let key = |c: &[String]| -> Vec<String> {
            c.iter()
                .enumerate()
                .filter(|(k, _)| *k != sum && *k != list)
                .map(|(_, v)| v.clone())
                .collect()
        };
        match out.iter_mut().find(|(c, _)| key(c) == key(&cells)) {
            Some((c, f)) => {
                let n = |v: &str| v.trim().parse::<f64>().unwrap_or(0.0);
                let total = n(&c[sum]) + n(&cells[sum]);
                c[sum] = crate::template::format_number(total, "");
                if !cells[list].is_empty() {
                    c[list] = format!("{}, {}", c[list], cells[list]);
                }
                *f = f.worse(flag);
            }
            None => out.push((cells, flag)),
        }
    }
    out
}

/// What a sheet draws of a table placed on the paper.
pub(crate) struct Sheets<'a> {
    /// The sheet's number (1-based).
    pub number: usize,
    /// The route's last sheet's number.
    pub last: usize,
    /// The number of the sheet holding a distance along the route.
    pub holding: &'a dyn Fn(f64) -> Option<usize>,
    /// The structures the sheet holds (ids).
    pub held: Vec<&'a str>,
}

/// The lines of `text` broken to `width` mm at size `s` (bold).
pub(crate) fn wrapped(text: &str, s: f64, width: f64) -> Vec<String> {
    crate::furniture::wrap(text, s, true, width)
}

/// Draws the tables of `list` this sheet shows into `items` (each table
/// placed on the paper of the route of `place`; those continued from an
/// earlier sheet are added to its [`SheetPlace::continued`]); the
/// warnings.
pub(crate) fn draw(
    items: &mut Vec<Item>,
    t: &SheetTemplate,
    place: &mut SheetPlace,
    sheets: &Sheets,
    list: &[SheetAnnotation],
    tables: &Tables,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let pen = t.pen(Layer::Tables, Pen::new(Color::BLACK, 0.25));
    let color = Color::hex_or_black(&t.text.colour);
    for a in list
        .iter()
        .filter(|a| a.shape == Shape::Table && a.route() == place.route)
    {
        let Some(b) = a.table_box() else {
            continue;
        };
        let s = a.text_size();
        let rh = row_height(s);
        let width = b[2] - b[0];
        let source = a.source();
        let per_sheet = source.as_ref().is_some_and(Source::per_sheet);
        let along = a.points[0].along();
        let first = (sheets.holding)(along);
        // Whether drawn here at all, and as which part of it.
        let k0 = if per_sheet {
            sheets.number
        } else {
            match first {
                Some(k) if k <= sheets.number => k,
                _ => continue,
            }
        };
        let name = source
            .as_ref()
            .map_or_else(|| format!("Table \"{}\"", a.text), Source::name);
        let found = source
            .as_ref()
            .map(|s| tables.get(&s.key()))
            .unwrap_or_default();
        // Said where it is placed (a table of the sheet's structures: on
        // the route's first sheet).
        let say = sheets.number == if per_sheet { 1 } else { k0 };
        let table = match (source.as_ref(), found) {
            (None, _) => Err(format!(
                "unknown source \"{}\" (bom, heights or report:<name>)",
                a.text
            )),
            (Some(_), None) => Err("not made when the sheets were drawn".to_owned()),
            (Some(_), Some(Err(e))) => Err(e.clone()),
            (Some(_), Some(Ok(t))) => Ok(t),
        };
        let table = match table {
            Ok(t) => t,
            Err(why) => {
                if sheets.number != k0 {
                    continue;
                }
                let lines = wrapped(&format!("NOT AVAILABLE: {why}"), s, width - 4.0);
                let start = items.len();
                let mut y = b[1];
                text(
                    items,
                    [b[0] + 1.0, y + rh / 2.0 + 0.36 * s],
                    s,
                    &name,
                    true,
                    color,
                    width,
                );
                y += rh;
                for l in &lines {
                    text(
                        items,
                        [b[0] + 1.0, y + rh / 2.0 + 0.36 * s],
                        s,
                        l,
                        true,
                        WARN_COLOR,
                        width,
                    );
                    y += rh;
                }
                items.push(frame([b[0], b[1], width, y - b[1]], &pen));
                ground(items, start, [b[0], b[1], width, y - b[1]]);
                if say {
                    warnings.push(format!("table {} ({name}) not available: {why}", a.id));
                }
                continue;
            }
        };
        let all = sheet_rows(table, &sheets.held);
        let mut stale: Vec<String> = table
            .out_of_date
            .as_ref()
            .map(|w| wrapped(&format!("OUT OF DATE: {w}"), s, width - 4.0))
            .unwrap_or_default();
        // What its notes say of how safe or complete it is (2026-12-27).
        if let Some(notes) = &table.notes {
            stale.extend(wrapped(notes, s, width - 4.0));
        }
        let room = ((b[3] - b[1]) / rh - 2.0 - stale.len() as f64).floor();
        let cap = if room >= 1.0 { room as usize } else { 0 };
        let n = all.len();
        // Rows per sheet: all of them if they fit, else one line kept for
        // what follows.
        let per = if n <= cap { cap } else { cap.saturating_sub(1) };
        let start = (sheets.number - k0) * per;
        if sheets.number > k0 && (per == 0 || start >= n) {
            continue;
        }
        let end = (start + per).min(n);
        let mut shown = Shown {
            rows: all[start.min(n)..end].to_vec(),
            continued: sheets.number > k0,
            footer: None,
            left_out: 0,
        };
        if end < n {
            if !per_sheet && sheets.number < sheets.last && per > 0 {
                shown.footer = Some(format!("continued on sheet {}", sheets.number + 1));
            } else {
                shown.left_out = n - end;
                shown.footer = Some(format!(
                    "… {} more row{} left out: make the table taller",
                    n - end,
                    if n - end == 1 { "" } else { "s" }
                ));
            }
        }
        if shown.continued {
            place.continued.push(a.id.clone());
        }
        if say && let Some(w) = &table.out_of_date {
            warnings.push(format!("table {} ({name}) out of date: {w}", a.id));
        }
        if shown.left_out > 0 {
            warnings.push(format!(
                "table {} ({name}) on sheet {}: {} row{} left out (too many for its room)",
                a.id,
                sheets.number,
                shown.left_out,
                if shown.left_out == 1 { "" } else { "s" }
            ));
        }
        if cap == 0 {
            warnings.push(format!(
                "table {} ({name}): too low for a row at {s:.1} mm text",
                a.id
            ));
        }
        let title = if shown.continued {
            format!("{} (continued)", table.title)
        } else {
            table.title.clone()
        };
        draw_one(
            items,
            [b[0], b[1], width],
            s,
            &title,
            &stale,
            &table.table,
            &all,
            &shown,
            (&pen, color),
        );
    }
    warnings
}

/// A text of a table: at `at` (its baseline), cut to `width` mm.
#[allow(clippy::too_many_arguments)]
fn text(
    items: &mut Vec<Item>,
    at: [f64; 2],
    size: f64,
    t: &str,
    bold: bool,
    color: Color,
    width: f64,
) {
    let (s, t) = fit_line(t, size, bold, width - 3.0);
    items.push(Item::Text(Text {
        layer: Layer::Tables,
        at,
        text: t,
        size: s,
        anchor: Anchor::Start,
        bold,
        color,
    }));
}

/// A rectangle (left, top, width, height) of the tables' layer.
fn frame(r: [f64; 4], pen: &Pen) -> Item {
    Item::Path(Path {
        layer: Layer::Tables,
        points: vec![
            [r[0], r[1]],
            [r[0] + r[2], r[1]],
            [r[0] + r[2], r[1] + r[3]],
            [r[0], r[1] + r[3]],
        ],
        closed: true,
        pen: pen.clone(),
        title: None,
    })
}

/// A line of the tables' layer.
fn rule(a: [f64; 2], b: [f64; 2], pen: &Pen) -> Item {
    Item::Path(Path {
        layer: Layer::Tables,
        points: vec![a, b],
        closed: false,
        pen: pen.clone(),
        title: None,
    })
}

/// The columns' widths in `width` mm: each its widest text (heading or
/// any row of `rows`) at size `s`, scaled to fill the width.
fn widths(table: &Table, rows: &[(Vec<String>, Flag)], s: f64, width: f64) -> Vec<f64> {
    let natural: Vec<f64> = table
        .columns
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let cells = rows
                .iter()
                .filter_map(|(r, bold)| Some(crate::pdf::text_width(r.get(k)?, s, bold.is_set())))
                .fold(0.0, f64::max);
            crate::pdf::text_width(&c.name, s, true).max(cells) + 2.0
        })
        .collect();
    let total: f64 = natural.iter().sum();
    if total <= 0.0 {
        return natural;
    }
    natural.iter().map(|w| w * width / total).collect()
}

/// A part of a table on a page of a set ([`crate::pages`]: the drawing
/// list, the appendix), drawn as a table on a sheet: at `at` (left, top,
/// width), its title, what it says about itself (`stale`, in red), its
/// heading, `rows` (the columns as wide as over every row of `all`) and
/// its last line (`footer`); `continued` from a page before. Its height,
/// mm ([`part_height`]).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_part(
    items: &mut Vec<Item>,
    t: &SheetTemplate,
    at: [f64; 3],
    s: f64,
    (title, stale): (&str, &[String]),
    (table, all): (&Table, &[(Vec<String>, Flag)]),
    rows: &[(Vec<String>, Flag)],
    (continued, footer): (bool, Option<String>),
) -> f64 {
    let pen = t.pen(Layer::Tables, Pen::new(Color::BLACK, 0.25));
    let color = Color::hex_or_black(&t.text.colour);
    let shown = Shown {
        rows: rows.to_vec(),
        continued,
        footer,
        left_out: 0,
    };
    draw_one(
        items,
        at,
        s,
        title,
        stale,
        table,
        all,
        &shown,
        (&pen, color),
    );
    part_height(
        s,
        stale.len(),
        rows.len(),
        shown.footer.is_some(),
        continued,
    )
}

/// The height of a part of a table drawn by [`draw_part`], mm: its
/// title, `stale` lines, heading, `rows` rows and its last line (or "no
/// rows").
pub(crate) fn part_height(s: f64, stale: usize, rows: usize, footer: bool, continued: bool) -> f64 {
    let empty = rows == 0 && !footer && !continued;
    row_height(s) * (2 + stale + rows + usize::from(footer) + usize::from(empty)) as f64
}

/// Draws one table: its title, what it says about itself, its heading,
/// its rows and its last line, framed down to it.
#[allow(clippy::too_many_arguments)]
fn draw_one(
    items: &mut Vec<Item>,
    at: [f64; 3],
    s: f64,
    title: &str,
    stale: &[String],
    table: &Table,
    all: &[(Vec<String>, Flag)],
    shown: &Shown,
    (pen, color): (&Pen, Color),
) {
    let [x0, y0, width] = at;
    let rh = row_height(s);
    let base = |y: f64| y + rh / 2.0 + 0.36 * s;
    let start = items.len();
    let mut y = y0;
    text(items, [x0 + 1.0, base(y)], s, title, true, color, width);
    y += rh;
    if is_warning(&stale.join(" ")) {
        bar(items, [x0, y], rh * stale.len() as f64);
    }
    for l in stale {
        text(items, [x0 + 1.0, base(y)], s, l, true, WARN_COLOR, width);
        y += rh;
    }
    items.push(rule([x0, y], [x0 + width, y], pen));
    let head = y;
    let ws = widths(table, all, s, width);
    // The heading, then the rows.
    let mut x = x0;
    for (k, c) in table.columns.iter().enumerate() {
        let w = ws[k];
        cell(items, [x, base(y), w], s, &c.name, true, c.numeric, color);
        for (j, (r, flag)) in shown.rows.iter().enumerate() {
            let v = r.get(k).map_or("", String::as_str);
            let yy = y + rh * (j as f64 + 1.0);
            let warns = is_warning(v);
            if warns {
                bar(items, [x, yy], rh);
            }
            cell(
                items,
                [x, base(yy), w],
                s,
                v,
                flag.is_set(),
                c.numeric,
                if warns { WARN_COLOR } else { color },
            );
        }
        x += w;
    }
    y += rh;
    items.push(rule([x0, y], [x0 + width, y], pen));
    y += rh * shown.rows.len() as f64;
    if shown.rows.is_empty() && shown.footer.is_none() && !shown.continued {
        text(
            items,
            [x0 + 1.0, base(y)],
            s,
            "no rows",
            false,
            color,
            width,
        );
        y += rh;
    }
    let rows_end = y;
    if let Some(f) = &shown.footer {
        let c = if shown.left_out > 0 {
            WARN_COLOR
        } else {
            color
        };
        items.push(rule([x0, y], [x0 + width, y], pen));
        text(
            items,
            [x0 + 1.0, base(y)],
            s,
            f,
            shown.left_out > 0,
            c,
            width,
        );
        y += rh;
    }
    // Rules between the rows and the columns (the columns down to the
    // last row).
    for j in 1..shown.rows.len() {
        let yy = head + rh * (j as f64 + 1.0);
        items.push(rule([x0, yy], [x0 + width, yy], pen));
    }
    let mut x = x0;
    for w in ws.iter().take(ws.len().saturating_sub(1)) {
        x += w;
        items.push(rule([x, head], [x, rows_end], pen));
    }
    items.push(frame([x0, y0, width, y - y0], pen));
    ground(items, start, [x0, y0, width, y - y0]);
}

/// One cell: its text in `at` = (left, baseline, width), at the left or,
/// a number, at the right.
#[allow(clippy::too_many_arguments)]
fn cell(
    items: &mut Vec<Item>,
    at: [f64; 3],
    s: f64,
    t: &str,
    bold: bool,
    numeric: bool,
    color: Color,
) {
    let [x, y, w] = at;
    if w <= 1.0 || t.is_empty() {
        return;
    }
    let (size, t) = fit_line(t, s, bold, w - 2.0);
    let (x, anchor) = if numeric {
        (x + w - 1.0, Anchor::End)
    } else {
        (x + 1.0, Anchor::Start)
    };
    items.push(Item::Text(Text {
        layer: Layer::Tables,
        at: [x, y],
        text: t,
        size,
        anchor,
        bold,
        color,
    }));
}
