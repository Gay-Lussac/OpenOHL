// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The panel.

use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui;
use ohl_foundation_calc::report::LoadCases;
use ohl_foundation_calc::{hold, sections};
use ohl_foundation_link::FootMovements;
use ohl_foundation_link::check::{Checked, Offered, Outcome, code, offered, parameters_file};
use ohl_foundation_link::open::{Lack, clipped};
use ohl_foundation_link::stands::{CREEP, MOST_CHANGED, MemberChange, OnGiving, short_state};
use ohl_foundation_link::steel::SteelInside;
use ohl_foundation_model::foundation::FoundationType;
use ohl_foundation_model::ground::GroundProfile;
use ohl_foundation_model::inside::{Profiles, What};
use ohl_foundation_model::loads::SupportLoads;
use ohl_render::Scene;
use ohl_structure_loads::PlacedTerrain;
use ohl_ui::messages::{error_label, ok_color};
use ohl_ui::rows::{Cells, Table};
use ohl_ui::tool_window;

use crate::barring::Barring;
use crate::choose::ChoiceAt;
use crate::copying::START_FROM_A_COPY;
use crate::edit::Wants;
use crate::files::{Chosen, FOUNDATIONS, GROUNDS, MOVEMENTS, Settings, name, written};
use crate::forms::NEW;
use crate::lie::{Lie, lowest};
use crate::notes::{self, Words};
use crate::of_line::{Followed, OfLine};
use crate::pages::{Aside, Ask, Page, Then, Which};
use crate::picked::Picked;
use crate::results::{Row, Shown};
use crate::scene::{Drawn, Marked, scene};
use crate::times::{Size, about};
use crate::work::{Ended, Longest, Question, Run, Structure, refused};

/// Its title.
pub const TITLE: &str = "Foundation";

/// Its page and section of the user guide.
pub const GUIDE: (&str, &str) = ("user-guide/foundations-app", "foundation");

/// Its section on the slope as a whole.
pub const SLOPE_GUIDE: (&str, &str) = ("user-guide/foundations-app", "the-slope-as-a-whole");

/// Its section on feet that give.
pub const GIVING_GUIDE: (&str, &str) = ("user-guide/foundations-app", "feet-that-give");

const INTRO: &str = "Calculates the foundation this structure stands on under its load cases, and \
     checks it with a design code. Pick or make the foundation and the ground, then Run.";

const MORE: &str = "The structure is solved for all its load cases on the extension shown, the \
     forces on its feet go into the foundation, and a design code's plugin judges it. The \
     program has no limit of its own: without a plugin the foundation is calculated and nothing \
     judges it. \
     What a plugin leaves open is no pass, and what is NOT ON THE SAFE SIDE says what makes it \
     safe. Nothing here changes the structure; the files picked change only when you edit and \
     save them. What the line says this structure stands on is picked by itself; what you pick \
     instead is kept on this computer and does not change the line. In active development.";

const GIVE: &str = "The feet give";

/// What the tick does, said beside it.
const GIVE_EFFECT: &str = "Every load case is solved on this foundation giving in this ground \
     too: the check can only get worse, never better.";

const GIVE_MORE: &str = "Off: the feet do not move, whatever the loads. On: the ground gives under \
     each foot, so the structure sinks, leans and strains, and its members and its other feet are \
     loaded otherwise. Every foot stands on the soft and on the stiff end of its ground, in every \
     combination, until structure and ground agree. Where beams tie the footings a load on one foot \
     moves them all: every combination of soft and stiff to settle, tilt and shift, with uncracked and \
     cracked beams, is calculated in proportion, and the worst of them for the feet, the beams and \
     the members are solved in full. The loads on feet that do not move stay \
     and are judged beside the others. For a pylon the members near the ground change most; for a pole \
     the lean brings its own weight to act at a lever. A foot at its resistance takes no \
     more, and the others take the rest; one on micropiles has no result beyond what its \
     piles hold: it is said, and is no pass. Which foot gets there first depends on the \
     ground values assumed: it is no prediction of which one gives way. Measured: 100 load \
     cases of a pylon of 312 members \
     take 5.7 s instead of 0.3 s.";

const SLOPE: &str = "The slope as a whole";

/// What the tick does, said beside it.
const SLOPE_EFFECT: &str = "Looks for the body of ground that slides first, with the foundation on \
     it under every load case, or right beside it with the ground it needs. F is how many times stronger the ground is than that body needs; 1 \
     is equilibrium. No limit is put on F here: a design code's plugin does that, or you.";

const SLOPE_MORE: &str = "Off: each foot is calculated in its own ground, and that the slope can \
     slide as a whole is said to be left out. On: the ground is cut into strips as wide as each \
     foot's foundation, along the fall and every 15 degrees beside it (on the line's terrain all round), and in each strip bodies \
     round and along every layer are looked at on a fixed grid, by Spencer's method; the same input \
     gives the same F. Ground that slides without the foundation counts as far as the ground the \
     foundation needs goes; what is worse farther away is said. It needs the surface along the fall (The surface along its fall on the page Ground layers, or the line's terrain) and weights \
     and strengths of all layers. The lowest F stands beside the outcome, and the Section draws the \
     body. The other results stay as they are.";

const SLOPE_SURFACE: &str = "The surface the bodies are looked for under. One given on the page Ground \
     layers (The surface along its fall) counts; without one the line's terrain is taken, as OHL-Design handed it over, and \
     every direction is looked at. What a terrain does not show is said with the result: a bank \
     shorter than its points lie apart, ground under water, and where it ends.";

const SLOPE_LIMIT: &str = "The longest one search for the worst body takes. Without a tick it follows \
     the estimate: four times that, and 5 minutes at least. With it, it is yours. Over it, or with Stop, \
     there is no F as a result, only the lowest found so far, and that is said; all else is \
     calculated. A design code that judges the slope has it searched again with its own factors, \
     each time for no longer than its own limit.";

/// The longest time limit to type, min: a day.
const MOST_MINUTES: u32 = 1440;

const NO_NORM: &str = "None: calculate only";

/// How often the files are looked at.
const LOOK: Duration = Duration::from_secs(1);

/// How wide the boxes to pick from are, px.
const BOX: f32 = 230.0;

/// What the program with the structure hands over, each frame.
pub struct Host<'a> {
    /// The structure in words ("type-02 at T2").
    pub title: String,
    /// What picks are remembered for: the structure's file and place.
    pub place: String,
    /// Its folder.
    pub dir: Option<&'a Path>,
    /// Its feet, m (right, ahead, up), and a pole's diameter there.
    pub feet: Vec<[f64; 3]>,
    /// The profiles of its legs at them, and those of the section library.
    pub profiles: &'a Profiles,
    /// A pole's diameter at the ground, m.
    pub pole: Option<f64>,
    /// Another one whenever a run would find something else.
    pub key: u64,
    /// What the time of a run depends on.
    pub size: Size,
    /// Its load cases in words ("42 load cases by …").
    pub loads: String,
    /// The measured movements of its feet it is solved with, in words (empty:
    /// none).
    pub moved: String,
    /// What makes the loads less than what a check asks for (empty: nothing).
    pub loads_warning: String,
    /// What the line says it stands on (none: it stands in no line, or the
    /// line does not say).
    pub of_line: Option<OfLine>,
    /// Where what is chosen for it goes (none: nothing can be chosen here).
    pub choice: Option<ChoiceAt>,
    /// The structures of its line and the ids of the foundations they stand
    /// on, without itself (empty: not known here).
    pub stands: Box<dyn Fn() -> Vec<(String, String)> + 'a>,
    /// Why it cannot be run (none: it can).
    pub not_ready: Option<String>,
    /// The structure as it is now, for a run.
    pub take: Box<dyn Fn() -> Structure + 'a>,
    /// Opens a page of the manual at a section.
    pub guide: &'a dyn Fn((&'static str, &'static str)) -> Result<(), String>,
    /// Opens a file with the system's program for it.
    pub open: &'a dyn Fn(&Path) -> Result<(), String>,
}

/// What the panel asks of the program around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The place where the structure's load cases are made.
    LoadCases,
    /// The cut through the foundation ([`FoundationPanel::section`]).
    Section,
    /// The library of foundation parts ([`FoundationPanel::library_wanted`]).
    Parts,
}

/// A run's answer and what it was asked for.
struct Done {
    key: u64,
    shown: Result<Shown, String>,
    took: Duration,
}

/// A run going on.
struct Going {
    /// What it was asked, as a number.
    key: u64,
    size: Size,
    /// Seconds it was estimated to take.
    estimate: f64,
    run: Run,
}

/// The panel's state.
#[derive(Default)]
pub struct FoundationPanel {
    /// Kept between two starts of the program around it.
    pub settings: Settings,
    /// The structure it is on.
    pub(crate) place: String,
    pub(crate) foundation: Option<Picked<FoundationType>>,
    pub(crate) ground: Option<Picked<GroundProfile>>,
    /// How far its feet were measured to have moved (a structure in no line).
    pub(crate) feet: Option<Picked<FootMovements>>,
    /// The feet give under the loads.
    feet_give: bool,
    /// The slope as a whole is calculated too, and the longest a search takes,
    /// min (none: it follows the estimate).
    slope: bool,
    slope_minutes: Option<u32>,
    /// The body of the slope the Section draws.
    pub(crate) body: crate::slope_section::Pick,
    /// What is shown of it.
    pub(crate) page: Page,
    /// A question that waits for its answer.
    pub(crate) ask: Option<Ask>,
    /// Changes not saved of structures not shown now.
    pub(crate) aside: Vec<Aside>,
    /// How many other structures each of the files was picked for, and which.
    pub(crate) others: [Vec<String>; 3],
    /// What the line says of the two.
    pub(crate) line: Followed,
    /// What was chosen here for the structure to stand on.
    pub(crate) chosen: crate::choose::Chosen,
    /// Why the calculation cannot take the two together, and for what that
    /// was looked at.
    refused: (u64, Option<String>),
    /// What the steel inside the foundation comes to, and for what that was
    /// looked at.
    pub(crate) found: (u64, Option<SteelInside>),
    /// The profiles of the structure's legs and its library, as last handed
    /// over.
    profiles: Profiles,
    /// The ground picked, where it is not confirmed for the structure.
    not_confirmed: Option<String>,
    /// The steel inside is not to be drawn.
    hide_steel: bool,
    /// The folder of the structure, for new files.
    pub(crate) dir: Option<PathBuf>,
    /// The entry of the library to be shown.
    pub(crate) entry_wanted: Option<String>,
    /// Values about to be made an entry.
    pub(crate) take_in: Option<crate::take_in::TakeIn>,
    /// Entries that could go along to another library.
    pub(crate) carry: Option<crate::carry::Carry>,
    /// The cut shown.
    pub(crate) cut: crate::section::Cut,
    /// What sizes are dragged at in the drawings.
    pub(crate) handles: crate::handles::Handles,
    /// The foundation being added, not in place yet.
    pub(crate) adding: Option<crate::adding::Adding>,
    /// The foundation about to be copied.
    pub(crate) copying: Option<crate::copying::Copying>,
    /// Micropiles about to be added.
    pub(crate) piling: Option<crate::piling::Piling>,
    /// Bars about to be set.
    pub(crate) barring: Option<crate::barring::Barring>,
    /// Boreholes about to be set.
    pub(crate) boring: Option<crate::boring::Boring>,
    norm: Option<String>,
    /// The files offered, and the checks found, with what went wrong.
    files: [Vec<PathBuf>; 3],
    norms: Vec<Offered>,
    norm_problems: Vec<String>,
    looking: Option<Receiver<(Vec<Offered>, Vec<String>)>>,
    /// The folders `norms` were found for.
    norms_of: Option<Vec<PathBuf>>,
    looked: Option<Instant>,
    /// The files of the check picked, as last looked at.
    norm_files: Option<Written>,
    /// What a run now would be asked, as a number ([`Self::key`]).
    pub(crate) now: u64,
    run: Option<Going>,
    done: Option<Done>,
    /// Said under Run, and on the pages of the files.
    pub(crate) said: Option<(String, bool)>,
    /// The row clicked.
    picked: Option<usize>,
}

/// The parameter file, when it and the plugin's code were written.
type Written = (Option<PathBuf>, Option<SystemTime>, Option<SystemTime>);

impl FoundationPanel {
    /// The panel with what was kept.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// The answer to what a run now would be asked (none: not run, or out of
    /// date).
    pub(crate) fn current(&self) -> Option<&Shown> {
        let done = self.done.as_ref().filter(|d| d.key == self.now)?;
        done.shown.as_ref().ok()
    }

    /// What the foundation as it is now came to, in words (none: not run, or
    /// out of date).
    pub fn outcome(&self) -> Option<&str> {
        self.current().map(|s| s.outcome.as_str())
    }

    /// Its check (none: also where no design code was asked).
    pub fn checked(&self) -> Option<&Checked> {
        self.current()?.answer.checked.as_ref()
    }

    /// The loads it was calculated with.
    pub fn loads(&self) -> Option<&SupportLoads> {
        self.current().map(|s| &s.answer.loads)
    }

    /// The Section draws the worst body of the slope, where there is one.
    pub fn show_slope_body(&mut self, on: bool) {
        self.body.shown = on;
    }

    /// The checks the plugins found give, as [`Self::pick_norm`] takes them.
    pub fn checks(&self) -> Vec<&str> {
        self.norms.iter().map(|n| n.asked.as_str()).collect()
    }

    /// The report of the foundation as it is now, a page to print (none: not
    /// run, or out of date).
    pub fn report(&self) -> Option<String> {
        let s = self.current()?;
        let not_confirmed = self.not_confirmed.as_deref();
        let doc = s.report(
            &self.not_saved(),
            not_confirmed,
            &self.profiles,
            LoadCases::All,
        );
        Some(doc.html())
    }

    /// Stops the run going on; nothing of it is kept.
    pub fn stop(&self) {
        if let Some(g) = &self.run {
            g.run.cancel_all();
        }
    }

    /// Whether a run is going on.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Picks the foundation's file; changes of the last one that are not
    /// saved are lost.
    pub fn pick_foundation(&mut self, file: Option<PathBuf>) {
        self.foundation = file.map(Picked::open);
        self.keep();
    }

    /// Picks the ground's file; changes of the last one that are not saved
    /// are lost.
    pub fn pick_ground(&mut self, file: Option<PathBuf>) {
        self.ground = file.map(Picked::open);
        self.keep();
    }

    /// Picks the file of its feet's measured movements; changes of the last
    /// one that are not saved are lost.
    pub fn pick_feet(&mut self, file: Option<PathBuf>) {
        self.feet = file.map(Picked::open);
        self.keep();
    }

    /// Whether the feet give under the loads.
    pub fn let_feet_give(&mut self, give: bool) {
        self.feet_give = give;
        self.keep();
    }

    /// Whether the slope as a whole is calculated too.
    pub fn calculate_slope(&mut self, on: bool) {
        self.slope = on;
        self.keep();
    }

    /// What came of the structure on giving feet (none: not asked, not run, or
    /// out of date).
    pub fn on_giving(&self) -> Option<&OnGiving> {
        self.current()?.answer.giving.as_ref()
    }

    /// Picks the check, `plugin/method` (none: calculate only).
    pub fn pick_norm(&mut self, norm: Option<String>) {
        self.norm = norm;
        self.keep();
    }

    pub(crate) fn keep(&mut self) {
        // (One in no file yet: the file picked before stays the one kept.)
        let before = self.settings.chosen(&self.place);
        let path = |p: Option<&Path>, before| p.map(Path::to_path_buf).or(before);
        let chosen = Chosen {
            foundation: (self.foundation.as_ref())
                .and_then(|p| path(p.doc.path(), before.foundation)),
            ground: (self.ground.as_ref()).and_then(|p| path(p.doc.path(), before.ground)),
            norm: self.norm.clone(),
            feet: (self.feet.as_ref()).and_then(|p| path(p.doc.path(), before.feet)),
            feet_give: self.feet_give,
            slope: self.slope,
            slope_minutes: self.slope_minutes,
        };
        self.settings.keep(&self.place, &chosen);
        // (Another folder, another plugin beside it.)
        self.looked = None;
    }

    /// The files looked at again with the next frame.
    pub(crate) fn look_again(&mut self) {
        self.looked = None;
    }

    /// Where the plugins are looked for: beside the foundation, then beside
    /// the structure.
    fn folders(&self, host: &Host) -> Vec<PathBuf> {
        let file = self.foundation.as_ref().and_then(|p| p.doc.path());
        let beside = file.and_then(Path::parent);
        let mut out: Vec<PathBuf> = Vec::new();
        for f in [beside, host.dir].into_iter().flatten() {
            if !out.iter().any(|o| o == f) {
                out.push(f.to_owned());
            }
        }
        out
    }

    /// The files of the check picked: its parameters and when they and its
    /// code were written.
    fn norm_written(&self, host: &Host) -> Option<Written> {
        let asked = self.norm.as_deref()?;
        let plugin = asked.split('/').next().unwrap_or(asked);
        let folders = self.folders(host);
        let folders: Vec<&Path> = folders.iter().map(PathBuf::as_path).collect();
        let file = parameters_file(plugin, &folders);
        let code = (self.norms.iter().find(|n| n.plugin == plugin))
            .and_then(|n| code(&n.dir))
            .and_then(|f| written(&f));
        let at = file.as_deref().and_then(written);
        Some((file, at, code))
    }

    /// What a run now would be asked, as a number.
    fn key(&self, host: &Host) -> u64 {
        let mut h = DefaultHasher::new();
        host.key.hash(&mut h);
        host.place.hash(&mut h);
        // (What they say, not where they are: saved, a result stays.)
        self.foundation.as_ref().map(Picked::says).hash(&mut h);
        self.ground.as_ref().map(Picked::says).hash(&mut h);
        self.feet.as_ref().map(Picked::says).hash(&mut h);
        let surface = host.of_line.as_ref().and_then(|l| l.surface);
        (surface.map(|s| [s.slope_deg, s.falls_to_deg, s.up].map(f64::to_bits))).hash(&mut h);
        // (Only the slope as a whole reads the terrain round it.)
        let terrain = host.of_line.as_ref().and_then(|l| l.terrain.as_ref());
        (terrain.filter(|_| self.slope).map(PlacedTerrain::print)).hash(&mut h);
        self.feet_give.hash(&mut h);
        self.slope.hash(&mut h);
        self.norm.hash(&mut h);
        self.norm.as_ref().map(|_| self.folders(host)).hash(&mut h);
        self.norm_files.hash(&mut h);
        h.finish()
    }

    /// Whichever tool is open is closed, nothing of it kept.
    pub(crate) fn close_tools(&mut self) {
        (self.adding, self.copying, self.piling) = (None, None, None);
        (self.barring, self.boring) = (None, None);
    }

    /// Whether one is open.
    pub(crate) fn uses_a_tool(&self) -> bool {
        self.is_adding()
            || self.is_copying()
            || self.is_piling()
            || self.is_barring()
            || self.is_boring()
    }

    /// Everything read again that can have changed.
    fn look(&mut self, host: &Host, ctx: &egui::Context) {
        if self.place != host.place {
            // Another structure: its own picks, and no result of the last.
            if let Some(g) = self.run.take() {
                g.run.cancel_all();
            }
            self.put_aside();
            let chosen = self.settings.chosen(&host.place);
            self.place.clone_from(&host.place);
            self.foundation = chosen.foundation.map(Picked::open);
            self.ground = chosen.ground.map(Picked::open);
            self.norm = chosen.norm;
            // (One in a line has its movements there.)
            self.feet = (chosen.feet.filter(|_| !host.in_line())).map(Picked::open);
            self.feet_give = chosen.feet_give;
            (self.slope, self.slope_minutes) = (chosen.slope, chosen.slope_minutes);
            if self.page == Page::Feet {
                self.page = Page::Calculation;
            }
            (self.ask, self.carry) = (None, None);
            self.handles = Default::default();
            self.close_tools();
            self.chosen = Default::default();
            self.follow_line(host, true);
            self.take_back();
            (self.done, self.said, self.picked, self.looked) = (None, None, None, None);
        }
        if let Some(rx) = &self.looking
            && let Ok((norms, problems)) = rx.try_recv()
        {
            (self.norms, self.norm_problems, self.looking) = (norms, problems, None);
            self.looked = None;
        }
        ctx.request_repaint_after(LOOK);
        // (Another word of the line's is followed at once.)
        let same = self.chosen.is_followed(&self.stands_on(host));
        if same && self.looked.is_some_and(|t| t.elapsed() < LOOK) {
            return;
        }
        self.looked = Some(Instant::now());
        self.dir = host.dir.map(Path::to_path_buf);
        self.follow_line(host, false);
        if let Some(p) = &mut self.foundation {
            p.look(host.dir);
        }
        if let Some(p) = &mut self.ground {
            p.look(host.dir);
        }
        if let Some(p) = &mut self.feet {
            p.look(host.dir);
        }
        self.others = [
            self.foundation.as_ref().and_then(|p| p.doc.path()),
            self.ground.as_ref().and_then(|p| p.doc.path()),
            self.feet.as_ref().and_then(|p| p.doc.path()),
        ]
        .map(|f| f.map_or(Vec::new(), |f| self.settings.others(f, &self.place)));
        self.files = [FOUNDATIONS, GROUNDS, MOVEMENTS].map(|e| self.settings.offered(host.dir, e));
        let folders = self.folders(host);
        if self.looking.is_none() && self.norms_of.as_ref() != Some(&folders) {
            self.ask_for_norms(folders, ctx);
        }
        self.norm_files = self.norm_written(host);
    }

    /// Looks for the checks there are, on a thread (each plugin is compiled
    /// once).
    fn ask_for_norms(&mut self, folders: Vec<PathBuf>, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let (asked, ctx) = (folders.clone(), ctx.clone());
        std::thread::spawn(move || {
            let folders: Vec<&Path> = asked.iter().map(PathBuf::as_path).collect();
            let _ = tx.send(offered(&folders));
            ctx.request_repaint();
        });
        self.looking = Some(rx);
        self.norms_of = Some(folders);
    }

    /// Takes the answer of a run that ended.
    fn poll(&mut self) {
        let Some(g) = &self.run else {
            return;
        };
        let Some(ended) = g.run.ended() else {
            return;
        };
        let (key, size) = (g.key, g.size);
        self.run = None;
        match ended {
            Ended::Stopped => {
                self.said = Some(("stopped: nothing was calculated".into(), false));
            }
            Ended::Answered(answer, took) => {
                if let Ok(a) = &*answer {
                    let (frame, norm) = (a.foundation.frame.is_some(), a.checked.is_some());
                    let states = a.giving.as_ref().map_or(0, |g| g.states_each());
                    let size = Size { states, ..size };
                    let times = &mut self.settings.times;
                    if let Some(s) = &a.results.slope {
                        // (A code that asks for it searches in its own
                        // situations too: that time is of no use here.)
                        times.add_slope(s.worked, a.slope_took.as_secs_f64());
                    } else {
                        times.add(size, frame, norm, took.as_secs_f64());
                    }
                }
                self.done = Some(Done {
                    key,
                    shown: answer.map(Shown::new),
                    took,
                });
                (self.said, self.picked) = (None, None);
            }
        }
    }

    /// Why Run cannot be pressed.
    fn why_not(&self, host: &Host) -> Option<String> {
        if let Some(why) = &host.not_ready {
            return Some(why.clone());
        }
        if self.foundation.is_none() {
            return Some("Pick a foundation first".into());
        }
        if self.ground.is_none() {
            return Some("Pick a ground first".into());
        }
        if let Some(why) = (self.foundation.as_ref().and_then(crate::pages::not_ready))
            .or_else(|| self.ground.as_ref().and_then(crate::pages::not_ready))
            .or_else(|| self.feet.as_ref().and_then(crate::pages::not_ready))
        {
            return Some(why);
        }
        if self.refused.1.is_some() {
            return Some("The calculation cannot take the two as they are".into());
        }
        // (What the check's own files are is known when the plugins are.)
        self.norm.as_ref()?;
        if self.looking.is_some() || self.norms_of.is_none() {
            return Some("The plugins are being asked".into());
        }
        (self.norm_missing().is_some()).then(|| "The check picked is not there".into())
    }

    /// Brings it up to date with its files and its run: what a run now would
    /// be asked, as a number.
    pub(crate) fn refresh(&mut self, host: &Host, ctx: &egui::Context) -> u64 {
        self.look(host, ctx);
        self.poll();
        self.now = self.key(host);
        self.try_them(host);
        self.look_inside(host);
        self.not_confirmed = self.not_confirmed_ground(host);
        self.now
    }

    /// Where the steel inside lies and what it comes to: once per change.
    fn look_inside(&mut self, host: &Host) {
        let Some(p) = &mut self.foundation else {
            self.found = (0, None);
            return;
        };
        let mut h = DefaultHasher::new();
        self.now.hash(&mut h);
        (host.feet.iter().flatten()).for_each(|v| v.to_bits().hash(&mut h));
        let of = h.finish();
        if self.found.0 == of {
            return;
        }
        self.profiles.clone_from(host.profiles);
        let ground = (self.ground.as_ref().and_then(Picked::shown))
            .map(|g| OfLine::on_terrain(host.of_line.as_ref(), g));
        // (One not whole yet has stand-ins in it, for its steel too.)
        let found = (p.shown().filter(|_| !p.drawn_early()))
            .and_then(|f| SteelInside::of(f, &host.feet, ground.as_deref(), host.profiles));
        let words = (p.shown()).map_or_else(Words::default, Words::of_foundation);
        p.found = (found.as_ref()).map_or(Vec::new(), |f| words.at_fields(&f.said));
        self.found = (of, found);
    }

    /// Whether the steel inside the foundation is drawn (none: nothing of it
    /// is given).
    pub fn steel_shown(&self) -> Option<bool> {
        self.found.1.as_ref().map(|_| !self.hide_steel)
    }

    /// Draws the steel inside the foundation or not.
    pub fn show_steel(&mut self, on: bool) {
        self.hide_steel = !on;
    }

    /// The pieces of it that govern the row clicked.
    pub(crate) fn governs(&self) -> Vec<Marked> {
        let row = (self.current()).and_then(|s| s.rows.get(self.picked?));
        row.map_or(Vec::new(), |r| {
            // (The beams' bars are of no foot, those in its corner either.)
            let foot = r.feet.first().copied().filter(|_| r.feet.len() == 1);
            (r.pieces.iter())
                .map(|(what, nr)| {
                    let beams = matches!(what, What::BeamAbove | What::BeamBelow);
                    (foot.filter(|_| !beams), *what, *nr)
                })
                .collect()
        })
    }

    /// How many of them are bars of the beams.
    pub fn beams_bars_marked(&self) -> usize {
        self.governs().iter().filter(|(f, ..)| f.is_none()).count()
    }

    /// The steel inside, where it is drawn.
    pub(crate) fn steel(&self) -> Option<&SteelInside> {
        if let Some((_, tried)) = self.barring.as_ref().and_then(Barring::inside) {
            return Some(tried);
        }
        self.found.1.as_ref().filter(|_| !self.hide_steel)
    }

    /// What the calculation would refuse on this structure's feet, known
    /// before Run: looked at once per change.
    fn try_them(&mut self, host: &Host) {
        if self.refused.0 == self.now {
            return;
        }
        let read = |p: Option<&Picked<_>>| p?.read.as_ref().ok().cloned();
        let foundation: Option<FoundationType> = read(self.foundation.as_ref());
        let ground = (self.ground.as_ref()).and_then(|p| p.read.as_ref().ok());
        let ground = ground.map(|g| OfLine::on_terrain(host.of_line.as_ref(), g));
        let why = (foundation.as_ref().zip(ground))
            .and_then(|(f, g)| refused(f, &g, &host.feet, host.pole, self.feet_give));
        self.refused = (self.now, why);
    }

    /// Why the calculation cannot take the foundation and the ground as they
    /// are under this structure.
    pub(crate) fn refusal(&self) -> Option<&String> {
        self.refused.1.as_ref()
    }

    /// The panel.
    pub fn ui(&mut self, ui: &mut egui::Ui, host: &Host) -> Option<Asked> {
        self.refresh(host, ui.ctx());
        let mut asked = None;
        self.tabs(ui, host, &mut asked);
        match self.page {
            Page::Calculation => {
                // (Scrolled only where the answer would keep less than
                // LEAST under it.)
                egui::ScrollArea::vertical()
                    .id_salt("foundation-calculation")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        tool_window::intro(ui, INTRO, MORE, "foundation", || (host.guide)(GUIDE));
                        self.fields(ui, host, &mut asked);
                        ui.separator();
                        let key = self.now;
                        self.run_row(ui, host, key);
                        self.answer_ui(ui, host, key);
                    });
            }
            Page::Foundation => {
                self.file_page(ui, host, Which::Foundation);
                self.wants_of_fields(&mut asked);
                self.take_in_ui(ui.ctx(), host);
            }
            Page::Ground => self.file_page(ui, host, Which::Ground),
            Page::Feet => self.file_page(ui, host, Which::Feet),
        }
        self.copying_ui(ui.ctx(), host, ui.max_rect());
        self.piling_ui(ui.ctx(), host, ui.max_rect());
        self.question(ui.ctx(), host);
        self.carry_ui(ui.ctx(), host);
        asked
    }

    /// What a row *Entry* asked for.
    fn wants_of_fields(&mut self, asked: &mut Option<Asked>) {
        let wants = self
            .foundation
            .as_mut()
            .and_then(|p| p.editing.wants.take());
        match wants {
            Some(Wants::Library(id)) => {
                self.entry_wanted = id;
                *asked = Some(Asked::Parts);
            }
            Some(Wants::TakeIn(way, list)) => {
                self.take_in = Some(crate::take_in::TakeIn::of(way, list));
            }
            Some(Wants::Piles) => self.add_micropiles(),
            None => {}
        }
    }

    /// The folder of the library the foundation picked names entries of
    /// (`near`: the structure's), and the entry to be shown there.
    pub fn library_wanted(&mut self, near: Option<&Path>) -> (Option<PathBuf>, Option<String>) {
        let file = self.foundation.as_ref().and_then(|p| p.doc.path());
        let dir = crate::take_in::library_of(file, near);
        (dir, self.entry_wanted.take())
    }

    fn fields(&mut self, ui: &mut egui::Ui, host: &Host, asked: &mut Option<Asked>) {
        egui::Grid::new("foundation-fields")
            .num_columns(2)
            .spacing([8.0, 4.0])
            .show(ui, |ui| {
                ui.label("Structure");
                ui.label(&host.title);
                ui.end_row();

                tool_window::label(
                    ui,
                    TITLE,
                    "A foundation type (.ohlfo): its measures and concrete. The files beside the \
                     structure, in Foundations there, and where the last ones were picked",
                );
                let now = self.foundation.as_ref().map(shown_name);
                ui.horizontal(|ui| {
                    if let Some(f) = file_box(ui, TITLE, now, &self.files[0], FOUNDATIONS) {
                        self.leave(Which::Foundation, Then::Pick(f));
                    }
                    let new = ui.menu_button("New\u{2026}", |ui| {
                        for (k, new) in NEW.iter().enumerate() {
                            if ui.button(new.name).on_hover_text(new.when).clicked() {
                                self.leave(Which::Foundation, Then::New(k));
                            }
                        }
                        ui.separator();
                        if ui.button(format!("{START_FROM_A_COPY}\u{2026}")).clicked() {
                            self.start_from_a_copy(host);
                        }
                    });
                    (new.response).on_hover_text(
                        "A foundation of this shape, without a measure, or a copy of another one",
                    );
                    self.edit_button(ui, Which::Foundation);
                });
                ui.end_row();
                self.line_row(ui, host, Which::Foundation);
                error_row(ui, self.unread(Which::Foundation).as_ref());

                tool_window::label(
                    ui,
                    "Ground",
                    "The layers of the ground and the water in it (.ohlgr), each value with where \
                     it is from. The files beside the structure, in Grounds there, and where the \
                     last ones were picked",
                );
                let now = self.ground.as_ref().map(shown_name);
                ui.horizontal(|ui| {
                    if let Some(f) = file_box(ui, "Ground", now, &self.files[1], GROUNDS) {
                        self.leave(Which::Ground, Then::Pick(f));
                    }
                    if ui
                        .button("New\u{2026}")
                        .on_hover_text("A ground with one layer, without a value")
                        .clicked()
                    {
                        self.leave(Which::Ground, Then::New(0));
                    }
                    self.edit_button(ui, Which::Ground);
                });
                ui.end_row();
                self.line_row(ui, host, Which::Ground);
                error_row(ui, self.unread(Which::Ground).as_ref());
                error_row(ui, self.refusal());
                self.choice_rows(ui, host);

                tool_window::label(
                    ui,
                    "Loads",
                    "The load cases the structure is solved for: those a design code asks for at \
                     its place in the line, or its own load table",
                );
                ui.horizontal(|ui| {
                    ui.label(&host.loads);
                    if ui
                        .button("Load cases\u{2026}")
                        .on_hover_text("Made in OHL-Structure: opens where they are made")
                        .clicked()
                    {
                        *asked = Some(Asked::LoadCases);
                    }
                });
                ui.end_row();
                if !host.loads_warning.is_empty() {
                    ui.label("");
                    ui.colored_label(notes::colour(ui, &host.loads_warning), &host.loads_warning);
                    ui.end_row();
                }

                self.feet_rows(ui, host);
                self.slope_rows(ui, host);

                tool_window::label(
                    ui,
                    "Check by",
                    "The design code that judges the foundation: a plugin with a foundation \
                     check, looked for in Plugins beside the foundation, beside the structure, \
                     then among the plugins installed. None: calculated, and no verdict",
                );
                self.norm_box(ui);
                ui.end_row();
                error_row(ui, self.norm_missing().as_ref());
                let problems = self.norm_problems.join("\n");
                error_row(ui, (!problems.is_empty()).then_some(&problems));
            });
    }

    /// What is known of the feet: how far they have moved, and whether they
    /// give.
    fn feet_rows(&mut self, ui: &mut egui::Ui, host: &Host) {
        tool_window::label(
            ui,
            "Moved feet",
            "How far its feet were measured to have moved (.ohlfm): every load case is solved with \
             and without it, and so are the loads on the foundation. A structure in a line has its \
             movements there",
        );
        if host.in_line() {
            let moved = if host.moved.is_empty() {
                "The line says of none"
            } else {
                &host.moved
            };
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(moved).truncate())
                    .on_hover_text(format!(
                        "{moved}\nChanged in OHL-Design, Foot movements\u{2026}"
                    ));
            });
            ui.end_row();
        } else {
            let now = self.feet.as_ref().map(shown_name);
            ui.horizontal(|ui| {
                let some = now.or_else(|| Some("None measured".to_owned()));
                if let Some(f) = file_box(ui, "Foot movements", some, &self.files[2], MOVEMENTS) {
                    self.leave(Which::Feet, Then::Pick(f));
                }
                if ui
                    .button("New\u{2026}")
                    .on_hover_text("One foot, without a value")
                    .clicked()
                {
                    self.leave(Which::Feet, Then::New(0));
                }
                self.edit_button(ui, Which::Feet);
            });
            ui.end_row();
            error_row(ui, self.unread(Which::Feet).as_ref());
        }
        if self.feet.is_some() || !host.moved.is_empty() {
            wrapped_row(ui, |ui| {
                ui.weak(CREEP);
            });
        }

        ui.horizontal(|ui| {
            let mut give = self.feet_give;
            if ui.checkbox(&mut give, GIVE).changed() {
                self.let_feet_give(give);
            }
            tool_window::question(ui, GIVE_MORE);
        });
        ui.horizontal(|ui| {
            let (with, _) = self.estimate(self.size_of(host, true, self.slope));
            let (without, _) = self.estimate(self.size_of(host, false, self.slope));
            let [with, without] = [with, without].map(about);
            let words = if with == without {
                format!("{with}, as without it")
            } else {
                format!("{with} instead of {without}")
            };
            ui.weak(words)
                .on_hover_text("What a run takes with the tick and without it");
            if ui
                .small_button("User guide \u{2197}")
                .on_hover_text("On feet that give")
                .clicked()
                && let Err(e) = (host.guide)(GIVING_GUIDE)
            {
                self.said = Some((e, true));
            }
        });
        ui.end_row();
        if self.feet_give {
            wrapped_row(ui, |ui| {
                ui.weak(format!("{GIVE_EFFECT} {CREEP}"));
            });
        }
    }

    /// Whether the slope as a whole is calculated, and for how long at most.
    fn slope_rows(&mut self, ui: &mut egui::Ui, host: &Host) {
        ui.horizontal(|ui| {
            let mut on = self.slope;
            if ui.checkbox(&mut on, SLOPE).changed() {
                self.calculate_slope(on);
            }
            tool_window::question(ui, SLOPE_MORE);
        });
        ui.horizontal(|ui| {
            let [with, without] = [true, false]
                .map(|on| about(self.estimate(self.size_of(host, self.feet_give, on)).0));
            let words = if with == without {
                format!("{with}, as without it")
            } else {
                format!("{with} instead of {without}")
            };
            ui.weak(words).on_hover_text(
                "What a run takes with the tick and without it. A design code that judges the \
                     slope adds about as much for each situation it asks it in",
            );
            if ui
                .small_button("User guide \u{2197}")
                .on_hover_text("On the slope as a whole")
                .clicked()
                && let Err(e) = (host.guide)(SLOPE_GUIDE)
            {
                self.said = Some((e, true));
            }
        });
        ui.end_row();
        if self.slope {
            ui.label("");
            ui.horizontal(|ui| self.slope_limit(ui, host));
            ui.end_row();
            let ground = (self.ground.as_ref()).and_then(|p| p.read.as_ref().ok());
            if let Some(on) = ground.and_then(|g| OfLine::slope_on(host.of_line.as_ref(), g)) {
                ui.label("");
                ui.weak(on).on_hover_text(SLOPE_SURFACE);
                ui.end_row();
            }
            wrapped_row(ui, |ui| {
                ui.weak(SLOPE_EFFECT);
            });
        }
    }

    /// The time limit of a search: by the estimate, or the user's.
    fn slope_limit(&mut self, ui: &mut egui::Ui, host: &Host) {
        let size = self.size_of(host, self.feet_give, true);
        // (Whole minutes, 5 at least: no loss.)
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let by_estimate = (self.settings.times.longest(size) / 60.0).ceil() as u32;
        let before = self.slope_minutes;
        let mut own = before.is_some();
        ui.checkbox(&mut own, "Own time limit")
            .on_hover_text(SLOPE_LIMIT);
        if own {
            let mut minutes = before.unwrap_or(by_estimate);
            ui.add(
                egui::DragValue::new(&mut minutes)
                    .range(1..=MOST_MINUTES)
                    .suffix(" min"),
            )
            .on_hover_text(SLOPE_LIMIT);
            self.slope_minutes = Some(minutes);
        } else {
            self.slope_minutes = None;
            ui.weak(format!("at most {by_estimate} min, by the estimate"));
        }
        if self.slope_minutes != before {
            self.keep();
        }
    }

    /// What the time of a run depends on, with giving feet or without, and with
    /// the slope as a whole or not.
    fn size_of(&self, host: &Host, give: bool, slope: bool) -> Size {
        let ground = (self.ground.as_ref()).and_then(|p| p.read.as_ref().ok());
        let moved = self.feet.is_some() || !host.moved.is_empty();
        let foundation = (self.foundation.as_ref()).and_then(|p| p.read.as_ref().ok());
        let states = || crate::brief::states_on(foundation, ground, host.feet.len(), moved);
        let size = Size {
            states: if give { states() } else { 0 },
            slope: 0.0,
            ..host.size
        };
        match (foundation, ground) {
            (Some(f), Some(g)) if slope => {
                let g = OfLine::on_terrain(host.of_line.as_ref(), g);
                size.with_slope(f, &g, host.feet.len())
            }
            _ => size,
        }
    }

    /// Why the check picked is not there.
    fn norm_missing(&self) -> Option<String> {
        let asked = self.norm.as_deref()?;
        let known = self.looking.is_none() && self.norms_of.is_some();
        (known && !self.norms.iter().any(|n| n.asked == asked)).then(|| {
            format!("{asked}: no plugin found gives this check. Pick another one, or install it")
        })
    }

    fn norm_box(&mut self, ui: &mut egui::Ui) {
        let title = |n: &Offered| format!("{} ({})", n.title, n.plugin);
        let now = match &self.norm {
            None => NO_NORM.to_owned(),
            Some(asked) => (self.norms.iter())
                .find(|n| n.asked == *asked)
                .map_or(asked.clone(), title),
        };
        let mut pick = None;
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("foundation-norm")
                .selected_text(now)
                .width(BOX)
                .truncate()
                .show_ui(ui, |ui| {
                    if ui.selectable_label(self.norm.is_none(), NO_NORM).clicked() {
                        pick = Some(None);
                    }
                    for n in &self.norms {
                        let on = self.norm.as_deref() == Some(&n.asked);
                        if ui.selectable_label(on, title(n)).clicked() {
                            pick = Some(Some(n.asked.clone()));
                        }
                    }
                });
            if self.looking.is_some() {
                ui.spinner().on_hover_text("Asking the plugins");
            }
        });
        if let Some(n) = pick {
            self.pick_norm(n);
        }
    }

    /// What keeps a file picked from being calculated, in words.
    fn unread(&self, which: Which) -> Option<String> {
        match which {
            Which::Foundation => self.foundation.as_ref().and_then(crate::pages::unread),
            Which::Ground => self.ground.as_ref().and_then(crate::pages::unread),
            Which::Feet => self.feet.as_ref().and_then(crate::pages::unread),
        }
    }

    fn run_row(&mut self, ui: &mut egui::Ui, host: &Host, key: u64) {
        if let Some(Going {
            key: of,
            estimate,
            run,
            ..
        }) = &self.run
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(run.stage());
                let so_far = run.since.elapsed().as_secs();
                ui.weak(format!("{so_far} s ({} in all)", about(*estimate)));
                if run.stopping() {
                    ui.weak("stopping\u{2026}");
                } else {
                    let (words, tip) = if run.searches() {
                        (
                            "Stop the search",
                            "Ends the search for the worst body of the slope: all else is worked \
                             out, and of the slope what was found so far is said",
                        )
                    } else {
                        ("Stop", "Nothing of it is kept")
                    };
                    if ui.button(words).on_hover_text(tip).clicked() {
                        run.stop();
                    }
                }
            });
            if *of != key {
                ui.weak("Something changed since this run was started: it answers for before.");
            }
            ui.ctx().request_repaint_after(Duration::from_millis(200));
            return;
        }
        let why = self.why_not(host);
        ui.horizontal(|ui| {
            let run = egui::Button::new(egui::RichText::new("Run").strong());
            let r = ui
                .add_enabled(why.is_none(), run)
                .on_disabled_hover_text(why.as_deref().unwrap_or_default());
            if r.clicked() {
                self.start(host, key, ui.ctx());
            }
            match &why {
                Some(w) => {
                    ui.weak(w);
                }
                None => {
                    if let Some(l) = self.not_saved().first() {
                        ui.colored_label(ui.visuals().warn_fg_color, l);
                    }
                    let (s, here) = self.estimate(self.size_of(host, self.feet_give, self.slope));
                    ui.weak(about(s)).on_hover_text(if here {
                        "From the last runs on this computer"
                    } else {
                        "From runs on another computer; the next estimates follow this one's"
                    });
                }
            }
        });
        if let Some((text, error)) = &self.said {
            if *error {
                error_label(ui, text);
            } else {
                ui.weak(text);
            }
        }
    }

    /// Seconds a run will take, and whether runs here say so.
    fn estimate(&self, size: Size) -> (f64, bool) {
        let frame = (self.foundation.as_ref())
            .and_then(|p| p.read.as_ref().ok())
            .is_some_and(|f| f.frame.is_some());
        (self.settings.times).estimate(size, frame, self.norm.is_some())
    }

    fn start(&mut self, host: &Host, key: u64, ctx: &egui::Context) {
        let (Some(Ok(foundation)), Some(Ok(ground))) = (
            self.foundation.as_ref().map(|p| p.read.as_ref()),
            self.ground.as_ref().map(|p| p.read.as_ref()),
        ) else {
            return;
        };
        let q = Question {
            structure: (host.take)(),
            foundation: foundation.clone(),
            ground: OfLine::on_terrain(host.of_line.as_ref(), ground).into_owned(),
            profiles: host.profiles.clone(),
            // (One that does not read keeps Run closed.)
            feet: (self.feet.as_ref()).and_then(|p| p.read.as_ref().ok().cloned()),
            feet_give: self.feet_give,
            slope: self.slope.then(|| match self.slope_minutes {
                Some(m) => Longest::Given(Duration::from_secs(60 * u64::from(m))),
                None => Longest::Estimated(self.settings.times.slower()),
            }),
            norm: self.norm.clone(),
            folders: self.folders(host),
        };
        self.said = None;
        let size = self.size_of(host, self.feet_give, self.slope);
        self.run = Some(Going {
            key,
            size,
            estimate: self.estimate(size).0,
            run: Run::start(q, ctx),
        });
    }

    /// The outcome and what is open always in view, the rest scrolled.
    fn answer_ui(&mut self, ui: &mut egui::Ui, host: &Host, key: u64) {
        let Some(done) = &self.done else {
            return;
        };
        let current = done.key == key;
        ui.separator();
        let s = match &done.shown {
            Err(e) => {
                error_label(ui, format!("Not calculated: {e}"));
                if !current {
                    ui.weak("Something changed since: Run again.");
                }
                return;
            }
            Ok(s) => s,
        };
        if !current {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                egui::RichText::new(OUT_OF_DATE).strong(),
            );
        }
        let open = match self.not_confirmed.as_deref().filter(|_| current) {
            Some(g) => {
                let mut open = s.open.clone();
                open.unconfirmed(g);
                Cow::Owned(open)
            }
            None => Cow::Borrowed(&s.open),
        };
        let mut report = false;
        let mut clicked = None;
        let mut jump = None;
        ui.scope(|ui| {
            if current {
                let colour = match s.came_to {
                    Some(Outcome::Kept)
                        if open.is_empty()
                            && !s.beside
                            && !s.slope.as_ref().is_some_and(|s| s.1) =>
                    {
                        ok_color(ui)
                    }
                    Some(Outcome::NotKept) => ui.visuals().error_fg_color,
                    _ => notes::colour(ui, &s.outcome),
                };
                let text = egui::RichText::new(&s.outcome).strong();
                ui.add(egui::Label::new(text.color(colour)).wrap());
                if let Some((words, wrong)) = &s.slope {
                    let text = egui::RichText::new(words);
                    let text = match wrong {
                        true => text.strong().color(notes::colour(ui, words)),
                        false => text,
                    };
                    ui.add(egui::Label::new(text).wrap());
                }
                if let Some(p) = open.gaps.first() {
                    let all = open.to_settle(p, false);
                    let todo = p.lack.map_or("", Lack::todo);
                    let what = clipped(&open.line(p, false), 200);
                    let head = match p.is_over() {
                        true => "Limits exceeded, first",
                        false => "Not checked, first",
                    };
                    let first = format!("{head}: {what}{} What to do: {todo}", stop(&what));
                    let colour = notes::red_or(ui, &first, ui.visuals().text_color());
                    let first = egui::RichText::new(first).color(colour);
                    ui.add(egui::Label::new(first).wrap()).on_hover_text(all);
                } else if !open.is_empty() {
                    let colour = notes::colour(ui, NOTHING_OPEN);
                    let text = egui::RichText::new(NOTHING_OPEN).color(colour);
                    ui.add(egui::Label::new(text).wrap());
                }
                for l in self.not_saved() {
                    let l = egui::RichText::new(l).color(ui.visuals().warn_fg_color);
                    ui.add(egui::Label::new(l).wrap());
                }
            } else {
                ui.disable();
            }
            // All that is said, under headings with their numbers.
            // (As high as leaves the first rows of the answer under it in view.)
            let most = (ui.available_height() - ANSWER).clamp(110.0, NOTES);
            ohl_ui::notes::short_notes(ui, "foundation-notes", most, &s.said(&open));
            // Of the two lists below the results the counts here, each
            // opening its own.
            ui.horizontal_wrapped(|ui| {
                let giving = s.answer.giving.as_ref().map_or(0, |g| g.outcome().len());
                for (title, short, n) in [
                    (CONFIRM, CONFIRM, s.confirm.len()),
                    (GIVING, "on giving feet", giving),
                ] {
                    if n == 0 {
                        continue;
                    }
                    let colour = notes::colour(ui, short);
                    let text = egui::RichText::new(format!("{short}: {n}"));
                    if ui
                        .link(text.color(colour))
                        .on_hover_text("Opens the list below the results")
                        .clicked()
                    {
                        jump = Some(title);
                    }
                }
            });
            ui.horizontal(|ui| {
                report = ui
                    .add_enabled(current, egui::Button::new("Report\u{2026}"))
                    .on_hover_text(
                        "The calculation and the check with every value, as a page to print",
                    )
                    .on_disabled_hover_text("Out of date: run it again first")
                    .clicked();
                let feet = s.answer.loads.feet.len();
                ui.weak(format!(
                    "{} load cases, {feet} {}, {:.1} s",
                    s.answer.loads.cases.len(),
                    if feet == 1 { "foot" } else { "feet" },
                    done.took.as_secs_f64()
                ));
            });
            if s.came_to.is_some() {
                let file = s.answer.parameters.as_ref().map_or(
                    "Its own values: no parameter file beside the foundation or the structure"
                        .to_owned(),
                    |f| format!("Its parameters: {}", f.display()),
                );
                ui.add(egui::Label::new(egui::RichText::new(file).small().weak()).truncate());
            }
            ui.add_space(4.0);
            let picked = self.picked.filter(|_| current);
            let wide = ui.available_width();
            // (Where it was read last, for each foundation: another one's answer
            // begins at its top.)
            egui::ScrollArea::both()
                .id_salt(("foundation-answer", &s.answer.results.foundation))
                .auto_shrink([false, false])
                .min_scrolled_height(LEAST)
                .show(ui, |ui| {
                    clicked = first_rows(ui, s, current, picked);
                    for part in &INSIDE {
                        clicked = clicked.or(inside_rows(ui, s, part, current, picked));
                    }
                    if let Some(row) = picked.and_then(|k| s.rows.get(k)) {
                        ui.add_space(4.0);
                        ui.strong(format!("{}, {}", row.what, row.place));
                        // (One block, each line in its own colour.)
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for l in row.words.lines() {
                                whole(ui, wide, l);
                            }
                        });
                        for l in s.apart(row) {
                            whole(ui, wide, &l);
                        }
                    }
                    ui.add_space(6.0);
                    if let Some(g) = &s.answer.giving {
                        on_giving(ui, wide, g, &s.words, jump);
                    }
                    egui::CollapsingHeader::new("The calculation in short")
                        .default_open(s.came_to.is_none() && s.answer.giving.is_none())
                        .show(ui, |ui| {
                            for l in &s.lines {
                                whole(ui, wide, l);
                            }
                        });
                    everything(ui, wide, CONFIRM, &s.confirm, jump);
                });
        });
        if let Some(k) = clicked {
            self.picked = (self.picked != Some(k)).then_some(k);
            // What governs is seen: the steel drawn, the cut through its foot.
            let marked = self.governs();
            if let Some((foot, ..)) = marked.first() {
                self.hide_steel = false;
                self.cut.foot = foot.unwrap_or(self.cut.foot);
            }
        }
        if report {
            self.said = self.report().and_then(|text| save(host, &text));
        }
    }

    /// What the 3D view draws of it: a number that changes with it, and the
    /// scene when the view drew another one (`drawn`) last (none: nothing to
    /// draw).
    pub fn scene(
        &mut self,
        host: &Host,
        ctx: &egui::Context,
        drawn: Option<u64>,
    ) -> Option<(u64, Option<Scene>)> {
        let now = self.refresh(host, ctx);
        // (While a field does not read, as it was before.)
        let ghost = self.ghost();
        let of = match &ghost {
            Some(g) => g,
            None => self.foundation.as_ref()?.drawn()?,
        };
        let ground = (self.ground.as_ref().and_then(Picked::shown))
            .map(|g| OfLine::on_terrain(host.of_line.as_ref(), g));
        // (The row clicked of a result out of date marks nothing.)
        let shown = self.current().filter(|_| ghost.is_none());
        let row = shown.and_then(|s| s.rows.get(self.picked?));
        let inside = self.steel().filter(|_| ghost.is_none());
        let mut h = DefaultHasher::new();
        now.hash(&mut h);
        row.is_some().then_some(self.picked).hash(&mut h);
        let tried = self.barring.as_ref().and_then(Barring::inside);
        inside
            .map(|_| tried.map_or(self.found.0, |t| t.0))
            .hash(&mut h);
        (ghost.as_ref()).map(|g| format!("{g:?}")).hash(&mut h);
        let key = h.finish();
        if drawn == Some(key) {
            return Some((key, None));
        }
        let feet = shown.map_or_else(|| host.feet.clone(), Shown::feet);
        let loads = match (shown, row) {
            (Some(s), Some(r)) => s.loads(&r.case),
            _ => &[],
        };
        let lie = Lie::new(ground.as_deref(), Some(of), &feet, lowest(&feet));
        let s = scene(&Drawn {
            bodies: &lie.bodies(of, &feet, host.pole),
            feet: &feet,
            lie: &lie,
            picked: row.map_or(&[], |r| &r.feet),
            loads,
            inside,
            governs: &self.governs(),
            ghost: ghost.is_some(),
        });
        Some((key, Some(s)))
    }
}

/// Over a result that something changed since.
const OUT_OF_DATE: &str = "Out of date: something changed since. It says nothing about the \
     foundation as it is now; Run again.";

/// Over the values a site has still to confirm, and those nobody gave.
const CONFIRM: &str = "Typical, assumed or not given, to be confirmed on site";

/// Over what the foundation's giving does to the structure.
const GIVING: &str = "The structure on giving feet";

/// A pick's name, marked where it has changes not saved.
fn shown_name<T: crate::picked::Kept>(p: &Picked<T>) -> String {
    if p.unsaved() {
        format!("* {}", p.name())
    } else {
        p.name()
    }
}

/// A file chosen from those offered or from a dialog: the new choice.
fn file_box(
    ui: &mut egui::Ui,
    what: &str,
    now: Option<String>,
    offered: &[PathBuf],
    extension: &str,
) -> Option<Option<PathBuf>> {
    let mut out = None;
    let there = now.is_some();
    {
        egui::ComboBox::from_id_salt(("foundation-file", extension))
            .selected_text(now.unwrap_or_else(|| "Pick one\u{2026}".into()))
            .width(BOX)
            .truncate()
            .show_ui(ui, |ui| {
                if there && ui.selectable_label(false, "None").clicked() {
                    out = Some(None);
                }
                for f in offered {
                    let r = ui
                        .selectable_label(false, name(f))
                        .on_hover_text(f.display().to_string());
                    if r.clicked() {
                        out = Some(Some(f.clone()));
                    }
                }
                if offered.is_empty() {
                    ui.weak(format!("No .{extension} file beside the structure"));
                }
            });
        if ui
            .button("Other file\u{2026}")
            .on_hover_text(format!("A .{extension} file from anywhere"))
            .clicked()
            && let Some(f) = rfd::FileDialog::new()
                .add_filter(what, &[extension])
                .pick_file()
        {
            out = Some(Some(f));
        }
    }
    out
}

/// A row of the fields that says what is wrong with the one above.
fn error_row(ui: &mut egui::Ui, error: Option<&String>) {
    if let Some(e) = error {
        wrapped_row(ui, |ui| {
            error_label(ui, e);
        });
    }
}

/// A row of the grid under a field, its text wrapped at the panel's width.
pub(crate) fn wrapped_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.label("");
    // (A grid has no width of its own to wrap at.)
    let width = ui.clip_rect().right() - ui.cursor().left() - 12.0;
    ui.vertical(|ui| {
        ui.set_max_width(width.max(BOX));
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        add(ui);
    });
    ui.end_row();
}

/// A text wrapped at what is seen of the results (`wide`): a table wider than
/// that would have it run on beyond.
fn whole(ui: &mut egui::Ui, wide: f32, text: &str) {
    coloured(ui, wide, text, ui.visuals().text_color());
}

/// The same in `colour`; red whatever it is where the text says that
/// something is not on the safe side ([`notes`]).
fn coloured(ui: &mut egui::Ui, wide: f32, text: &str, colour: egui::Color32) {
    let text = egui::RichText::new(text).color(notes::red_or(ui, text, colour));
    ui.vertical(|ui| {
        // (Less the indent and the scroll bar.)
        ui.set_max_width((wide - 36.0).max(BOX));
        ui.add(egui::Label::new(text).wrap());
    });
}

/// The height the notes of an answer have at most before the edge of their
/// box is dragged, px: the results under them stay in view.
const NOTES: f32 = 260.0;

/// What stays under them for the answer in a low window, px.
const ANSWER: f32 = 190.0;

/// The height the results keep in any window, px: in a lower one the whole
/// page scrolls.
const LEAST: f32 = 150.0;

/// How many of a list are shown before the rest is folded.
const FIRST: usize = 5;

/// Said where nothing keeps it from passing and something is not on the safe
/// side.
const NOTHING_OPEN: &str = "Nothing is left open. What is NOT ON THE SAFE SIDE stands \
     all the same:";

/// What a sentence ends with (one cut: nothing more).
fn stop(text: &str) -> &'static str {
    if text.ends_with(['.', '\u{2026}']) {
        ""
    } else {
        "."
    }
}

/// All of them, whole: the first few, the others folded.
fn everything(ui: &mut egui::Ui, wide: f32, title: &str, all: &[String], jump: Option<&str>) {
    if all.is_empty() {
        return;
    }
    let here = jump == Some(title);
    let colour = notes::red_or(ui, title, ui.visuals().text_color());
    let head = egui::RichText::new(format!("{title}: all {}", all.len())).color(colour);
    let list = egui::CollapsingHeader::new(head)
        .id_salt(("foundation-all", title))
        .open(here.then_some(true))
        .show(ui, |ui| {
            // (In the colour of the heading that says what they are.)
            let one = |ui: &mut egui::Ui, t: &String| {
                coloured(ui, wide, &format!("\u{2022} {t}"), colour);
            };
            // (Folding one alone hides more than it saves.)
            let first = match all.len() {
                n if n <= FIRST + 1 => n,
                _ => FIRST,
            };
            all[..first].iter().for_each(|t| one(ui, t));
            if first < all.len() {
                egui::CollapsingHeader::new(format!("{} more", all.len() - first))
                    .id_salt(("foundation-more", title))
                    .show(ui, |ui| all[first..].iter().for_each(|t| one(ui, t)));
            }
        });
    if here {
        list.header_response.scroll_to_me(Some(egui::Align::TOP));
    }
}

/// What governs at each place; under it every clause, where there are more.
fn first_rows(ui: &mut egui::Ui, s: &Shown, current: bool, picked: Option<usize>) -> Option<usize> {
    let judged = s.came_to.is_some();
    let all: Vec<usize> = (0..s.rows.len())
        .filter(|k| s.rows[*k].inside.is_none())
        .collect();
    let kind = if judged { Of::Code } else { Of::Ground };
    // (The worst stand first.)
    let first: Vec<usize> = (all.iter().copied())
        .filter(|k| !s.rows[..*k].iter().any(|r| r.place == s.rows[*k].place))
        .collect();
    if first.len() == all.len() {
        return table(ui, "", &s.rows, &all, kind, current, picked);
    }
    let one = table(ui, "", &s.rows, &first, kind, current, picked);
    let not_kept = (s.rows.iter())
        .filter(|r| r.kept == Some(Some(false)))
        .count();
    let title = match not_kept {
        0 => format!("Every clause: {}", all.len()),
        n => format!("Every clause: {}, {n} not kept", all.len()),
    };
    let more = egui::CollapsingHeader::new(title)
        .id_salt("foundation-every-clause")
        .show(ui, |ui| {
            table(ui, "-all", &s.rows, &all, kind, current, picked)
        });
    one.or(more.body_returned.flatten())
}

/// A table of what is inside the concrete.
struct Inside {
    /// What the titles of its methods start with.
    title: &'static str,
    /// For what is kept of it between two frames.
    salt: &'static str,
    heading: &'static str,
    help: &'static str,
}

const INSIDE: [Inside; 2] = [
    Inside {
        title: hold::TITLE,
        salt: "-hold",
        heading: "How the leg is held in the concrete",
        help: "What cleats, bolts and plates take of the loads, how they press on the concrete and \
               how the concrete over them is pulled: of each the foot and the load case with the \
               most, without a factor. Nothing in this table is compared with a strength: what a \
               design code says of it stands among its verdicts above.",
    },
    Inside {
        title: sections::TITLE,
        salt: "-sections",
        heading: "What the concrete and its bars take",
        help: "Axial force, shear and bending moment in the chimney, the pad, the block, the slab \
               and the beams, and what they make of stress in the bars and the concrete: of each the foot \
               and the load case with the most, without a factor. Nothing in this table is compared \
               with a strength: what a design code says of it stands among its verdicts above.",
    },
];

/// What a kind of steel or the concrete takes, and what governs it: of each
/// method the foot with the most, all feet below; the row clicked.
fn inside_rows(
    ui: &mut egui::Ui,
    s: &Shown,
    of: &Inside,
    current: bool,
    picked: Option<usize>,
) -> Option<usize> {
    let all: Vec<usize> = (0..s.rows.len())
        .filter(|k| s.rows[*k].inside.is_some() && s.rows[*k].what.starts_with(of.title))
        .collect();
    if all.is_empty() {
        return None;
    }
    let first: Vec<usize> = (all.iter().copied())
        .filter(|k| {
            !all.iter()
                .any(|j| j < k && s.rows[*j].what == s.rows[*k].what)
        })
        .collect();
    ui.add_space(8.0);
    ohl_ui::tool_window::heading(ui, of.heading, &s.words.places.said(of.help));
    let kind = Of::Inside(of.title);
    let one = table(ui, of.salt, &s.rows, &first, kind, current, picked);
    if first.len() == all.len() {
        return one;
    }
    let more = egui::CollapsingHeader::new(format!("Every foot: {}", all.len()))
        .id_salt(format!("foundation{}-every-foot", of.salt))
        .show(ui, |ui| {
            let salt = format!("{}-all", of.salt);
            table(ui, &salt, &s.rows, &all, kind, current, picked)
        });
    one.or(more.body_returned.flatten())
}

/// What a table is of.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    /// The verdicts of a design code.
    Code,
    /// The methods of the ground.
    Ground,
    /// What is inside the concrete, the titles starting so.
    Inside(&'static str),
}

/// What came of the structure on giving feet.
fn on_giving(ui: &mut egui::Ui, wide: f32, g: &OnGiving, words: &Words, jump: Option<&str>) {
    let here = jump == Some(GIVING);
    let list = egui::CollapsingHeader::new(GIVING)
        .default_open(true)
        .open(here.then_some(true))
        .show(ui, |ui| {
            let colour = ui.visuals().warn_fg_color;
            for l in g.outcome().into_iter().chain(g.bars()) {
                coloured(ui, wide, &words.of(&l), colour);
            }
            if !g.members.is_empty() {
                let columns = [
                    ("Member", "Those whose usage changes most"),
                    ("Not moving", "On feet that do not move"),
                    ("Giving", "The largest of all states of the feet"),
                    ("Load case", "Where the largest is"),
                    (
                        "Feet",
                        "In which state: those on the soft end of the ground, the others stand on \
                         the stiff one; with a foot at its resistance how the bases hold sideways",
                    ),
                ];
                let mut t = Table::new(ui, "foundation-members", columns.len())
                    .resizable(ui, "foundation-members");
                t.header(ui, &columns);
                t.rows(ui, g.members.len().min(MOST_CHANGED), None, |cells, k| {
                    let m = &g.members[k];
                    cells.cell(|ui| ui.label(&m.member));
                    cells.cell(|ui| ui.label(MemberChange::percent(m.rigid)));
                    cells.cell(|ui| ui.label(MemberChange::percent(m.giving)));
                    cells.cell(|ui| ui.label(words.of(&m.case)));
                    cells.cell(|ui| ui.label(words.of(short_state(&m.state))));
                });
                if g.members.len() > MOST_CHANGED {
                    let more = g.members.len() - MOST_CHANGED;
                    ui.weak(format!("and {more} more members used more"));
                }
            }
            let limits = g.at_limits();
            if !limits.is_empty() {
                ui.add_space(4.0);
                let more = "It takes no more and goes on moving, the other feet take the rest. \
                            Which foot gets there first depends on the ground values: it is no \
                            prediction of which one gives way";
                (ui.strong(format!("Feet at their resistance: {}", limits.len())))
                    .on_hover_text(more);
                for l in g.limits_in_words() {
                    coloured(ui, wide, &words.of(&l), colour);
                }
                ui.add_space(4.0);
            }
            for l in g.changes() {
                whole(ui, wide, &words.of(&l));
            }
            whole(ui, wide, &g.effort());
            coloured(ui, wide, CREEP, ui.visuals().weak_text_color());
            ui.add_space(4.0);
            let columns = [
                ("Load case", ""),
                ("Foot", ""),
                (
                    "Lowest",
                    "Below where it stood, mm; over all states of the feet",
                ),
                ("Highest", "Above where it stood, mm"),
                ("To the side", "mm"),
                ("Tilt", "Of the foundation, degrees"),
            ];
            let reach = g.reach();
            let mut t =
                Table::new(ui, "foundation-reach", columns.len()).resizable(ui, "foundation-reach");
            t.header(ui, &columns);
            t.rows(ui, reach.len(), None, |cells, k| {
                let r = &reach[k];
                cells.cell(|ui| ui.label(words.of(r.case)));
                cells.cell(|ui| ui.label(words.places.named(r.foot)));
                for v in [r.up[0], r.up[1], r.aside] {
                    cells.cell(|ui| ui.label(format!("{:.1} mm", 1e3 * v)));
                }
                cells.cell(|ui| ui.label(format!("{:.3}\u{b0}", r.tilt.to_degrees())));
            });
        });
    if here {
        list.header_response.scroll_to_me(Some(egui::Align::TOP));
    }
}

/// The table; the row clicked. How much and the verdict stand right beside the
/// place, always in view; of what is inside the concrete the method, as that
/// is what tells the rows apart.
fn table(
    ui: &mut egui::Ui,
    salt: &str,
    rows: &[Row],
    which: &[usize],
    of: Of,
    current: bool,
    picked: Option<usize>,
) -> Option<usize> {
    let is_inside = matches!(of, Of::Inside(_));
    let mut columns = vec![
        if is_inside {
            (
                "Where",
                "Click a row: the 3D view and the Section mark the piece that takes the most",
            )
        } else {
            (
                "Where",
                "Click a row: the 3D view marks the place, with the loads of its load case",
            )
        },
        match of {
            Of::Code => ("Usage", "Share of what the design code allows"),
            Of::Ground => (
                "Demand / resistance",
                "By the method with the lowest resistance, without any factor: no verdict",
            ),
            Of::Inside(_) => (
                "The most",
                "Of all load cases: a force or a stress, compared with nothing",
            ),
        },
    ];
    if of == Of::Code {
        columns.push(("Verdict", "The plugin's"));
    }
    let what = if of == Of::Code { "Clause" } else { "Method" };
    let at = if is_inside { 1 } else { columns.len() };
    columns.insert(at, (what, "What was looked at"));
    columns.push(("Load case", "The one that governs"));
    if is_inside {
        columns.push(("What it is", "The force or the stress"));
    }
    // (Widths set by hand are kept by the column's number.)
    let kind = match of {
        Of::Code => "-judged-first",
        Of::Ground => "-first",
        Of::Inside(_) => "",
    };
    let mut t = Table::new(ui, &format!("foundation-rows{salt}"), columns.len())
        .resizable(ui, &format!("foundation{kind}{salt}"));
    t.header(ui, &columns);
    let mut clicked = None;
    t.rows(ui, which.len(), None, |cells, n| {
        let k = which[n];
        let r = &rows[k];
        if cells
            .cell(|ui| ui.selectable_label(picked == Some(k), &r.place))
            .on_hover_text(&r.words)
            .clicked()
        {
            clicked = Some(k);
        }
        // (Over its table it is said already.)
        let short = match of {
            Of::Inside(title) => r.what.strip_prefix(title),
            _ => None,
        };
        let what = match short {
            Some(short) => crate::edit::capital(short),
            None => r.what.clone(),
        };
        let said = |cells: &mut Cells<'_>| {
            cells.cell(|ui| ui.label(&what)).on_hover_text(&r.words);
        };
        if is_inside {
            said(cells);
        }
        cells.cell(|ui| ui.label(&r.usage));
        if let Some(kept) = r.kept {
            cells.cell(|ui| {
                // (Out of date it is no verdict on what is there now.)
                if !current {
                    return ui.weak("out of date");
                }
                let colour = match kept {
                    Some(true) => ok_color(ui),
                    Some(false) => ui.visuals().error_fg_color,
                    None => ui.visuals().warn_fg_color,
                };
                ui.colored_label(colour, r.verdict)
            });
        }
        if !is_inside {
            said(cells);
        }
        cells.cell(|ui| ui.label(&r.case_said));
        if let Some(h) = &r.inside {
            cells.cell(|ui| ui.label(h));
        }
    });
    clicked
}

/// Asks where, writes the report and opens it: what to say of it.
fn save(host: &Host, text: &str) -> Option<(String, bool)> {
    save_as(host, text, ["Report", "html", "foundation.html"])
}

/// Writes `text` into a file asked for, of a kind with an extension and a
/// name proposed, and opens it.
pub(crate) fn save_as(
    host: &Host,
    text: &str,
    [kind, extension, name]: [&str; 3],
) -> Option<(String, bool)> {
    let file = rfd::FileDialog::new()
        .add_filter(kind, &[extension])
        .set_file_name(name)
        .save_file()?;
    let done = std::fs::write(&file, text)
        .map_err(|e| e.to_string())
        .and_then(|()| (host.open)(&file));
    Some(match done {
        Ok(()) => (format!("{kind} written: {}", file.display()), false),
        Err(e) => (format!("{}: {e}", file.display()), true),
    })
}
