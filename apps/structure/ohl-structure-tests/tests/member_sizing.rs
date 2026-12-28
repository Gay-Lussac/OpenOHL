// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The member sizer (O49 stage 1) end to end through the link and the
//! bundled ASCE 10-97 plugin, and its validation case `structsize-001`
//! (`benchmarks/member-sizing.toml` beside this crate, in the benchmark
//! format, run here: the calculation is the structure application's, which
//! the core's `ohl validate` cannot reach): an invented plane truss of
//! three member groups whose sizer choice is proved the lightest passing
//! one by **brute force** — every combination of the library's six angles
//! for the three groups (6³ = 216 full runs of the structure), each kept
//! only when every member passes the code's check (usage ≤ 1 in the full
//! run), the code's limits (the plugin's `member-limits`) and the
//! joint-fit limits, the lightest kept compared with the sizer's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ohl_sections::SectionLibrary;
use ohl_structure_link::outline_members as outline;
use ohl_structure_link::plugin_check;
use ohl_structure_link::sizing::{self, Settings, SizingInput};
use ohl_structure_loads::{LoadCaseRecipe, LoadTable};
use ohl_structures::{LibraryItem, StructureType};
use ohl_validation::{Calculation, Inputs, Outputs, Registry};

/// The truss and its library of a case's inputs (`model`, `sections`).
fn inputs(i: &Inputs) -> Result<(String, SectionLibrary), String> {
    let model = i
        .get("model")
        .and_then(|v| v.as_str())
        .ok_or("no model")?
        .to_owned();
    let lib = SectionLibrary::parse(
        i.get("sections")
            .and_then(|v| v.as_str())
            .ok_or("no sections")?,
    )?;
    Ok((model, lib))
}

/// The structure's own load table (its [[load]]s: the case "model").
fn own_table(text: &str, lib: &SectionLibrary) -> (LoadTable, Vec<LoadCaseRecipe>) {
    ohl_structure_export::own_load_table(text, lib).unwrap()
}

/// A folder in the temporary one, removed when it is let go: the validation
/// cases run on a thread nobody waits for once it has answered, so what goes
/// with the end of a thread may be left where the program ends first
/// (2026-12-28: 188 folders a run).
struct Folder(PathBuf);

impl std::ops::Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A folder where the bundled plugin is found (the tests run in the
/// crate's folder, inside the source tree).
fn dir() -> Folder {
    // One of its own each time: the tests run side by side.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let name = format!("ohl-member-sizing-{}-{n}", std::process::id());
    let d = Folder(std::env::temp_dir().join(name));
    std::fs::create_dir_all(&*d).unwrap();
    d
}

/// The sizer's answer for `text`.
fn sized(text: &str, lib: &SectionLibrary) -> Result<sizing::Sizing, String> {
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = own_table(text, lib);
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    let d = dir();
    sizing::size(
        &SizingInput {
            structure: &t,
            text,
            dir: Some(&d),
            bolts: None,
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            settings: &Settings::default(),
        },
        &ohl_core::budget::Budget::new(),
    )
}

/// Whether the structure of `text` passes everything the sizer keeps to:
/// every member's usage ≤ 1 in a full run, the code's limits (compression
/// ones on members compressed), no joint-fit problem.
fn passes(text: &str, lib: &SectionLibrary) -> Result<bool, String> {
    passes_in(text, lib, &dir())
}

/// A folder as [`dir`] with the repository's example bolts (invented)
/// beside the structure: the bolts a member without bolts is checked with.
fn dir_with_bolts() -> Folder {
    let d = dir();
    std::fs::create_dir_all(d.join("Bolts")).unwrap();
    std::fs::write(
        d.join("Bolts/example-bolts.ohlb"),
        include_str!("../../../../libraries/bolts/example-bolts.ohlb"),
    )
    .unwrap();
    d
}

/// [`passes`] for a structure in folder `d` (its bolt library beside it).
fn passes_in(text: &str, lib: &SectionLibrary, d: &Path) -> Result<bool, String> {
    let d = d.to_path_buf();
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = own_table(text, lib);
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    let run = ohl_structure_link::analyse_structure(
        &ohl_structure_link::RunInput {
            structure: &t,
            text,
            dir: Some(&d),
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )?;
    let mut axial: BTreeMap<String, f64> = BTreeMap::new();
    let mut compressed: BTreeMap<String, bool> = BTreeMap::new();
    for (c, k) in run.cases.iter().zip(&cases) {
        let Some(Ok(r)) = &c.fe else {
            return Err(format!("{}: not solved", c.name));
        };
        for m in &r.members {
            if m.usage.is_none_or(|u| u > 1.0) {
                return Ok(false);
            }
            let a = axial.entry(m.id.clone()).or_default();
            *a = a.max(m.axial.abs() / k.strength);
            *compressed.entry(m.id.clone()).or_default() |= m.axial < 0.0;
        }
    }
    let bolts = ohl_structures::bolts::BoltLibrary::beside(&d).0;
    let model = ohl_structures_fe::Model::from_structure_type_with_bolts(text, lib, &bolts, None)?;
    let model = plugin_check::find(model, Some(&d))?;
    if let plugin_check::limits::Limits::Given { limits, .. } =
        plugin_check::limits::limits(&model)?
    {
        for l in limits {
            let id = &model.members[l.member].id;
            if (!l.compression || compressed[id]) && l.broken() {
                return Ok(false);
            }
        }
    }
    let ks: Vec<usize> = (0..model.members.len()).collect();
    let forces: Vec<f64> = model.members.iter().map(|m| axial[&m.id]).collect();
    let (fit, _) = sizing::joint_fit(
        &model,
        &ks,
        &forces,
        &sizing::FitRules::for_structure(&t, text, Some(&d)),
    );
    Ok(fit.is_empty())
}

/// The truss with the groups' sections `choice` (bottom, top, web).
fn with(text: &str, choice: [&str; 3]) -> String {
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
    for m in doc["member"].as_array_of_tables_mut().unwrap().iter_mut() {
        let g = m["group"].as_str().unwrap().to_owned();
        let s = match g.as_str() {
            "bottom" => choice[0],
            "top" => choice[1],
            _ => choice[2],
        };
        m["section"] = toml_edit::value(s);
    }
    doc.to_string()
}

/// The mass of the truss's members of `text`, kg (profile mass × length).
fn mass(text: &str, lib: &SectionLibrary) -> f64 {
    let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
    let at = |id: &str| {
        let n = t.nodes.iter().find(|n| n.id == id).unwrap();
        n.point.map(|v| v.si())
    };
    t.members
        .iter()
        .map(|m| {
            let (a, b) = (at(&m.nodes[0]), at(&m.nodes[1]));
            let l = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            let s = lib.section(m.section.as_deref().unwrap()).unwrap();
            s.properties().area * lib.material_of(s).unwrap().density * l
        })
        .sum()
}

/// `structure.size` for the validation case: the sizer's choice and the
/// brute force's.
struct SizeCalculation;

impl Calculation for SizeCalculation {
    fn id(&self) -> &'static str {
        "structure.size"
    }

    fn description(&self) -> &'static str {
        "OHL-Structure's member sizer on a structure (its own [[load]]s), with a brute force over \
         every combination of the library's sections for its groups (bottom, top, web)"
    }

    fn run(&self, i: &Inputs) -> Result<Outputs, String> {
        let (text, lib) = inputs(i)?;
        let s = sized(&text, &lib)?;
        let mut out = Outputs::new();
        out.insert("mass_total".into(), s.mass[1]);
        for g in &s.groups {
            out.insert(format!("mass_{}", g.group.name), g.mass[1]);
        }
        out.insert("over_target".into(), s.over_target.len() as f64);
        // Brute force: every combination, the lightest passing.
        let ids: Vec<String> = lib.sections.iter().map(|x| x.id.clone()).collect();
        let mut best: Option<(f64, [String; 3])> = None;
        for a in &ids {
            for b in &ids {
                for c in &ids {
                    let t = with(&text, [a, b, c]);
                    let m = mass(&t, &lib);
                    if best.as_ref().is_some_and(|x| x.0 <= m) {
                        continue;
                    }
                    if passes(&t, &lib)? {
                        best = Some((m, [a.clone(), b.clone(), c.clone()]));
                    }
                }
            }
        }
        let (m, choice) = best.ok_or("no combination passes")?;
        out.insert("brute_mass_total".into(), m);
        let chosen: Vec<String> = ["bottom", "top", "web"]
            .iter()
            .map(|n| {
                s.groups
                    .iter()
                    .find(|g| g.group.name == *n)
                    .map(|g| g.to.clone())
                    .unwrap_or_default()
            })
            .collect();
        out.insert("same_choice".into(), f64::from(u8::from(chosen == choice)));
        Ok(out)
    }
}

/// The answer of Create the members from the outline for `text`.
fn created(text: &str, lib: &SectionLibrary) -> Result<outline::Creation, String> {
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = own_table(text, lib);
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    let d = dir_with_bolts();
    outline::create(
        &outline::Input {
            structure: &t,
            text,
            dir: Some(&d),
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            settings: &outline::Settings::default(),
        },
        &ohl_core::budget::Budget::new(),
        &|_| {},
    )
}

/// The leg width of equal angle `id`, mm.
fn leg_width(lib: &SectionLibrary, id: &str) -> f64 {
    match lib.section(id).map(|s| &s.shape) {
        Some(ohl_sections::Shape::EqualAngle { h, .. }) => (h * 1e3).round(),
        _ => f64::NAN,
    }
}

/// `structure.create` for the validation case `structsize-006`: the
/// first and final choice of Create the members from the outline, and the
/// brute force's lightest passing combination for its three groups.
struct CreateCalculation;

const CREATED_GROUPS: [&str; 3] = ["leg-1", "horizontal-1", "diagonal-1"];

impl Calculation for CreateCalculation {
    fn id(&self) -> &'static str {
        "structure.create"
    }

    fn description(&self) -> &'static str {
        "OHL-Structure's Create the members from the outline on a level 2 structure (its own \
         [[load]]s), with a brute force over every combination of the library's sections for \
         its proposed groups (leg-1, horizontal-1, diagonal-1)"
    }

    fn run(&self, i: &Inputs) -> Result<Outputs, String> {
        let (text, lib) = inputs(i)?;
        let c = created(&text, &lib)?;
        let mut out = Outputs::new();
        let of = |name: &str| {
            c.groups
                .iter()
                .position(|g| g.name == name)
                .ok_or(format!("no group {name}"))
        };
        for (name, key) in CREATED_GROUPS.iter().zip(["leg", "horizontal", "diagonal"]) {
            let k = of(name)?;
            out.insert(format!("first_{key}"), leg_width(&lib, &c.groups[k].first));
            out.insert(
                format!("final_{key}"),
                leg_width(&lib, &c.sizing.groups[k].to),
            );
        }
        out.insert("left_bare".into(), c.left_bare() as f64);
        out.insert("over_target".into(), c.sizing.over_target.len() as f64);
        out.insert("mass_total".into(), c.sizing.mass[1]);
        let applied = outline::apply(&text, &c, &c.takeable())?;
        let t = StructureType::parse(Path::new("t.ohls"), &applied).map_err(|e| e.message)?;
        out.insert(
            "level_after".into(),
            match t.detail() {
                ohl_structures::Detail::Stick => 1.0,
                ohl_structures::Detail::Outline => 2.0,
                ohl_structures::Detail::Design => 3.0,
                ohl_structures::Detail::Joints => 4.0,
            },
        );
        // Brute force on the applied structure (its groups and classes):
        // every combination, the lightest passing.
        let with = |choice: [&str; 3]| -> String {
            let mut doc: toml_edit::DocumentMut = applied.parse().unwrap();
            for m in doc["member"].as_array_of_tables_mut().unwrap().iter_mut() {
                let g = m["group"].as_str().unwrap().to_owned();
                let k = CREATED_GROUPS.iter().position(|n| *n == g).unwrap();
                m["section"] = toml_edit::value(choice[k]);
            }
            doc.to_string()
        };
        let ids: Vec<String> = lib.sections.iter().map(|x| x.id.clone()).collect();
        let mut best: Option<(f64, [String; 3])> = None;
        for a in &ids {
            for b in &ids {
                for d in &ids {
                    let t = with([a, b, d]);
                    let m = mass(&t, &lib);
                    if best.as_ref().is_some_and(|x| x.0 <= m) {
                        continue;
                    }
                    if passes_in(&t, &lib, &dir_with_bolts())? {
                        best = Some((m, [a.clone(), b.clone(), d.clone()]));
                    }
                }
            }
        }
        let (m, choice) = best.ok_or("no combination passes")?;
        out.insert("brute_mass_total".into(), m);
        let chosen: Vec<String> = CREATED_GROUPS
            .iter()
            .map(|n| of(n).map(|k| c.sizing.groups[k].to.clone()))
            .collect::<Result<_, _>>()?;
        out.insert("same_choice".into(), f64::from(u8::from(chosen == choice)));
        Ok(out)
    }
}

/// The validation case of stage 2 (`benchmarks/outline-members.toml`).
#[test]
fn validation_case_structsize_006() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks");
    let cases = ohl_validation::load_cases(&root).unwrap();
    assert!(cases.iter().any(|c| c.case.id == "structsize-006"));
    let mut registry = Registry::new();
    registry.register(Box::new(CreateCalculation));
    for c in cases.into_iter().filter(|c| c.case.id == "structsize-006") {
        let r = ohl_validation::run_case(&registry, c);
        assert!(r.passed(), "{:#?}", r.outcome);
    }
}

/// The validation case, run as `ohl validate` runs the benchmark set.
#[test]
fn validation_case_structsize_001() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks");
    let cases = ohl_validation::load_cases(&root).unwrap();
    assert!(cases.iter().any(|c| c.case.id == "structsize-001"));
    let mut registry = Registry::new();
    registry.register(Box::new(SizeCalculation));
    for c in cases.into_iter().filter(|c| c.case.id == "structsize-001") {
        let r = ohl_validation::run_case(&registry, c);
        assert!(r.passed(), "{:#?}", r.outcome);
    }
}

/// The sizer through the bundled plugin: no member above the target, the
/// code's limits checked (no NOT ON THE SAFE SIDE note), the proposal's
/// text the structure with every change.
#[test]
fn the_bundled_code_sizes_the_truss() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks/member-sizing.toml");
    let cases =
        ohl_validation::parse_cases(&root, &std::fs::read_to_string(&root).unwrap()).unwrap();
    let (text, lib) = inputs(&cases[0].case.inputs).unwrap();
    let s = sized(&text, &lib).unwrap();
    assert!(s.over_target.is_empty(), "{:?}", s.over_target);
    assert!(
        !s.notes
            .iter()
            .any(|n| n.starts_with("NOT ON THE SAFE SIDE")),
        "{:?}",
        s.notes
    );
    assert!(s.mass[1] < s.mass[0]);
    assert!(passes(&s.text, &lib).unwrap());
    // The CLI's lines.
    let lines = sizing::summary(&s);
    assert!(lines[0].contains("group(s) changed"), "{lines:?}");
}

/// The outline frame of `structsize-006` with light loads of its own and a
/// storm: a wind of `kpa` kPa from the left on its members (far beyond any
/// real one, the frame being 1.2 m high), which governs it.
fn windy_frame(kpa: f64) -> (String, SectionLibrary) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks/outline-members.toml");
    let cases =
        ohl_validation::parse_cases(&root, &std::fs::read_to_string(&root).unwrap()).unwrap();
    let (text, lib) = inputs(&cases[0].case.inputs).unwrap();
    let text = text
        .replace(
            "\"20 kN\", \"0 kN\", \"-160 kN\"",
            "\"1 kN\", \"0 kN\", \"-5 kN\"",
        )
        .replace(
            "\"0 kN\", \"0 kN\", \"-160 kN\"",
            "\"0 kN\", \"0 kN\", \"-5 kN\"",
        );
    assert_eq!(text.matches("-5 kN").count(), 2);
    (
        format!(
            "{text}\n[[load_case]]\nname = \"storm\"\n[[load_case.structure.wind]]\n\
             from = \"left\"\npressure = \"{kpa} kPa\"\n"
        ),
        lib,
    )
}

/// Per member of `text` its largest usage in Results' run of the file: its
/// load table worked out for the sections it has.
fn results(text: &str, lib: &SectionLibrary, d: &Path) -> BTreeMap<String, f64> {
    let (table, recipes) = own_table(text, lib);
    results_with(text, lib, d, &table, &recipes)
}

fn results_with(
    text: &str,
    lib: &SectionLibrary,
    d: &Path,
    table: &LoadTable,
    recipes: &[LoadCaseRecipe],
) -> BTreeMap<String, f64> {
    let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
    let cases = ohl_structure_link::cases_to_run(table, recipes, None);
    let run = ohl_structure_link::analyse_structure(
        &ohl_structure_link::RunInput {
            structure: &t,
            text,
            dir: Some(d),
            sections: lib,
            table,
            recipes,
            cases: &cases,
            extension: None,
            bolts: None,
            feet: None,
            legs: None,
        },
        &ohl_structures_fe::default_budget(),
    )
    .unwrap();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for c in &run.cases {
        for m in &c.fe.as_ref().unwrap().as_ref().unwrap().members {
            let u = out.entry(m.id.clone()).or_default();
            *u = u.max(m.usage.unwrap());
        }
    }
    out
}

/// The usage each group of `s` is proposed with is the one Results gives
/// for the same sections, to the digit.
fn same_as_results(s: &sizing::Sizing, results: &BTreeMap<String, f64>) {
    for g in &s.groups {
        let u = g
            .group
            .members
            .iter()
            .map(|m| results[m])
            .fold(0.0, f64::max);
        assert_eq!(
            g.usage[1],
            Some(u),
            "{}: {} proposed, Results on the same sections beside it",
            g.group.name,
            g.to
        );
    }
}

/// Create the members from the outline and Choose the members take the
/// wind on the body of the sections they choose (2026-12-21): the usage
/// they say is the one Results gives for the file they make. Before, the
/// load table's of the outline (no section: no wind at all) and of the old
/// sections: too low.
#[test]
fn the_usage_said_is_the_results_one_with_the_wind_on_the_chosen_sections() {
    let d = dir_with_bolts();
    let mut masses = Vec::new();
    for kpa in [100.0, 600.0] {
        let (text, lib) = windy_frame(kpa);
        let c = created(&text, &lib).unwrap();
        assert_eq!(c.left_bare(), 0);
        let made = outline::apply(&text, &c, &c.takeable()).unwrap();
        let of = results(&made, &lib, &d);
        same_as_results(&c.sizing, &of);
        assert!(of.values().all(|u| *u <= 1.0), "{of:?}");
        masses.push(c.sizing.mass[1]);
        // Sized again from its smallest section everywhere (little wind)
        // and from its largest (much): the same usage as Results' both
        // times.
        for all in ["L40x4", "L80x8"] {
            let mut doc: toml_edit::DocumentMut = made.parse().unwrap();
            for m in doc["member"].as_array_of_tables_mut().unwrap().iter_mut() {
                m["section"] = toml_edit::value(all);
            }
            let start = doc.to_string();
            let t = StructureType::parse(Path::new("t.ohls"), &start).unwrap();
            let (table, recipes) = own_table(&start, &lib);
            let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
            let s = sizing::size(
                &SizingInput {
                    structure: &t,
                    text: &start,
                    dir: Some(&d),
                    bolts: None,
                    sections: &lib,
                    table: &table,
                    recipes: &recipes,
                    cases: &cases,
                    extension: None,
                    settings: &Settings::default(),
                },
                &ohl_core::budget::Budget::new(),
            )
            .unwrap();
            assert!(
                s.groups.iter().any(|g| g.changed()),
                "from {all}: {:?}",
                s.groups
            );
            same_as_results(&s, &results(&s.text, &lib, &d));
        }
    }
    assert!(masses[1] > masses[0], "more wind, more steel: {masses:?}");
}

/// A wind typed by hand on a member stays as typed whatever section is
/// chosen; the others are worked out again.
#[test]
fn a_load_typed_on_a_member_stays_as_typed() {
    let d = dir_with_bolts();
    let (text, lib) = windy_frame(20.0);
    let made = {
        let c = created(&text, &lib).unwrap();
        outline::apply(&text, &c, &c.takeable()).unwrap()
    };
    let mut doc: toml_edit::DocumentMut = made.parse().unwrap();
    for m in doc["member"].as_array_of_tables_mut().unwrap().iter_mut() {
        m["section"] = toml_edit::value("L80x8");
    }
    let start = doc.to_string();
    let (mut table, recipes) = own_table(&start, &lib);
    let row = table
        .rows
        .iter()
        .find(|r| r.case == "storm" && r.label == "CD")
        .unwrap();
    let mut typed = ohl_structure_loads::Override::of(row);
    typed.force = [1234.0, 0.0, 0.0];
    table.apply(&[typed.clone()]);
    let t = StructureType::parse(Path::new("t.ohls"), &made).unwrap();
    let now = ohl_structure_link::loads_on::table_on(&table, &recipes, &t, &made, Some(&d), &lib);
    let (mut fresh, _) = own_table(&made, &lib);
    fresh.apply(&[typed]);
    assert_eq!(now.rows.len(), fresh.rows.len());
    let force = |t: &LoadTable, m: &str| {
        t.rows
            .iter()
            .find(|r| r.case == "storm" && r.label == m)
            .unwrap()
            .force
    };
    for (a, b) in now.rows.iter().zip(&fresh.rows) {
        assert_eq!((&a.case, &a.label, a.force), (&b.case, &b.label, b.force));
    }
    assert_eq!(force(&now, "CD"), [1234.0, 0.0, 0.0]);
    assert!(
        force(&now, "BD")[0] < force(&table, "BD")[0],
        "narrower: less wind"
    );
}

/// An invented leg in two pieces of 1.5 m, 250 kN down it, its middle held
/// by a strut along each axis (2.92 m to its foot), with a small push into
/// both struts; angles from 40 to 100 mm.
fn held_leg() -> (String, SectionLibrary) {
    let mut lib = String::from(
        "format = \"ohl-sections\"\nversion = 1\nname = \"Angles (invented)\"\n\
         default_material = \"s355\"\n[[material]]\nid = \"s355\"\nname = \"Steel (invented)\"\n\
         elasticity = \"210 GPa\"\nshear_modulus = \"81 GPa\"\ndensity = \"7850 kg/m3\"\n\
         yield = \"355 MPa\"\nultimate = \"510 MPa\"\n",
    );
    for (b, t) in [
        (40, 4),
        (45, 4),
        (50, 5),
        (60, 6),
        (70, 7),
        (80, 8),
        (90, 9),
        (100, 10),
    ] {
        lib.push_str(&format!(
            "[[section]]\nid = \"L{b}x{t}\"\nshape = \"equal_angle\"\nh = \"{b} mm\"\n\
             t = \"{t} mm\"\nr = \"{} mm\"\n",
            t + 1
        ));
    }
    let mut text = String::from(
        "format = \"ohl-structure\"\nversion = 21\nid = \"held-leg\"\n\
         name = \"Held leg (invented)\"\nkind = \"lattice\"\n[analysis]\nself_weight = false\n",
    );
    for (id, at, support) in [
        ("A", ["0 m", "0 m", "0 m"], "support = \"pinned\"\n"),
        ("X", ["2.5 m", "0 m", "0 m"], "support = \"pinned\"\n"),
        ("Y", ["0 m", "2.5 m", "0 m"], "support = \"pinned\"\n"),
        ("M", ["0 m", "0 m", "1.5 m"], ""),
        ("C", ["0 m", "0 m", "3 m"], "support = [\"x\", \"y\"]\n"),
    ] {
        text.push_str(&format!(
            "[[node]]\nid = \"{id}\"\npoint = {at:?}\n{support}"
        ));
    }
    for (id, nodes, section, group, class) in [
        ("low", ["A", "M"], "L90x9", "leg", "leg"),
        ("high", ["M", "C"], "L90x9", "leg", "leg"),
        ("SX", ["M", "X"], "L50x5", "strut", "bracing"),
        ("SY", ["M", "Y"], "L50x5", "strut", "bracing"),
    ] {
        text.push_str(&format!(
            "[[member]]\nid = \"{id}\"\nnodes = {nodes:?}\nsection = \"{section}\"\n\
             group = \"{group}\"\ndesign = {{ class = \"{class}\", \
             bolts = {{ diameter = \"16 mm\", count = 4 }} }}\n"
        ));
    }
    text.push_str(
        "[[load]]\nnode = \"C\"\nforce = [\"0 kN\", \"0 kN\", \"-250 kN\"]\n\
         [[load]]\nnode = \"M\"\nforce = [\"3 kN\", \"3 kN\", \"0 kN\"]\n",
    );
    (text, SectionLibrary::parse(&lib).unwrap())
}

/// The sizer's answer for `text` with `settings`.
fn sized_with(text: &str, lib: &SectionLibrary, settings: &Settings) -> sizing::Sizing {
    let t = StructureType::parse(Path::new("t.ohls"), text).unwrap();
    let (table, recipes) = own_table(text, lib);
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    let d = dir();
    sizing::size(
        &SizingInput {
            structure: &t,
            text,
            dir: Some(&d),
            bolts: None,
            sections: lib,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            settings,
        },
        &ohl_core::budget::Budget::new(),
    )
    .unwrap()
}

/// A leg is not given up because its bracing had no section yet
/// (2026-12-21). The force starts the leg near the end of its list, the
/// struts start at its lightest; while they are over their own KL/r of 200
/// they do not hold the leg, whose 3 m are then above L/r 150 with every
/// section. Before, the leg came to the end of its list there and was left
/// as it was.
#[test]
fn a_leg_waits_for_the_section_of_its_bracing() {
    let (text, lib) = held_leg();
    let s = sized_with(&text, &lib, &Settings::default());
    let of = |name: &str| s.groups.iter().find(|g| g.group.name == name).unwrap();
    let (leg, strut) = (of("leg"), of("strut"));
    assert_eq!(strut.basis, sizing::Basis::Passes, "{strut:?}");
    assert_eq!(leg.basis, sizing::Basis::Passes, "{leg:?}");
    assert!(s.over_target.is_empty(), "{:?}", s.over_target);
    // The lightest for the leg with those struts: the next lighter fails.
    assert!(passes(&s.text, &lib).unwrap());
    let ids = [
        "L40x4", "L45x4", "L50x5", "L60x6", "L70x7", "L80x8", "L90x9", "L100x10",
    ];
    let at = ids.iter().position(|i| *i == leg.to).unwrap();
    let lighter = s.text.replace(
        &format!("section = \"{}\"\ngroup = \"leg\"", ids[at]),
        &format!("section = \"{}\"\ngroup = \"leg\"", ids[at - 1]),
    );
    assert_ne!(lighter, s.text);
    assert!(!passes(&lighter, &lib).unwrap_or(false));
}

/// With struts kept too slender to hold it no section holds the leg: given
/// up, and the reason names the limit, its value, the member and the struts
/// that may not count.
#[test]
fn a_leg_given_up_says_which_limit_and_what_holds_it() {
    let (text, lib) = held_leg();
    let s = sized_with(
        &text,
        &lib,
        &Settings {
            keep: vec!["strut".into()],
            ..Settings::default()
        },
    );
    let leg = s.groups.iter().find(|g| g.group.name == "leg").unwrap();
    assert_eq!(leg.basis, sizing::Basis::Left, "{leg:?}");
    assert_eq!(leg.to, "L90x9");
    for part in [
        "the other groups as chosen",
        "L100x10, member ",
        "L/r, the slenderness of a leg",
        "above 150",
        "at M by SX (over a limit itself, so it may not count: KL/r",
        "above 200",
        "SY (over a limit itself",
    ] {
        assert!(leg.why.contains(part), "{part}: {}", leg.why);
    }
}
