// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tables placed on the sheets (roadmap O26 item 2), made from the
//! line as saved and the check reports kept with it, for the sources
//! the sheet annotations take ([`ohl_drawing::annotation::Source`]):
//!
//! - `report:<name>` — a check report saved on the project line
//!   (Checks › Performed checks): its rows, said out of date when the
//!   line changed since its saved state ([`ohl_session::reports::
//!   changed_since`]); a report no more on the line is said not
//!   available;
//! - `bom` — the bill of materials of the sheet's structures: their types
//!   and extensions and their insulator assemblies
//!   ([`ohl_bom::structure_parts`]; wire lengths, hardware and spans are
//!   per section: in the line's bill of materials);
//! - `heights` — the heights of the sheet's structures
//!   ([`crate::heights::heights`], above the ground when there is one,
//!   with what their types add to their tops: [`crate::heights::Tops`]);
//! - `parts` — the bill of parts of the sheet's structures from the
//!   parts library ([`ohl_bom::parts::parts_bill`], roadmap O31 part 2).
//!
//! The same code makes them for the desktop application and for `ohl
//! drawing`, and the structures' material lists in their text blocks
//! (roadmap O26 item 4, [`materials`]).

use ohl_document::{Column, Table, limit};
use ohl_drawing::annotation::Source;
use ohl_drawing::inset::{SheetTable, Tables};
use ohl_line::Line;
use ohl_session::Session;
use ohl_session::reports::{CheckReport, changed_since};
use serde_json::Value;

use crate::Ground;
use crate::heights::Tops;

/// The most columns a report's table takes when its check is not known
/// (its results' first fields).
pub const MAX_COLUMNS: usize = 8;

/// The sources a table may take on project `session` (none: a line file,
/// no reports): key and name, the reports by name.
pub fn offered(session: Option<&Session>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = [Source::Bom, Source::Parts, Source::Heights]
        .into_iter()
        .map(|s| (s.key(), s.name()))
        .collect();
    let mut reports = session.map(Session::reports).unwrap_or_default();
    reports.sort_by(|a, b| a.id.cmp(&b.id));
    out.extend(reports.iter().map(|r| {
        let s = Source::Report(r.id.clone());
        (s.key(), format!("{} — {}", s.name(), r.title))
    }));
    out
}

/// The sources a set's appendix may take ([`ohl_drawing::pages`]): the
/// bill of materials of the line in full, then those of [`offered`].
pub fn offered_appendix(session: Option<&Session>) -> Vec<(String, String)> {
    let mut out = vec![(Source::Bill.key(), Source::Bill.name())];
    out.extend(offered(session));
    out
}

/// The tables of sources `keys` (each key once): made from `line` (as
/// saved), the check reports of `session` (none: a line file), the
/// ground `ground` (none: heights above the structures' bases), the
/// wire library `library` (the bill in full's wire lengths; none: that
/// bill not made, said), the parts library `parts` (the bill of
/// parts; else why there is none), the `equipment` on the structures and
/// their highest points with it (`tops`); a source that cannot be made says
/// why.
///
/// Expected cost: the line's state fingerprinted once when a report is
/// asked for (one hash per object), a report's rows read; the bill and the
/// heights linear in the structures (no solve).
pub fn tables(
    keys: &[String],
    line: &Line,
    session: Option<&Session>,
    ground: Option<Ground<'_>>,
    library: Option<&ohl_cables::Library>,
    parts: Result<&ohl_bom::parts::PartsLibrary, &str>,
    (equipment, tops): (&ohl_bom::equipment::OfLine, &Tops),
) -> Tables {
    let mut now = None;
    let mut out = Tables::new();
    for key in keys {
        let made = match Source::parse(key) {
            None => Err(format!("unknown source \"{key}\"")),
            Some(Source::Bom) => Ok(bom(line, equipment)),
            Some(Source::Heights) => Ok(heights(line, ground, tops)),
            Some(Source::Parts) => parts
                .map(|lib| parts_table(line, lib))
                .map_err(str::to_owned),
            Some(Source::Bill) => library
                .map(|l| bill(line, l, equipment))
                .ok_or_else(|| "no wire library to count the wires' lengths with".into()),
            Some(Source::Report(name)) => match session {
                None => Err("check reports are kept in a project, not in a line file".into()),
                Some(s) => match s.report(&name) {
                    None => Err(format!(
                        "no check report \"{name}\" on the branch \"{}\"",
                        s.current_line()
                    )),
                    Some(r) => {
                        if now.is_none() {
                            now = Some(s.check_state().map_err(|e| e.to_string()));
                        }
                        let mut t = report(&r);
                        t.out_of_date = match now.as_ref().expect("set above") {
                            Ok(now) => {
                                let c = changed_since(&r.state, now);
                                (!c.is_empty()).then(|| c.summary())
                            }
                            Err(e) => Some(format!("the line's state could not be read: {e}")),
                        };
                        Ok(t)
                    }
                },
            },
        };
        out.insert(key.clone(), made);
    }
    out
}

/// The bill of materials of `line` in full, as Lines › Bill of materials
/// counts it without a cost file ([`ohl_bom::bill_of_materials`]): the
/// structures by type and extension, the insulator assemblies, the wire
/// lengths by cable and role (cut lengths, every subconductor), the
/// `equipment` on the structures, the spans; what was estimated or left out said, and the hardware (counted
/// with a cost file only) said as left out.
///
/// Expected cost: one still-air solve per section (a few milliseconds
/// each).
pub fn bill(
    line: &Line,
    library: &ohl_cables::Library,
    equipment: &ohl_bom::equipment::OfLine,
) -> SheetTable {
    let b = ohl_bom::bill_of_materials(line, library, &ohl_bom::cost::Hardware::default())
        .with_equipment(line, equipment);
    let mut t = Table::new(vec![
        Column::text("Part"),
        Column::text("Item"),
        Column::num("Quantity"),
        Column::text("Unit"),
        Column::text("Of"),
    ]);
    for s in &b.structures {
        let item = match (&s.structure_type, &s.extension) {
            (Some(t), Some(e)) => format!("{t} {e}"),
            (Some(t), None) => t.clone(),
            (None, _) => "given by its attachments".into(),
        };
        t.row(vec![
            "structure".into(),
            item,
            s.count.to_string(),
            "pcs".into(),
            s.ids.join(", "),
        ]);
    }
    for i in &b.insulators {
        t.row(vec![
            "insulator assembly".into(),
            i.id.clone(),
            i.count.to_string(),
            "pcs".into(),
            String::new(),
        ]);
    }
    for c in &b.cables {
        t.row(vec![
            c.role.clone(),
            c.cable.clone(),
            format!("{:.0}", c.length_m),
            "m".into(),
            format!("{} counted", c.items),
        ]);
    }
    for e in &b.equipment {
        t.row(vec![
            "equipment".into(),
            e.words(),
            e.count.to_string(),
            "pcs".into(),
            e.structures.join(", "),
        ]);
    }
    t.row(vec![
        "spans".into(),
        String::new(),
        b.spans.to_string(),
        "pcs".into(),
        String::new(),
    ]);
    let mut notes = b.notes.clone();
    notes.push(
        "hardware (spacers, dampers) is counted with a cost file in Lines › Bill of materials, \
         not here"
            .into(),
    );
    // What was estimated or left out: the table's caption, said with it.
    t.caption = notes.join("; ");
    SheetTable {
        title: "Bill of materials of the line in full (wire cut lengths)".into(),
        table: t,
        structures: None,
        merge: None,
        out_of_date: None,
        notes: ohl_bom::versions::several_short(line),
    }
}

/// The bill of materials of the structures, a row per structure and
/// part, the `equipment` fixed to them too: merged on a sheet over the
/// structures it holds.
pub fn bom(line: &Line, equipment: &ohl_bom::equipment::OfLine) -> SheetTable {
    let mut notes = Vec::new();
    let parts = ohl_bom::structure_parts(line, &mut notes);
    let mut t = Table::new(vec![
        Column::text("Part"),
        Column::text("Item"),
        Column::num("Count"),
        Column::text("Structures"),
    ]);
    let mut of = Vec::new();
    for p in &parts {
        let item = match (&p.structure_type, &p.extension) {
            (Some(t), Some(e)) => format!("{t} {e}"),
            (Some(t), None) => t.clone(),
            (None, _) => "given by its attachments".into(),
        };
        t.row(vec![
            "structure".into(),
            item,
            "1".into(),
            p.structure.clone(),
        ]);
        of.push(p.structure.clone());
        for i in &p.insulators {
            t.row(vec![
                "insulator assembly".into(),
                i.id.clone(),
                i.count.to_string(),
                p.structure.clone(),
            ]);
            of.push(p.structure.clone());
        }
        for e in equipment.count(line.structure(&p.structure)) {
            t.row(vec![
                "equipment".into(),
                e.words(),
                e.count.to_string(),
                p.structure.clone(),
            ]);
            of.push(p.structure.clone());
        }
    }
    SheetTable {
        title: "Bill of materials of the sheet's structures".into(),
        table: t,
        structures: Some(of),
        merge: Some((2, 3)),
        // A string not found is said, as the line's bill says it.
        out_of_date: (!notes.is_empty()).then(|| notes.join("; ")),
        notes: ohl_bom::versions::several_short(line),
    }
}

/// The bill of parts of the structures from the parts library `library`,
/// a row per structure and part (its quantity in its unit): merged on a
/// sheet over the structures it holds. What the library does not give
/// (a type or insulator assembly not listed, a part not in it) said in
/// the table's caption.
///
/// Expected cost: as [`ohl_bom::parts::parts_bill`], linear in the
/// structures and the items expanded (no solve).
pub fn parts_table(line: &Line, library: &ohl_bom::parts::PartsLibrary) -> SheetTable {
    use ohl_bom::parts::{parts_bill, quantity_text};
    let bill = parts_bill(line, library);
    let mut t = Table::new(vec![
        Column::text("Part"),
        Column::text("Description"),
        Column::num("Quantity"),
        Column::text("Unit"),
        Column::text("Structures"),
    ]);
    let mut of = Vec::new();
    for (s, p) in bill.per_structure() {
        t.row(vec![
            p.part.clone(),
            p.description.clone(),
            quantity_text(p.quantity),
            p.unit.clone(),
            s.clone(),
        ]);
        of.push(s);
    }
    let notes: Vec<&str> = bill.notes.iter().map(|n| n.text.as_str()).collect();
    t.caption = notes.join("; ");
    let of_the_library = (notes.iter())
        .filter(|n| !ohl_bom::versions::is_of_structures(n))
        .count();
    let said = match of_the_library {
        0 => None,
        1 => Some("1 note".to_owned()),
        n => Some(format!("{n} notes")),
    }
    .map(|n| {
        format!(
            "NOT ALL COUNTED: {n} on the whole line on what the parts library does not give: \
             read them in the bill of parts"
        )
    });
    let several = ohl_bom::versions::several_short(line);
    let said = (several.into_iter().chain(said)).reduce(|a, b| format!("{a}. {b}"));
    SheetTable {
        title: format!(
            "Bill of parts of the sheet's structures ({})",
            bill.library.join(", ")
        ),
        table: t,
        structures: Some(of),
        merge: Some((2, 4)),
        out_of_date: None,
        notes: said,
    }
}

/// [`materials`] with each structure's parts from the parts library
/// `parts` for `[structure_materials] form = "parts"` (roadmap O31 part
/// 2): a line per part (`4 pcs EX-EARTH-ROD`), what the library does not
/// give said with them; no library (`parts` the reason): the parts not
/// known, the reason said for each structure.
///
/// Expected cost: as [`materials`] and [`ohl_bom::parts::parts_bill`]
/// (no solve).
pub fn materials_with_parts(
    line: &Line,
    parts: Result<&ohl_bom::parts::PartsLibrary, &str>,
) -> ohl_drawing::materials::Materials {
    use ohl_bom::parts::{parts_bill, quantity_text};
    let mut out = materials(line);
    let library = match parts {
        Ok(l) => l,
        Err(why) => {
            for m in out.values_mut() {
                m.parts_problems.push(why.to_owned());
            }
            return out;
        }
    };
    let bill = parts_bill(line, library);
    let mut lists: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (s, p) in bill.per_structure() {
        let text = if p.unit.is_empty() {
            format!("{} {}", quantity_text(p.quantity), p.part)
        } else {
            format!("{} {} {}", quantity_text(p.quantity), p.unit, p.part)
        };
        lists.entry(s).or_default().push(text);
    }
    for (id, m) in out.iter_mut() {
        m.parts = Some(lists.remove(id).unwrap_or_default());
        // Said for this structure: its own notes, and what the library
        // lacks of its extension and insulator assemblies (the bill says
        // those once for the line).
        let own = format!("{id}: ");
        m.parts_problems.extend(
            bill.notes
                .iter()
                .filter(|n| n.structure.as_deref() == Some(id.as_str()))
                // (Of several versions: said with the structure already.)
                .filter(|n| !ohl_bom::versions::is_of_structures(&n.text))
                .map(|n| n.text.strip_prefix(&own).unwrap_or(&n.text).to_owned()),
        );
        if let Some(t) = &m.structure_type
            && library.structure_type(t, None).is_some_and(|x| x.1)
        {
            m.parts_problems.push(format!(
                "{t} not in the parts library, counted with the parts of {}",
                ohl_line::route_libraries::entry_of(t)
            ));
        }
        if let (Some(t), Some(e)) = (&m.structure_type, &m.extension)
            && library.structure_type(t, Some(e)).is_none()
        {
            m.parts_problems.push(format!(
                "extension {e} not in the parts library (the type's parts only)"
            ));
        }
        for a in &m.assemblies {
            if library.insulator(&a.name).is_none() {
                m.parts_problems
                    .push(format!("insulator {} not in the parts library", a.name));
            }
        }
    }
    out
}

/// The material list of each structure of `line` (as saved) for its text
/// block on the sheets ([`ohl_drawing::materials`]): its type and
/// extension and its insulator assemblies, each with the wire points it
/// holds — what the bill of materials counts for it; a section point
/// whose wire point it does not have said.
///
/// Expected cost: as [`ohl_bom::structure_parts`], linear in the
/// sections' points and the structures' strings (no solve).
pub fn materials(line: &Line) -> ohl_drawing::materials::Materials {
    use ohl_drawing::materials::{Assembly, StructureMaterials};
    let mut notes = Vec::new();
    let several: std::collections::BTreeSet<String> = (ohl_bom::versions::several(line))
        .into_iter()
        .map(|s| s.structure)
        .collect();
    ohl_bom::structure_parts(line, &mut notes)
        .into_iter()
        .map(|p| {
            let assemblies = p
                .insulators
                .iter()
                .map(|i| Assembly {
                    name: i.id.clone(),
                    count: i.count,
                    wires: p.holding.get(&i.id).cloned().unwrap_or_default(),
                })
                .collect();
            let mut problems = if p.missing.is_empty() {
                Vec::new()
            } else {
                vec![format!(
                    "set{} {}: no wire point, strings not counted",
                    if p.missing.len() == 1 { "" } else { "s" },
                    p.missing.join(", ")
                )]
            };
            if several.contains(&p.structure) {
                problems.push(ohl_bom::versions::SEVERAL.to_owned());
            }
            (
                p.structure,
                StructureMaterials {
                    structure_type: p.structure_type,
                    extension: p.extension,
                    assemblies,
                    problems,
                    ..Default::default()
                },
            )
        })
        .collect()
}

/// The heights of the structures (above `ground`, else their bases), with
/// what their types add to their highest points (`tops`): as the report of
/// the structure heights has them. A piece that is the highest is named; what
/// is not known of the equipment or a pole is said.
pub fn heights(line: &Line, ground: Option<Ground<'_>>, tops: &Tops) -> SheetTable {
    let mut h = crate::heights::heights(line, None, ground, None, "");
    crate::heights::add_tops(&mut h, tops);
    let named = crate::heights::names_the_highest(&h);
    let mut columns = vec![
        Column::text("Structure"),
        Column::text("Type"),
        Column::num("Ground (m)"),
        Column::num("Top z (m)"),
        Column::num("Height (m)"),
    ];
    if named {
        columns.push(Column::text("Highest part"));
    }
    let mut t = Table::new(columns);
    for r in &h.rows {
        let kind = if r.extension.is_empty() {
            r.structure_type.clone()
        } else {
            format!("{} {}", r.structure_type, r.extension)
        };
        let mut cells = vec![
            r.id.clone(),
            kind,
            crate::opt(r.ground, 2),
            crate::fmt(r.top, 2),
            crate::fmt(r.height, 2),
        ];
        if named {
            cells.push(r.highest.clone().unwrap_or_else(|| "structure".into()));
        }
        t.row(cells);
    }
    // (On a sheet the short one, in the appendix the caption.)
    t.caption = (tops.notes(|_| true, crate::heights::AGAIN_ON_SHEETS)).join("; ");
    SheetTable {
        title: match &h.ground {
            Some(g) => format!("Heights of the sheet's structures above the ground ({g})"),
            None => "Heights of the sheet's structures above their bases (no ground)".into(),
        },
        table: t,
        structures: Some(h.rows.iter().map(|r| r.id.clone()).collect()),
        merge: None,
        out_of_date: None,
        notes: tops.on_sheets(),
    }
}

/// A column of a known check's rows: its heading, numeric, and how a
/// row's cell is written (from the row and the whole results).
type Col = (&'static str, bool, fn(&Value, &Value) -> String);

/// `v` as text: a number to `d` decimals, a string as it is, a list
/// joined with " / ", else empty.
fn text(v: &Value, d: usize) -> String {
    match v {
        Value::Number(n) => n.as_f64().map_or(String::new(), |x| format!("{x:.d$}")),
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Array(a) => a
            .iter()
            .map(|x| match x {
                Value::Array(_) => text(x, d).replace(" / ", " "),
                _ => text(x, d),
            })
            .collect::<Vec<_>>()
            .join(" / "),
        _ => String::new(),
    }
}

/// A pair's two spans: each its first and last structure (`T1–T2`), or,
/// in a report saved before they were kept, its section and span index.
fn spans(r: &Value, _: &Value) -> String {
    (0..2)
        .map(|k| {
            let s = &r["structures"][k];
            let (a, b) = (text(&s[0], 0), text(&s[1], 0));
            if a.is_empty() && b.is_empty() {
                format!(
                    "{} {}",
                    text(&r["span"][k][0], 0),
                    text(&r["span"][k][1], 0)
                )
            } else {
                format!("{a}–{b}")
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

/// The phase distances' (and unequal wind's) rows: the pairs below z or
/// near it, worst first.
const PHASE_DISTANCE: [Col; 6] = [
    ("Case", false, |r, _| text(&r["case"], 0)),
    ("Spans", false, spans),
    ("Conductors", false, |r, _| text(&r["what"], 0)),
    ("Distance (m)", true, |r, _| text(&r["distance"], 2)),
    ("z (m)", true, |r, _| text(&r["required"], 2)),
    ("Below z (m)", true, |r, _| text(&r["length_below"], 1)),
];

/// The vegetation check's spans.
const VEGETATION: [Col; 6] = [
    ("Section", false, |r, _| text(&r["section"], 0)),
    ("Span", true, |r, _| text(&r["span"], 0)),
    ("Required (m)", true, |r, _| text(&r["required"], 2)),
    ("Grow-in", true, |r, _| text(&r["encroaching"], 0)),
    ("Fall-in", true, |r, _| text(&r["fall_in"], 0)),
    ("Nearest (m)", true, |r, _| {
        text(&r["nearest"]["distance"], 2)
    }),
];

/// A span of a section by its index from 0, as the windows write it
/// counted from 1: `S1 span 3`.
fn section_span(section: &Value, span: &Value) -> String {
    match span.as_u64() {
        Some(k) => format!("{} span {}", text(section, 0), k + 1),
        None => text(section, 0),
    }
}

/// The ice shedding check's pairs (its window's table, without the rule's
/// index and where along the span): the smallest margin first, as saved.
const ICE_SHEDDING: [Col; 9] = [
    ("Span", false, |r, _| {
        section_span(&r["section"], &r["span"])
    }),
    ("Other wire", false, |r, _| {
        section_span(&r["other"], &r["other_span"])
    }),
    ("Case", false, |r, _| text(&r["case"], 0)),
    ("Jump (m)", true, |r, _| text(&r["jump"], 2)),
    ("Before (m)", true, |r, _| text(&r["before"], 2)),
    ("After (m)", true, |r, _| text(&r["after"], 2)),
    ("Required (m)", true, |r, _| text(&r["required"], 2)),
    ("Shed", false, |r, _| shed(r)),
    ("Time (s)", true, |r, _| text(&r["over_time"]["time"], 1)),
];

/// How many of them a run without a wire followed over time has: not the
/// spans that shed and the moment.
const ICE_SHEDDING_SIMPLIFIED: usize = 7;

/// The spans that shed when the wire of row `r` comes nearest (empty: not
/// followed over time).
fn shed(r: &Value) -> String {
    use ohl_clearance::ice_shedding::over_time::Shed;
    serde_json::from_value::<Shed>(r["over_time"]["shed"].clone())
        .map_or(String::new(), |s| s.words())
}

/// The safety volumes (their window's table, without the mesh's own
/// figures but its volume).
const SAFETY_VOLUME: [Col; 5] = [
    ("Volume", false, |r, _| text(&r["name"], 0)),
    ("Circuit", false, |r, _| text(&r["circuit"], 0)),
    ("Voltage (kV)", true, |r, _| text(&r["kv"], 0)),
    ("Distance (m)", true, |r, _| text(&r["distance"], 2)),
    ("Volume (m³)", true, |r, _| text(&r["volume_m3"], 0)),
];

/// A span's two structures: `T1–T2`.
fn span_of(r: &Value, _: &Value) -> String {
    format!("{}–{}", text(&r["from"], 0), text(&r["to"], 0))
}

/// Where a field's saved results have a profile's largest value and the
/// limit.
type OfField = (&'static str, &'static str);
const MAGNETIC: OfField = ("max_ut", "limit_ut");
const ELECTRIC: OfField = ("max_kv_m", "limit_kv_m");

/// `said` of a profile's largest value and the limit, if one was given.
fn against(
    r: &Value,
    all: &Value,
    (value, limit): OfField,
    said: fn(f64, Option<f64>) -> String,
) -> String {
    (r[value].as_f64()).map_or(String::new(), |v| said(v, all["field"][limit].as_f64()))
}

/// The margin to the limit (without one: empty).
fn margin(value: f64, limit: Option<f64>) -> String {
    limit.map_or(String::new(), |l| limit::margin(value, l, 3))
}

/// Whether a profile is over the limit, as its window judges it.
fn over_limit(r: &Value, all: &Value, (value, limit): OfField) -> bool {
    matches!(
        (r[value].as_f64(), all["field"][limit].as_f64()),
        (Some(v), Some(l)) if limit::over(v, l)
    )
}

/// The magnetic field's profiles (its window's table).
const MAGNETIC_FIELD: [Col; 7] = [
    ("Span", false, span_of),
    ("Station (m)", true, |r, _| text(&r["at"], 1)),
    ("Along the line (m)", true, |r, _| text(&r["along_line"], 1)),
    ("Max (µT)", true, |r, all| {
        against(r, all, MAGNETIC, |v, l| limit::shown(v, l, 3))
    }),
    ("At (m)", true, |r, _| text(&r["max_offset"], 1)),
    ("Margin (µT)", true, |r, all| {
        against(r, all, MAGNETIC, margin)
    }),
    ("Limit line (m)", false, |r, all| {
        let l = &r["limit"];
        if l.is_object() {
            format!(
                "{} … {}{}",
                text(&l["left"], 1),
                text(&l["right"], 1),
                if l["beyond"].as_bool() == Some(true) {
                    " (beyond)"
                } else {
                    ""
                }
            )
        } else if all["field"]["limit_ut"].is_number() {
            "below the limit".into()
        } else {
            String::new()
        }
    }),
];

/// The electric field's profiles (its window's table).
const ELECTRIC_FIELD: [Col; 5] = [
    ("Span", false, span_of),
    ("Station (m)", true, |r, _| text(&r["at"], 1)),
    ("Max (kV/m)", true, |r, all| {
        against(r, all, ELECTRIC, |v, l| limit::shown(v, l, 3))
    }),
    ("At (m)", true, |r, _| text(&r["max_offset"], 1)),
    ("Margin (kV/m)", true, |r, all| {
        against(r, all, ELECTRIC, margin)
    }),
];

/// A known check's rows: where the list is in its results (keys joined
/// by dots), its columns and which rows are flagged (bold on the sheet:
/// below what is required, over a limit).
struct Known {
    list: &'static str,
    cols: &'static [Col],
    flag: fn(&Value, &Value) -> bool,
}

/// The rows of a known check (none: a check not known here — a plugin's,
/// whose results have no form the program knows: generic columns).
fn known(check: &str, results: &Value) -> Option<Known> {
    let never: fn(&Value, &Value) -> bool = |_, _| false;
    let k = |list, cols, flag| Some(Known { list, cols, flag });
    if check.ends_with("phase-distance") || check.ends_with("unequal-wind") {
        k("rows", &PHASE_DISTANCE, |r, _| {
            r["length_below"].as_f64().is_some_and(|l| l > 0.0)
        })
    } else if check == "ohl.vegetation" {
        k("spans", &VEGETATION, never)
    } else if check == "ohl.ice-shedding" {
        let rows = results["report"]["rows"].as_array();
        let timed = rows.is_some_and(|r| r.iter().any(|r| r["over_time"].is_object()));
        let cols = if timed {
            &ICE_SHEDDING[..]
        } else {
            &ICE_SHEDDING[..ICE_SHEDDING_SIMPLIFIED]
        };
        k("report.rows", cols, |r, _| {
            matches!(
                (r["after"].as_f64(), r["required"].as_f64()),
                (Some(a), Some(q)) if a < q
            )
        })
    } else if check == "ohl.safety-volume" {
        k("volumes", &SAFETY_VOLUME, never)
    } else if check == "ohl.magnetic-field" {
        k("field.profiles", &MAGNETIC_FIELD, |r, all| {
            over_limit(r, all, MAGNETIC)
        })
    } else if check == "ohl.electric-field" {
        k("field.profiles", &ELECTRIC_FIELD, |r, all| {
            over_limit(r, all, ELECTRIC)
        })
    } else {
        None
    }
}

/// A heading from a field's name: `length_below_m` → `Length below (m)`.
fn heading(key: &str) -> String {
    let (base, unit) = match key.strip_suffix("_m") {
        Some(b) => (b, " (m)"),
        None => (key, ""),
    };
    let words = base.replace(['_', '.'], " ");
    let mut c = words.chars();
    match c.next() {
        Some(f) => format!("{}{}{unit}", f.to_uppercase(), c.as_str()),
        None => unit.trim().to_owned(),
    }
}

/// The longest list of objects in `v` (depth first, three levels down).
fn longest_list(v: &Value, depth: usize) -> Option<&Vec<Value>> {
    let own = match v {
        Value::Array(a) if a.iter().any(Value::is_object) => Some(a),
        _ => None,
    };
    if depth == 0 {
        return own;
    }
    let inner: Vec<&Vec<Value>> = match v {
        Value::Object(m) => m
            .values()
            .filter_map(|x| longest_list(x, depth - 1))
            .collect(),
        _ => Vec::new(),
    };
    own.into_iter().chain(inner).max_by_key(|a| a.len())
}

/// A check report's table: its title (the check, the name, its status,
/// when and by whom) and its rows — a built-in check's columns, chosen
/// from its window's results table (the phase distance and unequal wind
/// pairs, the vegetation spans, the ice shedding pairs, the safety
/// volumes, the magnetic and the electric field's profiles; the rows below
/// what is required, at or above a limit, flagged), else (a plugin's
/// check) the first [`MAX_COLUMNS`] plain fields (by name) of the longest
/// list in its results, else its result in one line. Its caption: how many
/// of the check's notes say NOT ON THE SAFE SIDE or that something was not
/// checked (`warnings`), under the title on the sheets.
pub fn report(r: &CheckReport) -> SheetTable {
    let date = r.time.get(..10).unwrap_or(&r.time);
    let title = format!(
        "{} \"{}\" ({}, {date}, {})",
        r.title,
        r.id,
        r.status.as_str(),
        r.user
    );
    let mut table = match known(&r.check, &r.results) {
        Some(k) => {
            let mut t = Table::new(
                k.cols
                    .iter()
                    .map(|(h, num, _)| Column {
                        name: (*h).into(),
                        numeric: *num,
                    })
                    .collect(),
            );
            let all = &r.results;
            let list = k.list.split('.').fold(all, |v, key| &v[key]);
            for row in list.as_array().into_iter().flatten() {
                t.row_flagged(
                    k.cols.iter().map(|(_, _, f)| f(row, all)).collect(),
                    (k.flag)(row, all),
                );
            }
            t
        }
        None => generic(r),
    };
    let warns = warnings(&r.results);
    table.caption.clone_from(&warns);
    SheetTable {
        title,
        table,
        structures: None,
        merge: None,
        out_of_date: None,
        notes: (!warns.is_empty()).then_some(warns),
    }
}

/// How many of the notes saved with the results `results` (every list
/// `notes` in them) say NOT ON THE SAFE SIDE, and how many NOT CHECKED or NOT
/// ALL CHECKED; empty: none.
fn warnings(results: &Value) -> String {
    fn collect<'a>(v: &'a Value, out: &mut Vec<&'a str>) {
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    if k == "notes" {
                        out.extend(v.as_array().into_iter().flatten().filter_map(Value::as_str));
                    }
                    collect(v, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|v| collect(v, out)),
            _ => {}
        }
    }
    let mut notes = Vec::new();
    collect(results, &mut notes);
    notes.sort_unstable();
    notes.dedup();
    let said = |n: usize, what: &str| {
        let (notes, say) = if n == 1 {
            ("note", "says")
        } else {
            ("notes", "say")
        };
        (n > 0).then(|| format!("{n} {notes} of the check {say} {what}"))
    };
    let not_safe = notes.iter().filter(|n| n.contains(ohl_document::NOT_SAFE));
    let open = notes.iter().filter(|n| ohl_document::is_open(n));
    let parts: Vec<String> = [
        said(not_safe.count(), ohl_document::NOT_SAFE),
        said(open.count(), ohl_document::NOT_CHECKED),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        return String::new();
    }
    format!("{}: read them in its report", parts.join(", "))
}

/// The table of a report of a check not known here (see [`report`]).
fn generic(r: &CheckReport) -> Table {
    let Some(list) = longest_list(&r.results, 3) else {
        let mut t = Table::new(vec![Column::text("Result")]);
        t.row(vec![r.summary.clone()]);
        return t;
    };
    // The plain fields (and those one object down), by name.
    let plain = |v: &Value| !v.is_object() && !(v.is_array() && text(v, 3).len() > 40);
    let mut keys: Vec<String> = Vec::new();
    for row in list.iter().filter_map(Value::as_object) {
        for (k, v) in row {
            let mut add = |key: String| {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            };
            match v {
                Value::Object(m) => {
                    for (k2, _) in m.iter().filter(|(_, v2)| plain(v2)) {
                        add(format!("{k}.{k2}"));
                    }
                }
                v if plain(v) => add(k.clone()),
                _ => {}
            }
        }
    }
    keys.truncate(MAX_COLUMNS);
    let get =
        |row: &Value, key: &str| -> Value { key.split('.').fold(row.clone(), |v, k| v[k].clone()) };
    let numeric: Vec<bool> = keys
        .iter()
        .map(|k| {
            list.iter()
                .all(|row| get(row, k).is_number() || get(row, k).is_null())
        })
        .collect();
    let mut t = Table::new(
        keys.iter()
            .zip(&numeric)
            .map(|(k, n)| Column {
                name: heading(k),
                numeric: *n,
            })
            .collect(),
    );
    for row in list {
        t.row(keys.iter().map(|k| text(&get(row, k), 3)).collect());
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_session::reports::{LineState, REPORT_FILE_FORMAT, REPORT_FILE_VERSION, ReportStatus};
    use serde_json::json;

    fn saved(check: &str, results: Value) -> CheckReport {
        CheckReport {
            format: REPORT_FILE_FORMAT.into(),
            version: REPORT_FILE_VERSION,
            id: "r1".into(),
            check: check.into(),
            title: "A check".into(),
            time: "2026-12-13T10:00:00Z".into(),
            user: "ana".into(),
            app: "test".into(),
            plugin: None,
            status: ReportStatus::Checked,
            note: String::new(),
            state: LineState::default(),
            summary: "2 below".into(),
            parameters: json!({}),
            results,
        }
    }

    /// A phase distance report's pairs: its columns, the distances as
    /// kept; the title says the check, name, status, date and author.
    #[test]
    fn a_known_checks_rows() {
        let r = saved(
            "my-code.phase-distance",
            json!({"pairs": 4, "rows": [
                {"case": "wind", "span": [["S1", 0], ["S2", 0]],
                 "structures": [["T1", "T2"], ["T1", "T2"]],
                 "what": ["C1 L1", "C1 L2"], "distance": 2.345, "required": 2.5,
                 "length_below": 12.04},
                {"case": "ice", "span": [["S1", 1], ["S2", 1]],
                 "what": ["C1 L1", "C1 L3"], "distance": 3.0, "required": 2.5,
                 "length_below": 0.0}
            ]}),
        );
        let t = report(&r);
        assert_eq!(t.title, "A check \"r1\" (checked, 2026-12-13, ana)");
        let names: Vec<&str> = t.table.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Case",
                "Spans",
                "Conductors",
                "Distance (m)",
                "z (m)",
                "Below z (m)"
            ]
        );
        assert_eq!(
            t.table.rows[0].0,
            [
                "wind",
                "T1–T2 / T1–T2",
                "C1 L1 / C1 L2",
                "2.35",
                "2.50",
                "12.0"
            ]
        );
        // A report saved before the structures were kept: the spans.
        assert_eq!(t.table.rows[1].0[1], "S1 1 / S2 1");
    }

    /// The built-in checks' columns, each from its results as saved: the
    /// ice shedding pairs (the ones below their requirement flagged), the
    /// safety volumes, the magnetic field's profiles (at or above the
    /// limit flagged), the electric field's (over the limit flagged, the
    /// margin from the field's limit).
    #[test]
    fn the_built_in_checks_columns() {
        let heads = |t: &Table| -> Vec<String> {
            t.columns.iter().map(|c| c.name.clone()).collect::<Vec<_>>()
        };
        let ice = report(&saved(
            "ohl.ice-shedding",
            json!({"report": {"rows": [
                {"rule": 0, "case": "ice", "bare": "bare", "section": "S1", "span": 2,
                 "other": "S1", "other_span": 2, "rise": 1.2, "jump": 0.6, "before": 3.1,
                 "after": 2.4, "required": 2.5, "kv": 220.0, "at": 0.5},
                {"rule": 0, "case": "ice", "bare": "bare", "section": "S2", "span": 0,
                 "other": "S3", "other_span": 1, "rise": 0.5, "jump": 0.25, "before": 4.0,
                 "after": 3.75, "required": 2.5, "kv": 220.0, "at": 0.4}
            ], "jumped": [], "notes": []}}),
        ))
        .table;
        assert_eq!(
            heads(&ice),
            [
                "Span",
                "Other wire",
                "Case",
                "Jump (m)",
                "Before (m)",
                "After (m)",
                "Required (m)"
            ]
        );
        assert_eq!(
            ice.rows[0].0,
            [
                "S1 span 3",
                "S1 span 3",
                "ice",
                "0.60",
                "3.10",
                "2.40",
                "2.50"
            ]
        );
        assert!(
            ice.rows[0].1.is_set() && !ice.rows[1].1.is_set(),
            "the pair below flagged"
        );
        // Followed over time (one row of two): the spans that shed and the
        // moment besides.
        let ice = report(&saved(
            "ohl.ice-shedding",
            json!({"report": {"rows": [
                {"rule": 0, "case": "ice", "section": "S1", "span": 2, "other": "S1",
                 "other_span": 2, "jump": 0.6, "before": 3.1, "after": 2.4, "required": 2.5,
                 "over_time": {"shed": {"spans": [2]}, "time": 12.34}},
                {"rule": 1, "case": "ice", "section": "S2", "span": 0, "other": "S3",
                 "other_span": 1, "jump": 0.25, "before": 4.0, "after": 3.75, "required": 2.5}
            ]}}),
        ))
        .table;
        assert_eq!(heads(&ice)[7..], ["Shed", "Time (s)"]);
        assert_eq!(ice.rows[0].0[7..], ["span 3 alone", "12.3"]);
        assert_eq!(ice.rows[1].0[7..], ["", ""]);
        let volumes = report(&saved(
            "ohl.safety-volume",
            json!({"volumes": [{"name": "C1", "circuit": "C1", "kv": 220.0,
                "distance": 3.5, "volume_m3": 123456.7, "triangles": 9}],
                "positions": [], "notes": []}),
        ))
        .table;
        assert_eq!(
            heads(&volumes),
            [
                "Volume",
                "Circuit",
                "Voltage (kV)",
                "Distance (m)",
                "Volume (m³)"
            ]
        );
        assert_eq!(volumes.rows[0].0, ["C1", "C1", "220", "3.50", "123457"]);
        let magnetic = report(&saved(
            "ohl.magnetic-field",
            json!({"case": "summer", "field": {"limit_ut": 1.0, "profiles": [
                {"from": "T1", "to": "T2", "at": 150.0, "along_line": 150.0, "max_ut": 4.25,
                 "max_offset": 2.0, "limit": {"left": -21.5, "right": 23.0, "beyond": false},
                 "points": []},
                {"from": "T2", "to": "T3", "at": 10.0, "along_line": 410.0, "max_ut": 0.5,
                 "max_offset": 0.0, "limit": null, "points": []},
                {"from": "T3", "to": "T4", "at": 10.0, "along_line": 800.0, "max_ut": 1.0,
                 "max_offset": 0.0, "limit": {"left": 0.0, "right": 0.0, "beyond": false},
                 "points": []}
            ]}}),
        ))
        .table;
        assert_eq!(
            heads(&magnetic),
            [
                "Span",
                "Station (m)",
                "Along the line (m)",
                "Max (µT)",
                "At (m)",
                "Margin (µT)",
                "Limit line (m)"
            ]
        );
        assert_eq!(magnetic.rows[0].0[5..], ["-3.250", "-21.5 … 23.0"]);
        assert_eq!(magnetic.rows[1].0[5..], ["0.500", "below the limit"]);
        assert!(magnetic.rows[0].1.is_set() && !magnetic.rows[1].1.is_set());
        // Exactly at the limit holds.
        assert!(!magnetic.rows[2].1.is_set());
        let electric = report(&saved(
            "ohl.electric-field",
            json!({"case": "summer", "field": {"limit_kv_m": 5.0, "profiles": [
                {"from": "T1", "to": "T2", "at": 150.0, "max_kv_m": 5.5, "max_offset": -3.0,
                 "points": []},
                {"from": "T2", "to": "T3", "at": 150.0, "max_kv_m": 5.0004, "max_offset": 0.0,
                 "points": []}
            ]}}),
        ))
        .table;
        assert_eq!(
            heads(&electric),
            [
                "Span",
                "Station (m)",
                "Max (kV/m)",
                "At (m)",
                "Margin (kV/m)"
            ]
        );
        assert_eq!(
            electric.rows[0].0,
            ["T1–T2", "150.0", "5.500", "-3.0", "-0.500"]
        );
        assert!(electric.rows[0].1.is_set(), "over the limit flagged");
        // Never the limit's own digits and yet flagged.
        assert_eq!(electric.rows[1].0[2..], ["5.0004", "0.0", "-0.0004"]);
        assert!(electric.rows[1].1.is_set());
    }

    /// A check not known: the longest list's plain fields (one object
    /// down too), numbers right-aligned; no list: its result in one line.
    #[test]
    fn an_unknown_checks_rows() {
        let r = saved(
            "plugin.sag-check",
            json!({"notes": ["n"], "spans": [
                {"span_id": "T1-T2", "sag_m": 12.25, "worst": {"case": "hot", "margin_m": 0.5},
                 "points": [[0, 0, 0], [1, 1, 1], [2, 2, 2], [3, 3, 3], [4, 4, 4]]},
                {"span_id": "T2-T3", "sag_m": 10.0, "worst": {"case": "ice", "margin_m": -0.25}}
            ]}),
        );
        let t = report(&r).table;
        let names: Vec<&str> = t.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            ["Sag (m)", "Span id", "Worst case", "Worst margin (m)"]
        );
        assert!(t.columns[0].numeric && !t.columns[1].numeric);
        assert_eq!(t.rows[1].0, ["10.000", "T2-T3", "ice", "-0.250"]);
        let t = report(&saved("plugin.x", json!({"ok": true}))).table;
        assert_eq!(t.rows[0].0, ["2 below"]);
        assert_eq!(t.caption, "");
    }

    /// How many of a check's notes say NOT ON THE SAFE SIDE or that something
    /// was not checked is said with its table, each note once, wherever the
    /// results keep them.
    #[test]
    fn the_notes_that_warn_are_counted() {
        let of = |results| {
            let t = report(&saved("ohl.ice-shedding", results));
            assert_eq!(t.table.caption, t.notes.clone().unwrap_or_default());
            t.notes
        };
        assert_eq!(
            of(json!({"report": {"rows": [], "notes": ["a note"]}})),
            None
        );
        assert_eq!(
            of(json!({"report": {"rows": [], "notes": [
                "a note", "NOT ON THE SAFE SIDE: one", "S1: NOT ON THE SAFE SIDE, two",
                "NOT CHECKED: rule 1", "NOT CHECKED: rule 1"]}}))
            .unwrap(),
            "2 notes of the check say NOT ON THE SAFE SIDE, 1 note of the check says NOT \
             CHECKED: read them in its report"
        );
    }

    /// On a project: a report's table is out of date once the line
    /// changed after it was saved, said with what changed; a report not
    /// on the line, or a line file, is said not available; the bill and
    /// the heights have a row per structure (and part).
    #[test]
    fn made_from_a_project() {
        use ohl_session::Command;
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-sheet-tables-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.ohl");
        std::fs::remove_file(&path).ok();
        let mut s = Session::open(&path).unwrap();
        let line = Line::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        s.import(&line, "ana").unwrap();
        let mut r = saved("x.check", json!({"rows": [{"a": 1.0}]}));
        r.state = s.check_state().unwrap();
        s.apply("ana", r.put()).unwrap();
        let keys: Vec<String> = ["report:r1", "report:gone", "bom", "heights"]
            .map(String::from)
            .into();
        let t = tables(
            &keys,
            s.line(),
            Some(&s),
            None,
            None,
            Err("no parts library"),
            (&Default::default(), &Default::default()),
        );
        assert_eq!(t["report:r1"].as_ref().unwrap().out_of_date, None);
        let gone = t["report:gone"].as_ref().unwrap_err();
        assert!(gone.contains("no check report \"gone\""), "{gone}");
        let n = s.line().structures.len();
        let heights = t["heights"].as_ref().unwrap();
        assert_eq!(heights.table.rows.len(), n);
        assert!(
            heights.title.contains("above their bases"),
            "{}",
            heights.title
        );
        let bom = t["bom"].as_ref().unwrap();
        assert_eq!(bom.structures.as_ref().unwrap().len(), bom.table.rows.len());
        assert!(bom.table.rows.len() > n, "a string at least");
        // The line changed: out of date, with what.
        let p = s.line().structure("T2").unwrap().position;
        s.apply(
            "ana",
            Command::MoveStructure {
                id: "T2".into(),
                position: [p[0] + 1.0, p[1], p[2]],
            },
        )
        .unwrap();
        let t = tables(
            &keys[..1],
            s.line(),
            Some(&s),
            None,
            None,
            Err("no parts library"),
            (&Default::default(), &Default::default()),
        );
        let stale = t["report:r1"]
            .as_ref()
            .unwrap()
            .out_of_date
            .clone()
            .unwrap();
        assert!(stale.contains("structure"), "{stale}");
        // A line file keeps no reports.
        let t = tables(
            &keys[..1],
            s.line(),
            None,
            None,
            None,
            Err("no parts library"),
            (&Default::default(), &Default::default()),
        );
        assert!(t["report:r1"].is_err());
        let offered: Vec<String> = offered(Some(&s)).into_iter().map(|o| o.0).collect();
        assert_eq!(offered, ["bom", "parts", "heights", "report:r1"]);
        drop(s);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A structure on routes of two versions of its type: named in red under
    /// the title of every bill on the sheets and beside the structure, with the
    /// version it is counted as.
    #[test]
    fn the_bills_on_the_sheets_say_who_has_several_versions() {
        use ohl_line::route_libraries::{RouteLibraries, RouteLibrary};
        let (mut line, _) = crate::tests::typed_with("");
        let (_, cables, _) = crate::tests::example();
        let parts = ohl_bom::parts::PartsLibrary::default();
        let all = |line: &Line| {
            let none = ohl_bom::equipment::OfLine::default();
            [
                bill(line, &cables, &none),
                bom(line, &none),
                parts_table(line, &parts),
            ]
        };
        let named = "versions: T4";
        for t in all(&line) {
            assert!(!t.notes.is_some_and(|n| n.contains(named)));
        }
        let t4 = line.structures.iter_mut().find(|s| s.id == "T4").unwrap();
        t4.routes = vec!["main".into(), "branch".into()];
        let set = RouteLibrary {
            routes: vec!["branch".into()],
            entries: [(
                "structures".to_owned(),
                [("type-02".to_owned(), "type-02__b2".to_owned())].into(),
            )]
            .into(),
            words: String::new(),
        };
        line.route_libraries = std::sync::Arc::new(RouteLibraries {
            sets: vec![set],
            ..RouteLibraries::default()
        });
        for t in all(&line) {
            let said = t.notes.unwrap();
            assert!(
                ohl_document::is_warning(&said) && said.contains(named),
                "{said}"
            );
        }
        let t = bom(&line, &Default::default());
        let of = |id: &str| {
            let row = |r: &&(Vec<String>, _)| r.0[3] == id && r.0[0] == "structure";
            t.table.rows.iter().find(row).unwrap().0[1].clone()
        };
        assert_eq!(
            (of("T2"), of("T4")),
            ("type-02".into(), "type-02__b2".into())
        );
        let m = materials(&line);
        assert!(m["T2"].problems.is_empty());
        assert_eq!(m["T4"].problems, [ohl_bom::versions::SEVERAL]);
    }

    /// The equipment on the structures, in the table of the sheet's
    /// structures (a row on each) and in the bill in full (added up, its
    /// weight said).
    #[test]
    fn equipment_on_the_sheets() {
        use ohl_bom::equipment::{OfLine, Piece};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line =
            Line::load(&root.join("examples/synthetic-line/synthetic-line.ohl.json")).unwrap();
        let library = ohl_cables::Library::load(&root.join("libraries/cables")).unwrap();
        let on = OfLine::new(&line, |s| {
            let piece = Piece {
                name: "Switch".into(),
                named: true,
                weight: Some(2000.0),
            };
            ["T2", "T4"]
                .contains(&s.id.as_str())
                .then(|| [piece].into())
        });
        let rows = |t: &SheetTable| -> Vec<Vec<String>> {
            let all = t.table.rows.iter().map(|(r, _)| r.clone());
            all.filter(|r| r[0] == "equipment").collect()
        };
        let sheet = bom(&line, &on);
        assert_eq!(
            rows(&sheet),
            ["T2", "T4"].map(|s| ["equipment", "Switch, 2 kN each", "1", s].map(str::to_owned))
        );
        assert_eq!(
            sheet.structures.as_ref().unwrap().len(),
            sheet.table.rows.len()
        );
        let full = bill(&line, &library, &on);
        assert_eq!(
            rows(&full),
            [["equipment", "Switch, 2 kN each", "2", "pcs", "T2, T4"].map(str::to_owned)]
        );
        assert!(full.table.caption.contains("2 pieces, 4 kN together"));
        let without = bill(&line, &library, &OfLine::default());
        assert!(rows(&without).is_empty() && !without.table.caption.contains("equipment"));
    }

    /// The heights on the sheets are those of the report of the structure
    /// heights, equipment and poles included: a box 2 m high about 60 m above
    /// the feet at T2, a rod without a size at T3, the 27 m of a pole whose
    /// highest arm is at 26 m.
    #[test]
    fn the_heights_on_the_sheets_are_those_of_the_report() {
        use crate::heights::{add_types, heights as of_report};
        let (line, types) = crate::tests::typed_with(
            "[[equipment]]\nlabel = \"Antenna\"\nat = [\"0 m\", \"0 m\", \"60 m\"]\n\
             size = [\"1 m\", \"1 m\", \"2 m\"]\n",
        );
        let mut report = of_report(&line, None, None, Some(30.0), "given");
        let bare = report.clone();
        add_types(&mut report, &line, &types);
        let t = heights(&line, None, &Tops::of_line(&line, &types));
        assert_eq!(t.table.rows.len(), report.rows.len());
        for (r, (cells, _)) in report.rows.iter().zip(&t.table.rows) {
            assert_eq!(cells[4], crate::fmt(r.height, 2), "{}", r.id);
        }
        let height = |h: &crate::heights::Heights, id: &str| {
            h.rows.iter().find(|r| r.id == id).unwrap().height
        };
        assert!((height(&report, "T2") - 61.0).abs() < 1e-9);
        // (Its pole: 30 m long, 3 m in the ground.)
        assert!((height(&bare, "T6") - 26.0).abs() < 1e-9);
        assert!((height(&report, "T6") - 27.0).abs() < 1e-9);
        assert_eq!(t.table.columns.last().unwrap().name, "Highest part");
        let part = |id: &str| {
            let row = t.table.rows.iter().find(|r| r.0[0] == id).unwrap();
            row.0.last().unwrap().clone()
        };
        assert_eq!(part("T2"), "equipment Antenna");
        assert_eq!(part("T6"), "structure");
        assert!(t.notes.is_none() && t.table.caption.is_empty());

        // A piece without a size: counted to its middle, said in short on
        // the sheet and in full in the appendix.
        let (line, types) = crate::tests::typed_with(
            "[[equipment]]\nlabel = \"Rod\"\nat = [\"0 m\", \"0 m\", \"60 m\"]\n",
        );
        let t = heights(&line, None, &Tops::of_line(&line, &types));
        assert!(t.notes.unwrap().starts_with("NOT ON THE SAFE SIDE: "));
        assert!(t.table.caption.contains("T2 (Rod)"), "{}", t.table.caption);
        assert!(t.table.caption.ends_with("then draw the sheets again"));
    }

    /// The material lists: one per structure of the line, each assembly
    /// counted as the bill counts it, with the wire points it holds.
    #[test]
    fn material_lists_of_the_line() {
        let line = Line::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        let m = materials(&line);
        assert_eq!(m.len(), line.structures.len());
        let bom = bom(&line, &Default::default());
        let strung: usize = m
            .values()
            .flat_map(|x| &x.assemblies)
            .map(|a| a.count)
            .sum();
        let counted: usize = bom
            .table
            .rows
            .iter()
            .filter(|(r, _)| r[0] == "insulator assembly")
            .map(|(r, _)| r[2].parse::<usize>().unwrap())
            .sum();
        assert_eq!(strung, counted);
        assert!(strung > 0);
        assert!(
            m.values()
                .flat_map(|x| &x.assemblies)
                .all(|a| !a.wires.is_empty())
        );
        assert!(m.values().all(|x| x.problems.is_empty()));
    }

    /// The parts form of the material lists and the bill of parts of the
    /// sheet's structures (O31 part 2), by hand: the first structure typed
    /// `type-01` (a body and two rods), its insulator assemblies one
    /// shackle each; the others without a type and the second's
    /// assemblies not in the library, said; no library: said for each.
    #[test]
    fn parts_on_the_sheets() {
        let mut line = Line::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/synthetic-line/synthetic-line.ohl.json"),
        )
        .unwrap();
        line.structures[0].structure_type = Some("type-01".into());
        let plain = materials(&line);
        let first = &line.structures[0].id;
        let names: Vec<String> = plain[first]
            .assemblies
            .iter()
            .map(|a| a.name.clone())
            .collect();
        assert!(!names.is_empty());
        let mut text = String::from(
            "[[part]]\nid = \"BODY\"\ndescription = \"Body\"\nunit = \"set\"\n\n\
             [[part]]\nid = \"ROD\"\ndescription = \"Earth rod\"\nunit = \"pcs\"\n\n\
             [[part]]\nid = \"SHACKLE\"\ndescription = \"Shackle\"\nunit = \"pcs\"\n\n\
             [[structure_type]]\ntype = \"type-01\"\n\
             items = [{ part = \"BODY\" }, { part = \"ROD\", quantity = 2 }]\n",
        );
        for n in &names {
            text.push_str(&format!(
                "\n[[insulator]]\nid = \"{n}\"\nitems = [{{ part = \"SHACKLE\" }}]\n"
            ));
        }
        let lib = ohl_bom::parts::PartsLibrary::from_texts(&[("p.ohlparts".into(), text)]).unwrap();
        let m = materials_with_parts(&line, Ok(&lib));
        let count: usize = plain[first].assemblies.iter().map(|a| a.count).sum();
        let parts = m[first].parts.as_ref().unwrap();
        assert_eq!(parts[0], "1 set BODY");
        assert_eq!(parts[1], "2 pcs ROD");
        assert_eq!(parts[2], format!("{count} pcs SHACKLE"));
        assert!(
            m[first].parts_problems.is_empty(),
            "{:?}",
            m[first].parts_problems
        );
        let lines =
            ohl_drawing::materials::lines(m.get(first), ohl_drawing::materials::Form::Parts);
        assert_eq!(lines[0], "type-01");
        // Another structure: no type, said (its assemblies too when the
        // library does not list them).
        let second = &line.structures[1].id;
        let why =
            ohl_drawing::materials::unknown(m.get(second), ohl_drawing::materials::Form::Parts)
                .unwrap();
        assert!(why.contains("type not known"), "{why}");
        for a in &m[second].assemblies {
            if !names.contains(&a.name) {
                assert!(why.contains(&format!("insulator {} not in the parts library", a.name)));
            }
        }
        // No library: the reason on every structure.
        let none = materials_with_parts(&line, Err("no parts library"));
        assert!(
            none.values()
                .all(|x| x.parts.is_none() && x.parts_problems == ["no parts library"])
        );
        // The table: a row per structure and part, merged on a sheet.
        let t = parts_table(&line, &lib);
        assert_eq!(t.merge, Some((2, 4)));
        let of = t.structures.as_ref().unwrap();
        assert_eq!(of.len(), t.table.rows.len());
        assert!(
            t.table
                .rows
                .iter()
                .zip(of)
                .any(|((r, _), s)| s == first && r[0] == "BODY" && r[2] == "1" && r[3] == "set")
        );
        assert!(
            t.table.caption.contains("no structure type"),
            "{}",
            t.table.caption
        );
        // Each of them counted for the sheet.
        let n = ohl_bom::parts::parts_bill(&line, &lib).notes.len();
        let said = t.notes.unwrap();
        assert!(
            n > 1 && said.starts_with(&format!("NOT ALL COUNTED: {n} notes")),
            "{said}"
        );
        let keys = vec!["parts".to_owned()];
        let none = (&ohl_bom::equipment::OfLine::default(), &Tops::default());
        let made = tables(&keys, &line, None, None, None, Ok(&lib), none);
        assert!(made["parts"].is_ok());
        let made = tables(
            &keys,
            &line,
            None,
            None,
            None,
            Err("no parts library"),
            none,
        );
        assert_eq!(made["parts"].as_ref().unwrap_err(), "no parts library");
    }

    #[test]
    fn headings_from_field_names() {
        assert_eq!(heading("length_below_m"), "Length below (m)");
        assert_eq!(heading("worst.case"), "Worst case");
    }
}
