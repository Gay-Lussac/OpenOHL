// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! OpenOHL's **default weather and load cases** in a project (decided
//! 2026-11-15: "can you have in the software by default a few weather
//! cases … then also have some default load cases for pylons … these
//! values are arbitrary but needed to check the codes"). The sets are
//! shipped in `libraries/` and read by `ohl_weather::default_cases` and
//! `ohl_loads::default_load_cases`; here they are put into a project:
//!
//! - a **new project** starts with them (File › New project…, the tick
//!   [`NEW_PROJECT_TICK`], on by default): the empty project gets the two
//!   files, the starter template's own weather and load case files get the
//!   default cases they lack ([`merge`]);
//! - an existing project adds those it lacks, by name, never replacing a
//!   case of the same name: the Weather cases table's **Add the default
//!   cases…** (new rows, kept by Apply) and the Load cases library's (the
//!   form's cases, kept by Save) — each one change, undone as one.
//!
//! The 60 N/m ice case goes only to structures at or above 1000 m (decided
//! 2026-11-15): its own list in the line with the rule ground elevation ≥
//! 1000 m ([`ohl_loads::default_case_groups`]) — put in the line of a new
//! project with the defaults, and by the Load cases library's **Add the
//! default cases…** when it adds that case (one command of the line, its
//! own undo step; a line with an own list for that case keeps it).

/// The New project window's tick.
pub const NEW_PROJECT_TICK: &str =
    "Start with the default weather and load cases (arbitrary values for checking)";

/// The tick's hover.
pub const NEW_PROJECT_TIP: &str = "Nine weather cases (−20, 0, 10, 20, 40, 80 °C; 10 °C + 300 Pa \
     wind; 0 °C + 20 N/m and + 60 N/m ice) and nine load cases for the structures (−20, 10, \
     40 °C; the wind from the left, the right, ahead and behind with a factor 1.5 on the wind; \
     the 20 N/m and the 60 N/m ice with 1.3 on the vertical — the 60 N/m only for structures at \
     or above 1000 m of ground elevation, by its own list's rule in the line). Arbitrary values \
     for checking the program and the \
     design codes, not from a design code: replace them with your code's. With the starter \
     template, added to its own cases.";

/// The button of the Weather cases table and of the Load cases library.
pub const ADD_BUTTON: &str = "Add the default cases…";

/// The default cases of the text `defaults` that the case file `text`
/// lacks (by name), appended to it as they are written there (comments
/// and layout of `text` kept); its `version` raised to the defaults' when
/// lower. Returns the new text, the names added and the names already
/// there (not replaced). Both are files of `[[case]]` tables with a
/// `name` (weather cases, load cases).
pub fn merge(text: &str, defaults: &str) -> Result<(String, Vec<String>, Vec<String>), String> {
    let mut doc: toml_edit::DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    let from: toml_edit::DocumentMut = defaults.parse().map_err(|e| format!("{e}"))?;
    let name_of = |t: &toml_edit::Table| t.get("name").and_then(|v| v.as_str()).map(str::to_owned);
    let have: Vec<String> = doc
        .get("case")
        .and_then(toml_edit::Item::as_array_of_tables)
        .map(|a| a.iter().filter_map(name_of).collect())
        .unwrap_or_default();
    let (mut added, mut kept) = (Vec::new(), Vec::new());
    let mut new = Vec::new();
    for t in from
        .get("case")
        .and_then(toml_edit::Item::as_array_of_tables)
        .into_iter()
        .flat_map(toml_edit::ArrayOfTables::iter)
    {
        let Some(name) = name_of(t) else { continue };
        if have.contains(&name) {
            kept.push(name);
        } else {
            let mut t = t.clone();
            // Its own place at the end of the file (not the position it
            // had in the defaults' file).
            t.set_position(None);
            new.push(t);
            added.push(name);
        }
    }
    if !new.is_empty() {
        // A load case file raised to version 7 by the defaults: its own
        // body angles from the old convention first (2026-11-15; θ = 90° −
        // θ_old), the defaults' already in the new one.
        let version = |d: &toml_edit::DocumentMut| d.get("version").and_then(|v| v.as_integer());
        if version(&from).is_some_and(|v| v >= 7) && version(&doc).is_some_and(|w| w < 7) {
            crate::library::convert_old_directions(&mut doc);
        }
        if doc.get("case").is_none() {
            doc.insert(
                "case",
                toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()),
            );
        }
        let cases = doc
            .get_mut("case")
            .and_then(toml_edit::Item::as_array_of_tables_mut)
            .ok_or("`case` is not a list of tables")?;
        for t in new {
            cases.push(t);
        }
        if let Some(v) = version(&from)
            && version(&doc).is_some_and(|w| w < v)
        {
            doc.insert("version", toml_edit::value(v));
        }
    }
    Ok((doc.to_string(), added, kept))
}

/// [`merge`] of the default weather cases into the weather case file
/// `text`, checked.
pub fn merge_weather(text: &str) -> Result<(String, Vec<String>, Vec<String>), String> {
    let out = merge(text, ohl_weather::DEFAULT_CASES_TEXT)?;
    ohl_weather::WeatherCases::parse(&out.0)?;
    Ok(out)
}

/// [`merge`] of the default load cases into the load case file `text`,
/// checked.
pub fn merge_load_cases(text: &str) -> Result<(String, Vec<String>, Vec<String>), String> {
    let out = merge(text, ohl_loads::DEFAULT_LOAD_CASES_TEXT)?;
    ohl_loads::LoadCases::parse(&out.0)?;
    Ok(out)
}

/// The library files a new project gets with the defaults ticked, given
/// the files it gets otherwise (`files`: kind, name, text — the starter
/// template's, or none): the starter's weather and load case files with
/// the default cases they lack added, and for a kind it has no file of,
/// the default file itself.
pub fn with_defaults(
    mut files: Vec<(String, String, String)>,
) -> Result<Vec<(String, String, String)>, String> {
    for (kind, name, merge_into, shipped) in [
        (
            "weather",
            ohl_weather::DEFAULT_CASES_FILE,
            merge_weather as fn(&str) -> Result<(String, Vec<String>, Vec<String>), String>,
            ohl_weather::DEFAULT_CASES_TEXT,
        ),
        (
            "loadcases",
            ohl_loads::DEFAULT_LOAD_CASES_FILE,
            merge_load_cases,
            ohl_loads::DEFAULT_LOAD_CASES_TEXT,
        ),
    ] {
        match files.iter_mut().find(|(k, _, _)| k == kind) {
            Some((_, n, text)) => {
                *text = merge_into(text).map_err(|e| format!("{n}: {e}"))?.0;
            }
            None => files.push((kind.to_owned(), name.to_owned(), shipped.to_owned())),
        }
    }
    Ok(files)
}

/// The line's structure groups for the default cases (the 60 N/m ice
/// only at or above 1000 m, [`ohl_loads::default_case_groups`]) those of
/// `model`'s line lack, as one command of the line (none: nothing to add
/// — the line has an own list for each of those cases already), with
/// what it does in words.
pub fn groups_command(
    model: &crate::model::Model,
) -> Result<Option<(String, ohl_session::Command)>, String> {
    let e = model
        .editing
        .as_ref()
        .map_err(|e| format!("read-only: {e}"))?;
    let mut line = ohl_line::Line::clone(&model.line);
    if let Some(stored) = model.stored_line() {
        line.structure_groups = stored.structure_groups.clone();
    }
    let (added, _) = ohl_loads::add_default_case_groups(&mut line);
    if added.is_empty() {
        return Ok(None);
    }
    if let Some(p) = line.groups_problem() {
        return Err(p);
    }
    Ok(Some((
        format!(
            "load case \"{}\": only structures at or above {:.0} m of ground elevation (its own \
             list's rule, default)",
            added.join("\", \""),
            ohl_loads::DEFAULT_HIGH_ICE_ELEVATION
        ),
        e.session.structure_groups_command(line.structure_groups),
    )))
}

/// The default load cases the load case form's `cases` lack (by name),
/// and the names it has already (not replaced).
pub fn missing_load_cases(cases: &ohl_loads::LoadCases) -> (Vec<ohl_loads::LoadCase>, Vec<String>) {
    let mut kept = Vec::new();
    let missing = ohl_loads::default_load_cases()
        .cases
        .into_iter()
        .filter(|d| {
            let there = cases.cases.iter().any(|c| c.name == d.name);
            if there {
                kept.push(d.name.clone());
            }
            !there
        })
        .collect();
    (missing, kept)
}

/// The project's weather case file with the default weather cases named
/// `names` added (those it lacks, by name; never replacing one): its path,
/// its new text and the names added. A project without a weather case
/// file gets its first one (as the Weather cases table makes it).
pub fn weather_with(
    model: &crate::model::Model,
    names: &[String],
) -> Result<(std::path::PathBuf, String, Vec<String>), String> {
    let path = crate::tables::weather_path(model)
        .ok_or_else(|| "the project has no weather case file and cannot get one".to_owned())?;
    let text = match &model.sources.weather {
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?,
        None => "format = \"ohl-weather-cases\"\nversion = 1\n".to_owned(),
    };
    // The default file with only the cases named.
    let mut defaults: toml_edit::DocumentMut = ohl_weather::DEFAULT_CASES_TEXT
        .parse()
        .map_err(|e| format!("{e}"))?;
    if let Some(cases) = defaults
        .get_mut("case")
        .and_then(toml_edit::Item::as_array_of_tables_mut)
    {
        cases.retain(|t| {
            t.get("name")
                .and_then(|v| v.as_str())
                .is_some_and(|n| names.iter().any(|x| x == n))
        });
    }
    let (out, added, _) = merge(&text, &defaults.to_string())?;
    ohl_weather::WeatherCases::parse(&out)?;
    Ok((path, out, added))
}

/// The weather cases the load cases `cases` name that are not among the
/// project's `weather` (by name), each once.
pub fn weather_missing(
    cases: &[ohl_loads::LoadCase],
    weather: &[ohl_weather::WeatherCase],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in cases {
        if !weather.iter().any(|w| w.name == c.weather) && !out.contains(&c.weather) {
            out.push(c.weather.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Merged into a file of its own cases: those missing added at the
    /// end, a case of the same name kept as it is (not replaced), comments
    /// kept, the version raised to the defaults'; merged again, nothing
    /// more.
    #[test]
    fn merging_converts_the_files_old_body_angles() {
        // A version-4 file's body angle (0° from the right, towards ahead)
        // raised to 7 by the defaults: converted, the same wind.
        let text = "format = \"ohl-load-cases\"\nversion = 4\n\n[[case]]\nname = \"mine\"\n\
                    weather = \"10 °C\"\n[case.structure]\ndirection = 30\n";
        let before = ohl_loads::LoadCases::parse(text).unwrap().cases[0]
            .on_structure
            .direction
            .unwrap();
        let (out, _, _) = merge_load_cases(text).unwrap();
        let read = ohl_loads::LoadCases::parse(&out).unwrap();
        assert_eq!(read.version, Some(7));
        let after = read.cases[0].on_structure.direction.unwrap();
        assert_eq!(after, ohl_loads::WindDirection::Angle(60.0));
        assert_eq!(after.degrees(), before.degrees());
    }

    #[test]
    fn merging_adds_only_the_missing_cases() {
        let text = "# my cases\nformat = \"ohl-load-cases\"\nversion = 1\n\n[[case]]\n\
                    name = \"10 °C\"\n# mine\nweather = \"10 °C\"\nvertical = 2.0\n";
        let (out, added, kept) = merge_load_cases(text).unwrap();
        assert_eq!(kept, ["10 °C"]);
        assert_eq!(added.len(), ohl_loads::default_load_cases().cases.len() - 1);
        assert!(out.starts_with("# my cases") && out.contains("# mine"));
        let read = ohl_loads::LoadCases::parse(&out).unwrap();
        assert_eq!(read.version, Some(7));
        let mine = read.cases.iter().find(|c| c.name == "10 °C").unwrap();
        assert_eq!(mine.vertical, 2.0);
        assert_eq!(read.cases[0].name, "10 °C");
        let wind = read
            .cases
            .iter()
            .find(|c| c.name == "10 °C + 300 Pa wind ahead")
            .unwrap();
        assert_eq!(
            wind.wind_direction,
            Some(ohl_loads::WindDirection::Angle(0.0))
        );
        let (again, added, _) = merge_load_cases(&out).unwrap();
        assert!(added.is_empty());
        assert_eq!(again, out);
        // Weather cases into an empty file (a header only).
        let (w, added, kept) =
            merge_weather("format = \"ohl-weather-cases\"\nversion = 1\n").unwrap();
        assert_eq!(added.len(), 9);
        assert!(kept.is_empty());
        assert_eq!(
            ohl_weather::WeatherCases::parse(&w).unwrap().cases,
            ohl_weather::default_cases().cases
        );
    }

    /// A new project's files: the starter's weather and load case files
    /// with the defaults added (each its own file still), none: the two
    /// default files.
    #[test]
    fn a_new_project_gets_the_default_files_or_the_starters_with_them() {
        let empty = with_defaults(Vec::new()).unwrap();
        assert_eq!(
            empty
                .iter()
                .map(|(k, n, _)| (k.as_str(), n.as_str()))
                .collect::<Vec<_>>(),
            [
                ("weather", ohl_weather::DEFAULT_CASES_FILE),
                ("loadcases", ohl_loads::DEFAULT_LOAD_CASES_FILE)
            ]
        );
        let starter = crate::starter::library_files(&std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/starter"
        )))
        .unwrap();
        let n = starter.len();
        let with = with_defaults(starter).unwrap();
        assert_eq!(with.len(), n);
        let (_, _, w) = with.iter().find(|(k, _, _)| k == "weather").unwrap();
        let w = ohl_weather::WeatherCases::parse(w).unwrap();
        assert!(w.cases.iter().any(|c| c.name == "everyday"));
        assert!(w.cases.iter().any(|c| c.name == "0 °C + 60 N/m ice"));
        let (_, _, l) = with.iter().find(|(k, _, _)| k == "loadcases").unwrap();
        let l = ohl_loads::LoadCases::parse(l).unwrap();
        assert!(l.cases.iter().any(|c| c.name == "wind"));
        assert!(l.cases.iter().any(|c| c.name == "10 °C + 300 Pa wind back"));
        // Every load case names a weather case of the file.
        assert!(weather_missing(&l.cases, &w.cases).is_empty());
    }
}
