//! Another program's project brought into an existing project line
//! (decided 2026-10-25): its routes said to be the project's own or new,
//! what appears twice found and settled one by one, the rest added.
//!
//! - **Routes**: each imported route is either one of the project's
//!   (its alignments join that route) or a new route.
//! - **What appears twice** ([`Duplicate`]): an object of the same id with
//!   other values, or of another id at the same place — an alignment point
//!   or structure within the tolerance in plan, a section over the same
//!   structures and sets, a jumper between the same ends — and a library
//!   file of the same name with another text. Each is settled by a
//!   [`Resolution`]: keep the project's (the imported one left out, what
//!   refers to it then refers to the project's), take the imported one (it
//!   replaces the project's, under the project's id), or keep both (the
//!   imported one under an id of its own).
//! - **Towers in both** ([`SharedTower`], decided 2026-10-27): a structure
//!   within the tolerance of one of the project's (of its id or another)
//!   is kept once, as the project's — its id, position, orientation and
//!   type — and its sets are settled one by one ([`SetChoice`]): a set
//!   only in the import added (or left out), a set in both at the same
//!   place the same attachment, a set in both at other places kept as the
//!   project's, taken from the import, or added under a new number. Of
//!   the same id further apart, it is another structure, kept apart under
//!   an id of its own (`T1-2`) with its type; so are alignment points,
//!   and sections, jumpers and alignments of the same id elsewhere (other
//!   structures, another route).
//! - **Library files by what they hold** where that is clear: wire files
//!   cable by cable (a cable of another id added, of the same id with
//!   other data a duplicate: keep the project's or the imported one under
//!   a new id), structure type files by type id; other kinds by name.
//! - Ids are changed in a scratch session with the project's own rename
//!   commands, so whatever refers to an object follows as it does when
//!   one is renamed by hand.
//!
//! - **Two modes** ([`ImportMode`], decided 2026-10-27). *Replace* (the
//!   default): the import is a variant of what it covers — what appears
//!   in both is settled by taking the imported one (a tower in both is
//!   the imported tower, the project's sets it lacks kept where what
//!   stays still hangs on them; a tower of another id at the same place
//!   takes the imported id, what refers to it following), and the
//!   project's structures, sections and jumpers in the stretch the
//!   import covers that it does not hold are removed (the stretch: see
//!   the `stretch` module; each removal listed as a [`Removed`], to keep
//!   instead). An imported route not given is the project's route of
//!   its id, else the one whose alignment points it meets; an imported
//!   alignment on one of the project's alignments (two points or more in
//!   common) replaces the part of it between the first and last of them.
//!   *Add*: what is in both kept as the project's, nothing removed.
//!
//! The result is the merged line and the library files to write
//! ([`ImportPlan`]); the caller writes it as one change (the session's
//! `ReplaceLine`).

use std::collections::{BTreeMap, BTreeSet};

use ohl_line::Line;
use ohl_session::{Command, Kind, Session};
use serde_json::Value;

use crate::projects::ImportedProject;

pub(crate) mod entries;
mod stretch;
mod towers;

pub use stretch::Removed;
pub use towers::{SetChoice, SetState, SharedSet, SharedTower};

/// How the import is done (decided 2026-10-27).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImportMode {
    /// A variant of what the import covers: what is in both taken from
    /// the import, what the project has in the stretch the import covers
    /// and the import has not removed.
    #[default]
    Replace,
    /// Added to the project: what is in both kept as the project's,
    /// nothing removed.
    Add,
}

impl ImportMode {
    /// In words, for the window.
    pub fn words(self) -> &'static str {
        match self {
            Self::Replace => "Replace what the import covers (a variant)",
            Self::Add => "Add to the project (keep the project's)",
        }
    }

    /// One sentence on what it does.
    pub fn sentence(self) -> &'static str {
        match self {
            Self::Replace => {
                "What is in both becomes the imported one, and what the project has between the \
                 import's structures but the import has not (structures, sections, jumpers) is \
                 removed; the line outside that stretch stays."
            }
            Self::Add => {
                "The import's objects are added; what is in both stays the project's (another \
                 choice per object), nothing is removed."
            }
        }
    }

    /// The word of the command line (`--mode`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Add => "add",
        }
    }

    /// Both, in the window's order.
    pub const ALL: [Self; 2] = [Self::Replace, Self::Add];
}

/// How a duplicate is settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resolution {
    /// The project's kept; the imported one left out (what refers to it
    /// refers to the project's).
    KeepExisting,
    /// The imported one replaces the project's (under the project's id).
    TakeImported,
    /// Both kept: the imported one under an id of its own.
    KeepBoth,
}

impl Resolution {
    /// In words, for the window.
    pub fn words(self) -> &'static str {
        match self {
            Self::KeepExisting => "keep the project's",
            Self::TakeImported => "take the imported one",
            Self::KeepBoth => "keep both",
        }
    }

    /// Every resolution, in the window's order.
    pub const ALL: [Self; 3] = [Self::KeepExisting, Self::TakeImported, Self::KeepBoth];
}

/// Why two objects are taken to be the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twice {
    /// The same id, other values.
    SameId,
    /// Another id, the same place.
    SamePlace,
}

/// An object (or library file) that appears in the project and in the
/// import.
#[derive(Debug, Clone, PartialEq)]
pub struct Duplicate {
    /// Key the choice is given by: `structure:T3` (the imported id),
    /// `library:cables/x.ohlw`.
    pub key: String,
    /// The kind, in words (`structure`, `section`, `library file`…).
    pub kind: &'static str,
    /// The project's id (or library file).
    pub existing: String,
    /// The imported one's id.
    pub imported: String,
    /// Why they are taken to be the same.
    pub twice: Twice,
    /// What differs, in words (top-level fields; a library file: "text").
    pub differences: Vec<String>,
    /// How it is settled (the choice given, else keep the project's).
    pub resolution: Resolution,
}

impl Duplicate {
    /// The resolutions it has, in the window's order (a cable taken from
    /// the import replaces the project's under its id, in the project's
    /// wire file; kept both, the imported one gets a new id).
    pub fn choices(&self) -> &'static [Resolution] {
        &Resolution::ALL
    }
}

/// What the import does.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPlan {
    /// The mode it was made in.
    pub mode: ImportMode,
    /// What each imported route became: the project's route, or none (a
    /// new route).
    pub routes: BTreeMap<String, Option<String>>,
    /// The project's objects the import removes (Replace), each with the
    /// choice to keep it.
    pub removed: Vec<Removed>,
    /// What appears twice, in the order the kinds are merged.
    pub duplicates: Vec<Duplicate>,
    /// The towers in both, their sets compared.
    pub shared: Vec<SharedTower>,
    /// Structures of the merged line whose type no type file of the
    /// project holds after the import: structure, type (to say before
    /// importing).
    pub missing_types: Vec<(String, String)>,
    /// Objects the same in both, by kind (left as they are).
    pub identical: BTreeMap<&'static str, usize>,
    /// Objects added, by kind.
    pub added: BTreeMap<&'static str, usize>,
    /// Imported objects given another id: kind, from, to; the project's
    /// structures given the id of the imported tower at their place
    /// (Replace) as kind `structure (the project's)`.
    pub renamed: Vec<(&'static str, String, String)>,
    /// The merged line.
    pub line: Line,
    /// Library files to write: kind, name, text.
    pub libraries: Vec<(String, String, String)>,
    /// What else to know.
    pub notes: Vec<String>,
}

/// How the import is to be done.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportOptions {
    /// Replace (the default) or add.
    pub mode: ImportMode,
    /// Per imported route (its id), the project's route it is (none: a
    /// new route); a route not given is the project's route of the same
    /// id, else new.
    pub routes: BTreeMap<String, Option<String>>,
    /// Alignment points and structures nearer than this in plan are the
    /// same place, m (0: [`DEFAULT_TOLERANCE`]).
    pub tolerance: f64,
    /// The choices, by [`Duplicate::key`] and [`SharedTower::key`] (a
    /// tower in both: the project's kept, or the imported one taken).
    /// Not given: the project's (Add) or the imported one (Replace).
    pub choices: BTreeMap<String, Resolution>,
    /// The removals chosen to keep, by [`Removed::key`].
    pub kept: BTreeSet<String>,
    /// The choices for the sets of towers in both, by [`SharedSet::key`]
    /// (`tower:<imported id>:set:<n>`; not given: the default, the first
    /// of [`SharedSet::choices`]).
    pub sets: BTreeMap<String, SetChoice>,
}

/// Alignment points and structures nearer than this in plan, m, are taken
/// to be the same place.
pub const DEFAULT_TOLERANCE: f64 = 1.0;

const USER: &str = "import";

/// What the import does not bring over from the line `theirs`, a note each: a
/// coordinate system given on one side only, another height datum, other
/// settings of the line (2026-12-24: before, not said).
fn settings_notes(existing: &Line, theirs: &Line) -> Vec<String> {
    let mut out = Vec::new();
    // (Two different ones are refused.)
    if existing.crs != theirs.crs {
        let (has, crs, not) = if existing.crs.is_empty() {
            ("the import", &theirs.crs, "the project")
        } else {
            ("the project", &existing.crs, "the import")
        };
        out.push(format!(
            "NOT ON THE SAFE SIDE: {has} is in \"{crs}\", {not} gives no coordinate system: its \
             coordinates are taken as they are, and in another system the towers stand in the \
             wrong place. Safe: the coordinate system given in both (Project › Terrain › Coordinate system › Define)"
        ));
    }
    out.extend(ohl_session::join::height_datum_note(
        existing,
        theirs,
        "the import",
    ));
    let settings = ohl_session::join::settings_that_differ(existing, theirs);
    if !settings.is_empty() {
        out.push(format!(
            "the import's {} differ from the project's: the project's apply to what is imported",
            settings.join(", ")
        ));
    }
    out
}

/// The import of `imported` into `existing` (the project line's line)
/// with its library files `existing_libs` (kind, name, text), as `options`
/// say: what appears twice, settled by the choices given (else keeping
/// the project's), and the merged line. Refused when the coordinate
/// systems differ. Nothing is written.
pub fn plan(
    existing: &Line,
    existing_libs: &[(String, String, String)],
    imported: &ImportedProject,
    options: &ImportOptions,
) -> Result<ImportPlan, String> {
    if !existing.crs.is_empty()
        && !imported.line.crs.is_empty()
        && existing.crs != imported.line.crs
    {
        return Err(format!(
            "the import is in \"{}\", the project in \"{}\": reproject one of them first",
            imported.line.crs, existing.crs
        ));
    }
    let tolerance = if options.tolerance > 0.0 {
        options.tolerance
    } else {
        DEFAULT_TOLERANCE
    };
    let replace = options.mode == ImportMode::Replace;
    let mut out = ImportPlan {
        mode: options.mode,
        routes: BTreeMap::new(),
        removed: Vec::new(),
        duplicates: Vec::new(),
        shared: Vec::new(),
        missing_types: Vec::new(),
        identical: BTreeMap::new(),
        added: BTreeMap::new(),
        renamed: Vec::new(),
        line: existing.clone(),
        libraries: Vec::new(),
        notes: settings_notes(existing, &imported.line),
    };
    // Not chosen: the project's (Add), the imported one (Replace).
    let default = if replace {
        Resolution::TakeImported
    } else {
        Resolution::KeepExisting
    };
    let choose = |key: &str| options.choices.get(key).copied().unwrap_or(default);
    // Replace: the stretch the import covers cleared of what the import
    // has not, the project's towers at the import's places under the
    // import's ids.
    let ours = if replace {
        variant(existing, imported, tolerance, options, &choose, &mut out)?
    } else {
        existing.clone()
    };
    let existing = &ours;
    let mut scratch = Scratch::new(&imported.line)?;
    scratch.take_loads(&imported.libraries)?;
    // Ids taken in the project and given out so far.
    let mut taken: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
    // The structures as they are in effect, each line with its own
    // library files (a tower's sets may live in its type).
    let ours_in_effect = towers::effective(existing, existing_libs);
    let theirs_in_effect = towers::effective(&imported.line, &imported.libraries);

    // Routes: the project's (renamed to it, the imported route left out)
    // or new (renamed only if its id is taken).
    let mut route_to_existing: BTreeSet<String> = BTreeSet::new();
    let ids = |v: Vec<String>| -> BTreeSet<String> { v.into_iter().collect() };
    taken.insert(
        "route",
        ids(existing.routes.iter().map(|r| r.id.clone()).collect()),
    );
    for r in scratch.line().routes.clone() {
        // Not said: the project's route of the same id, if any; in
        // Replace mode else the one whose alignment points it meets.
        let said = match options.routes.get(&r.id) {
            Some(x) => x.clone(),
            None => existing
                .routes
                .iter()
                .any(|x| x.id == r.id)
                .then(|| r.id.clone())
                .or_else(|| {
                    replace
                        .then(|| route_met(existing, scratch.line(), &r.id, tolerance))
                        .flatten()
                }),
        };
        out.routes.insert(
            r.id.clone(),
            said.clone()
                .filter(|e| existing.routes.iter().any(|x| x.id == *e)),
        );
        match said {
            Some(e) if existing.routes.iter().any(|x| x.id == e) => {
                if r.id != e {
                    scratch.rename(Kind::Route, "route", &r.id, &e, &mut out)?;
                }
                route_to_existing.insert(e);
            }
            _ => {
                if taken["route"].contains(&r.id) {
                    let to = free_id(&r.id, &taken["route"], &scratch.ids(Kind::Route));
                    scratch.rename(Kind::Route, "route", &r.id, &to, &mut out)?;
                    taken.get_mut("route").unwrap().insert(to);
                }
            }
        }
    }

    // Alignment points and structures: the same id within the tolerance,
    // or another id at the same place. The same id further away is
    // another object (kept apart under an id of its own); a structure in
    // both is kept once, as the project's, its sets settled one by one.
    let mut settled: BTreeMap<(&'static str, String), Resolution> = BTreeMap::new();
    // Objects of the same id elsewhere kept apart, by kind.
    let mut apart: BTreeMap<&'static str, usize> = BTreeMap::new();
    // Imported structures kept apart (their new id → the imported id).
    let mut far: BTreeMap<String, String> = BTreeMap::new();
    for (kind, word) in [
        (Kind::AlignmentPoint, "alignment point"),
        (Kind::Structure, "structure"),
    ] {
        let theirs: Vec<(String, [f64; 2], Value)> = match kind {
            Kind::AlignmentPoint => scratch
                .line()
                .alignment_points
                .iter()
                .map(|p| (p.id.clone(), [p.position[0], p.position[1]], json(p)))
                .collect(),
            _ => scratch
                .line()
                .structures
                .iter()
                .map(|s| (s.id.clone(), [s.position[0], s.position[1]], json(s)))
                .collect(),
        };
        let ours: Vec<(String, [f64; 2], Value)> = match kind {
            Kind::AlignmentPoint => existing
                .alignment_points
                .iter()
                .map(|p| (p.id.clone(), [p.position[0], p.position[1]], json(p)))
                .collect(),
            _ => existing
                .structures
                .iter()
                .map(|s| (s.id.clone(), [s.position[0], s.position[1]], json(s)))
                .collect(),
        };
        let ours_ids: BTreeSet<String> = ours.iter().map(|o| o.0.clone()).collect();
        let mut used: BTreeSet<String> = BTreeSet::new();
        for (id, at, value) in theirs {
            let d = |o: &(String, [f64; 2], Value)| (o.1[0] - at[0]).hypot(o.1[1] - at[1]);
            let same_id = ours.iter().find(|o| o.0 == id);
            let near = || {
                ours.iter()
                    .filter(|o| !used.contains(&o.0))
                    .filter(|o| d(o) < tolerance)
                    .min_by(|a, b| d(a).total_cmp(&d(b)))
            };
            let found = same_id.filter(|o| d(o) <= tolerance).or_else(near);
            let Some((eid, _, evalue)) = found else {
                if let Some(o) = same_id {
                    // The same id elsewhere: another object.
                    let to = free_apart(&id, &ours_ids, &scratch.ids(kind));
                    scratch.rename(kind, word, &id, &to, &mut out)?;
                    if kind == Kind::Structure {
                        out.notes.push(format!(
                            "structure {id} of the import stands {:.1} m from the project's \
                             {id}: a structure of its own, now {to}",
                            d(o)
                        ));
                        far.insert(to, id.clone());
                    } else {
                        *apart.entry(word).or_default() += 1;
                    }
                }
                *out.added.entry(word).or_default() += 1;
                continue;
            };
            used.insert(eid.clone());
            if kind == Kind::Structure {
                let (ours_now, theirs_now) = (
                    ours_in_effect.get(eid).map(json),
                    theirs_in_effect.get(&id).map(json),
                );
                if *eid == id && *evalue == value && ours_now == theirs_now {
                    *out.identical.entry(word).or_default() += 1;
                    settled.insert((word, id.clone()), Resolution::KeepExisting);
                    continue;
                }
                if let (Some(e), Some(i)) = (ours_in_effect.get(eid), theirs_in_effect.get(&id)) {
                    let mut t = towers::compare(e, i, tolerance, |k| options.sets.get(k).copied());
                    // The project's tower kept (its sets settled one by
                    // one), or the imported one taken (as it is).
                    t.resolution = match choose(&t.key) {
                        Resolution::TakeImported => Resolution::TakeImported,
                        _ => Resolution::KeepExisting,
                    };
                    if t.resolution == Resolution::TakeImported {
                        for s in &mut t.sets {
                            s.choice = None;
                            s.new_set = None;
                        }
                    }
                    out.shared.push(t);
                }
                if *eid != id {
                    scratch.rename(kind, word, &id, eid, &mut out)?;
                }
                settled.insert((word, eid.clone()), Resolution::KeepExisting);
                continue;
            }
            if *eid == id && *evalue == value {
                *out.identical.entry(word).or_default() += 1;
                settled.insert((word, id.clone()), Resolution::KeepExisting);
                continue;
            }
            // At the same place, alike but for its id: the project's.
            if differences(evalue, &value).is_empty() {
                *out.identical.entry(word).or_default() += 1;
                scratch.rename(kind, word, &id, eid, &mut out)?;
                settled.insert((word, eid.clone()), Resolution::KeepExisting);
                continue;
            }
            let key = format!("{}:{id}", kind.as_str());
            let resolution = choose(&key);
            out.duplicates.push(Duplicate {
                key,
                kind: word,
                existing: eid.clone(),
                imported: id.clone(),
                twice: if *eid == id {
                    Twice::SameId
                } else {
                    Twice::SamePlace
                },
                differences: differences(evalue, &value),
                resolution,
            });
            let to = match resolution {
                Resolution::KeepExisting | Resolution::TakeImported => eid.clone(),
                Resolution::KeepBoth => {
                    if ours_ids.contains(&id) {
                        free_id(&id, &ours_ids, &scratch.ids(kind))
                    } else {
                        id.clone()
                    }
                }
            };
            if to != id {
                scratch.rename(kind, word, &id, &to, &mut out)?;
            }
            settled.insert((word, to), resolution);
        }
    }

    // What the import's line takes on before its sections are compared:
    // the structure types of its own given new ids, the sets of towers in
    // both given new numbers or left out, the cables given new ids.
    let mut line = scratch.line().clone();
    let mut handled: BTreeSet<(String, String)> = BTreeSet::new();
    // The towers kept as the project's (their types kept).
    let shared: Vec<SharedTower> = out
        .shared
        .iter()
        .filter(|t| t.resolution == Resolution::KeepExisting)
        .cloned()
        .collect();
    let types = structure_types(
        existing_libs,
        imported,
        &shared,
        &far,
        &choose,
        &mut out,
        &mut handled,
    );
    for s in &mut line.structures {
        if let Some(t) = s.structure_type.as_ref().and_then(|t| types.get(t)) {
            s.structure_type = Some(t.clone());
        }
    }
    let mut gone: BTreeSet<(String, u32)> = BTreeSet::new();
    let mut value = json(&line);
    for t in &out.shared {
        for s in &t.sets {
            match (s.choice, s.new_set) {
                (Some(towers::SetChoice::NewNumber), Some(n)) => {
                    towers::renumber(&mut value, &t.existing, s.set, n);
                }
                (Some(towers::SetChoice::LeaveOut), _) => {
                    gone.insert((t.existing.clone(), s.set));
                }
                _ => {}
            }
        }
    }
    let cables = cables(existing_libs, imported, &choose, &mut out, &mut handled);
    rename_cables(&mut value, &cables);
    line = serde_json::from_value(value).map_err(|e| format!("the import's line: {e}"))?;
    // The wire types the import's line is on, under their ids in the
    // project.
    let on: BTreeSet<String> = (line.sections.iter().map(|s| s.cable.clone()))
        .chain(line.jumpers.iter().map(|j| j.cable.clone()))
        .collect();
    // The imported tower's own wire points renumbered too, so the
    // import's line checks until it is merged.
    for t in &out.shared {
        let Some(st) = line.structures.iter_mut().find(|s| s.id == t.existing) else {
            continue;
        };
        for s in &t.sets {
            if let (Some(towers::SetChoice::NewNumber), Some(n)) = (s.choice, s.new_set) {
                for w in st.wires.iter_mut().filter(|w| w.set == Some(s.set)) {
                    w.set = Some(n);
                }
            }
        }
    }
    let left = towers::leave_out(&mut line, &gone);
    if !left.is_empty() {
        out.notes.push(format!(
            "left out with the sets left out: {}",
            left.join(", ")
        ));
    }
    if line != *scratch.line() {
        scratch.replace(line)?;
    }

    // Systems, alignments, sections, jumpers, spacers, circuits: the same
    // id, or (sections, jumpers) the same place once the structures are
    // matched. A section, jumper or alignment of the same id elsewhere
    // (other structures, another route) is another object, kept apart.
    // Imported alignment → the project's it is spliced into (Replace).
    let mut spliced: Vec<(String, String)> = Vec::new();
    for (kind, word) in [
        (None, "system"),
        (Some(Kind::Alignment), "alignment"),
        (Some(Kind::Section), "section"),
        (Some(Kind::Jumper), "jumper"),
        (Some(Kind::Spacer), "spacer"),
        (None, "circuit"),
    ] {
        let theirs = objects(scratch.line(), word);
        let ours = objects(existing, word);
        let ours_ids: BTreeSet<String> = ours.iter().map(|o| o.0.clone()).collect();
        let place = |v: &Value| -> Option<Value> {
            match word {
                "section" => v.get("points").cloned(),
                "jumper" => Some(Value::Array(vec![
                    v.get("from").cloned().unwrap_or(Value::Null),
                    v.get("to").cloned().unwrap_or(Value::Null),
                ])),
                _ => None,
            }
        };
        // Where it is, to tell one of the same id elsewhere.
        let whereabouts = |v: &Value| -> Option<Value> {
            match word {
                "alignment" => v.get("route").cloned(),
                _ => place(v),
            }
        };
        // An imported object moved off an id another of the import takes
        // (its original id → where it waits), and the ids settled so far.
        let mut moved: BTreeMap<String, String> = BTreeMap::new();
        let mut done: BTreeSet<String> = BTreeSet::new();
        for (id, value) in theirs {
            // Where it is now (moved aside, or as read).
            let cur = moved.remove(&id).unwrap_or_else(|| id.clone());
            // Replace: an alignment on one of the project's (two points or
            // more in common) replaces the part of it between them.
            if replace
                && word == "alignment"
                && let Some(eid) = splice_target(existing, scratch.line(), &id)
            {
                spliced.push((id.clone(), eid));
                settled.insert((word, id.clone()), Resolution::KeepExisting);
                continue;
            }
            // An alignment of a route said to be the project's: by id.
            let same_id = ours.iter().find(|o| o.0 == id);
            let elsewhere = same_id.is_some_and(|o| {
                whereabouts(&value).is_some() && whereabouts(&o.1) != whereabouts(&value)
            });
            let same_place = || {
                let p = place(&value)?;
                ours.iter().find(|o| place(&o.1).as_ref() == Some(&p))
            };
            let found = if elsewhere {
                same_place()
            } else {
                same_id.or_else(same_place)
            };
            let Some((eid, evalue)) = found else {
                if let Some(k) = kind
                    && (elsewhere || cur != id)
                {
                    let to = free_apart(&id, &ours_ids, &ids_of(scratch.line(), word));
                    scratch.rename(k, word, &cur, &to, &mut out)?;
                    if let Some(r) = out.renamed.last_mut() {
                        r.1 = id.clone();
                    }
                    *apart.entry(word).or_default() += 1;
                    done.insert(to);
                } else {
                    done.insert(cur.clone());
                }
                *out.added.entry(word).or_default() += 1;
                continue;
            };
            if *eid == id && *evalue == value {
                *out.identical.entry(word).or_default() += 1;
                settled.insert((word, cur.clone()), Resolution::KeepExisting);
                done.insert(cur);
                continue;
            }
            let key = format!("{word}:{id}");
            let resolution = choose(&key);
            out.duplicates.push(Duplicate {
                key,
                kind: word,
                existing: eid.clone(),
                imported: id.clone(),
                twice: if *eid == id {
                    Twice::SameId
                } else {
                    Twice::SamePlace
                },
                differences: differences(evalue, &value),
                resolution,
            });
            let mut to = match resolution {
                Resolution::KeepExisting | Resolution::TakeImported => eid.clone(),
                Resolution::KeepBoth if ours_ids.contains(&id) || cur != id => {
                    free_id(&id, &ours_ids, &ids_of(scratch.line(), word))
                }
                Resolution::KeepBoth => id.clone(),
            };
            if let Some(k) = kind
                && to != cur
                && ids_of(scratch.line(), word).contains(&to)
            {
                if done.contains(&to) {
                    // Another of the import is that object already (two of
                    // the import at its place): this one kept apart.
                    let apart_to = free_id(&id, &ours_ids, &ids_of(scratch.line(), word));
                    out.notes.push(format!(
                        "{word} {id} of the import is at the place of {to}, as another of the \
                         import is: kept apart as {apart_to}"
                    ));
                    to = apart_to;
                } else {
                    // One of the import not settled yet holds that id: it
                    // waits under another (reported 2026-10-27:
                    // "section sec13 exists already").
                    let mut n = 1;
                    let mut wait = format!("{to}~{n}");
                    while ids_of(scratch.line(), word).contains(&wait) {
                        n += 1;
                        wait = format!("{to}~{n}");
                    }
                    scratch.session_rename(k, &to, &wait)?;
                    moved.insert(to.clone(), wait);
                }
            }
            if to != cur {
                match (kind, word) {
                    (Some(k), _) => scratch.rename(k, word, &cur, &to, &mut out)?,
                    (None, "system") => scratch.rename_system(&cur, &to, &mut out)?,
                    _ => scratch.rename_circuit(&cur, &to, &mut out)?,
                }
                // Said as from its id as read.
                if cur != id
                    && let Some(r) = out.renamed.last_mut()
                {
                    r.1 = id.clone();
                }
            }
            done.insert(to.clone());
            settled.insert((word, to), resolution);
        }
    }
    for (word, n) in &apart {
        out.notes.push(format!(
            "{n} {word}{} of the import of an id the project gives to another elsewhere: \
             kept apart under ids of their own",
            if *n == 1 { "" } else { "s" }
        ));
    }

    // The merged line: the project's, the imported objects added or
    // replacing as settled; the project's settings kept.
    let theirs = scratch.line().clone();
    let (their_structures, their_alignments) =
        (theirs.structures.clone(), theirs.alignments.clone());
    let mut line = existing.clone();
    let keep = |word: &'static str, id: &str| -> bool {
        // Added, or settled by taking the imported one or keeping both.
        !matches!(
            settled.get(&(word, id.to_owned())),
            Some(Resolution::KeepExisting)
        )
    };
    merge_into(
        &mut line.routes,
        theirs.routes,
        |r| &r.id,
        |r| !route_to_existing.contains(&r.id),
    );
    merge_into(
        &mut line.alignment_points,
        theirs.alignment_points,
        |p| &p.id,
        |p| keep("alignment point", &p.id),
    );
    merge_into(
        &mut line.alignments,
        theirs.alignments,
        |a| &a.id,
        |a| keep("alignment", &a.id),
    );
    merge_into(
        &mut line.structures,
        theirs.structures,
        |s| &s.id,
        |s| keep("structure", &s.id),
    );
    merge_into(
        &mut line.systems,
        theirs.systems,
        |s| &s.id,
        |s| keep("system", &s.id),
    );
    merge_into(
        &mut line.sections,
        theirs.sections,
        |s| &s.id,
        |s| keep("section", &s.id),
    );
    merge_into(
        &mut line.jumpers,
        theirs.jumpers,
        |j| &j.id,
        |j| keep("jumper", &j.id),
    );
    merge_into(
        &mut line.spacers,
        theirs.spacers,
        |s| &s.id,
        |s| keep("spacer", &s.id),
    );
    merge_into(
        &mut line.circuits,
        theirs.circuits,
        |c| &c.id,
        |c| keep("circuit", &c.id),
    );
    // The towers in both: the project's, with the imported sets added as
    // chosen; or the imported one taken as it is.
    for t in &out.shared {
        let (Some(ours), Some(theirs)) = (
            ours_in_effect.get(&t.existing),
            theirs_in_effect.get(&t.imported),
        ) else {
            continue;
        };
        let Some(s) = line.structures.iter_mut().find(|s| s.id == t.existing) else {
            continue;
        };
        if t.resolution == Resolution::TakeImported {
            if let Some(i) = their_structures.iter().find(|x| x.id == t.existing) {
                *s = i.clone();
            }
        } else {
            let notes = towers::apply(t, s, ours, theirs);
            out.notes.extend(notes);
        }
    }
    // An alignment of a route said to be the project's that adds points
    // to it: kept as the import gives it (a route may hold several);
    // in Replace mode one on the project's alignment spliced into it.
    let before: BTreeSet<String> = existing
        .alignment_points
        .iter()
        .map(|p| p.id.clone())
        .collect();
    for (i, e) in &spliced {
        let Some(a) = their_alignments.iter().find(|a| a.id == *i) else {
            continue;
        };
        if let Some(note) = splice(&mut line, e, &a.points, &before) {
            out.notes.push(note);
        }
    }
    // The taken towers keep the project's sets they lack where what stays
    // hangs on them.
    keep_sets(&mut line, &mut out, &ours_in_effect, &theirs_in_effect);
    out.line = line;

    // Library files: by kind and name (wire and structure type files
    // above, by what they hold).
    let loads = loads_of_import(&scratch, existing_libs, &settled, &mut out)?;
    for (kind, name, text) in (imported.libraries.iter())
        .filter(|(k, ..)| k != LOADS)
        .chain(&loads)
    {
        if handled.contains(&(kind.clone(), name.clone())) {
            continue;
        }
        match existing_libs
            .iter()
            .find(|(k, n, _)| k == kind && n == name)
        {
            None => {
                *out.added.entry("library file").or_default() += 1;
                out.libraries
                    .push((kind.clone(), name.clone(), text.clone()));
            }
            Some((_, _, t)) if t == text => {
                *out.identical.entry("library file").or_default() += 1;
            }
            Some(_) => {
                let key = format!("library:{kind}/{name}");
                let resolution = choose(&key);
                out.duplicates.push(Duplicate {
                    key,
                    kind: "library file",
                    existing: format!("{kind}/{name}"),
                    imported: format!("{kind}/{name}"),
                    twice: Twice::SameId,
                    differences: vec!["text".into()],
                    resolution,
                });
                match resolution {
                    Resolution::KeepExisting => {}
                    Resolution::TakeImported => {
                        out.libraries
                            .push((kind.clone(), name.clone(), text.clone()));
                    }
                    Resolution::KeepBoth => {
                        let names: BTreeSet<String> = existing_libs
                            .iter()
                            .filter(|(k, ..)| k == kind)
                            .map(|(_, n, _)| n.clone())
                            .collect();
                        let to = free_file_name(name, &names);
                        out.renamed.push(("library file", name.clone(), to.clone()));
                        out.libraries.push((kind.clone(), to, text.clone()));
                        out.notes.push(format!(
                            "library {kind}/{name}: the imported file kept as another file; \
                             what the import refers to by that name takes the project's"
                        ));
                    }
                }
            }
        }
    }
    check_libraries(existing_libs, &on, &mut out);
    // The import gets everything in, the rules are checked afterwards
    // (decided 2026-10-27): a merged line that does not check is mended as
    // safe mode mends a plugin's (e.g. a variant labelling the phases of a
    // conductor the project continues otherwise), each mend said.
    // In Replace mode the variant is the new state: along a joined
    // conductor its names win (decided 2026-10-27).
    let imported_sections: BTreeSet<String> = match options.mode {
        ImportMode::Replace => scratch
            .line()
            .sections
            .iter()
            .map(|s| s.id.clone())
            .collect(),
        ImportMode::Add => BTreeSet::new(),
    };
    crate::projects::mend_preferring(&mut out.line, &mut out.notes, &|id: &str| {
        imported_sections.contains(id)
    });
    if let Err(e) = out.line.validate() {
        out.notes
            .push(format!("the merged line does not check yet: {e}"));
    }
    out.notes.extend(imported.notes.iter().cloned());
    Ok(out)
}

/// Replace mode: the project line with the stretch the import covers
/// cleared of what the import has not (the removals listed in `out`), and
/// the project's towers at the import's places of another id given the
/// imported id (what refers to them following) unless the project has
/// that id or the tower is chosen to stay the project's.
fn variant(
    existing: &Line,
    imported: &ImportedProject,
    tolerance: f64,
    options: &ImportOptions,
    choose: &dyn Fn(&str) -> Resolution,
    out: &mut ImportPlan,
) -> Result<Line, String> {
    let found = stretch::find(existing, &imported.line, tolerance);
    let joined = stretch::joins(&imported.line, &found.matched);
    // The import's sections and jumpers by the project's ids (an imported
    // structure not matched never meets one of the project's).
    let map = |s: &str| {
        found
            .matched
            .get(s)
            .cloned()
            .unwrap_or_else(|| format!("\u{0}{s}"))
    };
    let their_sections: BTreeSet<Vec<(String, u32)>> = imported
        .line
        .sections
        .iter()
        .map(|s| {
            s.points
                .iter()
                .map(|p| (map(&p.structure), p.set))
                .collect()
        })
        .collect();
    let their_jumpers: BTreeSet<Vec<(String, u32)>> = imported
        .line
        .jumpers
        .iter()
        .map(|j| {
            let mut v: Vec<(String, u32)> =
                j.points().map(|p| (map(&p.structure), p.set)).collect();
            v.sort();
            v
        })
        .collect();
    // The import's spans from a structure in both: its project id, the
    // far end's id as imported and where it stands.
    let their_spans: Vec<stretch::TheirSpan> = imported
        .line
        .sections
        .iter()
        .flat_map(|s| s.points.windows(2))
        .flat_map(|w| [(&w[0], &w[1]), (&w[1], &w[0])])
        .filter_map(|(a, b)| {
            let from = found.matched.get(&a.structure)?.clone();
            let far = imported.line.structure(&b.structure)?;
            Some(stretch::TheirSpan {
                from,
                to: b.structure.clone(),
                to_position: far.position,
            })
        })
        .collect();
    out.removed = stretch::removals(
        existing,
        &found,
        &joined,
        &their_sections,
        &their_jumpers,
        &their_spans,
        &options.kept,
    );
    if joined.is_empty() && !found.matched.is_empty() {
        out.notes.push(
            "the import's structures in both are not joined by its sections or alignments: it \
             covers no stretch of the project's line, nothing is removed"
                .into(),
        );
    }
    for r in out
        .removed
        .iter()
        .filter(|r| r.kind == "section" && !r.keep && r.why.contains("crosses"))
    {
        out.notes.push(format!(
            "section {} of the project ran out of the stretch the import covers through a \
             removed structure: split at the stretch's end, {} kept outside it as {}",
            r.id,
            if r.pieces.len() == 1 {
                "its part"
            } else {
                "its parts"
            },
            if r.pieces.len() == 1 {
                "a section of its own (same id)".to_owned()
            } else {
                format!("{} sections (the first under its id)", r.pieces.len())
            }
        ));
    }
    let mut line = existing.clone();
    stretch::remove(&mut line, &out.removed);
    let mut ids: BTreeSet<String> = line.structures.iter().map(|s| s.id.clone()).collect();
    let mut renames = Vec::new();
    for (i, e) in &found.matched {
        if i == e || ids.contains(i) || choose(&format!("tower:{i}")) != Resolution::TakeImported {
            continue;
        }
        ids.remove(e);
        ids.insert(i.clone());
        renames.push((e.clone(), i.clone()));
    }
    if renames.is_empty() {
        return Ok(line);
    }
    let mut s = Scratch::new(&line)?;
    for (e, i) in renames {
        s.session
            .apply(
                USER,
                Command::Rename {
                    kind: Kind::Structure,
                    id: e.clone(),
                    new_id: i.clone(),
                },
            )
            .map_err(|x| format!("the project's structure {e} → {i}: {x}"))?;
        out.renamed.push(("structure (the project's)", e, i));
    }
    Ok(s.line().clone())
}

/// Replace mode: the project's route the imported route `id` meets — the
/// one with the most alignment points within `tolerance` of the imported
/// route's (two at least).
fn route_met(existing: &Line, theirs: &Line, id: &str, tolerance: f64) -> Option<String> {
    let points = |line: &Line, route: &str| -> Vec<[f64; 2]> {
        line.alignments
            .iter()
            .filter(|a| a.route == route)
            .flat_map(|a| &a.points)
            .filter_map(|p| line.alignment_point(p))
            .map(|p| [p.position[0], p.position[1]])
            .collect()
    };
    let theirs = points(theirs, id);
    existing
        .routes
        .iter()
        .map(|r| {
            let ours = points(existing, &r.id);
            let n = theirs
                .iter()
                .filter(|p| {
                    ours.iter()
                        .any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < tolerance)
                })
                .count();
            (n, r.id.clone())
        })
        .filter(|(n, _)| *n >= 2)
        .max_by_key(|(n, _)| *n)
        .map(|(_, r)| r)
}

/// Replace mode: the project's alignment of the same route the imported
/// alignment `id` has the most points in common with (two at least; its
/// points already given the project's ids where at the same place).
fn splice_target(existing: &Line, theirs: &Line, id: &str) -> Option<String> {
    let a = theirs.alignment_by_id(id)?;
    existing
        .alignments
        .iter()
        .filter(|e| e.route == a.route)
        .map(|e| {
            let n = a.points.iter().filter(|p| e.points.contains(p)).count();
            (n, e.id.clone())
        })
        .filter(|(n, _)| *n >= 2)
        .max_by_key(|(n, _)| *n)
        .map(|(_, e)| e)
}

/// The points of the project's alignment `id` from the first to the last
/// it has in common with the imported points `theirs` replaced by those
/// of the import between them (and the import's beyond them where the
/// project's alignment ends there). Points that then are on no alignment
/// leave the line: the project's taken off, the import's not used
/// (`before`: the project's points before the import). A note when
/// anything changed.
fn splice(
    line: &mut Line,
    id: &str,
    theirs: &[String],
    before: &BTreeSet<String>,
) -> Option<String> {
    let k = line.alignments.iter().position(|a| a.id == id)?;
    let ours = line.alignments[k].points.clone();
    let common = |q: &[String]| -> Vec<(usize, usize)> {
        q.iter()
            .enumerate()
            .filter_map(|(a, p)| ours.iter().position(|x| x == p).map(|i| (a, i)))
            .collect()
    };
    let mut q = theirs.to_vec();
    let mut c = common(&q);
    if c.len() < 2 {
        return None;
    }
    if c[0].1 > c[c.len() - 1].1 {
        q.reverse();
        c = common(&q);
    }
    let ((a0, i0), (a1, i1)) = (c[0], c[c.len() - 1]);
    let mut new: Vec<String> = Vec::new();
    if i0 == 0 {
        new.extend(q[..a0].iter().cloned());
    }
    new.extend(ours[..i0].iter().cloned());
    new.extend(q[a0..=a1].iter().cloned());
    new.extend(ours[i1 + 1..].iter().cloned());
    if i1 + 1 == ours.len() {
        new.extend(q[a1 + 1..].iter().cloned());
    }
    let mut seen = BTreeSet::new();
    new.retain(|p| seen.insert(p.clone()));
    if new == ours {
        return None;
    }
    let dropped: Vec<String> = ours[i0..=i1]
        .iter()
        .filter(|p| !new.contains(p))
        .cloned()
        .collect();
    line.alignments[k].points = new;
    let on: BTreeSet<String> = line
        .alignments
        .iter()
        .flat_map(|a| a.points.iter().cloned())
        .collect();
    line.alignment_points
        .retain(|p| on.contains(&p.id) || (before.contains(&p.id) && !dropped.contains(&p.id)));
    Some(format!(
        "alignment {id}: from {} to {} the import's points ({}){}",
        ours[i0],
        ours[i1],
        a1 - a0 + 1,
        if dropped.is_empty() {
            String::new()
        } else {
            format!("; the project's {} taken off", dropped.join(", "))
        }
    ))
}

/// The towers taken from the import keep the project's sets they lack
/// where what stays in the merged `line` (a section, jumper or circuit
/// start) still hangs on them; each set only the project's says what
/// hangs on it ([`SharedSet::kept_for`], none: it went with the
/// project's tower).
fn keep_sets(
    line: &mut Line,
    out: &mut ImportPlan,
    ours_in_effect: &BTreeMap<String, ohl_line::Structure>,
    theirs_in_effect: &BTreeMap<String, ohl_line::Structure>,
) {
    for k in 0..out.shared.len() {
        let t = &out.shared[k];
        if t.resolution != Resolution::TakeImported {
            continue;
        }
        let (Some(o), Some(i)) = (
            ours_in_effect.get(&t.existing),
            theirs_in_effect.get(&t.imported),
        ) else {
            continue;
        };
        let mut users: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        let mut hang = |set: u32, what: String| {
            let u = users.entry(set).or_default();
            if !u.contains(&what) {
                u.push(what);
            }
        };
        for s in &line.sections {
            for p in s.points.iter().filter(|p| p.structure == t.existing) {
                hang(p.set, format!("section {}", s.id));
            }
        }
        for j in &line.jumpers {
            for p in j.points().filter(|p| p.structure == t.existing) {
                hang(p.set, format!("jumper {}", j.id));
            }
        }
        for p in line
            .circuit_starts
            .iter()
            .filter(|p| p.structure == t.existing)
        {
            hang(p.set, "a circuit start".into());
        }
        let missing: Vec<u32> = users
            .keys()
            .filter(|n| i.wire_at_set(**n).is_none() && o.wire_at_set(**n).is_some())
            .copied()
            .collect();
        let carry = SharedTower {
            sets: t
                .sets
                .iter()
                .filter(|s| missing.contains(&s.set))
                .map(|s| SharedSet {
                    choice: Some(SetChoice::Add),
                    new_set: None,
                    ..s.clone()
                })
                .collect(),
            ..t.clone()
        };
        if let Some(st) = line.structures.iter_mut().find(|s| s.id == carry.existing)
            && !carry.sets.is_empty()
        {
            let notes = towers::apply(&carry, st, i, o);
            out.notes.extend(notes);
        }
        for s in out.shared[k]
            .sets
            .iter_mut()
            .filter(|s| s.state == SetState::OnlyExisting)
        {
            s.kept_for = users.get(&s.set).cloned().unwrap_or_default();
        }
    }
}

/// The project's library files as they are after the import: its own,
/// those of the plan replacing them by kind and name, added.
pub fn libraries_after(
    existing_libs: &[(String, String, String)],
    plan: &ImportPlan,
) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = existing_libs
        .iter()
        .filter(|(k, n, _)| !plan.libraries.iter().any(|(pk, pn, _)| pk == k && pn == n))
        .cloned()
        .collect();
    out.extend(plan.libraries.iter().cloned());
    out
}

/// The most sections or jumpers named in a note; the others counted.
const NAMED: usize = 20;

/// The sections and jumpers of `line` on wire type `id`, as a note goes on
/// with them (empty: none).
fn on_wire(line: &Line, id: &str) -> String {
    let named = |ids: Vec<&str>| {
        let mut t = ids[..ids.len().min(NAMED)].join(", ");
        if ids.len() > NAMED {
            t.push_str(&format!(" and {} more", ids.len() - NAMED));
        }
        t
    };
    let sections: Vec<&str> = (line.sections.iter().filter(|s| s.cable == id))
        .map(|s| s.id.as_str())
        .collect();
    let jumpers: Vec<&str> = (line.jumpers.iter().filter(|j| j.cable == id))
        .map(|j| j.id.as_str())
        .collect();
    let mut out = String::new();
    if !sections.is_empty() {
        out.push_str("; the sections on it find no wire: ");
        out.push_str(&named(sections));
    }
    if !jumpers.is_empty() {
        out.push_str("; the jumpers on it find no wire: ");
        out.push_str(&named(jumpers));
    }
    out
}

/// Notes when the wire library or the structure types would not load
/// after the import (an id twice), a structure's type is in no type file
/// ([`ImportPlan::missing_types`]), or the merged line does not resolve;
/// and for each wire type the wire library then leaves out that it did
/// not before, or that the import's line is on (`on`): the reason, and
/// the sections and jumpers of the merged line on it. The wire type stays
/// in its file, to be mended there.
fn check_libraries(
    existing_libs: &[(String, String, String)],
    on: &BTreeSet<String>,
    out: &mut ImportPlan,
) {
    let after = libraries_after(existing_libs, out);
    let wires_of = |libs: &[(String, String, String)]| {
        let mut wires = ohl_cables::Library::default();
        for (_, name, text) in libs.iter().filter(|(k, ..)| k == "cables") {
            if let Err(e) = wires.add_toml(std::path::Path::new(name), text) {
                return (wires, Some(e));
            }
        }
        (wires, None)
    };
    let (wires, refused) = wires_of(&after);
    if let Some(e) = refused {
        out.notes.push(format!(
            "the wire library does not load after the import: {e}"
        ));
    }
    let before: BTreeSet<(Option<String>, String)> = (wires_of(existing_libs).0.skipped().iter())
        .map(|s| (s.id.clone(), s.reason.clone()))
        .collect();
    for s in wires.skipped() {
        let id = s.id.as_deref();
        if before.contains(&(s.id.clone(), s.reason.clone()))
            && id.is_none_or(|id| !on.contains(id))
        {
            continue;
        }
        // One whose id is given twice: the first is kept, and found.
        let without = match id {
            Some(id) if wires.get(id).is_none() => on_wire(&out.line, id),
            _ => String::new(),
        };
        out.notes.push(format!("{s}{without}"));
    }
    // Every structure's type in a type file of the project after the
    // import (decided 2026-10-27), each type id in one file.
    let mut files: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, name, text) in after
        .iter()
        .filter(|(k, n, _)| k == "structures" && n.ends_with(".ohls"))
    {
        let id = toml::from_str::<toml::Table>(text)
            .ok()
            .and_then(|t| t.get("id").and_then(|v| v.as_str()).map(str::to_owned));
        if let Some(id) = id {
            files.entry(id).or_default().push(name.clone());
        }
    }
    for (id, names) in files.iter().filter(|(_, n)| n.len() > 1) {
        out.notes.push(format!(
            "structure type {id} in {} files after the import: {}",
            names.len(),
            names.join(", ")
        ));
    }
    out.missing_types = out
        .line
        .structures
        .iter()
        .filter_map(|s| {
            let t = s.structure_type.as_ref()?;
            (!files.contains_key(t)).then(|| (s.id.clone(), t.clone()))
        })
        .collect();
    if !out.missing_types.is_empty() {
        out.notes.push(format!(
            "structure types not in the project after the import: {}",
            out.missing_types
                .iter()
                .map(|(s, t)| format!("{s} ({t})"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let (types, insulators, _) = towers::libraries(&after);
    if ohl_session::libraries::needed(&out.line)
        && let Err(e) = out.line.resolve(&types, &insulators)
    {
        out.notes.push(format!(
            "the merged line does not resolve with the libraries after the import: {e}"
        ));
    }
}

/// The import's structure type files compared with the project's by type
/// id: one used only at towers in both left out (the project's types are
/// kept there); one the project has (by name or id) with another text
/// settled as a duplicate (`library:structures/<name>`) — kept both, the
/// import's under a new type id — and given a new id without asking when
/// a structure of the import kept apart uses it. Returns the type ids
/// given (imported → new); the files done are added to `handled`.
fn structure_types(
    existing_libs: &[(String, String, String)],
    imported: &ImportedProject,
    shared: &[towers::SharedTower],
    far: &BTreeMap<String, String>,
    choose: &dyn Fn(&str) -> Resolution,
    out: &mut ImportPlan,
    handled: &mut BTreeSet<(String, String)>,
) -> BTreeMap<String, String> {
    let (_, _, ours) = towers::libraries(existing_libs);
    let (_, _, theirs) = towers::libraries(&imported.libraries);
    let mut ids: BTreeSet<String> = ours.keys().chain(theirs.keys()).cloned().collect();
    let mut names: BTreeSet<String> = existing_libs
        .iter()
        .chain(&imported.libraries)
        .filter(|(k, ..)| k == "structures")
        .map(|(_, n, _)| n.clone())
        .collect();
    let in_both: BTreeSet<&str> = shared.iter().map(|t| t.imported.as_str()).collect();
    let mut given = BTreeMap::new();
    for (tid, (name, text)) in &theirs {
        handled.insert(("structures".into(), name.clone()));
        let users: Vec<&str> = imported
            .line
            .structures
            .iter()
            .filter(|s| s.structure_type.as_deref() == Some(tid.as_str()))
            .map(|s| s.id.as_str())
            .collect();
        if !users.is_empty() && users.iter().all(|u| in_both.contains(u)) {
            out.notes.push(format!(
                "structure type {tid} ({name}): only at structures in both, where the project's \
                 types are kept; not added"
            ));
            continue;
        }
        let by_name = existing_libs
            .iter()
            .find(|(k, n, _)| k == "structures" && n == name)
            .map(|(_, n, t)| (n.clone(), t.clone()));
        let by_id = ours.get(tid).cloned();
        let other = by_name
            .iter()
            .chain(by_id.iter())
            .find(|(_, t)| t != text)
            .cloned();
        let Some((their_file, _)) = other else {
            if by_name.is_some() || by_id.is_some() {
                *out.identical.entry("library file").or_default() += 1;
            } else {
                *out.added.entry("library file").or_default() += 1;
                out.libraries
                    .push(("structures".into(), name.clone(), text.clone()));
            }
            continue;
        };
        // Not asked: a structure kept apart uses it, or the project has no
        // type of its id (its file of that name holds another): keeping
        // the project's, or writing over that file, would leave a type
        // missing.
        let apart = users.iter().any(|u| far.values().any(|f| f == u));
        let forced = apart || by_id.is_none();
        let key = format!("library:structures/{name}");
        let resolution = if forced {
            Resolution::KeepBoth
        } else {
            let r = choose(&key);
            out.duplicates.push(Duplicate {
                key,
                kind: "library file",
                existing: format!("structures/{their_file}"),
                imported: format!("structures/{name}"),
                twice: Twice::SameId,
                differences: vec!["text".into()],
                resolution: r,
            });
            r
        };
        match resolution {
            Resolution::KeepExisting => {}
            // In the project's file of that type (its id once).
            Resolution::TakeImported => {
                let file = by_id.map_or(name.clone(), |(n, _)| n);
                out.libraries
                    .push(("structures".into(), file, text.clone()));
            }
            Resolution::KeepBoth => {
                // A new id when the project has the type's id; the file
                // under a name of its own.
                let new = if by_id.is_some() {
                    free_apart(tid, &ids, &BTreeSet::new())
                } else {
                    tid.clone()
                };
                let t = if new == *tid {
                    text.clone()
                } else {
                    let Some(t) = entries::with_id(text, &new) else {
                        out.notes.push(format!(
                            "structure type {tid} ({name}): its id could not be changed; not \
                             added"
                        ));
                        continue;
                    };
                    t
                };
                ids.insert(new.clone());
                let wanted = format!("{new}.ohls");
                let file = if names.contains(&wanted) {
                    free_file_name(&wanted, &names)
                } else {
                    wanted
                };
                names.insert(file.clone());
                if new != *tid {
                    out.renamed
                        .push(("structure type", tid.clone(), new.clone()));
                    given.insert(tid.clone(), new.clone());
                }
                if name != &file {
                    out.renamed
                        .push(("library file", name.clone(), file.clone()));
                }
                if forced {
                    out.notes.push(format!(
                        "structure type {tid} ({name}): the project's file or type of that name \
                         is another; the import's added as {new} ({file})"
                    ));
                }
                *out.added.entry("library file").or_default() += 1;
                out.libraries.push(("structures".into(), file, t));
            }
        }
    }
    given
}

/// Why the wire library leaves out the one cable `text` of file `name`
/// (none: it loads).
fn left_out(name: &str, text: &str) -> Option<ohl_cables::Skipped> {
    let mut l = ohl_cables::Library::default();
    l.add_toml(std::path::Path::new(name), text).ok()?;
    l.skipped().first().cloned()
}

/// The import's wire files compared with the project's cable by cable
/// (decided 2026-10-27: one of each cable in the project): a cable the
/// project has with the same data left out; a new one added into the
/// project's wire file (the first by name when it has several, said in a
/// note); one of the project's ids with other data a duplicate
/// (`cable:<id>`): the project's kept (the imported sections use it), or
/// the imported one under a new id, added likewise. A project without a
/// wire file gets the imported files as they are. Returns the cable ids
/// given (imported → new); the files done are added to `handled` (a file
/// that does not read is left to the file rules).
fn cables(
    existing_libs: &[(String, String, String)],
    imported: &ImportedProject,
    choose: &dyn Fn(&str) -> Resolution,
    out: &mut ImportPlan,
    handled: &mut BTreeSet<(String, String)>,
) -> BTreeMap<String, String> {
    let files = |libs: &[(String, String, String)]| -> Vec<(String, String)> {
        let mut f: Vec<(String, String)> = libs
            .iter()
            .filter(|(k, ..)| k == "cables")
            .map(|(_, n, t)| (n.clone(), t.clone()))
            .collect();
        f.sort();
        f
    };
    let (our_files, their_files) = (files(existing_libs), files(&imported.libraries));
    let ours = entries::cables_of(&our_files);
    let theirs = entries::cables_of(&their_files);
    let mut ids: BTreeSet<String> = ours.keys().chain(theirs.keys()).cloned().collect();
    let readable: Vec<(&String, String, Vec<entries::Block>)> = their_files
        .iter()
        .filter_map(|(n, t)| entries::cable_blocks(t).map(|(h, b)| (n, h, b)))
        .collect();
    let mut given = BTreeMap::new();
    // The cables added so far (one of each), and the text added to the
    // project's wire file.
    let mut added: BTreeMap<String, toml::Table> = BTreeMap::new();
    let mut into_ours = String::new();
    // The project's wire files changed (a cable taken from the import).
    let mut edited: BTreeMap<String, String> = BTreeMap::new();
    for (name, head, blocks) in readable {
        handled.insert(("cables".into(), name.clone()));
        let mut body = String::new();
        for b in blocks {
            if let Some(a) = added.get(&b.id) {
                if *a != b.data {
                    out.notes.push(format!(
                        "cable {} ({name}): another of that id came in from another wire file \
                         of the import; left out",
                        b.id
                    ));
                }
                continue;
            }
            let text = match ours.get(&b.id) {
                Some((_, e)) if e.data == b.data => {
                    *out.identical.entry("cable").or_default() += 1;
                    continue;
                }
                Some((file, e)) => {
                    let key = format!("cable:{}", b.id);
                    let mut resolution = choose(&key);
                    // One that does not load never replaces one that does.
                    if resolution == Resolution::TakeImported
                        && let Some(why) = left_out(name, &b.text)
                        && left_out(file, &e.text).is_none()
                    {
                        out.notes
                            .push(format!("{why}; the project's of that id ({file}) kept"));
                        resolution = Resolution::KeepExisting;
                    }
                    out.duplicates.push(Duplicate {
                        key,
                        kind: "cable",
                        existing: format!("{} ({file})", b.id),
                        imported: format!("{} ({name})", b.id),
                        twice: Twice::SameId,
                        differences: entries::differences(&e.data, &b.data),
                        resolution,
                    });
                    if resolution == Resolution::KeepExisting {
                        continue;
                    }
                    if resolution == Resolution::TakeImported {
                        // In the project's file, in the place of its own.
                        let Some(t) = edited.get(file).cloned().or_else(|| {
                            our_files.iter().find(|f| f.0 == *file).map(|f| f.1.clone())
                        }) else {
                            continue;
                        };
                        let mut new = b.text.clone();
                        while e.text.ends_with("\n\n") && !new.ends_with("\n\n") {
                            new.push('\n');
                        }
                        edited.insert(file.clone(), t.replacen(&e.text, &new, 1));
                        added.insert(b.id.clone(), b.data.clone());
                        continue;
                    }
                    let new = free_apart(&b.id, &ids, &BTreeSet::new());
                    let Some(t) = entries::with_id(&b.text, &new) else {
                        out.notes
                            .push(format!("cable {}: its id could not be changed", b.id));
                        continue;
                    };
                    ids.insert(new.clone());
                    out.renamed.push(("cable", b.id.clone(), new.clone()));
                    given.insert(b.id.clone(), new);
                    t
                }
                None => b.text,
            };
            // A wire file the library would refuse whole (a newer version):
            // its cables left out, the project's library keeps loading. A
            // cable that alone does not read stays in the file, left out
            // when the library loads, and is said ([`check_libraries`]).
            if let Err(e) = ohl_cables::Library::default()
                .add_toml(std::path::Path::new(name), &format!("{head}{text}"))
            {
                out.notes.push(format!(
                    "wire type {} left out: {e}{}",
                    b.id,
                    on_wire(&imported.line, &b.id)
                ));
                continue;
            }
            added.insert(b.id.clone(), b.data.clone());
            if !ours.contains_key(&b.id) {
                *out.added.entry("cable").or_default() += 1;
            }
            let to = if our_files.is_empty() {
                &mut body
            } else {
                &mut into_ours
            };
            if !to.is_empty() && !to.ends_with("\n\n") {
                to.push('\n');
            }
            to.push_str(&text);
        }
        // No wire file in the project: the imported one as it is.
        if !body.is_empty() {
            *out.added.entry("library file").or_default() += 1;
            out.libraries
                .push(("cables".into(), name.clone(), format!("{head}{body}")));
        }
    }
    if let Some((name, text)) = our_files.first()
        && !into_ours.is_empty()
    {
        if our_files.len() > 1 {
            out.notes.push(format!(
                "the project has {} wire files: the new cables added to the first, {name}",
                our_files.len()
            ));
        }
        let mut t = edited.remove(name).unwrap_or_else(|| text.clone());
        if !t.ends_with('\n') {
            t.push('\n');
        }
        if !t.ends_with("\n\n") {
            t.push('\n');
        }
        t.push_str(&into_ours);
        out.libraries.push(("cables".into(), name.clone(), t));
    }
    for (name, text) in edited {
        out.libraries.push(("cables".into(), name, text));
    }
    given
}

/// Every `"cable": <id>` in `v` given as `given` says.
fn rename_cables(v: &mut Value, given: &BTreeMap<String, String>) {
    if given.is_empty() {
        return;
    }
    match v {
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                match x {
                    Value::String(s) if k == "cable" => {
                        if let Some(n) = given.get(s.as_str()) {
                            *s = n.clone();
                        }
                    }
                    _ => rename_cables(x, given),
                }
            }
        }
        Value::Array(a) => {
            for x in a {
                rename_cables(x, given);
            }
        }
        _ => {}
    }
}

/// The objects of `line` of kind `word` (by id, as JSON).
fn objects(line: &Line, word: &str) -> Vec<(String, Value)> {
    match word {
        "system" => line
            .systems
            .iter()
            .map(|x| (x.id.clone(), json(x)))
            .collect(),
        "alignment" => line
            .alignments
            .iter()
            .map(|x| (x.id.clone(), json(x)))
            .collect(),
        "section" => line
            .sections
            .iter()
            .map(|x| (x.id.clone(), json(x)))
            .collect(),
        "jumper" => line
            .jumpers
            .iter()
            .map(|x| (x.id.clone(), json(x)))
            .collect(),
        "spacer" => line
            .spacers
            .iter()
            .map(|x| (x.id.clone(), json(x)))
            .collect(),
        "circuit" => line
            .circuits
            .iter()
            .map(|x| (x.id.clone(), json(x)))
            .collect(),
        _ => Vec::new(),
    }
}

fn ids_of(line: &Line, word: &str) -> BTreeSet<String> {
    objects(line, word).into_iter().map(|o| o.0).collect()
}

fn json<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

/// The top-level fields that differ, in words (`id` left out).
fn differences(a: &Value, b: &Value) -> Vec<String> {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
        return vec!["value".into()];
    };
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    keys.into_iter()
        .filter(|k| *k != "id" && a.get(*k) != b.get(*k))
        .map(|k| k.replace('_', " "))
        .collect()
}

/// `id (2)`, `id (3)`… the first in neither set.
fn free_id(id: &str, a: &BTreeSet<String>, b: &BTreeSet<String>) -> String {
    (2..)
        .map(|k| format!("{id} ({k})"))
        .find(|c| !a.contains(c) && !b.contains(c))
        .expect("an id is free")
}

/// `id-2`, `id-3`… the first in neither set (an object of the same id
/// elsewhere, kept apart).
fn free_apart(id: &str, a: &BTreeSet<String>, b: &BTreeSet<String>) -> String {
    (2..)
        .map(|k| format!("{id}-{k}"))
        .find(|c| !a.contains(c) && !b.contains(c))
        .expect("an id is free")
}

/// `name (2).ext`… not in `names`.
fn free_file_name(name: &str, names: &BTreeSet<String>) -> String {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (name, String::new()),
    };
    (2..)
        .map(|k| format!("{stem} ({k}){ext}"))
        .find(|c| !names.contains(c))
        .expect("a name is free")
}

/// `line`, a line read over the project's `base` (a format's importer
/// given the project's line), put in the project's order: each list's
/// objects that `base` has (by id; a circuit start by its structure and
/// set, a structure group by its name) in `base`'s order, the others
/// after them — at the end of their list — in the order read (decided
/// 2026-12-13: an import keeps the project's order of the objects it
/// keeps, new ones at the end). Nothing else changes; the order is the
/// lists' only (a solve does not depend on it).
pub fn keep_order(base: &Line, line: &mut Line) {
    fn order_as<T, K: Ord>(list: &mut [T], base: &[T], key: impl Fn(&T) -> K) {
        let at: BTreeMap<K, usize> = base.iter().enumerate().map(|(i, x)| (key(x), i)).collect();
        // Stable: the new ones keep the order read.
        list.sort_by_cached_key(|x| at.get(&key(x)).copied().unwrap_or(usize::MAX));
    }
    order_as(&mut line.routes, &base.routes, |x| x.id.clone());
    order_as(&mut line.alignments, &base.alignments, |x| x.id.clone());
    order_as(&mut line.alignment_points, &base.alignment_points, |x| {
        x.id.clone()
    });
    order_as(&mut line.structures, &base.structures, |x| x.id.clone());
    order_as(&mut line.sections, &base.sections, |x| x.id.clone());
    order_as(&mut line.jumpers, &base.jumpers, |x| x.id.clone());
    order_as(&mut line.spacers, &base.spacers, |x| x.id.clone());
    order_as(&mut line.systems, &base.systems, |x| x.id.clone());
    order_as(&mut line.circuits, &base.circuits, |x| x.id.clone());
    order_as(&mut line.circuit_starts, &base.circuit_starts, |x| {
        (x.structure.clone(), x.set)
    });
    order_as(&mut line.structure_groups, &base.structure_groups, |x| {
        x.name.clone()
    });
}

/// `ours` with each of `theirs` that `take` takes added, or replacing the
/// one of the same id (in its place).
fn merge_into<T>(
    ours: &mut Vec<T>,
    theirs: Vec<T>,
    id: impl Fn(&T) -> &String,
    take: impl Fn(&T) -> bool,
) {
    for t in theirs {
        if !take(&t) {
            continue;
        }
        match ours.iter().position(|o| id(o) == id(&t)) {
            Some(k) => ours[k] = t,
            None => ours.push(t),
        }
    }
}

/// The library kind of the loads typed or made for a structure.
const LOADS: &str = "loads";

/// The import's files of loads as they come into the project: each under
/// the id its structure has there. Those of a structure of which the
/// project's is kept stay out: they were typed for the imported one.
fn loads_of_import(
    scratch: &Scratch,
    existing_libs: &[(String, String, String)],
    settled: &BTreeMap<(&'static str, String), Resolution>,
    out: &mut ImportPlan,
) -> Result<Vec<(String, String, String)>, String> {
    let files = (scratch.session.library_files(LOADS)).map_err(|e| e.to_string())?;
    let mut taken = Vec::new();
    for (name, text) in files {
        let same = |(k, n, t): &(String, String, String)| (k == LOADS) && *n == name && *t == text;
        if existing_libs.iter().any(same) {
            taken.push((LOADS.to_owned(), name, text));
            continue;
        }
        let kept = ohl_session::placed_files::owner(&name, &text).filter(|of| {
            let theirs = (out.shared.iter())
                .any(|t| t.existing == *of && t.resolution == Resolution::TakeImported);
            !theirs && settled.get(&("structure", of.clone())) == Some(&Resolution::KeepExisting)
        });
        match kept {
            Some(of) => out.notes.push(format!(
                "the import's loads in {name} are left out: they are of its structure {of}, and \
                 the project's is kept"
            )),
            None => taken.push((LOADS.to_owned(), name, text)),
        }
    }
    Ok(taken)
}

/// The imported line in a session of its own (a file in the temporary
/// folder, removed when done), to rename with the project's commands.
struct Scratch {
    session: Session,
    /// The folder of its own the file is in, which nobody else may enter.
    /// Dropped after the session is closed: removed with the file and its
    /// journal files (2026-12-15: removed while the session was still
    /// open, the `-wal` and `-shm` files stayed behind, two per import).
    _folder: tempfile::TempDir,
}

impl Scratch {
    fn new(line: &Line) -> Result<Self, String> {
        let folder = crate::own_folder("ohl-import-")?;
        let path = folder
            .path()
            .join("line")
            .with_extension(ohl_core::files::PROJECT_EXTENSION);
        let mut session = Session::open(&path).map_err(|e| e.to_string())?;
        session.import(line, USER).map_err(|e| e.to_string())?;
        Ok(Self {
            session,
            _folder: folder,
        })
    }

    /// The import's files of loads typed or made for one structure, to go
    /// where their structure goes ([`ohl_session::placed_files`]).
    fn take_loads(&mut self, libraries: &[(String, String, String)]) -> Result<(), String> {
        let files: Vec<(String, String, Option<String>)> = libraries
            .iter()
            .filter(|(k, ..)| k == LOADS)
            .map(|(k, name, text)| {
                let ids = self.line().structures.iter().map(|s| s.id.as_str());
                let (name, text) = ohl_session::placed_files::said_whose(name, text, ids)
                    .unwrap_or_else(|| (name.clone(), text.clone()));
                (k.clone(), name, Some(text))
            })
            .collect();
        (self.session.keep_library_files(USER, &files)).map_err(|e| e.to_string())
    }

    fn line(&self) -> &Line {
        self.session.line()
    }

    fn ids(&self, kind: Kind) -> BTreeSet<String> {
        let l = self.line();
        match kind {
            Kind::Route => l.routes.iter().map(|x| x.id.clone()).collect(),
            Kind::AlignmentPoint => l.alignment_points.iter().map(|x| x.id.clone()).collect(),
            Kind::Structure => l.structures.iter().map(|x| x.id.clone()).collect(),
            _ => BTreeSet::new(),
        }
    }

    fn rename(
        &mut self,
        kind: Kind,
        word: &'static str,
        from: &str,
        to: &str,
        out: &mut ImportPlan,
    ) -> Result<(), String> {
        self.session
            .apply(
                USER,
                Command::Rename {
                    kind,
                    id: from.to_owned(),
                    new_id: to.to_owned(),
                },
            )
            .map_err(|e| format!("{word} {from} → {to}: {e}"))?;
        out.renamed.push((word, from.to_owned(), to.to_owned()));
        Ok(())
    }

    /// Renames without recording it (an object of the import moved aside
    /// for a moment, renamed again when its turn comes).
    fn session_rename(&mut self, kind: Kind, from: &str, to: &str) -> Result<(), String> {
        self.session
            .apply(
                USER,
                Command::Rename {
                    kind,
                    id: from.to_owned(),
                    new_id: to.to_owned(),
                },
            )
            .map(drop)
            .map_err(|e| format!("{from} → {to}: {e}"))
    }

    fn rename_system(&mut self, from: &str, to: &str, out: &mut ImportPlan) -> Result<(), String> {
        self.session
            .apply(
                USER,
                Command::RenameSystem {
                    id: from.to_owned(),
                    new_id: to.to_owned(),
                },
            )
            .map_err(|e| format!("system {from} → {to}: {e}"))?;
        out.renamed.push(("system", from.to_owned(), to.to_owned()));
        Ok(())
    }

    /// The line replaced by `line` (the same objects, other values).
    fn replace(&mut self, line: Line) -> Result<(), String> {
        self.session
            .apply(
                USER,
                Command::ReplaceLine {
                    line: Box::new(line),
                },
            )
            .map_err(|e| format!("the import's line: {e}"))?;
        Ok(())
    }

    /// A circuit's id changed (nothing else refers to a circuit by id).
    fn rename_circuit(&mut self, from: &str, to: &str, out: &mut ImportPlan) -> Result<(), String> {
        let mut line = self.line().clone();
        if let Some(c) = line.circuits.iter_mut().find(|c| c.id == from) {
            c.id = to.to_owned();
        }
        self.session
            .apply(
                USER,
                Command::ReplaceLine {
                    line: Box::new(line),
                },
            )
            .map_err(|e| format!("circuit {from} → {to}: {e}"))?;
        out.renamed
            .push(("circuit", from.to_owned(), to.to_owned()));
        Ok(())
    }
}

#[cfg(test)]
#[path = "import_into_tests.rs"]
mod tests;
