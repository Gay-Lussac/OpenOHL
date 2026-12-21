// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Create the members from the outline** (2026-11-28, roadmap O49 stage
//! 2; built, in active development, not approved yet): Design › Create the
//! members from the outline… opens one window (the tool-window and
//! check-window patterns) that runs
//! [`ohl_structure_link::outline_members`] on a thread of its own — a
//! first section for every member without one from its role and length
//! (the program's own starting rule), groups proposed for the members
//! without one, then the member sizer from that start. The proposal is a
//! table: per group its role, its longest member, its first and final
//! choice, its usage and mass, a tick to take it. **Apply** writes the
//! ticked groups as one undo step; nothing is changed before. Escape
//! cancels (a run going on is stopped).

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use eframe::egui;
use ohl_core::budget::{Budget, CancelToken};
use ohl_structure_link::level_four::{self, LevelFour};
use ohl_structure_link::outline_members::{self as outline, Creation, Family, Role, Settings};
use ohl_structure_link::sizing;

use crate::app::StructureApp;

/// The manual's page of the window (page, anchor).
pub const CREATE_PAGE: (&str, &str) = ("user-guide/outline-members", CREATE_ANCHOR);
const CREATE_ANCHOR: &str = "create-the-members-from-the-outline";

/// The window's title.
pub const CREATE_TITLE: &str = "Create the members from the outline";

/// A proposal, worked out for the file's revision and the settings.
pub struct CreateResult {
    /// The file's revision.
    pub revision: u64,
    /// The settings it was worked out with.
    pub settings: Settings,
    /// The answer.
    pub creation: Creation,
}

/// A run going on.
struct Job {
    rx: Receiver<Result<Creation, String>>,
    cancel: CancelToken,
    step: Arc<Mutex<String>>,
    revision: u64,
    settings: Settings,
}

/// (O49 stage 4) What a level 2 → 4 run is worked out with: the
/// settings, the rounds, the time limit (minutes), Orient angles first
/// (question 21), the floors only where wider legs help (question 22).
pub type Level4Key = (Settings, usize, u32, bool, bool);

/// A level 2 → 4 run's answer, for the file's revision and its key.
pub struct Level4Result {
    /// The file's revision.
    pub revision: u64,
    /// What it was worked out with.
    pub key: Level4Key,
    /// The answer.
    pub run: LevelFour,
}

/// A level 2 → 4 run going on.
struct Job4 {
    rx: Receiver<Result<LevelFour, String>>,
    cancel: CancelToken,
    step: Arc<Mutex<String>>,
    revision: u64,
    key: Level4Key,
}

/// The Create the members from the outline window.
pub struct CreateWindow {
    /// The settings.
    pub settings: Settings,
    /// The proposal.
    pub result: Option<CreateResult>,
    /// The groups ticked to take.
    pub accepted: BTreeSet<String>,
    job: Option<Job>,
    /// Why there is no proposal.
    pub error: Option<String>,
    /// (O49 stage 4) Lay out the joints too: level 2 → 4 in one run.
    pub to_level_4: bool,
    /// Its most rounds after the first layout.
    pub rounds: usize,
    /// Its time limit, minutes.
    pub limit_min: u32,
    /// (Question 21) Orient angles before each layout.
    pub orient: bool,
    /// (Question 22) Floors only where wider legs help, kept where they
    /// paid.
    pub floors_where_helps: bool,
    /// Its answer.
    pub level4: Option<Level4Result>,
    job4: Option<Job4>,
}

impl CreateWindow {
    /// Closed: a run going on is stopped.
    pub fn cancel(&self) {
        if let Some(job) = &self.job {
            job.cancel.cancel();
        }
        if let Some(job) = &self.job4 {
            job.cancel.cancel();
        }
    }

    /// The level 2 → 4 run's key now.
    pub fn level4_key(&self) -> Level4Key {
        (
            self.settings.clone(),
            self.rounds,
            self.limit_min,
            self.orient,
            self.floors_where_helps,
        )
    }
}

const INTRO: &str = "Proposes a section for every member of the outline that has none — a first \
     choice from its role and length, then the lightest that passes the design check — and \
     groups for the members without one; nothing changes before Apply.";

const MORE: &str = "An outline (level 2) has its joints and members, but not every member has a \
     section. This window proposes them in four steps. (1) Each member's role: its class where \
     the file gives one; else what the body generator that made it says; else the shape — a leg \
     runs within 30° of the vertical in line from a foot, a member within 5° of the horizontal \
     is a horizontal, the rest are diagonals. (2) Groups: a member's group is kept; members \
     without one are proposed groups — the same role, pieces running on in line one part, mirror \
     images about the structure's x and y planes one group. (3) A first choice per group, the \
     program's own starting rule (not a design code's): the lightest section of the role's \
     family whose slenderness and stress stay within the starting values, with the forces of a \
     first solve. (4) The member sizer from that start (Choose the members): the lightest \
     section per group passing the design code's check, its limits and the joint-fit limits, the \
     forces solved again until the choice settles, a full run with the chosen sections. A \
     section given by hand is kept unless its group is ticked to be sized too. A group for which \
     no section of the library passes is not created: its members stay outline members and the \
     structure stays level 2 there. Apply writes, for the ticked groups, each member's section, \
     its proposed group and its class where it had none — one undo step.";

/// The height kept for the window's title, its first lines and its
/// buttons, always in sight.
const BUTTONS_ROOM: f32 = 230.0;

impl StructureApp {
    /// Opens the Create the members from the outline window.
    pub(crate) fn open_create_window(&mut self) {
        self.create_window = Some(CreateWindow {
            settings: Settings::default(),
            result: None,
            accepted: BTreeSet::new(),
            job: None,
            error: None,
            to_level_4: false,
            rounds: level_four::DEFAULT_ROUNDS,
            limit_min: (level_four::DEFAULT_TIME_LIMIT.as_secs() / 60) as u32,
            orient: level_four::ORIENT,
            floors_where_helps: level_four::FLOORS_WHERE_HELPS,
            level4: None,
            job4: None,
        });
    }

    /// (O49 stage 4) Starts a level 2 → 4 run on a thread of its own: the
    /// members created (or sized), the joints laid out with Lay out joints'
    /// settings as its window starts them, the loop.
    fn start_level_four(&mut self, w: &mut CreateWindow, ctx: &egui::Context) {
        let Some(lw) = self.new_layout_window(None) else {
            return;
        };
        let bolts = self.bolt_library();
        let layout = lw.settings(&bolts.0);
        let Some(f) = &self.file else {
            return;
        };
        let structure = f.structure().clone();
        let text = f.text();
        let revision = f.revision();
        let dir = f
            .path()
            .and_then(std::path::Path::parent)
            .map(std::path::Path::to_path_buf);
        let table = self.loads.table().clone();
        let recipes = self.loads.run_recipes().to_vec();
        let sections = self.loads.sections.clone();
        let key = w.level4_key();
        let settings = level_four::Settings {
            create: w.settings.clone(),
            rounds: w.rounds,
            time_limit: std::time::Duration::from_secs(u64::from(w.limit_min) * 60),
            orient: w.orient,
            floors_where_helps: w.floors_where_helps,
            ..level_four::Settings::default()
        };
        let cancel = CancelToken::new();
        let step = Arc::new(Mutex::new(String::from("starting")));
        let (tx, rx) = channel();
        let (c2, s2) = (cancel.clone(), step.clone());
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
            let r = level_four::run(
                &level_four::Input {
                    structure: &structure,
                    text: &text,
                    dir: dir.as_deref(),
                    sections: &sections,
                    bolts: &bolts.0,
                    table: &table,
                    recipes: &recipes,
                    cases: &cases,
                    layout: &layout,
                },
                &settings,
                &Budget::new().cancel_token(c2),
                &|x| {
                    if let Ok(mut s) = s2.lock() {
                        *s = x.to_owned();
                    }
                    ctx2.request_repaint();
                },
            );
            let _ = tx.send(r);
            ctx2.request_repaint();
        });
        w.error = None;
        w.job4 = Some(Job4 {
            rx,
            cancel,
            step,
            revision,
            key,
        });
    }

    /// Why the creation cannot run now (none: it can).
    fn create_blocked(&mut self) -> Option<String> {
        let Some(f) = &self.file else {
            return Some("Open a structure first".into());
        };
        let t = f.structure();
        if t.members.is_empty() {
            return Some("No member yet: build the outline first".into());
        }
        if outline::bare_members(t) == 0 {
            return Some(
                "Every member has a section already: Design › Choose the members… sizes them"
                    .into(),
            );
        }
        if !t.nodes.iter().any(|n| n.support.is_some()) {
            return Some(
                "No supported joint: set the supports first (Design › Support the feet)".into(),
            );
        }
        self.loads.refresh(f);
        if self.loads.table().cases().is_empty() {
            return Some(
                "No load case yet: Loads › Load case editor (from the line, or typed by hand)"
                    .into(),
            );
        }
        None
    }

    /// Starts the creation on a thread of its own.
    fn start_creating(&mut self, w: &mut CreateWindow, ctx: &egui::Context) {
        let Some(f) = &self.file else {
            return;
        };
        let structure = f.structure().clone();
        let text = f.text();
        let revision = f.revision();
        let dir = f
            .path()
            .and_then(std::path::Path::parent)
            .map(std::path::Path::to_path_buf);
        let table = self.loads.table().clone();
        let recipes = self.loads.run_recipes().to_vec();
        let sections = self.loads.sections.clone();
        let settings = w.settings.clone();
        let cancel = CancelToken::new();
        let step = Arc::new(Mutex::new(String::from("starting")));
        let (tx, rx) = channel();
        let (c2, s2, set2) = (cancel.clone(), step.clone(), settings.clone());
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let cases = ohl_structure_link::cases_to_run(&table, &recipes, None);
            let r = outline::create(
                &outline::Input {
                    structure: &structure,
                    text: &text,
                    dir: dir.as_deref(),
                    sections: &sections,
                    table: &table,
                    recipes: &recipes,
                    cases: &cases,
                    settings: &set2,
                },
                &Budget::new().cancel_token(c2),
                &|x| {
                    if let Ok(mut s) = s2.lock() {
                        *s = x.to_owned();
                    }
                    ctx2.request_repaint();
                },
            );
            let _ = tx.send(r);
            ctx2.request_repaint();
        });
        w.error = None;
        w.job = Some(Job {
            rx,
            cancel,
            step,
            revision,
            settings,
        });
    }

    /// The Create the members from the outline window
    /// ([`Self::open_create_window`]); its page of the manual:
    /// [`CREATE_PAGE`].
    pub(crate) fn create_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.create_window.take() else {
            return;
        };
        let Some(revision) = self.file.as_ref().map(|f| f.revision()) else {
            return;
        };
        if let Some(job) = &w.job {
            match job.rx.try_recv() {
                Ok(r) => {
                    let job = w.job.take().expect("a job");
                    match r {
                        Ok(creation) => {
                            w.accepted = creation.takeable().into_iter().collect();
                            w.result = Some(CreateResult {
                                revision: job.revision,
                                settings: job.settings,
                                creation,
                            });
                        }
                        Err(e) => w.error = Some(e),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(_) => w.job = None,
            }
        }
        if let Some(job) = &w.job4 {
            match job.rx.try_recv() {
                Ok(r) => {
                    let job = w.job4.take().expect("a job");
                    match r {
                        Ok(run) => {
                            w.level4 = Some(Level4Result {
                                revision: job.revision,
                                key: job.key,
                                run,
                            });
                        }
                        Err(e) => w.error = Some(e),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(_) => w.job4 = None,
            }
        }
        // The file's groups with a section (given by hand): each may be
        // ticked to be sized too.
        let given: Vec<String> = self
            .file
            .as_ref()
            .map(|f| {
                ohl_structure_edit::groups(f.structure())
                    .into_iter()
                    .filter(|g| g.section.is_some())
                    .map(|g| g.name)
                    .collect()
            })
            .unwrap_or_default();
        let families = outline::families(&self.loads.sections);
        let default = outline::default_family(&self.loads.sections);
        let blocked = self.create_blocked();
        let gaps = self.choice_gaps();
        let mut bring = None;
        let fresh4 = w.to_level_4
            && w.level4
                .as_ref()
                .is_some_and(|r| r.revision == revision && r.key == w.level4_key());
        let fresh = !w.to_level_4
            && w.result
                .as_ref()
                .is_some_and(|r| r.revision == revision && r.settings == w.settings);
        let estimate = self
            .file
            .as_ref()
            .map(|f| level_four::estimate(f.structure(), w.rounds, w.orient));
        let busy = w.job.is_some() || w.job4.is_some();
        let mut open = true;
        let mut run = false;
        let mut apply = false;
        let mut apply4 = false;
        let mut cancel = false;
        egui::Window::new(CREATE_TITLE)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(820.0)
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(ui, INTRO, MORE, CREATE_ANCHOR, || {
                    crate::help::open_section(CREATE_PAGE.0, CREATE_PAGE.1)
                });
                // Everything but the buttons scrolls on a small screen: with a
                // result, Apply stood below its lower edge, out of reach.
                egui::ScrollArea::vertical()
                    .id_salt("create-all")
                    .auto_shrink([false, true])
                    .max_height((ctx.content_rect().height() - BUTTONS_ROOM).max(200.0))
                    .show(ui, |ui| {
                        let last = w.result.as_ref().map(|r| &r.creation);
                        setup(
                            ui,
                            &mut w.settings,
                            &given,
                            &families,
                            default.as_ref(),
                            last,
                        );
                        level4_setup(
                            ui,
                            &mut w.to_level_4,
                            &mut w.rounds,
                            &mut w.limit_min,
                            (&mut w.orient, &mut w.floors_where_helps),
                            estimate,
                            w.level4.as_ref().map(|r| &r.run),
                        );
                        ui.separator();
                        bring = crate::choices::gaps_ui(ui, &gaps);
                        if let Some(b) = &blocked {
                            crate::app::error_label(ui, b.as_str());
                        }
                        if let Some(e) = &w.error {
                            egui::ScrollArea::vertical()
                                .id_salt("create-error")
                                .max_height(90.0)
                                .show(ui, |ui| crate::app::error_label(ui, e.as_str()));
                        }
                        if let Some(job) = &w.job4 {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(format!(
                                    "Level 2 to 4… {}",
                                    job.step.lock().map(|s| s.clone()).unwrap_or_default()
                                ));
                            });
                        } else if w.to_level_4 {
                            if let Some(r) = &w.level4 {
                                if !fresh4 {
                                    ui.label(
                                egui::RichText::new(
                                    "The structure or the settings changed since: run again \
                                     before applying.",
                                )
                                .color(ui.visuals().warn_fg_color),
                            );
                                }
                                level4_report(ui, &r.run);
                            }
                        } else if let Some(job) = &w.job {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(format!(
                                    "Creating… {}",
                                    job.step.lock().map(|s| s.clone()).unwrap_or_default()
                                ));
                            });
                        } else if let Some(r) = &w.result {
                            if !fresh {
                                ui.label(
                                    egui::RichText::new(
                                        "The structure or the settings changed since: create again \
                                 before applying.",
                                    )
                                    .color(ui.visuals().warn_fg_color),
                                );
                            }
                            proposal(ui, &r.creation, &mut w.accepted);
                        }
                    });
                use ohl_ui::tool_window::{Keys, Pressed, buttons};
                let n = w.result.as_ref().map_or(0, |r| {
                    r.creation
                        .groups
                        .iter()
                        .filter(|g| g.takeable && w.accepted.contains(&g.name))
                        .count()
                });
                let (label, enabled, why) = if fresh4 {
                    ("Apply (the best round)".to_owned(), true, "")
                } else if fresh {
                    (
                        format!("Apply ({n} group(s))"),
                        n > 0,
                        "No group ticked, or none that can be created",
                    )
                } else {
                    (
                        if w.to_level_4 {
                            "Create and lay out the joints".to_owned()
                        } else {
                            "Create the members".to_owned()
                        },
                        blocked.is_none() && !busy,
                        if busy {
                            "Running: the window shows each step"
                        } else {
                            "The line above says why"
                        },
                    )
                };
                match buttons(ui, &label, enabled, Some(why), Keys::Escape) {
                    Some(Pressed::Action) if fresh4 => apply4 = true,
                    Some(Pressed::Action) if fresh => apply = true,
                    Some(Pressed::Action) => run = true,
                    Some(Pressed::Cancel) => cancel = true,
                    None => {}
                }
                if (fresh || fresh4)
                    && ui
                        .small_button("Create again")
                        .on_hover_text("Runs again with the settings above")
                        .clicked()
                {
                    run = true;
                }
            });
        if let Some(g) = bring
            && self.bring_example(g)
        {
            // Worked out without it.
            (w.result, w.level4) = (None, None);
        }
        if run && !busy && blocked.is_none() {
            if w.to_level_4 {
                self.start_level_four(&mut w, ctx);
            } else {
                self.start_creating(&mut w, ctx);
            }
        }
        if apply4 && let Some(r) = &w.level4 {
            let best = &r.run.rounds[r.run.best];
            let new = r.run.text.clone();
            if let Some(f) = self.file.as_mut() {
                // The layout's own run: not laid out once more after it (that
                // undid what the round had found: 24 joints whole shown, 6
                // in the file).
                f.edit_alone(
                    "Create the members and lay out the joints (level 2 to 4)",
                    |doc, _| {
                        if let Ok(d) = new.parse::<toml_edit::DocumentMut>() {
                            *doc = d;
                        }
                    },
                );
            }
            self.message = Some((
                format!(
                    "level 2 to 4 applied (one undo step): round {} of {}, {} joint(s) whole, {} \
                     left for a person to check; run Results to see the members' and the joints' \
                     checks",
                    r.run.best + 1,
                    r.run.rounds.len(),
                    best.whole,
                    best.left
                ),
                false,
            ));
            return;
        }
        if apply && let Some(r) = &w.result {
            let accepted: Vec<String> = w.accepted.iter().cloned().collect();
            let taken: Vec<&outline::Created> = r
                .creation
                .groups
                .iter()
                .filter(|g| g.takeable && w.accepted.contains(&g.name))
                .collect();
            let (n, members) = (
                taken.len(),
                taken.iter().map(|g| g.bare.len()).sum::<usize>(),
            );
            let text = self.file.as_ref().map(|f| f.text()).unwrap_or_default();
            match outline::apply(&text, &r.creation, &accepted) {
                Ok(new) => {
                    // Their angles turned as Orient angles turns them.
                    let ids = taken.iter().flat_map(|g| g.bare.iter().cloned()).collect();
                    let (new, turned) = self.turn_new(new, &ids);
                    if let Some(f) = self.file.as_mut() {
                        f.edit(
                            &format!("Create the members from the outline ({n} group(s))"),
                            |doc, _| {
                                if let Ok(d) = new.parse::<toml_edit::DocumentMut>() {
                                    *doc = d;
                                }
                            },
                        );
                    }
                    let left = self
                        .file
                        .as_ref()
                        .map_or(0, |f| outline::bare_members(f.structure()));
                    self.message = Some((
                        format!(
                            "{members} member(s) created in {n} group(s) (one undo step){turned}{}; \
                             run Results to see the structure's usage",
                            if left > 0 {
                                format!(
                                    "; {left} member(s) still without a section: the structure \
                                     stays level 2"
                                )
                            } else {
                                String::new()
                            }
                        ),
                        false,
                    ));
                    return;
                }
                Err(e) => w.error = Some(e),
            }
        }
        if !open || cancel {
            w.cancel();
            return;
        }
        self.create_window = Some(w);
    }
}

/// (O49 question 21) What *Orient angles before each layout* does.
const ORIENT_HELP: &str = "On: before each layout, Design › Orient angles turns the angles of \
     the round's level 3 file from the tower's shape and its joints' planes (its own defaults; \
     the rolls in the file are replaced — in this run the program chooses the members' rolls \
     as it chooses their sections; joint details given by hand are kept). Most joints a fresh \
     level 3 file leaves are ends lying off the face they bolt onto. Each round says the \
     angles it turned. Off: the rolls as the file gives them. Measured on eight real towers \
     (every tower gained): from their outlines 1 338 instead of 624 joints whole, 161.6 instead \
     of 149.8 t of member steel; from their real sections 1 425 instead of 694, 152.0 instead \
     of 149.4 t; about 2.3 to 2.6 times the processor time (the layout plans many more ends \
     in depth).";

/// (O49 question 22) What *Floors only where wider legs help* does.
const FLOORS_HELP: &str = "On: a joint left asks its host member wider legs only where wider \
     legs can help — an end left for a bolt or an edge distance that does not fit, a clash, \
     or no room (not for an end's own roll, plane or length, a form, or a value given by \
     hand) — and a floor is kept into the next round only where its joints laid out better \
     (fewer ends left); a floor that did not pay is dropped and its member not asked again in \
     the run (said). Off: every joint left asks, every floor is kept. Measured on eight real \
     towers: from their outlines 624 instead of 753 joints whole, 149.8 instead of 210.5 t of \
     member steel (−5 % time); from their real sections 694 instead of 881, 149.4 instead of \
     221.3 t (−20 % time).";

/// (O49 stage 4) Section 5: lay out the joints too — the tick, the rounds,
/// the time limit, the estimate before the run and the last run's time.
fn level4_setup(
    ui: &mut egui::Ui,
    on: &mut bool,
    rounds: &mut usize,
    limit_min: &mut u32,
    (orient, floors_where_helps): (&mut bool, &mut bool),
    estimate: Option<f64>,
    last: Option<&LevelFour>,
) {
    let help = "On: one run creates the members (as above; a structure whose members all have a section \
         is sized instead), lays out every joint (Lay out joints, with the settings its window \
         starts with), and then loops: each joint left not whole (with the tick below, only for a reason \
         wider legs can help) asks room — the member its ends bolt onto gets a floor, legs one millimetre wider than now (the next wider legs of its \
         family) — the members are sized again with the floors (every group, the floored ones \
         only from wider sections) and the joints laid out again. It stops when every joint is \
         whole, after two rounds in a row that gain no joint whole, when no new floor is asked or \
         no group changes, at the most rounds or at the time limit. \
         The best round (the most joints whole, then the least member steel) is the answer, \
         said; Apply writes its file as one undo step. The floors are kept within the run only \
         (never written). Lay out joints itself is unchanged.";
    egui::CollapsingHeader::new("5. Level 2 to 4: lay out the joints too")
        .id_salt("create-level4-fold")
        .show(ui, |ui| {
            ui.checkbox(on, "Lay out the joints too (level 2 to 4)")
                .on_hover_text(help);
            ui.add_enabled_ui(*on, |ui| {
                ui.horizontal(|ui| {
            ohl_ui::tool_window::label(
                ui,
                "Rounds at most",
                "Default 3: after the first layout, at most this many times the members sized \
                 again with the floors and the joints laid out again. 0: create (or size) and \
                 lay out once. Each round adds one sizing and one layout of every joint.",
            );
            ui.add(egui::DragValue::new(rounds).range(0..=10));
            ohl_ui::tool_window::label(
                ui,
                "Time limit (min)",
                "Default 60 min. Looked at between the steps: a layout once started runs to \
                 its end, a sizing past the limit is stopped; the best round so far is kept, \
                 said.",
            );
            ui.add(egui::DragValue::new(limit_min).range(1..=1440));
        });
                ui.checkbox(orient, "Orient angles before each layout")
                    .on_hover_text(ORIENT_HELP);
                ui.checkbox(floors_where_helps, "Floors only where wider legs help")
                    .on_hover_text(FLOORS_HELP);
                if let Some(e) = estimate {
                    ui.label(
                        egui::RichText::new(format!(
                            "Estimated: at most about {} of processor time with every round (the \
                     rates measured on eight real towers from level 2 to 4: per member {:.2} s \
                     creating, {:.2} s sizing, per joint {:.2} s laying out{}); the loop often \
                     ends sooner (it stops after two rounds in a row that gain no joint whole).",
                            level_four::duration_words(e),
                            level_four::CREATE_S_PER_MEMBER,
                            level_four::SIZE_S_PER_MEMBER,
                            level_four::LAYOUT_S_PER_JOINT,
                            if *orient {
                                format!(
                                    ", {:.0} times that with Orient angles first",
                                    level_four::ORIENT_LAYOUT_FACTOR
                                )
                            } else {
                                String::new()
                            }
                        ))
                        .small(),
                    );
                }
            });
        });
    if let Some(r) = last {
        ui.label(
            egui::RichText::new(format!(
                "Last run: {} round(s) laid out, {:.0} s in all (measured)",
                r.rounds.len(),
                r.took.as_secs_f64()
            ))
            .small(),
        );
    }
}

/// (O49 stage 4) A level 2 → 4 run's report: per round its counts, the
/// best, why it ended, the floors, the joints left.
fn level4_report(ui: &mut egui::Ui, r: &LevelFour) {
    egui::Grid::new("level4-rounds")
        .striped(true)
        .show(ui, |ui| {
            for h in [
                "round",
                "joints whole",
                "left",
                "member steel",
                "groups changed",
                "floors",
                "sizing",
                "layout",
            ] {
                crate::style::header(ui, h, "");
            }
            ui.end_row();
            for (k, x) in r.rounds.iter().enumerate() {
                ui.label(if k == r.best {
                    format!("{} (best)", k + 1)
                } else {
                    (k + 1).to_string()
                });
                ui.label(x.whole.to_string());
                ui.label(x.left.to_string());
                ui.label(format!("{:.0} kg", x.mass));
                ui.label(x.changed.to_string());
                ui.label(x.floors.to_string());
                ui.label(format!("{:.0} s", x.took[0].as_secs_f64()));
                ui.label(format!("{:.0} s", x.took[1].as_secs_f64()));
                ui.end_row();
            }
        });
    ui.label(format!(
        "Ended: {}; {:.0} s in all.",
        r.ended,
        r.took.as_secs_f64()
    ));
    if r.bare > 0 {
        crate::app::error_label(ui, level_four::not_passing(r.bare));
    }
    let best = &r.rounds[r.best];
    if best.over_target > 0 {
        crate::app::error_label(
            ui,
            format!(
                "{} member(s) above the target in the best round's sizing: see Results",
                best.over_target
            ),
        );
    }
    egui::CollapsingHeader::new(format!(
        "The report ({} floor(s), {} joint(s) left)",
        r.floors.len(),
        r.left.len()
    ))
    .id_salt("level4-report")
    .show(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("level4-lines")
            .max_height(180.0)
            .show(ui, |ui| {
                for l in level_four::summary(r) {
                    ui.label(egui::RichText::new(l).small());
                }
            });
    });
}

/// A setting's measured effect and time, from the last run (none yet:
/// said), small under it.
fn effect(ui: &mut egui::Ui, last: Option<&Creation>, words: impl Fn(&Creation) -> String) {
    let text = last.map_or_else(
        || "Effect and time: shown after the first run (measured in it).".to_owned(),
        |c| format!("Last run: {}", words(c)),
    );
    ui.label(egui::RichText::new(text).small());
}

/// A role's name with a capital, in the plural.
fn role_words(r: Role) -> &'static str {
    match r {
        Role::Leg => "Legs",
        Role::Diagonal => "Diagonals",
        Role::Horizontal => "Horizontals",
        Role::Redundant => "Redundants",
    }
}

/// The numbered setup (`last`: the last proposal, for each setting's
/// measured effect and time).
fn setup(
    ui: &mut egui::Ui,
    s: &mut Settings,
    given: &[String],
    families: &[(Family, usize)],
    default: Option<&Family>,
    last: Option<&Creation>,
) {
    ohl_ui::tool_window::heading(
        ui,
        "1. Starting rule",
        "The first choice per group — the program's own starting rule, not a design code's: the \
         lightest section of the role's family whose slenderness L_k/r (the member's buckling \
         length over the section's least radius of gyration) is at most the role's value and \
         whose largest axial force (a first solve with the slenderness choice) is at most the \
         share of A·f_y. It is where the member sizer starts and what a group goes back to when \
         the structure does not solve with a lighter choice; the final choice is the sizer's. \
         Lower values start heavier. The line under the fields says the last run's effect and \
         the first choice's time, measured in it.",
    );
    ui.horizontal_wrapped(|ui| {
        ohl_ui::tool_window::label(
            ui,
            "L_k/r at most",
            "Defaults 100 (legs), 150 (diagonals, horizontals), 200 (redundants): the program's \
             own starting values, each below the slenderness limits of the bundled codes. No \
             section of the family reaching it: the heaviest is taken to start with, said.",
        );
        for r in Role::ALL {
            ui.label(role_words(r).to_lowercase());
            ui.add(
                egui::DragValue::new(&mut s.start_slenderness[r.place()])
                    .range(20.0..=400.0)
                    .speed(1.0),
            );
        }
    });
    ui.horizontal(|ui| {
        ohl_ui::tool_window::label(
            ui,
            "Force at most (% of A·f_y)",
            "Default 50 %: the program's own starting value — room for the buckling reduction \
             and the net section, which the design code's check then works out.",
        );
        let mut pct = s.start_stress * 100.0;
        if ui
            .add(
                egui::DragValue::new(&mut pct)
                    .range(5.0..=100.0)
                    .speed(1.0)
                    .suffix(" %"),
            )
            .changed()
        {
            s.start_stress = pct / 100.0;
        }
    });
    effect(ui, last, |c| c.start_effect.clone());
    ohl_ui::tool_window::heading(
        ui,
        "2. Groups",
        "A group gets one section (the fabrication's repetition). A member's group in the file \
         is kept. On: the members without a group are proposed groups — the same role, pieces \
         running on in line (within 1°) one part, mirror images about the structure's x and y \
         planes one group, named leg-1, diagonal-3… bottom up; written with Apply, yours to \
         change. Off: each such member gets its own section (lighter, many different sections), \
         no group written.",
    );
    ui.checkbox(
        &mut s.propose_groups,
        "Propose groups for the members without one",
    );
    // (O49, the gap of 2026-12-09) The longest piece of a proposed leg
    // group: this window's value wins over the detailing practice's.
    ui.horizontal(|ui| {
        let mut on = s.longest_piece.is_some();
        if ui
            .add_enabled(
                s.propose_groups,
                egui::Checkbox::new(&mut on, "Splice proposed legs: longest piece"),
            )
            .on_hover_text(
                "The shop's longest bar, m (1 to 30): a proposed leg group running on in line \
                 longer than it is spliced at a joint, from its lowest end up — lighter legs \
                 higher up, more groups. Off: the detailing practice's longest piece where it \
                 gives one (Design › Detailing practice, section 6), else a leg in line is one \
                 group. On: this value, whatever the practice says. No extra time.",
            )
            .changed()
        {
            s.longest_piece = on.then_some(12.0);
        }
        if let Some(l) = s.longest_piece.as_mut() {
            ui.add(
                egui::DragValue::new(l)
                    .range(1.0..=30.0)
                    .speed(0.1)
                    .suffix(" m"),
            );
        }
    });
    effect(ui, last, |c| c.groups_effect.clone());
    if !given.is_empty() {
        egui::CollapsingHeader::new("Sections given by hand")
            .id_salt("create-given")
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Kept as they are. Tick a group to have the member sizer choose its \
                         section too (the lightest passing, from its own section's family).",
                    )
                    .small(),
                );
                egui::ScrollArea::vertical()
                    .id_salt("create-given-list")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        for g in given {
                            let mut on = s.replace.iter().any(|x| x == g);
                            if ui.checkbox(&mut on, format!("Replace {g}")).changed() {
                                if on {
                                    s.replace.push(g.clone());
                                } else {
                                    s.replace.retain(|x| x != g);
                                }
                            }
                        }
                    });
            });
    }
    egui::CollapsingHeader::new("3. Section families")
        .id_salt("create-families-fold")
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "The sections a role's members are chosen from: a shape and a steel of the \
                     project's section library (the default: its equal angles of the steel most \
                     of them have). A group stays in its family through the member sizer. The \
                     time grows with the family's size (one check per section tried).",
                )
                .small(),
            );
            egui::Grid::new("create-families").show(ui, |ui| {
                for r in Role::ALL {
                    ui.label(role_words(r));
                    let current = s.families[r.place()].clone();
                    let text = match (&current, default) {
                        (Some(f), _) => f.words(),
                        (None, Some(d)) => format!("the default ({})", d.words()),
                        (None, None) => "no section in the library".to_owned(),
                    };
                    egui::ComboBox::from_id_salt(("create-family", r.place()))
                        .selected_text(text)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.families[r.place()], None, "the default");
                            for (f, n) in families {
                                ui.selectable_value(
                                    &mut s.families[r.place()],
                                    Some(f.clone()),
                                    format!("{} ({n} section(s))", f.words()),
                                );
                            }
                        });
                    ui.end_row();
                }
            });
        });
    effect(ui, last, |c| format!("families: {}", c.families_effect));
    egui::CollapsingHeader::new("4. Check and limits (the member sizer)")
        .id_salt("create-sizer")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ohl_ui::tool_window::label(
                    ui,
                    "Target usage (%)",
                    "Default 100 % (the most allowed). The largest usage a chosen section may \
                     have in any load case, by the structure's design code. Lower keeps a \
                     reserve: heavier sections; the time hardly changes.",
                );
                let mut pct = s.sizing.target * 100.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut pct)
                            .range(10.0..=100.0)
                            .speed(1.0)
                            .suffix(" %"),
                    )
                    .changed()
                {
                    s.sizing.target = pct / 100.0;
                }
            });
            effect(ui, last, |c| c.sizing.target_effect.clone());
            ui.checkbox(&mut s.sizing.joint_fit, "Keep to the joint-fit limits")
                .on_hover_text(
                    "On (the default): a section whose leg cannot take its bolt, a member too \
                     short for its bolts or one no listed plate takes is not taken where a \
                     connectable one passes. A member without bolts is checked with OpenOHL's \
                     default bolt for it (the structure's bolt library). No extra time.",
                );
            effect(ui, last, |c| c.sizing.fit_effect.clone());
            ui.horizontal(|ui| {
                ohl_ui::tool_window::label(
                    ui,
                    "Rounds at most",
                    "Default 10. Each round solves every load case with the sections chosen and \
                     chooses again. Time: one solve of every case and one check per section \
                     tried, per round.",
                );
                ui.add(egui::DragValue::new(&mut s.sizing.rounds).range(sizing::MIN_ROUNDS..=50));
            });
            effect(ui, last, |c| {
                format!(
                    "{} round(s){}; {:.1} s in all",
                    c.sizing.rounds.len(),
                    match &c.sizing.settled {
                        sizing::Settled::Settled => ", settled",
                        _ => ", not settled",
                    },
                    c.took.as_secs_f64()
                )
            });
        });
}

/// A usage in percent.
fn pct(u: Option<f64>) -> String {
    u.map_or("–".to_owned(), |u| format!("{:.0} %", u * 100.0))
}

/// The proposal: the totals, the notes, the table.
fn proposal(ui: &mut egui::Ui, c: &Creation, accepted: &mut BTreeSet<String>) {
    let s = &c.sizing;
    let bare: usize = c.groups.iter().map(|g| g.bare.len()).sum();
    ui.label(format!(
        "{} of {bare} member(s) without a section can be created, in {} group(s): mass {:.0} kg, \
         largest usage {}, joint-fit problems {}. Worked out in {:.1} s ({} round(s); measured).",
        bare - c.left_bare(),
        c.groups
            .iter()
            .filter(|g| g.takeable && !g.bare.is_empty())
            .count(),
        s.mass[1],
        pct(s.usage[1]),
        s.fit[1],
        c.took.as_secs_f64(),
        s.rounds.len()
    ));
    let warn = ui.visuals().warn_fg_color;
    if c.left_bare() > 0 {
        ui.label(
            egui::RichText::new(format!(
                "{} member(s) stay outline members (no section of the library passes for their \
                 group): the structure stays level 2 until they have a section.",
                c.left_bare()
            ))
            .color(warn),
        );
    }
    match &s.settled {
        sizing::Settled::Settled => {}
        sizing::Settled::Cycle(x) | sizing::Settled::NotSettled(x) => {
            ui.label(egui::RichText::new(x).color(warn));
        }
    }
    // The notes: NOT ON THE SAFE SIDE in a box of their own (always
    // shown first), the rest in another; both of a fixed height (long
    // reports scroll, the window stays closable).
    let all: Vec<&String> = c.notes.iter().chain(&s.notes).collect();
    let (safe, other): (Vec<&String>, Vec<&String>) = all
        .into_iter()
        .partition(|n| n.starts_with("NOT ON THE SAFE SIDE"));
    if !safe.is_empty() {
        egui::ScrollArea::vertical()
            .id_salt("create-safe")
            .max_height(70.0)
            .show(ui, |ui| {
                for n in safe {
                    ui.label(egui::RichText::new(n).color(warn));
                }
            });
    }
    egui::ScrollArea::vertical()
        .id_salt("create-notes")
        .max_height(60.0)
        .show(ui, |ui| {
            for n in other {
                ui.label(egui::RichText::new(n).small());
            }
        });
    if !s.over_target.is_empty() {
        ui.label(
            egui::RichText::new(format!(
                "{} member(s) above the target in the run with the chosen sections:",
                s.over_target.len()
            ))
            .color(warn),
        );
        egui::ScrollArea::vertical()
            .id_salt("create-over")
            .max_height(70.0)
            .show(ui, |ui| {
                for o in &s.over_target {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {:.0} % in {} ({})",
                            o.member,
                            o.usage * 100.0,
                            o.case,
                            o.governs
                        ))
                        .color(warn),
                    );
                }
            });
    }
    ui.horizontal(|ui| {
        if ui.small_button("Tick all").clicked() {
            accepted.extend(c.takeable());
        }
        if ui.small_button("Untick all").clicked() {
            accepted.clear();
        }
    });
    egui::ScrollArea::both()
        .id_salt("create-table")
        .max_height(220.0)
        .show(ui, |ui| {
            egui::Grid::new("create-grid")
                .striped(true)
                .min_col_width(24.0)
                .show(ui, |ui| {
                    for h in [
                        "Take",
                        "Group",
                        "Role",
                        "Members",
                        "Longest (m)",
                        "First choice",
                        "Final choice",
                        "Usage",
                        "Mass (kg)",
                        "Joint fit",
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for (x, g) in s.groups.iter().zip(&c.groups) {
                        let mut on = accepted.contains(&g.name);
                        let r = ui
                            .add_enabled(g.takeable, egui::Checkbox::without_text(&mut on))
                            .on_disabled_hover_text(
                                g.said.as_deref().unwrap_or("Nothing to take for it"),
                            );
                        if r.changed() {
                            if on {
                                accepted.insert(g.name.clone());
                            } else {
                                accepted.remove(&g.name);
                            }
                        }
                        ui.label(if g.proposed {
                            format!("{} (proposed)", g.name)
                        } else {
                            g.name.clone()
                        })
                        .on_hover_text(x.group.members.join(", "));
                        ui.label(match g.role_from {
                            outline::RoleFrom::Class => g.role.as_str().to_owned(),
                            outline::RoleFrom::Generator => {
                                format!("{} (generator)", g.role.as_str())
                            }
                            outline::RoleFrom::Shape => format!("{} (shape)", g.role.as_str()),
                        })
                        .on_hover_text(
                            "The role: from the member's class, else from the body generator \
                             that made it, else from the shape — written as its class with Apply \
                             where it had none",
                        );
                        ui.label(x.group.members.len().to_string());
                        ui.label(format!("{:.2}", g.longest));
                        ui.label(&g.first).on_hover_text(&g.first_why);
                        let created = g.takeable || g.bare.is_empty();
                        let last = if created {
                            egui::RichText::new(&x.to)
                        } else {
                            egui::RichText::new("none passes").color(warn)
                        };
                        let mut why = x.why.clone();
                        if let Some(w) = &g.said {
                            why = format!("{w}\n{why}");
                        }
                        if let Some(w) = &x.without_fit {
                            why.push_str(&format!("; without the joint-fit limits: {w}"));
                        }
                        ui.label(last).on_hover_text(why);
                        let usage = egui::RichText::new(pct(x.usage[1]));
                        ui.label(if x.over_target {
                            usage.color(warn)
                        } else {
                            usage
                        })
                        .on_hover_text(format!(
                            "{} — with the first choice {}",
                            x.governs,
                            pct(x.usage[0])
                        ));
                        ui.label(format!("{:.1}", x.mass[1]))
                            .on_hover_text(format!("With the first choice {:.1} kg", x.mass[0]));
                        let fit = egui::RichText::new(x.fit[1].to_string());
                        ui.label(if x.fit[1] > 0 { fit.color(warn) } else { fit })
                            .on_hover_text(if x.problems[1].is_empty() {
                                "No joint-fit problem with the final choice".to_owned()
                            } else {
                                x.problems[1].join("\n")
                            });
                        ui.end_row();
                    }
                });
        });
}
