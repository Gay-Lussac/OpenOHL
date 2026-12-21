// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **The run of Lay out joints** ([`crate::layout_window`]; decided
//! 2026-12-11: *"it starts computing as soon as i open the window … without
//! a loading bar"*): made when *Run* is pressed, never on opening, on a
//! thread of its own and on a copy of the file ([`work_out`]), its progress
//! read every frame while it works ([`show_running`]) and stopped by
//! *Cancel the run* ([`Running`]). A run cancelled keeps nothing: its joints
//! are planned again pass after pass, so a joint planned early is not final
//! before the last pass (said in the window).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;
use ohl_structure_link::progress::Progress;
use ohl_structure_link::{LayoutSettings, RunAsk};

use crate::layout_estimate::{Estimate, about, clock};
use crate::layout_window::{
    Preview, counts_at, helps_at, proposed_turns, reach_of, run_counts, turn_key, with_plane_turns,
    with_turns,
};

/// The run's stack, bytes: a layout's run needs a main thread's, and more.
const STACK: usize = 64 << 20;

/// What a run ended with: the preview; or why there is none (`None`: it was
/// cancelled).
type Ended = Result<Preview, Option<String>>;

/// A run being worked out. Dropped (the window closed): the run stops.
pub struct Running {
    /// What it has done so far, and its Cancel.
    pub progress: Arc<Progress>,
    /// Joints asked.
    pub joints: usize,
    /// How long it was estimated to take (none: no time known yet).
    pub estimate: Option<Estimate>,
    /// Solve the clashes after the run is on.
    pub solve_left: bool,
    /// The plates' thickness by the checks, with load cases.
    pub by_checks: bool,
    rx: Receiver<Ended>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.progress.cancel();
    }
}

impl Running {
    /// Starts the run of `inputs` on a thread of its own.
    pub fn start(
        inputs: RunInputs,
        estimate: Option<Estimate>,
        solve_left: bool,
        by_checks: bool,
    ) -> Result<Self, String> {
        let progress = Progress::new();
        let watched = Arc::clone(&progress);
        let joints = inputs.joints.len();
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("lay out joints".into())
            .stack_size(STACK)
            .spawn(move || {
                let _watch = ohl_structure_link::progress::watch(&watched);
                let r = match ohl_structure_link::progress::catch(|| work_out(inputs)) {
                    Ok(Ok(mut p)) => {
                        p.seconds = watched.now().seconds;
                        p.steps = watched.steps();
                        Ok(p)
                    }
                    Ok(Err(e)) => Err(Some(e)),
                    Err(e) => Err(e),
                };
                let _ = tx.send(r);
            })
            .map_err(|e| format!("the run could not start: {e}"))?;
        Ok(Self {
            progress,
            joints,
            estimate,
            solve_left,
            by_checks,
            rx,
        })
    }

    /// What the run ended with; none while it works.
    pub fn ended(&self) -> Option<Ended> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Some(
                "the run stopped without a result (a fault in the program)".into(),
            ))),
        }
    }
}

/// How far along a run is, 0 to 1: its time against the estimate (never
/// full before it ends).
pub fn fraction(seconds: f64, estimate: Estimate) -> f32 {
    (seconds / estimate.seconds.max(1e-3)).clamp(0.0, 0.97) as f32
}

/// The time left in words: "about 3 min left", "longer than estimated";
/// empty without an estimate.
pub fn left_words(seconds: f64, estimate: Option<Estimate>) -> String {
    match estimate {
        None => String::new(),
        Some(e) if e.seconds > seconds => format!(", {} left", about(e.seconds - seconds)),
        Some(_) => ", longer than estimated".into(),
    }
}

/// The run while it works: a bar, the step it is at, the joints planned,
/// the time so far and left.
pub fn show_running(ui: &mut egui::Ui, r: &Running) {
    let now = r.progress.now();
    ui.strong(if now.cancelled {
        "Stopping the run…".to_owned()
    } else {
        format!(
            "Laying out {} on a copy…",
            crate::layout_window::joints_words(r.joints)
        )
    });
    match r.estimate {
        Some(e) => ui.add(egui::ProgressBar::new(fraction(now.seconds, e))),
        // (No share known: a spinner, not a bar that would say one.)
        None => ui.add(egui::Spinner::new()),
    };
    ui.label(format!(
        "{} so far{}",
        clock(now.seconds),
        left_words(now.seconds, r.estimate)
    ));
    let mut words = if now.step.is_empty() {
        "Starting".to_owned()
    } else {
        format!("Now: {}", now.step)
    };
    if now.planned > 0 {
        words.push_str(&format!(" ({} joint plans tried so far)", now.planned));
    }
    ui.label(egui::RichText::new(words).small().weak())
        .on_hover_text(PASSES_HELP);
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(250));
}

/// Why a run goes over its joints more than once.
pub const PASSES_HELP: &str = "A run goes over the joints several times: once as they are, once \
     with each kind of turn proposed, then again at the joints where parts still run into each \
     other. A later pass may plan a joint another way, so nothing is final before the last one: \
     that is why a run cancelled keeps nothing.";

/// What a run of the window is given (taken on the window's thread, worked
/// out on the run's own).
pub(crate) struct RunInputs {
    pub text: String,
    pub lib: ohl_structure_link::SectionLibrary,
    pub bolts: crate::joint_tools::BoltLibs,
    pub settings: LayoutSettings,
    pub fields: BTreeMap<String, toml_edit::Table>,
    pub joints: BTreeSet<String>,
    pub replace: bool,
    /// Orient angles first (its turns given by hand replaced: true).
    pub orient: Option<bool>,
    pub ticked: BTreeSet<String>,
    pub plane_ticks: BTreeMap<String, bool>,
    pub flange_ticks: BTreeSet<String>,
    pub key: u64,
    pub revision: u64,
}

/// The preview of a run: the layout worked out on a copy of the file as
/// the window asks (the turns weighed, the proposals' effects, the run),
/// counted into the progress watched on this thread
/// ([`ohl_structure_link::progress`]).
pub(crate) fn work_out(inp: RunInputs) -> Result<Preview, String> {
    let RunInputs {
        text,
        lib,
        bolts: bolts2,
        settings: s,
        fields,
        joints,
        replace,
        orient,
        ticked,
        plane_ticks,
        flange_ticks,
        key,
        revision,
    } = inp;
    let step = ohl_structure_link::progress::step;
    let mut oriented = None;
    let text = match orient {
        Some(replace_hand) => {
            step("the angles oriented");
            let ask = ohl_structure_link::OrientAsk {
                replace_hand,
                ..Default::default()
            };
            let r = ohl_structure_link::orient_angles(&text, &lib, &ask)?;
            let legs = r
                .turned
                .iter()
                .filter(|o| o.kind == ohl_structure_link::OrientKind::Chord)
                .count();
            oriented = Some((legs, r.turned.len() - legs));
            r.text
        }
        None => text,
    };
    let ask = RunAsk {
        library: &lib,
        bolts: &bolts2.0,
        settings: &s,
        preset_fields: fields,
        joints: Some(joints.clone()),
        replace_hand: replace,
    };
    // (O44 L19) The turns Orient angles set from the joints'
    // planes weighed once, on the whole tower (each kept only
    // where every joint it reaches is laid out better); the
    // rest laid out from the file so settled.
    step("the turns of legs and chords weighed");
    let settled = ohl_structure_link::weighed_turns::settle_turns(&text, &ask)?;
    let weighed = settled.as_ref().map(|(_, r)| r.weighed.clone());
    let text = settled.map_or(text, |(s, _)| s);
    // (O44 L25) The turns offered for an outstanding leg
    // pointing into the flange (the roll the designer's):
    // those ticked applied, every joint they reach laid
    // out with them.
    let flange_offered: Vec<(
        String,
        ohl_structure_link::flange_turns::FlangeTurnRow,
        bool,
    )> = {
        let t = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
            std::path::Path::new("s.ohls"),
            &text,
        )
        .map_err(|e| e.message)?;
        ohl_structure_link::flange_turns::offered(&t)
            .into_iter()
            .map(|(m, r)| {
                let on = flange_ticks.contains(&m);
                (m, r, on)
            })
            .collect()
    };
    let mut joints = joints.clone();
    let text = if flange_offered.iter().any(|(_, _, on)| *on) {
        let t = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
            std::path::Path::new("s.ohls"),
            &text,
        )
        .map_err(|e| e.message)?;
        let on: BTreeSet<String> = flange_offered
            .iter()
            .filter(|(_, _, on)| *on)
            .map(|(m, _, _)| m.clone())
            .collect();
        joints.extend(reach_of(&t, on.iter()));
        ohl_structure_link::flange_turns::apply_offered(&text, &on)?
    } else {
        text
    };
    // Every joint a turn kept reaches laid out with it.
    let mut joints = joints.clone();
    for w in weighed.iter().flatten().filter(|w| w.kept) {
        joints.extend(w.joints.iter().cloned());
    }
    let ask = RunAsk {
        joints: Some(joints.clone()),
        ..ask.clone()
    };
    step("the joints as they are now");
    let before = ohl_structure_link::joint_details_at(&text, &lib, &bolts2.0, Some(&joints))?;
    let t = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(
        std::path::Path::new("s.ohls"),
        &text,
    )
    .map_err(|e| e.message)?;
    // (O44 L13) The turns proposed, from the file as it is;
    // (L18) beside them the leg's and chord's runs as their
    // joints' planes turn them (on the whole tower: a run
    // reaches past the joints asked), ticked by default where
    // the roll is the program's and the joints it reaches are
    // laid out better with it.
    let turns = proposed_turns(&before);
    let record = ohl_structure_link::LayoutRecord::of(&t);
    let whole = ohl_structure_link::joint_details(&text, &lib, &bolts2.0)?;
    let offered: Vec<(ohl_structure_link::plane_rolls::PlaneRoll, bool)> =
        ohl_structure_link::plane_rolls::proposed_runs(&whole, Some(&joints))
            .into_iter()
            .map(|r| {
                let auto = r.members.iter().all(|m| {
                    record.oriented.contains_key(m)
                        || record.rolled.contains_key(m)
                        || t.members.iter().any(|x| {
                            &x.id == m
                                && x.roll.is_none()
                                && x.reference.is_none()
                                && x.orientation.is_none()
                        })
                });
                (r, auto)
            })
            .collect();
    // The joints every proposal reaches (its members' both
    // ends): a turn is never judged on one joint.
    let reach_l11 = |r: &ohl_structure_link::LegRoll| {
        reach_of(&t, std::iter::once(&r.member).chain(r.partners.iter()))
    };
    let mut effects = BTreeMap::new();
    let mut plane_turns: Vec<(ohl_structure_link::plane_rolls::PlaneRoll, bool, bool)> = Vec::new();
    if !turns.is_empty() || !offered.is_empty() {
        let mut all: BTreeSet<String> = joints.clone();
        for (r, _) in &turns {
            all.extend(reach_l11(r));
        }
        for (r, _) in &offered {
            all.extend(reach_of(&t, r.members.iter()));
        }
        let wide = RunAsk {
            joints: Some(all.clone()),
            ..ask.clone()
        };
        step("the joints laid out without the turns proposed");
        let plain = ohl_structure_link::lay_out(&text, &wide)?;
        // Each kind's proposals applied together, each
        // counted over the joints it reaches.
        if !turns.is_empty() {
            step("the joints laid out with the turns their ends ask for");
            let every: BTreeSet<String> = turns.iter().map(|(r, _)| r.member.clone()).collect();
            let r1 = ohl_structure_link::lay_out(&with_turns(&text, &turns, &every)?, &wide)?;
            for (r, _) in &turns {
                let at = reach_l11(r);
                effects.insert(
                    turn_key(false, &r.member),
                    (counts_at(&plain, &at), counts_at(&r1, &at)),
                );
            }
        }
        if !offered.is_empty() {
            step("the joints laid out with the turns their planes ask for");
            let r2 = ohl_structure_link::lay_out(
                &with_plane_turns(&text, offered.iter().map(|(r, _)| r))?,
                &wide,
            )?;
            for (r, auto) in offered {
                let at = reach_of(&t, r.members.iter());
                effects.insert(
                    turn_key(true, &r.members[0]),
                    (counts_at(&plain, &at), counts_at(&r2, &at)),
                );
                let helps = helps_at(&plain, &r2, &at);
                plane_turns.push((r, auto, helps));
            }
        }
    }
    let planes_on: Vec<&ohl_structure_link::plane_rolls::PlaneRoll> = plane_turns
        .iter()
        .filter(|(r, auto, helps)| {
            plane_ticks
                .get(&r.members[0])
                .copied()
                .unwrap_or(*auto && *helps)
        })
        .map(|(r, _, _)| r)
        .collect();
    // One turn per member: a piece a plane turn ticked covers
    // is not turned by the leg-rotation check's too.
    let covered: BTreeSet<&String> = planes_on.iter().flat_map(|r| r.members.iter()).collect();
    let ticked: BTreeSet<String> = ticked
        .into_iter()
        .filter(|m| {
            turns.iter().any(|(r, _)| {
                &r.member == m
                    && !std::iter::once(&r.member)
                        .chain(r.partners.iter())
                        .any(|x| covered.contains(x))
            })
        })
        .collect();
    let (run, without) = {
        step("the joints laid out");
        if ticked.is_empty() && planes_on.is_empty() {
            (ohl_structure_link::lay_out(&text, &ask)?, None)
        } else {
            // What Apply writes: the turns ticked, every joint
            // they reach laid out with them.
            let mut at: BTreeSet<String> = joints.clone();
            for (r, _) in turns.iter().filter(|(r, _)| ticked.contains(&r.member)) {
                at.extend(reach_l11(r));
            }
            for r in &planes_on {
                at.extend(reach_of(&t, r.members.iter()));
            }
            let turned = with_plane_turns(
                &with_turns(&text, &turns, &ticked)?,
                planes_on.iter().copied(),
            )?;
            let asked = RunAsk {
                joints: Some(at.clone()),
                ..ask.clone()
            };
            step("the joints laid out, for comparison without the turns ticked");
            let plain_at = ohl_structure_link::lay_out(&text, &asked)?;
            step("the joints laid out");
            (
                ohl_structure_link::lay_out(&turned, &asked)?,
                Some(run_counts(&plain_at)),
            )
        }
    };
    let mut run = run;
    if let Some(w) = weighed {
        let mut notes = ohl_structure_link::weighed_turns::notes_of(&w);
        notes.append(&mut run.notes);
        run.notes = notes;
        run.weighed = w;
    }
    step("the joints as laid out");
    let after = ohl_structure_link::joint_details_at(&run.text, &lib, &bolts2.0, Some(&joints))?;
    let counts = ohl_structure_link::joint_state::RunJoints::of_run(&run);
    Ok(Preview {
        counts,
        key,
        revision,
        run,
        before,
        after,
        turns,
        without,
        plane_turns,
        effects,
        flange_offered,
        seconds: 0.0,
        steps: Vec::new(),
        oriented,
    })
}
