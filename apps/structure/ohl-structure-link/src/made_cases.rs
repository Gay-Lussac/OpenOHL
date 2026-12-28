// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The load cases a design-code plugin makes for one placed structure**
//! (2026-12-22; built, in active development, not approved yet): what the
//! plugin is sent ([`sent`]: the line-values file's wire ends, the body, the
//! height), its answer as load cases of the structure ([`recipe`]), and the
//! file they are kept in ([`MadeCases`], `<structure
//! file>.<placed>.made-cases.toml`), marked with the plugin, its version and
//! its content's hash, what the user entered and a fingerprint of what was
//! sent: a line changed since, or another build of the plugin, is seen
//! ([`MadeCases::stand`], the one rule for every program that reads them).
//!
//! They are never part of the structure type, which other places share, nor
//! of the load cases written by hand. Every load of a case takes the one
//! factor of the case ([`MadeCase::factor`]), so that the loads without it
//! can be had ([`MadeCase::without_factor`]): foundations need those.

use std::path::{Path, PathBuf};

use ohl_plugins::structure_load_cases as plugin;
use ohl_structure_loads::{
    BodyWindLoad, Direction, LineForces, LoadCaseRecipe, Override, OwnLoads, Pick, PlacedValues,
    PointLoad, PressureAbove, SpanSide, Unstrung, WindFrom, WireAttachment, WirePull,
    made_cases_path, older_made_cases_path,
};
use ohl_structures::StructureType;
use serde::{Deserialize, Serialize};

use crate::placed_run::MADE_WINDOW;
use crate::state::NOT_SAFE_NOTE;
use crate::{SectionLibrary, StructureRun};

/// `format` of the file.
pub const MADE_CASES_FILE_FORMAT: &str = "ohl-made-load-cases";

/// Its version. 2 (2026-12-23): what the user confirmed
/// ([`MadeCases::confirmed`]) and why it no longer held when they were made
/// again ([`MadeCases::lapsed`]). 1 is read: nothing said of it. 3
/// (2026-12-28): whether the strings of the wires not strung yet hang in a
/// building stage ([`MadeStage::strings`], [`MadeCase::unstrung`]). An older
/// file is read as nobody knowing it, and its cases of building stages are to
/// be made again ([`Stand::Before`]).
pub const MADE_CASES_FILE_VERSION: u32 = 3;

/// What the user entered ([`plugin::Entries`], as the file keeps it).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeEntries {
    /// The type of the structure, as the plugin names it.
    pub kind: String,
    /// The wire sets of the earth wires at its top.
    #[serde(default)]
    pub top_earth_sets: Vec<u32>,
    /// The groups of cases switched off.
    #[serde(default)]
    pub groups_off: Vec<String>,
    /// The options taken.
    #[serde(default)]
    pub options: Vec<String>,
    /// The building stages before the last one.
    #[serde(rename = "stage", default, skip_serializing_if = "Vec::is_empty")]
    pub stages: Vec<MadeStage>,
}

/// A building stage: the wire sets strung in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeStage {
    /// Its name.
    pub name: String,
    /// The wire sets strung.
    pub sets: Vec<u32>,
    /// Whether the strings of the others hang there already.
    #[serde(default)]
    pub strings: StringsHung,
}

/// Whether the strings, counterweights and posts of the wires not strung yet
/// hang on the structure in a building stage. Their weight can balance a part
/// of the load, so neither answer is safe by itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StringsHung {
    /// Nobody said: every case of the stage is made both ways.
    #[default]
    NotKnown,
    /// They hang.
    Hung,
    /// They do not.
    NotHung,
}

impl StringsHung {
    /// In words.
    pub fn words(self) -> &'static str {
        match self {
            Self::NotKnown => "not known: both ways",
            Self::Hung => "hung",
            Self::NotHung => "not hung",
        }
    }

    /// The ways a case is made (hung or not).
    fn ways(self) -> &'static [bool] {
        match self {
            Self::NotKnown => &[true, false],
            Self::Hung => &[true],
            Self::NotHung => &[false],
        }
    }
}

/// What the name of a case of a building stage ends with, by whether the
/// strings of the wires not strung yet hang there.
fn way_words(hung: bool) -> &'static str {
    if hung {
        ", strings hung"
    } else {
        ", strings not hung"
    }
}

impl MadeEntries {
    /// As the plugin gets them.
    pub fn for_plugin(&self) -> plugin::Entries {
        plugin::Entries {
            kind: self.kind.clone(),
            top_earth_sets: self.top_earth_sets.clone(),
            stages: self
                .stages
                .iter()
                .map(|s| plugin::Stage {
                    name: s.name.clone(),
                    sets: s.sets.clone(),
                })
                .collect(),
            groups_off: self.groups_off.clone(),
            options: self.options.clone(),
        }
    }
}

/// The plugin the cases are from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeBy {
    /// Its name.
    pub plugin: String,
    /// Its version.
    pub version: String,
    /// The hash of its folder's content ([`ohl_plugins::content_hash`]):
    /// another build of the same version is another one.
    pub hash: String,
    /// The design code, as the plugin names it.
    pub code: String,
}

impl MadeBy {
    /// "lattice-code 0.3.1".
    pub fn words(&self) -> String {
        format!("{} {}", self.plugin, self.version)
    }

    /// That `here`, the plugin found now, is another one than this or
    /// another build of it, in words (none: the same).
    pub fn other_than(&self, here: &MadeBy) -> Option<String> {
        let of = |m: &MadeBy| (m.plugin.clone(), m.version.clone(), m.hash.clone());
        (of(self) != of(here)).then(|| {
            format!(
                "made by {}, now {}{}",
                self.words(),
                here.words(),
                if self.words() == here.words() {
                    ", another build of it"
                } else {
                    ""
                }
            )
        })
    }

    /// The plugin `name` among `plugins` (name, folder), as it is there now
    /// (its code is not asked: [`MadeBy::code`] is empty). Err: why it
    /// cannot be told.
    ///
    /// Expected cost: every file of its folder hashed, some ms per MB.
    pub fn found(name: &str, plugins: &[(String, PathBuf)]) -> Result<Self, String> {
        let (_, dir) = (plugins.iter().find(|p| p.0 == name))
            .ok_or_else(|| format!("the plugin {name} is not in use here"))?;
        marks(dir, "").map_err(|e| format!("the plugin {name}: {e}"))
    }

    /// The same looked for as a program without a list of plugins does: in
    /// `Plugins` in each of `folders`, then among those of the user.
    pub fn found_beside(name: &str, folders: &[&Path]) -> Result<Self, String> {
        let user = ohl_plugins::shared_storage_dir().map(|s| ohl_plugins::user_dir(&s));
        let roots = (folders.iter())
            .map(|f| f.join(crate::plugin_check::BESIDE))
            .chain(user);
        let plugins: Vec<_> = roots
            .flat_map(|r| ohl_plugins::discover(&r))
            .map(|f| (f.name(), f.dir))
            .collect();
        Self::found(name, &plugins)
    }
}

/// How made cases stand to what their plugin would make now
/// ([`MadeCases::stand`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stand {
    /// They are those it would make.
    Current,
    /// They were made from another state of what the plugin reads.
    OtherState,
    /// They are of building stages, made before those were made both with the
    /// strings of the wires not strung yet and without them.
    Before,
    /// They were made by another build of the plugin than the one here: in
    /// words. A newer one can ask for more.
    OtherBuild(String),
    /// Nobody can tell: the plugin is not here (why).
    NotKnown(String),
}

impl Stand {
    /// Why they are not, or may not be, those of now (none: they are).
    pub fn why(&self) -> Option<String> {
        Some(match self {
            Stand::Current => return None,
            Stand::OtherState => "they were made from another state of the line, the structure or \
                                  the plugin's parameters"
                .into(),
            Stand::Before => "they were made before 2026-12-28, when nothing said whether the \
                              strings of the wires not strung yet hang in a building stage"
                .into(),
            Stand::OtherBuild(what) => format!("{what}: it can make other ones"),
            Stand::NotKnown(why) => {
                format!("whether the plugin still makes the same ones cannot be known: {why}")
            }
        })
    }
}

/// The wires a structure's load cases rest on, counted: with other ones a
/// confirmation of its kind is no longer of this structure.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireCounts {
    /// Structures the wires go to.
    pub sides: usize,
    /// Systems.
    pub systems: usize,
    /// Conductors leaving, counted per side.
    pub conductors: usize,
    /// Their subconductors.
    pub subconductors: u32,
    /// Earth wires leaving at the top, as the plugin proposes it.
    pub top_earth_wires: usize,
    /// Those leaving lower down.
    pub other_earth_wires: usize,
}

impl WireCounts {
    /// Of `s`, the earth wires of the sets `top` at its top.
    pub fn of(s: &plugin::PlacedStructure, top: &[u32]) -> Self {
        let distinct = |mut names: Vec<&str>| {
            names.sort_unstable();
            names.dedup();
            names.len()
        };
        let conductors = || s.ends.iter().filter(|e| !e.earth);
        let earth = |at_top: bool| {
            (s.ends.iter())
                .filter(|e| e.earth && top.contains(&e.set) == at_top)
                .count()
        };
        Self {
            sides: distinct(s.ends.iter().map(|e| e.to.as_str()).collect()),
            systems: distinct(conductors().filter_map(|e| e.system.as_deref()).collect()),
            conductors: conductors().count(),
            subconductors: conductors().map(|e| e.subconductors).sum(),
            top_earth_wires: earth(true),
            other_earth_wires: earth(false),
        }
    }

    /// What of it is another one in `now`, in words.
    fn changed(&self, now: &Self) -> Vec<String> {
        [
            ("structures the wires go to", self.sides, now.sides),
            ("systems", self.systems, now.systems),
            ("conductors", self.conductors, now.conductors),
            (
                "subconductors",
                self.subconductors as usize,
                now.subconductors as usize,
            ),
            (
                "earth wires at the top",
                self.top_earth_wires,
                now.top_earth_wires,
            ),
            (
                "earth wires lower down",
                self.other_earth_wires,
                now.other_earth_wires,
            ),
        ]
        .into_iter()
        .filter(|(_, was, is)| was != is)
        .map(|(what, was, is)| format!("{what}: {was}, now {is}"))
        .collect()
    }
}

/// What the user confirmed the kind ([`MadeEntries::kind`]) against: it
/// holds while the plugin proposes the same over the same wires. Not who
/// confirmed it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    /// The kind the plugin proposed (empty: none), which the user may have
    /// changed on purpose.
    pub proposed: String,
    /// The wires it was proposed for.
    pub wires: WireCounts,
}

impl Confirmation {
    /// Given now: the plugin's `proposal` for `s`.
    pub fn of(proposal: &Result<plugin::Proposal, String>, s: &plugin::PlacedStructure) -> Self {
        let (proposed, top) = proposal.as_ref().map_or(("", &[][..]), |p| {
            (p.kind.as_str(), p.top_earth_sets.as_slice())
        });
        Self {
            proposed: proposed.to_owned(),
            wires: WireCounts::of(s, top),
        }
    }

    /// Why it no longer holds when the plugin proposes `now` (none: it
    /// does); `name`: a kind in the plugin's words.
    pub fn lapsed(&self, now: &Self, name: impl Fn(&str) -> String) -> Option<String> {
        let mut out = Vec::new();
        if self.proposed != now.proposed {
            out.push(format!(
                "confirmed when the plugin proposed {}, it proposes {} now",
                name(&self.proposed),
                name(&now.proposed)
            ));
        }
        out.extend(self.wires.changed(&now.wires));
        (!out.is_empty()).then(|| out.join("; "))
    }
}

/// One load case made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeCase {
    /// Its number in the code.
    pub clause: String,
    /// The groups it belongs to (none: the code's own).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
    /// Its building stage (none: every wire strung).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// The case it repeats with the pulls in another direction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin_of: Option<String>,
    /// The one factor on every load, in the load case below.
    pub factor: f64,
    /// Where it is from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub factor_from: String,
    /// What is left out of it, in words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The wires not strung yet in it and whether their strings hang there
    /// (version 3; none: every wire is in it). The load case has it too
    /// ([`LoadCaseRecipe::unstrung`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unstrung: Option<Unstrung>,
    /// The load case.
    #[serde(rename = "load_case")]
    pub recipe: LoadCaseRecipe,
}

impl MadeCase {
    /// Its name without which way it is made with the strings of the wires not
    /// strung yet (none: it is made one way, and its name says nothing).
    pub fn plain_name(&self) -> Option<&str> {
        let u = self.unstrung.as_ref().filter(|u| !u.sets.is_empty())?;
        self.recipe.name.strip_suffix(way_words(u.hung))
    }

    /// The load case with every load as it is before [`MadeCase::factor`].
    pub fn without_factor(&self) -> LoadCaseRecipe {
        let mut r = self.recipe.clone();
        let f = self.factor;
        for l in &mut r.line {
            l.vertical /= f;
            l.transverse /= f;
            l.longitudinal /= f;
        }
        if let Some(own) = &mut r.structure {
            own.self_weight = own.self_weight.map(|w| w / f);
            for w in &mut own.wind {
                w.factor /= f;
            }
            for p in &mut own.point {
                p.value /= f;
            }
        }
        r
    }
}

/// The cases made for one placed structure, as kept beside its structure
/// file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeCases {
    /// [`MADE_CASES_FILE_FORMAT`].
    pub format: String,
    /// [`MADE_CASES_FILE_VERSION`].
    pub version: u32,
    /// The placed structure.
    pub structure: String,
    /// The fingerprint of what the plugin was sent ([`fingerprint`]).
    pub sent: String,
    /// What holds for all of them, as the plugin says it.
    #[serde(default)]
    pub notes: Vec<String>,
    /// The line's load cases they take the place of.
    #[serde(default)]
    pub replaces: Vec<String>,
    /// Why what was confirmed did not hold any more when these cases were
    /// made again ([`remake`]; none: it did). It counts as long as they are
    /// those of the line ([`MadeCases::stand`]), without asking the plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lapsed: Option<String>,
    /// Who made them.
    pub made_by: MadeBy,
    /// What the user entered.
    pub entries: MadeEntries,
    /// What the user confirmed the kind against (version 2; none: made
    /// before that was kept).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Confirmation>,
    /// The cases.
    #[serde(rename = "case", default)]
    pub cases: Vec<MadeCase>,
}

impl MadeCases {
    /// Reads the file's text; a newer version is refused.
    pub fn parse(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Head {
            #[serde(default)]
            format: String,
            #[serde(default)]
            version: u32,
        }
        let head: Head = toml::from_str(text).map_err(|e| e.to_string())?;
        if head.format != MADE_CASES_FILE_FORMAT {
            return Err(format!("not a {MADE_CASES_FILE_FORMAT} file"));
        }
        if head.version > MADE_CASES_FILE_VERSION {
            return Err(format!(
                "version {} is newer than this program reads ({MADE_CASES_FILE_VERSION})",
                head.version
            ));
        }
        let mut s: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for c in &mut s.cases {
            c.recipe.unstrung.clone_from(&c.unstrung);
            c.recipe
                .check()
                .map_err(|e| format!("load case \"{}\": {e}", c.recipe.name))?;
            if !(c.factor.is_finite() && c.factor > 0.0) {
                return Err(format!(
                    "load case \"{}\": a factor of {}",
                    c.recipe.name, c.factor
                ));
            }
        }
        Ok(s)
    }

    /// Reads the file (none there: none).
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        if !path.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Those kept for placed structure `placed` of `structure_file` (none:
    /// it has none). A file at the name of before 2026-12-24 is read while
    /// there is no other, and only when it is this structure's: the file
    /// says whose.
    pub fn of_placed(structure_file: &Path, placed: &str) -> Result<Option<Self>, String> {
        let at = made_cases_path(structure_file, placed);
        if let Some(m) = Self::load(&at)? {
            return if m.structure == placed {
                Ok(Some(m))
            } else {
                Err(format!(
                    "{}: these load cases are of {}, not of {placed}: make them again",
                    at.display(),
                    m.structure
                ))
            };
        }
        let older = match older_made_cases_path(structure_file, placed) {
            Some(p) => Self::load(&p)?,
            None => None,
        };
        Ok(older.filter(|m| m.structure == placed))
    }

    /// The file [`MadeCases::of_placed`] reads: where they are written,
    /// else the one of before 2026-12-24 while it alone is there.
    pub fn file_of(structure_file: &Path, placed: &str) -> PathBuf {
        let at = made_cases_path(structure_file, placed);
        if at.exists() {
            return at;
        }
        (older_made_cases_path(structure_file, placed))
            .filter(|p| matches!(Self::load(p), Ok(Some(m)) if m.structure == placed))
            .unwrap_or(at)
    }

    /// The file's text.
    pub fn to_toml(&self) -> Result<String, String> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        Ok(format!(
            "# Load cases of the placed structure {} by {} ({}), made by OpenOHL:\n\
             # made again as a whole when the line changes. Do not write in them.\n{text}",
            self.structure,
            self.made_by.words(),
            self.made_by.code
        ))
    }

    /// Writes the file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        ohl_structure_edit::write_whole(path, self.to_toml()?.as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Whether they are the cases the plugin would make now: made from
    /// `now`, what it is sent, and by `here`, the build of it found
    /// ([`MadeBy::found`]; Err: why there is none). Every program that uses
    /// made cases asks this (2026-12-24: OHL-Structure and OHL-Foundations
    /// looked at `now` alone, and an older build's cases counted as current).
    pub fn stand(&self, now: &plugin::PlacedStructure, here: Result<&MadeBy, &String>) -> Stand {
        if self.sent != fingerprint(now) {
            return Stand::OtherState;
        }
        if self.version < 3 && !self.entries.stages.is_empty() {
            return Stand::Before;
        }
        match here {
            Ok(here) => (self.made_by.other_than(here)).map_or(Stand::Current, Stand::OtherBuild),
            Err(why) => Stand::NotKnown(why.clone()),
        }
    }

    /// The load cases, to run beside the structure's own (`own`: the names
    /// taken): one of the same name is renamed `<name> (made)`.
    pub fn recipes(&self, own: &[String]) -> Vec<LoadCaseRecipe> {
        self.cases
            .iter()
            .map(|c| {
                let mut r = c.recipe.clone();
                r.name = self.name_in(&c.recipe.name, own);
                r
            })
            .collect()
    }

    /// `typed`, the values typed over a load table, with those of a case that
    /// is made two ways now, or has the way in its name, on each of these
    /// (`own`: the names taken): what was typed over it, or turned off by hand,
    /// stays. Not over a point whose strings do not hang (`off`).
    pub fn carried(
        &self,
        typed: &[Override],
        own: &[String],
        there: impl Fn(&str) -> bool,
        off: impl Fn(&Override) -> bool,
    ) -> Vec<Override> {
        let mut out = Vec::with_capacity(typed.len());
        for o in typed {
            let plain = o.case.strip_suffix(" (made)").unwrap_or(&o.case);
            let now: Vec<Override> = (self.cases.iter())
                .filter(|c| !there(&o.case) && c.plain_name() == Some(plain))
                .map(|c| Override {
                    case: self.name_in(&c.recipe.name, own),
                    ..o.clone()
                })
                .collect();
            if now.is_empty() {
                out.push(o.clone());
            } else {
                out.extend(now.into_iter().filter(|o| !off(o)));
            }
        }
        out
    }

    fn name_in(&self, name: &str, own: &[String]) -> String {
        if own.iter().any(|o| o == name) {
            format!("{name} (made)")
        } else {
            name.to_owned()
        }
    }

    /// The case behind the name `name` of a run ([`MadeCases::recipes`]).
    pub fn case(&self, name: &str) -> Option<&MadeCase> {
        let of = |n: &str| self.cases.iter().find(|c| c.recipe.name == n);
        of(name).or_else(|| of(name.strip_suffix(" (made)")?))
    }

    /// Why the user's word on the kind no longer holds when the plugin
    /// proposes `now` (none: it does); `name`: a kind in the plugin's words.
    /// Of a file from before confirmations were kept: Create was pressed on
    /// its kind, so that kind has to be the one proposed.
    pub fn lapsed_by(&self, now: &Confirmation, name: impl Fn(&str) -> String) -> Option<String> {
        match &self.confirmed {
            Some(c) => c.lapsed(now, name),
            None => (self.entries.kind != now.proposed).then(|| {
                format!(
                    "made as {}, the plugin proposes {} now",
                    name(&self.entries.kind),
                    name(&now.proposed)
                )
            }),
        }
    }

    /// Whether nobody knows if the plugin still proposes the kind these
    /// cases are made for: a file from before that was kept.
    pub fn kind_unknown(&self) -> bool {
        self.confirmed.is_none() && self.lapsed.is_none()
    }

    /// That the kind these cases are made for has to be looked at again, in
    /// the words of every result, table and file they are used in (none: it
    /// stands). The cases can be run; no result of them is a plain pass.
    pub fn kind_words(&self) -> Option<String> {
        let why = match &self.lapsed {
            Some(why) => why.as_str(),
            None if self.kind_unknown() => "their file does not say for which wires it was chosen",
            None => return None,
        };
        Some(format!(
            "{NOT_SAFE_NOTE}: the type of structure the load cases by the design code are made \
             for is not confirmed for the wires of now ({why}). The code can ask for more or \
             larger load cases for another type, so the results can be too low. Look at the type \
             in OHL-Structure, Loads \u{203a} {MADE_WINDOW}\u{2026}, and create the cases again"
        ))
    }

    /// Writes into a run what the plugin says is left out: of a case with
    /// that case, of all of them with the run; and that their kind has to be
    /// looked at ([`MadeCases::kind_words`]).
    pub fn say_in(&self, run: &mut StructureRun) {
        let mut any = false;
        for c in &mut run.cases {
            let Some(made) = self.case(&c.name) else {
                continue;
            };
            any = true;
            if let Some(Ok(r)) = &mut c.fe {
                r.notes.extend(made.notes.iter().cloned());
            } else if let Some(Ok(p)) = &mut c.pole {
                p.notes.extend(made.notes.iter().cloned());
            }
        }
        if any {
            run.notes.extend(self.kind_words());
            run.notes.extend(self.notes.iter().cloned());
        }
    }
}

/// The fingerprint of what a plugin is sent: another one means that
/// something it reads changed (a wire, a pull, the body, the height).
pub fn fingerprint(s: &plugin::PlacedStructure) -> String {
    // Every field, floats in full.
    format!(
        "{:016x}",
        ohl_core::text::fnv1a(format!("{s:?}").as_bytes())
    )
}

/// Why nothing can be made for a structure opened from a line whose values
/// lack the wires.
pub const NO_WIRE_ENDS: &str = "The line's values say nothing of the wires at this structure: \
     they are from an older OHL-Design, or not computed yet. Open the structure from OHL-Design \
     again";

/// What the plugin is sent of the placed structure of `v`, standing on
/// extension `extension` of `t` (its file in folder `dir`).
///
/// The height is the highest point of the body, the wires or the height
/// given in the file, over the structure's place. The body is of round
/// tubes only when every member's section is known to be round; else it
/// counts as one with angles. A set without a wire here is left out of its
/// point: nothing hangs in it.
pub fn sent(
    t: &StructureType,
    dir: &Path,
    sections: &SectionLibrary,
    v: &PlacedValues,
    extension: Option<&str>,
) -> Result<plugin::PlacedStructure, String> {
    if v.wire_ends.is_empty() {
        return Err(NO_WIRE_ENDS.into());
    }
    let pole = ohl_structures_fe::pole::structure_pole(
        t,
        dir,
        sections,
        crate::plugin_check::load_values::wind(),
    )
    .transpose()?;
    let lift = t.lift(extension)?;
    let mut top = v.wire_ends.iter().map(|e| e.at[2]).fold(0.0, f64::max);
    for z in t
        .points
        .iter()
        .map(|p| p.position()[2].si())
        .chain(t.attachments.iter().map(|a| a.point[2].si()))
        .chain(t.nodes.iter().map(|n| n.point[2].si()))
        .chain(t.body.iter().flat_map(|o| &o.points).map(|p| p[2].si()))
        .chain(t.height.map(|h| h.si()))
        .chain(pole.iter().map(|p| p.length - p.embedment + t.foot_level()))
    {
        top = top.max(z + lift);
    }
    let (body, material) = match &pole {
        Some(p) => (
            match p.sides {
                Some(n) if n < 6 => plugin::Body::FlatPole,
                _ => plugin::Body::RoundPole,
            },
            match p.material {
                ohl_structures_fe::pole::PoleMaterial::Wood => "wood",
                ohl_structures_fe::pole::PoleMaterial::Steel => "steel",
                ohl_structures_fe::pole::PoleMaterial::Concrete => "concrete",
                ohl_structures_fe::pole::PoleMaterial::Other => "",
            },
        ),
        None => lattice(t, sections),
    };
    let strung = |set: &u32| v.wire_ends.iter().any(|e| e.set == *set);
    let area = |label: &str| {
        v.string_areas
            .iter()
            .filter(|a| a.point == label)
            .map(|a| a.area)
            .sum()
    };
    Ok(plugin::PlacedStructure {
        id: v.structure.clone(),
        height: top,
        local_wind: v.local_wind.unwrap_or(1.0),
        material: material.to_owned(),
        body,
        ends: v
            .wire_ends
            .iter()
            .map(|e| plugin::WireEnd {
                section: e.section.clone(),
                set: e.set,
                points: e.points.clone(),
                at: (e.at[0], e.at[1], e.at[2]),
                side: match e.side {
                    SpanSide::Back => plugin::Side::Back,
                    SpanSide::Ahead => plugin::Side::Ahead,
                },
                to: e.to.clone(),
                direction: (e.direction[0], e.direction[1]),
                span: e.span,
                section_length: e.section_length,
                held: match e.attachment {
                    WireAttachment::Suspended => plugin::Held::Suspended,
                    WireAttachment::DeadEnded => plugin::Held::DeadEnded,
                    WireAttachment::Ending => plugin::Held::Ending,
                },
                earth: e.earth,
                system: e.system.clone(),
                phase: e.phase.clone(),
                subconductors: e.subconductors,
                wind_from_right: (e.wind_from_right[0], e.wind_from_right[1]),
                pulls: e
                    .pulls
                    .iter()
                    .map(|p| plugin::Pull {
                        line_case: p.case.clone(),
                        force: (p.pull[0], p.pull[1]),
                    })
                    .collect(),
                no_pulls: e.no_pulls.clone(),
            })
            .collect(),
        points: v
            .values
            .points
            .iter()
            .map(|p| plugin::AttachmentPoint {
                label: p.label.clone(),
                sets: p.sets.iter().copied().filter(|s| strung(s)).collect(),
                string_area: area(&p.label),
            })
            .filter(|p| !p.sets.is_empty())
            .collect(),
        line_cases: v.cases.clone(),
        parameters: String::new(),
    })
}

/// `s` with its parameter file for the plugin named `plugin`:
/// `Plugins/<plugin>.toml` beside the structure file (`dir`), as the member
/// checks take it (none there: the plugin's own values).
pub fn with_parameters(
    mut s: plugin::PlacedStructure,
    dir: Option<&Path>,
    plugin: &str,
) -> Result<plugin::PlacedStructure, String> {
    s.parameters = crate::plugin_check::parameters(plugin, dir)?.map_or_else(String::new, |p| p.1);
    Ok(s)
}

/// What a lattice is built of: its body and material.
fn lattice(t: &StructureType, sections: &SectionLibrary) -> (plugin::Body, &'static str) {
    use ohl_sections::Shape;
    let own = |id: &str| {
        t.sections
            .iter()
            .find(|s| s.get("id").and_then(toml::Value::as_str) == Some(id))
            .and_then(|s| s.get("shape").and_then(toml::Value::as_str))
    };
    let round = |id: &str| match sections.section(id) {
        Some(s) => matches!(
            s.shape,
            Shape::CircularHollow { .. } | Shape::RoundBar { .. }
        ),
        None => matches!(own(id), Some("circular_hollow" | "round_bar")),
    };
    let body = if !t.members.is_empty()
        && t.members
            .iter()
            .all(|m| m.section.as_deref().is_some_and(round))
    {
        plugin::Body::RoundLattice
    } else {
        plugin::Body::AngleLattice
    };
    // (A lattice's material: its sections' elasticity; one of steel when
    // nothing says otherwise is an assumption the window shows.)
    let elasticity = |id: &str| {
        let m = sections.section(id)?.material.as_deref()?;
        Some(sections.material(m)?.elasticity)
    };
    let steel = t
        .members
        .iter()
        .filter_map(|m| elasticity(m.section.as_deref()?))
        .all(|e| (180e9..=220e9).contains(&e));
    (body, if steel { "steel" } else { "" })
}

/// The cases in their order, each that repeats another one right after it.
fn twins_together(cases: &[plugin::LoadCase]) -> Vec<&plugin::LoadCase> {
    let alone = |c: &&plugin::LoadCase| c.twin_of.is_none();
    let mut out: Vec<&plugin::LoadCase> = cases
        .iter()
        .filter(alone)
        .flat_map(|c| {
            std::iter::once(c).chain(cases.iter().filter(|t| t.twin_of.as_ref() == Some(&c.name)))
        })
        .collect();
    // (A twin of a twin: none is lost.)
    for c in cases {
        if !out.iter().any(|o| o.name == c.name) {
            out.push(c);
        }
    }
    out
}

/// The cases `cases` of the plugin's answer with what each leaves out of the
/// wires of `s` ([`MadeCase::unstrung`]), those of a building stage once for
/// each way its entry says ([`MadeStage::strings`]), the way in their names.
fn each_way(
    entries: &MadeEntries,
    s: &plugin::PlacedStructure,
    cases: &[plugin::LoadCase],
) -> Vec<(plugin::LoadCase, Option<Unstrung>)> {
    // The sets not strung yet, and the ways (none: every wire is in it).
    let left_out = |c: &plugin::LoadCase| -> Option<(Vec<u32>, &[bool])> {
        let mut sets: Vec<u32> = (s.ends.iter().map(|e| e.set))
            .filter(|set| !c.states.iter().any(|x| x.set == *set))
            .collect();
        if sets.is_empty() {
            return None;
        }
        sets.sort_unstable();
        sets.dedup();
        let stage = |name: &String| entries.stages.iter().find(|t| t.name == *name);
        // (A wire strung that the plugin leaves out has its strings.)
        sets.retain(|set| match &c.stage {
            Some(name) => stage(name).is_none_or(|t| !t.sets.contains(set)),
            None => false,
        });
        let strings = c.stage.as_ref().and_then(stage).map(|t| t.strings);
        let ways = if sets.is_empty() {
            StringsHung::Hung
        } else {
            strings.unwrap_or_default()
        };
        Some((sets, ways.ways()))
    };
    // The end of the name of `c` made with its strings hung or not.
    let end = |c: &plugin::LoadCase, hung: bool| match left_out(c) {
        Some((sets, ways)) if !sets.is_empty() && ways.contains(&hung) => way_words(hung),
        _ => "",
    };
    let mut out = Vec::new();
    for c in cases {
        let Some((sets, ways)) = left_out(c) else {
            out.push((c.clone(), None));
            continue;
        };
        for &hung in ways {
            let mut one = c.clone();
            one.name += end(c, hung);
            if !sets.is_empty() {
                one.sentence += &format!(
                    " The strings of the wires not strung yet are {}hung.",
                    if hung { "" } else { "not " }
                );
            }
            let twin = c.twin_of.as_ref();
            if let Some(of) = twin.and_then(|n| cases.iter().find(|t| t.name == *n)) {
                one.twin_of = Some(format!("{}{}", of.name, end(of, hung)));
            }
            let sets = sets.clone();
            out.push((one, Some(Unstrung { sets, hung })));
        }
    }
    out
}

/// What the two ways of `cases` do not cover: a building stage in which the
/// strings of some of the wires not strung yet hang and those of others do
/// not. None: no stage made both ways lacks more than one wire.
fn some_hung(cases: &[MadeCase]) -> Option<String> {
    let mut stages: Vec<&str> = (cases.iter())
        .filter(|c| {
            c.unstrung
                .as_ref()
                .is_some_and(|u| !u.hung && u.sets.len() > 1)
        })
        .filter(|c| {
            let hung = |o: &MadeCase| o.unstrung.as_ref().is_some_and(|u| u.hung);
            (cases.iter())
                .any(|o| o.stage == c.stage && hung(o) && o.plain_name() == c.plain_name())
        })
        .filter_map(|c| c.stage.as_deref())
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    stages.retain(|s| seen.insert(*s));
    (!stages.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: building stages {}: the strings of the wires not strung yet \
             are taken all hung or none. What is left out: some of them hung and others not. Why \
             it can be unsafe: those that hang can load the structure while the missing ones \
             would have balanced a part of it. Safe: all of them hung before the first wire is \
             strung, or the points of the missing ones turned off in the load table",
            stages.join(", ")
        )
    })
}

/// The answer `m` of the plugin `by` to what it was sent (`s`) and what the
/// user entered.
pub fn made(
    by: MadeBy,
    entries: MadeEntries,
    s: &plugin::PlacedStructure,
    m: &plugin::Made,
) -> MadeCases {
    let (cases, unstrung): (Vec<_>, Vec<_>) = each_way(&entries, s, &m.cases).into_iter().unzip();
    let of = |c: &plugin::LoadCase| {
        let k = cases.iter().position(|x| x.name == c.name)?;
        unstrung[k].clone()
    };
    let cases: Vec<MadeCase> = twins_together(&cases)
        .into_iter()
        .map(|c| MadeCase {
            clause: c.clause.clone(),
            groups: c.groups.clone(),
            stage: c.stage.clone(),
            twin_of: c.twin_of.clone(),
            factor: c.factor,
            factor_from: c.factor_from.clone(),
            notes: c.notes.clone(),
            unstrung: of(c),
            recipe: LoadCaseRecipe {
                unstrung: of(c),
                ..recipe(&by.code, s, c)
            },
        })
        .collect();
    MadeCases {
        format: MADE_CASES_FILE_FORMAT.into(),
        version: MADE_CASES_FILE_VERSION,
        structure: s.id.clone(),
        sent: fingerprint(s),
        notes: (m.notes.iter().cloned()).chain(some_hung(&cases)).collect(),
        replaces: m.replaces.clone(),
        cases,
        made_by: by,
        entries,
        confirmed: None,
        lapsed: None,
    }
}

/// The angle of `(right, ahead)` in degrees, 0 to 360, without the noise of
/// the last digits.
fn degrees((x, y): (f64, f64)) -> f64 {
    let d = y.atan2(x).to_degrees().rem_euclid(360.0);
    (d * 1e9).round() / 1e9 % 360.0
}

/// Case `c` as a load case of the structure, its factor on every load:
///
/// - line forces: per line case the wire sets taking it, so that every
///   weight and every wind across a wire acts;
/// - a pull per wire that does not pull whole along itself: share 0 for
///   one the plugin does not name;
/// - the winds on the body, their pressures as the plugin gives them;
/// - the loads at points, split on the axes; the body's weight.
pub fn recipe(code: &str, s: &plugin::PlacedStructure, c: &plugin::LoadCase) -> LoadCaseRecipe {
    let f = c.factor;
    let by = format!("{code} {}", c.clause);
    let mut r = LoadCaseRecipe::new(&c.name);
    r.description = format!(
        "{} ({by}{}; every load \u{d7} {f}{})",
        c.sentence,
        match c.groups.as_slice() {
            [] => String::new(),
            g => format!(", beyond the code: {}", g.join(", ")),
        },
        if c.factor_from.is_empty() {
            String::new()
        } else {
            format!(", {}", c.factor_from)
        }
    );
    for x in &c.states {
        match r.line.iter_mut().find(|l| l.result == x.line_case) {
            Some(l) => l.sets.push(x.set),
            None => r.line.push(LineForces {
                vertical: f,
                transverse: f,
                longitudinal: f,
                sets: vec![x.set],
                ..LineForces::new(&x.line_case)
            }),
        }
    }
    for (k, e) in s.ends.iter().enumerate() {
        if !c.states.iter().any(|x| x.set == e.set) {
            continue;
        }
        let given = c.pulls.iter().find(|p| p.end as usize == k);
        let pull = WirePull {
            set: e.set,
            side: match e.side {
                plugin::Side::Back => SpanSide::Back,
                plugin::Side::Ahead => SpanSide::Ahead,
            },
            share: given.map_or(0.0, |p| p.share),
            direction: given.and_then(|p| p.direction).map(degrees),
            by: by.clone(),
        };
        if !pull.is_as_solved() {
            r.pulls.push(pull);
        }
    }
    let mut own = OwnLoads {
        self_weight: Some(f),
        ..OwnLoads::default()
    };
    for w in &c.winds {
        // The plugin says where it blows, the file where it comes from (0:
        // from the right, 90: from ahead).
        own.wind.push(BodyWindLoad {
            pressure: Some(w.pressure),
            factor: f,
            includes_shape: w.includes_shape,
            lee: w.lee,
            above: w
                .above
                .map(|(height, pressure)| PressureAbove { height, pressure }),
            ..BodyWindLoad::new(WindFrom::from_degrees(degrees((
                -w.towards.0,
                -w.towards.1,
            ))))
        });
    }
    for p in &c.points {
        let (x, y, z) = p.force;
        for (value, plus, minus) in [
            (x, Direction::Right, Direction::Left),
            (y, Direction::Ahead, Direction::Back),
            (z, Direction::Down, Direction::Up),
        ] {
            // (Nothing below a tenth of a newton: a direction's rounding.)
            if value.abs() * f > 0.05 {
                own.point.push(PointLoad {
                    value: value.abs() * f,
                    direction: if value > 0.0 { plus } else { minus },
                    points: Some(Pick::These(vec![p.point.clone()])),
                    sets: Vec::new(),
                    phases: Vec::new(),
                    note: p.what.clone(),
                });
            }
        }
    }
    r.structure = Some(own);
    r
}

/// A design-code plugin that makes the load cases of structures.
#[derive(Debug, Clone)]
pub struct Offer {
    /// Its name.
    pub name: String,
    /// Its folder.
    pub dir: PathBuf,
    /// What it offers.
    pub offered: plugin::Offered,
    /// Its marks for the cases it makes.
    pub by: MadeBy,
}

/// Those of `plugins` (name, folder) that make load cases of structures,
/// and why one that may do so could not be asked.
pub fn offers(
    host: &ohl_plugins::WasmHost,
    plugins: &[(String, PathBuf)],
) -> (Vec<Offer>, Vec<String>) {
    let (mut out, mut problems) = (Vec::new(), Vec::new());
    for (name, dir) in plugins {
        match host.structure_load_cases_offer(dir) {
            Ok(None) => {}
            Ok(Some(offered)) => match marks(dir, &offered.code) {
                Ok(by) => out.push(Offer {
                    name: name.clone(),
                    dir: dir.clone(),
                    offered,
                    by,
                }),
                Err(e) => problems.push(format!("{name}: {e}")),
            },
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    (out, problems)
}

fn marks(dir: &Path, code: &str) -> Result<MadeBy, String> {
    let manifest = ohl_plugins::Manifest::load(dir).map_err(|e| e.to_string())?;
    Ok(MadeBy {
        plugin: manifest.plugin.name,
        version: manifest.plugin.version,
        hash: ohl_plugins::content_hash(dir)?,
        code: code.to_owned(),
    })
}

/// What a plugin answers for a structure.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The type it proposes with its reason, or why it proposes none.
    pub proposal: Result<plugin::Proposal, String>,
    /// The entries the cases were made with: those given, else the
    /// proposal's.
    pub entries: MadeEntries,
    /// The cases, or what is missing.
    pub made: Result<MadeCases, String>,
}

/// What `offer`'s plugin proposes for `s`.
pub fn propose(
    host: &ohl_plugins::WasmHost,
    offer: &Offer,
    s: &plugin::PlacedStructure,
) -> Result<plugin::Proposal, String> {
    match host.propose_structure(&offer.dir, s) {
        Ok(p) => p.ok_or_else(|| gone(offer)),
        Err(e) => Err(e.to_string()),
    }
}

/// The cases `offer`'s plugin makes for `s` with `entries`.
pub fn make(
    host: &ohl_plugins::WasmHost,
    offer: &Offer,
    s: &plugin::PlacedStructure,
    entries: &MadeEntries,
) -> Result<MadeCases, String> {
    match host.make_structure_load_cases(&offer.dir, s, &entries.for_plugin()) {
        Ok(m) => m
            .ok_or_else(|| gone(offer))
            .map(|m| made(offer.by.clone(), entries.clone(), s, &m)),
        Err(e) => Err(e.to_string()),
    }
}

/// The cases `old` made again for `s`, the structure as it is now, with the
/// user's entries of then: with why they may be of the wrong kind now
/// ([`MadeCases::lapsed_by`]). What the user confirmed stays as it was; a
/// file from before that was kept is confirmed for what is there now while
/// its kind is the one proposed.
pub fn remake(
    host: &ohl_plugins::WasmHost,
    offer: &Offer,
    s: &plugin::PlacedStructure,
    old: &MadeCases,
) -> Result<MadeCases, String> {
    let now = Confirmation::of(&propose(host, offer, s), s);
    let mut new = make(host, offer, s, &old.entries)?;
    new.lapsed = old.lapsed_by(&now, |id| kind_name(&offer.offered, id).to_owned());
    new.confirmed = match (&old.confirmed, &new.lapsed) {
        (None, None) => Some(now),
        (was, _) => was.clone(),
    };
    Ok(new)
}

/// The kind named `id` in the words of the plugin.
pub fn kind_name<'a>(offered: &'a plugin::Offered, id: &'a str) -> &'a str {
    if id.is_empty() {
        return "no kind";
    }
    (offered.kinds.iter())
        .find(|k| k.id == id)
        .map_or(id, |k| k.name.as_str())
}

fn gone(offer: &Offer) -> String {
    format!("{} makes no load cases of structures any more", offer.name)
}

/// Asks `offer`'s plugin for its proposal for `s` ([`propose`]) and for the
/// cases ([`make`]) with `entries` (none: the proposal's, for the user to
/// see before anything is created).
pub fn ask(
    host: &ohl_plugins::WasmHost,
    offer: &Offer,
    s: &plugin::PlacedStructure,
    entries: Option<&MadeEntries>,
) -> Answer {
    let proposal = propose(host, offer, s);
    let entries = match (entries, &proposal) {
        (Some(e), _) => e.clone(),
        (None, Ok(p)) => MadeEntries {
            kind: p.kind.clone(),
            top_earth_sets: p.top_earth_sets.clone(),
            ..MadeEntries::default()
        },
        (None, Err(e)) => {
            return Answer {
                made: Err(e.clone()),
                proposal,
                entries: MadeEntries::default(),
            };
        }
    };
    let made = make(host, offer, s, &entries);
    Answer {
        proposal,
        entries,
        made,
    }
}
