// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The wire data sheet (roadmap O34): every field of every wire type the
//! line's sections and jumpers use, as the program read it, where it comes
//! from, the values the calculations derive from it, and its stress-strain
//! polynomials with the curves drawn as the solver takes them
//! ([`crate::wire_curves`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ohl_cables::hot_creep::{HotCreep, HotCreepForm, StressMeasure, TemperatureFactor};
use ohl_cables::mechanics::{MaterialState, Mechanics, StrainUnit, StressBasis, StressStrainData};
use ohl_cables::{Cable, CableModel, Component, Electrical, Library};
use ohl_core::units::{Force, Temperature};
use ohl_document::{Block, Column, Document, Judgement, Table};
use ohl_line::{JumperEnd, Line, Tap};

use crate::wire_curves;
use crate::{Report, fmt};

/// What the report is made from.
pub struct Inputs<'a> {
    /// The line.
    pub line: &'a Line,
    /// Its wire library.
    pub library: &'a Library,
    /// The library's files as written: name and text ([`files`]).
    pub files: &'a [(String, String)],
    /// The sections taken (none: every one).
    pub sections: Option<&'a BTreeSet<String>>,
}

/// The wire library's files at `path` (a file, or a folder of them): name
/// and text; those that do not read are left out (the library's own reading
/// says them).
pub fn files(path: &Path) -> Vec<(String, String)> {
    let paths = if path.is_dir() {
        ohl_core::files::files_with_extension(path, ohl_cables::WIRE_FILE_EXTENSION)
    } else {
        vec![path.to_owned()]
    };
    paths
        .into_iter()
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().into_owned();
            Some((name, std::fs::read_to_string(&p).ok()?))
        })
        .collect()
}

/// A field: its name, its value and what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Its name (`Outer strands: area`).
    pub name: String,
    /// Its value, with its unit; empty: not given.
    pub value: String,
    /// What the program takes where it is not given, or what it is for.
    pub note: String,
}

/// A wire type of the line.
#[derive(Debug, Clone, PartialEq)]
pub struct WireSheet {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its source, as the wire file gives it.
    pub source: String,
    /// The file it is in (empty: not known).
    pub file: String,
    /// The comments at the head of that file: what it says of its source
    /// and licence.
    pub head: Vec<String>,
    /// The sections strung with it.
    pub sections: Vec<String>,
    /// The jumpers made of it.
    pub jumpers: Vec<String>,
    /// Its fields.
    pub fields: Vec<Field>,
    /// The values the calculations derive from them.
    pub derived: Vec<Field>,
    /// The polynomials of its components: which, then their coefficients.
    pub polynomials: Vec<(String, Vec<f64>)>,
    /// The curves drawn: name and points (strain %, tension kN).
    pub curves: Vec<wire_curves::Curve>,
    /// The rated tensile strength, kN.
    pub rts: f64,
    /// The temperature of the curves, °C.
    pub temperature: f64,
    /// Strains at some tensions: percent of the rated tensile strength,
    /// kN, initial %, after creep % (none: no creep curve).
    pub points: Vec<[Option<f64>; 4]>,
    /// What to say of it.
    pub notes: Vec<String>,
}

/// The wire types of the line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WireData {
    /// By id.
    pub wires: Vec<WireSheet>,
    /// Wire types used that are not in the library, with where.
    pub missing: Vec<String>,
}

/// A field with a value.
fn field(name: impl Into<String>, value: impl Into<String>, note: impl Into<String>) -> Field {
    Field {
        name: name.into(),
        value: value.into(),
        note: note.into(),
    }
}

/// `v` in at most six significant digits, no trailing zeros.
fn number(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let places = (5.0 - v.abs().log10().floor()).clamp(0.0, 12.0) as usize;
    let t = format!("{v:.places$}");
    if t.contains('.') {
        t.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        t
    }
}

fn celsius(t: Temperature) -> String {
    format!("{} °C", number(t.celsius()))
}

fn component_fields(of: &str, c: &Component, out: &mut Vec<Field>) {
    // (Every field, so a new one is asked for here.)
    let Component {
        area,
        modulus,
        thermal_expansion,
        stress_strain,
        strands,
    } = c;
    out.push(field(
        format!("{of}: area"),
        format!("{} mm²", number(area.si() * 1e6)),
        "",
    ));
    out.push(field(
        format!("{of}: modulus of elasticity"),
        format!("{} GPa", number(modulus.si() / 1e9)),
        "final (elastic)",
    ));
    out.push(field(
        format!("{of}: thermal expansion"),
        format!("{}e-6 /K", number(thermal_expansion * 1e6)),
        "",
    ));
    out.push(field(
        format!("{of}: wires"),
        strands.map_or(String::new(), |n| n.to_string()),
        "their number: for the bending stiffness of jumpers",
    ));
    match stress_strain {
        None => out.push(field(
            format!("{of}: stress-strain curves"),
            "",
            "linear with its modulus, without creep",
        )),
        Some(s) => curve_fields(of, s, out),
    }
}

/// The unit of strain the coefficients are in.
fn strain_unit(s: &StressStrainData) -> &'static str {
    match s.strain {
        StrainUnit::Percent => "%",
        StrainUnit::Unit => "m/m",
    }
}

fn curve_fields(of: &str, s: &StressStrainData, out: &mut Vec<Field>) {
    let StressStrainData {
        strain: _,
        stress_unit,
        basis,
        initial,
        creep,
        final_modulus,
        max_compression,
        max_strain,
        reference_temperature,
    } = s;
    let unit = strain_unit(s);
    out.push(field(
        format!("{of}: stress-strain curves"),
        format!(
            "initial of degree {}{}",
            initial.len().saturating_sub(1),
            creep.as_ref().map_or(String::new(), |c| format!(
                ", creep of degree {}",
                c.len().saturating_sub(1)
            ))
        ),
        if creep.is_none() {
            "no creep curve: no creep"
        } else {
            ""
        },
    ));
    out.push(field(
        format!("{of}: stress of the curves"),
        format!(
            "{stress_unit} on {}",
            match basis {
                StressBasis::Component => "its own area",
                StressBasis::Total => "the wire's whole area",
            }
        ),
        format!("strain in {unit}"),
    ));
    out.push(field(
        format!("{of}: final modulus"),
        format!("{} {stress_unit} per {unit}", number(*final_modulus)),
        "the slope after the permanent stretch",
    ));
    out.push(field(
        format!("{of}: largest compression"),
        max_compression.map_or(String::new(), |c| format!("{} {stress_unit}", number(c))),
        if max_compression.is_none() {
            "no limit"
        } else {
            ""
        },
    ));
    out.push(field(
        format!("{of}: curves valid up to"),
        max_strain.map_or(String::new(), |m| format!("{} {unit}", number(m))),
        if max_strain.is_none() {
            "no range given: no warning beyond one"
        } else {
            ""
        },
    ));
    out.push(field(
        format!("{of}: temperature of the curves"),
        celsius(*reference_temperature),
        "",
    ));
}

fn electrical_fields(e: &Electrical, out: &mut Vec<Field>) {
    let Electrical {
        ac_resistance,
        dc_resistance,
        geometric_mean_radius,
        emissivity,
        solar_absorptivity,
    } = e;
    let at = |r: &ohl_cables::ResistanceAt| {
        format!(
            "{} Ω/km at {}",
            number(r.resistance.si() * 1e3),
            celsius(r.temperature)
        )
    };
    out.push(field(
        "AC resistance",
        ac_resistance.iter().map(at).collect::<Vec<_>>().join("; "),
        if ac_resistance.is_empty() {
            "no thermal rating, no ground potential from it"
        } else {
            ""
        },
    ));
    out.push(field(
        "DC resistance",
        dc_resistance.as_ref().map(at).unwrap_or_default(),
        "",
    ));
    out.push(field(
        "Geometric mean radius",
        geometric_mean_radius.map_or(String::new(), |g| format!("{} mm", number(g.si() * 1e3))),
        "for the inductance",
    ));
    out.push(field(
        "Emissivity",
        emissivity.map_or(String::new(), number),
        "thermal rating",
    ));
    out.push(field(
        "Solar absorptivity",
        solar_absorptivity.map_or(String::new(), number),
        "thermal rating",
    ));
}

fn hot_creep_fields(h: &HotCreep, out: &mut Vec<Field>) {
    let HotCreep {
        source,
        form,
        stress,
        k,
        stress_exponent,
        time_exponent,
        temperature,
        temperature_coefficient,
        reference_temperature,
        above,
    } = h;
    let HotCreepForm::Power = form;
    let factor = match temperature {
        TemperatureFactor::None => String::new(),
        TemperatureFactor::Exp => format!(
            " · e^({} · (T − {}))",
            number(*temperature_coefficient),
            number(reference_temperature.celsius())
        ),
        TemperatureFactor::Power => format!(
            " · (T / {})^{}",
            number(reference_temperature.celsius()),
            number(*temperature_coefficient)
        ),
    };
    out.push(field(
        "Creep at high temperature: law",
        format!(
            "{} · s^{} · t^{}{factor} microstrain",
            number(*k),
            number(*stress_exponent),
            number(*time_exponent)
        ),
        match stress {
            StressMeasure::Mpa => "s in MPa on the whole area, t in hours, T in °C",
            StressMeasure::PercentRts => {
                "s in percent of the rated tensile strength, t in hours, T in °C"
            }
        },
    ));
    out.push(field(
        "Creep at high temperature: from",
        celsius(*above),
        "nothing added below it",
    ));
    out.push(field(
        "Creep at high temperature: source",
        source.clone(),
        "",
    ));
}

/// Every field of `cable`, as read.
pub fn fields(cable: &Cable) -> Vec<Field> {
    // (Every field, so a new one is asked for here.)
    let Cable {
        id,
        name,
        kind,
        source,
        diameter,
        mass_per_length,
        reference_temperature,
        rated_tensile_strength,
        outer,
        core,
        electrical,
        model,
        creep_temperature_shift,
        creep_shift_tension,
        bimetallic_behavior,
        max_virtual_compression,
        hot_creep,
        max_length,
    } = cable;
    let mut out = vec![
        field("Id", id.clone(), ""),
        field("Name", name.clone(), ""),
        field("Kind", format!("{kind:?}").to_uppercase(), ""),
        field(
            "Source",
            source.clone().unwrap_or_default(),
            if source.is_none() {
                "NOT GIVEN: the values cannot be traced"
            } else {
                ""
            },
        ),
        field(
            "Diameter",
            format!("{} mm", number(diameter.si() * 1e3)),
            "",
        ),
        field(
            "Mass",
            format!("{} kg/km", number(mass_per_length.si() * 1e3)),
            "per length of unstressed wire at its reference temperature",
        ),
        field(
            "Reference temperature of the mass",
            reference_temperature.map_or(String::new(), celsius),
            if reference_temperature.is_none() {
                format!(
                    "not given: {} °C taken",
                    number(ohl_cables::DEFAULT_REFERENCE_TEMPERATURE_C)
                )
            } else {
                String::new()
            },
        ),
        field(
            "Rated tensile strength",
            format!("{} kN", number(rated_tensile_strength.si() / 1e3)),
            "",
        ),
        field(
            "Model",
            match model {
                CableModel::Nonlinear => "stress-strain curves",
                CableModel::LinearCreepTension => {
                    "linear, creep as a temperature shift in proportion to the tension"
                }
                CableModel::LinearCreepTemperature => "linear, creep as a temperature shift",
            },
            if *model == CableModel::Nonlinear {
                "a component without curves is linear, without creep"
            } else {
                "curves in the file are not used"
            },
        ),
        field(
            "Creep as a temperature shift",
            creep_temperature_shift.map_or(String::new(), |k| format!("{} K", number(k))),
            "linear models only",
        ),
        field(
            "Tension of that shift",
            creep_shift_tension.map_or(String::new(), |t| format!("{} kN", number(t.si() / 1e3))),
            "linear model in proportion to the tension only",
        ),
    ];
    component_fields(
        if core.is_some() {
            "Outer strands"
        } else {
            "Whole wire"
        },
        outer,
        &mut out,
    );
    if let Some(c) = core {
        component_fields("Core", c, &mut out);
        out.push(field(
            "Outer strands above the knee point",
            bimetallic_behavior.map_or(String::new(), |b| b.as_str().replace('_', " ")),
            if bimetallic_behavior.is_none() {
                "not given: the line's bimetallic model"
            } else {
                ""
            },
        ));
        out.push(field(
            "Largest virtual compression of the outer strands",
            max_virtual_compression.map_or(String::new(), |s| {
                format!("{} MPa", ohl_cables::megapascals(s.si()))
            }),
            "on the whole area",
        ));
    }
    match electrical {
        Some(e) => electrical_fields(e, &mut out),
        None => out.push(field(
            "Electrical data",
            "",
            "none: no thermal rating of it",
        )),
    }
    match hot_creep {
        Some(h) => hot_creep_fields(h, &mut out),
        None => out.push(field(
            "Creep at high temperature",
            "",
            "no law given: none counted",
        )),
    }
    out.push(field(
        "Longest piece on a drum",
        max_length.map_or(String::new(), |l| format!("{} m", number(l.si()))),
        "for the drum proposal only",
    ));
    out
}

/// The values the calculations derive from `cable`.
fn derived(cable: &Cable) -> Vec<Field> {
    let mut out = vec![
        field(
            "Whole area",
            format!("{} mm²", number(cable.area().si() * 1e6)),
            "",
        ),
        field(
            "Modulus of elasticity of the whole wire",
            format!("{} GPa", number(cable.modulus().si() / 1e9)),
            "the components' moduli by area",
        ),
        field(
            "Axial stiffness",
            format!("{} MN", number(cable.axial_stiffness().si() / 1e6)),
            "",
        ),
        field(
            "Thermal expansion of the whole wire",
            format!("{}e-6 /K", number(cable.thermal_expansion() * 1e6)),
            "the components' by stiffness",
        ),
        field(
            "Weight",
            format!("{} N/m", number(cable.weight().si())),
            "of the mass above",
        ),
        field(
            "Weight over diameter",
            format!("{} N/m²", number(cable.weight().si() / cable.diameter.si())),
            "the wind pressure at which it is blown out by 45° (drag factor 1)",
        ),
        field(
            "Bending stiffness, wires held together",
            format!("{} N·m²", number(cable.bending_stiffness_max())),
            "the largest",
        ),
    ];
    if let Some(b) = cable.bending_stiffness_min() {
        out.push(field(
            "Bending stiffness, wires slipping",
            format!("{} N·m²", number(b)),
            "the smallest",
        ));
    }
    if let Some(b) = cable.bimetallic_model() {
        out.push(field(
            "Outer strands above the knee point",
            b.label(),
            "as computed for this line",
        ));
    }
    out
}

/// The comments of a wire file above its first `[[cable]]`, without their
/// `#` and empty lines at the ends.
fn head(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .lines()
        .take_while(|l| !l.trim_start().starts_with("[[cable]]"))
        .filter_map(|l| l.trim_start().strip_prefix('#'))
        .map(|l| l.trim().to_owned())
        .collect();
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let first = out.iter().position(|l| !l.is_empty()).unwrap_or(0);
    out.split_off(first)
}

/// The most tensions of [`WireSheet::points`], percent of the rated tensile
/// strength.
const PERCENT: [f64; 7] = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0];

fn sheet(cable: &Cable, id: &str) -> WireSheet {
    let mut s = WireSheet {
        id: id.to_owned(),
        name: cable.name.clone(),
        source: cable.source.clone().unwrap_or_default(),
        file: String::new(),
        head: Vec::new(),
        sections: Vec::new(),
        jumpers: Vec::new(),
        fields: Vec::new(),
        derived: derived(cable),
        polynomials: Vec::new(),
        curves: Vec::new(),
        rts: cable.rated_tensile_strength.si() / 1e3,
        temperature: 0.0,
        points: Vec::new(),
        notes: Vec::new(),
    };
    let whole = if cable.core.is_some() {
        "Outer strands"
    } else {
        "Whole wire"
    };
    for (of, c) in [(whole, Some(&cable.outer)), ("Core", cable.core.as_ref())] {
        let Some(x) = c.and_then(|c| c.stress_strain.as_ref()) else {
            continue;
        };
        s.polynomials
            .push((format!("{of}, initial"), x.initial.clone()));
        if let Some(k) = &x.creep {
            s.polynomials.push((format!("{of}, creep"), k.clone()));
        }
    }
    let m = match Mechanics::from_cable(cable) {
        Ok(m) => m,
        Err(e) => {
            s.notes.push(format!("NOT CHECKED — curves not drawn: {e}"));
            return s;
        }
    };
    let t = m.reference_temperature();
    s.temperature = t.celsius();
    match wire_curves::curves(cable, t, &[]) {
        Err(e) => s.notes.push(format!("NOT CHECKED — curves not drawn: {e}")),
        Ok(c) => {
            let end = c.lines[0].1.last().map_or(0.0, |p| p[0] / 100.0);
            for r in m.beyond_range(end, t) {
                s.notes.push(format!(
                    "The curve of the {} is given up to {:.2} % strain{}; the drawing goes on to \
                     {:.2} %.",
                    if r.component == "core" {
                        "core"
                    } else {
                        "outer strands"
                    },
                    r.max_strain * 100.0,
                    if r.held {
                        " (it stops rising there and is held flat beyond)"
                    } else {
                        ""
                    },
                    r.strain * 100.0
                ));
            }
            s.curves = c.lines;
            s.curves
                .extend(wire_curves::component_curves(cable, t).unwrap_or_default());
        }
    }
    let creep = s.curves.iter().any(|c| c.0 == "creep");
    for percent in PERCENT {
        let tension = Force::from_si(cable.rated_tensile_strength.si() * percent / 100.0);
        let at = |state: &MaterialState| m.strain(tension, t, state).ok().map(|e| e * 100.0);
        s.points.push([
            Some(percent),
            Some(tension.si() / 1e3),
            at(&MaterialState::Initial),
            creep.then(|| at(&MaterialState::Creep)).flatten(),
        ]);
    }
    if let Some(o) = ohl_cables::mechanics::curve_offset(cable) {
        s.notes.push(format!(
            "Its curves do not start at zero: the tension jumps by up to {:.1} kN near zero \
             strain (hot weather cases). Check the data.",
            o / 1e3
        ));
    }
    s
}

/// The wire types of the sections taken and of the jumpers of their
/// structures.
///
/// Expected cost: milliseconds per wire type (its curves sampled).
pub fn wire_data(inp: &Inputs<'_>) -> WireData {
    let line = inp.line;
    let taken = |id: &str| inp.sections.is_none_or(|s| s.contains(id));
    let wires = line.route_wires();
    let mut used: BTreeMap<&str, [Vec<String>; 2]> = BTreeMap::new();
    let mut at: BTreeSet<&str> = BTreeSet::new();
    let mut on: BTreeSet<&str> = BTreeSet::new();
    for (s, each) in line.sections.iter().zip(&wires.section_each) {
        if !taken(&s.id) {
            continue;
        }
        at.extend(s.points.iter().map(|p| p.structure.as_str()));
        on.insert(&s.id);
        for w in each {
            used.entry(w).or_default()[0].push(s.id.clone());
        }
    }
    // A jumper at their structures, or tapped on one of them or on a jumper
    // taken already (a chain of taps: until none is added).
    let mut held: BTreeSet<&str> = BTreeSet::new();
    loop {
        let before = held.len();
        for j in &line.jumpers {
            let its = [&j.from, &j.to].into_iter().any(|e| match e {
                JumperEnd::Wire(p) => at.contains(p.structure.as_str()),
                JumperEnd::Tap { tap: Tap::Span(r) } => on.contains(r.section.as_str()),
                JumperEnd::Tap {
                    tap: Tap::Jumper { jumper, .. },
                } => held.contains(jumper.as_str()),
            });
            if its || inp.sections.is_none() {
                held.insert(&j.id);
            }
        }
        if held.len() == before {
            break;
        }
    }
    for (j, w) in line.jumpers.iter().zip(&wires.jumpers) {
        if held.contains(j.id.as_str()) {
            used.entry(w).or_default()[1].push(j.id.clone());
        }
    }
    // Which file holds a wire: the first that reads it, as the library.
    let read: Vec<(&(String, String), Library)> = inp
        .files
        .iter()
        .filter_map(|f| {
            let mut l = Library::default();
            l.add_toml(Path::new(&f.0), &f.1).ok()?;
            Some((f, l))
        })
        .collect();
    let mut out = WireData::default();
    for (id, [sections, jumpers]) in used {
        let Some(cable) = inp.library.get(id) else {
            out.missing.push(format!(
                "NOT CHECKED — wire type {id} is not in the wire library: {}. Left out: its data, \
                 and every result of what hangs on it. Safe: a wire library with it.",
                used_words(&sections, &jumpers)
            ));
            continue;
        };
        // As the line computes it (its bimetallic model).
        let mut s = sheet(&line.bimetallic.apply(cable), id);
        s.fields = fields(cable);
        if !ohl_clearance::solve_notes::creeps(cable) {
            s.notes.push(
                "NOT ON THE SAFE SIDE — no creep data for its model: after creep it is computed \
                 as before it. Left out: the stretch that stays after years under tension. Why \
                 it is unsafe: the wire then hangs lower than computed. Safe: the maker's creep \
                 data in the wire file."
                    .into(),
            );
        }
        if let Some(((name, text), _)) = read.iter().find(|(_, l)| l.get(id).is_some()) {
            s.file.clone_from(name);
            s.head = head(text);
        }
        s.sections = sections;
        s.jumpers = jumpers;
        out.wires.push(s);
    }
    out
}

/// The most sections named with a wire type.
const NAMED: usize = 20;

/// "sections A, B; 3 jumpers".
fn used_words(sections: &[String], jumpers: &[String]) -> String {
    let mut out = Vec::new();
    if !sections.is_empty() {
        out.push(format!(
            "section{} {}{}",
            if sections.len() == 1 { "" } else { "s" },
            sections[..sections.len().min(NAMED)].join(", "),
            if sections.len() > NAMED {
                format!(" and {} more", sections.len() - NAMED)
            } else {
                String::new()
            }
        ));
    }
    if !jumpers.is_empty() {
        out.push(format!(
            "{} jumper{}",
            jumpers.len(),
            if jumpers.len() == 1 { "" } else { "s" }
        ));
    }
    out.join("; ")
}

/// How the values are defined.
pub fn definitions() -> Vec<String> {
    vec![
        "Every field of the wire types the sections taken and their structures' jumpers use, in \
         metric units whatever the wire file gives them in; an empty value: the file does not \
         give it, and the note says what the program does then."
            .into(),
        "Source: as the wire file gives it. A wire file has no field for a licence: what it says \
         of one stands in its source or in the comments at its head, shown here."
            .into(),
        "Curves: the tension of one wire against its strain at the temperature of its curves, as \
         the solver takes it, up to the rated tensile strength; the components' add up to the \
         wire's. After creep: the strain reached under a tension held for the time of the creep \
         curve (its source says how long, often 10 years)."
            .into(),
        "The data are the wire file's: the program checks that they can be computed with, not \
         that they are the maker's. Compare them with the maker's data sheet."
            .into(),
    ]
}

/// What is not on the safe side or not checked.
pub fn not_safe(inp: &Inputs<'_>, w: &WireData) -> Vec<String> {
    let mut out = w.missing.clone();
    for s in &w.wires {
        out.extend(
            s.notes
                .iter()
                .filter(|n| crate::warns(n))
                .map(|n| format!("{} ({})", n, s.id)),
        );
    }
    let used: BTreeSet<&str> = w.wires.iter().map(|s| s.id.as_str()).collect();
    out.extend(
        ohl_line::bimetallic_notes(inp.line, inp.library)
            .into_iter()
            .filter(|n| {
                crate::warns(n)
                    && used.iter().any(|id| {
                        n.contains(&format!("wire type {id} "))
                            || n.contains(&format!("wire {id} "))
                    })
            }),
    );
    out
}

/// What it holds, in one line.
pub fn verdict(w: &WireData) -> String {
    let mut out = format!(
        "{} wire type{}",
        w.wires.len(),
        if w.wires.len() == 1 { "" } else { "s" }
    );
    let without = w
        .wires
        .iter()
        .filter(|s| s.source.trim().is_empty())
        .count();
    if without > 0 {
        out.push_str(&format!(", {without} without a source"));
    }
    out.push('.');
    if !w.missing.is_empty() {
        out.push_str(&format!(
            " NOT CHECKED: {} not in the wire library.",
            w.missing.len()
        ));
    }
    out
}

/// A row per wire type and field (the values as read, then those derived).
pub fn table(w: &WireData) -> Table {
    let mut t = Table::new(vec![
        Column::text("Wire type"),
        Column::text("Field"),
        Column::text("Value"),
        Column::text("Note"),
    ]);
    for s in &w.wires {
        for f in s.fields.iter().chain(&s.derived) {
            t.row(vec![
                s.id.clone(),
                f.name.clone(),
                f.value.clone(),
                f.note.clone(),
            ]);
        }
    }
    t
}

/// The points of the curves drawn.
pub fn curves_table(w: &WireData) -> Table {
    let mut t = Table::new(vec![
        Column::text("Wire type"),
        Column::text("Curve"),
        Column::num("Strain (%)"),
        Column::num("Tension (kN)"),
    ]);
    for s in &w.wires {
        for (name, points) in &s.curves {
            for p in points {
                t.row(vec![s.id.clone(), name.clone(), fmt(p[0], 5), fmt(p[1], 3)]);
            }
        }
    }
    t
}

fn fields_table(fields: &[Field]) -> Table {
    let mut t = Table::new(vec![
        Column::text("Field"),
        Column::text("Value"),
        Column::text("Note"),
    ]);
    for f in fields {
        t.row(vec![f.name.clone(), f.value.clone(), f.note.clone()]);
    }
    t
}

/// The report of `w`, made from `inp`.
pub fn report(inp: &Inputs<'_>, w: &WireData, title: &str, date: &str) -> Report {
    let not_safe = not_safe(inp, w);
    let mut d = Document::new("Wire data", title, date);
    let words = crate::head_line(&verdict(w), &not_safe);
    let judged = Judgement::of(false, false, &not_safe);
    crate::head(&mut d, judged, words.clone(), &not_safe);
    d.h2("What it holds");
    d.list(definitions());
    for (k, s) in w.wires.iter().enumerate() {
        if k > 0 {
            d.blocks.push(Block::PageBreak);
        }
        d.h2(format!("{} ({})", s.name, s.id));
        let mut said = vec![
            format!("Used by {}.", used_words(&s.sections, &s.jumpers)),
            if s.source.trim().is_empty() {
                "Source: NOT GIVEN in the wire file.".to_owned()
            } else {
                format!("Source: {}", s.source)
            },
        ];
        if !s.file.is_empty() {
            said.push(format!("Wire file: {}", s.file));
        }
        said.extend(s.notes.iter().cloned());
        d.list(said);
        d.table(fields_table(&s.fields));
        d.h3("Derived from them, as the calculations take it");
        d.table(fields_table(&s.derived));
        if !s.polynomials.is_empty() {
            d.h3("Polynomials: stress = a₀ + a₁ ε + a₂ ε² + …");
            let most = s.polynomials.iter().map(|p| p.1.len()).max().unwrap_or(0);
            let mut columns = vec![Column::text("Curve")];
            columns.extend((0..most).map(|k| Column::num(format!("a{k}"))));
            let mut t = Table::new(columns);
            for (name, a) in &s.polynomials {
                let mut cells = vec![name.clone()];
                cells.extend((0..most).map(|k| a.get(k).map_or(String::new(), |v| number(*v))));
                t.row(cells);
            }
            d.table(t);
        }
        if !s.curves.is_empty() {
            d.blocks.push(Block::Figure {
                svg: wire_curves::svg(&s.curves, s.rts, s.temperature),
                caption: format!(
                    "Tension of one wire against its strain at {} °C, as the solver takes it.",
                    number(s.temperature)
                ),
            });
            let mut t = Table::new(vec![
                Column::num("Tension (% of rated)"),
                Column::num("Tension (kN)"),
                Column::num("Strain, initial (%)"),
                Column::num("Strain, after creep (%)"),
            ]);
            for [percent, kn, initial, creep] in &s.points {
                t.row(vec![
                    crate::opt(*percent, 0),
                    crate::opt(*kn, 2),
                    crate::opt(*initial, 4),
                    crate::opt(*creep, 4),
                ]);
            }
            d.table(t);
        }
        if !s.head.is_empty() {
            d.h3(format!("At the head of {}", s.file));
            d.blocks.push(Block::Pre(s.head.join("\n")));
        }
    }
    Report {
        document: d,
        table: table(w),
        others: vec![("curves", curves_table(w).into())],
        layers: None,
        verdict: words,
        not_safe,
        notes: definitions(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{example, root};

    /// Every wire type the example uses, its values those of the wire
    /// file, its source and the file's head shown, its curve drawn.
    #[test]
    fn the_wires_of_the_example() {
        let (line, library, _) = example();
        let files = files(&root().join("libraries/cables"));
        let inp = Inputs {
            line: &line,
            library: &library,
            files: &files,
            sections: None,
        };
        let w = wire_data(&inp);
        assert!(w.missing.is_empty(), "{:?}", w.missing);
        let used: BTreeSet<&str> = line.sections.iter().map(|s| s.cable.as_str()).collect();
        for id in used {
            let s = w.wires.iter().find(|s| s.id == id).unwrap();
            let cable = library.get(id).unwrap();
            let value = |name: &str| {
                &s.fields
                    .iter()
                    .chain(&s.derived)
                    .find(|f| f.name == name)
                    .unwrap_or_else(|| panic!("{name}"))
                    .value
            };
            let kn: f64 = value("Rated tensile strength")
                .strip_suffix(" kN")
                .unwrap()
                .parse()
                .unwrap();
            assert!((kn * 1e3 / cable.rated_tensile_strength.si() - 1.0).abs() < 1e-5);
            assert_eq!(s.source, cable.source.clone().unwrap());
            assert!(s.file.ends_with(".ohlw") && !s.head.is_empty());
            assert!(!s.curves.is_empty() && s.points.len() == PERCENT.len());
        }
        let r = report(&inp, &w, "Example", "2026-12-25");
        let html = r.document.html();
        assert_eq!(html.matches("<svg").count(), w.wires.len());
        assert!(!html.contains("http"));
        assert_eq!(r.document.judgement(), Judgement::ValuesOnly);
        // (The example's wires give no creep.)
        let no_creep = "NOT ON THE SAFE SIDE — no creep data for its model";
        assert_eq!(
            r.not_safe
                .iter()
                .filter(|n| n.starts_with(no_creep))
                .count(),
            w.wires.len()
        );
    }

    /// A wire with polynomials: its coefficients as the file gives them,
    /// the creep curve beside the initial one, the strains the solver's.
    #[test]
    fn a_wire_with_polynomials() {
        let library =
            Library::load(&root().join("examples/sagtension/synthetic-library/synthetic.ohlw"))
                .unwrap();
        let cable = library.get("synthetic").unwrap();
        let s = sheet(cable, "synthetic");
        let own = cable.outer.stress_strain.as_ref().unwrap();
        assert_eq!(s.polynomials[0].1, own.initial);
        assert!(s.curves.iter().any(|c| c.0 == "creep"));
        assert!(ohl_clearance::solve_notes::creeps(cable) && s.notes.is_empty());
        // The guide's picture (its wire is invented).
        if let Some(dir) = ohl_core::env::var_os("OHL_RENDER_PNG") {
            let svg = wire_curves::svg(&s.curves, s.rts, s.temperature).replacen(
                "<svg ",
                "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"background:#fff\" ",
                1,
            );
            std::fs::write(
                std::path::PathBuf::from(dir).join("wire-data-curve.svg"),
                svg,
            )
            .unwrap();
        }
        let m = Mechanics::from_cable(cable).unwrap();
        for [percent, kn, initial, creep] in &s.points {
            let t = Force::from_si(kn.unwrap() * 1e3);
            let e = m
                .strain(t, m.reference_temperature(), &MaterialState::Initial)
                .unwrap();
            assert!((initial.unwrap() - e * 100.0).abs() < 1e-9);
            assert!(creep.unwrap() > initial.unwrap(), "{percent:?}");
        }
    }

    /// A wire type the library does not hold is said, never left out in
    /// silence; the comments of a file's head only up to its first wire.
    #[test]
    fn a_missing_wire_is_said() {
        let (mut line, library, _) = example();
        line.sections[0].cable = "no-such-wire".into();
        let inp = Inputs {
            line: &line,
            library: &library,
            files: &[],
            sections: None,
        };
        let w = wire_data(&inp);
        assert_eq!(w.missing.len(), 1);
        let r = report(&inp, &w, "Example", "2026-12-25");
        assert_eq!(r.document.judgement(), Judgement::NotAllChecked);
        assert!(
            r.not_safe[0].contains("no-such-wire") && r.not_safe[0].contains(&line.sections[0].id)
        );
        assert_eq!(
            head("#\n# A\n#\n# B\n\nformat = \"x\"\n[[cable]]\n# C\n"),
            ["A", "", "B"]
        );
    }

    #[test]
    fn numbers_as_written() {
        for (v, t) in [
            (28.1432, "28.1432"),
            (138.8, "138.8"),
            (0.0, "0"),
            (-1234567.0, "-1234567"),
            (0.0000123456789, "0.0000123457"),
        ] {
            assert_eq!(number(v), t);
        }
    }
}
