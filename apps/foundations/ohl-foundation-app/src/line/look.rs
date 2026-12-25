// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! How each structure of a line's table stands now: the files it is made of,
//! found and printed ([`Prints`]), without solving anything. A file is read
//! again only when it was written since; those many structures share are looked
//! at once a round.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use ohl_core::text::fnv1a;
use ohl_foundation_link::check::{Offered, code, offered, parameters_file, plugin_folder};
use ohl_foundation_link::library;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::library::Named;
use ohl_foundation_model::parts;
use ohl_foundation_ui::{Meant, Size, states_on};
use ohl_structure_edit::StructureFile;
use ohl_structure_edit::geometry::{feet_of, geometry_placed};
use ohl_structure_link::line_file::{LineFile, PlaceHead};
use ohl_structure_link::made_cases::{MadeBy, MadeCases};
use ohl_structure_link::placed_loads::typed_file;
use ohl_structure_link::plugin_check;
use ohl_structures::InsulatorLibrary;

use crate::line::kept::{self, Asked, Prints};
use crate::opened::Place;

/// A structure as its files are now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Now {
    /// What a run would be made from.
    pub prints: Prints,
    /// Its foundation's file (outer none: the line names none), or why none
    /// is taken.
    pub foundation: Option<Result<PathBuf, String>>,
    /// Its ground's.
    pub ground: Option<Result<PathBuf, String>>,
    /// How far from it the ground was taken, in words (empty: no ground).
    pub away: String,
    /// Why it cannot be run (none: it can).
    pub not_ready: Option<String>,
    /// What the time of a run depends on.
    pub size: Size,
    /// Its foundation is tied by beams.
    pub frame: bool,
}

/// A foundation read, or why it does not.
type Foundation = Result<Arc<FoundationType>, String>;

/// The print of a foundation, and of its parts where it names entries.
type Print = (String, Option<kept::Named>);

/// What a file says that a row needs.
#[derive(Debug, Clone)]
enum Says {
    /// A structure: its members, its feet, its own load cases; or why it
    /// cannot be solved.
    Structure(Result<(usize, usize, usize), String>),
    Foundation(Foundation),
    /// A foundation that names entries of a library: its text.
    Names(Arc<str>),
    Ground(Result<Arc<GroundProfile>, String>),
    /// Load cases a design code made: how many, by which plugin.
    Made(usize, String),
    Nothing,
}

/// A file as last read.
struct File {
    written: Option<(SystemTime, u64)>,
    print: String,
    says: Says,
}

/// What looks at the files, with what it saw before.
#[derive(Default)]
pub struct Looker {
    files: HashMap<PathBuf, File>,
    /// The foundations that name entries: what they were read from, their
    /// print, what they are.
    named: HashMap<PathBuf, (String, Print, Foundation)>,
    meant: Meant,
    /// This program's own file.
    program: Option<String>,
}

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

fn print(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a(bytes))
}

/// The files of `folder` with one of `extensions` (empty: all), sorted.
fn files_in(folder: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    if folder.is_file() {
        return vec![folder.to_path_buf()];
    }
    let mut out: Vec<PathBuf> = (std::fs::read_dir(folder).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            extensions.is_empty()
                || (extensions.iter()).any(|e| ohl_core::files::has_extension(p, e))
        })
        .collect();
    out.sort();
    out
}

/// One round of looking.
struct Round<'a> {
    of: &'a mut Looker,
    /// The files looked at in this round.
    seen: HashMap<PathBuf, String>,
    /// The folders' prints, the ids found, by what was asked.
    folders: HashMap<Vec<PathBuf>, String>,
    ids: HashMap<(PathBuf, bool, String), Result<PathBuf, String>>,
    checks: HashMap<Vec<PathBuf>, String>,
    builds: HashMap<(String, PathBuf), String>,
    named: HashMap<PathBuf, (Print, Foundation)>,
}

impl Round<'_> {
    /// The print of `path` as it is now, read by `says` where it was written
    /// since; empty: there is none.
    fn file(&mut self, path: &Path, says: impl FnOnce(&[u8]) -> Says) -> String {
        if let Some(p) = self.seen.get(path) {
            return p.clone();
        }
        let written = stamp(path);
        let known = (self.of.files.get(path)).filter(|f| f.written.is_some());
        let now = match known.filter(|f| f.written == written) {
            Some(f) => f.print.clone(),
            None => {
                let bytes = std::fs::read(path).ok();
                let print = bytes.as_deref().map(print).unwrap_or_default();
                let f = File {
                    // (Written while it was read: read again next time.)
                    written: written.filter(|_| written == stamp(path)),
                    print: print.clone(),
                    says: bytes.map_or(Says::Nothing, |b| says(&b)),
                };
                self.of.files.insert(path.to_path_buf(), f);
                print
            }
        };
        self.seen.insert(path.to_path_buf(), now.clone());
        now
    }

    fn says(&self, path: &Path) -> &Says {
        self.of.files.get(path).map_or(&Says::Nothing, |f| &f.says)
    }

    /// The print of the foundation in `f` and what it is, with the entries it
    /// names: another value in one of those is another foundation, a change of
    /// any other entry is none.
    fn foundation(&mut self, f: &Path) -> (Print, Foundation) {
        let own = self.file(f, foundation_says);
        let text = match self.says(f) {
            Says::Foundation(read) => return ((own, None), read.clone()),
            Says::Names(text) => text.clone(),
            _ => return ((own, None), Err("not to be read".into())),
        };
        if let Some(n) = self.named.get(f) {
            return n.clone();
        }
        let files = library::files(&library::folders_of(f), &text);
        let mut from = own.clone();
        for l in &files {
            from += &format!("\n{} {:?}", l.display(), stamp(l));
        }
        let known = (self.of.named.get(f)).filter(|n| n.0 == from);
        let now = match known {
            Some((_, print, read)) => (print.clone(), read.clone()),
            None => {
                let parts = library::read_files(&files);
                let all = format!("{text}\n{}", parts::state(&text, &parts));
                let read = FoundationType::parse_with(&text, &parts).map(Arc::new);
                let entries = (parts::states(&text, &parts).into_iter())
                    .map(|(name, says)| (name, print(says.as_bytes())))
                    .collect();
                let named = kept::Named { file: own, entries };
                let now = ((print(all.as_bytes()), Some(named)), read);
                let kept = (from, now.0.clone(), now.1.clone());
                self.of.named.insert(f.to_path_buf(), kept);
                now
            }
        };
        self.named.insert(f.to_path_buf(), now.clone());
        now
    }

    /// The print of all files in `folders`.
    fn folders(&mut self, folders: Vec<(PathBuf, &[&str])>) -> String {
        let key: Vec<PathBuf> = folders.iter().map(|(f, _)| f.clone()).collect();
        if let Some(p) = self.folders.get(&key) {
            return p.clone();
        }
        let mut all = String::new();
        for (folder, extensions) in &folders {
            for f in files_in(folder, extensions) {
                let name = f.file_name().unwrap_or_default().to_string_lossy();
                all += &format!("{name} {}\n", self.file(&f, |_| Says::Nothing));
            }
        }
        let p = print(all.as_bytes());
        self.folders.insert(key, p.clone());
        p
    }

    /// The file of the foundation (`ground`: of the ground) with the id `id`.
    fn meant(&mut self, dir: &Path, ground: bool, id: &str) -> Result<PathBuf, String> {
        let meant = &mut self.of.meant;
        (self.ids)
            .entry((dir.to_path_buf(), ground, id.to_owned()))
            .or_insert_with(|| match ground {
                true => meant.ground(dir, id),
                false => meant.foundation(dir, id),
            })
            .clone()
    }

    /// The print of the design code `asked` as `folders` give it.
    fn check(&mut self, asked: &str, folders: &[PathBuf]) -> String {
        if let Some(p) = self.checks.get(folders) {
            return p.clone();
        }
        let plugin = asked.split('/').next().unwrap_or(asked);
        let beside: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
        let program = plugin_folder(plugin, &beside).and_then(|d| code(&d));
        let p = match program {
            None => String::new(),
            Some(program) => {
                let code = self.file(&program, |_| Says::Nothing);
                let parameters = parameters_file(plugin, &beside)
                    .map(|f| self.file(&f, |_| Says::Nothing))
                    .unwrap_or_default();
                print(format!("{code} {parameters}").as_bytes())
            }
        };
        self.checks.insert(folders.to_vec(), p.clone());
        p
    }

    /// The build of the plugin `by` that made load cases for a structure in
    /// `dir`, looked for as a run does: its cases are refused where another
    /// one is there now (2026-12-24: a result stayed current).
    ///
    /// Expected cost: every file of its folder hashed, some ms per MB, once a
    /// round.
    fn build(&mut self, by: &str, dir: &Path) -> String {
        (self.builds)
            .entry((by.to_owned(), dir.to_path_buf()))
            .or_insert_with(|| match MadeBy::found_beside(by, &[dir]) {
                Ok(m) => format!("{} {}", m.version, m.hash),
                Err(_) => String::new(),
            })
            .clone()
    }
}

/// The place `p` of `file` as a structure opened on its own.
pub fn place_of(file: &LineFile, p: &PlaceHead) -> Option<Place> {
    Some(Place {
        file: p.file.clone()?,
        placed: Some(p.structure.clone()),
        line_values: Some(file.path.clone()),
        insulators: file.head.insulators.clone(),
        sections: file.head.sections.clone(),
    })
}

/// Where the plugins are looked for: beside the foundation, then beside the
/// structure, as the panel does.
pub fn plugin_folders(foundation: &Path, place: &Place) -> Vec<PathBuf> {
    let mut out = vec![foundation.parent().unwrap_or(place.dir()).to_path_buf()];
    if out[0] != place.dir() {
        out.push(place.dir().to_path_buf());
    }
    out
}

fn structure_says(path: &Path) -> Says {
    let read = || {
        let f = StructureFile::open(path)?;
        let t = f.structure();
        if !t.detail().is_design() {
            return Err(
                "the structure needs level 3: a cross-section on every member, supports \
                 (OHL-Structure)"
                    .to_owned(),
            );
        }
        let g = geometry_placed(t, &InsulatorLibrary::default(), None, &BTreeMap::new());
        let own = ohl_structure_loads::StructureLoadCases::from_structure(t).map_or(0, |c| c.len());
        Ok((g.members.len(), feet_of(t, &g).len(), own))
    };
    Says::Structure(read())
}

fn foundation_says(bytes: &[u8]) -> Says {
    match std::str::from_utf8(bytes) {
        Ok(t) if !parts::named(t).is_empty() => Says::Names(t.into()),
        _ => Says::Foundation(text_says(bytes, FoundationType::parse)),
    }
}

fn text_says<T>(bytes: &[u8], parse: impl Fn(&str) -> Result<T, String>) -> Result<Arc<T>, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    parse(text).map(Arc::new)
}

impl Looker {
    /// The design codes the plugins found for the structures of `file` give,
    /// and what went wrong.
    ///
    /// Expected cost: each plugin's code compiled once per program.
    pub fn norms(&mut self, file: &LineFile) -> (Vec<Offered>, Vec<String>) {
        let mut folders: Vec<PathBuf> = Vec::new();
        for p in &file.places {
            let Some(dir) = p.file.as_deref().and_then(Path::parent) else {
                continue;
            };
            if !folders.iter().any(|f| f == dir) {
                folders.extend([dir.join("Foundations"), dir.to_path_buf()]);
            }
        }
        let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
        offered(&folders)
    }

    /// The foundations and the grounds beside the structures of `file`, each
    /// that one file alone says it is.
    pub fn offered(&mut self, file: &LineFile) -> [Vec<Named>; 2] {
        let dir = file.path.parent().unwrap_or(Path::new("."));
        self.meant.offered(dir)
    }

    /// Every structure of `file` as its files are now; `asked` is what a run
    /// would be asked.
    ///
    /// Expected cost: a look at each file's date, some 10 µs each; the files
    /// written since are read.
    pub fn look(&mut self, file: &LineFile, asked: &Asked) -> Vec<Now> {
        self.look_at(file, 0..file.places.len(), asked)
    }

    /// Structures `which` of `file` as [`Self::look`] sees them.
    pub fn look_at(
        &mut self,
        file: &LineFile,
        which: std::ops::Range<usize>,
        asked: &Asked,
    ) -> Vec<Now> {
        let program = (self.program)
            .get_or_insert_with(|| {
                let me = std::env::current_exe().and_then(std::fs::read);
                // (Not to be read: its version, then.)
                me.map_or_else(|_| crate::VERSION.to_owned(), |b| print(&b))
            })
            .clone();
        let mut round = Round {
            of: self,
            seen: HashMap::new(),
            folders: HashMap::new(),
            ids: HashMap::new(),
            checks: HashMap::new(),
            builds: HashMap::new(),
            named: HashMap::new(),
        };
        (file.places[which].iter())
            .map(|p| {
                let mut now = round.row(file, p, asked);
                now.prints.program.clone_from(&program);
                now
            })
            .collect()
    }
}

impl Round<'_> {
    fn row(&mut self, file: &LineFile, p: &PlaceHead, asked: &Asked) -> Now {
        let mut now = Now::default();
        let Some(place) = place_of(file, p) else {
            now.not_ready = Some(
                p.no_file
                    .clone()
                    .unwrap_or("it has no structure file".into()),
            );
            return now;
        };
        let dir = place.dir().to_path_buf();
        // The structure and its loads.
        now.prints.structure = self.file(&place.file, |_| structure_says(&place.file));
        let typed = self.file(&typed_file(&place.file, Some(&p.structure)), |_| {
            Says::Nothing
        });
        let made_at = MadeCases::file_of(&place.file, &p.structure);
        let made = self.file(&made_at, |_| {
            let cases = MadeCases::of_placed(&place.file, &p.structure)
                .ok()
                .flatten();
            cases.map_or(Says::Made(0, String::new()), |m| {
                Says::Made(m.cases.len(), m.made_by.plugin)
            })
        });
        let build = match self.says(&made_at) {
            Says::Made(_, by) if !made.is_empty() => self.build(&by.clone(), &dir),
            _ => String::new(),
        };
        now.prints.loads = print(format!("{} {typed} {made} {build}", p.loads).as_bytes());
        // (Their plugins' parameters are among the plugins' folder beside.)
        now.prints.libraries = self.folders(vec![
            (dir.clone(), &["ohlsec", "ohli", "ohlp", "ohlfe", "ohlb"]),
            (dir.join(ohl_structures::bolts::BOLTS_FOLDER), &["ohlb"]),
            (
                (place.insulators.clone()).unwrap_or_else(|| dir.join("Insulators")),
                &["ohli"],
            ),
            (
                (place.sections.clone()).unwrap_or_else(|| dir.join("Sections")),
                &["ohlsec"],
            ),
            (dir.join(plugin_check::BESIDE), &["toml"]),
        ]);
        let (mut own, mut feet) = (0, 0);
        match self.says(&place.file) {
            Says::Structure(Ok((members, f, cases))) => {
                (now.size.members, feet, own) = (*members, *f, *cases);
            }
            Says::Structure(Err(e)) => now.not_ready = Some(e.clone()),
            _ => now.not_ready = Some(format!("{}: not to be read", place.file.display())),
        }
        (now.size.cases, now.size.again) = match self.says(&made_at) {
            Says::Made(n, _) if !made.is_empty() => (*n, true),
            _ => (p.cases + own, false),
        };
        if now.size.cases == 0 {
            now.not_ready
                .get_or_insert("it has no load case: make them in OHL-Structure".into());
        }
        // What it stands on.
        let stands = p.foundation.clone().unwrap_or_default();
        now.prints.place = {
            let at = (stands.at, &stands.crs, stands.right_deg, &stands.surface);
            // (Only the slope as a whole reads the terrain round it.)
            let round = stands.terrain.as_ref().filter(|_| asked.slope);
            let round = round.map_or(String::new(), |t| t.print().to_string());
            print(format!("{at:?}{round}").as_bytes())
        };
        let (mut foundation, mut ground) = (None, None);
        match &stands.foundation_type {
            None => {
                now.not_ready
                    .get_or_insert("the line names no foundation for it (OHL-Design)".into());
            }
            Some(id) => {
                let found = self.meant(&dir, false, id);
                match &found {
                    Err(e) => {
                        now.not_ready.get_or_insert(e.clone());
                    }
                    Ok(f) => {
                        let (print, read) = self.foundation(f);
                        (now.prints.foundation, now.prints.named) = print;
                        match read {
                            Ok(f) => foundation = Some(f),
                            Err(e) => {
                                (now.not_ready)
                                    .get_or_insert(format!("foundation {id} does not read: {e}"));
                            }
                        }
                        if let Some(asked) = &asked.norm {
                            let folders = plugin_folders(f, &place);
                            now.prints.check = self.check(asked, &folders);
                        }
                    }
                }
                now.foundation = Some(found);
            }
        }
        match &stands.ground {
            None => {
                now.not_ready
                    .get_or_insert("the line names no ground for it (OHL-Design)".into());
            }
            Some(id) => {
                let found = self.meant(&dir, true, id);
                match &found {
                    Err(e) => {
                        now.not_ready.get_or_insert(e.clone());
                    }
                    Ok(f) => {
                        now.prints.ground =
                            self.file(f, |b| Says::Ground(text_says(b, GroundProfile::parse)));
                        match self.says(f) {
                            Says::Ground(Ok(g)) => ground = Some(g.clone()),
                            Says::Ground(Err(e)) => {
                                (now.not_ready)
                                    .get_or_insert(format!("ground {id} does not read: {e}"));
                            }
                            _ => {}
                        }
                    }
                }
                now.ground = Some(found);
            }
        }
        if let Some(g) = &ground {
            now.away = match g.distance_to(stands.at, stands.crs.as_deref()) {
                Ok(d) => format!("{d:.1} m"),
                Err(e) => e,
            };
        }
        now.frame = foundation.as_ref().is_some_and(|f| f.frame.is_some());
        if asked.feet_give {
            now.size.states = states_on(foundation.as_deref(), ground.as_deref(), feet, false);
        }
        if let (true, Some(f), Some(g)) = (asked.slope, &foundation, &ground) {
            let g = ohl_foundation_link::on_line(g, Some(&stands));
            now.size = now.size.with_slope(f, &g, feet);
        }
        now
    }
}
