// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The structure whose foundation is worked on, as its files say it: read,
//! never written. The structure file, its libraries, the line's values at its
//! place, the load cases a design code's plugin made for it and the values
//! typed over its load table are read on a thread of their own, and again
//! whenever one of them changes; the loads are worked out by the function
//! OHL-Structure uses ([`PlacedLoads::of`]).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_foundation_ui::{ChoiceAt, Loads, OfLine, Profiles, Size, Structure, profiles};
use ohl_structure_edit::{Geometry, StructureFile};
use ohl_structure_link::line_file;
use ohl_structure_link::made_cases::{self, MadeCases};
use ohl_structure_link::placed_loads::{LoadsFrom, PlacedLoads, typed_values};
use ohl_structure_link::{JointOptions, SectionLibrary, plugin_check};
use ohl_structure_loads::{
    LineValues, PlacedValues, foundation_choice_path, made_cases_path, overrides_path,
};
use ohl_structures::{InsulatorLibrary, PoleRef, StructureType};

/// How often the files are looked at.
pub const LOOK: Duration = Duration::from_millis(500);

/// The files with a structure's libraries: cross-sections, insulator
/// assemblies, poles, models, bolts.
const LIBRARIES: [&str; 5] = ["ohlsec", "ohli", "ohlp", "ohlfe", "ohlb"];

/// What the program is opened with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    /// The structure file.
    pub file: PathBuf,
    /// The placed structure (none: the structure on its own).
    pub placed: Option<String>,
    /// The line's values at its place.
    pub line_values: Option<PathBuf>,
    /// The folder of the insulator assemblies (none: beside the file).
    pub insulators: Option<PathBuf>,
    /// The cross-section library (none: `Sections` beside the file).
    pub sections: Option<PathBuf>,
}

impl Place {
    /// The structure's folder.
    pub fn dir(&self) -> &Path {
        (self.file.parent())
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    }

    /// Whether its values stand in the file of a whole line.
    pub fn of_a_table(&self) -> bool {
        (self.line_values.as_deref()).is_some_and(line_file::is_line_file)
    }

    fn insulator_folders(&self) -> Vec<PathBuf> {
        match &self.insulators {
            Some(d) => vec![d.clone()],
            None => vec![self.dir().to_path_buf(), self.dir().join("Insulators")],
        }
    }

    fn section_path(&self) -> PathBuf {
        (self.sections.clone()).unwrap_or_else(|| self.dir().join("Sections"))
    }

    /// When the files a structure is read from were written, as a number.
    fn written(&self) -> u64 {
        let mut h = DefaultHasher::new();
        let mut one = |p: &Path| {
            let m = std::fs::metadata(p).ok();
            let at: Option<SystemTime> = m.as_ref().and_then(|m| m.modified().ok());
            (p, m.map(|m| m.len()), at).hash(&mut h);
        };
        one(&self.file);
        one(&overrides_path(&self.file, self.placed.as_deref()));
        if let Some(p) = &self.placed {
            one(&made_cases_path(&self.file, p));
        }
        if let Some(v) = &self.line_values {
            one(v);
        }
        let mut folders = self.insulator_folders();
        folders.extend([
            self.dir().to_path_buf(),
            self.section_path(),
            self.dir().join(ohl_structures::bolts::BOLTS_FOLDER),
            self.dir().join(plugin_check::BESIDE),
        ]);
        folders.sort();
        folders.dedup();
        for f in &folders {
            if f.is_file() {
                one(f);
                continue;
            }
            // (The parameters of the plugin that made the load cases.)
            let any = f.ends_with(plugin_check::BESIDE);
            let mut files: Vec<PathBuf> = (std::fs::read_dir(f).into_iter().flatten().flatten())
                .map(|e| e.path())
                .filter(|p| {
                    any || LIBRARIES
                        .iter()
                        .any(|l| ohl_core::files::has_extension(p, l))
                })
                .collect();
            files.sort();
            files.iter().for_each(|p| one(p));
        }
        h.finish()
    }
}

/// What a reading starts from: how the structure stood before it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Stood {
    /// The extension it stands on.
    shown: Option<String>,
    /// The line's, as last read (none: it said nothing yet).
    of_line: Option<Option<String>>,
}

/// Everything read.
pub struct Read {
    pub structure: Arc<StructureType>,
    text: String,
    sections: SectionLibrary,
    pub geometry: Geometry,
    /// The line's values at its place.
    pub line: Option<PlacedValues>,
    made: Option<MadeCases>,
    pub loads: PlacedLoads,
    /// The values typed over the load table.
    typed: usize,
    stood: Stood,
    /// Why it cannot be solved as it is.
    not_ready: Option<String>,
    /// What did not read and is not needed to see the structure.
    pub problems: Vec<String>,
    /// The profiles of its legs at its feet, and those of its library.
    profiles: Profiles,
    /// The files that give the loads, as a number.
    says: u64,
}

/// `path`'s text, empty where there is none.
fn text_of(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The libraries a structure is read with: one reading for all structures
/// beside them.
pub struct Libraries {
    insulators: InsulatorLibrary,
    sections: SectionLibrary,
    /// What did not read of the insulators, and of the cross-sections.
    problems: Vec<String>,
    not_ready: Option<String>,
}

impl Libraries {
    /// Those of `place`.
    pub fn of(place: &Place) -> Self {
        let mut problems = Vec::new();
        let mut insulators = InsulatorLibrary::default();
        for d in place.insulator_folders().iter().filter(|d| d.is_dir()) {
            match InsulatorLibrary::load_dir(d) {
                Ok(lib) => {
                    for a in lib.iter() {
                        let p = lib.path(&a.id).map(Path::to_path_buf).unwrap_or_default();
                        let _ = insulators.insert(&p, a.clone());
                    }
                }
                Err(e) => problems.push(format!("The insulators: {e}")),
            }
        }
        let mut not_ready = None;
        let sections =
            ohl_structure_link::section_library(&place.section_path()).unwrap_or_else(|e| {
                not_ready = Some(format!("The cross-section library does not read: {e}"));
                SectionLibrary::default()
            });
        Self {
            insulators,
            sections,
            problems,
            not_ready,
        }
    }
}

fn read(place: &Place, stood: Stood, libraries: u64) -> Result<Read, String> {
    let line = match &place.line_values {
        None => Ok(None),
        Some(p) if !p.exists() => Err(format!("OHL-Design has not written {} yet", p.display())),
        Some(p) => line_file::values_at(p, place.placed.as_deref()).map(Some),
    };
    read_with(place, stood, libraries, &Libraries::of(place), line)
}

/// Structure `place` of a line's table with its values `line`, read once to
/// be run.
pub fn read_once(place: &Place, with: &Libraries, line: PlacedValues) -> Result<Read, String> {
    read_with(place, Stood::default(), 0, with, Ok(Some(line)))
}

fn read_with(
    place: &Place,
    stood: Stood,
    libraries: u64,
    with: &Libraries,
    line: Result<Option<PlacedValues>, String>,
) -> Result<Read, String> {
    let f = StructureFile::open(&place.file)?;
    let (t, text) = (f.structure_arc(), f.text());
    let (insulators, sections) = (&with.insulators, &with.sections);
    let problems = with.problems.clone();
    let mut not_ready = with.not_ready.clone();
    let line = line.unwrap_or_else(|e| {
        not_ready = Some(e);
        None
    });
    let nothing = |v: &PlacedValues| v.wire_ends.is_empty() && v.values.values.is_empty();
    // The extension of the line taken when it says one first and whenever it
    // says another one; one chosen here stays as long as the line's does.
    let mut stood = stood;
    if let Some(v) = line
        .as_ref()
        .filter(|v| v.extension.is_some() || !nothing(v))
        && stood.of_line.as_ref() != Some(&v.extension)
    {
        stood = Stood {
            shown: v.extension.clone(),
            of_line: Some(v.extension.clone()),
        };
    }
    stood.shown = stood.shown.filter(|n| t.extension(n).is_some());
    if let Some(v) = line.as_ref().filter(|v| nothing(v)) {
        let why = (v.note.as_deref()).unwrap_or("OHL-Design has written none yet");
        let why = why.strip_prefix("no values from the line: ").unwrap_or(why);
        not_ready = Some(format!("No values from the line: {why}"));
    }
    let made_path = (place.placed.as_deref()).map(|p| made_cases_path(&place.file, p));
    let made = match &made_path {
        None => None,
        Some(p) => MadeCases::load(p).unwrap_or_else(|e| {
            not_ready = Some(e);
            None
        }),
    };
    let typed_path = overrides_path(&place.file, place.placed.as_deref());
    let typed = typed_values(&place.file, place.placed.as_deref()).unwrap_or_else(|e| {
        not_ready = Some(e);
        Vec::new()
    });
    let mut current = true;
    if let Some(m) = &made {
        let why = match &line {
            None => Err("they need the line's values at this place".to_owned()),
            Some(v) => made_cases::sent(&t, place.dir(), sections, v, stood.shown.as_deref())
                .and_then(|s| made_cases::with_parameters(s, Some(place.dir()), &m.made_by.plugin))
                .map(|now| m.is_of(&now)),
        };
        let why = match why {
            Ok(true) => None,
            Ok(false) => Some(
                "they were made from another state of the line, the structure or the plugin's \
                 parameters"
                    .to_owned(),
            ),
            Err(e) => Some(e),
        };
        if let Some(why) = why {
            current = false;
            not_ready.get_or_insert(format!(
                "Make the load cases again, in OHL-Structure: {why}"
            ));
        }
    }
    let none = LineValues::default();
    let loads = PlacedLoads::of(&LoadsFrom {
        structure: &t,
        text: &text,
        dir: Some(place.dir()),
        sections,
        line: line.as_ref().map_or(&none, |v| &v.values),
        info: line.as_ref(),
        made: made.as_ref(),
        made_is_current: current,
        typed: &typed,
    });
    let legs = line.as_ref().map(|v| v.legs.clone()).unwrap_or_default();
    let geometry = ohl_structure_edit::geometry::geometry_placed(
        &t,
        insulators,
        stood.shown.as_deref(),
        &legs,
    );
    let cases = made.as_ref().map(|m| m.cases.len());
    if !t.detail().is_design() {
        not_ready = Some(
            "The structure needs level 3: a cross-section on every member, supports \
             (OHL-Structure)"
                .into(),
        );
    } else if cases.unwrap_or(loads.table.cases().len()) == 0 {
        not_ready
            .get_or_insert("The structure has no load case: make them in OHL-Structure".into());
    }
    let feet = feet_of(&t, &geometry);
    let profiles = profiles(&text, sections, stood.shown.as_deref(), &legs, &feet);
    let mut h = DefaultHasher::new();
    (&text, libraries, text_of(&typed_path)).hash(&mut h);
    made_path.map(|p| text_of(&p)).hash(&mut h);
    (&stood.shown, &not_ready).hash(&mut h);
    Ok(Read {
        structure: t,
        text,
        sections: sections.clone(),
        geometry,
        line,
        made,
        loads,
        typed: typed.len(),
        stood,
        not_ready,
        problems,
        profiles,
        says: h.finish(),
    })
}

/// A reading going on: the files' times it is of, and how the structure
/// stood when it was asked for.
struct Reading {
    of: u64,
    asked: Stood,
    rx: Receiver<Result<Read, String>>,
}

/// The structure opened.
pub struct Opened {
    pub place: Place,
    read: Option<Read>,
    /// Why it does not read as it is on the disk now.
    pub error: Option<String>,
    /// Another one whenever a run would find something else.
    says: u64,
    /// Another one with every reading (what is drawn follows).
    pub stamp: u64,
    reading: Option<Reading>,
    /// The files' times last read, and when they were looked at.
    seen: Option<u64>,
    looked: Option<Instant>,
    stood: Stood,
    /// The joint options (level 4).
    pub options: JointOptions,
}

impl Opened {
    /// `place`, to be read at the next [`Opened::follow`].
    pub fn new(place: Place) -> Self {
        Self {
            place,
            read: None,
            error: None,
            says: 0,
            stamp: 0,
            reading: None,
            seen: None,
            looked: None,
            stood: Stood::default(),
            options: JointOptions::default(),
        }
    }

    /// What was read last (none: nothing yet).
    pub fn read(&self) -> Option<&Read> {
        self.read.as_ref()
    }

    /// Whether the files are being read.
    pub fn is_reading(&self) -> bool {
        self.reading.is_some() || self.looked.is_none()
    }

    /// Each frame: the files looked at, read again when one was written, and
    /// what was read taken. What changed for the loads, in words.
    pub fn follow(&mut self, ctx: &egui::Context) -> Option<String> {
        let said = self.take();
        ctx.request_repaint_after(LOOK);
        if self.reading.is_some() || self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return said;
        }
        self.looked = Some(Instant::now());
        let of = self.place.written();
        if self.seen != Some(of) {
            self.start(of, ctx);
        }
        said
    }

    fn start(&mut self, of: u64, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (place, stood, ctx) = (self.place.clone(), self.stood.clone(), ctx.clone());
        let libraries = library_text(&self.place);
        std::thread::spawn(move || {
            let _ = tx.send(read(&place, stood, libraries));
            ctx.request_repaint();
        });
        self.reading = Some(Reading {
            of,
            asked: self.stood.clone(),
            rx,
        });
    }

    fn take(&mut self) -> Option<String> {
        let r = self.reading.as_ref()?;
        let now = match r.rx.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("reading its files stopped".into()),
            Ok(now) => now,
        };
        self.seen = Some(r.of);
        let chosen = r.asked != self.stood;
        self.reading = None;
        let now = match now {
            Ok(now) => now,
            Err(e) => {
                // (What was read before stays to look at; it cannot be run.)
                self.error = Some(e);
                return None;
            }
        };
        let before = self.read.as_ref();
        let same = self.error.take().is_none()
            && before.is_some_and(|b| {
                b.says == now.says
                    && match (&b.line, &now.line) {
                        (Some(b), Some(n)) => b.same_loads(n),
                        (b, n) => b.is_none() && n.is_none(),
                    }
            });
        let said = before.filter(|_| !same).map(|b| match () {
            () if b.text != now.text => "The structure was changed: read again",
            () if b.stood.shown != now.stood.shown => {
                "The line has the structure on another extension: it stands so here too"
            }
            () => "The loads of the structure were changed: read again",
        });
        if !same {
            self.says += 1;
        }
        self.stamp += 1;
        // (One chosen while the files were read is read again.)
        if chosen {
            self.seen = None;
            self.looked = None;
        } else {
            self.stood = now.stood.clone();
        }
        self.read = Some(now);
        said.map(str::to_owned)
    }

    /// The extension it stands on.
    pub fn extension(&self) -> Option<&str> {
        self.stood.shown.as_deref()
    }

    /// Stands it on `extension` (a structure on its own; none: as written).
    pub fn stand_on(&mut self, extension: Option<String>) {
        if self.stood.shown != extension {
            self.stood.shown = extension;
            (self.seen, self.looked) = (None, None);
        }
    }

    /// Its name: "type-02 at T2".
    pub fn title(&self) -> String {
        let id = (self.read.as_ref()).map_or_else(
            || {
                let name = self.place.file.file_stem().unwrap_or_default();
                name.to_string_lossy().into_owned()
            },
            |r| r.structure.id.clone(),
        );
        match &self.place.placed {
            Some(p) => format!("{id} at {p}"),
            None => id,
        }
    }

    /// Why it cannot be run (none: it can).
    pub fn not_ready(&self) -> Option<String> {
        if let Some(e) = &self.error {
            return Some(format!("The structure does not read now: {e}"));
        }
        // (Files written since are read first: never a run on what was.)
        if self.is_reading() {
            return Some("The structure is being read".into());
        }
        self.read.as_ref()?.not_ready.clone()
    }

    /// A number that changes whenever a run would find something else.
    pub fn key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        (self.says, format!("{:?}", self.options), &self.error).hash(&mut h);
        h.finish()
    }

    /// Its feet, m.
    pub fn feet(&self) -> Vec<[f64; 3]> {
        (self.read.as_ref()).map_or(Vec::new(), |r| feet_of(&r.structure, &r.geometry))
    }

    /// The profiles of its legs at them, and those of its library.
    pub fn profiles(&self) -> &Profiles {
        static NONE: Profiles = Profiles {
            legs: Vec::new(),
            sections: std::collections::BTreeMap::new(),
        };
        self.read.as_ref().map_or(&NONE, |r| &r.profiles)
    }

    /// The diameter of its pole where it leaves the ground, m.
    pub fn pole(&self) -> Option<f64> {
        let t = &self.read.as_ref()?.structure;
        match t.pole.as_ref()? {
            PoleRef::Inline(p) => p.diameter_at(t.foot_level()),
            PoleRef::File(_) => None,
        }
    }

    /// What the time of a run depends on.
    pub fn size(&self) -> Size {
        let r = self.read.as_ref();
        Size {
            members: r.map_or(0, |r| r.geometry.members.len()),
            cases: r.map_or(0, Read::cases),
            twice: self.options != JointOptions::default(),
            again: r.is_some_and(|r| r.made.is_some()),
            states: 0,
        }
    }

    /// Its load cases in words, and what makes them less than what a check
    /// asks for.
    pub fn loads_words(&self) -> (String, String) {
        let Some(r) = &self.read else {
            return Default::default();
        };
        let cases = r.cases();
        let Some(m) = &r.made else {
            return (
                format!("{cases} load cases of its load table"),
                String::new(),
            );
        };
        let others = r.loads.table.cases().len().saturating_sub(cases);
        let warning = if others > 0 || r.typed > 0 {
            format!(
                "Only the made load cases load the foundation: {others} other load cases of the \
                 load table and values typed by hand do not"
            )
        } else {
            String::new()
        };
        (format!("{cases} load cases by {}", m.made_by.code), warning)
    }

    /// The measured movements of its feet it is solved with, in words (empty:
    /// none).
    pub fn moved(&self) -> String {
        (self.read.as_ref())
            .and_then(|r| r.line.as_ref()?.feet.as_ref())
            .map(|f| f.words())
            .unwrap_or_default()
    }

    /// What the line says it stands on.
    pub fn of_line(&self) -> Option<OfLine> {
        let f = self.read.as_ref()?.line.as_ref()?.foundation.as_ref()?;
        Some(f.into())
    }

    /// Where what is chosen for it goes.
    pub fn choice(&self) -> ChoiceAt {
        let p = &self.place;
        let line = self.read.as_ref().and_then(|r| r.line.as_ref());
        let said = line.is_some_and(|v| !(v.wire_ends.is_empty() && v.values.values.is_empty()));
        ChoiceAt {
            file: foundation_choice_path(&p.file, p.placed.as_deref()),
            placed: p.placed.clone(),
            why_not: if p.of_a_table() {
                Some(
                    "Opened from the table of the line: what it stands on is chosen in \
                     OHL-Design, or after Open in OHL-Foundations there"
                        .to_owned(),
                )
            } else {
                (p.placed.is_some() && !said)
                    .then(|| "The line's values are not there yet".to_owned())
            },
        }
    }

    /// The structure as it was read last, to be solved on a thread.
    pub fn taken(&self) -> Option<Structure> {
        Some((self.read.as_ref()?).taken(self.place.dir(), self.options))
    }
}

impl Read {
    /// The structure to be solved on a thread; `dir`: its folder.
    pub fn taken(&self, dir: &Path, options: JointOptions) -> Structure {
        let r = self;
        let extension = r.stood.shown.clone();
        let line = r.line.clone().map(Box::new);
        Structure {
            text: r.text.clone(),
            dir: Some(dir.to_path_buf()),
            sections: r.sections.clone(),
            loads: match (&r.made, line) {
                (Some(cases), Some(mut line)) => {
                    // (On the extension shown, as OHL-Structure solves it.)
                    line.extension.clone_from(&extension);
                    Loads::Made {
                        cases: Box::new(cases.clone()),
                        line,
                    }
                }
                (_, line) => Loads::Table {
                    table: r.loads.table.clone(),
                    recipes: r.loads.run_recipes.clone(),
                    line,
                },
            },
            extension,
            options,
        }
    }

    /// The profiles of its legs at its feet, and those of its library.
    pub fn profiles(&self) -> &Profiles {
        &self.profiles
    }

    /// Why it cannot be solved as it is.
    pub fn not_ready(&self) -> Option<&str> {
        self.not_ready.as_deref()
    }

    /// The load cases that load the foundation.
    fn cases(&self) -> usize {
        (self.made.as_ref()).map_or_else(|| self.loads.table.cases().len(), |m| m.cases.len())
    }
}

/// The feet of `t` as it is drawn, m.
pub fn feet_of(t: &StructureType, geometry: &Geometry) -> Vec<[f64; 3]> {
    if t.pole.is_some() || t.kind == ohl_structures::structures::StructureKind::Pole {
        return vec![[0.0, 0.0, t.foot_level()]];
    }
    (geometry.joints.iter())
        .filter(|j| j.2)
        .map(|j| j.1)
        .collect()
}

/// The library files as a number: their times, without the structure's own
/// and the line's, which are compared by what they say.
fn library_text(place: &Place) -> u64 {
    Place {
        file: place.dir().join("-"),
        placed: None,
        line_values: None,
        ..place.clone()
    }
    .written()
}
