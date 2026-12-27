// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Library editors: wires (`.ohlw`), insulator assemblies (`.ohli`),
//! structure types (`.ohls`) and weather cases (`.ohlwc`). One editor for
//! all of them: the file is edited as TOML (`toml_edit`, so comments and
//! layout stay), every field as text with its units (`"28.1 mm"`), with
//! the known fields of each kind to add. A change is checked at once with
//! the library's own reader; a file is saved only when it reads, then the
//! model reads its libraries again and solves.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_structure_edit::{Brought, NotWritten, WhenTaken, write_over};
use ohl_ui::name_taken::{Answer, Outcome, Waiting};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

use crate::model::Sources;

/// The library kind's name of the routes' library sets (`cables`,
/// `structures`, `insulators`; none: a kind every route takes as the
/// model does).
fn route_kind(kind: LibraryKind) -> Option<&'static str> {
    match kind {
        LibraryKind::Cables => Some("cables"),
        LibraryKind::StructureTypes => Some("structures"),
        LibraryKind::Insulators => Some("insulators"),
        LibraryKind::WeatherCases | LibraryKind::LoadCases | LibraryKind::Parts => None,
    }
}

/// The lines of the routes' own entries of `kind` (O17, C3's question 16,
/// decided 2026-12-11: "shared entries should be only one line"): each
/// entry at one version once — its id, its version, the routes whose
/// library sets hold it — in the order of their ids; `route`: only those
/// that route's set holds.
pub fn route_entry_lines(
    line: &ohl_line::Line,
    kind: &str,
    route: Option<&str>,
) -> Vec<(String, String, Vec<String>)> {
    let mut out: std::collections::BTreeMap<(String, String), Vec<String>> = Default::default();
    for set in &line.route_libraries.sets {
        if route.is_some_and(|r| !set.routes.iter().any(|x| x == r)) {
            continue;
        }
        for (id, q) in set.entries.get(kind).into_iter().flatten() {
            let routes = out.entry((id.clone(), q.clone())).or_default();
            routes.extend(set.routes.iter().cloned());
            routes.sort();
            routes.dedup();
        }
    }
    out.into_iter()
        .map(|((id, q), routes)| {
            let version = q
                .rsplit_once("__")
                .map_or(String::new(), |(_, v)| v.to_owned());
            (id, version, routes)
        })
        .collect()
}

/// The library sets of the routes for `kind`, in the library window (O17,
/// C3's question 16, decided 2026-12-11: "it should be reachable from the
/// same menu"): the route chosen, the entries its set holds apart from
/// the model's files listed above — each entry several routes share on
/// one line naming them. Nothing shown when every route takes the model's
/// library.
fn route_sets_ui(
    ui: &mut egui::Ui,
    kind: LibraryKind,
    line: &ohl_line::Line,
    worked: Option<&std::collections::BTreeSet<String>>,
    route: &mut Option<String>,
) {
    let Some(k) = route_kind(kind) else {
        return;
    };
    let libs = &line.route_libraries;
    if libs.sets.is_empty() {
        return;
    }
    let all = route_entry_lines(line, k, None);
    let own: usize = libs.sets.iter().map(|s| s.routes.len()).sum();
    egui::CollapsingHeader::new(format!(
        "Library sets per route — {own} route{} pinned to releases of {} own, {} {} \
         apart from the files above",
        if own == 1 { "" } else { "s" },
        if own == 1 { "its" } else { "their" },
        all.len(),
        if all.len() == 1 { "entry" } else { "entries" },
    ))
    .id_salt(("route-sets", k))
    .default_open(true)
    .show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Route:");
            use crate::object_list::{self, Choose, Division, Entry, Rows};
            let entries = line
                .routes
                .iter()
                .map(|r| {
                    let set = libs.of_route(&r.id);
                    let words = if set == 0 {
                        "the model's library".to_owned()
                    } else {
                        libs.words(set)
                    };
                    let label = format!("{} — {words}", r.id);
                    Entry::new(&r.id, label, Some(&vec![r.id.clone()]))
                })
                .collect();
            let ids: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
            let rows = Rows::of(entries, worked, &ids, Division::None);
            let how = Choose {
                current: Some(route.as_deref().unwrap_or("")),
                first: &[("", "every route")],
                ..Default::default()
            };
            let text = route.clone().unwrap_or_else(|| "every route".into());
            let (picked, _) =
                object_list::combo(ui, ("route-set-route", k), &rows, text, None, how);
            if let Some(r) = picked {
                *route = (!r.is_empty()).then_some(r);
            }
            ohl_ui::tool_window::question(
                ui,
                "A route pinned to releases of its own (Update library pins of a route, on \
                 the network's server) reads the entries listed here instead of the model's of \
                 the same id; every other entry it reads from the files above. An entry several \
                 routes hold at the same version is one line naming them. The model's files \
                 are edited above; a route's entries move only with its pins.",
            );
        });
        let lines = route_entry_lines(line, k, route.as_deref());
        if lines.is_empty() {
            ui.label(
                egui::RichText::new(match route {
                    Some(r) => format!("Route {r} reads every entry from the model's files above."),
                    None => "No entry of this kind differs from the model's.".to_owned(),
                })
                .weak(),
            );
            return;
        }
        egui::Grid::new(("route-set-grid", k))
            .striped(true)
            .show(ui, |ui| {
                ui.strong("Entry");
                ui.strong("Version");
                ui.strong("Routes reading it");
                ui.end_row();
                for (id, version, routes) in &lines {
                    ui.label(id);
                    ui.monospace(version);
                    ui.label(routes.join(", "));
                    ui.end_row();
                }
            });
    });
}

/// Whether `path` is the file of a route's own library entry the engine
/// reads (`STEM__VERSION12.EXT`, [`ohl_session::country::RouteEntry`]).
pub fn is_route_entry_file(path: &Path) -> bool {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    stem.rsplit_once("__")
        .is_some_and(|(_, v)| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What the line worked on reads of the wires, the insulator assemblies
/// and the structure types, and who else reads the rest (decided
/// 2026-12-11: "the librry should be limited to the currently worked on
/// line"): worked out once per change of the line, of the routes worked on
/// or of the project lines shown beside, not per frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LineUses {
    /// The ids the line worked on reads, per kind.
    pub current: std::collections::BTreeMap<LibraryKind, std::collections::BTreeSet<String>>,
    /// The ids read elsewhere only, per kind: by whom ("route B", "line
    /// as built").
    pub others: std::collections::BTreeMap<
        LibraryKind,
        std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    >,
}

impl LineUses {
    /// The uses of `line`'s structures (their types, their strings'
    /// assemblies), sections and jumpers (their wires): an object on a
    /// route worked on (`worked`; none: every route) is the line worked
    /// on's, as the views' scope takes it (an object on no route then is
    /// not); the others are said by route; `others`: project lines shown
    /// beside, by name.
    pub fn of(
        line: &ohl_line::Line,
        worked: Option<&std::collections::BTreeSet<String>>,
        others: &[(&str, &ohl_line::Line)],
    ) -> Self {
        let mut out = Self::default();
        let structure_routes = line.structure_routes();
        let (section_routes, jumper_routes) = line.wire_routes();
        let none = Vec::new();
        let mut put = |kind: LibraryKind, id: &str, routes: &Vec<String>, who: Option<&str>| {
            let mine = who.is_none() && worked.is_none_or(|w| routes.iter().any(|r| w.contains(r)));
            if mine {
                out.current.entry(kind).or_default().insert(id.to_owned());
                return;
            }
            let by = out
                .others
                .entry(kind)
                .or_default()
                .entry(id.to_owned())
                .or_default();
            match who {
                Some(name) => {
                    by.insert(format!("line {name}"));
                }
                None if routes.is_empty() => {
                    by.insert("no route".to_owned());
                }
                None => by.extend(routes.iter().map(|r| format!("route {r}"))),
            }
        };
        let mut walk = |l: &ohl_line::Line, who: Option<&str>| {
            let own = who.is_none();
            for s in &l.structures {
                let routes = if own {
                    structure_routes.get(&s.id).unwrap_or(&none)
                } else {
                    &none
                };
                if let Some(t) = &s.structure_type {
                    put(LibraryKind::StructureTypes, t, routes, who);
                }
                for st in &s.strings {
                    if let Some(a) = &st.insulator {
                        put(LibraryKind::Insulators, a, routes, who);
                    }
                }
            }
            for x in &l.sections {
                let routes = if own {
                    section_routes.get(&x.id).unwrap_or(&none)
                } else {
                    &none
                };
                put(LibraryKind::Cables, &x.cable, routes, who);
            }
            for j in &l.jumpers {
                let routes = if own {
                    jumper_routes.get(&j.id).unwrap_or(&none)
                } else {
                    &none
                };
                put(LibraryKind::Cables, &j.cable, routes, who);
            }
        };
        walk(line, None);
        for (name, l) in others {
            walk(l, Some(name));
        }
        // An id the line worked on reads is the line's, whoever else reads
        // it.
        for (kind, by) in &mut out.others {
            if let Some(cur) = out.current.get(kind) {
                by.retain(|id, _| !cur.contains(id));
            }
        }
        out
    }

    /// `id` of `kind` read by the line worked on: none; else who reads it,
    /// in words (an entry no line open reads said so).
    pub fn other(&self, kind: LibraryKind, id: &str) -> Option<String> {
        if self.current.get(&kind).is_some_and(|c| c.contains(id)) {
            return None;
        }
        Some(match self.others.get(&kind).and_then(|o| o.get(id)) {
            Some(by) if !by.is_empty() => {
                let by: Vec<&str> = by.iter().map(String::as_str).collect();
                format!("used by {}", by.join(", "))
            }
            _ => "used by no line open".to_owned(),
        })
    }
}

/// A kind of library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LibraryKind {
    /// Wires and cables (`.ohlw`, several per file).
    Cables,
    /// Insulator assemblies (`.ohli`, one per file).
    Insulators,
    /// Structure types (`.ohls`, one per file).
    StructureTypes,
    /// Weather cases (`.ohlwc`, several per file).
    WeatherCases,
    /// Load cases (`.ohllc`, several per file).
    LoadCases,
    /// Parts, assemblies and what structure types and insulator
    /// assemblies are built from (`.ohlparts`, several lists per file;
    /// roadmap O31, 2026-12-13).
    Parts,
}

/// A field that can be added: key, example value (TOML), help.
type Field = (&'static str, &'static str, &'static str);

const COMPONENT: &[Field] = &[
    ("area", "\"400 mm²\"", "cross-section of this component"),
    ("modulus", "\"55 GPa\"", "elastic (final) modulus"),
    (
        "thermal_expansion",
        "23e-6",
        "linear thermal expansion, 1/K",
    ),
    (
        "strands",
        "26",
        "number of wires of this component (with a core: give both) — the least bending stiffness of a jumper",
    ),
    (
        "stress_strain",
        "{ stress_unit = \"MPa\", strain = \"percent\", basis = \"total\", initial = [0.0, 550.0, 0.0, 0.0, 0.0], creep = [0.0, 550.0, 0.0, 0.0, 0.0], final_modulus = 550.0, reference_temperature = \"20 °C\" }",
        "non-linear model: polynomials of this material, stress (stress_unit) of strain (% or unit), \
         on the total wire area (basis = \"total\": actual values × component area / total \
         area) or its own (\"component\"); initial a0…a4, creep c0…c4, final_modulus per strain \
         unit, the temperature the strand data were obtained at. Bimetallic cables: give the \
         outer and the core their own (what the outer strands do above the transition \
         temperature: the cable's bimetallic options)",
    ),
];

const CABLE: &[Field] = &[
    (
        "id",
        "\"new-cable\"",
        "unique id, used by the sections (letters, digits, - _ .)",
    ),
    ("name", "\"New wire type\"", "display name"),
    (
        "kind",
        "\"acsr\"",
        "acsr, acss, aac, aaac, acar, accc, opgw, adss, steel or other",
    ),
    ("source", "\"data sheet …\"", "where the values come from"),
    ("diameter", "\"28.1 mm\"", "overall diameter"),
    ("mass_per_length", "\"1.63 kg/m\"", "mass per length"),
    (
        "reference_temperature",
        "\"20 °C\"",
        "the data sheet's temperature of the mass per length (default 20 °C)",
    ),
    (
        "rated_tensile_strength",
        "\"120 kN\"",
        "rated tensile strength (RTS)",
    ),
    (
        "outer",
        "{ area = \"400 mm²\", modulus = \"55 GPa\", thermal_expansion = 23e-6 }",
        "outer component (the whole wire if homogeneous)",
    ),
    (
        "core",
        "{ area = \"50 mm²\", modulus = \"190 GPa\", thermal_expansion = 11.5e-6 }",
        "core component (bimetallic wires)",
    ),
    (
        "model",
        "\"nonlinear\"",
        "wire model: nonlinear (polynomials for the initial and creep behaviour of the outer \
         and core materials), linear_creep_tension (linear elastic, permanent stretch due to \
         creep proportional to the creep weather case tension), linear_creep_temperature \
         (linear elastic, permanent stretch due to creep given as a temperature increase)",
    ),
    (
        "creep_temperature_shift",
        "15.0",
        "linear models: the permanent stretch due to creep as a temperature increase, °C",
    ),
    (
        "creep_shift_tension",
        "\"25 kN\"",
        "linear_creep_tension: the creep weather case tension at which the stretch equals the \
         temperature shift (scaled by the tension)",
    ),
    (
        "bimetallic_behavior",
        "\"compression\"",
        "bimetallic wires, above the transition temperature: compression (the outer strands \
         can go into compression, up to max_virtual_compression) or bird_cage (they take no \
         compression)",
    ),
    (
        "max_virtual_compression",
        "\"68947.4 MPa\"",
        "bimetallic_behavior = compression: the largest virtual compressive stress of the outer \
         strands (actual stress × outer area / total area)",
    ),
    (
        "max_length",
        "\"3000 m\"",
        "the longest piece delivered in one length (one drum), a length (m, km, ft…): the bill \
         of materials' drum proposal packs the sections' wires onto drums of this length (a \
         longer wire is split, the joint flagged). Empty: no limit, nothing proposed. Read by \
         no calculation (file version 4)",
    ),
];

const CASE: &[Field] = &[
    ("name", "\"new case\"", "unique name"),
    ("description", "\"\"", "free text"),
    (
        "tags",
        "[\"clearance\"]",
        "for choosing cases (e.g. clearance, loads, stringing)",
    ),
    ("temperature", "\"15 °C\"", "wire temperature"),
    ("ice_thickness", "\"10 mm\"", "radial ice thickness"),
    ("ice_load", "\"15 N/m\"", "or: ice load per length"),
    (
        "ice_load_min",
        "\"15 N/m\"",
        "with an ice load: the least a local ice factor may leave (file version 3)",
    ),
    (
        "ice_density",
        "\"913 kg/m³\"",
        "ice density (wind diameter)",
    ),
    (
        "wind_pressure",
        "\"400 Pa\"",
        "wind pressure on the projected diameter",
    ),
];

const LOAD_CASE: &[Field] = &[
    ("name", "\"new load case\"", "unique name"),
    (
        "description",
        "\"\"",
        "what it stands for (e.g. a code clause)",
    ),
    ("weather", "\"everyday\"", "the weather case, by name"),
    (
        "condition",
        "\"initial\"",
        "the wires' condition: initial, creep, load or max_sag",
    ),
    (
        "vertical",
        "1.0",
        "factor on the vertical load components (weights and the tension's vertical part; \
         a component factor, not one on actions: see the user guide)",
    ),
    (
        "transverse",
        "1.0",
        "factor on the transverse load components (the wind and the tension's angle part; \
         a component factor, not one on actions)",
    ),
    (
        "longitudinal",
        "1.0",
        "factor on the longitudinal load components (the tension's unbalance; a component \
         factor, not one on actions)",
    ),
    (
        "strength",
        "1.0",
        "strength (resistance) factor of the capacity checks",
    ),
    (
        "tags",
        "[\"ULS\"]",
        "for choosing cases (code, limit state…)",
    ),
    (
        "structure",
        "{ wind_pressure = \"700 Pa\", wind_factor = 1.0 }",
        "the wind on the structures' own bodies when it differs from the wires' (file version \
         2; absent: the weather case's pressure and the transverse factor)",
    ),
    (
        "broken",
        "{ section = \"S1\", span = 1 }",
        "a broken wire (file version 3): the section solved with the wire of that span gone, \
         the strings at its ends swung to the spans left (span from 1, or \"every\": each span \
         in turn, the worst kept)",
    ),
];

const LOAD_CASE_BROKEN: &[Field] = &[
    ("section", "\"S1\"", "the section, by id"),
    (
        "span",
        "1",
        "its span broken, from 1; or \"every\": each span in turn, for each structure the \
         largest of each force (and the span giving it)",
    ),
    (
        "set",
        "1",
        "optional: the set of the wire at the span's ends (a check that the span is the wire \
         meant)",
    ),
];

const LOAD_CASE_STRUCTURE: &[Field] = &[
    (
        "wind_pressure",
        "\"700 Pa\"",
        "the wind pressure on the structure bodies (default: the weather case's)",
    ),
    (
        "wind_factor",
        "1.0",
        "the factor on it (default: the transverse factor)",
    ),
];

const LOAD_FILE: &[Field] = &[
    ("format", "\"ohl-load-cases\"", "file format"),
    ("version", "1", "format version"),
    ("name", "\"Load cases\"", "name of the set (e.g. the code)"),
];

const WEATHER_FILE: &[Field] = &[
    ("format", "\"ohl-weather-cases\"", "file format"),
    ("version", "1", "format version"),
    ("name", "\"Weather cases\"", "name of the set"),
];

const PARTS_FILE: &[Field] = &[
    ("format", "\"ohl-parts\"", "file format"),
    ("version", "1", "format version"),
    ("name", "\"Parts\"", "name of the file"),
];

const PART: &[Field] = &[
    (
        "id",
        "\"new-part\"",
        "unique id (also among the assemblies), used by the assemblies and lists (letters, \
         digits, - _ .)",
    ),
    ("description", "\"New part\"", "what it is"),
    (
        "unit",
        "\"pcs\"",
        "what one counts it in: pcs, m, kg, set … (a label: nothing is converted)",
    ),
    (
        "mass",
        "\"0.5 kg\"",
        "mass per unit, in g, kg or t (optional; the bill's mass leaves a part without it out \
         and says so)",
    ),
    (
        "keys",
        "{ erp = \"100234\", supplier = \"S-0001\" }",
        "free keys: the ERP's item number, a supplier's code … (each a column of the exports)",
    ),
];

/// The items of an assembly or a list: what each of them holds.
const PART_ITEMS: Field = (
    "items",
    "[{ part = \"new-part\", quantity = 1 }]",
    "what it holds: each a part or an assembly (part = \"…\" or assembly = \"…\") and how \
     many (quantity, in the part's unit; default 1)",
);

const ASSEMBLY: &[Field] = &[
    (
        "id",
        "\"new-assembly\"",
        "unique id (also among the parts) (letters, digits, - _ .)",
    ),
    ("description", "\"New assembly\"", "what it is"),
    PART_ITEMS,
    ("keys", "{ erp = \"100235\" }", "free keys, as a part's"),
];

const TYPE_PARTS: &[Field] = &[
    (
        "type",
        "\"type-02\"",
        "the structure type's id (as in the structure library)",
    ),
    (
        "extension",
        "\"+3\"",
        "an extension of the type: its items added to the type's own for a structure with it \
         (optional; none: the type's own, for every extension)",
    ),
    PART_ITEMS,
];

const INSULATOR_PARTS: &[Field] = &[
    (
        "id",
        "\"I-220-single\"",
        "the insulator assembly's id, or an inline string's name as the bill of materials \
         names it (string suspension 3.500 m)",
    ),
    PART_ITEMS,
];

const INSULATOR: &[Field] = &[
    ("format", "\"ohl-insulator\"", "file format"),
    ("version", "1", "format version"),
    (
        "id",
        "\"new-insulator\"",
        "unique id, used by structure types and strings",
    ),
    ("name", "\"New insulator\"", "display name"),
    ("kind", "\"suspension\"", "suspension or strain"),
    (
        "legs",
        "2",
        "suspension: 2 = two strings to one clamp (needs half_width; version 3)",
    ),
    ("source", "\"\"", "where the values come from"),
    (
        "length",
        "\"4.5 m\"",
        "attachment point to clamp (two strings: each one's length)",
    ),
    ("weight", "\"1500 N\"", "total weight"),
    (
        "axial_stiffness",
        "\"50 MN\"",
        "axial stiffness of a string",
    ),
    ("wind_area", "\"0.5 m²\"", "projected area for wind"),
    (
        "half_width",
        "\"2 m\"",
        "two strings to one wire point: centre to each one's top",
    ),
    (
        "swing_across",
        "\"blocked\"",
        "free (default) or blocked: whether its shapes turn with the string's swing across (version 4)",
    ),
    (
        "swing_along",
        "\"blocked\"",
        "free (default) or blocked: whether its shapes turn with the swing along (version 4)",
    ),
    (
        "twist",
        "\"blocked\"",
        "free (default: across the conductor) or blocked (the structure's axes): its shapes about the string's axis (version 4)",
    ),
    (
        "strings",
        "2",
        "several strings in one assembly, 1 to 4 (needs spacing; version 4)",
    ),
    (
        "arrangement",
        "\"across\"",
        "several strings: across, along or triangle (three)",
    ),
    (
        "spacing",
        "\"0.45 m\"",
        "several strings: between their axes",
    ),
];

const SHAPE: &[Field] = &[
    ("name", "\"clamp\"", "unique on the assembly"),
    ("kind", "\"sphere\"", "sphere, cylinder, box, cone or torus"),
    (
        "state",
        "\"electrified\"",
        "grounded, electrified or insulated (not a clearance target)",
    ),
    (
        "at_fraction",
        "0.5",
        "its centre along the string from its top: 0 the top, 1 the wire point (or at)",
    ),
    (
        "at",
        "\"0.3 m\"",
        "its centre from the string's top (or at_fraction)",
    ),
    (
        "diameter",
        "\"0.2 m\"",
        "sphere, cylinder; a cone's at its end nearer the top; a torus's outer",
    ),
    ("end_diameter", "\"0 m\"", "a cone's at its other end"),
    (
        "length",
        "\"0.2 m\"",
        "on the string's axis: cylinder, cone, box",
    ),
    ("width", "\"0.2 m\"", "a box's across"),
    ("depth", "\"0.2 m\"", "a box's along"),
    (
        "tube",
        "\"0.05 m\"",
        "a torus's tube diameter (under half its diameter)",
    ),
    (
        "offset_across",
        "\"0.25 m\"",
        "its centre off the axis, across",
    ),
    ("offset_along", "\"0 m\"", "its centre off the axis, along"),
    (
        "shared",
        "true",
        "several strings: one for the assembly, on its axis (a yoke)",
    ),
];

const STRUCTURE: &[Field] = &[
    ("format", "\"ohl-structure\"", "file format"),
    ("version", "1", "format version"),
    (
        "id",
        "\"new-type\"",
        "unique id, used by the line's structures",
    ),
    ("name", "\"New type\"", "display name"),
    ("kind", "\"lattice\"", "lattice, pole, portal or other"),
    (
        "height",
        "\"40 m\"",
        "shaft top for the stick drawing (local z)",
    ),
    (
        "foot",
        "\"-30 m\"",
        "level of the feet in local z (default 0: z = 0 is the ground)",
    ),
    ("source", "\"\"", "where the values come from"),
];

/// The parts of a structure type shown in the line application's fields:
/// its points, wire points and strings (and version 1 attachments). The
/// body and the design (joints, members, sections, materials, generators,
/// pole, extensions, load cases…) are edited in the structure application.
const STRUCTURE_BASICS: &[&str] = &["point", "wire", "string", "attachment"];

const ATTACHMENT: &[Field] = &[
    ("set", "1", "set (cross-arm) number"),
    ("phase", "1", "phase number in the set"),
    ("label", "\"\"", "label"),
    (
        "point",
        "[\"0 m\", \"0 m\", \"30 m\"]",
        "the string's top: across (right looking ahead), along (ahead), up",
    ),
    (
        "insulator",
        "\"\"",
        "insulator assembly id (or give a string)",
    ),
    ("side", "\"ahead\"", "strain: ahead or back"),
    (
        "string",
        "{ length = \"4 m\", weight = \"1000 N\" }",
        "or: the string here (length, weight, top, bottom labels)",
    ),
];

const POINT: &[Field] = &[
    (
        "label",
        "\"A1\"",
        "label, unique among points and wire points",
    ),
    (
        "point",
        "[\"0 m\", \"0 m\", \"30 m\"]",
        "position: across (right looking ahead), along (ahead), up",
    ),
    ("node", "\"\"", "or: at this joint"),
    ("member", "\"\"", "or: along this member…"),
    ("at", "0.5", "…at this fraction from its first joint"),
];

const WIRE: &[Field] = &[
    (
        "label",
        "\"W1\"",
        "label, unique among points and wire points",
    ),
    ("set", "1", "a wire is clamped here"),
    (
        "point",
        "[\"0 m\", \"0 m\", \"26 m\"]",
        "position (default: from its strings)",
    ),
    ("weight", "\"0 N\"", "a counterweight hanging at it"),
];

const STRING: &[Field] = &[
    ("label", "\"S1\"", "label"),
    ("top", "\"A1\"", "its top: a point or a wire point"),
    ("wire", "\"W1\"", "its wire point"),
    ("insulator", "\"\"", "insulator assembly id (or a length)"),
    ("length", "\"4 m\"", "length"),
    ("weight", "\"500 N\"", "weight"),
    (
        "compression",
        "\"0 N\"",
        "compression it may take (none: tension only)",
    ),
    (
        "strain",
        "true",
        "a strain string, lined up with its conductor",
    ),
    ("side", "\"ahead\"", "strain: ahead or back"),
];

const NODE: &[Field] = &[
    ("id", "\"N1\"", "joint id"),
    (
        "point",
        "[\"0 m\", \"0 m\", \"0 m\"]",
        "position in local axes",
    ),
    (
        "support",
        "\"pinned\"",
        "fixed, pinned or the directions held",
    ),
];

const MEMBER: &[Field] = &[
    ("id", "\"M1\"", "member id"),
    ("nodes", "[\"N1\", \"N2\"]", "its two joints"),
    ("section", "\"\"", "section id (a full design)"),
    ("kind", "\"truss\"", "truss, frame or cable"),
    ("k", "1.0", "effective length factor"),
];

const MATERIAL: &[Field] = &[
    ("id", "\"steel\"", "material id"),
    ("elasticity", "\"210 GPa\"", "modulus of elasticity"),
    ("density", "\"7850 kg/m3\"", "density"),
    ("yield", "\"355 MPa\"", "yield strength"),
];

const SECTION: &[Field] = &[
    ("id", "\"L90x9\"", "section id"),
    ("material", "\"steel\"", "material id"),
    ("area", "\"15 cm2\"", "area"),
    ("i_min", "\"50 cm4\"", "smallest second moment (buckling)"),
];

const EXTENSION: &[Field] = &[
    ("name", "\"+3\"", "name of the extension"),
    (
        "dz",
        "\"3 m\"",
        "body lengthened below z = 0: everything above the feet rises",
    ),
];

const BODY: &[Field] = &[(
    "points",
    "[[\"0 m\", \"0 m\", \"0 m\"], [\"0 m\", \"0 m\", \"40 m\"]]",
    "polyline in local axes",
)];

impl LibraryKind {
    /// Every kind (the Libraries menu).
    pub const ALL: [LibraryKind; 6] = [
        LibraryKind::Cables,
        LibraryKind::Insulators,
        LibraryKind::StructureTypes,
        LibraryKind::WeatherCases,
        LibraryKind::LoadCases,
        LibraryKind::Parts,
    ];

    /// The lists of items of a file (its arrays of tables): key, one,
    /// many. The parts library has four, the other several-per-file kinds
    /// one, a kind of one item per file none.
    pub fn lists(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            LibraryKind::Cables => &[("cable", "wire type", "wire types")],
            LibraryKind::WeatherCases | LibraryKind::LoadCases => &[("case", "case", "cases")],
            LibraryKind::Parts => &[
                ("part", "part", "parts"),
                ("assembly", "assembly", "assemblies"),
                ("structure_type", "structure type", "structure types"),
                ("insulator", "insulator", "insulators"),
            ],
            LibraryKind::Insulators | LibraryKind::StructureTypes => &[],
        }
    }

    /// The page and section its page's **… library: user guide ↗** opens
    /// (the library editors' page, a section per kind).
    pub fn help(self) -> (&'static str, &'static str) {
        match self {
            LibraryKind::Cables => ("user-guide/library-editors", "the-wire-library"),
            LibraryKind::Insulators => (
                "user-guide/library-editors",
                "the-insulator-assemblies-library",
            ),
            LibraryKind::StructureTypes => ("user-guide/library-editors", "the-structure-library"),
            LibraryKind::WeatherCases => ("user-guide/library-editors", "the-weather-case-library"),
            LibraryKind::LoadCases => crate::guides::LOAD_CASES,
            LibraryKind::Parts => ("user-guide/library-editors", "the-parts-library"),
        }
    }

    /// Its name in menus: its title and "library" (once).
    pub fn library_name(self) -> String {
        let t = self.title();
        if t.ends_with("library") {
            t.to_owned()
        } else {
            format!("{t} library")
        }
    }

    /// The examples of this kind shipped with the program (where Browse…
    /// starts in an empty library): `libraries/` and the starter template.
    pub fn shipped_examples(self) -> Option<PathBuf> {
        crate::help::shipped(match self {
            LibraryKind::Cables => "libraries/cables",
            LibraryKind::Insulators => "libraries/insulators",
            LibraryKind::StructureTypes => "examples/starter/structures",
            LibraryKind::WeatherCases => "examples/starter/weather",
            LibraryKind::LoadCases => "examples/starter/loadcases",
            LibraryKind::Parts => "libraries/parts",
        })
    }

    /// Title of its page.
    pub fn title(self) -> &'static str {
        match self {
            LibraryKind::Cables => "Wires",
            LibraryKind::Insulators => "Insulator assemblies",
            // All the structures (pylons) the model uses, as a library:
            // each imported or exported as a file.
            LibraryKind::StructureTypes => "Structure library",
            LibraryKind::WeatherCases => "Weather cases",
            LibraryKind::LoadCases => "Load cases",
            LibraryKind::Parts => "Parts",
        }
    }

    /// File extension.
    pub fn extension(self) -> &'static str {
        match self {
            LibraryKind::Cables => ohl_cables::WIRE_FILE_EXTENSION,
            LibraryKind::Insulators => ohl_structures::insulators::INSULATOR_FILE_EXTENSION,
            LibraryKind::StructureTypes => ohl_structures::structures::STRUCTURE_FILE_EXTENSION,
            LibraryKind::WeatherCases => ohl_weather::WEATHER_FILE_EXTENSION,
            LibraryKind::LoadCases => ohl_loads::LOAD_CASE_FILE_EXTENSION,
            LibraryKind::Parts => ohl_bom::parts::PARTS_FILE_EXTENSION,
        }
    }

    /// Several items per file: the array of tables holding them (the
    /// parts library: its first, the parts; [`LibraryKind::lists`]).
    fn items_key(self) -> Option<&'static str> {
        self.lists().first().map(|(k, _, _)| *k)
    }

    /// Fields that can be added to a table at `context` (the array key,
    /// or `""` for the file's top level).
    fn fields(self, context: &str) -> &'static [Field] {
        match (self, context) {
            (LibraryKind::Cables, "cable") => CABLE,
            (LibraryKind::Cables, "outer" | "core") => COMPONENT,
            (LibraryKind::WeatherCases, "case") => CASE,
            (LibraryKind::WeatherCases, "") => WEATHER_FILE,
            (LibraryKind::LoadCases, "case") => LOAD_CASE,
            (LibraryKind::LoadCases, "structure") => LOAD_CASE_STRUCTURE,
            (LibraryKind::LoadCases, "broken") => LOAD_CASE_BROKEN,
            (LibraryKind::LoadCases, "") => LOAD_FILE,
            (LibraryKind::Insulators, "") => INSULATOR,
            (LibraryKind::Insulators, "shape") => SHAPE,
            (LibraryKind::StructureTypes, "") => STRUCTURE,
            (LibraryKind::StructureTypes, "attachment") => ATTACHMENT,
            (LibraryKind::StructureTypes, "extension") => EXTENSION,
            (LibraryKind::StructureTypes, "body") => BODY,
            (LibraryKind::StructureTypes, "point") => POINT,
            (LibraryKind::StructureTypes, "wire") => WIRE,
            (LibraryKind::StructureTypes, "string") => STRING,
            (LibraryKind::StructureTypes, "node") => NODE,
            (LibraryKind::StructureTypes, "member") => MEMBER,
            (LibraryKind::StructureTypes, "material") => MATERIAL,
            (LibraryKind::StructureTypes, "section") => SECTION,
            (LibraryKind::Parts, "") => PARTS_FILE,
            (LibraryKind::Parts, "part") => PART,
            (LibraryKind::Parts, "assembly") => ASSEMBLY,
            (LibraryKind::Parts, "structure_type") => TYPE_PARTS,
            (LibraryKind::Parts, "insulator") => INSULATOR_PARTS,
            _ => &[],
        }
    }

    /// Arrays of tables a table at `context` can get.
    fn arrays(self, context: &str) -> &'static [&'static str] {
        match (self, context) {
            (LibraryKind::StructureTypes, "") => STRUCTURE_BASICS,
            (LibraryKind::Insulators, "") => &["shape"],
            _ => &[],
        }
    }

    /// Whether the top-level array or table `key` is shown in the fields
    /// (a structure type's body and design are edited in the structure
    /// application, not here).
    fn shows(self, context: &str, key: &str) -> bool {
        self != LibraryKind::StructureTypes
            || !context.is_empty()
            || STRUCTURE_BASICS.contains(&key)
    }

    /// Where its files are, as the model uses them.
    pub fn location(self, sources: &Sources) -> PathBuf {
        match self {
            LibraryKind::Cables => crate::model::library_path(sources),
            LibraryKind::Insulators => crate::model::insulators_dir(sources),
            LibraryKind::StructureTypes => crate::model::structures_dir(sources),
            LibraryKind::WeatherCases => sources
                .weather
                .clone()
                .unwrap_or_else(|| crate::model::model_dir(sources)),
            LibraryKind::LoadCases => sources
                .load_cases
                .clone()
                .unwrap_or_else(|| crate::model::model_dir(sources)),
            // The project's own (its working copies), else the files next
            // to the line.
            LibraryKind::Parts => sources
                .parts
                .clone()
                .unwrap_or_else(|| crate::model::model_dir(sources)),
        }
    }

    /// The table of the same entries, where there is one (the insulator
    /// assemblies, the weather cases; the wires, the structure types and
    /// the load cases have none).
    pub fn table(self) -> Option<crate::tables::TableKind> {
        match self {
            LibraryKind::Insulators => Some(crate::tables::TableKind::Insulators),
            LibraryKind::WeatherCases => Some(crate::tables::TableKind::WeatherCases),
            LibraryKind::Cables
            | LibraryKind::StructureTypes
            | LibraryKind::LoadCases
            | LibraryKind::Parts => None,
        }
    }

    /// Its files: the file, or the files of the directory.
    pub fn files(self, sources: &Sources) -> Vec<PathBuf> {
        let at = self.location(sources);
        let dir = if at.is_dir() {
            at.clone()
        } else {
            at.parent().map(Path::to_path_buf).unwrap_or_default()
        };
        let mut out = ohl_core::files::files_with_extension(&dir, self.extension());
        // C3's question 16: the files of the routes' own entries are the
        // engine's (shown as entries per route, not edited as files).
        out.retain(|p| !is_route_entry_file(p));
        if at.is_file() && !out.contains(&at) {
            out.insert(0, at);
        }
        out
    }

    /// The directory new files go to.
    pub fn new_file_dir(self, sources: &Sources) -> PathBuf {
        let at = self.location(sources);
        if at.is_dir() || at.extension().is_none() {
            at
        } else {
            at.parent().map(Path::to_path_buf).unwrap_or_default()
        }
    }

    /// Points `sources` at `path`: the wire library or the weather cases
    /// file itself; the folder of an insulator or structure type file.
    pub fn use_for(self, sources: &mut Sources, path: &Path) {
        let folder = || path.parent().map(Path::to_path_buf);
        match self {
            LibraryKind::Cables => sources.library = Some(path.to_path_buf()),
            LibraryKind::WeatherCases => sources.weather = Some(path.to_path_buf()),
            LibraryKind::LoadCases => sources.load_cases = Some(path.to_path_buf()),
            LibraryKind::Insulators => sources.insulators = folder(),
            LibraryKind::StructureTypes => sources.structures = folder(),
            LibraryKind::Parts => sources.parts = folder(),
        }
    }

    /// Whether the model already reads `path`.
    pub fn in_use(self, sources: &Sources, path: &Path) -> bool {
        let at = self.location(sources);
        at == path || (at.is_dir() && path.parent() == Some(at.as_path()))
    }

    /// The ids of a file's entries (a case's name; none for a text that
    /// does not read).
    fn ids(self, text: &str) -> Vec<String> {
        let Ok(doc) = text.parse::<DocumentMut>() else {
            return Vec::new();
        };
        if self.lists().is_empty() {
            return (doc.get("id").and_then(Item::as_str))
                .map(str::to_owned)
                .into_iter()
                .collect();
        }
        (self.lists().iter())
            .filter_map(|(key, _, _)| doc.get(key)?.as_array_of_tables())
            .flat_map(|a| a.iter().map(label_of))
            .collect()
    }

    /// Checks a file's text with the library's own reader.
    pub fn check(self, path: &Path, text: &str) -> Result<(), String> {
        use ohl_structures::LibraryItem;
        match self {
            LibraryKind::Cables => {
                ohl_cables::Library::check_toml(path, text).map_err(|e| e.to_string())
            }
            LibraryKind::WeatherCases => ohl_weather::WeatherCases::parse(text).map(|_| ()),
            LibraryKind::LoadCases => ohl_loads::LoadCases::parse(text).map(|_| ()),
            LibraryKind::StructureTypes => ohl_structures::StructureType::parse(path, text)
                .map(|_| ())
                .map_err(|e| e.to_string()),
            LibraryKind::Insulators => ohl_structures::InsulatorAssembly::parse(path, text)
                .map(|_| ())
                .map_err(|e| e.to_string()),
            // The file on its own: what its items refer to may be in
            // another file of the library (checked when the bill is made).
            LibraryKind::Parts => ohl_bom::parts::PartsFile::parse(text).map(|_| ()),
        }
    }

    /// A new file's text.
    pub fn template(self, id: &str) -> String {
        match self {
            LibraryKind::Cables => format!(
                "# OpenOHL wire library (.ohlw)\nformat = \"ohl-wire\"\nversion = 1\n\n{}",
                self.item_template(id)
            ),
            LibraryKind::WeatherCases => format!(
                "# OpenOHL weather cases (.ohlwc)\nformat = \"ohl-weather-cases\"\nversion = 1\nname = \"{id}\"\n\n{}",
                self.item_template("everyday")
            ),
            LibraryKind::LoadCases => format!(
                "# OpenOHL load cases (.ohllc)\nformat = \"ohl-load-cases\"\nversion = 1\nname = \"{id}\"\n\n{}",
                self.item_template("everyday")
            ),
            LibraryKind::Insulators => format!(
                "format = \"ohl-insulator\"\nversion = 1\nid = \"{id}\"\nname = \"{id}\"\nkind = \"suspension\"\nlength = \"4.5 m\"\nweight = \"1500 N\"\n"
            ),
            LibraryKind::Parts => format!(
                "# OpenOHL parts library (.ohlparts)\nformat = \"ohl-parts\"\nversion = 1\nname = \"{id}\"\n\n{}",
                self.item_template_of("part", "new-part")
            ),
            LibraryKind::StructureTypes => format!(
                "format = \"ohl-structure\"\nversion = 1\nid = \"{id}\"\nname = \"{id}\"\nkind = \"lattice\"\n\n[[attachment]]\nset = 1\nphase = 1\nlabel = \"\"\npoint = [\"6 m\", \"0 m\", \"30 m\"]\nstring = {{ length = \"4 m\", weight = \"1000 N\" }}\n"
            ),
        }
    }

    /// A new item of list `key` of a several-per-file kind.
    fn item_template_of(self, key: &str, id: &str) -> String {
        match (self, key) {
            (LibraryKind::Parts, "part") => {
                format!("[[part]]\nid = \"{id}\"\ndescription = \"New part\"\nunit = \"pcs\"\n")
            }
            (LibraryKind::Parts, "assembly") => {
                format!("[[assembly]]\nid = \"{id}\"\ndescription = \"New assembly\"\nitems = []\n")
            }
            (LibraryKind::Parts, "structure_type") => {
                format!("[[structure_type]]\ntype = \"{id}\"\nitems = []\n")
            }
            (LibraryKind::Parts, "insulator") => {
                format!("[[insulator]]\nid = \"{id}\"\nitems = []\n")
            }
            _ => self.item_template(id),
        }
    }

    /// A new item of a several-per-file kind.
    fn item_template(self, id: &str) -> String {
        match self {
            LibraryKind::Cables => format!(
                "[[cable]]\nid = \"{id}\"\nname = \"{id}\"\nkind = \"acsr\"\ndiameter = \"28.1 mm\"\nmass_per_length = \"1.63 kg/m\"\nrated_tensile_strength = \"120 kN\"\nouter = {{ area = \"400 mm²\", modulus = \"55 GPa\", thermal_expansion = 23e-6 }}\n"
            ),
            LibraryKind::WeatherCases => {
                format!("[[case]]\nname = \"{id}\"\ntemperature = \"15 °C\"\n")
            }
            LibraryKind::LoadCases => format!(
                "[[case]]\nname = \"{id}\"\nweather = \"everyday\"\ncondition = \"initial\"\nvertical = 1.0\ntransverse = 1.0\nlongitudinal = 1.0\n"
            ),
            _ => String::new(),
        }
    }
}

/// A library page's document: what it is as edited, as text and against
/// the file as read. Apart from the page so that the page cannot change
/// the document without the text kept of it being dropped.
mod edited {
    use std::cell::{Cell, OnceCell};
    use toml_edit::DocumentMut;

    #[cfg(test)]
    thread_local! {
        /// How often this thread wrote a page's document out as text.
        pub static WRITTEN: Cell<usize> = const { Cell::new(0) };
    }

    /// The file's content as edited, and its text as read. The document
    /// as text and whether it differs from the file are asked on every
    /// frame (the tab's title, the page's buttons, the load case form, a
    /// wire's graph; decided 2026-11-10: the whole document was written
    /// out each time): written out once and kept until the document is
    /// changed — which only [`Self::open`], [`Self::replace`],
    /// [`Self::edit`] and [`Self::edit_if`] can do.
    #[derive(Default)]
    pub struct Edited {
        /// The content, as edited (none: no file open, or not TOML).
        doc: Option<DocumentMut>,
        /// The text as read (unsaved changes when different).
        saved: String,
        /// `doc` as text, since its last change.
        text: OnceCell<String>,
        /// Whether `text` differs from `saved`, since either changed.
        dirty: Cell<Option<bool>>,
    }

    impl Edited {
        /// A file read: its document and its text.
        pub fn open(&mut self, doc: DocumentMut, saved: String) {
            self.saved = saved;
            self.replace(Some(doc));
        }

        /// Another document in place of the one edited (none: nothing
        /// open); the text as read stays.
        pub fn replace(&mut self, doc: Option<DocumentMut>) {
            self.doc = doc;
            self.changed();
        }

        /// The file was written with `text`.
        pub fn set_saved(&mut self, text: String) {
            self.saved = text;
            self.dirty.set(None);
        }

        /// The text as read or last written.
        pub fn saved(&self) -> &str {
            &self.saved
        }

        /// The document, to read.
        pub fn doc(&self) -> Option<&DocumentMut> {
            self.doc.as_ref()
        }

        /// The document, to change: what is kept of it is dropped.
        pub fn edit(&mut self) -> Option<&mut DocumentMut> {
            self.changed();
            self.doc.as_mut()
        }

        /// The document handed to an editor shown every frame, which
        /// answers whether it changed it (what the page already checks
        /// the file on): only then is what is kept dropped. Its answer
        /// (false without a document).
        pub fn edit_if(&mut self, editor: impl FnOnce(&mut DocumentMut) -> bool) -> bool {
            let Some(doc) = &mut self.doc else {
                return false;
            };
            let changed = editor(doc);
            if changed {
                self.changed();
            }
            // An editor that changes the document must say so: tests
            // of the pages fail here when one does not.
            #[cfg(test)]
            if let (Some(kept), Some(doc)) = (self.text.get(), &self.doc) {
                assert_eq!(
                    *kept,
                    doc.to_string(),
                    "an editor changed the document and answered that it did not"
                );
            }
            changed
        }

        /// The document as text (none without one).
        pub fn text(&self) -> Option<&str> {
            let doc = self.doc.as_ref()?;
            Some(self.text.get_or_init(|| {
                #[cfg(test)]
                WRITTEN.with(|n| n.set(n.get() + 1));
                doc.to_string()
            }))
        }

        /// Whether the document differs from the file as read (not
        /// without a document).
        pub fn dirty(&self) -> bool {
            if let Some(d) = self.dirty.get() {
                return d;
            }
            let d = self.text().is_some_and(|t| t != self.saved);
            self.dirty.set(Some(d));
            d
        }

        /// The document changed: its text and the answer of
        /// [`Self::dirty`] are worked out again when next asked.
        fn changed(&mut self) {
            self.text = OnceCell::new();
            self.dirty.set(None);
        }
    }
}

/// Why a structure type open in OHL-Structure is not written here.
pub const OPEN_THERE: &str = "the type is open in OHL-Structure: close it there first, then save \
                              here (nothing is written, the changes stay)";

/// An open library page.
pub struct LibraryPage {
    /// Which library.
    pub kind: LibraryKind,
    /// Its files.
    pub files: Vec<PathBuf>,
    /// The file open.
    pub file: Option<PathBuf>,
    /// Its content, as edited and as read.
    edited: edited::Edited,
    /// The item shown (several-per-file kinds).
    item: usize,
    /// The list of the file shown ([`LibraryKind::lists`]: the parts
    /// library's parts, assemblies, structure types or insulators).
    pub list: usize,
    /// Why the file does not read, as edited.
    pub error: Option<String>,
    /// What reads but is worth a look (e.g. curves not starting at zero).
    pub warning: Option<String>,
    /// What happened last (saved, reloaded…).
    pub message: Option<(String, bool)>,
    /// Fields being typed, by path (a number half typed does not parse).
    buffers: HashMap<String, String>,
    /// Structure types: the pylon workspace (instead of the fields).
    pub workspace: crate::type_workspace::Workspace,
    /// A file opened on its own (no model: nothing to use it for).
    pub standalone: bool,
    /// Wires: the temperature of the tension–strain graph, °C (none: the
    /// curves' reference temperature).
    curve_temperature: Option<f64>,
    /// Load cases: the form (decided 2026-11-03), else the file's fields
    /// (expert).
    pub form_on: bool,
    /// Load cases: the form's state.
    pub form: crate::load_case_form::Form,
    /// The route whose library set is listed (O17, C3's question 16;
    /// none: every route's entries of their own).
    pub route_set: Option<String>,
    /// The search above the list of files (decided 2026-12-11).
    pub search_files: String,
    /// The search above the list of a file's items.
    pub search_items: String,
    /// A file picked in the list while the one open has changes not
    /// saved: asked first (save, discard or stay).
    pub pending: Option<PathBuf>,
    /// Save found the file written by another program, or gone: asked
    /// first ([`Self::changed_ui`]).
    changed: Option<NotWritten>,
    /// A new file (true) or one browsed whose name is taken: asked first
    /// ([`Self::taken_ui`]).
    taken: Option<(bool, Box<Waiting>)>,
    /// Structure types: the file is open in OHL-Structure now (told by the
    /// application): not saved here, its own save would meet this one.
    pub open_there: bool,
    /// The weather cases the last save renamed ([`Self::take_renamed`]).
    renamed: std::collections::BTreeMap<String, String>,
    /// Each file's line in the list, read once (a file saved is read
    /// again).
    entries: HashMap<PathBuf, crate::pick_list::Entry>,
    /// What the line worked on reads, with what it was worked out for
    /// (the line's version, the routes worked on, the lines beside).
    uses: Option<(UsesKey, LineUses)>,
}

/// What [`LineUses`] was worked out for.
type UsesKey = (u64, Vec<String>, Vec<(String, u64)>);

/// What the pylon workspace of the structure types page needs from the
/// application.
pub struct PageContext<'a> {
    /// For its 3D view.
    pub rs: Option<&'a eframe::egui_wgpu::RenderState>,
    /// The line its structures are in (none: a file opened alone).
    pub line: Option<&'a ohl_line::Line>,
    /// The insulator assemblies strings may take.
    pub insulators: Option<&'a ohl_structures::InsulatorLibrary>,
    /// The angle that means ahead (the compass).
    pub ahead: f64,
    /// The project's weather cases (the load case form picks from them).
    pub weather: &'a [ohl_weather::WeatherCase],
    /// The structures selected (the load case form's *Add the N
    /// selected*).
    pub selected: &'a [String],
    /// The line's version (the load case form resolves the line again
    /// when it changes).
    pub line_version: u64,
    /// Why the line cannot be changed, if it cannot.
    pub read_only: Option<&'a str>,
    /// The routes worked on (none: every route).
    pub work_routes: Option<&'a std::collections::BTreeSet<String>>,
    /// The project lines shown beside the line worked on (their uses
    /// named in the lists).
    pub other_lines: &'a [crate::model::OtherLine],
}

/// What the page asks of the application.
pub enum PageAction {
    /// A file was saved: read the libraries again.
    Saved(PathBuf),
    /// Use this file (or, for libraries kept one per file, its folder) for
    /// the model.
    UseForModel(PathBuf),
    /// Edit this structure file in the structure application.
    EditInStructureApp(PathBuf),
    /// Rename load case `old` of the project's load case library `new`,
    /// in the structures' sets too, as one command (2026-11-14).
    RenameLoadCase {
        /// Its name now.
        old: String,
        /// Its new name.
        new: String,
    },
    /// Structures made to take a load case and not to, through the case's
    /// own list, as one command (the load case form's *Applies to*,
    /// 2026-11-15).
    GiveCase(crate::load_case_form::Give),
    /// The default load cases' own lists put in the line (the 60 N/m ice
    /// only at or above 1000 m; Add the default cases…, 2026-11-15), as
    /// one command.
    DefaultGroups,
    /// The default weather cases the default load cases name that the
    /// project lacks, added to its weather case file (Add the default
    /// cases…, 2026-11-15): their own change, one undo step.
    DefaultWeather(Vec<String>),
}

/// Whether the model reads `kind` from the project (its working copies).
pub fn in_project(sources: &Sources, kind: LibraryKind) -> bool {
    let at = kind.location(sources);
    at.ancestors().any(|a| {
        a.file_name()
            .is_some_and(|n| n == crate::library_copies::FOLDER)
    })
}

impl LibraryPage {
    /// A page for `kind`, with its first file open.
    pub fn new(kind: LibraryKind, sources: &Sources) -> Self {
        let files = kind.files(sources);
        let mut page = Self {
            kind,
            files,
            file: None,
            edited: Default::default(),
            item: 0,
            list: 0,
            error: None,
            warning: None,
            message: None,
            buffers: HashMap::new(),
            workspace: Default::default(),
            standalone: false,
            curve_temperature: None,
            form_on: true,
            form: Default::default(),
            route_set: None,
            search_files: String::new(),
            search_items: String::new(),
            pending: None,
            changed: None,
            taken: None,
            open_there: false,
            renamed: Default::default(),
            entries: HashMap::new(),
            uses: None,
        };
        let first = match kind {
            LibraryKind::WeatherCases => sources.weather.clone(),
            LibraryKind::LoadCases => sources.load_cases.clone(),
            _ => None,
        }
        .or_else(|| page.files.first().cloned());
        if let Some(f) = first {
            page.open(&f);
        }
        page
    }

    /// Opens `path` (unsaved changes are dropped).
    pub fn open(&mut self, path: &Path) {
        self.buffers.clear();
        self.pending = None;
        self.changed = None;
        // A new pylon: nothing picked, the view fitted to it.
        let on = self.workspace.on;
        self.workspace = Default::default();
        self.workspace.on = on;
        self.item = 0;
        self.message = None;
        match std::fs::read_to_string(path) {
            Ok(text) => match text.parse::<DocumentMut>() {
                Ok(mut doc) => {
                    // Points a structure file places along a member (written
                    // before 2026-10-21): on a joint inserted there, as the
                    // structure reads them (shown as a change not saved).
                    if self.kind == LibraryKind::StructureTypes
                        && let Err(e) =
                            ohl_structure_edit::links::insert_joints_on_members(&mut doc)
                    {
                        self.message = Some((e, true));
                    }
                    self.edited.open(doc, text);
                    self.file = Some(path.to_path_buf());
                    self.check();
                }
                Err(e) => {
                    self.edited.replace(None);
                    self.file = Some(path.to_path_buf());
                    self.error = Some(format!("not TOML: {e}"));
                }
            },
            Err(e) => {
                self.edited.replace(None);
                self.error = Some(format!("{}: {e}", path.display()));
            }
        }
    }

    /// The file's text replaced as if typed (tests).
    #[cfg(test)]
    pub fn replace_text_for_test(&mut self, text: &str) {
        self.edited.replace(Some(text.parse().expect("TOML")));
        self.check();
    }

    /// The text as edited.
    pub fn text(&self) -> Option<String> {
        self.edited.text().map(str::to_owned)
    }

    /// Whether there are unsaved changes (asked every frame, of every
    /// open page: the answer is kept until the content changes,
    /// [`edited::Edited`]).
    pub fn dirty(&self) -> bool {
        self.edited.dirty()
    }

    /// **Edit in the structure application…** asked (on the page or on its
    /// pylon): the file, as saved; with changes here, why not.
    fn edit_in_app(&mut self) -> Option<PageAction> {
        if self.workspace.request != Some(crate::type_workspace::Request::EditInStructureApp) {
            return None;
        }
        self.workspace.request = None;
        if self.dirty() {
            log::info!("structure application: the page has unsaved changes");
            self.message = Some((
                "Save or discard the changes here first: OHL-Structure edits the \
                 file as saved"
                    .into(),
                true,
            ));
            return None;
        }
        let Some(f) = self.file.clone() else {
            self.message = Some(("no structure file open".into(), true));
            return None;
        };
        Some(PageAction::EditInStructureApp(f))
    }

    fn check(&mut self) {
        self.error = match (&self.file, self.edited.text()) {
            (Some(path), Some(text)) => self.kind.check(path, text).err(),
            _ => None,
        };
        // Reads, but worth a look.
        self.warning = match (&self.file, self.edited.text(), self.kind) {
            (Some(path), Some(text), LibraryKind::Cables) if self.error.is_none() => {
                let mut lib = ohl_cables::Library::default();
                lib.add_toml(path, text).ok().and_then(|_| {
                    let w = ohl_cables::mechanics::library_warnings(&lib);
                    (!w.is_empty()).then(|| w.join("\n"))
                })
            }
            _ => None,
        };
    }

    /// Saves the file when it reads. Refused while it is open in
    /// OHL-Structure; where another program wrote in it since it was read
    /// here, or it is gone, asked first ([`Self::changed_ui`]).
    pub fn save(&mut self) -> Result<PathBuf, String> {
        self.save_over(false)
    }

    /// [`Self::save`]; `over`: whatever the file says now.
    fn save_over(&mut self, over: bool) -> Result<PathBuf, String> {
        if self.open_there {
            return Err(OPEN_THERE.into());
        }
        // Weather cases renamed: the file's groups follow at once, what else
        // names them once it is saved ([`Self::take_renamed`]).
        let renamed = match (self.kind, self.edited.text()) {
            (LibraryKind::WeatherCases, Some(text)) => {
                crate::merge_cases::renamed_between(self.edited.saved(), text)
            }
            _ => Default::default(),
        };
        if !renamed.is_empty()
            && let Some(doc) = self.edited.edit()
        {
            crate::merge_cases::rename_groups(doc, &renamed);
        }
        self.raise_load_case_version();
        self.raise_wire_version();
        let (Some(path), Some(text)) = (self.file.clone(), self.text()) else {
            return Err("no file open".into());
        };
        self.kind.check(&path, &text)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        if over {
            ohl_structure_edit::write_whole(&path, text.as_bytes())
                .map_err(|e| format!("{}: {e}", path.display()))?;
        } else if let Err(e) = write_over(&path, self.edited.saved(), &text) {
            let said = format!("not saved: {e}");
            if !matches!(e, NotWritten::Failed(_)) {
                self.changed = Some(e);
            }
            return Err(said);
        }
        self.changed = None;
        self.edited.set_saved(text);
        self.renamed = renamed;
        // Its line in the list read again.
        self.entries.remove(&path);
        Ok(path)
    }

    /// The weather cases the last save renamed (old name → new), once.
    pub fn take_renamed(&mut self) -> std::collections::BTreeMap<String, String> {
        std::mem::take(&mut self.renamed)
    }

    /// A load case file giving the structures' own wind (`[case.structure]`)
    /// is written at version 2, one with a broken wire (`[case.broken]`) at
    /// version 3 (`ohl_loads::LoadCases::written_version`): its `version`
    /// raised when lower.
    fn raise_load_case_version(&mut self) {
        if self.kind != LibraryKind::LoadCases {
            return;
        }
        let Some(text) = self.edited.text() else {
            return;
        };
        let Ok(cases) = ohl_loads::LoadCases::parse(text) else {
            return;
        };
        let want = i64::from(cases.written_version());
        if self.edited.doc().is_some_and(|doc| {
            doc.get("version")
                .and_then(toml_edit::Item::as_integer)
                .is_some_and(|v| v < want)
        }) && let Some(doc) = self.edited.edit()
        {
            let was = doc
                .get("version")
                .and_then(toml_edit::Item::as_integer)
                .unwrap_or(1);
            doc["version"] = toml_edit::value(want);
            // Raised to 7: the bodies' angles from the old convention (0°
            // from the right, towards ahead) to the program's (0° from
            // ahead, 90° from the right): θ = 90° − θ_old (2026-11-15).
            if was < 7 && want >= 7 {
                convert_old_directions(doc);
            }
        }
    }

    /// A wire library one of whose cables gives its `reference_temperature`
    /// is written at version 2, one with a law of creep at elevated
    /// temperature (`hot_creep`) or a gap-type conductor
    /// (`bimetallic_behavior = "gap"`) at version 3, one with a
    /// `max_length` (2026-12-02) at version 4
    /// ([`ohl_cables::WIRE_FILE_VERSION`]): its `version` raised when
    /// lower; without one it keeps its version.
    fn raise_wire_version(&mut self) {
        if self.kind != LibraryKind::Cables {
            return;
        }
        let Some(doc) = self.edited.doc() else {
            return;
        };
        let any = |key: &str| {
            doc.get("cable")
                .and_then(toml_edit::Item::as_array_of_tables)
                .is_some_and(|cables| cables.iter().any(|c| c.contains_key(key)))
        };
        let gap = doc
            .get("cable")
            .and_then(toml_edit::Item::as_array_of_tables)
            .is_some_and(|cables| cables.iter().any(|c| bimetallic_behavior(c) == "gap"));
        let want = if any("max_length") {
            4
        } else if gap || any("hot_creep") {
            3
        } else if any("reference_temperature") {
            2
        } else {
            return;
        };
        if doc
            .get("version")
            .and_then(toml_edit::Item::as_integer)
            .is_some_and(|v| v < want)
            && let Some(doc) = self.edited.edit()
        {
            doc["version"] = toml_edit::value(want);
        }
    }

    /// Creates a new file at `path` (anywhere), from the kind's template,
    /// and opens it: where it is. None: its name is taken, asked first
    /// ([`Self::answer`]).
    pub fn create_at(&mut self, sources: &Sources, path: &Path) -> Result<Option<PathBuf>, String> {
        let path = path.with_extension(self.kind.extension());
        let stem = path
            .file_stem()
            .map_or("new".into(), |s| s.to_string_lossy().into_owned());
        let id: String = stem
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let text = self.kind.template(&id);
        self.kind.check(&path, &text)?;
        // (Both kept: made anew under the free name, which is its id.)
        let files = Brought::new([(path, text.into_bytes())]);
        let place = self.place(sources);
        self.brought(sources, true, Waiting::bring(&place, files, None)?)
    }

    /// A file browsed: in a project, copied into it and opened there (the
    /// copy, to be kept in the project; none: its name is taken, asked
    /// first, [`Self::answer`]); otherwise opened where it is (none).
    pub fn import(&mut self, sources: &Sources, path: &Path) -> Result<Option<PathBuf>, String> {
        if !in_project(sources, self.kind) {
            self.add_file(path);
            return Ok(None);
        }
        let name = path.file_name().ok_or("no file name")?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.kind.check(path, &text)?;
        let to = self.kind.new_file_dir(sources).join(name);
        let files = Brought::new([(to, text.clone().into_bytes())]);
        let only_one = (files.taken().next())
            .and_then(|(there, free)| self.only_one(sources, there, free, &text));
        let place = self.place(sources);
        self.brought(sources, false, Waiting::bring(&place, files, only_one)?)
    }

    /// Where a new file's name may be taken, in the question's words.
    fn place(&self, sources: &Sources) -> String {
        if in_project(sources, self.kind) {
            "the project".into()
        } else {
            "the folder".into()
        }
    }

    /// Why the file `text` cannot be kept at `free` beside the one at
    /// `there`: the model reads both, and an entry of one id is in both.
    fn only_one(&self, sources: &Sources, there: &Path, free: &Path, text: &str) -> Option<String> {
        if !(self.kind.in_use(sources, there) && self.kind.in_use(sources, free)) {
            return None;
        }
        let theirs = self.kind.ids(&std::fs::read_to_string(there).ok()?);
        let mut both = self.kind.ids(text);
        both.retain(|id| theirs.contains(id));
        let first = both.first()?;
        let more = match both.len() - 1 {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        Some(format!(
            "{first}{more} is in both files, and the model reads one entry of an id. Give the \
             new one another id first, or overwrite."
        ))
    }

    /// A new file or one browsed (`new`) written, listed and opened; or
    /// asked about first.
    fn brought(
        &mut self,
        sources: &Sources,
        new: bool,
        outcome: Outcome,
    ) -> Result<Option<PathBuf>, String> {
        let to = match outcome {
            Outcome::Asked(w) => {
                self.taken = Some((new, w));
                return Ok(None);
            }
            Outcome::Written(at) => at.into_iter().next().ok_or("no file")?,
        };
        self.files = self.kind.files(sources);
        self.entries.remove(&to);
        if self.dirty() {
            // (Changed while the question stood: these changes first.)
            if !self.files.contains(&to) {
                self.files.push(to.clone());
            }
            self.pending = Some(to.clone());
        } else {
            self.add_file(&to);
        }
        Ok(Some(to))
    }

    /// The question about a name taken answered: where the file is now
    /// (none: nothing written, or asked again).
    pub fn answer(&mut self, sources: &Sources, answer: Answer) -> Result<Option<PathBuf>, String> {
        let (Some((new, waiting)), Answer::Write(when)) = (self.taken.take(), answer) else {
            return Ok(None);
        };
        if new
            && when == WhenTaken::KeepBoth
            && let Some((_, free)) = waiting.files.taken().next()
        {
            let free = free.to_path_buf();
            return self.create_at(sources, &free);
        }
        self.brought(sources, new, waiting.answered(when)?)
    }

    /// The window of a name taken, while it is asked.
    fn taken_ui(&mut self, ui: &egui::Ui, sources: &Sources) -> Option<PageAction> {
        let (_, waiting) = self.taken.as_ref()?;
        let answer = crate::help::ask_name_taken(ui.ctx(), &waiting.question)?;
        match self.answer(sources, answer) {
            Ok(Some(p)) if in_project(sources, self.kind) => Some(PageAction::Saved(p)),
            Ok(_) => None,
            Err(e) => {
                self.message = Some((e, true));
                None
            }
        }
    }

    /// Opens a file from anywhere (browsed), listing it with the others.
    pub fn add_file(&mut self, path: &Path) {
        if !self.files.iter().any(|f| f == path) {
            self.files.push(path.to_path_buf());
        }
        self.open(path);
    }

    /// The items of a several-per-file kind, as listed: `id — name`, a
    /// fact (a wire's diameter, a weather case's temperature).
    fn items(&self) -> Vec<crate::pick_list::Entry> {
        let Some(key) = self.items_key() else {
            return Vec::new();
        };
        let fact = match (self.kind, key) {
            (LibraryKind::Cables, _) => "diameter",
            (LibraryKind::WeatherCases, _) => "temperature",
            (LibraryKind::Parts, "part") => "unit",
            (LibraryKind::Parts, "structure_type") => "extension",
            (LibraryKind::Parts, _) => "",
            _ => "weather",
        };
        self.edited
            .doc()
            .and_then(|d| d.get(key))
            .and_then(Item::as_array_of_tables)
            .map(|a| a.iter().map(|t| item_entry(t, fact)).collect())
            .unwrap_or_default()
    }

    /// The array of tables of the items listed: the kind's, for the parts
    /// library the list chosen ([`LibraryPage::list`]).
    fn items_key(&self) -> Option<&'static str> {
        let lists = self.kind.lists();
        lists.get(self.list).or(lists.first()).map(|(k, _, _)| *k)
    }

    /// Adds an item (a copy of the one shown with a new id, or the
    /// template).
    fn add_item(&mut self, copy: bool) {
        let Some(key) = self.items_key() else {
            return;
        };
        let Some(doc) = self.edited.edit() else {
            return;
        };
        let taken: Vec<String> = doc
            .get(key)
            .and_then(Item::as_array_of_tables)
            .map(|a| a.iter().map(label_of).collect())
            .unwrap_or_default();
        let id_key = match key {
            "case" => "name",
            "structure_type" => "type",
            _ => "id",
        };
        let mut table = match (copy, doc.get(key).and_then(Item::as_array_of_tables)) {
            (true, Some(a)) if a.get(self.item).is_some() => {
                a.get(self.item).expect("checked").clone()
            }
            _ => self
                .kind
                .item_template_of(key, "new")
                .parse::<DocumentMut>()
                .ok()
                .and_then(|d| d.get(key)?.as_array_of_tables()?.get(0).cloned())
                .unwrap_or_default(),
        };
        let like = table
            .get(id_key)
            .and_then(Item::as_str)
            .unwrap_or("new")
            .to_owned();
        let id = crate::editors::next_id(taken.iter().map(String::as_str), &like);
        table.insert(id_key, toml_edit::value(id));
        if doc.get(key).and_then(Item::as_array_of_tables).is_none() {
            doc.insert(key, Item::ArrayOfTables(ArrayOfTables::new()));
        }
        let a = doc
            .get_mut(key)
            .and_then(Item::as_array_of_tables_mut)
            .expect("inserted");
        a.push(table);
        self.item = a.len() - 1;
        self.buffers.clear();
        self.check();
    }

    fn remove_item(&mut self) {
        let Some(key) = self.items_key() else {
            return;
        };
        if let Some(a) = self
            .edited
            .edit()
            .and_then(|d| d.get_mut(key))
            .and_then(Item::as_array_of_tables_mut)
            && self.item < a.len()
        {
            a.remove(self.item);
            self.item = self.item.saturating_sub(1);
        }
        self.buffers.clear();
        self.check();
    }

    /// The page: the file picked (a drop-down with a search, decided
    /// 2026-12-11), its buttons, what the model reads, its fields.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        sources: &Sources,
        cx: PageContext<'_>,
    ) -> Option<PageAction> {
        self.refresh_uses(&cx);
        self.page_ui(ui, sources, cx)
    }

    /// [`LineUses`] worked out again when the line, the routes worked on or
    /// the lines beside changed (none without a line: every entry listed).
    fn refresh_uses(&mut self, cx: &PageContext<'_>) {
        let Some(line) = cx.line else {
            self.uses = None;
            return;
        };
        let key: UsesKey = (
            cx.line_version,
            cx.work_routes
                .map(|w| w.iter().cloned().collect())
                .unwrap_or_default(),
            cx.other_lines
                .iter()
                .map(|o| (o.name.clone(), o.serial))
                .collect(),
        );
        if self.uses.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let others: Vec<(&str, &ohl_line::Line)> = cx
            .other_lines
            .iter()
            .map(|o| (o.name.as_str(), &*o.line))
            .collect();
        self.uses = Some((key, LineUses::of(line, cx.work_routes, &others)));
    }

    /// Who reads `id` when the line worked on does not (none: it does, or
    /// no line).
    fn other_use(&self, id: &str) -> Option<String> {
        let (_, uses) = self.uses.as_ref()?;
        uses.other(self.kind, id)
    }

    /// Each file's line in the list: for a kind of one entry per file its
    /// `id — name` and a fact or two, else the file's name and its count
    /// of items; the file the model reads said; a file of an entry the
    /// line worked on does not read marked so.
    pub(crate) fn file_entries(&mut self, sources: &Sources) -> Vec<crate::pick_list::Entry> {
        let kind = self.kind;
        let several = kind.items_key().is_some();
        let files = self.files.clone();
        files
            .iter()
            .map(|f| {
                let mut e = self
                    .entries
                    .entry(f.clone())
                    .or_insert_with(|| file_entry(kind, f))
                    .clone();
                if several && !self.standalone && kind.in_use(sources, f) {
                    e.detail = if e.detail.is_empty() {
                        "read by the model".into()
                    } else {
                        format!("{}, read by the model", e.detail)
                    };
                }
                e.marked = self.file.as_deref() == Some(f.as_path()) && self.dirty();
                if !several && !e.id.is_empty() {
                    e.other = self.other_use(&e.id);
                }
                e
            })
            .collect()
    }

    /// The words of the file list.
    fn file_words(&self) -> crate::pick_list::Words {
        let (one, many) = match self.kind {
            LibraryKind::Cables => ("wire file", "wire files"),
            LibraryKind::Insulators => ("assembly", "assemblies"),
            LibraryKind::StructureTypes => ("structure type", "structure types"),
            LibraryKind::WeatherCases => ("weather case file", "weather case files"),
            LibraryKind::LoadCases => ("load case file", "load case files"),
            LibraryKind::Parts => ("parts file", "parts files"),
        };
        crate::pick_list::Words { one, many }
    }

    /// A file picked in a list: opened, or asked first when the one open
    /// has changes not saved.
    pub(crate) fn pick_file(&mut self, k: usize) {
        let Some(f) = self.files.get(k).cloned() else {
            return;
        };
        if self.file.as_ref() == Some(&f) {
            return;
        }
        if self.dirty() {
            self.pending = Some(f);
        } else {
            self.open(&f);
        }
    }

    /// The file picker: a drop-down with the search at its top (decided
    /// 2026-12-11: "okay just add the serach bar for the assemblies").
    fn files_picker(&mut self, ui: &mut egui::Ui, sources: &Sources) {
        let entries = self.file_entries(sources);
        let picked = self
            .file
            .as_ref()
            .and_then(|f| self.files.iter().position(|x| x == f));
        let shown = picked
            .and_then(|k| entries.get(k))
            .map_or("choose a file…".to_owned(), |e| e.label.clone());
        let words = self.file_words();
        if let Some(k) = crate::pick_list::picker(
            ui,
            ("library-files", self.kind),
            &mut self.search_files,
            words,
            &entries,
            picked,
            &shown,
        ) {
            self.pick_file(k);
        }
    }

    /// Another file picked while the one open has changes not saved: save
    /// them first, discard them, or stay.
    fn pending_ui(&mut self, ui: &mut egui::Ui) -> Option<PageAction> {
        let mut action = None;
        let name = |p: &Path| {
            p.file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned())
        };
        if let Some(to) = self.pending.clone() {
            let open = self.file.as_deref().map_or(String::new(), name);
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("The changes to {open} are not saved."),
            );
            ui.horizontal_wrapped(|ui| {
                let other = name(&to);
                if ui
                    .add_enabled(
                        self.error.is_none(),
                        egui::Button::new(format!("Save, then open {other}")),
                    )
                    .on_disabled_hover_text("The file does not read: see the error")
                    .clicked()
                {
                    match self.save() {
                        Ok(p) => {
                            action = Some(PageAction::Saved(p));
                            self.open(&to);
                        }
                        Err(e) => self.message = Some((e, true)),
                    }
                }
                if ui
                    .button("Discard them")
                    .on_hover_text(format!("The changes dropped, {other} opened"))
                    .clicked()
                {
                    self.open(&to);
                }
                if ui
                    .button("Stay")
                    .on_hover_text(format!("{open} stays open with its changes"))
                    .clicked()
                {
                    self.pending = None;
                }
            });
            ui.separator();
        }
        action
    }

    /// Save found another text in the file than the one read here, or no
    /// file: overwrite it, take what it says, keep a copy of what is here,
    /// or nothing.
    fn changed_ui(&mut self, ui: &mut egui::Ui) -> Option<PageAction> {
        let gone = match self.changed {
            Some(NotWritten::Changed(_)) => false,
            Some(NotWritten::Gone) => true,
            _ => return None,
        };
        let file = self.file.clone()?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let mut action = None;
        ui.colored_label(
            ui.visuals().warn_fg_color,
            if gone {
                format!("{name} is not there any more, or cannot be read. Write it anew?")
            } else {
                format!(
                    "{name} was written by another program since it was read here. \
                     Overwriting it loses what was written there."
                )
            },
        );
        ui.horizontal_wrapped(|ui| {
            let over = if gone { "Write it anew" } else { "Overwrite" };
            if ui.button(over).clicked() {
                match self.save_over(true) {
                    Ok(p) => {
                        action = Some(PageAction::Saved(p));
                        if let Some(next) = self.pending.take() {
                            self.open(&next);
                        }
                    }
                    Err(e) => self.message = Some((e, true)),
                }
            }
            if !gone
                && ui
                    .button("Take the file's")
                    .on_hover_text("What the file says now; the changes here are dropped")
                    .clicked()
            {
                self.open(&file);
            }
            if ui
                .button("Save a copy…")
                .on_hover_text("Writes what is here into another file; this question stays")
                .clicked()
                && let Some(text) = self.text()
                && let Some(to) = rfd::FileDialog::new()
                    .add_filter(self.kind.title(), &[self.kind.extension()])
                    .set_file_name(&*name)
                    .save_file()
            {
                self.message = Some(
                    match ohl_structure_edit::write_whole(&to, text.as_bytes()) {
                        Ok(()) => (format!("written to {}", to.display()), false),
                        Err(e) => (format!("{}: {e}", to.display()), true),
                    },
                );
            }
            if ui
                .button("Cancel")
                .on_hover_text("Nothing is written; the changes stay here, not saved")
                .clicked()
            {
                self.changed = None;
            }
        });
        ui.separator();
        action
    }

    /// The file open: its buttons, what the model reads, its fields.
    fn page_ui(
        &mut self,
        ui: &mut egui::Ui,
        sources: &Sources,
        cx: PageContext<'_>,
    ) -> Option<PageAction> {
        let mut action = self.pending_ui(ui);
        action = self.changed_ui(ui).or(action);
        action = self.taken_ui(ui, sources).or(action);
        let kind = self.kind;
        ui.horizontal_wrapped(|ui| {
            if let Some(said) = crate::help::guide_button(ui, &kind.library_name(), kind.help()) {
                self.message = Some(said);
            }
            ui.separator();
            self.files_picker(ui, sources);
            let dirty = self.dirty();
            let can_save = dirty && self.error.is_none();
            if ui
                .add_enabled(can_save, egui::Button::new("Save"))
                .on_disabled_hover_text(if dirty {
                    "The file does not read: see the error"
                } else {
                    "No changes"
                })
                .clicked()
            {
                match self.save() {
                    Ok(p) => action = Some(PageAction::Saved(p)),
                    Err(e) => self.message = Some((e, true)),
                }
            }
            if dirty
                && ui.button("Discard").clicked()
                && let Some(f) = self.file.clone()
            {
                self.open(&f);
            }
            if dirty {
                ui.colored_label(ui.visuals().warn_fg_color, "* unsaved");
            }
            ui.separator();
            let filter = (kind.title(), vec![kind.extension().to_owned()]);
            let start = kind.new_file_dir(sources);
            // An empty library: browsing starts at the examples shipped
            // with the program.
            let browse_from = if self.files.is_empty() {
                kind.shipped_examples().unwrap_or_else(|| start.clone())
            } else {
                start.clone()
            };
            let mut open_from = None;
            if ui
                .add_enabled(!dirty, egui::Button::new("Browse…"))
                .on_hover_text(format!(
                    "Open a .{} file from anywhere on the computer (an empty library: from \
                     the examples shipped with OpenOHL, invented or typical values)",
                    kind.extension()
                ))
                .clicked()
            {
                open_from = Some(browse_from);
            }
            if let Some(shipped) = kind.shipped_examples()
                && !self.files.is_empty()
                && ui
                    .add_enabled(!dirty, egui::Button::new("Browse shipped…"))
                    .on_hover_text(
                        "Open one of the files shipped with OpenOHL, to start from (in a \
                         project: copied into it). Compare its values with the data sheet of \
                         what you buy",
                    )
                    .clicked()
            {
                open_from = Some(shipped);
            }
            if let Some(from) = open_from
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter(filter.0, &filter.1)
                    .set_directory(&from)
                    .pick_file()
            {
                match self.import(sources, &p) {
                    Ok(Some(copy)) => action = Some(PageAction::Saved(copy)),
                    Ok(None) => {}
                    Err(e) => self.message = Some((e, true)),
                }
            }
            if ui
                .add_enabled(!dirty, egui::Button::new("New file…"))
                .on_hover_text("Create a file (where you choose) from a template")
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter(filter.0, &filter.1)
                    .set_directory(&start)
                    .set_file_name(format!("new.{}", kind.extension()))
                    .save_file()
            {
                let chosen = p.clone();
                // In a project: the file goes into the project (its name).
                let at = match (in_project(sources, kind), p.file_name()) {
                    (true, Some(name)) => start.join(name),
                    _ => p,
                };
                let mut made = self.create_at(sources, &at);
                // (Asked by the file dialog already: the very file chosen.)
                if matches!(made, Ok(None)) && at.with_extension(kind.extension()) == chosen {
                    made = self.answer(sources, Answer::Write(WhenTaken::Overwrite));
                }
                match made {
                    Ok(Some(p)) if in_project(sources, kind) => {
                        action = Some(PageAction::Saved(p));
                    }
                    Ok(_) => {}
                    Err(e) => self.message = Some((e, true)),
                }
            }
            if let (Some(f), false) = (self.file.clone(), dirty)
                && ui
                    .button("Export…")
                    .on_hover_text("Write a copy of this file where you choose (to share it)")
                    .clicked()
                && let Some(to) = rfd::FileDialog::new()
                    .add_filter(filter.0, &filter.1)
                    .set_file_name(
                        f.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                    )
                    .save_file()
            {
                self.message = Some(match std::fs::copy(&f, &to) {
                    Ok(_) => (format!("written to {}", to.display()), false),
                    Err(e) => (format!("{}: {e}", to.display()), true),
                });
            }
            if let Some(table) = kind.table()
                && !self.standalone
                && ui
                    .button(format!("{} table…", table.title()))
                    .on_hover_text(format!(
                        "Opens the {} table: every entry the model reads, one row each, \
                         edited as a table",
                        table.title().to_lowercase()
                    ))
                    .clicked()
            {
                crate::menu::request_page(ui.ctx(), crate::app::Tab::Table(table));
            }
            if let Some(f) = &self.file
                && !self.standalone
                && !kind.in_use(sources, f)
                && !dirty
                && ui
                    .button("Use for the model")
                    .on_hover_text(match kind {
                        LibraryKind::Cables => "Read the model's wires from this file",
                        LibraryKind::WeatherCases => "Solve the model in these weather cases",
                        LibraryKind::LoadCases => "Compute the structure loads in these load cases",
                        LibraryKind::Insulators => {
                            "Read the insulator assemblies from this file's folder"
                        }
                        LibraryKind::StructureTypes => {
                            "Read the structure types from this file's folder"
                        }
                        LibraryKind::Parts => "Read the parts from this file's folder",
                    })
                    .clicked()
            {
                action = Some(PageAction::UseForModel(f.clone()));
            }
        });
        ui.label(
            egui::RichText::new(format!(
                "{}: {} — values with their units, e.g. \"28.1 mm\"; the file is checked as you type",
                if self.standalone { "the folder" } else { "the model reads" },
                if in_project(sources, kind) {
                    "the project's own files (kept in the project; Export… to share one)".to_owned()
                } else {
                    kind.location(sources).display().to_string()
                }
            ))
            .small()
            .weak(),
        );
        if let Some(line) = cx.line {
            route_sets_ui(ui, kind, line, cx.work_routes, &mut self.route_set);
        }
        let form = kind == LibraryKind::LoadCases && self.form_on;
        if let Some(e) = &self.error
            && !form
        {
            crate::menu::error_label(ui, egui::RichText::new(e).small());
        }
        if let Some(w) = &self.warning {
            let colour = crate::check_help::note_colour(ui, w);
            ui.colored_label(colour, egui::RichText::new(w).small());
        }
        if let Some((m, error)) = &self.message {
            let t = egui::RichText::new(m).small();
            if *error {
                crate::menu::error_label(ui, t);
            } else {
                ui.colored_label(crate::menu::ok_color(ui), t);
            }
        }
        ui.separator();
        if self.edited.doc().is_none() {
            if self.files.is_empty() {
                ui.label(format!(
                    "The {} is empty.",
                    kind.library_name().to_lowercase()
                ));
                ui.label(
                    egui::RichText::new(
                        "Browse… for a file (it starts at the examples shipped with OpenOHL: \
                         invented or typical values, not for design), or New file… from a \
                         template.",
                    )
                    .small()
                    .weak(),
                );
            } else {
                ui.label("No file open: choose one above.");
            }
            return action;
        }
        let mut changed = false;
        if kind == LibraryKind::LoadCases {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.form_on, true, "Form")
                    .on_hover_text(
                        "Each case in plain sections: its weather, the wires removed or broken, \
                         the wind, ice and snow on the structures, its factors",
                    );
                ui.selectable_value(&mut self.form_on, false, "Fields (expert)")
                    .on_hover_text(
                        "The file's fields as they are written (comments kept); the form \
                         rewrites the file with OpenOHL's writer (comments not kept)",
                    );
            });
            if self.form_on {
                self.form.sync(self.edited.text().unwrap_or_default());
                let known = sources
                    .load_cases
                    .as_deref()
                    .and_then(|p| crate::load_case_sets::names_in(p).ok());
                let fcx = crate::load_case_form::FormContext {
                    weather: cx.weather,
                    line: cx.line,
                    project: cx.line.is_some() && in_project(sources, LibraryKind::LoadCases),
                    dirty: self.dirty(),
                    in_use: self
                        .file
                        .as_deref()
                        .is_some_and(|f| kind.in_use(sources, f)),
                    known: known.as_deref(),
                    selected: cx.selected,
                    line_version: cx.line_version,
                    work_routes: cx.work_routes,
                    read_only: cx.read_only,
                };
                if let Some(t) = crate::load_case_form::ui(
                    ui,
                    &mut self.form,
                    &mut self.item,
                    &fcx,
                    self.error.as_deref(),
                ) && let Ok(doc) = t.parse::<DocumentMut>()
                {
                    self.edited.replace(Some(doc));
                    self.buffers.clear();
                    self.message = None;
                    self.check();
                }
                if let Some((old, new)) = self.form.rename.take() {
                    return Some(PageAction::RenameLoadCase { old, new });
                }
                if let Some(give) = self.form.give.take() {
                    return Some(PageAction::GiveCase(give));
                }
                if std::mem::take(&mut self.form.default_groups) {
                    return Some(PageAction::DefaultGroups);
                }
                // (The next frame when the groups went first.)
                if !self.form.default_weather.is_empty() {
                    return Some(PageAction::DefaultWeather(std::mem::take(
                        &mut self.form.default_weather,
                    )));
                }
                return action;
            }
        }
        if kind == LibraryKind::StructureTypes {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.workspace.on, false, "Fields")
                    .on_hover_text("The file's fields: its name, points, wire points and strings");
                ui.selectable_value(&mut self.workspace.on, true, "Structure")
                    .on_hover_text(
                        "The structure in its own axes: tables of its attachment points, \
                         strings, wire points and sets on the left, the structure in 3D on the right",
                    );
                ui.separator();
                let dirty = self.dirty();
                if !self.workspace.on
                    && ui
                        .add_enabled(
                            !dirty,
                            egui::Button::new(crate::type_workspace::EDIT_IN_APP),
                        )
                        .on_hover_text(
                            "Open this structure in OHL-Structure (its own \
                             window: the body and the design); saved there, the line follows. \
                             The type alone, without loads: for a placed structure's loads use \
                             Open in OHL-Structure… on that structure (Properties, Structures \
                             table)",
                        )
                        .on_disabled_hover_text("Save or discard the changes here first")
                        .clicked()
                {
                    self.workspace.request =
                        Some(crate::type_workspace::Request::EditInStructureApp);
                }
            });
            action = action.or(self.edit_in_app());
            if self.workspace.on {
                let id = self.workspace.shown().map(|t| t.id.clone());
                let used_by = cx.line.map(|l| {
                    l.structures
                        .iter()
                        .filter(|s| s.structure_type.is_some() && s.structure_type == id)
                        .count()
                });
                let none = ohl_structures::InsulatorLibrary::default();
                let insulators = cx.insulators.unwrap_or(&none);
                if self.workspace.ahead != cx.ahead {
                    self.workspace.ahead = cx.ahead;
                    self.workspace.redraw();
                }
                let note = match used_by {
                    None => "opened alone (no line)".to_owned(),
                    Some(0) => "used by no structure of the line".to_owned(),
                    Some(1) => "used by 1 structure of the line (it follows when saved)".to_owned(),
                    Some(n) => {
                        format!("used by {n} structures of the line (they follow when saved)")
                    }
                };
                let workspace = &mut self.workspace;
                if self
                    .edited
                    .edit_if(|doc| workspace.ui(ui, doc, cx.rs, insulators, &note))
                {
                    self.buffers.clear();
                    self.check();
                }
                return action.or(self.edit_in_app());
            }
        }
        match self.items_key() {
            Some(key) => {
                let items = self.items();
                egui::Panel::left(egui::Id::new(("library-items", kind)))
                    .resizable(true)
                    .default_size(200.0)
                    .show(ui, |ui| {
                        // The parts library's lists (2026-12-13): one
                        // shown at a time, each with its own search.
                        let lists = kind.lists();
                        if lists.len() > 1 {
                            ui.horizontal_wrapped(|ui| {
                                for (k, (_, _, many)) in lists.iter().enumerate() {
                                    if ui
                                        .selectable_label(self.list == k, capitalised(many))
                                        .clicked()
                                        && self.list != k
                                    {
                                        self.list = k;
                                        self.item = 0;
                                        self.search_items.clear();
                                        self.buffers.clear();
                                    }
                                }
                            });
                            ui.separator();
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Add").clicked() {
                                self.add_item(false);
                            }
                            if ui.button("Duplicate").clicked() {
                                self.add_item(true);
                            }
                            if ui.button("Delete").clicked() {
                                self.remove_item();
                            }
                        });
                        let (one, many) = lists
                            .get(self.list)
                            .map_or(("item", "items"), |(_, one, many)| (*one, *many));
                        let entries: Vec<crate::pick_list::Entry> = items
                            .iter()
                            .map(|it| crate::pick_list::Entry {
                                other: if kind == LibraryKind::Cables {
                                    self.other_use(&it.id)
                                } else {
                                    None
                                },
                                ..it.clone()
                            })
                            .collect();
                        // The list below the file's own fields gets what
                        // is left: at most two thirds here.
                        let height = if kind.fields("").is_empty() {
                            ui.available_height()
                        } else {
                            ui.available_height() * 0.66
                        };
                        ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                            if let Some(k) = crate::pick_list::show(
                                ui,
                                ("library-items", kind),
                                &mut self.search_items,
                                crate::pick_list::Words { one, many },
                                &entries,
                                Some(self.item),
                            ) {
                                self.item = k;
                                self.buffers.clear();
                            }
                        });
                        // The file's own fields (name of a set of cases…).
                        if !kind.fields("").is_empty() {
                            ui.separator();
                            let buffers = &mut self.buffers;
                            changed |= self.edited.edit_if(|doc| {
                                table_ui(
                                    ui,
                                    kind,
                                    doc.as_table_mut(),
                                    "",
                                    "file",
                                    buffers,
                                    true,
                                    None,
                                )
                            });
                        }
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                        let mut wire = None;
                        let (item, buffers) = (self.item, &mut self.buffers);
                        changed |= self.edited.edit_if(|doc| {
                            let Some(t) = doc
                                .get_mut(key)
                                .and_then(Item::as_array_of_tables_mut)
                                .and_then(|a| a.get_mut(item))
                            else {
                                return false;
                            };
                            let changed = table_ui(
                                ui,
                                kind,
                                t,
                                key,
                                &format!("{key}{item}"),
                                buffers,
                                false,
                                None,
                            );
                            if kind == LibraryKind::Cables {
                                wire = Some(label_of(t));
                            }
                            changed
                        });
                        // A wire's tension against its strain (decided
                        // 2026-11-01), from the file as edited.
                        if let Some(id) = wire {
                            ui.separator();
                            curves_ui(
                                ui,
                                self.edited.text().unwrap_or_default(),
                                &id,
                                &mut self.curve_temperature,
                            );
                        }
                    });
                });
            }
            None => {
                egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                    let buffers = &mut self.buffers;
                    changed |= self.edited.edit_if(|doc| {
                        table_ui(ui, kind, doc.as_table_mut(), "", "", buffers, false, None)
                    });
                });
            }
        }
        if changed {
            self.message = None;
            self.check();
        }
        action
    }
}

/// Wire type `id`'s tension–strain graph from the library file `text` as
/// edited, at a temperature (none: its curves' reference); why not when
/// it does not read.
fn curves_ui(ui: &mut egui::Ui, text: &str, id: &str, temperature: &mut Option<f64>) {
    ui.label(egui::RichText::new("Tension against strain").strong());
    let mut lib = ohl_cables::Library::default();
    let read = lib
        .add_toml(std::path::Path::new("edited"), text)
        .map_err(|e| e.to_string())
        .and_then(|()| {
            lib.get(id).cloned().ok_or_else(|| {
                lib.skipped()
                    .iter()
                    .find(|s| s.id.as_deref() == Some(id))
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("wire type {id} does not read"))
            })
        });
    let cable = match read {
        Ok(c) => c,
        Err(e) => {
            ui.label(
                egui::RichText::new(format!("not drawn: {e}"))
                    .small()
                    .weak(),
            );
            return;
        }
    };
    let reference = ohl_cables::mechanics::Mechanics::from_cable(&cable)
        .map(|m| m.reference_temperature().celsius())
        .unwrap_or(20.0);
    let mut t = temperature.unwrap_or(reference);
    ui.horizontal(|ui| {
        ui.label("at");
        if crate::style::field(
            ui,
            egui::DragValue::new(&mut t)
                .range(-60.0..=250.0)
                .speed(1.0)
                .suffix(" °C"),
        )
        .changed()
        {
            *temperature = Some(t);
        }
        if temperature.is_some() && ui.small_button("reference").clicked() {
            *temperature = None;
        }
    });
    match crate::wire_curves::curves(
        &cable,
        ohl_core::units::Temperature::from_celsius(temperature.unwrap_or(reference)),
        &[],
    ) {
        Ok(c) => crate::wire_curves::plot(ui, &c),
        Err(e) => {
            ui.label(
                egui::RichText::new(format!("not drawn: {e}"))
                    .small()
                    .weak(),
            );
        }
    }
    ui.label(
        egui::RichText::new(
            "The initial curve (as strung), the creep curve where the wire has one; the final \
             lines after creep and after load depend on the line (a span's properties show \
             them). Total strain: the thermal expansion from the curves' reference temperature \
             included.",
        )
        .small()
        .weak(),
    );
}

/// An item's label: its id or name.
fn label_of(t: &Table) -> String {
    ["id", "name", "type"]
        .iter()
        .find_map(|k| t.get(k).and_then(Item::as_str))
        .unwrap_or("(no id)")
        .to_owned()
}

/// `parts` → `Parts`.
fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// An item's line in its list: `id — name` (or the one given), its id,
/// the value of `fact` as written.
fn item_entry(t: &Table, fact: &str) -> crate::pick_list::Entry {
    let s = |k: &str| t.get(k).and_then(Item::as_str).map(str::to_owned);
    let id = label_of(t);
    let label = match (s("id"), s("name").or_else(|| s("description"))) {
        (Some(i), Some(n)) if i != n => format!("{i} — {n}"),
        _ => id.clone(),
    };
    crate::pick_list::Entry {
        label,
        detail: t
            .get(fact)
            .and_then(Item::as_value)
            .map(repr)
            .unwrap_or_default(),
        id,
        ..Default::default()
    }
}

/// A library file's line in the list of files, read from the file: for an
/// insulator assembly or a structure type its `id — name` and a fact or
/// two (its kind and length; its count of attachment points), else the
/// file's name and its count of items. A file that does not read says so.
fn file_entry(kind: LibraryKind, path: &Path) -> crate::pick_list::Entry {
    let file = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let hover = path.display().to_string();
    let doc = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| t.parse::<DocumentMut>().ok());
    let Some(doc) = doc else {
        return crate::pick_list::Entry {
            label: file,
            detail: "does not read".into(),
            hover,
            ..Default::default()
        };
    };
    let s = |k: &str| doc.get(k).and_then(Item::as_str).map(str::to_owned);
    match kind.items_key() {
        Some(key) => {
            let n = doc
                .get(key)
                .and_then(Item::as_array_of_tables)
                .map_or(0, ArrayOfTables::len);
            let what = match kind {
                LibraryKind::Cables => ("wire type", "wire types"),
                _ => ("case", "cases"),
            };
            crate::pick_list::Entry {
                label: file,
                detail: format!("{n} {}", if n == 1 { what.0 } else { what.1 }),
                hover,
                ..Default::default()
            }
        }
        None => {
            let id = s("id").unwrap_or_default();
            let label = match (id.is_empty(), s("name")) {
                (true, _) => file.clone(),
                (false, Some(n)) if n != id => format!("{id} — {n}"),
                (false, _) => id.clone(),
            };
            let detail = match kind {
                LibraryKind::Insulators => [s("kind"), s("length")]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => {
                    let n = doc
                        .get("point")
                        .and_then(Item::as_array_of_tables)
                        .map_or(0, ArrayOfTables::len);
                    format!("{n} attachment point{}", if n == 1 { "" } else { "s" })
                }
            };
            crate::pick_list::Entry {
                label,
                detail,
                hover: format!("{hover}\n{file}"),
                id,
                ..Default::default()
            }
        }
    }
}

/// A value as typed (no surrounding spaces or comments).
fn repr(v: &Value) -> String {
    let mut c = v.clone();
    c.decor_mut().clear();
    // A list written over several lines shown on one: a field is one line
    // (its line breaks were drawn as boxes).
    if let Some(a) = c.as_array_mut() {
        a.fmt();
    }
    c.to_string()
}

/// The cable models (`model` of a cable): key, name in the list.
pub const CABLE_MODELS: [(&str, &str); 3] = [
    (
        "nonlinear",
        "Nonlinear (polynomials for the initial and creep behaviour of the outer and core materials)",
    ),
    (
        "linear_creep_tension",
        "Linear elastic, permanent stretch due to creep proportional to the creep weather case tension",
    ),
    (
        "linear_creep_temperature",
        "Linear elastic, permanent stretch due to creep given as a temperature increase",
    ),
];

/// Example curves of a core (steel-like, on the total area; the creep
/// curve as the initial one: no creep): to be replaced by the cable's
/// data.
const CORE_CURVES: &str = "{ stress_unit = \"MPa\", strain = \"percent\", basis = \"total\", initial = [0.0, 250.0, 0.0, 0.0, 0.0], creep = [0.0, 250.0, 0.0, 0.0, 0.0], final_modulus = 250.0, reference_temperature = \"20 °C\" }";

/// The bimetallic options (`bimetallic_behavior` of a cable): key (empty:
/// not given, the line's choice), name.
pub const BIMETALLIC_BEHAVIORS: [(&str, &str); 4] = [
    (
        "",
        "The line's choice (Project › Criteria › Bimetallic conductor model)",
    ),
    (
        "bird_cage",
        "Outer strands do not take compression at high temperature (bird cage)",
    ),
    (
        "compression",
        "Outer strands can go into compression at high temperature",
    ),
    (
        "gap",
        "Gap type: the knee point is the stringing temperature of each section; above it the \
         core alone. Smaller hot sags; valid only for conductors installed on the core. No \
         solve time.",
    ),
];

/// A cable's bimetallic option (empty: not given, the line's choice).
fn bimetallic_behavior(table: &Table) -> String {
    table
        .get("bimetallic_behavior")
        .and_then(Item::as_str)
        .unwrap_or("")
        .to_owned()
}

/// A component's curves (inline or a section), and whether it has its
/// creep curve.
fn curves_of(component: Option<&Item>) -> Option<bool> {
    match component? {
        Item::Table(t) => match t.get("stress_strain")? {
            Item::Table(c) => Some(c.contains_key("creep")),
            Item::Value(Value::InlineTable(c)) => Some(c.contains_key("creep")),
            _ => Some(true),
        },
        Item::Value(Value::InlineTable(t)) => match t.get("stress_strain")? {
            Value::InlineTable(c) => Some(c.contains_key("creep")),
            _ => Some(true),
        },
        _ => Some(true),
    }
}

/// A cable's model (default `nonlinear`).
fn cable_model(table: &Table) -> String {
    table
        .get("model")
        .and_then(Item::as_str)
        .unwrap_or("nonlinear")
        .to_owned()
}

/// The fields `model` needs that `table` (a cable) lacks: cable fields
/// by key, and components (`outer`, `core` if there is one) lacking their
/// curves.
fn missing_for_model(table: &Table, model: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let needs: &[&str] = match model {
        "linear_creep_tension" => &["creep_temperature_shift", "creep_shift_tension"],
        "linear_creep_temperature" => &["creep_temperature_shift"],
        _ => &[],
    };
    out.extend(
        needs
            .iter()
            .filter(|k| !table.contains_key(k))
            .map(|k| (*k).to_owned()),
    );
    if model == "nonlinear" {
        for c in ["outer", "core"] {
            let Some(component) = table.get(c) else {
                if c == "outer" {
                    out.push("outer.stress_strain".into());
                }
                continue;
            };
            match curves_of(Some(component)) {
                None => out.push(format!("{c}.stress_strain")),
                Some(false) => out.push(format!("{c}.stress_strain.creep")),
                Some(true) => {}
            }
        }
    }
    if table.contains_key("core")
        && bimetallic_behavior(table) == "compression"
        && !table.contains_key("max_virtual_compression")
    {
        out.push("max_virtual_compression".into());
    }
    out
}

/// Adds what `model` needs to a cable table, with the example values:
/// the creep shift (and tension), or the components' curves.
fn add_for_model(table: &mut Table, model: &str) {
    let example = |key: &str, fields: &[Field]| {
        fields
            .iter()
            .find(|f| f.0 == key)
            .and_then(|f| f.1.parse::<Value>().ok())
    };
    for k in missing_for_model(table, model) {
        match k.split_once('.') {
            None => {
                if let Some(v) = example(&k, CABLE) {
                    table.insert(&k, Item::Value(v));
                }
            }
            Some((component, "stress_strain.creep")) => {
                // The creep curve as the initial one (no creep) to start.
                let curves = match table.get_mut(component) {
                    Some(Item::Table(t)) => t.get_mut("stress_strain"),
                    Some(Item::Value(Value::InlineTable(t))) => {
                        if let Some(Value::InlineTable(c)) = t.get_mut("stress_strain")
                            && let Some(initial) = c.get("initial").cloned()
                        {
                            c.insert("creep", initial);
                        }
                        continue;
                    }
                    _ => None,
                };
                match curves {
                    Some(Item::Table(c)) => {
                        if let Some(initial) = c.get("initial").cloned() {
                            c.insert("creep", initial);
                        }
                    }
                    Some(Item::Value(Value::InlineTable(c))) => {
                        if let Some(initial) = c.get("initial").cloned() {
                            c.insert("creep", initial);
                        }
                    }
                    _ => {}
                }
            }
            Some((component, field)) => {
                // A core: steel-like example curves (no creep).
                let v = if component == "core" && field == "stress_strain" {
                    CORE_CURVES.parse::<Value>().ok()
                } else {
                    example(field, COMPONENT)
                };
                let Some(v) = v else {
                    continue;
                };
                match table.get_mut(component) {
                    Some(Item::Table(t)) => {
                        t.insert(field, Item::Value(v));
                    }
                    Some(Item::Value(Value::InlineTable(t))) => {
                        t.insert(field, v);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// The fields of a table that cannot be removed: what the reader needs,
/// and what the cable's model needs (`parent_model`: the cable's, for its
/// components).
fn required(
    kind: LibraryKind,
    context: &str,
    table: &Table,
    parent_model: Option<&str>,
) -> Vec<String> {
    let base: &[&str] = match (kind, context) {
        (LibraryKind::Cables, "cable") => &[
            "id",
            "name",
            "kind",
            "diameter",
            "mass_per_length",
            "rated_tensile_strength",
            "outer",
        ],
        (LibraryKind::Cables, "outer" | "core") => &["area", "modulus", "thermal_expansion"],
        (LibraryKind::Cables, "stress_strain") => &["stress_unit", "initial", "final_modulus"],
        (LibraryKind::WeatherCases, "case") => &["name", "temperature"],
        (LibraryKind::Insulators | LibraryKind::StructureTypes, "") => &["format", "version", "id"],
        _ => &[],
    };
    let mut out: Vec<String> = base.iter().map(|k| (*k).to_owned()).collect();
    match (kind, context) {
        (LibraryKind::Cables, "cable") => {
            // The core goes with the Bimetallic tick.
            if table.contains_key("core") {
                out.push("core".into());
            }
            out.extend(
                [
                    "creep_temperature_shift",
                    "creep_shift_tension",
                    "max_virtual_compression",
                ]
                .into_iter()
                .filter(|k| used_by_cable(k, table))
                .map(str::to_owned),
            );
        }
        (LibraryKind::Cables, "outer" | "core") if parent_model == Some("nonlinear") => {
            out.push("stress_strain".into());
        }
        (LibraryKind::Cables, "stress_strain") if parent_model == Some("nonlinear") => {
            out.push("creep".into());
        }
        _ => {}
    }
    out
}

/// Whether a cable field is used by `model`.
fn used_by_model(key: &str, model: &str) -> bool {
    match key {
        "creep_temperature_shift" => model != "nonlinear",
        "creep_shift_tension" => model == "linear_creep_tension",
        _ => true,
    }
}

/// Whether a cable field is used, with its model and bimetallic options
/// (unused ones are hidden; kept in the file).
fn used_by_cable(key: &str, table: &Table) -> bool {
    match key {
        "bimetallic_behavior" => table.contains_key("core"),
        "max_virtual_compression" => {
            table.contains_key("core") && bimetallic_behavior(table) == "compression"
        }
        _ => used_by_model(key, &cable_model(table)),
    }
}

/// The model row of a cable: a list of the three models; choosing one
/// adds the fields it needs. True when changed.
fn cable_model_ui(ui: &mut egui::Ui, table: &mut Table, path: &str) -> bool {
    let model = cable_model(table);
    let mut chosen = model.clone();
    let mut changed = false;
    ui.label("model")
        .on_hover_text("How sag and tension are modelled; the fields it needs are added");
    egui::ComboBox::from_id_salt(("cable-model", path))
        .selected_text(
            CABLE_MODELS
                .iter()
                .find(|m| m.0 == model)
                .map_or(model.as_str(), |m| m.1),
        )
        .width(280.0)
        .show_ui(ui, |ui| {
            for (key, name) in CABLE_MODELS {
                ui.selectable_value(&mut chosen, key.to_owned(), name);
            }
        });
    if chosen != model {
        table.insert("model", toml_edit::value(chosen.clone()));
        add_for_model(table, &chosen);
        changed = true;
    }
    ui.label("");
    ui.end_row();
    // Bimetallic: a core of another material (its own curves).
    let mut bimetallic = table.contains_key("core");
    ui.label("bimetallic")
        .on_hover_text("Different materials for the outer strands and the core");
    if ui
        .checkbox(
            &mut bimetallic,
            "Bimetallic conductor (outer strands and a core)",
        )
        .on_hover_text(
            "Ticked: a core with its own area, modulus, expansion and (non-linear model) \
             curves; unticked: the core is removed (Discard brings it back before saving)",
        )
        .changed()
    {
        if bimetallic {
            if let Some(v) = CABLE
                .iter()
                .find(|f| f.0 == "core")
                .and_then(|f| f.1.parse::<Value>().ok())
            {
                table.insert("core", Item::Value(v));
            }
            table.insert("bimetallic_behavior", toml_edit::value("compression"));
            add_for_model(table, &chosen);
        } else {
            for k in ["core", "bimetallic_behavior", "max_virtual_compression"] {
                table.remove(k);
            }
        }
        changed = true;
    }
    ui.label("");
    ui.end_row();
    // Bimetallic: what the outer strands do above the transition
    // temperature.
    if bimetallic {
        let behavior = bimetallic_behavior(table);
        let mut chosen_behavior = behavior.clone();
        ui.label("above the transition").on_hover_text(
            "The outer strands (e.g. aluminium) expand more than the core (e.g. steel): \
                 above a transition temperature they are no longer in tension",
        );
        ui.vertical(|ui| {
            for (key, name) in BIMETALLIC_BEHAVIORS {
                ui.radio_value(&mut chosen_behavior, key.to_owned(), name);
            }
            ui.label(
                egui::RichText::new(
                    "Virtual stress = actual stress × Ao / At (Ao outer strands' area, At total \
                     area)",
                )
                .small()
                .weak(),
            );
        });
        if chosen_behavior != behavior {
            if chosen_behavior.is_empty() {
                table.remove("bimetallic_behavior");
            } else {
                table.insert("bimetallic_behavior", toml_edit::value(chosen_behavior));
            }
            add_for_model(table, &chosen);
            changed = true;
        }
        ui.label("");
        ui.end_row();
    }
    let missing = missing_for_model(table, &chosen);
    if !missing.is_empty() {
        ui.label("");
        ui.horizontal(|ui| {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("this model needs: {}", missing.join(", ")),
            );
            if ui.small_button("Add them").clicked() {
                add_for_model(table, &chosen);
                changed = true;
            }
        });
        ui.label("");
        ui.end_row();
    }
    changed
}

/// Edits one value; true when changed.
fn value_ui(
    ui: &mut egui::Ui,
    v: &mut Value,
    path: &str,
    buffers: &mut HashMap<String, String>,
) -> bool {
    match v {
        Value::String(s) => {
            let mut text = s.value().clone();
            let r = ui.add_sized([280.0, 20.0], egui::TextEdit::singleline(&mut text));
            if r.changed() {
                let decor = v.decor().clone();
                *v = Value::from(text);
                *v.decor_mut() = decor;
                return true;
            }
            false
        }
        Value::InlineTable(t) => {
            let mut changed = false;
            let keys: Vec<String> = t.iter().map(|(k, _)| k.to_owned()).collect();
            ui.vertical(|ui| {
                for k in keys {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [110.0, 20.0],
                            egui::Label::new(egui::RichText::new(&k).small()),
                        );
                        if let Some(inner) = t.get_mut(&k) {
                            changed |= value_ui(ui, inner, &format!("{path}.{k}"), buffers);
                        }
                    });
                }
            });
            changed
        }
        _ => {
            let buffer = buffers.entry(path.to_owned()).or_insert_with(|| repr(v));
            let parsed = buffer.parse::<Value>();
            let mut edit = egui::TextEdit::singleline(buffer);
            if parsed.is_err() {
                edit = edit.text_color(ui.visuals().error_fg_color);
            }
            let r = ui.add_sized([280.0, 20.0], edit);
            let mut changed = false;
            if r.changed()
                && let Ok(new) = buffer.parse::<Value>()
            {
                let decor = v.decor().clone();
                *v = new;
                *v.decor_mut() = decor;
                changed = true;
            }
            if r.lost_focus() {
                buffers.remove(path);
            }
            changed
        }
    }
}

/// Edits a table: its values (with the fields that can be added), then its
/// arrays of tables; true when changed. `context`: the key of the array it
/// is in (`""`: top level). `only_known`: show only the context's fields
/// (the file's own fields next to the items).
#[allow(clippy::too_many_arguments)]
fn table_ui(
    ui: &mut egui::Ui,
    kind: LibraryKind,
    table: &mut Table,
    context: &str,
    path: &str,
    buffers: &mut HashMap<String, String>,
    only_known: bool,
    parent_model: Option<&str>,
) -> bool {
    let fields = kind.fields(context);
    let locked = required(kind, context, table, parent_model);
    let help = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.2);
    let mut changed = false;
    let keys: Vec<String> = table.iter().map(|(k, _)| k.to_owned()).collect();
    let mut remove: Option<String> = None;
    // A cable: its model as a list (first), the fields it needs added.
    let cable = kind == LibraryKind::Cables && context == "cable";
    egui::Grid::new(("table", path))
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            if cable {
                changed |= cable_model_ui(ui, table, path);
            }
            let model = cable.then(|| cable_model(table));
            for k in &keys {
                if only_known && help(k).is_none() {
                    continue;
                }
                // The model and bimetallic options are drawn above; fields
                // they do not use are hidden (kept in the file).
                if cable && (k == "model" || k == "bimetallic_behavior" || !used_by_cable(k, table))
                {
                    continue;
                }
                let Some(Item::Value(v)) = table.get_mut(k) else {
                    continue;
                };
                let r = ui.label(k);
                if let Some(h) = help(k) {
                    r.on_hover_text(h);
                }
                changed |= value_ui(ui, v, &format!("{path}.{k}"), buffers);
                let needed = locked.contains(k);
                if ui
                    .add_enabled(!needed, egui::Button::new("🗑").small())
                    .on_hover_text("Remove this field")
                    .on_disabled_hover_text(match (&model, k.as_str()) {
                        (_, "max_virtual_compression") => {
                            "needed: the outer strands can go into compression".to_owned()
                        }
                        (Some(m), _) if !used_by_model(k, "nonlinear") => {
                            format!("needed by the {m} model")
                        }
                        _ => "needed: it cannot be removed".to_owned(),
                    })
                    .clicked()
                {
                    remove = Some(k.clone());
                }
                ui.end_row();
            }
        });
    // Sub-tables written as sections (`[cable.outer]`, its curves…).
    let model_here = if kind == LibraryKind::Cables && context == "cable" {
        Some(cable_model(table))
    } else {
        parent_model.map(str::to_owned)
    };
    let subs: Vec<String> = keys
        .iter()
        .filter(|k| matches!(table.get(k), Some(Item::Table(_))) && kind.shows(context, k))
        .cloned()
        .collect();
    for k in subs {
        if let Some(Item::Table(sub)) = table.get_mut(&k) {
            egui::CollapsingHeader::new(&k)
                .id_salt(("sub", path, &k))
                .default_open(true)
                .show(ui, |ui| {
                    changed |= table_ui(
                        ui,
                        kind,
                        sub,
                        &k,
                        &format!("{path}.{k}"),
                        buffers,
                        false,
                        model_here.as_deref(),
                    );
                });
        }
    }
    if let Some(k) = remove {
        table.remove(&k);
        buffers.retain(|p, _| !p.starts_with(&format!("{path}.{k}")));
        changed = true;
    }
    let missing: Vec<&Field> = fields
        .iter()
        .filter(|f| {
            !table.contains_key(f.0)
                && !(cable
                    && (["model", "core", "bimetallic_behavior"].contains(&f.0)
                        || !used_by_cable(f.0, table)))
        })
        .collect();
    if !missing.is_empty() {
        let mut add: Option<&Field> = None;
        egui::ComboBox::from_id_salt(("add-field", path))
            .selected_text("add a field…")
            .show_ui(ui, |ui| {
                for f in &missing {
                    if ui.selectable_label(false, f.0).on_hover_text(f.2).clicked() {
                        add = Some(f);
                    }
                }
            });
        if let Some(f) = add
            && let Ok(v) = f.1.parse::<Value>()
        {
            table.insert(f.0, Item::Value(v));
            changed = true;
        }
    }
    if only_known {
        return changed;
    }
    // Arrays of tables (a structure type's points, strings, joints, …).
    let mut arrays: Vec<String> = keys
        .iter()
        .filter(|k| matches!(table.get(k), Some(Item::ArrayOfTables(_))) && kind.shows(context, k))
        .cloned()
        .collect();
    let hidden: Vec<&String> = keys
        .iter()
        .filter(|k| !table.get(k).is_some_and(Item::is_value) && !kind.shows(context, k))
        .collect();
    if !hidden.is_empty() {
        ui.label(
            egui::RichText::new(format!(
                "Also in the file, edited in OHL-Structure ({}): {}",
                crate::type_workspace::EDIT_IN_APP,
                hidden
                    .iter()
                    .map(|k| k.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
            .small()
            .weak(),
        );
    }
    for a in kind.arrays(context) {
        if !arrays.iter().any(|x| x == a) {
            arrays.push((*a).to_owned());
        }
    }
    for key in arrays {
        let n = table
            .get(&key)
            .and_then(Item::as_array_of_tables)
            .map_or(0, ArrayOfTables::len);
        egui::CollapsingHeader::new(format!("{key} ({n})"))
            .id_salt(("array", path, &key))
            .show(ui, |ui| {
                let mut remove: Option<usize> = None;
                let mut copy: Option<usize> = None;
                if let Some(a) = table.get_mut(&key).and_then(Item::as_array_of_tables_mut) {
                    for (i, t) in a.iter_mut().enumerate() {
                        let title = match (
                            t.get("set").and_then(Item::as_integer),
                            t.get("phase").and_then(Item::as_integer),
                        ) {
                            (Some(s), Some(p)) => format!(
                                "{key} {}: {s}:{p} {}",
                                i + 1,
                                t.get("label").and_then(Item::as_str).unwrap_or("")
                            ),
                            _ => format!(
                                "{key} {}: {}",
                                i + 1,
                                ["name", "label", "id"]
                                    .into_iter()
                                    .find_map(|k| t.get(k).and_then(Item::as_str))
                                    .unwrap_or("")
                            ),
                        };
                        egui::CollapsingHeader::new(title)
                            .id_salt(("entry", path, &key, i))
                            .show(ui, |ui| {
                                changed |= table_ui(
                                    ui,
                                    kind,
                                    t,
                                    &key,
                                    &format!("{path}.{key}{i}"),
                                    buffers,
                                    false,
                                    None,
                                );
                                ui.horizontal(|ui| {
                                    if ui.small_button("Duplicate").clicked() {
                                        copy = Some(i);
                                    }
                                    if ui.small_button("Remove").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                    }
                }
                if ui.small_button(format!("Add {key}")).clicked() {
                    let mut t = Table::new();
                    for f in kind.fields(&key).iter().take(4) {
                        if let Ok(v) = f.1.parse::<Value>() {
                            t.insert(f.0, Item::Value(v));
                        }
                    }
                    if table.get(&key).and_then(Item::as_array_of_tables).is_none() {
                        table.insert(&key, Item::ArrayOfTables(ArrayOfTables::new()));
                    }
                    if let Some(a) = table.get_mut(&key).and_then(Item::as_array_of_tables_mut) {
                        a.push(t);
                    }
                    changed = true;
                }
                if let Some(a) = table.get_mut(&key).and_then(Item::as_array_of_tables_mut) {
                    if let Some(i) = copy
                        && let Some(t) = a.get(i).cloned()
                    {
                        a.push(t);
                        changed = true;
                    }
                    if let Some(i) = remove {
                        a.remove(i);
                        buffers.retain(|p, _| !p.starts_with(&format!("{path}.{key}")));
                        changed = true;
                    }
                }
            });
    }
    changed
}

/// A load case file raised to version 7: each case's numeric
/// `[case.structure] direction` from the old convention (0° from the
/// right, counted towards ahead) to the program's (0° from ahead, 90° from
/// the right, clockwise), θ = 90° − θ_old; names stay (they mean the same).
pub(crate) fn convert_old_directions(doc: &mut toml_edit::DocumentMut) {
    let Some(cases) = doc
        .get_mut("case")
        .and_then(toml_edit::Item::as_array_of_tables_mut)
    else {
        return;
    };
    for case in cases.iter_mut() {
        let Some(structure) = case
            .get_mut("structure")
            .and_then(toml_edit::Item::as_table_like_mut)
        else {
            continue;
        };
        let Some(old) = structure
            .get("direction")
            .and_then(|d| d.as_float().or(d.as_integer().map(|i| i as f64)))
        else {
            continue;
        };
        let new = ohl_loads::WindDirection::OldAngle(old).degrees();
        structure.insert("direction", toml_edit::value(new));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file raised to version 7 has its bodies' angles converted.
    #[test]
    fn old_directions_convert_when_raised() {
        let mut doc: toml_edit::DocumentMut = "version = 6\n[[case]]\nname = \"a\"\n\
             [case.structure]\ndirection = 30\n[[case]]\nname = \"b\"\n\
             [case.structure]\ndirection = \"ahead\"\n"
            .parse()
            .unwrap();
        convert_old_directions(&mut doc);
        let text = doc.to_string();
        assert!(text.contains("direction = 60.0"), "{text}");
        assert!(text.contains("direction = \"ahead\""), "{text}");
    }

    fn root() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
    }

    fn temp(name: &str) -> PathBuf {
        let d = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-library-{}-{name}", std::process::id())),
        );
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn new_files_of_every_kind_read() {
        for k in LibraryKind::ALL {
            let path = PathBuf::from(format!("x.{}", k.extension()));
            k.check(&path, &k.template("new-one"))
                .unwrap_or_else(|e| panic!("{k:?}: {e}"));
        }
    }

    /// A wire library one of whose cables gives the data sheet's
    /// `reference_temperature` (decided 2026-10-21) is saved at
    /// version 2; without it the file keeps its version 1.
    #[test]
    fn a_cable_with_its_reference_temperature_is_saved_at_version_2() {
        // (A folder of its own: `new_files_and_items` runs beside it.)
        let dir = temp("wires-version");
        let path = dir.join("wires.ohlw");
        std::fs::copy(root().join("libraries/cables/acsr-examples.ohlw"), &path).unwrap();
        let sources = Sources {
            file: dir.join("line.ohl.json"),
            library: Some(path.clone()),
            ..Sources::default()
        };
        let mut page = LibraryPage::new(LibraryKind::Cables, &sources);
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("version = 1\n"), "{text}");
        let doc = page.edited.edit().unwrap();
        doc["cable"]
            .as_array_of_tables_mut()
            .unwrap()
            .get_mut(0)
            .unwrap()["reference_temperature"] = toml_edit::value("15 °C");
        page.check();
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("version = 2\n"), "{text}");
        let mut lib = ohl_cables::Library::default();
        lib.add_toml(&path, &text).unwrap();
        let first = lib
            .iter()
            .find(|c| c.reference_temperature.is_some())
            .unwrap();
        assert!((first.mass_reference_temperature().celsius() - 15.0).abs() < 1e-12);
    }

    /// A wire type given its `max_length` (one drum, 2026-12-02) is saved
    /// at version 4, and the library reads it.
    #[test]
    fn a_cable_with_its_max_length_is_saved_at_version_4() {
        let dir = temp("wires-max-length");
        let path = dir.join("wires.ohlw");
        std::fs::copy(root().join("libraries/cables/acsr-examples.ohlw"), &path).unwrap();
        let sources = Sources {
            file: dir.join("line.ohl.json"),
            library: Some(path.clone()),
            ..Sources::default()
        };
        let mut page = LibraryPage::new(LibraryKind::Cables, &sources);
        assert!(page.error.is_none(), "{:?}", page.error);
        assert!(CABLE.iter().any(|f| f.0 == "max_length"));
        let doc = page.edited.edit().unwrap();
        doc["cable"]
            .as_array_of_tables_mut()
            .unwrap()
            .get_mut(0)
            .unwrap()["max_length"] = toml_edit::value("2500 m");
        page.check();
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("version = 4\n"), "{text}");
        let mut lib = ohl_cables::Library::default();
        lib.add_toml(&path, &text).unwrap();
        assert!(
            lib.iter()
                .any(|c| c.max_length.is_some_and(|l| l.si() == 2500.0))
        );
    }

    /// A load case given the structures' own wind (`[case.structure]`) is
    /// saved at version 2; without it the file keeps version 1.
    #[test]
    fn a_load_case_with_the_structures_wind_is_saved_at_version_2() {
        let dir = temp("loadcases");
        let path = dir.join("cases.ohllc");
        std::fs::copy(
            root().join("examples/synthetic-line/load-cases.ohllc"),
            &path,
        )
        .unwrap();
        let sources = Sources {
            file: dir.join("line.ohl.json"),
            load_cases: Some(path.clone()),
            ..Sources::default()
        };
        let mut page = LibraryPage::new(LibraryKind::LoadCases, &sources);
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("version = 1\n"), "{text}");
        let doc = page.edited.edit().unwrap();
        let wind: toml_edit::DocumentMut =
            "structure = { wind_pressure = \"900 Pa\", wind_factor = 1.2 }\n"
                .parse()
                .unwrap();
        doc["case"]
            .as_array_of_tables_mut()
            .unwrap()
            .get_mut(1)
            .unwrap()["structure"] = wind["structure"].clone();
        page.check();
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("version = 2\n"), "{text}");
        let read = ohl_loads::LoadCases::parse(&text).unwrap();
        assert_eq!(read.cases[1].structure.unwrap().wind_pressure, Some(900.0));
        assert!(LibraryKind::LoadCases.fields("structure").len() == 2);
        // A broken wire (roadmap O9): version 3.
        let doc = page.edited.edit().unwrap();
        let broken: toml_edit::DocumentMut = "broken = { section = \"S1\", span = \"every\" }\n"
            .parse()
            .unwrap();
        doc["case"]
            .as_array_of_tables_mut()
            .unwrap()
            .get_mut(0)
            .unwrap()["broken"] = broken["broken"].clone();
        page.check();
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("version = 3\n"), "{text}");
        let read = ohl_loads::LoadCases::parse(&text).unwrap();
        assert_eq!(
            read.cases[0].broken.as_ref().unwrap().span,
            ohl_loads::BrokenSpan::Every
        );
        assert_eq!(LibraryKind::LoadCases.fields("broken").len(), 3);
    }

    /// A weather case changed keeps the file's comments; a value that does
    /// not read blocks the save.
    #[test]
    fn edits_keep_comments_and_are_checked() {
        let dir = temp("weather");
        let path = dir.join("cases.ohlwc");
        std::fs::copy(
            root().join("examples/synthetic-line/weather-cases.ohlwc"),
            &path,
        )
        .unwrap();
        let sources = Sources {
            file: dir.join("line.ohl.json"),
            weather: Some(path.clone()),
            ..Sources::default()
        };
        let mut page = LibraryPage::new(LibraryKind::WeatherCases, &sources);
        assert_eq!(page.file.as_deref(), Some(path.as_path()));
        assert!(page.error.is_none(), "{:?}", page.error);
        assert!(page.items().len() >= 4);
        let set = |page: &mut LibraryPage, v: &str| {
            let doc = page.edited.edit().unwrap();
            doc["case"]
                .as_array_of_tables_mut()
                .unwrap()
                .get_mut(0)
                .unwrap()["temperature"] = toml_edit::value(v);
            page.check();
        };
        set(&mut page, "hot");
        assert!(page.error.is_some());
        assert!(page.save().is_err());
        set(&mut page, "12 °C");
        assert!(page.error.is_none(), "{:?}", page.error);
        assert!(page.dirty());
        page.save().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Example weather cases"));
        assert!(text.contains("temperature = \"12 °C\""));
        assert!(!page.dirty());
    }

    /// The page's document is written out as text once per change, not on
    /// every question (decided 2026-11-10), and "unsaved" is what
    /// comparing the document's text with the file's says: after a
    /// change, a change the editor reports, a change back, a save, the
    /// file opened again.
    #[test]
    fn the_document_is_written_out_once_per_change() {
        let dir = temp("dirty-kept");
        let path = dir.join("cases.ohlwc");
        std::fs::copy(
            root().join("examples/synthetic-line/weather-cases.ohlwc"),
            &path,
        )
        .unwrap();
        let sources = Sources {
            file: dir.join("line.ohl.json"),
            weather: Some(path.clone()),
            ..Sources::default()
        };
        let mut page = LibraryPage::new(LibraryKind::WeatherCases, &sources);
        let written = || edited::WRITTEN.with(std::cell::Cell::get);
        // The old answer: the document written out and compared.
        let direct = |page: &LibraryPage| {
            let on_disk = std::fs::read_to_string(&path).unwrap();
            page.edited
                .doc()
                .map(ToString::to_string)
                .is_some_and(|t| t != on_disk)
        };
        let before = written();
        for _ in 0..5 {
            assert!(!page.dirty());
            assert!(page.text().is_some());
        }
        // Written once at most since it was opened (checked then).
        assert_eq!(written(), before);
        let was = page.edited.doc().unwrap()["case"]
            .as_array_of_tables()
            .unwrap()
            .get(0)
            .unwrap()["temperature"]
            .clone();
        let set = |doc: &mut DocumentMut, v: toml_edit::Item| {
            doc["case"]
                .as_array_of_tables_mut()
                .unwrap()
                .get_mut(0)
                .unwrap()["temperature"] = v;
        };
        // A change.
        set(page.edited.edit().unwrap(), toml_edit::value("12 °C"));
        for _ in 0..5 {
            assert!(page.dirty());
            assert_eq!(page.dirty(), direct(&page));
        }
        assert_eq!(written(), before + 1);
        // An editor shown that changes nothing: nothing written again.
        for _ in 0..5 {
            assert!(!page.edited.edit_if(|_| false));
            assert!(page.dirty());
        }
        assert_eq!(written(), before + 1);
        // An editor that changes it back, and says so.
        assert!(page.edited.edit_if(|doc| {
            set(doc, was.clone());
            true
        }));
        assert!(!page.dirty());
        assert_eq!(page.dirty(), direct(&page));
        assert_eq!(written(), before + 2);
        // Changed and saved: the file has it, nothing unsaved.
        set(page.edited.edit().unwrap(), toml_edit::value("13 °C"));
        assert!(page.dirty());
        page.save().unwrap();
        assert!(!page.dirty());
        assert_eq!(page.dirty(), direct(&page));
        assert_eq!(
            page.text().unwrap(),
            std::fs::read_to_string(&path).unwrap()
        );
        // Changed and opened again: the file's.
        set(page.edited.edit().unwrap(), toml_edit::value("14 °C"));
        assert!(page.dirty());
        page.open(&path);
        assert!(!page.dirty());
        assert!(page.text().unwrap().contains("13 °C"));
    }

    /// A new wire file, with a second wire next to the first.
    #[test]
    fn new_files_and_items() {
        let dir = temp("wires");
        let sources = Sources {
            file: dir.join("line.ohl.json"),
            library: Some(dir.clone()),
            ..Sources::default()
        };
        let mut page = LibraryPage::new(LibraryKind::Cables, &sources);
        assert!(page.files.is_empty());
        page.create_at(&sources, &dir.join("my-wires.ohlw"))
            .unwrap();
        assert_eq!(page.files, vec![dir.join("my-wires.ohlw")]);
        page.add_item(true);
        let ids: Vec<String> = page.items().into_iter().map(|e| e.id).collect();
        assert_eq!(ids, vec!["my-wires", "my-wires-1"]);
        assert!(page.error.is_none(), "{:?}", page.error);
        page.save().unwrap();
        let lib = ohl_cables::Library::load(&dir).unwrap();
        assert!(lib.get("my-wires-1").is_some());
        // Browsed from elsewhere: listed and opened; used for the model.
        let other = temp("wires-elsewhere").join("theirs.ohlw");
        std::fs::write(&other, LibraryKind::Cables.template("theirs")).unwrap();
        page.add_file(&other);
        assert_eq!(page.file.as_deref(), Some(other.as_path()));
        assert!(page.files.contains(&other));
        let mut s = sources.clone();
        assert!(!LibraryKind::Cables.in_use(&s, &other));
        LibraryKind::Cables.use_for(&mut s, &other);
        assert!(LibraryKind::Cables.in_use(&s, &other));
    }

    /// The cable models add the fields they need; those, and what the
    /// reader needs, cannot be removed; the bimetallic tick adds a core;
    /// the cable still reads.
    #[test]
    fn cable_models_add_and_lock_their_fields() {
        let kind = LibraryKind::Cables;
        let mut doc: DocumentMut = kind.template("c1").parse().unwrap();
        let cable = doc
            .get_mut("cable")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|a| a.get_mut(0))
            .unwrap();
        assert_eq!(cable_model(cable), "nonlinear");
        // Linear, creep ∝ tension: its shift and tension, locked.
        cable.insert("model", toml_edit::value("linear_creep_tension"));
        add_for_model(cable, "linear_creep_tension");
        assert!(missing_for_model(cable, "linear_creep_tension").is_empty());
        let locked = required(kind, "cable", cable, None);
        for k in [
            "creep_temperature_shift",
            "creep_shift_tension",
            "id",
            "outer",
        ] {
            assert!(locked.iter().any(|x| x == k), "{k} locked");
        }
        kind.check(Path::new("x.ohlw"), &doc.to_string()).unwrap();
        // Non-linear: the outer curves; with a core, its own.
        let cable = doc
            .get_mut("cable")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|a| a.get_mut(0))
            .unwrap();
        cable.insert("model", toml_edit::value("nonlinear"));
        cable.insert(
            "core",
            Item::Value(
                "{ area = \"50 mm²\", modulus = \"190 GPa\", thermal_expansion = 11.5e-6 }"
                    .parse()
                    .unwrap(),
            ),
        );
        // Bird cage: no largest compressive stress to give.
        cable.insert("bimetallic_behavior", toml_edit::value("bird_cage"));
        assert_eq!(
            missing_for_model(cable, "nonlinear"),
            vec!["outer.stress_strain", "core.stress_strain"]
        );
        add_for_model(cable, "nonlinear");
        assert!(missing_for_model(cable, "nonlinear").is_empty());
        let locked = required(kind, "cable", cable, None);
        assert!(
            locked.iter().any(|x| x == "core"),
            "goes with the tick only"
        );
        assert!(!locked.iter().any(|x| x == "creep_shift_tension"));
        let outer = Table::new();
        assert!(
            required(kind, "outer", &outer, Some("nonlinear")).contains(&"stress_strain".into())
        );
        assert!(
            !required(kind, "outer", &outer, Some("linear_creep_temperature"))
                .contains(&"stress_strain".into())
        );
        // The curves' creep curve cannot be removed (non-linear model).
        assert!(
            required(kind, "stress_strain", &Table::new(), Some("nonlinear"))
                .contains(&"creep".into())
        );
        // A core without its creep curve: it is asked for, the initial
        // curve to start.
        let cable = doc
            .get_mut("cable")
            .and_then(Item::as_array_of_tables_mut)
            .and_then(|a| a.get_mut(0))
            .unwrap();
        if let Some(Item::Value(Value::InlineTable(core))) = cable.get_mut("core")
            && let Some(Value::InlineTable(c)) = core.get_mut("stress_strain")
        {
            c.remove("creep");
        }
        assert_eq!(
            missing_for_model(cable, "nonlinear"),
            vec!["core.stress_strain.creep"]
        );
        add_for_model(cable, "nonlinear");
        assert!(missing_for_model(cable, "nonlinear").is_empty());
        // Hidden fields: the creep shifts with the non-linear model; the
        // shift tension with the temperature model.
        assert!(!used_by_cable("creep_temperature_shift", cable));
        cable.insert("model", toml_edit::value("linear_creep_temperature"));
        assert!(used_by_cable("creep_temperature_shift", cable));
        assert!(!used_by_cable("creep_shift_tension", cable));
        cable.insert("model", toml_edit::value("nonlinear"));
        // Bimetallic, compression: its largest stress, locked.
        assert!(!used_by_cable("max_virtual_compression", cable));
        assert!(!required(kind, "cable", cable, None).contains(&"max_virtual_compression".into()));
        cable.insert("bimetallic_behavior", toml_edit::value("compression"));
        assert_eq!(
            missing_for_model(cable, "nonlinear"),
            vec!["max_virtual_compression"]
        );
        add_for_model(cable, "nonlinear");
        assert!(required(kind, "cable", cable, None).contains(&"max_virtual_compression".into()));
        let text = doc.to_string();
        kind.check(Path::new("x.ohlw"), &text).unwrap();
        let mut lib = ohl_cables::Library::default();
        lib.add_toml(Path::new("x.ohlw"), &text).unwrap();
        let c = lib.iter().next().unwrap();
        assert!(
            c.outer.stress_strain.is_some() && c.core.as_ref().unwrap().stress_strain.is_some()
        );
        let core_curves = c.core.as_ref().unwrap().stress_strain.as_ref().unwrap();
        assert_eq!(core_curves.creep.as_ref(), Some(&core_curves.initial));
        assert_eq!(
            c.bimetallic_behavior,
            Some(ohl_cables::BimetallicBehavior::Compression)
        );
        assert!(c.max_virtual_compression.is_some());
    }

    /// A wire type that cannot be drawn says its own reason, not that of
    /// one whose id starts as its own does.
    #[test]
    fn a_wire_not_drawn_says_its_own_reason() {
        let text = "[[cable]]\nid = \"587-al3\"\nname = \"a\"\n\
                    [[cable]]\nid = \"587\"\nname = \"b\"\ndiameter = \"28 kg\"\n";
        let h = egui_kittest::Harness::new_ui(|ui| curves_ui(ui, text, "587", &mut None));
        use egui_kittest::kittest::Queryable;
        assert!(
            h.query_by_label_contains(
                "not drawn: wire type 587 left out: does not read: unknown unit"
            )
            .is_some()
        );
    }
}
