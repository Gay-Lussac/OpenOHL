// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Criteria › Merge duplicate weather cases… (decided 2026-10-24): the
//! project's weather cases of the same physics
//! ([`ohl_weather::WeatherCase::same_physics`]: what a solve reads, never
//! the name) in groups; each group ticked is merged into the case chosen
//! to keep (the first in the project's order by default). One command,
//! undone as one: the others taken out of the weather case file, and
//! every name of them made the kept case's name —
//!
//! - in the project's library files that name weather cases (rule files'
//!   `cases`, `case_pairs` and tension rules, load cases' `weather`,
//!   galloping files' `cases`, sheet templates' `[cases]`), each name
//!   kept once in a list; nothing else of a file changed (comments,
//!   order and the rest as written);
//! - in the line's settings: the creep-stretch cases;
//! - and the cases shown and each section's display cases follow.
//!
//! Not changed: the saved performed checks (records of a run as it was
//! made; reopened, one naming a case merged away says it is not in the
//! model) and the plugins' own files. Patterns (`*`, `?`) in a list are
//! left as written; a case that a pattern took and no longer does, or takes
//! now and did not, is said ([`pattern_notes`]).

use std::collections::BTreeMap;

use eframe::egui;
use ohl_weather::WeatherCase;
use toml_edit::{DocumentMut, Item, Value};

use crate::app::Ready;
use crate::model::Model;

/// The project's library kinds whose files may name weather cases.
pub const NAMING_KINDS: [&str; 4] = ["rules", "loadcases", "galloping", "sheet-templates"];

/// Weather cases of the same physics.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// Their names, in the project's order.
    pub names: Vec<String>,
    /// The one kept (index in `names`).
    pub keep: usize,
    /// Merged when applied.
    pub on: bool,
}

/// The groups of two or more of `cases` with the same physics, in the
/// order of their first case; each keeps its first and is ticked.
pub fn groups(cases: &[WeatherCase]) -> Vec<Group> {
    let mut out: Vec<(WeatherCase, Group)> = Vec::new();
    for c in cases {
        match out.iter_mut().find(|(first, _)| first.same_physics(c)) {
            Some((_, g)) => g.names.push(c.name.clone()),
            None => out.push((
                c.clone(),
                Group {
                    names: vec![c.name.clone()],
                    keep: 0,
                    on: true,
                },
            )),
        }
    }
    out.into_iter()
        .map(|(_, g)| g)
        .filter(|g| g.names.len() > 1)
        .collect()
}

/// `case` without its wind's direction: from the right, no direction of
/// its own ([`different_directions`]).
fn without_direction(case: &WeatherCase) -> WeatherCase {
    WeatherCase {
        wind_from: ohl_weather::WindSide::Right,
        wind_direction: None,
        ..case.clone()
    }
}

/// The groups of two or more of `cases` that only the wind's direction
/// keeps apart (decided 2026-11-15: two winds from different directions are
/// never merged), each name with its wind in words — said in the window
/// so that it is clear why they are not offered.
pub fn different_directions(cases: &[WeatherCase]) -> Vec<Vec<String>> {
    let mut out: Vec<(WeatherCase, Vec<&WeatherCase>)> = Vec::new();
    for c in cases.iter().filter(|c| c.wind_pressure.si() > 0.0) {
        let bare = without_direction(c);
        match out.iter_mut().find(|(first, _)| first.same_physics(&bare)) {
            Some((_, all)) => all.push(c),
            None => out.push((bare, vec![c])),
        }
    }
    out.into_iter()
        .map(|(_, all)| all)
        .filter(|all| all.iter().skip(1).any(|c| !all[0].same_physics(c)))
        .map(|all| {
            all.into_iter()
                .map(|c| {
                    let wind = match c.wind_direction {
                        Some(d) => d.words(),
                        None => {
                            "without a direction (across, from the side a check asks for)".into()
                        }
                    };
                    format!("\"{}\" {wind}", c.name)
                })
                .collect()
        })
        .collect()
}

/// Each case merged away and the case it becomes, of the groups ticked.
pub fn renames(groups: &[Group]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for g in groups.iter().filter(|g| g.on) {
        let kept = &g.names[g.keep.min(g.names.len() - 1)];
        for n in g.names.iter().filter(|n| *n != kept) {
            out.insert(n.clone(), kept.clone());
        }
    }
    out
}

/// Whether a value under `key` (in a table under `parent`) names weather
/// cases: a rule file's keys ([`ohl_clearance::case_names`]) and the other
/// libraries'.
fn names_cases(key: &str, parent: &str) -> bool {
    ohl_clearance::case_names::is_key(key)
        || matches!(key, "weather" | "creep_case" | "case" | "weather_cases")
        || parent == "cases"
}

/// A list's entry as a key to find it again (strings, pairs of strings).
fn entry_key(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.value().clone()),
        Value::Array(a) => a
            .iter()
            .map(|x| x.as_str().map(str::to_owned))
            .collect::<Option<Vec<String>>>()
            .map(|v| v.join("\u{1}")),
        _ => None,
    }
}

fn rename_value(v: &mut Value, key: &str, parent: &str, map: &BTreeMap<String, String>) -> bool {
    match v {
        Value::String(s) => {
            if !names_cases(key, parent) {
                return false;
            }
            let Some(to) = map.get(s.value()) else {
                return false;
            };
            let decor = s.decor().clone();
            let mut new = toml_edit::Formatted::new(to.clone());
            *new.decor_mut() = decor;
            *s = new;
            true
        }
        Value::Array(a) => {
            let mut changed = false;
            for x in a.iter_mut() {
                changed |= rename_value(x, key, parent, map);
            }
            if changed {
                // Each name (or pair) once.
                let mut seen: Vec<String> = Vec::new();
                a.retain(|x| match entry_key(x) {
                    Some(k) if seen.contains(&k) => false,
                    Some(k) => {
                        seen.push(k);
                        true
                    }
                    None => true,
                });
            }
            changed
        }
        Value::InlineTable(t) => {
            let mut changed = false;
            for (k, x) in t.iter_mut() {
                changed |= rename_value(x, k.get(), key, map);
            }
            changed
        }
        _ => false,
    }
}

fn rename_item(item: &mut Item, key: &str, parent: &str, map: &BTreeMap<String, String>) -> bool {
    match item {
        Item::Value(v) => rename_value(v, key, parent, map),
        Item::Table(t) => {
            let mut changed = false;
            for (k, x) in t.iter_mut() {
                changed |= rename_item(x, k.get(), key, map);
            }
            changed
        }
        Item::ArrayOfTables(a) => {
            let mut changed = false;
            for t in a.iter_mut() {
                for (k, x) in t.iter_mut() {
                    changed |= rename_item(x, k.get(), key, map);
                }
            }
            changed
        }
        Item::None => false,
    }
}

/// A library file's text with the weather case names of `map` renamed
/// where it names weather cases; `None`: nothing to change (or not a TOML
/// file).
pub fn rename_text(text: &str, map: &BTreeMap<String, String>) -> Option<String> {
    let mut doc: DocumentMut = text.parse().ok()?;
    let mut changed = false;
    for (k, x) in doc.as_table_mut().iter_mut() {
        changed |= rename_item(x, k.get(), "", map);
    }
    changed.then(|| doc.to_string())
}

/// A weather case file's text without the cases named in `map` (merged
/// away), its groups holding the ones they became; the rest as written.
pub fn without_cases(text: &str, map: &BTreeMap<String, String>) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
    if let Some(list) = doc.get_mut("case").and_then(Item::as_array_of_tables_mut) {
        list.retain(|t| {
            t.get("name")
                .and_then(Item::as_str)
                .is_none_or(|n| !map.contains_key(n))
        });
    }
    rename_groups(&mut doc, map);
    Ok(doc.to_string())
}

/// The cases of a weather case file renamed from `before` to `after` (two
/// texts of it): a name that is gone and a new one of the same weather, when
/// there is one of each. A case renamed and given other values at once is
/// not told from one deleted and another added: what names it is left as it
/// is, and the checks say that the case is not there.
pub fn renamed_between(before: &str, after: &str) -> BTreeMap<String, String> {
    let (Ok(before), Ok(after)) = (
        ohl_weather::WeatherCases::parse(before),
        ohl_weather::WeatherCases::parse(after),
    ) else {
        return BTreeMap::new();
    };
    let not_in = |of: &ohl_weather::WeatherCases, other: &ohl_weather::WeatherCases| {
        of.cases
            .iter()
            .filter(|c| !other.cases.iter().any(|o| o.name == c.name))
            .cloned()
            .collect::<Vec<_>>()
    };
    let (gone, new) = (not_in(&before, &after), not_in(&after, &before));
    let same = |c: &ohl_weather::WeatherCase, of: &[ohl_weather::WeatherCase]| {
        let mut it = of.iter().filter(|o| o.same_physics(c));
        match (it.next(), it.next()) {
            (Some(one), None) => Some(one.name.clone()),
            _ => None,
        }
    };
    gone.iter()
        .filter_map(|c| {
            let to = same(c, &new)?;
            // (One of each: the new one's weather is no other gone case's.)
            same(c, &gone).map(|_| (c.name.clone(), to))
        })
        .collect()
}

/// The weather case file `doc` with the names of `map` renamed in its groups
/// (`[[group]] cases`), each once.
pub fn rename_groups(doc: &mut DocumentMut, map: &BTreeMap<String, String>) {
    if let Some(groups) = doc.get_mut("group") {
        rename_item(groups, "group", "", map);
    }
}

/// `cases` (names) with the names of `map` renamed, each once.
fn renamed_list(cases: &[String], map: &BTreeMap<String, String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in cases {
        let n = map.get(c).unwrap_or(c);
        if !out.contains(n) {
            out.push(n.clone());
        }
    }
    out
}

/// A merge as one command: what it does in words, the command, and the
/// library files it changes (kind, name).
pub type Merge = (String, ohl_session::Command, Vec<(String, String)>);

/// The merge of `map` (each case merged away and the case it becomes) as
/// one command: what it does in words, the command, and the library files
/// it changes (kind, name).
pub fn command(model: &Model, map: &BTreeMap<String, String>) -> Result<Merge, String> {
    if map.is_empty() {
        return Err("nothing to merge".into());
    }
    let e = model
        .editing
        .as_ref()
        .map_err(|e| format!("read-only: {e}"))?;
    let session = &e.session;
    // The weather case file: the project's own.
    let path = model
        .sources
        .weather
        .clone()
        .ok_or("the project has no weather case file")?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or("the weather case file has no name")?;
    let own = session
        .library_files("weather")
        .map_err(|e| e.to_string())?
        .into_iter()
        .any(|(n, _)| n == name)
        && model
            .library_dir
            .as_ref()
            .is_some_and(|d| path.starts_with(d));
    if !own {
        return Err(format!(
            "the weather cases come from {}, not one of the project's files: copy it into \
             the project first (its weather cases library)",
            path.display()
        ));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let weather = ("weather".to_owned(), name, without_cases(&text, map)?);
    let (commands, files) = following(model, map, vec![weather])?;
    let what = if map.len() == 1 {
        let (a, b) = map.iter().next().expect("one");
        format!("weather case \"{a}\" merged into \"{b}\"")
    } else {
        format!(
            "{} weather cases merged into those of the same weather",
            map.len()
        )
    };
    Ok((what, ohl_session::Command::Batch { commands }, files))
}

/// The cases of a weather case file renamed (`map`: old name → new) as one
/// command for everything naming them (2026-12-24: before, only the file's
/// groups followed); `None`: nothing names them. The file itself is written
/// by its caller.
pub fn rename_command(
    model: &Model,
    map: &BTreeMap<String, String>,
) -> Result<Option<Merge>, String> {
    let (commands, files) = following(model, map, Vec::new())?;
    if commands.is_empty() {
        return Ok(None);
    }
    let names: Vec<String> = map
        .iter()
        .map(|(a, b)| format!("\"{a}\" to \"{b}\""))
        .collect();
    Ok(Some((
        format!(
            "what names the weather case{} renamed: {}",
            if map.len() == 1 { "" } else { "s" },
            names.join(", ")
        ),
        ohl_session::Command::Batch { commands },
        files,
    )))
}

/// Everything of the project that names the cases of `map`, naming them by
/// their new names: its library files ([`NAMING_KINDS`]), the line's and the
/// routes' settings, the sections' display cases. The commands, with the
/// library files `changes` first, and the library files they change.
#[allow(clippy::type_complexity)]
fn following(
    model: &Model,
    map: &BTreeMap<String, String>,
    mut changes: Vec<(String, String, String)>,
) -> Result<(Vec<ohl_session::Command>, Vec<(String, String)>), String> {
    let e = model
        .editing
        .as_ref()
        .map_err(|e| format!("read-only: {e}"))?;
    let session = &e.session;
    for kind in NAMING_KINDS {
        for (n, t) in session.library_files(kind).map_err(|e| e.to_string())? {
            if let Some(new) = rename_text(&t, map) {
                changes.push((kind.to_owned(), n, new));
            }
        }
    }
    let files: Vec<(String, String)> = changes
        .iter()
        .map(|(k, n, _)| (k.clone(), n.clone()))
        .collect();
    let mut commands = session
        .library_puts(&e.user, &changes)
        .map_err(|e| e.to_string())?;
    // The line's settings naming cases.
    let before = session.line();
    let mut after = before.clone();
    let rename = |cs: &mut ohl_line::condition::CreepStretch| {
        cs.creep_case = (cs.creep_case.as_ref()).map(|c| map.get(c).unwrap_or(c).clone());
        cs.load_cases = renamed_list(&cs.load_cases, map);
    };
    rename(&mut after.creep_stretch);
    // (The weather cases once sent to the structures, kept as read since
    // 2026-11-15, are no longer used: left as they are.)
    if after.creep_stretch != before.creep_stretch {
        commands.push(ohl_session::line_settings_change(before, &after));
    }
    // Those of the routes with criteria of their own.
    for r in &before.routes {
        let Some(mut p) = r.parameters.clone() else {
            continue;
        };
        let old = p.creep_stretch.clone();
        rename(&mut p.creep_stretch);
        if p.creep_stretch != old {
            commands.push(
                session
                    .route_parameters_command(&r.id, Some(p))
                    .map_err(|e| e.to_string())?,
            );
        }
    }
    // The sections' display cases (saved with the line by name since
    // 2026-12-06) follow the merge, each name once.
    for s in &before.sections {
        let renamed = renamed_list(&s.display_cases, map);
        let mut once: Vec<String> = Vec::new();
        for n in renamed {
            if !once.contains(&n) {
                once.push(n);
            }
        }
        if once != s.display_cases {
            let mut s = s.clone();
            s.display_cases = once;
            commands.push(ohl_session::Command::Put {
                kind: ohl_session::Kind::Section,
                id: s.id.clone(),
                value: serde_json::to_value(&s).map_err(|e| e.to_string())?,
                ord: None,
            });
        }
    }
    Ok((commands, files))
}

/// The lists of a library file that take weather cases, each with what holds
/// it: `rule "Ground"`, `[check]`. A pair of cases is two lists of one.
fn case_lists(text: &str) -> Vec<(String, Vec<String>)> {
    fn value(v: &Value, key: &str, parent: &str, of: &str, out: &mut Vec<(String, Vec<String>)>) {
        match v {
            Value::String(s) if names_cases(key, parent) => {
                out.push((of.to_owned(), vec![s.value().clone()]));
            }
            Value::Array(a) => {
                let names: Vec<String> = (a.iter())
                    .filter_map(|x| x.as_str().map(str::to_owned))
                    .collect();
                if !names.is_empty() && names_cases(key, parent) {
                    // A pair (`case_pairs`): each of its two on its own.
                    if parent == PAIR {
                        out.extend(names.into_iter().map(|n| (of.to_owned(), vec![n])));
                    } else {
                        out.push((of.to_owned(), names));
                    }
                }
                for x in a.iter().filter(|x| x.is_array() || x.is_inline_table()) {
                    value(x, key, PAIR, of, out);
                }
            }
            Value::InlineTable(t) => {
                for (k, x) in t.iter() {
                    value(x, k, key, of, out);
                }
            }
            _ => {}
        }
    }
    fn item(i: &Item, key: &str, parent: &str, of: &str, out: &mut Vec<(String, Vec<String>)>) {
        match i {
            Item::Value(v) => value(v, key, parent, of, out),
            Item::Table(t) => {
                let of = if of.is_empty() {
                    format!("[{key}]")
                } else {
                    of.to_owned()
                };
                for (k, x) in t.iter() {
                    item(x, k, key, &of, out);
                }
            }
            Item::ArrayOfTables(a) => {
                for t in a.iter() {
                    let name = t.get("name").and_then(Item::as_str).unwrap_or_default();
                    let of = format!("{} \"{name}\"", key.replace('_', " "));
                    for (k, x) in t.iter() {
                        item(x, k, key, &of, out);
                    }
                }
            }
            Item::None => {}
        }
    }
    /// What an array within an array is under.
    const PAIR: &str = "\u{0}pair";
    let Ok(doc) = text.parse::<DocumentMut>() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (k, x) in doc.as_table().iter() {
        item(x, k, "", "", &mut out);
    }
    out
}

/// What the patterns (`Wind*`) of the library files `files` (name, text) do
/// with the cases of `map` (old name → new), in words: a list that took a
/// case and no longer does, **NOT CHECKED** there; one that takes it now and
/// did not. A name written out follows the new one ([`rename_text`]) and is
/// not said. `merged`: the new names are cases of their own, taken before.
fn patterns_of(
    files: &[(String, String)],
    map: &BTreeMap<String, String>,
    merged: bool,
) -> Vec<String> {
    let lists: Vec<(String, Vec<String>)> = (files.iter())
        .flat_map(|(file, text)| {
            (case_lists(text).into_iter()).map(move |(of, l)| (format!("{file}: {of}"), l))
        })
        .collect();
    let mut out = Vec::new();
    for (old, new) in map {
        let (mut lost, mut gained): (Vec<String>, Vec<String>) = Default::default();
        for (of, list) in &lists {
            let before = ohl_core::pattern::matches_list(list, old);
            let after = ohl_core::pattern::matches_list(&renamed_list(list, map), new);
            let to = match (before, after) {
                (true, false) => &mut lost,
                (false, true) if !merged => &mut gained,
                _ => continue,
            };
            let by: Vec<&str> = (list.iter())
                .filter(|p| ohl_core::pattern::matches(p, if before { old } else { new }))
                .map(String::as_str)
                .collect();
            let said = format!("{of} ({})", by.join(", "));
            if !to.contains(&said) {
                to.push(said);
            }
        }
        if !lost.is_empty() {
            out.push(format!(
                "NOT CHECKED: \"{new}\" is no longer taken by a pattern that took \"{old}\": {} — \
                 add \"{new}\" to the weather cases there, or give the case a name the pattern takes",
                lost.join("; ")
            ));
        }
        if !gained.is_empty() {
            out.push(format!(
                "\"{new}\" is now taken by a pattern that did not take \"{old}\": {}",
                gained.join("; ")
            ));
        }
    }
    out
}

/// The project's library files that take weather cases by a pattern: rule
/// files, galloping files, sheet templates. (A load case, a weather case
/// group and the creep-stretch settings name their cases one by one.)
const PATTERN_KINDS: [&str; 3] = ["rules", "galloping", "sheet-templates"];

/// What a renaming (`map`: old name → new) or, `merged`, a merge of weather
/// cases does to the patterns that take cases in the project's files
/// (2026-12-25: before, a rule for `Wind*` was no longer checked in a case
/// renamed "Storm 300", without a word). Asked before the change: from the
/// files as they are.
pub fn pattern_notes(model: &Model, map: &BTreeMap<String, String>, merged: bool) -> Vec<String> {
    let Ok(e) = &model.editing else {
        return Vec::new();
    };
    let files: Vec<(String, String)> = (PATTERN_KINDS.iter())
        .flat_map(|kind| e.session.library_files(kind).unwrap_or_default())
        .collect();
    patterns_of(&files, map, merged)
}

/// The window, when open.
#[derive(Debug, Clone, Default)]
pub struct MergeCasesWindow {
    /// Shown.
    pub open: bool,
    /// The groups found when opened (none: found again).
    pub groups: Option<Vec<Group>>,
    /// The cases only their wind's direction keeps apart, found with the
    /// groups ([`different_directions`]).
    pub apart: Vec<Vec<String>>,
    /// The last outcome, an error or not.
    pub status: Option<(String, bool)>,
}

/// The cases' indices of `before` (names) in the model's cases now, the
/// names of `map` followed: each once, those gone left out.
fn follow(
    indices: &[usize],
    before: &[String],
    now: &[String],
    map: &BTreeMap<String, String>,
) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for k in indices {
        let Some(n) = before.get(*k) else { continue };
        let n = map.get(n).unwrap_or(n);
        if let Some(i) = now.iter().position(|x| x == n)
            && !out.contains(&i)
        {
            out.push(i);
        }
    }
    out
}

/// Merges `map` (one command, the sections' display cases following in
/// it), the cases shown following. Returns what was done.
pub fn apply(r: &mut Ready, map: &BTreeMap<String, String>) -> Result<String, String> {
    let (what, command, files) = command(&r.model, map)?;
    let patterns = pattern_notes(&r.model, map, true);
    let before: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let shown = r.model.shown(r.case);
    if !r.perform(crate::edit::Action::Command {
        what: what.clone(),
        command,
    }) {
        return Err(r
            .status
            .clone()
            .map_or_else(|| "the merge was refused".into(), |s| s.0));
    }
    let now: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let shown = follow(&shown, &before, &now, map);
    r.show_cases(if shown.is_empty() { vec![0] } else { shown });
    let others = files.len() - 1;
    let said = if others == 0 {
        format!("{what}; no other file named them")
    } else {
        format!(
            "{what}; renamed in {others} other file{} ({})",
            if others == 1 { "" } else { "s" },
            files[1..]
                .iter()
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    Ok([vec![said], patterns].concat().join("; "))
}

/// Project › Criteria › Merge duplicate weather cases….
pub fn window(ctx: &egui::Context, r: &mut Ready) {
    if !r.merge_cases.open {
        return;
    }
    let mut w = std::mem::take(&mut r.merge_cases);
    if w.groups.is_none() {
        // The cases as in their file (as they are drawn first).
        let cases: Vec<WeatherCase> = r
            .model
            .cases
            .iter()
            .map(|c| crate::model::side_shown(c.case.clone(), ohl_weather::WindSide::Right))
            .collect();
        w.apart = different_directions(&cases);
        w.groups = Some(groups(&cases));
    }
    let apart = w.apart.clone();
    let groups = w.groups.get_or_insert_with(Vec::new);
    let mut open = true;
    let mut merge = false;
    let mut said = None;
    crate::menu::window("Merge duplicate weather cases")
        .open(&mut open)
        .collapsible(false)
        .default_width(560.0)
        .show(ctx, |ui| {
            // The shared spacing (decided 2026-10-27).
            ui.spacing_mut().item_spacing = crate::check_help::ITEM_SPACING;
            said = crate::help::guide_button(
                ui,
                "Merge duplicate weather cases",
                crate::guides::MERGE_CASES,
            );
            ui.label(
                egui::RichText::new(
                    "Weather cases with the same weather (temperature, ice, wind and what \
                     else a calculation reads — not the name or description): each group \
                     ticked becomes the case kept, everything naming the others (rule \
                     files, load cases, galloping files, sheet templates, the creep-stretch \
                     cases) names it instead. One change, \
                     undone as one. Saved check reports stay as they were run.",
                )
                .small()
                .weak(),
            );
            ui.separator();
            if groups.is_empty() {
                ui.label("No two weather cases have the same weather.");
            }
            if !apart.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "Not offered — the same weather but the wind from different \
                         directions (two winds, never merged; a case without a direction \
                         is turned to the side a check asks for, one with its own direction \
                         never is):",
                    )
                    .small()
                    .weak(),
                );
                crate::check_help::list(
                    ui,
                    "merge-cases-apart",
                    120.0,
                    egui::ScrollArea::vertical().id_salt("merge-cases-apart"),
                    |ui| {
                        for names in &apart {
                            ui.label(egui::RichText::new(names.join(", ")).small().weak());
                        }
                    },
                );
            }
            crate::check_help::list(
                ui,
                "merge-cases",
                360.0,
                egui::ScrollArea::vertical(),
                |ui| {
                    for (k, g) in groups.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut g.on, "");
                            ui.label("keep");
                            egui::ComboBox::from_id_salt(("merge-keep", k))
                                .selected_text(g.names[g.keep].as_str())
                                .show_ui(ui, |ui| {
                                    for (i, n) in g.names.iter().enumerate() {
                                        ui.selectable_value(&mut g.keep, i, n);
                                    }
                                });
                            let others: Vec<String> = g
                                .names
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| *i != g.keep)
                                .map(|(_, n)| format!("\"{n}\""))
                                .collect();
                            ui.label(format!("merges {}", others.join(", ")));
                        });
                    }
                },
            );
            if let Some((m, error)) = &w.status {
                if *error {
                    crate::menu::error_label(ui, m);
                } else {
                    ui.label(egui::RichText::new(m).color(crate::menu::ok_color(ui)));
                }
            }
            ui.separator();
            if let Err(why) = r.model.can_edit() {
                crate::menu::error_label(ui, format!("read-only: {why}"));
            }
            let any = groups.iter().any(|g| g.on);
            merge = ui
                .add_enabled(
                    any && r.model.can_edit().is_ok(),
                    egui::Button::new("Merge"),
                )
                .clicked();
        });
    if said.is_some() {
        r.status = said;
    }
    if merge {
        let map = renames(groups);
        w.status = Some(match apply(r, &map) {
            Ok(m) => (m, false),
            Err(e) => (e, true),
        });
        // Found again from the cases now.
        w.groups = None;
    }
    w.open = open;
    if !open {
        w = MergeCasesWindow::default();
    }
    r.merge_cases = w;
}

#[cfg(test)]
mod tests {
    use super::*;
    use ohl_core::units::Temperature;

    fn case(name: &str, t: f64) -> WeatherCase {
        WeatherCase::still(name, Temperature::from_celsius(t))
    }

    /// The report (2026-11-15): "the duplicate detection doesnt
    /// recognise the angle for the winds and offers to merge 2 winds
    /// coming from different directions". A wind imported as two cases,
    /// from 90° and from 270°, is never offered — as held or mirrored
    /// (the window takes the cases as in their file) — and the
    /// window says why; two cases from 90° are; a case without a direction
    /// is not merged with one of its own direction.
    #[test]
    fn winds_from_different_directions_are_not_offered() {
        use crate::model::{as_shown, mirror_case, side_shown};
        let text = "format = \"ohl-weather-cases\"\nversion = 2\n\
             [[case]]\nname = \"storm — from the right (90°)\"\ntemperature = \"10 °C\"\n\
             wind_pressure = \"500 Pa\"\nwind_direction = 90\n\
             [[case]]\nname = \"storm — from the left (270°)\"\ntemperature = \"10 °C\"\n\
             wind_pressure = \"500 Pa\"\nwind_direction = 270\n\
             [[case]]\nname = \"storm again\"\ntemperature = \"10 °C\"\n\
             wind_pressure = \"500 Pa\"\nwind_direction = \"right\"\n\
             [[case]]\nname = \"storm\"\ntemperature = \"10 °C\"\nwind_pressure = \"500 Pa\"\n";
        let file = ohl_weather::WeatherCases::parse(text).unwrap().cases;
        for mirrored in [false, true] {
            // As the model holds them (or mirrored), then as the window
            // takes them.
            let cases: Vec<WeatherCase> = file
                .iter()
                .map(|c| {
                    let held = as_shown(c.clone());
                    let held = if mirrored { mirror_case(&held) } else { held };
                    side_shown(held, ohl_weather::WindSide::Right)
                })
                .collect();
            let g = groups(&cases);
            let names: Vec<Vec<String>> = g.iter().map(|g| g.names.clone()).collect();
            assert_eq!(
                names,
                vec![vec!["storm — from the right (90°)", "storm again"]],
                "{mirrored}"
            );
            let apart = different_directions(&cases);
            assert_eq!(apart.len(), 1, "{mirrored}");
            assert_eq!(
                apart[0],
                vec![
                    "\"storm — from the right (90°)\" from 90° (from the right)",
                    "\"storm — from the left (270°)\" from 270° (from the left)",
                    "\"storm again\" from 90° (from the right)",
                    "\"storm\" without a direction (across, from the side a check asks for)",
                ]
            );
        }
        // Calm cases: nothing said.
        assert!(different_directions(&[case("a", 10.0), case("b", 10.0)]).is_empty());
    }

    #[test]
    fn groups_by_physics_in_order() {
        let g = groups(&[
            case("a", 10.0),
            case("b", -20.0),
            case("c", 10.0),
            case("d", 80.0),
            case("e", -20.0),
            case("f", 10.0),
        ]);
        let names: Vec<Vec<String>> = g.iter().map(|g| g.names.clone()).collect();
        assert_eq!(names, vec![vec!["a", "c", "f"], vec!["b", "e"]]);
        let mut g = g;
        g[0].keep = 1;
        g[1].on = false;
        let m = renames(&g);
        assert_eq!(
            m.into_iter().collect::<Vec<_>>(),
            vec![("a".into(), "c".into()), ("f".into(), "c".into())]
        );
    }

    /// The names renamed only where cases are named, each once; comments
    /// and the rest kept; a pattern left as written.
    #[test]
    fn files_name_the_kept_case() {
        let map = BTreeMap::from([("10 °C bis".to_owned(), "10 °C".to_owned())]);
        let rules = "format = \"ohl-clearance-rules\"\nversion = 1\nname = \"10 °C bis\"\n\
                     # a comment\n[[rule]]\nname = \"g\"\ntarget = \"same_line\"\nradial = \"3 m\"\ncases = [\"10 °C\", \"10 °C bis\", \"ice*\"]\n\
                     case_pairs = [[\"10 °C bis\", \"x\"], [\"10 °C\", \"x\"]]\n";
        let t = rename_text(rules, &map).unwrap();
        assert!(t.contains("# a comment"), "{t}");
        assert!(
            t.contains("name = \"10 °C bis\""),
            "the file's own name kept: {t}"
        );
        let set = ohl_clearance::RuleSet::parse(&t).unwrap();
        assert_eq!(set.rules[0].cases, ["10 °C", "ice*"]);
        assert_eq!(
            set.rules[0].case_pairs,
            [["10 °C".to_owned(), "x".to_owned()]]
        );
        let loads = "format = \"ohl-load-cases\"\nversion = 1\n[[case]]\nname = \"10 °C bis\"\n\
                     weather = \"10 °C bis\"\n";
        let t = rename_text(loads, &map).unwrap();
        assert!(
            t.contains("name = \"10 °C bis\"") && t.contains("weather = \"10 °C\""),
            "{t}"
        );
        let sheet = "[cases]\nconductors = \"10 °C bis\"\nstringing = \"80 °C\"\n";
        let t = rename_text(sheet, &map).unwrap();
        assert!(t.contains("conductors = \"10 °C\""), "{t}");
        assert!(rename_text("[cases]\nconductors = \"80 °C\"\n", &map).is_none());
        assert!(rename_text("a,b\n1,2\n", &map).is_none(), "not TOML");
        let w = "format = \"ohl-weather-cases\"\nversion = 1\n[[case]]\nname = \"10 °C\"\n\
                 temperature = \"10 °C\"\n[[case]]\nname = \"10 °C bis\"\ntemperature = \"10 °C\"\n";
        let t = without_cases(w, &map).unwrap();
        let names: Vec<String> = ohl_weather::WeatherCases::parse(&t)
            .unwrap()
            .cases
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["10 °C"]);
    }

    /// Every key of a rule file that names cases follows, and the weather case
    /// file's own groups: a group holding only the case merged away holds the
    /// kept one after (2026-12-24: before, it named a case nobody has, and
    /// the check run on the group left that weather out).
    #[test]
    fn the_groups_and_every_key_name_the_kept_case() {
        let map = BTreeMap::from([("10 °C bis".to_owned(), "10 °C".to_owned())]);
        let rules = "format = \"ohl-clearance-rules\"\nversion = 1\n\
             [[lightning_rule]]\nname = \"c\"\nmethod = \"angle\"\nouter_angle = 30.0\n\
             shield_cases = [\"10 °C bis\"]\n\
             [[ice_shedding_rule]]\nname = \"i\"\nbare = \"10 °C bis\"\ndistance = \"3 m\"\n\
             [check]\nwind_study_cases = [\"10 °C bis\", \"10 °C\"]\n";
        let t = rename_text(rules, &map).unwrap();
        let set = ohl_clearance::RuleSet::parse(&t).unwrap();
        assert_eq!(set.lightning_rules[0].shield_cases, ["10 °C"]);
        assert_eq!(set.ice_shedding_rules[0].bare.as_deref(), Some("10 °C"));
        assert_eq!(set.check.unwrap().wind_study_cases, ["10 °C"]);
        let weather = "format = \"ohl-weather-cases\"\nversion = 1\n\
             [[case]]\nname = \"10 °C\"\ntemperature = \"10 °C\"\n\
             [[case]]\nname = \"10 °C bis\"\ntemperature = \"10 °C\"\n\
             [[group]]\nname = \"only it\"\ncases = [\"10 °C bis\"]\n\
             [[group]]\nname = \"both\"\ncases = [\"10 °C\", \"10 °C bis\"]\n";
        let kept = without_cases(weather, &map).unwrap();
        let kept = ohl_weather::WeatherCases::parse(&kept).unwrap();
        assert_eq!(kept.cases.len(), 1);
        assert!(
            kept.groups.iter().all(|g| g.cases == ["10 °C"]),
            "{:?}",
            kept.groups
        );
    }

    /// "Wind 300" becomes "Storm 300": every rule that took it by a pattern
    /// and no longer does is said, with the pattern; one that names it besides
    /// follows and is not. The other way round, a pattern that takes the new
    /// name is said too. The rules themselves stay as they are.
    #[test]
    fn a_case_that_leaves_or_enters_a_pattern_is_said() {
        let rules = "format = \"ohl-clearance-rules\"\nversion = 1\n\
             [[rule]]\nname = \"Ground\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
             cases = [\"Wind*\", \"80 °C\"]\n\
             [[rule]]\nname = \"Named\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
             cases = [\"Wind*\", \"Wind 300\"]\n\
             [[rule]]\nname = \"Every\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
             [[rule]]\nname = \"Pair\"\ntarget = \"same_line\"\nradial = \"3 m\"\n\
             case_pairs = [[\"Ice\", \"wind ?00\"]]\n\
             [[tension_rule]]\nname = \"Storms\"\ncases = [\"storm*\"]\nfactor = 0.4\n\
             [check]\nwind_study_cases = [\"*300\"]\n";
        ohl_clearance::RuleSet::parse(rules).unwrap();
        let files = [("mine.ohlr".to_owned(), rules.to_owned())];
        let to = |old: &str, new: &str| BTreeMap::from([(old.to_owned(), new.to_owned())]);
        let map = to("Wind 300", "Storm 300");
        let said = patterns_of(&files, &map, false);
        assert_eq!(said.len(), 2, "{said:#?}");
        assert!(
            said[0].starts_with("NOT CHECKED: \"Storm 300\""),
            "{said:#?}"
        );
        assert!(
            said[0].contains("mine.ohlr: rule \"Ground\" (Wind*)"),
            "{said:#?}"
        );
        assert!(said[0].contains("rule \"Pair\" (wind ?00)"), "{said:#?}");
        assert!(
            !said[0].contains("Named") && !said[0].contains("Every") && !said[0].contains("check")
        );
        assert!(
            said[1].contains("tension rule \"Storms\" (storm*)"),
            "{said:#?}"
        );
        assert!(!said[1].contains("NOT CHECKED"));
        assert!(
            rename_text(rules, &map)
                .unwrap()
                .contains("[\"Wind*\", \"Storm 300\"]")
        );
        // Back: what was lost is taken again.
        let back = patterns_of(&files, &to("Storm 300", "Wind 300"), false);
        assert!(
            back[0].contains("Storms") && back[1].contains("Ground"),
            "{back:#?}"
        );
        // Merged into a case the project has: that one was taken before.
        assert_eq!(patterns_of(&files, &map, true).len(), 1);
        // A name that stays within every pattern: nothing.
        assert!(patterns_of(&files, &to("Wind 300", "wind 300"), false).is_empty());
        assert!(patterns_of(&files, &to("80 °C", "70 °C"), false).is_empty());
    }

    /// A case renamed in the file's text is told by its weather; one renamed
    /// and changed at once, or one of two alike, is not guessed.
    #[test]
    fn a_renamed_case_is_told_by_its_weather() {
        let file = |cases: &[(&str, f64)]| {
            let mut t = "format = \"ohl-weather-cases\"\nversion = 1\n".to_owned();
            for (n, c) in cases {
                t += &format!("[[case]]\nname = \"{n}\"\ntemperature = \"{c} °C\"\n");
            }
            t
        };
        let before = file(&[("a", 10.0), ("b", 20.0), ("c", 30.0)]);
        let to = |after: &[(&str, f64)]| {
            renamed_between(&before, &file(after))
                .into_iter()
                .collect::<Vec<_>>()
        };
        assert_eq!(
            to(&[("x", 20.0), ("a", 10.0), ("y", 31.0)]),
            [("b".to_owned(), "x".to_owned())]
        );
        assert!(to(&[("a", 10.0), ("x", 20.0), ("y", 20.0), ("c", 30.0)]).is_empty());
        assert!(to(&[("a", 10.0), ("b", 20.0), ("c", 30.0), ("d", 40.0)]).is_empty());
    }
}

#[cfg(test)]
mod project_tests {
    use super::*;

    /// A project with "10 °C" the same weather as its "everyday": merged
    /// into "everyday" — gone from the weather cases, the load case and
    /// the creep case naming "everyday" — in one command, undone as one.
    #[test]
    fn a_duplicate_is_merged_and_undone_as_one() {
        let mut m = crate::tests::synthetic_project_with("merge-cases", |l| {
            l.creep_stretch.creep_case = Some("10 °C".into());
            let mut own = l.parameters();
            own.creep_stretch.load_cases = vec!["10 °C".into()];
            l.routes[0].parameters = Some(own);
        });
        let weather = m.sources.weather.clone().unwrap();
        let loads = m.sources.load_cases.clone().unwrap();
        let mut w = std::fs::read_to_string(&weather).unwrap();
        w.push_str("\n[[case]]\nname = \"10 °C\"\ntemperature = \"10 °C\"\n");
        std::fs::write(&weather, &w).unwrap();
        let l = std::fs::read_to_string(&loads)
            .unwrap()
            .replace("weather = \"everyday\"", "weather = \"10 °C\"");
        std::fs::write(&loads, &l).unwrap();
        m.store_libraries().unwrap();
        m.refresh_project_libraries().unwrap();
        let names = |r: &Ready| -> Vec<String> {
            r.model.cases.iter().map(|c| c.case.name.clone()).collect()
        };
        let mut r = Ready::new(m);
        assert!(names(&r).contains(&"10 °C".to_owned()));
        let cases: Vec<WeatherCase> = r.model.cases.iter().map(|c| c.case.clone()).collect();
        let g = groups(&cases);
        assert_eq!(g.len(), 1, "{g:?}");
        assert_eq!(g[0].names, ["everyday", "10 °C"]);
        let done = apply(&mut r, &renames(&g)).unwrap();
        assert!(done.contains("merged into \"everyday\""), "{done}");
        assert!(!names(&r).contains(&"10 °C".to_owned()));
        assert_eq!(
            r.model.line.creep_stretch.creep_case.as_deref(),
            Some("everyday")
        );
        let own = |r: &Ready| {
            r.model.line.routes[0]
                .parameters
                .clone()
                .unwrap()
                .creep_stretch
        };
        assert_eq!(own(&r).creep_case.as_deref(), Some("everyday"));
        assert_eq!(own(&r).load_cases, ["everyday"]);
        let lc = std::fs::read_to_string(r.model.sources.load_cases.clone().unwrap()).unwrap();
        assert!(!lc.contains("\"10 °C\""), "{lc}");
        // One undo: all of it back.
        r.model.undo().unwrap();
        assert!(names(&r).contains(&"10 °C".to_owned()));
        assert_eq!(
            r.model.line.creep_stretch.creep_case.as_deref(),
            Some("10 °C")
        );
        assert_eq!(own(&r).load_cases, ["10 °C"]);
        let lc = std::fs::read_to_string(r.model.sources.load_cases.clone().unwrap()).unwrap();
        assert!(lc.contains("weather = \"10 °C\""), "{lc}");
    }

    /// A case renamed, in the table and on the library's page: the rule and
    /// the load case that name it, and the creep case, follow (2026-12-24:
    /// before, they went on naming the old name, and a rule naming another
    /// case too was checked in that one alone without a word).
    #[test]
    fn a_renamed_case_is_followed_by_what_names_it() {
        use crate::library::{LibraryKind, LibraryPage, PageAction};
        use crate::tables::{TableKind, TablePage};
        let mut m = crate::tests::synthetic_project_with("rename-case", |l| {
            l.creep_stretch.creep_case = Some("everyday".into());
        });
        let rules = "format = \"ohl-clearance-rules\"\nversion = 1\n\
             [[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
             cases = [\"everyday\", \"max temperature\"]\n\
             [[rule]]\nname = \"by pattern\"\ntarget = \"ground\"\nvertical = \"7 m\"\n\
             cases = [\"every*\", \"us*\"]\n";
        m.editing
            .as_mut()
            .unwrap()
            .session
            .put_library_file("tester", "rules", "mine.ohlr", rules)
            .unwrap();
        m.refresh_project_libraries().unwrap();
        let mut r = Ready::new(m);
        let follows = |r: &Ready, name: &str| {
            assert!(r.model.cases.iter().any(|c| c.case.name == name));
            let files = |kind: &str| -> String {
                let s = &r.model.editing.as_ref().unwrap().session;
                let of = s.library_files(kind).unwrap();
                of.into_iter().map(|f| f.1).collect()
            };
            let rules = files("rules");
            assert!(
                rules.contains(&format!("cases = [\"{name}\", \"max temperature\"]")),
                "{rules}"
            );
            assert!(files("loadcases").contains(&format!("weather = \"{name}\"")));
            let creep = r.model.line.creep_stretch.creep_case.clone();
            assert_eq!(creep.as_deref(), Some(name));
        };
        follows(&r, "everyday");
        // In the table.
        let kind = TableKind::WeatherCases;
        let rows = kind.rows(&r.model, 0);
        let name = kind.column("Name\n ");
        let row = rows.iter().find(|r| r.cells[name] == "everyday").unwrap();
        let mut page = TablePage::default();
        let typed = page.edits.entry(row.key.clone()).or_default();
        typed.insert(name, "mean".into());
        let changes = kind.changes(&r.model, 0, &rows, &page).unwrap();
        r.apply_table(kind, changes);
        assert!(!r.status.as_ref().unwrap().1, "{:?}", r.status);
        follows(&r, "mean");
        // What took it by a pattern does not follow: said.
        let said = r.status.clone().unwrap().0;
        assert!(
            said.contains("NOT CHECKED: \"mean\"") && said.contains("rule \"by pattern\" (every*)"),
            "{said}"
        );
        // On the library's page.
        let kind = LibraryKind::WeatherCases;
        let mut page = LibraryPage::new(kind, &r.model.sources);
        let text = page.text().unwrap();
        page.replace_text_for_test(&text.replace("\"mean\"", "\"usual\""));
        let saved = page.save().unwrap();
        r.libraries.insert(kind, page);
        r.library_saved(kind, PageAction::Saved(saved));
        assert!(!r.status.as_ref().unwrap().1, "{:?}", r.status);
        follows(&r, "usual");
        let said = r.status.clone().unwrap().0;
        assert!(
            said.contains("\"usual\" is now taken by a pattern")
                && said.contains("rule \"by pattern\" (us*)"),
            "{said}"
        );
    }
}
