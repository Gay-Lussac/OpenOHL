// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The member sizer's finer take-back and the legs spliced by the longest
//! piece (O49 questions 9 and 4, Decision (2026-12-06)): the validation
//! cases `structsize-007` and `structsize-008`
//! (`benchmarks/take-back-and-splices.toml` beside this crate, in the
//! benchmark format, run here: the calculation is the structure
//! application's, which the core's `ohl validate` cannot reach).

use std::path::Path;

use ohl_sections::SectionLibrary;
use ohl_structure_link::outline_members as outline;
use ohl_structure_link::sizing::{self, Settings, SizingInput, TakeBack};
use ohl_structure_loads::{LoadCaseRecipe, LoadTable};
use ohl_structures::{LibraryItem, StructureType};
use ohl_validation::{Calculation, Inputs, Outputs, Registry};

/// The structure and its library of a case's inputs (`model`, `sections`).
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

/// The leg width of equal angle `id`, mm.
fn leg_width(lib: &SectionLibrary, id: &str) -> f64 {
    match lib.section(id).map(|s| &s.shape) {
        Some(ohl_sections::Shape::EqualAngle { h, .. }) => (h * 1e3).round(),
        _ => f64::NAN,
    }
}

/// The sizer's answer for `text` with `settings`.
fn sized(text: &str, lib: &SectionLibrary, settings: &Settings) -> Result<sizing::Sizing, String> {
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = own_table(text, lib);
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    sizing::size(
        &SizingInput {
            structure: &t,
            text,
            dir: None,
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
}

/// The structure of `text` solves (every case of one full run).
fn solves(text: &str, lib: &SectionLibrary) -> Result<bool, String> {
    let t = StructureType::parse(Path::new("t.ohls"), text).map_err(|e| e.message)?;
    let (table, recipes) = own_table(text, lib);
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
    let run = ohl_structure_link::analyse_structure(
        &ohl_structure_link::RunInput {
            structure: &t,
            text,
            dir: None,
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
    Ok(run.cases.iter().all(|c| matches!(&c.fe, Some(Ok(_)))))
}

/// `structure.take_back` for `structsize-007`: the brace's final section
/// by each take-back rule, and the lightest section with which the
/// structure solves by brute force.
struct TakeBackCalculation;

impl Calculation for TakeBackCalculation {
    fn id(&self) -> &'static str {
        "structure.take_back"
    }

    fn description(&self) -> &'static str {
        "OHL-Structure's member sizer on a braced column whose lighter brace makes the structure \
         not solve, with each take-back rule (whole, halving, bisection), and a brute force over \
         the library's sections for the brace (the column kept)"
    }

    fn run(&self, i: &Inputs) -> Result<Outputs, String> {
        let (text, lib) = inputs(i)?;
        let mut out = Outputs::new();
        for rule in [TakeBack::Whole, TakeBack::Halving, TakeBack::Bisection] {
            let s = sized(
                &text,
                &lib,
                &Settings {
                    keep: vec!["col".into()],
                    take_back: rule,
                    ..Settings::default()
                },
            )?;
            let brace = s
                .groups
                .iter()
                .find(|g| g.group.name == "brace")
                .ok_or("no group brace")?;
            if !s.over_target.is_empty() {
                return Err(format!("{rule:?}: above the target: {:?}", s.over_target));
            }
            out.insert(rule.as_str().into(), leg_width(&lib, &brace.to));
            if rule == TakeBack::Halving {
                // The steps said in the group's words.
                let steps = brace
                    .why
                    .split("taken back ")
                    .nth(1)
                    .and_then(|w| w.split(' ').next())
                    .and_then(|n| n.parse::<f64>().ok())
                    .unwrap_or(1.0);
                out.insert("halving_steps".into(), steps);
            }
        }
        // Brute force: the brace at each section, lightest first.
        let mut lightest = f64::NAN;
        for sec in lib.sections.iter().map(|x| x.id.clone()) {
            let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
            for m in doc["member"].as_array_of_tables_mut().unwrap().iter_mut() {
                if m["id"].as_str() == Some("MS") {
                    m["section"] = toml_edit::value(sec.as_str());
                }
            }
            if solves(&doc.to_string(), &lib)? {
                lightest = leg_width(&lib, &sec);
                break;
            }
        }
        out.insert("lightest_solving".into(), lightest);
        Ok(out)
    }
}

/// `structure.splices` for `structsize-008`: the proposed leg groups and
/// their final sections without and with a longest piece.
struct SplicesCalculation;

impl Calculation for SplicesCalculation {
    fn id(&self) -> &'static str {
        "structure.splices"
    }

    fn description(&self) -> &'static str {
        "OHL-Structure's Create the members from the outline on a two-panel outline, without and \
         with a longest piece of 2 m: the proposed leg groups and their final sections"
    }

    fn run(&self, i: &Inputs) -> Result<Outputs, String> {
        let (text, lib) = inputs(i)?;
        let t = StructureType::parse(Path::new("t.ohls"), &text).map_err(|e| e.message)?;
        let (table, recipes) = own_table(&text, &lib);
        let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
        let create = |longest: Option<f64>| {
            outline::create(
                &outline::Input {
                    structure: &t,
                    text: &text,
                    dir: None,
                    sections: &lib,
                    table: &table,
                    recipes: &recipes,
                    cases: &cases,
                    settings: &outline::Settings {
                        longest_piece: longest,
                        ..outline::Settings::default()
                    },
                },
                &ohl_core::budget::Budget::new(),
                &|_| {},
            )
        };
        let final_of = |c: &outline::Creation, member: &str| -> Result<f64, String> {
            c.sizing
                .groups
                .iter()
                .find(|g| g.group.members.iter().any(|m| m == member))
                .map(|g| leg_width(&lib, &g.to))
                .ok_or(format!("no group with {member}"))
        };
        let leg_groups = |c: &outline::Creation| -> f64 {
            let names: std::collections::BTreeSet<&String> = ["AC", "CE", "BD", "DF"]
                .iter()
                .filter_map(|m| c.proposed.get(*m))
                .collect();
            names.len() as f64
        };
        let mut out = Outputs::new();
        let without = create(None)?;
        out.insert("leg_groups_without".into(), leg_groups(&without));
        out.insert("final_without".into(), final_of(&without, "CE")?);
        let with = create(Some(2.0))?;
        if with.left_bare() > 0 || !with.sizing.over_target.is_empty() {
            return Err("with the longest piece: a member left or above the target".into());
        }
        out.insert("leg_groups_with".into(), leg_groups(&with));
        out.insert("final_lower".into(), final_of(&with, "AC")?);
        out.insert("final_upper".into(), final_of(&with, "CE")?);
        let (_, sp) = outline::proposed_groups_with(&t, &outline::roles(&t), Some(2.0));
        out.insert("spliced_runs".into(), sp.runs as f64);
        out.insert("pieces".into(), sp.pieces as f64);
        Ok(out)
    }
}

/// The two validation cases, run as `ohl validate` runs the benchmark set.
#[test]
fn validation_cases_structsize_007_and_008() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("benchmarks");
    let cases = ohl_validation::load_cases(&root).unwrap();
    let mut registry = Registry::new();
    registry.register(Box::new(TakeBackCalculation));
    registry.register(Box::new(SplicesCalculation));
    for id in ["structsize-007", "structsize-008"] {
        assert!(cases.iter().any(|c| c.case.id == id), "{id}");
    }
    for c in cases
        .into_iter()
        .filter(|c| ["structsize-007", "structsize-008"].contains(&c.case.id.as_str()))
    {
        let r = ohl_validation::run_case(&registry, c);
        assert!(r.passed(), "{:#?}", r.outcome);
    }
}
