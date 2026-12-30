// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **One file for all structures of a line** (2026-12-24; built, in active
//! development, not approved yet): what a line-values file says of one placed
//! structure, for every one of them, each once. OHL-Design writes it
//! ([`fn@write`]), OHL-Foundations reads it ([`LineFile`]).
//!
//! A line of JSON each: the head ([`LineHead`]), then per structure two lines,
//! what a table shows of it ([`PlaceHead`]) and its values as a line-values
//! file has them, without the other places of its type and without what it
//! stands on. A reader passes over the values and takes those of one structure
//! when they are asked for ([`LineFile::values`]): a line of thousands is
//! never held whole.
//!
//! What a load case says of the whole line stands once in the head
//! ([`LineHead::common`]) and is put back when a structure is read: the values
//! are those of its own line-values file.
//!
//! **Never half a file:** it is written beside its place and put there whole.
//! One that ends early, whose parts do not fit together or that a newer
//! version wrote does not read, with why.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ohl_core::budget::CancelToken;
use ohl_core::text::fnv1a;
use ohl_line::lookups;
use ohl_loads::{AttachmentLoad, CaseLoads};
use ohl_structure_loads::{PlacedFoundation, PlacedValues};
use serde::{Deserialize, Serialize};

use crate::StructureCaseLoads;
use crate::line_inputs::LineInputs;

/// What the file says it is.
pub const LINE_FILE_FORMAT: &str = "ohl-line-structures";
/// The version written.
pub const LINE_FILE_VERSION: u32 = 1;
/// How its name ends.
pub const LINE_FILE_SUFFIX: &str = ".line-structures.jsonl";

/// Written beside a line file by the program that made it once the line is
/// another one: why, in words.
pub fn older_path(file: &Path) -> PathBuf {
    beside(file, ".older")
}

/// Beside a line file: what its structures stand on by now, where that alone
/// is another one ([`StandOn`]).
pub fn stand_on_path(file: &Path) -> PathBuf {
    beside(file, ".stand-on")
}

/// Beside a line file: what was chosen in OHL-Foundations for its structures
/// to stand on, for OHL-Design to take.
pub fn choices_path(file: &Path) -> PathBuf {
    beside(file, ".choices")
}

fn beside(file: &Path, ending: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// What the structures of a line file stand on by now, written beside it by
/// the program that made it: their loads are the same, so nothing is solved
/// again. A line file written anew has none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandOn {
    format: String,
    version: u32,
    /// By structure id; its terrain stays the line file's.
    pub structures: BTreeMap<String, PlacedFoundation>,
    /// What came of the last choices handed over (none: there were none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
}

/// What came of choices for many structures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    /// Which: when they were made.
    pub made: u64,
    /// The structures that stand on them now.
    pub taken: Vec<String>,
    /// Those that do not, each with why.
    pub refused: BTreeMap<String, String>,
}

impl StandOn {
    const FORMAT: &str = "ohl-line-stand-on";
    const VERSION: u32 = 1;

    /// What `structures` stand on, and the answer to the last choices.
    pub fn new(structures: BTreeMap<String, PlacedFoundation>, answer: Option<Answer>) -> Self {
        Self {
            format: Self::FORMAT.into(),
            version: Self::VERSION,
            structures,
            answer,
        }
    }

    /// Writes it beside the line file `file`, whole.
    pub fn write(&self, file: &Path) -> Result<(), String> {
        let path = stand_on_path(file);
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        ohl_structure_edit::write_whole(&path, text.as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// That of the line file `file` (none: there is none).
    fn load(file: &Path) -> Result<Option<Self>, String> {
        let path = stand_on_path(file);
        let why = |e: &str| format!("{}: {e}; {AGAIN}", path.display());
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(why(&e.to_string())),
        };
        let read: Self = serde_json::from_str(&text).map_err(|e| why(&e.to_string()))?;
        if read.format != Self::FORMAT || read.version > Self::VERSION {
            return Err(why("not of this version of the program"));
        }
        Ok(Some(read))
    }
}

/// When the line's own file `source` was written, if that was after its line
/// file `file`: by a program that did not say whether the line is the same.
pub fn written_since(file: &Path, source: &Path) -> Option<SystemTime> {
    let at = |p: &Path| {
        let m = std::fs::metadata(p).ok().filter(|m| m.len() > 0)?;
        m.modified().ok()
    };
    // (A project's last changes are in the file beside it.)
    let mut beside = source.as_os_str().to_owned();
    beside.push("-wal");
    let last = at(source).max(at(Path::new(&beside)))?;
    (last > at(file)?).then_some(last)
}

/// The first line: what holds for all structures.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineHead {
    /// [`LINE_FILE_FORMAT`].
    pub format: String,
    /// [`LINE_FILE_VERSION`].
    pub version: u32,
    /// The line's name.
    pub line: String,
    /// Which structures of it, in words.
    pub of: String,
    /// When it was written, and by what.
    pub written: String,
    /// The program that wrote it.
    pub by: String,
    /// The line's own file or project.
    pub source: PathBuf,
    /// Where results of it are kept: beside the line.
    pub results: PathBuf,
    /// The folder of the insulator assemblies.
    pub insulators: Option<PathBuf>,
    /// The cross-section library.
    pub sections: Option<PathBuf>,
    /// The plan angle that means ahead along the line, degrees.
    pub ahead_deg: f64,
    /// How the wires' forces were solved, and what else applies to all.
    pub notes: Vec<String>,
    /// Texts many structures have in common, in place of which they carry a
    /// mark.
    pub common: Vec<String>,
    /// How many structures follow.
    pub structures: usize,
}

/// What stands before a structure's values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceHead {
    /// Its id.
    pub structure: String,
    /// Its structure type.
    pub structure_type: String,
    /// Its structure file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// Why it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_file: Option<String>,
    /// What the line says it stands on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foundation: Option<PlacedFoundation>,
    /// The line's load cases it takes.
    pub cases: usize,
    /// Another one whenever its values are others.
    pub loads: String,
    /// The bytes its values take.
    pub bytes: u64,
}

/// A structure to be written: its id, its type, its file (or why it has
/// none).
pub type Wanted = (String, String, Result<PathBuf, String>);

/// The mark in place of the common text `k`.
fn mark(k: usize) -> String {
    format!("\u{1}{k}\u{1}")
}

/// Words that make a result too favourable: they count as a change.
const UNSAFE: &str = "NOT ON THE SAFE SIDE";

/// The print of a structure's values `text`: with what the common texts it
/// is marked with say of the safe side.
fn print_of(text: &str, common: &[String]) -> String {
    let mut all = fnv1a(text.as_bytes());
    for (k, c) in common.iter().enumerate() {
        let marked = || text.contains(&format!("\\u0001{k}\\u0001"));
        if c.contains(UNSAFE) && marked() {
            all = all.rotate_left(7) ^ fnv1a(c.as_bytes());
        }
    }
    format!("{all:016x}")
}

/// Changes every text of a structure's values that can carry a common one.
fn each_text(v: &mut PlacedValues, mut change: impl FnMut(&mut String)) {
    v.note.iter_mut().for_each(&mut change);
    (v.library_cases.iter_mut()).for_each(|c| change(&mut c.description));
}

/// The loads of a line by structure: which of a case's are each one's.
struct Apart<'a> {
    loads: &'a StructureCaseLoads,
    /// Per list of loads, in the order [`Apart::of`] goes through them.
    lists: Vec<Vec<(&'a str, usize)>>,
}

/// The lists of loads at the structures' points in `c`.
fn lists(c: &CaseLoads) -> Vec<&Vec<AttachmentLoad>> {
    let mut out = vec![&c.loads];
    out.extend(c.broken_each.iter().map(|b| &b.loads));
    if let Some(l) = &c.level {
        out.extend([&l.rigid, &l.flexible]);
        out.extend(
            l.rigid_each
                .iter()
                .chain(&l.flexible_each)
                .map(|b| &b.loads),
        );
    }
    out
}

impl<'a> Apart<'a> {
    fn new(loads: &'a StructureCaseLoads) -> Self {
        let sorted = |list: &'a Vec<AttachmentLoad>| {
            let mut out: Vec<(&str, usize)> = (list.iter().enumerate())
                .map(|(k, l)| (l.structure.as_str(), k))
                .collect();
            out.sort_unstable();
            out
        };
        Self {
            loads,
            lists: (loads.library.iter().flat_map(lists)).map(sorted).collect(),
        }
    }

    /// The loads at `structure` alone, in their order. (Where a list has none
    /// of it one of another structure stays: a list with loads and an empty
    /// one are two kinds of load case.)
    fn of(&self, structure: &str) -> StructureCaseLoads {
        let mut next = self.lists.iter();
        let mut mine = |all: &[AttachmentLoad]| -> Vec<AttachmentLoad> {
            let list = next.next().expect("made of the same cases");
            let from = list.partition_point(|(s, _)| *s < structure);
            let here = list[from..].iter().take_while(|(s, _)| *s == structure);
            let mut out: Vec<AttachmentLoad> = here.map(|(_, k)| all[*k].clone()).collect();
            if out.is_empty() {
                out.extend(all.first().cloned());
            }
            out
        };
        let broken =
            |each: &[ohl_loads::BrokenLoads],
             mine: &mut dyn FnMut(&[AttachmentLoad]) -> Vec<AttachmentLoad>| {
                (each.iter())
                    .map(|b| ohl_loads::BrokenLoads {
                        span: b.span,
                        loads: mine(&b.loads),
                    })
                    .collect::<Vec<_>>()
            };
        let library = (self.loads.library.iter())
            .map(|c| {
                // (In the order of [`lists`].)
                let loads = mine(&c.loads);
                let broken_each = broken(&c.broken_each, &mut mine);
                let level = c.level.as_ref().map(|l| {
                    let (rigid, flexible) = (mine(&l.rigid), mine(&l.flexible));
                    let rigid_each = broken(&l.rigid_each, &mut mine);
                    ohl_loads::FlexibleLoads {
                        level: l.level,
                        rigid,
                        flexible,
                        rigid_each,
                        flexible_each: broken(&l.flexible_each, &mut mine),
                        moves: Vec::new(),
                        rigid_structures: Vec::new(),
                        passes: l.passes,
                        elapsed: l.elapsed,
                        failed: l.failed.clone(),
                        full_failed: Vec::new(),
                    }
                });
                CaseLoads {
                    case: c.case.clone(),
                    loads,
                    failed: c.failed.clone(),
                    missing: c.missing_at(structure).cloned().collect(),
                    structure_wind: c.structure_wind,
                    broken_each,
                    notes: c.notes.clone(),
                    unknown_sets: Vec::new(),
                    lifted: Default::default(),
                    own_pull: {
                        let mut own = c.own_pull.clone();
                        own.retain(|s| s == structure);
                        own
                    },
                    broken_slack: c.broken_slack.at(structure),
                    level,
                    parts: Vec::new(),
                }
            })
            .collect();
        StructureCaseLoads {
            library,
            local: self.loads.local,
            library_weather: self.loads.library_weather.clone(),
            library_failed: self.loads.library_failed.clone(),
            library_names: self.loads.library_names.clone(),
            under_sets: (self.loads.under_sets.iter())
                .filter(|(s, _)| s == structure)
                .cloned()
                .collect(),
            strings: self.loads.strings.of(structure),
            other_versions: (self.loads.other_versions.get(structure).cloned())
                .into_iter()
                .collect(),
        }
    }
}

/// How many structures are written at once.
const TOGETHER: usize = 64;

/// The texts of `loads` that its structures have in common.
fn common(loads: &StructureCaseLoads) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |t: String| {
        if t.len() > 40 && !out.contains(&t) {
            out.push(t);
        }
    };
    for c in &loads.library {
        for each in c.each_break() {
            add(each.notes.join("\n"));
            add(crate::not_solved_words(&each));
        }
    }
    for (_, c) in &loads.under_sets {
        add(c.notes.join("\n"));
    }
    // (The longest first: one can stand in another.)
    out.sort_by_key(|t| std::cmp::Reverse(t.len()));
    out
}

/// Writes `wanted` of `line` under its `loads` to `path`, whole or not at
/// all; `head` says the rest, `at` hears of each structure written. None:
/// stopped, the file before stays.
///
/// Expected cost: some milliseconds a structure of a line of a hundred, on
/// all cores (each looks at the whole line for its wires).
pub fn write(
    path: &Path,
    mut head: LineHead,
    line: &LineInputs,
    loads: &StructureCaseLoads,
    wanted: &[Wanted],
    cancel: &CancelToken,
    at: &(dyn Fn(usize) + Sync),
) -> Result<Option<()>, String> {
    let beside = path.with_extension("part");
    let why = |e: std::io::Error| format!("{}: {e}", beside.display());
    head.format = LINE_FILE_FORMAT.into();
    head.version = LINE_FILE_VERSION;
    head.structures = wanted.len();
    head.common = common(loads);
    let text = |x: &dyn Fn() -> serde_json::Result<String>| x().map_err(|e| e.to_string());
    let done = (|| {
        let mut out = BufWriter::new(File::create(&beside).map_err(why)?);
        writeln!(out, "{}", text(&|| serde_json::to_string(&head))?).map_err(why)?;
        let apart = Apart::new(loads);
        let one = |(id, structure_type, file): &Wanted| -> Result<String, String> {
            let mut v = line.place_alone(&apart.of(id), id, &head.line);
            let foundation = v.foundation.take();
            each_text(&mut v, |t| {
                for (k, c) in head.common.iter().enumerate() {
                    if t.contains(c) {
                        *t = t.replace(c, &mark(k));
                    }
                }
            });
            let v = v.at_needed_version();
            let values = text(&|| serde_json::to_string(&v))?;
            let place = PlaceHead {
                structure: id.clone(),
                structure_type: structure_type.clone(),
                file: file.as_ref().ok().cloned(),
                no_file: file.as_ref().err().cloned(),
                foundation,
                cases: v.library_cases.len(),
                loads: print_of(&values, &head.common),
                bytes: values.len() as u64,
            };
            Ok(format!(
                "{}\n{values}\n",
                text(&|| serde_json::to_string(&place))?
            ))
        };
        for (n, some) in wanted.chunks(TOGETHER).enumerate() {
            // (What is looked up in the line is looked up once for all.)
            let made = lookups::indexed(&line.line, None, || {
                let open = lookups::carried();
                crate::in_case_order(some.len(), crate::threads(some.len()), |k| {
                    let one = || one(&some[k]);
                    (!cancel.is_cancelled()).then(|| lookups::carry(open.clone(), one))
                })
            });
            if cancel.is_cancelled() {
                return Ok(None);
            }
            for m in made.into_iter().flatten() {
                out.write_all(m?.as_bytes()).map_err(why)?;
            }
            at((n * TOGETHER + some.len()).min(wanted.len()));
        }
        let file = out.into_inner().map_err(|e| why(e.into_error()))?;
        file.sync_all().map_err(why)?;
        Ok(Some(()))
    })();
    if !matches!(done, Ok(Some(()))) {
        let _ = std::fs::remove_file(&beside);
        return done;
    }
    // (It says itself what they stand on.)
    let _ = std::fs::remove_file(stand_on_path(path));
    std::fs::rename(&beside, path).map_err(|e| format!("{}: {e}", path.display()))?;
    // (It is of the line as it is.)
    let _ = std::fs::remove_file(older_path(path));
    done
}

/// A line file read: what its structures are, their values left in it.
#[derive(Debug, Clone, PartialEq)]
pub struct LineFile {
    /// Where it is.
    pub path: PathBuf,
    /// What holds for all.
    pub head: LineHead,
    /// The structures, in the line's order.
    pub places: Vec<PlaceHead>,
    /// What came of the last choices handed over to the line.
    pub answer: Option<Answer>,
    /// Where the values of each begin.
    from: Vec<u64>,
}

/// Whether `path` is one, by its name.
pub fn is_line_file(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy().ends_with(LINE_FILE_SUFFIX))
}

/// The name of a line file without its ending.
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    (name.strip_suffix(LINE_FILE_SUFFIX).unwrap_or(&name)).to_owned()
}

/// Asked of an old, a damaged or a foreign file: what can be done.
const AGAIN: &str = "open the table from OHL-Design again";

impl LineFile {
    /// Reads `path` but for its structures' values.
    pub fn open(path: &Path) -> Result<Self, String> {
        let why = |e: &str| format!("{}: {e}", path.display());
        let io = |e: std::io::Error| why(&e.to_string());
        let damaged = |at: usize| {
            why(&format!(
                "the file is damaged (at structure {at}): nothing of it is taken; {AGAIN}"
            ))
        };
        let file = File::open(path).map_err(io)?;
        let size = file.metadata().map_err(io)?.len();
        let mut r = BufReader::new(file);
        let mut text = String::new();
        r.read_line(&mut text).map_err(io)?;
        // (Its version first: a newer one can say what this one does not
        // know.)
        let said: serde_json::Value = serde_json::from_str(&text)
            .map_err(|_| why(&format!("not a line's structures, or damaged; {AGAIN}")))?;
        if said["format"] != LINE_FILE_FORMAT {
            return Err(why("not the structures of a line"));
        }
        let version = said["version"].as_u64().unwrap_or(0);
        if version > u64::from(LINE_FILE_VERSION) {
            return Err(why(&format!(
                "version {version} is newer than this program reads ({LINE_FILE_VERSION}): \
                 update it"
            )));
        }
        let head: LineHead = serde_json::from_value(said).map_err(|e| why(&e.to_string()))?;
        let mut places = Vec::with_capacity(head.structures.min(1 << 16));
        let mut from = Vec::with_capacity(places.capacity());
        let mut at = text.len() as u64;
        for k in 0..head.structures {
            text.clear();
            r.read_line(&mut text).map_err(|_| damaged(k + 1))?;
            let place: PlaceHead = serde_json::from_str(&text).map_err(|_| damaged(k + 1))?;
            at += text.len() as u64;
            from.push(at);
            // (And the line's end.)
            let over = place.bytes.checked_add(1).filter(|b| at + b <= size);
            let over = over.ok_or_else(|| damaged(k + 1))?;
            r.seek_relative(over as i64).map_err(io)?;
            at += over;
            places.push(place);
        }
        if at != size {
            return Err(damaged(head.structures));
        }
        let by_now = StandOn::load(path)?;
        let answer = by_now.as_ref().and_then(|n| n.answer.clone());
        if let Some(mut now) = by_now {
            for p in &mut places {
                if let Some(f) = now.structures.remove(&p.structure) {
                    let before = p.foundation.take().unwrap_or_default();
                    p.foundation = Some(PlacedFoundation {
                        surface: before.surface,
                        terrain: before.terrain,
                        ..f
                    });
                }
            }
        }
        Ok(Self {
            path: path.to_path_buf(),
            head,
            places,
            answer,
            from,
        })
    }

    /// The structure `id` (none: it is not in it).
    pub fn find(&self, id: &str) -> Option<usize> {
        self.places.iter().position(|p| p.structure == id)
    }

    /// The line's values at structure `k`, as its line-values file has them
    /// but for the other places of its type. Err: the file is another one by
    /// now, or damaged.
    pub fn values(&self, k: usize) -> Result<PlacedValues, String> {
        let p = &self.places[k];
        let why = |e: &str| format!("{}: {}: {e}", self.path.display(), p.structure);
        let mut file = File::open(&self.path).map_err(|e| why(&e.to_string()))?;
        let read = usize::try_from(p.bytes).map_err(|e| e.to_string());
        let mut bytes = vec![0; read?];
        file.seek(SeekFrom::Start(self.from[k]))
            .and_then(|_| file.read_exact(&mut bytes))
            .map_err(|e| why(&e.to_string()))?;
        let text = String::from_utf8(bytes).ok();
        let text = (text.filter(|t| print_of(t, &self.head.common) == p.loads))
            .ok_or_else(|| why(&format!("written anew meanwhile, or damaged; {AGAIN}")))?;
        let mut v = PlacedValues::parse(&text).map_err(|e| why(&e))?;
        each_text(&mut v, |t| {
            if t.contains('\u{1}') {
                for (k, c) in self.head.common.iter().enumerate() {
                    *t = t.replace(&mark(k), c);
                }
            }
        });
        v.foundation.clone_from(&p.foundation);
        Ok(v.at_needed_version())
    }
}

/// The values at structure `placed` of `path`, a line-values file or one of a
/// whole line.
pub fn values_at(path: &Path, placed: Option<&str>) -> Result<PlacedValues, String> {
    if !is_line_file(path) {
        return PlacedValues::load(path);
    }
    let f = LineFile::open(path)?;
    let id = placed.unwrap_or_default();
    let k = (f.find(id)).ok_or_else(|| format!("{}: no structure {id}", path.display()))?;
    f.values(k)
}
