// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The pages of a set of sheets besides its plan and profile sheets
//! (roadmap O26 item 3): a **title page** with the set's **drawing list**,
//! **notes pages** and the **appendix** — each on the paper of the set's
//! first sheet, in the template's frame and title block.
//!
//! - **What comes from where**: the template's `[set_pages]` is the house
//!   style — the title page on or off by default, its big lines (fields
//!   filled), the standard notes, the text size
//!   ([`crate::template::SetPagesSpec`]); the project gives its own
//!   notes, the appendix's tables and may switch the title page
//!   ([`crate::template::SetPagesChoice`], kept with the sheet fields).
//! - **Numbers**: the plan and profile sheets keep theirs (1 …, numbered
//!   on over several station ranges); the title page is `0`, the drawing
//!   list continued and the notes `0.1`, `0.2` …, the appendix `A1`, `A2`
//!   … — written as `{sheet}` in the title block, `{sheets}` the count of
//!   plan and profile sheets.
//! - **The drawing list** lists every page of the set in order: its
//!   number, what it holds, the stations and end structures of a sheet,
//!   its paper; with several station ranges each sheet's range.
//! - **The appendix**: the tables chosen, in order, each from the line as
//!   saved and the reports kept with it (made by the program drawing the
//!   sheets, as the tables on the sheets: [`crate::Options::tables`]),
//!   whole — a table of the sheets' structures over every structure the
//!   set's sheets hold — continued over as many pages as it needs
//!   ("continued on sheet A2"). A report saved before the line changed
//!   says OUT OF DATE on every page it is on, a table not made says NOT
//!   AVAILABLE; both in the warnings too: never a stale table printed
//!   silently.

use ohl_document::{Flag, Table};

use crate::inset::{SheetTable, draw_part, part_height, row_height, sheet_rows, wrapped};
use crate::layout::{Sheet, set_page};
use crate::model::{Anchor, Color, Drawing, Item, Layer, Text};
use crate::{Options, Page, RouteDrawing};

/// What a page of a set is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    /// The title page with the drawing list.
    Title,
    /// The drawing list continued.
    List,
    /// Notes.
    Notes,
    /// The appendix.
    Appendix,
}

/// A page of a set besides its plan and profile sheets.
#[derive(Debug, Clone, PartialEq)]
pub struct SetPage {
    /// Its number in the set: `0` the title page, `0.1` … the drawing
    /// list continued and the notes, `A1` … the appendix.
    pub label: String,
    /// What it is.
    pub kind: PageKind,
    /// What it holds, in words (as the drawing list says).
    pub what: String,
    /// Its paper (the set's first sheet's).
    pub page: Page,
    /// The page.
    pub drawing: Drawing,
    /// Problems: a table out of date or not available.
    pub warnings: Vec<String>,
}

/// A set's pages before its sheets (the title page, the drawing list
/// continued, the notes) and after them (the appendix).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SetPages {
    /// Before the sheets, in order.
    pub front: Vec<SetPage>,
    /// After the sheets, in order.
    pub back: Vec<SetPage>,
}

/// Whether the set has a title page: the project's choice, else the
/// template's.
pub fn title_page(o: &Options) -> bool {
    o.fields
        .pages
        .title_page
        .unwrap_or(o.template.set_pages.title_page)
}

/// The notes' paragraphs: the template's, then the project's (parted by
/// an empty line), each trimmed, empty ones left out.
pub fn notes(o: &Options) -> Vec<String> {
    o.template
        .set_pages
        .notes
        .iter()
        .map(String::as_str)
        .chain(o.fields.pages.notes.split("\n\n"))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// Whether the options ask for pages besides the sheets.
pub fn wanted(o: &Options) -> bool {
    title_page(o) || !notes(o).is_empty() || !o.fields.pages.appendix.is_empty()
}

/// The gap between two tables or paragraphs, in rows.
const GAP_ROWS: f64 = 1.0;

/// A part of a table on a page.
struct Part<'a> {
    title: String,
    stale: Vec<String>,
    table: &'a Table,
    all: &'a [(Vec<String>, Flag)],
    rows: std::ops::Range<usize>,
    continued: bool,
    /// The next page's number, when the table goes on there.
    goes_on: bool,
}

/// A table as the appendix draws it: its title, what it says about
/// itself, the table and its rows.
struct Whole {
    title: String,
    stale: Vec<String>,
    table: Table,
    rows: Vec<(Vec<String>, Flag)>,
}

/// Lays `tables` out on pages of `room` (left, top, width, height) at
/// text size `s`, the first page's top `first_top` mm lower: each table
/// after the one before, a table that does not fit continued on the next
/// page.
fn paginate<'a>(tables: &'a [Whole], room: [f64; 4], first_top: f64, s: f64) -> Vec<Vec<Part<'a>>> {
    let rh = row_height(s);
    let bottom = room[1] + room[3];
    let mut pages: Vec<Vec<Part<'a>>> = vec![Vec::new()];
    let mut y = room[1] + first_top;
    for w in tables {
        let mut next = 0;
        let mut continued = false;
        loop {
            let left = w.rows.len() - next;
            let fits = |y: f64| {
                ((bottom - y) / rh - (3 + w.stale.len()) as f64)
                    .floor()
                    .max(0.0) as usize
            };
            // Too little room for its heading and two rows (or all):
            // the next page.
            let page_empty = pages.last().is_some_and(Vec::is_empty);
            if !page_empty && fits(y) < left.clamp(1, 2) {
                pages.push(Vec::new());
                y = room[1];
            }
            let n = fits(y).max(1).min(left);
            let goes_on = next + n < w.rows.len();
            let part = Part {
                title: if continued {
                    format!("{} (continued)", w.title)
                } else {
                    w.title.clone()
                },
                stale: w.stale.clone(),
                table: &w.table,
                all: &w.rows,
                rows: next..next + n,
                continued,
                goes_on,
            };
            y += part_height(s, w.stale.len(), n, goes_on, continued) + GAP_ROWS * rh;
            pages.last_mut().expect("a page").push(part);
            next += n;
            if !goes_on {
                break;
            }
            pages.push(Vec::new());
            y = room[1];
            continued = true;
        }
    }
    pages
}

/// Draws the parts of one page; `next` the next page's number.
fn draw_parts(
    items: &mut Vec<Item>,
    o: &Options,
    parts: &[Part<'_>],
    at: [f64; 3],
    s: f64,
    next: &str,
) {
    let mut y = at[1];
    for p in parts {
        let h = draw_part(
            items,
            &o.template,
            [at[0], y, at[2]],
            s,
            (&p.title, &p.stale),
            (p.table, p.all),
            &p.all[p.rows.clone()],
            (
                p.continued,
                p.goes_on.then(|| format!("continued on sheet {next}")),
            ),
        );
        y += h + GAP_ROWS * row_height(s);
    }
}

/// The appendix's tables of the set of route `d` whose sheets are
/// `sheets`, as `o` chooses them, and what is wrong with them.
fn appendix_tables(
    d: &RouteDrawing,
    o: &Options,
    sheets: &[Sheet],
    s: f64,
    width: f64,
) -> (Vec<Whole>, Vec<String>) {
    let mut warnings = Vec::new();
    let held: Vec<&str> = d
        .structures
        .iter()
        .filter(|m| {
            sheets
                .iter()
                .any(|sh| m.station >= sh.from - 1e-6 && m.station <= sh.to + 1e-6)
        })
        .map(|m| m.id.as_str())
        .collect();
    let mut out = Vec::new();
    for key in &o.fields.pages.appendix {
        let name = crate::annotation::Source::parse(key).map_or_else(|| key.clone(), |s| s.name());
        let made: Result<&SheetTable, String> = match o.tables.get(key) {
            Some(Ok(t)) => Ok(t),
            Some(Err(why)) => Err(why.clone()),
            None => Err("not made for these sheets".into()),
        };
        match made {
            Ok(t) => {
                let rows = sheet_rows(t, &held);
                let title = if t.structures.is_some() {
                    t.title.replace("the sheet's", "the set's")
                } else {
                    t.title.clone()
                };
                let mut stale = match &t.out_of_date {
                    Some(w) => {
                        warnings.push(format!("appendix: {title}: OUT OF DATE: {w}"));
                        wrapped(&format!("OUT OF DATE: {w}"), s, width - 4.0)
                    }
                    None => Vec::new(),
                };
                // What the table says about how it was made (estimated,
                // left out): with it on every page.
                if !t.table.caption.trim().is_empty() {
                    stale.extend(wrapped(
                        &format!("NOTE: {}", t.table.caption),
                        s,
                        width - 4.0,
                    ));
                }
                out.push(Whole {
                    title,
                    stale,
                    table: t.table.clone(),
                    rows,
                });
            }
            Err(why) => {
                warnings.push(format!("appendix: {name}: NOT AVAILABLE: {why}"));
                out.push(Whole {
                    title: name,
                    stale: wrapped(&format!("NOT AVAILABLE: {why}"), s, width - 4.0),
                    table: Table::new(Vec::new()),
                    rows: Vec::new(),
                });
            }
        }
    }
    (out, warnings)
}

/// The notes' lines at size `s` in `width` mm, paragraph by paragraph
/// (an empty line between).
fn note_lines(o: &Options, s: f64, width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for (k, p) in notes(o).iter().enumerate() {
        if k > 0 {
            lines.push(String::new());
        }
        lines.extend(crate::furniture::wrap(p, s, false, width));
    }
    lines
}

/// A text of the pages.
fn text(at: [f64; 2], size: f64, anchor: Anchor, bold: bool, color: Color, t: String) -> Item {
    Item::Text(Text {
        layer: Layer::Tables,
        at,
        text: t,
        size,
        anchor,
        bold,
        color,
    })
}

/// The pages of route `d`'s set besides its plan and profile `sheets`
/// (drawn, in order), as the template and the project ask (none: no
/// title page, notes or appendix asked for, or no sheet).
///
/// Expected cost: linear in the drawing list's rows, the notes' words and
/// the appendix's rows (no solve: the tables are made before).
pub fn set_pages(d: &RouteDrawing, o: &Options, sheets: &[Sheet]) -> SetPages {
    let Some(first) = sheets.first() else {
        return SetPages::default();
    };
    if !wanted(o) {
        return SetPages::default();
    }
    let spec = &o.template.set_pages;
    let s = spec.size.0;
    let rh = row_height(s);
    let page = first.page.clone();
    let color = Color::hex_or_black(&o.template.text.colour);
    let (_, room, _) = set_page(d, o, &page, sheets, ("", ""));
    let width = room[2].min(400.0);
    let at = |y: f64| [room[0], y, width];
    let words = |k: &str| o.template.legend.label(k, &[]);

    // The appendix: its pages first (the drawing list counts them).
    let (wholes, appendix_warnings) = appendix_tables(d, o, sheets, s, width);
    let appendix = if wholes.is_empty() {
        Vec::new()
    } else {
        paginate(&wholes, room, 0.0, s)
    };
    let appendix_label = |k: usize| format!("A{}", k + 1);
    // The notes: lines on pages under a heading.
    let lines = note_lines(o, s, width - 2.0);
    let heading_h = 2.0 * rh;
    let per_page = (((room[3] - heading_h) / (1.5 * s)).floor() as usize).max(1);
    let note_pages: Vec<&[String]> = lines.chunks(per_page).collect();
    // The title page: its lines, then the drawing list.
    let title = title_page(o);
    let (_, _, values) = set_page(d, o, &page, sheets, ("0", ""));
    let title_lines: Vec<String> = spec
        .title
        .iter()
        .map(|l| values.fill(l))
        .map(|l| l.trim().to_owned())
        // Lines left empty (a value not given: "–") or unfilled out, a
        // line the same as one before once.
        .filter(|l| !l.trim_matches(['–', '-', ' ']).is_empty() && !l.contains('{'))
        .fold(Vec::new(), |mut v: Vec<String>, l| {
            if !v.contains(&l) {
                v.push(l);
            }
            v
        });
    let ts = spec.title_size.0;
    let title_h = title_lines
        .iter()
        .enumerate()
        .map(|(k, _)| if k == 0 { 1.6 * ts } else { 1.6 * 0.6 * ts })
        .sum::<f64>()
        + 2.0 * rh;
    let several = sheets.iter().any(|sh| sh.range > 0);
    let sheet_words = if o.plan {
        words("plan_sheets")
    } else {
        "profile".to_owned()
    };
    // What each appendix page holds: the tables starting on it, else
    // the one it continues.
    let appendix_what: Vec<String> = appendix
        .iter()
        .map(|parts| {
            let starting: Vec<&str> = parts
                .iter()
                .filter(|p| !p.continued)
                .map(|p| p.title.as_str())
                .collect();
            if starting.is_empty() {
                format!(
                    "{} ({})",
                    words("set_appendix"),
                    parts.first().map_or("", |p| p.title.as_str())
                )
            } else {
                format!("{}: {}", words("set_appendix"), starting.join("; "))
            }
        })
        .collect();
    // The drawing list: its rows depend on how many pages it takes
    // (its own continued pages are in it): laid out until that settles.
    let list_rows = |list_pages: usize| -> Vec<(Vec<String>, Flag)> {
        let mut rows = Vec::new();
        let paper = |p: &Page| p.name.clone();
        let row = |label: String,
                   what: String,
                   stations: String,
                   ends: String,
                   range: String,
                   p: &Page| {
            let mut r = vec![label, what, stations, ends];
            if several {
                r.push(range);
            }
            r.push(paper(p));
            (r, Flag::None)
        };
        let set_stations = format!(
            "{} – {}",
            d.station_text(first.from),
            d.station_text(sheets.last().map_or(first.to, |x| x.to))
        );
        rows.push(row(
            "0".into(),
            words("set_title_page"),
            set_stations,
            String::new(),
            String::new(),
            &page,
        ));
        let mut k = 0;
        for _ in 0..list_pages {
            k += 1;
            rows.push(row(
                format!("0.{k}"),
                words("set_list_continued"),
                String::new(),
                String::new(),
                String::new(),
                &page,
            ));
        }
        for _ in &note_pages {
            k += 1;
            rows.push(row(
                format!("0.{k}"),
                words("set_notes"),
                String::new(),
                String::new(),
                String::new(),
                &page,
            ));
        }
        for sh in sheets {
            // The structures at the sheet's ends; an end between two
            // structures left blank ("– T2": the sheet ends at T2).
            let end = |label: &str, at: f64| {
                if label == d.station_text(at) {
                    String::new()
                } else {
                    label.to_owned()
                }
            };
            rows.push(row(
                sh.number.to_string(),
                sheet_words.clone(),
                format!("{} – {}", d.station_text(sh.from), d.station_text(sh.to)),
                format!(
                    "{} – {}",
                    end(&sh.structures.0, sh.from),
                    end(&sh.structures.1, sh.to)
                )
                .trim()
                .to_owned(),
                (sh.range + 1).to_string(),
                &sh.page,
            ));
        }
        for (k, what) in appendix_what.iter().enumerate() {
            rows.push(row(
                appendix_label(k),
                what.clone(),
                String::new(),
                String::new(),
                String::new(),
                &page,
            ));
        }
        rows
    };
    let mut columns = vec![
        ohl_document::Column::text(words("set_list_sheet")),
        ohl_document::Column::text(words("set_list_contents")),
        ohl_document::Column::text(words("set_list_stations")),
        ohl_document::Column::text(words("set_list_structures")),
    ];
    if several {
        columns.push(ohl_document::Column::num(words("set_list_range")));
    }
    columns.push(ohl_document::Column::text(words("set_list_paper")));
    let mut list_pages = 0;
    let mut list = Vec::new();
    let mut list_parts: Vec<Vec<Part<'_>>> = Vec::new();
    let mut table = Table::new(columns);
    if title {
        for _ in 0..8 {
            table.rows = list_rows(list_pages);
            let n = paginate(
                std::slice::from_ref(&Whole {
                    title: String::new(),
                    stale: Vec::new(),
                    table: Table::new(Vec::new()),
                    rows: table.rows.clone(),
                }),
                room,
                title_h,
                s,
            )
            .len();
            if n - 1 == list_pages {
                break;
            }
            list_pages = n - 1;
        }
        list = vec![Whole {
            title: words("set_list"),
            stale: Vec::new(),
            table,
            rows: Vec::new(),
        }];
        list[0].rows = list_rows(list_pages);
    }
    if title {
        list_parts = paginate(&list, room, title_h, s);
    }

    // Drawn: the front pages, then the back.
    let mut out = SetPages::default();
    // Without a title page the notes are numbered from 0.1.
    let mut front_no = usize::from(!title);
    let label_of = |n: usize| {
        if n == 0 {
            "0".to_owned()
        } else {
            format!("0.{n}")
        }
    };
    let mut next_front =
        |out: &mut SetPages, kind: PageKind, what: String, draw: &dyn Fn(&mut Vec<Item>, &str)| {
            let label = label_of(front_no);
            let next = label_of(front_no + 1);
            let (mut drawing, _, _) = set_page(d, o, &page, sheets, (&label, &what));
            draw(&mut drawing.items, &next);
            out.front.push(SetPage {
                label,
                kind,
                what,
                page: page.clone(),
                drawing,
                warnings: Vec::new(),
            });
            front_no += 1;
        };
    for (k, parts) in list_parts.iter().enumerate() {
        let (kind, what) = if k == 0 {
            (PageKind::Title, words("set_title_page"))
        } else {
            (PageKind::List, words("set_list_continued"))
        };
        next_front(&mut out, kind, what, &|items, next| {
            let mut y = room[1];
            if k == 0 {
                let cx = room[0] + 0.5 * room[2];
                for (j, l) in title_lines.iter().enumerate() {
                    let size = if j == 0 { ts } else { 0.6 * ts };
                    y += 1.6 * size;
                    items.push(text(
                        [cx, y - 0.4 * size],
                        size,
                        Anchor::Middle,
                        j == 0,
                        color,
                        l.clone(),
                    ));
                }
                y += 2.0 * rh;
            }
            draw_parts(items, o, parts, at(y), s, next);
        });
    }
    for (k, chunk) in note_pages.iter().enumerate() {
        let heading = if k == 0 {
            words("set_notes_heading")
        } else {
            format!("{} (continued)", words("set_notes_heading"))
        };
        next_front(
            &mut out,
            PageKind::Notes,
            words("set_notes"),
            &|items, _| {
                let mut y = room[1] + 1.4 * s;
                items.push(text(
                    [room[0], y],
                    1.4 * s,
                    Anchor::Start,
                    true,
                    color,
                    heading.clone(),
                ));
                y += heading_h - 1.4 * s;
                for l in chunk.iter() {
                    y += 1.5 * s;
                    if !l.is_empty() {
                        items.push(text(
                            [room[0], y],
                            s,
                            Anchor::Start,
                            false,
                            color,
                            l.clone(),
                        ));
                    }
                }
            },
        );
    }
    for (k, parts) in appendix.iter().enumerate() {
        let label = appendix_label(k);
        let what = appendix_what[k].clone();
        // The title block says "appendix"; the tables are named on the page.
        let (mut drawing, _, _) = set_page(d, o, &page, sheets, (&label, &words("set_appendix")));
        draw_parts(
            &mut drawing.items,
            o,
            parts,
            at(room[1]),
            s,
            &appendix_label(k + 1),
        );
        out.back.push(SetPage {
            label,
            kind: PageKind::Appendix,
            what,
            page: page.clone(),
            drawing,
            warnings: if k == 0 {
                appendix_warnings.clone()
            } else {
                Vec::new()
            },
        });
    }
    out
}

/// The pages of route `d`'s set (not yet [`RouteDrawing::shown`]) whose
/// plan and profile sheets are laid out as `layout`, without drawing those
/// sheets: what [`set_pages`] makes of them once drawn (the pages need the
/// sheets' stretches, ends, ranges and paper only). For the Sheet preview,
/// which draws one page at a time.
///
/// Expected cost: as [`set_pages`] (no sheet drawn).
pub fn of_layout(d: &RouteDrawing, o: &Options, layout: &[crate::SheetLayout]) -> SetPages {
    if layout.is_empty() || !wanted(o) {
        return SetPages::default();
    }
    let sheets: Vec<Sheet> = layout
        .iter()
        .map(|sl| Sheet {
            number: sl.number,
            from: sl.from,
            to: sl.to,
            structures: sl.structures.clone(),
            page: sl.page.clone(),
            drawing: Drawing::sheet(sl.page.width, sl.page.height),
            warnings: Vec::new(),
            place: None,
            range: sl.range,
        })
        .collect();
    set_pages(&d.shown(o.plan_half_width), o, &sheets)
}
