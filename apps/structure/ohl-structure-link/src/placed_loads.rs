// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The loads a placed structure is solved with** (moved here 2026-12-23
//! from the application's Load cases tab, unchanged: the application and the
//! run over the structures of a line, [`crate::many_placed`], work them out
//! with the same function). From the line's values at the structure, its own
//! load cases, those of the line's load case library, those a design-code
//! plugin made ([`crate::made_cases`]) and the values typed over the table:
//! the load table and the recipes a run takes ([`PlacedLoads`]).

use std::path::{Path, PathBuf};

use ohl_structure_loads::{
    At, LineQuantity, LineValues, LoadCaseRecipe, LoadRecipe, LoadRow, LoadTable, MissingWire,
    Override, Pick, PlacedValues, Source, StructureLoadCases, evaluate_with_areas, incomplete_text,
    older_file_part, older_overrides_path, overrides_path, resolve_line_pressures, set_aside_path,
};
use ohl_structures::StructureType;

use crate::made_cases::MadeCases;
use crate::{SectionAreas, SectionLibrary};

/// What the loads are worked out from.
pub struct LoadsFrom<'a> {
    /// The structure.
    pub structure: &'a StructureType,
    /// Its file's text.
    pub text: &'a str,
    /// Its folder.
    pub dir: Option<&'a Path>,
    /// The section library (member areas for surface loads).
    pub sections: &'a SectionLibrary,
    /// The line's values at the placed structure (empty: opened alone).
    pub line: &'a LineValues,
    /// The line-values file (its cases, what is missing).
    pub info: Option<&'a PlacedValues>,
    /// The load cases a design-code plugin made for it.
    pub made: Option<&'a MadeCases>,
    /// They are those of the line and the structure of now: else the line's
    /// load cases they take the place of are run too.
    pub made_is_current: bool,
    /// The values typed over the table ([`typed_values`]).
    pub typed: &'a [Override],
}

/// The recipes as read, the table as evaluated and with the typed values.
#[derive(Debug, Clone)]
pub struct PlacedLoads {
    /// The structure's own load cases (or why they do not read).
    pub recipes: Result<Vec<LoadCaseRecipe>, String>,
    /// The table before the typed values.
    pub evaluated: LoadTable,
    /// The table a run solves.
    pub table: LoadTable,
    /// The line's cases in the table: (its name in the table, the line's
    /// case).
    pub line_cases: Vec<(String, String)>,
    /// What a run solves with: the recipes, then the line cases' wind on
    /// the body, every pressure of the line written in
    /// ([`resolve_line_pressures`]).
    pub run_recipes: Vec<LoadCaseRecipe>,
    /// The placed structure's cases of the line's load case library
    /// ([`library_cases`]).
    pub library: Vec<LoadCaseRecipe>,
    /// Typed values that land on no row (2026-11-14): not applied, shown
    /// apart to be moved ([`LoadTable::apply_landing`]).
    pub stray: Vec<Override>,
    /// The values typed over the table, as they are to be kept: those of a
    /// made case that is made two ways now are on each of them
    /// ([`MadeCases::carried`]).
    pub typed: Vec<Override>,
}

/// The file the typed values of placed structure `placed` are read from:
/// where they are written ([`overrides_path`]), else, while nothing is
/// there, where they were before 2026-12-24.
pub fn typed_file(structure_file: &Path, placed: Option<&str>) -> PathBuf {
    let at = overrides_path(structure_file, placed);
    if at.exists() {
        return at;
    }
    (placed.and_then(|id| older_overrides_path(structure_file, id)))
        .filter(|older| older.exists())
        .unwrap_or(at)
}

/// Rows typed over a load table, and the placed structure the file says
/// they are of.
type Rows = (Vec<Override>, Option<String>);

/// What the file of typed values at `at` holds; none: no such file.
fn typed_in(at: &Path) -> Result<Option<Rows>, String> {
    if !at.exists() {
        return Ok(None);
    }
    let named = |e: String| format!("{}: {e}", at.display());
    let text = std::fs::read_to_string(at).map_err(|e| named(e.to_string()))?;
    let table = LoadTable::from_csv(&text).map_err(named)?;
    let of = LoadTable::csv_of(&text).map_err(named)?;
    Ok(Some((table.rows.iter().map(Override::of).collect(), of)))
}

/// Why the typed values in `at`, which do not say whose they are, are not
/// taken for `id`: they can be of `others` as well.
fn of_two(at: &Path, id: &str, others: &[String]) -> String {
    let whose = if others.is_empty() {
        format!(
            "{id} or of another structure of its type (opened without the line, nobody can say)"
        )
    } else {
        format!("{id} or of {}", others.join(", "))
    };
    format!(
        "{}: the loads typed by hand in it are of {whose}: the file, written before 2026-12-24, \
         does not say of which. They are taken for NONE of them. Where they are of {id}, take \
         them over in OHL-Structure (Load cases \u{203a} Import table\u{2026}) and save; saved \
         without them, {id} has none",
        at.display()
    )
}

/// The values typed over the load table of placed structure `placed` (none:
/// the structure on its own), kept beside its structure file. `alike`: the
/// other structures of the line that a file written before 2026-12-24 can be
/// of ([`PlacedValues::named_alike`]; none: not known).
///
/// Refused: a file that says it is of another structure, and one that does
/// not say whose it is and can be of two (which, in the error).
pub fn typed_values(
    structure_file: &Path,
    placed: Option<&str>,
    alike: Option<&[String]>,
) -> Result<Vec<Override>, String> {
    let at = overrides_path(structure_file, placed);
    let Some(id) = placed else {
        return match typed_in(&at)? {
            Some((_, Some(of))) => Err(format!(
                "{}: the loads typed by hand in it are of {of}, not of the structure on its own",
                at.display()
            )),
            found => Ok(found.map(|f| f.0).unwrap_or_default()),
        };
    };
    // Whether a file that does not say whose it is can be of another one.
    let doubt = || match alike {
        Some(others) => (!others.is_empty()).then_some(others),
        None => older_file_part(id).contains('_').then_some(&[][..]),
    };
    if let Some((rows, of)) = typed_in(&at)? {
        return match of {
            Some(of) if of != id => Err(format!(
                "{}: the loads typed by hand in it are of {of}, not of {id}",
                at.display()
            )),
            None if !rows.is_empty() => doubt().map_or(Ok(rows), |o| Err(of_two(&at, id, o))),
            _ => Ok(rows),
        };
    }
    if let Some(older) = older_overrides_path(structure_file, id)
        && let Some((rows, None)) = typed_in(&older)?
        && !rows.is_empty()
    {
        return doubt().map_or(Ok(rows), |o| Err(of_two(&older, id, o)));
    }
    let aside = set_aside_path(structure_file, id);
    if aside.exists() {
        return Err(of_two(&aside, id, alike.unwrap_or_default()));
    }
    Ok(Vec::new())
}

/// Writes the values typed over the load table of placed structure `placed`
/// (none: the structure on its own) to its own file, which says whose they
/// are. A file there that can be of two structures goes aside first
/// ([`set_aside_path`]): what was typed stays.
pub fn keep_typed(
    structure_file: &Path,
    placed: Option<&str>,
    alike: Option<&[String]>,
    typed: &[Override],
) -> Result<(), String> {
    let at = overrides_path(structure_file, placed);
    let table = Override::table(typed);
    let text = placed.map_or_else(|| table.to_csv(), |id| table.to_csv_of(id));
    if let Some(id) = placed
        && alike.is_some_and(|o| !o.is_empty())
        && matches!(typed_in(&at), Ok(Some((rows, None))) if !rows.is_empty())
    {
        let aside = set_aside_path(structure_file, id);
        if !aside.exists() {
            std::fs::rename(&at, &aside).map_err(|e| format!("{}: {e}", aside.display()))?;
        }
    }
    ohl_structure_edit::write_whole(&at, text.as_bytes())
        .map_err(|e| format!("{}: {e}", at.display()))
}

impl PlacedLoads {
    /// The loads of `from`.
    ///
    /// Expected cost: the model built once where a load acts on the members
    /// (some milliseconds for a few hundred), then every case's rows.
    pub fn of(from: &LoadsFrom) -> Self {
        let t = from.structure;
        let recipes = StructureLoadCases::from_structure(t);
        let cases = recipes.as_deref().unwrap_or(&[]);
        let names: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
        let order = from.info.map_or(&[][..], |i| &i.cases[..]);
        let missing = from.info.map_or(&[][..], |i| &i.missing[..]);
        // The placed structure's cases of the line's load case library
        // (decided 2026-11-03: "The library's cases"): its load cases, the
        // structure's own recipes extra; their line cases are taken by
        // them (no rows or body wind of their own).
        let mut library = library_cases(from.info, &names);
        let mut covered: Vec<String> = library
            .iter()
            .flat_map(|c| c.line.iter().map(|l| l.result.clone()))
            .collect();
        // Those the made cases take the place of are not run beside them,
        // unless the made ones are not the line's of now.
        if let Some(m) = from.made.filter(|_| from.made_is_current) {
            library.retain(|c| !takes_place_of(m, c));
            covered.extend(m.replaces.iter().cloned());
        }
        let taken: Vec<String> = names
            .iter()
            .cloned()
            .chain(library.iter().map(|c| c.name.clone()))
            .chain(from.line.values.iter().map(|v| v.case.clone()))
            .collect();
        let made = from.made.map_or_else(Vec::new, |m| m.recipes(&taken));
        let (mut evaluated, mut line_cases) = line_rows(from.line, order, &names, missing);
        evaluated.rows.retain(|r| !covered.contains(&r.case));
        line_cases.retain(|(_, c)| !covered.contains(c));
        // The line cases' wind on the body: on the members (rows) when
        // there are some, on a pole (the run) in any case.
        let line_wind = line_wind_recipes(&line_cases, from.line);
        let mut all: Vec<LoadCaseRecipe> = library.clone();
        all.extend(made.iter().cloned());
        all.extend(cases.iter().cloned());
        if !t.members.is_empty() {
            all.extend(line_wind.iter().cloned());
        }
        // Member areas only when a load needs them (the model is built).
        let surface = all.iter().any(ohl_structure_loads::needs_members);
        let of_recipes = if surface {
            let areas = SectionAreas::new(t, from.text, from.dir, from.sections);
            evaluate_with_areas(&all, t, from.line, &areas)
        } else {
            evaluate_with_areas(&all, t, from.line, &ohl_structure_loads::NoAreas)
        };
        let run_recipes = resolve_line_pressures(
            &library
                .iter()
                .chain(&made)
                .cloned()
                .chain(cases.iter().cloned())
                .chain(line_wind)
                .collect::<Vec<_>>(),
            from.line,
        );
        evaluated.rows.extend(of_recipes.rows);
        // The structure's own cases without any load: made to hold typed
        // values (Make it a load case); typed values of another case land
        // on its rows only.
        let typed_cases: Vec<&str> = cases
            .iter()
            .map(|c| c.name.as_str())
            .filter(|n| !evaluated.rows.iter().any(|r| r.case == *n))
            .collect();
        let mut table = evaluated.clone();
        let typed = from.made.map_or_else(
            || from.typed.to_vec(),
            |m| {
                let there =
                    |n: &str| names.iter().any(|x| x == n) || evaluated.case(n).next().is_some();
                let off = |o: &Override| {
                    (evaluated.rows.iter())
                        .any(|r| o.is_over(r) && r.note.starts_with(ohl_structure_loads::NOT_HUNG))
                };
                m.carried(from.typed, &taken, there, off)
            },
        );
        let stray = table.apply_landing(&typed, &typed_cases);
        Self {
            recipes,
            evaluated,
            table,
            line_cases,
            run_recipes,
            library,
            stray,
            typed,
        }
    }
}

/// The line's forces as rows of the load table: per line case (in the
/// line's order, then any other) and attachment point, the transverse,
/// longitudinal and vertical forces as the line computed them — factored
/// where the line factors the case. A line case with the name of a
/// recipe (`recipes`) is called "NAME (line)". A case with wires at the
/// structure not solved (`missing`) has its rows' note start with
/// `incomplete: S12 not solved` (its forces lack theirs). The rows and
/// the line's cases as (name in the table, line case).
pub fn line_rows(
    line: &LineValues,
    order: &[String],
    recipes: &[String],
    missing: &[MissingWire],
) -> (LoadTable, Vec<(String, String)>) {
    let mut cases: Vec<String> = order
        .iter()
        .filter(|c| line.values.iter().any(|v| &v.case == *c))
        .cloned()
        .collect();
    for v in &line.values {
        if !cases.contains(&v.case) {
            cases.push(v.case.clone());
        }
    }
    let mut table = LoadTable::default();
    let mut names = Vec::new();
    for c in cases {
        let name = if recipes.contains(&c) {
            format!("{c} (line)")
        } else {
            c.clone()
        };
        for p in &line.points {
            let get = |q| line.get(&c, &p.label, &p.sets, q);
            let factored = [
                LineQuantity::TransverseFactored,
                LineQuantity::LongitudinalFactored,
                LineQuantity::VerticalFactored,
            ]
            .map(get);
            let plain = [
                LineQuantity::Transverse,
                LineQuantity::Longitudinal,
                LineQuantity::Vertical,
            ]
            .map(get);
            let is_factored = factored.iter().any(Option::is_some);
            let force = if is_factored { factored } else { plain };
            if force.iter().all(Option::is_none) {
                continue;
            }
            let mut note = Vec::new();
            if let Some(i) = incomplete_text(missing, &c) {
                note.push(i);
            }
            if !p.sets.is_empty() {
                note.push(format!(
                    "sets {}",
                    p.sets
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if !p.phases.is_empty() {
                note.push(format!("phases {}", p.phases.join(", ")));
            }
            if is_factored {
                if plain.iter().any(Option::is_some) {
                    note.push(format!(
                        "factored (unfactored {} kN)",
                        plain
                            .map(|v| v.map_or("—".into(), |v| format!("{:.3}", v / 1000.0)))
                            .join("; ")
                    ));
                } else {
                    note.push("factored".into());
                }
            } else {
                note.push("unfactored".into());
            }
            table.rows.push(LoadRow {
                case: name.clone(),
                load: None,
                at: At::Point,
                label: p.label.clone(),
                force: force.map(|v| v.unwrap_or(0.0)),
                source: Source::Line,
                evaluated: None,
                missing: None,
                note: note.join("; "),
                area: None,
                moment: [0.0; 3],
            });
        }
        names.push((name, c));
    }
    (table, names)
}

/// The placed structure's load cases from the line's load case library
/// ([`PlacedValues::library_cases`], decided 2026-11-03: "The library's
/// cases"), each renamed `<name> (library)` when one of the structure's
/// own recipes (`own`, its extra cases) has its name.
pub fn library_cases(info: Option<&PlacedValues>, own: &[String]) -> Vec<LoadCaseRecipe> {
    info.map_or_else(Vec::new, |i| {
        i.library_cases
            .iter()
            .map(|c| {
                let mut c = c.clone();
                if own.contains(&c.name) {
                    c.name = format!("{} (library)", c.name);
                }
                c
            })
            .collect()
    })
}

/// Whether library case `c` is one the made cases `m` take the place of: it
/// is the line's case of that name, or only takes that one's forces.
fn takes_place_of(m: &MadeCases, c: &LoadCaseRecipe) -> bool {
    !c.line.is_empty() && c.line.iter().all(|l| m.replaces.contains(&l.result))
}

/// The note of the line cases' wind rows.
pub const LINE_WIND_NOTE: &str = "the line case's wind on the structure body";

/// The line cases' wind on the structure body as recipes of their own:
/// per line case in the table (`line_cases`: its name there, the line's
/// case) whose wind on the body ([`LineValues::structure_wind`]) has a
/// pressure, a case of that name taking `structure_wind_factored` on
/// every member (strength and self-weight factors 1, as the line's cases
/// in the table). Evaluated, its rows join the line's forces of the case;
/// in a run, its pressure is also the wind on a pole.
pub fn line_wind_recipes(
    line_cases: &[(String, String)],
    line: &LineValues,
) -> Vec<LoadCaseRecipe> {
    line_cases
        .iter()
        .filter(|(_, case)| {
            line.structure_wind(case)
                .is_some_and(|w| w.pressure * w.factor != 0.0)
        })
        .map(|(name, case)| {
            let mut r = LoadCaseRecipe::new(name);
            r.description = LINE_WIND_NOTE.to_owned();
            r.line_case = Some(case.clone());
            r.loads.push(LoadRecipe {
                what: Some(LineQuantity::StructureWindFactored),
                members: Some(Pick::All),
                note: LINE_WIND_NOTE.to_owned(),
                ..LoadRecipe::default()
            });
            r
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ohl_structure_loads::{LinePoint, LineValue};

    use super::*;

    /// Two line cases at two points: a row each, factored where the line
    /// factors; a line case named as a recipe is called "(line)"; a case
    /// with a wire not solved is marked incomplete on its rows.
    #[test]
    fn the_line_forces_are_rows() {
        let mut line = LineValues::default();
        for (label, set) in [("A1", 1), ("A11", 11)] {
            line.points.push(LinePoint {
                label: label.into(),
                sets: vec![set],
                phases: vec!["L1".into()],
                ..LinePoint::default()
            });
            for (case, q, v) in [
                ("wind", LineQuantity::TransverseFactored, 1500.0),
                ("wind", LineQuantity::Transverse, 1000.0),
                ("ice", LineQuantity::Vertical, 8000.0),
            ] {
                line.values.push(LineValue {
                    case: case.into(),
                    point: Some(label.into()),
                    set: None,
                    quantity: q,
                    value: v,
                });
            }
        }
        let order = ["ice".to_owned(), "wind".to_owned(), "none".to_owned()];
        let missing = [MissingWire {
            case: "ice".into(),
            kind: "section".into(),
            id: "S12".into(),
            reason: "did not converge".into(),
        }];
        let (t, names) = line_rows(&line, &order, &["wind".to_owned()], &missing);
        assert_eq!(
            names,
            [
                ("ice".to_owned(), "ice".to_owned()),
                ("wind (line)".to_owned(), "wind".to_owned())
            ]
        );
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.rows[0].force, [0.0, 0.0, 8000.0]);
        assert_eq!(t.rows[0].source, Source::Line);
        assert!(t.rows[0].note.contains("unfactored"), "{}", t.rows[0].note);
        // The ice case lacks S12: its rows say so first; wind's not.
        assert!(
            t.rows[0].note.starts_with("incomplete: S12 not solved; "),
            "{}",
            t.rows[0].note
        );
        assert!(!t.rows[3].note.contains("incomplete"));
        assert_eq!(t.rows[3].case, "wind (line)");
        assert_eq!(t.rows[3].label, "A11");
        assert_eq!(t.rows[3].force, [1500.0, 0.0, 0.0]);
        assert!(t.rows[3].note.contains("sets 11; phases L1; factored"));
    }

    #[test]
    fn the_line_cases_wind_on_the_body_is_a_case_of_its_own() {
        use ohl_structure_loads::{CaseWind, Direction};
        let mut line = LineValues::default();
        for (case, pressure) in [("wind", 600.0), ("everyday", 0.0)] {
            line.structure_wind.push(CaseWind {
                case: case.into(),
                pressure,
                factor: 1.4,
                towards: Direction::Left,
                origin: String::new(),
                from_deg: None,
            });
        }
        let cases = [
            ("wind (line)".to_owned(), "wind".to_owned()),
            ("everyday".to_owned(), "everyday".to_owned()),
        ];
        let r = line_wind_recipes(&cases, &line);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].name, "wind (line)");
        assert_eq!(r[0].line_case.as_deref(), Some("wind"));
        assert_eq!((r[0].strength, r[0].self_weight), (1.0, 1.0));
        let l = &r[0].loads[0];
        assert_eq!(l.what, Some(LineQuantity::StructureWindFactored));
        assert_eq!(l.members, Some(Pick::All));
        let resolved = resolve_line_pressures(&r, &line);
        let l = &resolved[0].loads[0];
        assert!((l.pressure.unwrap() - 840.0).abs() < 1e-9);
        assert_eq!(l.direction, Some(Direction::Left));
    }
}
