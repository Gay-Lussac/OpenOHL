// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The results of a line's table, kept in a file beside the line: of each
//! structure the last one, in brief, with its date and what it was worked out
//! from ([`Prints`]). **It counts as long as all of that is the same**; one
//! print another, and it says which part changed and is no result any more.
//!
//! Written whole or not at all (`ohl_structure_edit::write_whole`). One a
//! newer version wrote, or that is damaged, is said and no row takes a result
//! from it; what is worked out then goes into a new file, the one before is
//! kept aside.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use ohl_foundation_link::check::Outcome;
use ohl_foundation_ui::Brief;
use ohl_foundation_ui::open::{Open, Point};
use serde::{Deserialize, Serialize};

/// What the file says it is.
const FORMAT: &str = "ohl-line-foundation-results";
/// The version written.
///
/// 2 (2026-12-24): what keeps it from passing apart from what is not on the safe side.
/// 3 (2026-12-24): all that a result leaves open, for the report, each
/// different thing written once for all structures; the plugin that judged.
/// 4 (2026-12-25): the slope as a whole, where it was asked for.
const VERSION: u32 = 4;

/// How many of each are kept in words.
const FIRST: usize = 3;

/// What a result was worked out from, a short key of each part: another one
/// whenever that part is another.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prints {
    /// The line's values there, the load cases a design code made, the
    /// values typed over the load table.
    pub loads: String,
    /// The structure file.
    pub structure: String,
    /// The cross-sections, insulators, poles, models and bolts beside it.
    pub libraries: String,
    /// Where it stands and how the terrain falls there.
    pub place: String,
    /// The foundation: its file and what it takes from the library.
    pub foundation: String,
    /// The file alone, where it names entries of the library, and each of
    /// these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<Named>,
    /// The ground's file.
    pub ground: String,
    /// The design code's plugin and its parameters.
    pub check: String,
    /// The program itself: another build can calculate otherwise.
    pub program: String,
}

/// A foundation that names entries of the library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    /// Its file.
    pub file: String,
    /// Each entry, by its list and id in words.
    pub entries: BTreeMap<String, String>,
}

const FOUNDATION: &str = "the foundation";

/// What of the foundation is another one: the entries of the library, where
/// its file is the same.
fn of_foundation(was: &Prints, now: &Prints) -> Vec<String> {
    let whole = || vec![FOUNDATION.to_owned()];
    let (Some(a), Some(b)) = (&was.named, &now.named) else {
        return whole();
    };
    if a.file != b.file {
        return whole();
    }
    let other = |k: &&String| a.entries.get(*k) != b.entries.get(*k);
    let entries: Vec<String> = (b.entries.keys().filter(other))
        .map(|k| format!("{k} of the library"))
        .collect();
    if entries.is_empty() { whole() } else { entries }
}

/// How a structure's foundation came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameTo {
    /// Every clause judged is kept, nothing left open.
    Kept,
    /// One at least is not kept.
    NotKept,
    /// None broken, something not judged.
    Open,
    /// No design code asked.
    Calculated,
    /// It could not be calculated.
    Failed,
}

/// The last result of a structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The day it was worked out.
    pub date: String,
    /// The program, with its build.
    pub program: String,
    /// The design code asked (none: calculated only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub norm: Option<String>,
    /// On feet that give too.
    #[serde(default)]
    pub feet_give: bool,
    /// The slope as a whole was asked for too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub with_slope: bool,
    /// It in words, and whether something is wrong with it: said beside how it
    /// came out, always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slope: Option<(String, bool)>,
    /// How it came out.
    pub came_to: CameTo,
    /// In words; of one that failed, why.
    pub words: String,
    /// The part that governs (empty: none).
    #[serde(default)]
    pub part: String,
    /// Its load case.
    #[serde(default)]
    pub case: String,
    /// How much it uses of what is allowed, without a design code the load
    /// over the resistance (none: no number).
    #[serde(default)]
    pub ratio: Option<f64>,
    /// No resistance at all.
    #[serde(default)]
    pub no_resistance: bool,
    /// How many different things keep it from passing.
    #[serde(default)]
    pub to_settle: usize,
    /// The first of them in short.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub first: String,
    /// The first few with where, when and what to do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settle: Vec<String>,
    /// How much is NOT ON THE SAFE SIDE because of this foundation, its
    /// ground or its loads.
    #[serde(default)]
    pub not_safe: usize,
    /// The first few of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_safe_first: Vec<String>,
    /// How much the methods leave out whatever they calculate.
    #[serde(default)]
    pub of_methods: usize,
    /// The plugin that judged it, with its version (none: calculated only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged_by: Option<String>,
    /// All that it leaves open, without where and when. (In the file by
    /// number: [`Row`].)
    #[serde(skip)]
    pub open: Open,
    /// What it was worked out from.
    pub of: Prints,
}

/// What a run is asked, for all its structures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The design code (none: calculate only).
    pub norm: Option<String>,
    /// The feet give under the loads.
    pub feet_give: bool,
    /// The slope as a whole is calculated too.
    pub slope: bool,
}

impl Kept {
    /// The result `done` of a structure as `of` has it.
    pub fn of(done: Result<Brief, String>, asked: &Asked, of: Prints, date: &str) -> Self {
        let mut k = Self {
            date: date.to_owned(),
            program: crate::VERSION.to_owned(),
            norm: asked.norm.clone(),
            feet_give: asked.feet_give,
            with_slope: asked.slope,
            slope: None,
            came_to: CameTo::Failed,
            words: String::new(),
            part: String::new(),
            case: String::new(),
            ratio: None,
            no_resistance: false,
            to_settle: 0,
            first: String::new(),
            settle: Vec::new(),
            not_safe: 0,
            not_safe_first: Vec::new(),
            of_methods: 0,
            judged_by: None,
            open: Open::default(),
            of,
        };
        let b = match done {
            Ok(b) => b,
            Err(e) => {
                k.words = e;
                return k;
            }
        };
        k.came_to = match b.came_to {
            Some(Outcome::Kept) => CameTo::Kept,
            Some(Outcome::NotKept) => CameTo::NotKept,
            Some(Outcome::NotJudged) => CameTo::Open,
            None => CameTo::Calculated,
        };
        (k.words, k.slope) = (b.outcome, b.slope);
        if let Some(g) = b.governs {
            (k.part, k.case, k.ratio, k.no_resistance) = (g.part, g.case, g.ratio, g.no_resistance);
        }
        let o = &b.open;
        (k.to_settle, k.not_safe, k.of_methods) =
            (o.gaps.len(), o.not_safe().count(), o.method.len());
        k.first = (o.gaps.first()).map_or(String::new(), |p| p.text.clone());
        let line = |p: &Point| o.to_settle(p, false);
        k.settle = o.gaps.iter().take(FIRST).map(line).collect();
        k.not_safe_first = o.not_safe().take(FIRST).map(line).collect();
        (k.judged_by, k.open) = (b.judged_by, o.bare());
        k
    }

    /// Of what keeps it from passing how many are limits exceeded, and how
    /// many not checked.
    pub fn keeps(&self) -> (usize, usize) {
        let over = self.open.over().count().min(self.to_settle);
        (over, self.to_settle - over)
    }

    /// How it came out in words, the slope as a whole always beside it.
    pub fn said(&self) -> String {
        match &self.slope {
            Some((slope, _)) => format!("{}. {slope}", self.words),
            None => self.words.clone(),
        }
    }

    /// Something is wrong with the slope as a whole: "kept" does not stand
    /// alone then.
    pub fn slope_wrong(&self) -> bool {
        self.slope.as_ref().is_some_and(|s| s.1)
    }

    /// What is another one now than it was worked out from, in words: the
    /// parts of `now`, and what would be asked. Empty: it counts.
    pub fn changed(&self, now: &Prints, asked: &Asked) -> Vec<String> {
        let was = &self.of;
        // (A part that cannot be read has no print: that is no match.)
        let differs = |a: &str, b: &str| a != b || b.is_empty();
        let mut out = Vec::new();
        for (differs, what) in [
            (differs(&was.loads, &now.loads), "the loads"),
            (differs(&was.structure, &now.structure), "the structure"),
            (
                differs(&was.libraries, &now.libraries),
                "the cross-sections, insulators, poles or bolts",
            ),
            (
                differs(&was.place, &now.place),
                "where it stands or the terrain there",
            ),
            (differs(&was.foundation, &now.foundation), FOUNDATION),
            (differs(&was.ground, &now.ground), "the ground"),
            (self.norm != asked.norm, "the design code asked"),
            (
                self.norm == asked.norm && self.norm.is_some() && differs(&was.check, &now.check),
                "the design code's plugin or its parameters",
            ),
            (self.feet_give != asked.feet_give, "whether the feet give"),
            (
                self.with_slope != asked.slope,
                "whether the slope as a whole is calculated",
            ),
            (
                differs(&was.program, &now.program),
                "the program (another build can calculate otherwise)",
            ),
        ] {
            if differs && what == FOUNDATION {
                out.extend(of_foundation(was, now));
            } else if differs {
                out.push(what.to_owned());
            }
        }
        out
    }
}

/// The file.
#[derive(Serialize, Deserialize)]
struct Text {
    format: String,
    version: u32,
    line: String,
    /// What is said of the results, each different thing once.
    #[serde(default)]
    said: Vec<Point>,
    results: BTreeMap<String, Row>,
}

/// A structure's result in the file.
#[derive(Serialize, Deserialize)]
struct Row {
    #[serde(flatten)]
    kept: Kept,
    /// What it leaves open, by the numbers in [`Text::said`]: no pass before, not on
    /// the safe side here, of the methods.
    #[serde(default)]
    open: [Vec<usize>; 3],
}

/// The rows of `results`, and what they say.
fn rows(results: BTreeMap<String, Kept>) -> Result<(Vec<Point>, BTreeMap<String, Row>), String> {
    let (mut said, mut at) = (Vec::new(), HashMap::new());
    let mut numbers = |all: Vec<Point>| -> Result<Vec<usize>, String> {
        (all.into_iter())
            .map(|p| {
                let key = serde_json::to_string(&p).map_err(|e| e.to_string())?;
                Ok(*at.entry(key).or_insert_with(|| {
                    said.push(p);
                    said.len() - 1
                }))
            })
            .collect()
    };
    let mut out = BTreeMap::new();
    for (id, mut kept) in results {
        let o = std::mem::take(&mut kept.open);
        let open = [numbers(o.gaps)?, numbers(o.here)?, numbers(o.method)?];
        out.insert(id, Row { kept, open });
    }
    Ok((said, out))
}

impl Row {
    /// The result with what it says, from `said` (none: it is not there).
    fn kept(self, said: &[Point]) -> Option<Kept> {
        let of = |all: Vec<usize>| -> Option<Vec<Point>> {
            all.into_iter().map(|k| said.get(k).cloned()).collect()
        };
        let [gaps, here, method] = self.open;
        let open = Open {
            gaps: of(gaps)?,
            here: of(here)?,
            // (With the other: [`Open::bare`].)
            structure: Vec::new(),
            method: of(method)?,
            ..Open::default()
        };
        Some(Kept { open, ..self.kept })
    }
}

/// What a results file holds, by structure; one that is not there holds
/// nothing. Err: why none of it is taken.
pub fn read(path: &Path) -> Result<BTreeMap<String, Kept>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let why = |e: String| format!("{}: {e}", path.display());
    let said: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| why(format!("damaged ({e})")))?;
    if said["format"] != FORMAT {
        return Err(why("not the results of foundations".into()));
    }
    let version = said["version"].as_u64().unwrap_or(0);
    if version > u64::from(VERSION) {
        return Err(why(format!(
            "version {version} is newer than this program reads ({VERSION})"
        )));
    }
    let t: Text = serde_json::from_value(said).map_err(|e| why(format!("damaged ({e})")))?;
    (t.results.into_iter())
        .map(|(id, r)| Some((id, r.kept(&t.said)?)))
        .collect::<Option<_>>()
        .ok_or_else(|| why("damaged (it names what it does not have)".into()))
}

/// Puts `new` into the results file of line `line` at `path`, the other
/// structures' results in it kept. Where the file before does not read it is
/// put aside: its new name.
pub fn put(
    path: &Path,
    line: &str,
    new: &BTreeMap<String, Kept>,
) -> Result<Option<PathBuf>, String> {
    let mut aside = None;
    let mut results = match read(path) {
        Ok(r) => r,
        Err(_) => {
            let to = (1..)
                .map(|k| {
                    let mut name = path.as_os_str().to_owned();
                    name.push(format!(".aside-{k}"));
                    PathBuf::from(name)
                })
                .find(|p| !p.exists())
                .expect("one is free");
            std::fs::rename(path, &to).map_err(|e| format!("{}: {e}", path.display()))?;
            aside = Some(to);
            BTreeMap::new()
        }
    };
    results.extend(new.iter().map(|(k, v)| (k.clone(), v.clone())));
    let (said, results) = rows(results)?;
    let text = serde_json::to_string_pretty(&Text {
        format: FORMAT.into(),
        version: VERSION,
        line: line.to_owned(),
        said,
        results,
    })
    .map_err(|e| e.to_string())?;
    ohl_structure_edit::write_whole(path, text.as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(aside)
}
