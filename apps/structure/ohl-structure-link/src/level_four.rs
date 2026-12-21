// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **From level 2 to level 4 in one run** (roadmap O49 stage 4, part C of
//! "level 2 to level 4 automatically"; the decision of 2026-12-09,
//! questions 13–16; built, in active development, not approved yet).
//!
//! One run of the member sizer with Lay out joints in the loop:
//!
//! 1. **Level 3**: an outline's members created ([`crate::outline_members`],
//!    stage 2: the first choice, the groups proposed, the sizer from that
//!    start), or — every member with a section already — the members sized
//!    ([`crate::sizing`], stage 1); every change taken.
//! 2. **Level 4**: Lay out joints on that file ([`crate::lay_out_loads`],
//!    the layout's own settings, as the window or the command line gives
//!    them; Lay out joints itself unchanged).
//! 3. **The loop**: each joint left not whole asks room — the member its
//!    ends bolt onto (its host: the member at the joint with the widest
//!    leg, not one of the ends left; [`crate::bigger_members`]) gets a
//!    **floor**, its least leg width, one millimetre wider than its legs
//!    now (the next wider legs of its family). The floors are kept for the
//!    rest of the run only (question 14: no file format change; the report
//!    lists them) and only ever rise. The members are sized again (stage 1
//!    on the level 3 file, every group as usual, the groups with a floor
//!    only from sections with legs at least that wide:
//!    [`crate::sizing::Settings::floors`]), then the joints laid out again
//!    on the new level 3 file. Until every joint is whole, rounds in a row
//!    gain no joint whole (question 20: no more joints whole than the best
//!    round before; two rounds by default, [`Settings::stop_without_gain`]
//!    — measured, one such round alone was followed by gains), no new
//!    floor is asked, no group changes, the most rounds ([`DEFAULT_ROUNDS`])
//!    or the time limit ([`DEFAULT_TIME_LIMIT`], question 16).
//! 4. **The best round** (question 15): the round with the most joints
//!    whole, then the least member steel, is the answer — said when it is
//!    not the last; its file is the one written (one undo step in the
//!    window), with every joint left listed by its reason as Lay out joints
//!    lists them. The member checks are the sizer's last run of that
//!    round's level 3 file (a member above the target is said); the
//!    joints' checks are Results' joint checks on the written file.
//!
//! **Time**: each round is one member sizing and one layout of every
//! joint. The time is measured and said per round; the estimate shown
//! before a run ([`estimate`]) comes from the processor times measured on
//! eight real towers from level 2 to 4 (2026-12-09). A step once started
//! runs to its end; the limit is looked at between steps, and a sizing past
//! the limit is stopped (its round not counted), said.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use ohl_core::budget::{Budget, CancelToken};
use ohl_structures::{LibraryItem as _, StructureType};

use crate::outline_members as outline;
use crate::sizing;

/// The most rounds of the loop after the first layout (each: the members
/// sized again with the floors, the joints laid out again). The program's
/// bound, not a standard's.
pub const DEFAULT_ROUNDS: usize = 3;

/// The time limit of one run by default (question 16): one hour.
pub const DEFAULT_TIME_LIMIT: Duration = Duration::from_secs(3600);

/// Processor time measured per member of a sizing from an outline, s —
/// the estimate's rate ([`estimate`]): Create the members on eight real
/// towers' outlines (their groups dropped), 0.069 s per member in all
/// (level 2 to 4 runs, 2026-12-09; two threads for the solves).
pub const CREATE_S_PER_MEMBER: f64 = 0.07;

/// Processor time measured per member of a sizing of a level 3 file, s:
/// the same towers from their real sections, 0.040 s per member in all
/// (2026-12-09); the loop's later sizings with floors took less.
pub const SIZE_S_PER_MEMBER: f64 = 0.04;

/// Processor time per joint of a layout of every joint, s: the most the
/// level 2 to 4 runs on the same towers took per joint and layout (0.13 to
/// 0.55 s, the later rounds' wider members laid out slower than the first
/// round's 0.36 to 0.43 s; four layout threads, 2026-12-09), so that the
/// estimate is the most a run takes.
pub const LAYOUT_S_PER_JOINT: f64 = 0.55;

/// (Question 21) The layout's rate with Orient angles before each layout,
/// times [`LAYOUT_S_PER_JOINT`]: with the ends on their faces the layout
/// plans many more of them in depth. Measured on the eight towers from
/// their outlines (2026-12-10): the runs with it took up to 2.3 times the
/// estimate without it, a layout factor of up to 2.6 (0.4 to 2.6 per
/// tower); 3 so that the estimate stays the most a run takes.
pub const ORIENT_LAYOUT_FACTOR: f64 = 3.0;

/// (Question 20) Rounds in a row gaining no joint whole that end the loop,
/// by default. Measured on eight real towers from their real sections and
/// from their outlines (2026-12-09): after one such round the next rounds
/// still gained on three of sixteen runs (2, 7 and 49 joints whole; the
/// floors widen the hosts one family step per round), after two in a row
/// none did. The program's bound, not a standard's.
pub const STOP_WITHOUT_GAIN: usize = 2;

/// The loop's settings (stored in no file).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Create the members (an outline) and the sizer's settings (also used
    /// when every member has a section: its `sizing`).
    pub create: outline::Settings,
    /// The most rounds after the first layout.
    pub rounds: usize,
    /// The time limit of the run.
    pub time_limit: Duration,
    /// (Question 20) The loop stops after this many rounds in a row that
    /// gain no joint whole (no more joints whole than the best round
    /// before each); [`STOP_WITHOUT_GAIN`] by default; 0: never (the rule
    /// until 2026-12-09, on to the most rounds).
    pub stop_without_gain: usize,
    /// (Question 22) A floor asked only by a joint left for a reason wider
    /// legs can help ([`widening_helps`]: a bolt or an edge distance that
    /// does not fit, a clash, no room), and kept into the next round only
    /// where its joints laid out better with it (fewer ends left); a floor
    /// that did not pay is dropped and its member not asked again in the
    /// run. Off: every joint left asks, every floor kept (the rule until
    /// 2026-12-10).
    pub floors_where_helps: bool,
    /// (Question 21) Orient angles ([`crate::orient_angles`], its own
    /// defaults, the rolls in the file replaced) on each round's level 3
    /// file before its layout. Off: the rolls as the file and the sizer
    /// give them (the rule until 2026-12-10).
    pub orient: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            create: outline::Settings::default(),
            rounds: DEFAULT_ROUNDS,
            time_limit: DEFAULT_TIME_LIMIT,
            stop_without_gain: STOP_WITHOUT_GAIN,
            floors_where_helps: FLOORS_WHERE_HELPS,
            orient: ORIENT,
        }
    }
}

/// (Question 22) Floors only where wider legs can help, by default
/// ([`Settings::floors_where_helps`]).
pub const FLOORS_WHERE_HELPS: bool = true;

/// (Question 21) Orient angles before each layout, by default
/// ([`Settings::orient`]).
pub const ORIENT: bool = false;

/// (Question 22) Whether wider legs of the member an end bolts onto can
/// help an end left for `reason`: a bolt or an edge distance that does not
/// fit ([`LeftReason::NotFitAfter`], [`LeftReason::BoltsOffFlange`]), a
/// clash ([`LeftReason::Clash`], [`LeftReason::ClashLeft`],
/// [`LeftReason::PlateRunsInto`]), no room ([`LeftReason::PullBack`]). The
/// others are the end's own roll, plane or length, a form, or a value
/// given by hand: a wider host does not change them.
///
/// [`LeftReason::NotFitAfter`]: crate::left_reasons::LeftReason::NotFitAfter
/// [`LeftReason::BoltsOffFlange`]: crate::left_reasons::LeftReason::BoltsOffFlange
/// [`LeftReason::Clash`]: crate::left_reasons::LeftReason::Clash
/// [`LeftReason::ClashLeft`]: crate::left_reasons::LeftReason::ClashLeft
/// [`LeftReason::PlateRunsInto`]: crate::left_reasons::LeftReason::PlateRunsInto
/// [`LeftReason::PullBack`]: crate::left_reasons::LeftReason::PullBack
pub fn widening_helps(reason: crate::left_reasons::LeftReason) -> bool {
    use crate::left_reasons::LeftReason as R;
    matches!(
        reason,
        R::NotFitAfter
            | R::BoltsOffFlange
            | R::Clash
            | R::ClashLeft
            | R::PlateRunsInto
            | R::PullBack
    )
}

/// What the run works on.
pub struct Input<'a> {
    /// The structure (level 2 or 3).
    pub structure: &'a StructureType,
    /// Its file's text.
    pub text: &'a str,
    /// Its folder (the practice file beside it).
    pub dir: Option<&'a std::path::Path>,
    /// The section library.
    pub sections: &'a crate::SectionLibrary,
    /// The bolt library.
    pub bolts: &'a ohl_structures::bolts::BoltLibrary,
    /// The load table.
    pub table: &'a ohl_structure_loads::LoadTable,
    /// Its recipes.
    pub recipes: &'a [ohl_structure_loads::LoadCaseRecipe],
    /// The cases sized for.
    pub cases: &'a [crate::CaseToRun],
    /// Lay out joints' settings.
    pub layout: &'a crate::LayoutSettings,
}

/// One round: a level 3 file laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Round {
    /// The joints laid out whole.
    pub whole: usize,
    /// The joints left for a person to check.
    pub left: usize,
    /// The members' steel, kg (profile mass per metre × length between
    /// joints; plates not counted).
    pub mass: f64,
    /// The groups the sizing of this round changed (the first: created or
    /// sized from the file).
    pub changed: usize,
    /// The floors in force for its sizing.
    pub floors: usize,
    /// Members above the target in the sizing's last run.
    pub over_target: usize,
    /// Its sizing's time and its layout's.
    pub took: [Duration; 2],
}

/// The answer of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelFour {
    /// Each round laid out.
    pub rounds: Vec<Round>,
    /// The best round's place in `rounds`.
    pub best: usize,
    /// The best round's file (level 3 laid out).
    pub text: String,
    /// The best round's level 3 file (before its layout).
    pub level3: String,
    /// The best round's joints left, in words (joint: reason).
    pub left: Vec<String>,
    /// The floors asked, member → least leg width, m (the last in force).
    pub floors: BTreeMap<String, f64>,
    /// The members of the best round's file without a section (their groups
    /// have none passing: they stay outline members, the structure level 2
    /// there): with any, nothing passes ([`LevelFour::passes`]).
    pub bare: usize,
    /// Why the loop ended, in words.
    pub ended: String,
    /// The run's notes (the first sizing's summary, each round's).
    pub notes: Vec<String>,
    /// The whole run's time.
    pub took: Duration,
}

impl LevelFour {
    /// Whether the best round's structure passes: every member with a
    /// section and at most at the target, no joint left.
    pub fn passes(&self) -> bool {
        let best = &self.rounds[self.best];
        self.bare == 0 && best.left == 0 && best.over_target == 0
    }
}

/// The estimated processor time of a run on `t` (s): the first sizing and
/// `rounds + 1` layouts and `rounds` sizings, at the rates measured
/// ([`CREATE_S_PER_MEMBER`], [`SIZE_S_PER_MEMBER`], [`LAYOUT_S_PER_JOINT`],
/// times [`ORIENT_LAYOUT_FACTOR`] with Orient angles before each layout).
/// The most a run takes when every round runs; the loop often ends sooner.
pub fn estimate(t: &StructureType, rounds: usize, orient: bool) -> f64 {
    let members = t.members.len() as f64;
    let joints = t.nodes.len() as f64;
    let bare = t.members.iter().any(|m| m.section.is_none());
    let first = members
        * if bare {
            CREATE_S_PER_MEMBER
        } else {
            SIZE_S_PER_MEMBER
        };
    first
        + rounds as f64 * members * SIZE_S_PER_MEMBER
        + (rounds + 1) as f64
            * joints
            * LAYOUT_S_PER_JOINT
            * if orient { ORIENT_LAYOUT_FACTOR } else { 1.0 }
}

/// A processor time `s` (seconds) in words: under a minute in seconds
/// ("22 s"), else in minutes with the seconds ("3 min (180 s)").
pub fn duration_words(s: f64) -> String {
    if s < 59.5 {
        format!("{s:.0} s")
    } else {
        format!("{:.0} min ({s:.0} s)", s / 60.0)
    }
}

/// The members' steel of the structure file `text`, kg (profile mass per
/// metre × length between joints; members without a section or density
/// left out).
pub fn steel_mass(text: &str, lib: &crate::SectionLibrary) -> Result<f64, String> {
    let t = StructureType::parse(std::path::Path::new("structure.ohls"), text)
        .map_err(|e| e.message)?;
    let at: BTreeMap<&str, [f64; 3]> = t
        .nodes
        .iter()
        .map(|n| {
            (
                n.id.as_str(),
                [n.point[0].si(), n.point[1].si(), n.point[2].si()],
            )
        })
        .collect();
    let mut kg = 0.0;
    for m in &t.members {
        let (Some(s), [a, b]) = (m.section.as_deref(), m.nodes.as_slice()) else {
            continue;
        };
        let (Some(a), Some(b)) = (at.get(a.as_str()), at.get(b.as_str())) else {
            continue;
        };
        let l = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        if let Some(per) = lib.section(s).and_then(|x| sizing::mass_per_metre(lib, x)) {
            kg += per * l;
        }
    }
    Ok(kg)
}

/// The run (see the module). `budget`: its cancel token stops the run (a
/// sizing stops at once, a layout at its end); `progress` says each step.
pub fn run(
    input: &Input,
    settings: &Settings,
    budget: &Budget,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<LevelFour, String> {
    let started = Instant::now();
    let limit = settings.time_limit;
    let over = || started.elapsed() >= limit;
    let user_cancel = || budget.token().is_some_and(CancelToken::is_cancelled);
    // A sizing past the time limit is stopped: its own token, cancelled by
    // a watcher at the limit or by the user's.
    let sizing_budget = |token: &CancelToken| Budget::new().cancel_token(token.clone());
    let watch = |token: CancelToken| {
        let user = budget.token().cloned();
        let left = limit.saturating_sub(started.elapsed());
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let d2 = done.clone();
        std::thread::spawn(move || {
            let until = Instant::now() + left;
            while !d2.load(std::sync::atomic::Ordering::Relaxed) {
                if Instant::now() >= until || user.as_ref().is_some_and(CancelToken::is_cancelled) {
                    token.cancel();
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        done
    };
    let mut notes: Vec<String> = Vec::new();
    // 1. Level 3.
    let bare = input.structure.members.iter().any(|m| m.section.is_none());
    let t0 = Instant::now();
    let token = CancelToken::new();
    let done = watch(token.clone());
    let first: Result<(String, usize, usize), String> = if bare {
        progress("level 3: the members created from the outline");
        outline::create(
            &outline::Input {
                structure: input.structure,
                text: input.text,
                dir: input.dir,
                sections: input.sections,
                table: input.table,
                recipes: input.recipes,
                cases: input.cases,
                settings: &settings.create,
            },
            &sizing_budget(&token),
            &|s| progress(&format!("level 3: {s}")),
        )
        .and_then(|c| {
            notes.extend(outline::summary(&c).into_iter().take(2));
            notes.extend(
                c.groups
                    .iter()
                    .filter(|g| !g.takeable && !g.bare.is_empty())
                    .filter_map(|g| Some(format!("{}: {}", g.name, g.said.as_ref()?))),
            );
            let n = c.takeable().len();
            let over = c.sizing.over_target.len();
            Ok((outline::apply(input.text, &c, &c.takeable())?, n, over))
        })
    } else {
        progress("level 3: the members sized");
        size_once(
            input,
            input.text,
            &settings.create.sizing,
            &sizing_budget(&token),
            progress,
        )
        .map(|(text, changed, over, words)| {
            notes.push(words);
            (text, changed, over)
        })
    };
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let (mut level3, mut changed, mut over_target) = match first {
        Ok(x) => x,
        Err(e) if user_cancel() => return Err(e),
        Err(e) if over() => {
            return Err(format!(
                "the time limit ({:.0} min) was reached before level 3 was made: {e} — nothing \
                 to lay out; raise the limit",
                limit.as_secs_f64() / 60.0
            ));
        }
        Err(e) => return Err(e),
    };
    let mut took_size = t0.elapsed();
    let mut floors: BTreeMap<String, f64> = BTreeMap::new();
    let mut rounds: Vec<Round> = Vec::new();
    let mut runs: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut no_gain = 0;
    // (Question 22) The floors raised in the step before, judged after this
    // round's layout: per member its joints asking, the ends left there
    // then, its floor before; the members whose floor did not pay.
    let mut pending: BTreeMap<String, (Vec<String>, usize, Option<f64>)> = BTreeMap::new();
    let mut refused: BTreeSet<String> = BTreeSet::new();
    let ended;
    let loads = crate::two_plates::Loads {
        table: input.table,
        recipes: input.recipes,
    };
    loop {
        // 2. Level 4: the joints laid out.
        let k = rounds.len();
        let t1 = Instant::now();
        // (Question 21) Orient angles first: the rolls from the tower's
        // shape and its joints' planes (the layout's tool, its defaults).
        if settings.orient {
            progress(&format!("round {}: Orient angles", k + 1));
            match crate::orient_angles(
                &level3,
                input.sections,
                &crate::OrientAsk {
                    replace_hand: true,
                    ..Default::default()
                },
            ) {
                Ok(o) => {
                    notes.push(format!(
                        "round {}: Orient angles turned {} angle(s) before the layout ({:.0} s)",
                        k + 1,
                        o.turned.len(),
                        o.seconds
                    ));
                    level3 = o.text;
                }
                Err(e) => notes.push(format!(
                    "round {}: Orient angles refused ({e}): the rolls as they were",
                    k + 1
                )),
            }
        }
        progress(&format!("round {}: Lay out joints", k + 1));
        let ask = crate::RunAsk {
            library: input.sections,
            bolts: input.bolts,
            settings: input.layout,
            preset_fields: Default::default(),
            joints: None,
            replace_hand: false,
        };
        let laid = crate::lay_out_loads(&level3, &ask, Some(&loads))?;
        let share = crate::left_reasons::WholeShare::of_run(&laid);
        let left_joints = crate::left_reasons::joints_left_of_run(&laid);
        // The ends left per joint left (one where none is named).
        let ends_left: BTreeMap<String, usize> = left_joints
            .iter()
            .map(|j| (j.joint.clone(), j.ends.len().max(1)))
            .collect();
        let left: Vec<String> = left_joints
            .iter()
            .map(|j| {
                format!(
                    "{}: {}",
                    j.joint,
                    j.ends
                        .first()
                        .map_or_else(|| "not written".to_owned(), |e| e.words.clone())
                )
            })
            .collect();
        rounds.push(Round {
            whole: share.whole,
            left: share.left,
            mass: steel_mass(&level3, input.sections)?,
            changed,
            floors: floors.len(),
            over_target,
            took: [took_size, t1.elapsed()],
        });
        notes.push(format!(
            "round {}: {} joint(s) whole, {} left; {:.0} kg of member steel; {} group(s) changed \
             by its sizing ({} floor(s)), {} member(s) above the target; sizing {:.0} s, layout \
             {:.0} s (measured)",
            k + 1,
            share.whole,
            share.left,
            rounds[k].mass,
            changed,
            floors.len(),
            over_target,
            took_size.as_secs_f64(),
            t1.elapsed().as_secs_f64()
        ));
        // (Question 22) The floors raised before: kept where their joints
        // laid out better (fewer ends left), else dropped, not asked again.
        if !pending.is_empty() {
            let (mut kept, mut dropped) = (0, 0);
            for (h, (joints, then, before)) in std::mem::take(&mut pending) {
                let now: usize = joints
                    .iter()
                    .map(|j| ends_left.get(j).copied().unwrap_or(0))
                    .sum();
                if now < then {
                    kept += 1;
                } else {
                    match before {
                        Some(b) => floors.insert(h.clone(), b),
                        None => floors.remove(&h),
                    };
                    refused.insert(h);
                    dropped += 1;
                }
            }
            notes.push(format!(
                "round {}: {kept} floor(s) raised for it kept (their joints laid out better), \
                 {dropped} dropped (their joints not better: those members not asked again)",
                k + 1
            ));
        }
        let ask_all = |_: &crate::left_reasons::LeftJoint| true;
        let ask_helps =
            |j: &crate::left_reasons::LeftJoint| j.ends.iter().any(|e| widening_helps(e.reason));
        let hosts = crate::bigger_members::hosts_asking(
            &laid,
            &parse(&laid.text)?,
            input.sections,
            if settings.floors_where_helps {
                &ask_helps
            } else {
                &ask_all
            },
        );
        runs.push((level3.clone(), laid.text, left));
        if share.left == 0 {
            ended = match outline::bare_members(&parse(&runs[k].1)?) {
                0 => "every joint the layout can lay out is whole".to_owned(),
                n => format!(
                    "every joint the layout can lay out is whole, but {n} member(s) have no \
                     section: their joints are not laid out"
                ),
            };
            break;
        }
        // (Question 20) Rounds in a row gaining no joint whole end the
        // loop: the floors they asked did not pay.
        let before = rounds[..k].iter().map(|r| r.whole).max();
        if before.is_some_and(|b| share.whole <= b) {
            no_gain += 1;
        } else {
            no_gain = 0;
        }
        if settings.stop_without_gain > 0 && no_gain >= settings.stop_without_gain {
            ended = format!(
                "{no_gain} round(s) in a row gained no joint whole (round {}: {} whole, {} before \
                 at best): the loop stops",
                k + 1,
                share.whole,
                before.unwrap_or(0)
            );
            break;
        }
        if user_cancel() {
            ended = "cancelled: the rounds so far kept".to_owned();
            break;
        }
        if k >= settings.rounds {
            ended = format!(
                "the most rounds reached ({} laid out: the first and {} more)",
                k + 1,
                settings.rounds
            );
            break;
        }
        if over() {
            ended = format!(
                "the time limit ({:.0} min) reached",
                limit.as_secs_f64() / 60.0
            );
            break;
        }
        // 3. The floors: each host one millimetre wider than its legs now.
        let t3 = parse(&level3)?;
        let mut added = 0;
        let mut not_again = 0;
        for (id, joints) in &hosts {
            if settings.floors_where_helps && refused.contains(id) {
                not_again += 1;
                continue;
            }
            let Some(leg) = t3
                .members
                .iter()
                .find(|m| &m.id == id)
                .and_then(|m| m.section.as_deref())
                .and_then(|s| input.sections.section(s))
                .and_then(|s| sizing::leg_width(&s.shape))
            else {
                continue;
            };
            let before = floors.get(id).copied();
            if leg + 1e-3 > before.unwrap_or(0.0) + 1e-9 {
                if settings.floors_where_helps {
                    let then = joints
                        .iter()
                        .map(|j| ends_left.get(j).copied().unwrap_or(0))
                        .sum();
                    pending.insert(id.clone(), (joints.clone(), then, before));
                }
                floors.insert(id.clone(), leg + 1e-3);
                added += 1;
            }
        }
        if added == 0 {
            ended = if hosts.is_empty() && settings.floors_where_helps {
                "no joint left asks a floor (none is left for a reason wider legs can help: \
                 a bolt or an edge distance that does not fit, a clash, no room)"
                    .to_owned()
            } else if not_again > 0 {
                format!(
                    "no joint left asks a new floor (each host is at its floor already, or its \
                     floor did not pay before: {not_again} member(s) not asked again)"
                )
            } else {
                "no joint left asks a new floor (each host is at its floor already)".to_owned()
            };
            break;
        }
        progress(&format!(
            "round {}: the members sized again ({} floor(s))",
            k + 2,
            floors.len()
        ));
        let t2 = Instant::now();
        let token = CancelToken::new();
        let done = watch(token.clone());
        let s = sizing::Settings {
            floors: floors.clone(),
            ..settings.create.sizing.clone()
        };
        let sized = size_once(input, &level3, &s, &sizing_budget(&token), progress);
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        match sized {
            Ok((text, n, o, words)) => {
                if let Some(at) = words.find(sizing::FINAL_TAKEN_BACK) {
                    notes.push(format!("round {}: the sizing: {}", k + 2, &words[at..]));
                }
                if n == 0 || text == level3 {
                    ended = "no group changed with the floors".to_owned();
                    break;
                }
                level3 = text;
                changed = n;
                over_target = o;
                took_size = t2.elapsed();
            }
            Err(e) if user_cancel() => {
                ended = format!("cancelled while sizing ({e}): the rounds so far kept");
                break;
            }
            Err(e) if over() => {
                ended = format!(
                    "the time limit ({:.0} min) reached while sizing: the rounds so far kept",
                    limit.as_secs_f64() / 60.0
                );
                let _ = e;
                break;
            }
            Err(e) => {
                ended = format!("the member sizer refused ({e}): the rounds so far kept");
                break;
            }
        }
    }
    // 4. The best round: most joints whole, then the least steel.
    let best = (0..rounds.len())
        .max_by(|&a, &b| {
            rounds[a]
                .whole
                .cmp(&rounds[b].whole)
                .then(rounds[b].mass.total_cmp(&rounds[a].mass))
                .then(b.cmp(&a))
        })
        .expect("one round at least");
    if best + 1 != rounds.len() {
        notes.push(format!(
            "the best round is round {} of {} (most joints whole, then the least member steel): \
             its file is the answer, the later rounds' not",
            best + 1,
            rounds.len()
        ));
    }
    let (level3, text, left) = runs.swap_remove(best);
    let bare = outline::bare_members(&parse(&text)?);
    Ok(LevelFour {
        bare,
        rounds,
        best,
        text,
        level3,
        left,
        floors,
        ended,
        notes,
        took: started.elapsed(),
    })
}

/// What is said of a structure with `bare` members without a section.
pub fn not_passing(bare: usize) -> String {
    format!(
        "NOT PASSING: {bare} member(s) have no section (none of the library passes for their \
         group): the structure stays level 2 there; its other members were sized with a section \
         tried in their place"
    )
}

fn parse(text: &str) -> Result<StructureType, String> {
    StructureType::parse(std::path::Path::new("structure.ohls"), text).map_err(|e| e.message)
}

/// One sizing of the level 3 file `text` with `s`, every change taken: the
/// file, the groups changed, the members above the target, the summary's
/// first line.
fn size_once(
    input: &Input,
    text: &str,
    s: &sizing::Settings,
    budget: &Budget,
    progress: &(dyn Fn(&str) + Sync),
) -> Result<(String, usize, usize, String), String> {
    let t = parse(text)?;
    let sized = sizing::size_with(
        &sizing::SizingInput {
            structure: &t,
            text,
            dir: input.dir,
            bolts: Some(input.bolts),
            sections: input.sections,
            table: input.table,
            recipes: input.recipes,
            cases: input.cases,
            extension: None,
            settings: s,
        },
        budget,
        progress,
    )?;
    let names: Vec<String> = sized
        .groups
        .iter()
        .filter(|g| g.from != g.to)
        .map(|g| g.group.name.clone())
        .collect();
    let mut words = sizing::summary(&sized)
        .into_iter()
        .next()
        .unwrap_or_default();
    // (Question 23) The groups the final run took back, said.
    if let Some(n) = sized
        .notes
        .iter()
        .find(|n| n.starts_with(sizing::FINAL_TAKEN_BACK))
    {
        words.push_str("; ");
        words.push_str(n);
    }
    Ok((
        sizing::apply(text, &sized, &names)?,
        names.len(),
        sized.over_target.len(),
        words,
    ))
}

/// The run's report in lines: per round its counts, the best, why it
/// ended, the floors, the joints left.
pub fn summary(r: &LevelFour) -> Vec<String> {
    let mut out = vec![format!(
        "level 2 to 4: {} round(s) laid out, the best round {} — {} joint(s) whole, {} left, {:.0} \
         kg of member steel; ended: {}; {:.0} s in all",
        r.rounds.len(),
        r.best + 1,
        r.rounds[r.best].whole,
        r.rounds[r.best].left,
        r.rounds[r.best].mass,
        r.ended,
        r.took.as_secs_f64()
    )];
    if r.bare > 0 {
        out.push(not_passing(r.bare));
    }
    out.extend(r.notes.iter().cloned());
    if !r.floors.is_empty() {
        out.push(format!(
            "{} floor(s) asked (least leg widths, kept within this run only): {}",
            r.floors.len(),
            r.floors
                .iter()
                .map(|(m, w)| format!("{m} {:.0} mm", w * 1e3))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    for l in &r.left {
        out.push(format!("left: {l}"));
    }
    out
}

#[cfg(test)]
#[path = "level_four_tests.rs"]
mod tests;
