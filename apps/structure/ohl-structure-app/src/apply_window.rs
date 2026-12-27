// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Use this detail at other joints** (2026-12-21, in the place of *Apply
//! this joint's detail to similar joints*, 2026-11-19): from the joint's
//! bar in Joint details, or a kind's row in the Joints panel, one tool
//! window that copies the joint's detail — its member ends' connections,
//! its plates, the bolts where two members cross — onto the joints of its
//! kind, at any width of the body ([`ohl_structure_link::use_detail`]). The
//! list, worked out on a copy on a thread of its own, says at each joint how
//! it differs, what is worked out again there and whether it fits, or why
//! not. The joints that fit are ticked; joints that differ the same way
//! share a row. The button writes the ticked ones as one undo step: the
//! file is what the list said, nothing is laid out after it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_structure_edit::Handle;
use ohl_structure_edit::clip::Clip;
use ohl_structure_link::bring_along::Brought;
use ohl_structure_link::joint_kinds_near::{NEAR_CHOICES, NEAR_DEG};
use ohl_structure_link::use_detail::{Use, UseAsk, UsePlan, use_detail, use_detail_plan};

use crate::app::StructureApp;
use crate::tick_rows::{Kind, Shown, TickRow, tick_rows};

/// The manual's section of the window (page, anchor).
pub const APPLY_PAGE: (&str, &str) = ("user-guide/joint-layout", APPLY_ANCHOR);
const APPLY_ANCHOR: &str = "use-this-detail-at-other-joints";

/// The list, for the inputs it was worked out for.
pub struct ApplyPreview {
    /// The inputs.
    pub key: u64,
    /// The file's revision it was worked out on.
    pub revision: u64,
    /// The joints and how the detail fits there.
    pub plan: UsePlan,
    /// A copy pasted: made ready for this structure's libraries, with its
    /// text and what its plates bring along, in words.
    from: Option<(Brought, String, Vec<String>)>,
}

type Job = Option<(u64, Receiver<Result<ApplyPreview, String>>)>;

/// The window.
pub struct ApplyWindow {
    /// The joint whose detail is used.
    pub joint: String,
    /// The copy its detail comes from (none: the joint of this structure).
    from: Option<Clip>,
    /// The joints it was pasted onto: only these ticked (none: all it fits).
    only: Vec<String>,
    /// The joints ticked.
    pub ticked: BTreeSet<String>,
    /// How far directions may differ within the kind, degrees.
    pub limit_deg: f64,
    /// Members of another size of section too.
    pub sizes: bool,
    /// One row per joint (else those that differ the same way in one).
    pub each: bool,
    /// The search and the kind of rows shown.
    pub shown: Shown,
    /// The list.
    pub preview: Option<ApplyPreview>,
    job: Job,
    /// Why there is no list.
    pub error: Option<String>,
    /// The inputs `error` was given for: not run again while they are the
    /// same.
    failed: Option<u64>,
}

impl ApplyWindow {
    /// For joint `joint`, the joints where its detail fits ticked.
    pub fn new(joint: &str) -> Self {
        Self {
            joint: joint.to_owned(),
            from: None,
            only: Vec::new(),
            ticked: BTreeSet::new(),
            limit_deg: NEAR_DEG,
            sizes: true,
            each: false,
            shown: Shown::default(),
            preview: None,
            job: None,
            error: None,
            failed: None,
        }
    }

    /// For the joint detail copy `clip` holds, the joints `only` ticked where
    /// it fits (none: every joint it fits).
    pub fn pasting(clip: Clip, only: Vec<String>) -> Result<Self, String> {
        clip.structure()?;
        let mut w = Self::new(&clip.of);
        w.each = !only.is_empty();
        w.only = only;
        w.from = Some(clip);
        Ok(w)
    }

    fn key(&self, revision: u64, libs: u64) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (revision, libs, &self.joint).hash(&mut h);
        (self.limit_deg.to_bits(), self.sizes).hash(&mut h);
        h.finish()
    }

    /// The window's title.
    pub fn title(&self) -> String {
        match &self.from {
            None => format!("Use joint {}'s detail at other joints", self.joint),
            Some(c) => format!("Paste joint {}'s detail from {}", self.joint, c.source),
        }
    }
}

/// The kinds of rows, in the list's order.
const FITS: usize = 0;
const CHANGES: usize = 1;
const ASKS: usize = 2;
const NOT: usize = 3;

fn kinds() -> Vec<Kind> {
    [
        ("fits", "the detail as it is", false),
        (
            "fits with changes",
            "something is worked out again there, said in the row",
            false,
        ),
        (
            "look first",
            "it fits, but it has its own detail (laid out or by hand) that would be replaced, a \
             member's turn given by hand would change, or its members can be matched in two ways: \
             not ticked for you. What was given by hand needs its own tick: All, Reverse and a \
             drag leave it",
            true,
        ),
        (
            "does not fit",
            "ticked all the same, the joint gets the detail and is marked as needing a hand \
             detail, with why",
            true,
        ),
    ]
    .into_iter()
    .map(|(name, hover, warn)| Kind {
        name: name.to_owned(),
        hover: hover.to_owned(),
        warn,
    })
    .collect()
}

fn kind_of(u: &Use) -> usize {
    match () {
        () if u.why_not.is_some() => NOT,
        () if u.asks().is_some() => ASKS,
        () if u.changes.is_empty() => FITS,
        () => CHANGES,
    }
}

/// The rows: each with its joints. Those that differ the same way share one
/// unless `each`.
pub(crate) fn rows(plan: &UsePlan, each: bool) -> Vec<(TickRow, Vec<String>)> {
    let mut groups: Vec<(String, Vec<&Use>)> = Vec::new();
    for u in &plan.uses {
        let g = if each { u.joint.clone() } else { u.group() };
        match groups.iter_mut().find(|x| x.0 == g) {
            Some(x) => x.1.push(u),
            None => groups.push((g, vec![u])),
        }
    }
    // (The joints that need nothing first; within a kind the file's order.)
    groups.sort_by_key(|(_, v)| kind_of(v[0]));
    groups
        .into_iter()
        .map(|(_, v)| {
            let u = v[0];
            let joints: Vec<String> = v.iter().map(|u| u.joint.clone()).collect();
            let mut key = joints
                .iter()
                .take(4)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            if joints.len() > 4 {
                key.push_str(&format!("… ({})", joints.len()));
            }
            let note = if u.near.exact && !each {
                "the same, mirrored or turned".to_owned()
            } else {
                u.near.words.clone()
            };
            let why = match (&u.why_not, u.asks()) {
                (Some(w), _) => w.clone(),
                (None, Some(a)) => {
                    let mut s = a.to_owned();
                    if u.own_tick() {
                        s.push_str(" (its own tick: All leaves it)");
                    }
                    if !u.changes.is_empty() {
                        s.push_str(&format!("; {}", u.changes.join(", ")));
                    }
                    s
                }
                _ => u.changes.join(", "),
            };
            (
                TickRow {
                    key,
                    note,
                    kind: kind_of(u),
                    why,
                    search: joints.join(" ").to_lowercase(),
                    own: u.own_tick(),
                },
                joints,
            )
        })
        .collect()
}

impl StructureApp {
    /// The window; its section of the manual: [`APPLY_PAGE`].
    pub(crate) fn apply_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.apply_window.take() else {
            return;
        };
        let bolts = self.bolt_library();
        let (revision, text, dir) = match self.file.as_ref() {
            Some(f) => (
                f.revision(),
                f.text(),
                f.path()
                    .and_then(|p| p.parent())
                    .map(std::path::Path::to_owned),
            ),
            None => return,
        };
        let key = w.key(revision, self.libs_stamp);
        if let Some((k, rx)) = &w.job {
            match crate::runs::answer(rx) {
                Some(r) => {
                    if *k == key {
                        match r {
                            Ok(p) => {
                                w.ticked = p
                                    .plan
                                    .uses
                                    .iter()
                                    .filter(|u| {
                                        u.taken()
                                            && (w.only.is_empty() || w.only.contains(&u.joint))
                                    })
                                    .map(|u| u.joint.clone())
                                    .collect();
                                w.preview = Some(p);
                                w.error = None;
                            }
                            Err(e) => (w.error, w.failed) = (Some(e), Some(key)),
                        }
                    }
                    w.job = None;
                }
                None => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            }
        }
        if w.failed.is_some_and(|k| k != key) {
            (w.failed, w.error) = (None, None);
        }
        let fresh = w.preview.as_ref().is_some_and(|p| p.key == key);
        if !fresh && w.failed.is_none() && w.job.as_ref().is_none_or(|(k, _)| *k != key) {
            let lib = self.loads.sections.clone();
            let joint = w.joint.clone();
            let (limit_deg, sizes) = (w.limit_deg, w.sizes);
            let (text, dir, bolts) = (text.clone(), dir.clone(), bolts.clone());
            let from = w.from.clone().map(|c| self.brought(&c));
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let from = match from {
                    None => None,
                    Some(b) => match b.and_then(|b| {
                        let (text, t) = b.clip.structure()?;
                        let along = b.words(&t, true);
                        Ok((b, text, along))
                    }) {
                        Ok(f) => Some(f),
                        Err(e) => return drop(tx.send(Err(e))),
                    },
                };
                let ask = UseAsk {
                    sections: from.as_ref().map_or(&lib, |f| &f.0.sections),
                    bolts: &bolts.0,
                    dir: dir.as_deref(),
                    limit_deg,
                    sizes,
                    only: None,
                };
                let own = from.as_ref().map_or(&text, |f| &f.1);
                let r = use_detail_plan(&text, (own, &joint), &ask).map(|plan| ApplyPreview {
                    key,
                    revision,
                    plan,
                    from,
                });
                let _ = tx.send(r);
            });
            w.job = Some((key, rx));
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        let mut show: Option<Vec<String>> = None;
        egui::Window::new(w.title())
            .id(egui::Id::new("apply-detail-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(900.0)
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    "Copies this joint's connections, plates and bolts onto the other joints of \
                     its kind: its mirror images, and the same joint at other widths of the body.",
                    "A joint is of this kind when a move with a mirror or a quarter, half or \
                     three-quarter turn about the vertical pairs its member ends one to one with \
                     this joint's: the same class and shape of section, directions within the \
                     limit; lengths are free. How the ends are held, the leg bolted, the number, \
                     size and grade of the bolts, their gauge lines and distances, a plate's \
                     thickness and welds are kept, always. What the other angles need is worked \
                     out again and said in the row: where along a member its bolts lie, where a \
                     plate's outline runs and how it is bent, where the steel stops. Each copy is \
                     then looked at in its own place: parts running into each other, bolts too \
                     near an edge by the design code's distances. No force is looked at: whether \
                     a joint holds is known after a run only. Nothing is written before the \
                     button below (one undo step); the copies count as given by hand, so nothing \
                     lays them out again.",
                    APPLY_ANCHOR,
                    || crate::help::open_section(APPLY_PAGE.0, APPLY_PAGE.1),
                );
                let mut again = false;
                ui.horizontal_wrapped(|ui| {
                    ohl_ui::tool_window::label(
                        ui,
                        "Directions may differ by",
                        "How far a member may point another way than at this joint and still be \
                         its counterpart. On a tapering body the braces of the next panel are a \
                         few degrees flatter or steeper. The limit only says which joints are \
                         listed; whether the detail fits is looked at joint by joint.",
                    );
                    egui::ComboBox::from_id_salt("apply-limit")
                        .selected_text(format!("{:.0}°", w.limit_deg))
                        .width(56.0)
                        .show_ui(ui, |ui| {
                            for x in NEAR_CHOICES {
                                again |= ui
                                    .selectable_value(&mut w.limit_deg, x, format!("{x:.0}°"))
                                    .changed();
                            }
                        });
                    again |= ui
                        .checkbox(&mut w.sizes, "also joints with other sizes of section")
                        .on_hover_text(
                            "A lighter angle higher up, for example. The row names the sizes; the \
                             bolts keep their size and number, their distances are checked on \
                             that leg.",
                        )
                        .changed();
                });
                if again {
                    w.error = None;
                }
                if let Some(e) = &w.error {
                    crate::app::error_label(ui, e.clone());
                }
                let mut writable = true;
                let ApplyWindow {
                    preview,
                    error,
                    ticked,
                    each,
                    shown,
                    only,
                    ..
                } = &mut w;
                match preview.as_ref().filter(|p| p.key == key) {
                    None if error.is_some() => {}
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Trying it at every joint of this kind, on a copy…");
                        });
                    }
                    Some(p) => {
                        not_of_the_kind(ui, &p.plan, only);
                        show = list(ui, &p.plan, ticked, each, shown);
                        if let Some((b, _, along)) = &p.from {
                            for n in &b.notes {
                                crate::notes::label(ui, n);
                            }
                            writable = self.along_words(ui, along);
                        }
                    }
                }
                let ready = w
                    .preview
                    .as_ref()
                    .is_some_and(|p| p.key == key && p.revision == revision);
                let n = if ready { w.ticked.len() } else { 0 };
                ui.label(
                    egui::RichText::new(
                        "The joints are not calculated by this: run Results after.",
                    )
                    .weak(),
                );
                use ohl_ui::tool_window::{Keys, Pressed, buttons};
                match buttons(
                    ui,
                    &match n {
                        0 => "Use the detail".to_owned(),
                        1 => "Use at 1 joint".to_owned(),
                        n => format!("Use at {n} joints"),
                    },
                    ready && n > 0 && writable,
                    Some(if !writable {
                        "What the copy brings along cannot be written: see above"
                    } else if ready {
                        "Tick at least one joint"
                    } else {
                        "The list is being worked out"
                    }),
                    Keys::Both,
                ) {
                    Some(Pressed::Action) => apply = true,
                    Some(Pressed::Cancel) => cancel = true,
                    None => {}
                }
            });
        if let Some(joints) = show {
            self.selected = joints.into_iter().map(Handle::Joint).collect();
        }
        if apply && let Some(p) = &w.preview {
            let from = p.from.as_ref();
            let ask = UseAsk {
                sections: from.map_or(&self.loads.sections, |f| &f.0.sections),
                bolts: &bolts.0,
                dir: dir.as_deref(),
                limit_deg: w.limit_deg,
                sizes: w.sizes,
                only: None,
            };
            match use_detail(
                &text,
                (from.map_or(text.as_str(), |f| &f.1), &w.joint),
                &ask,
                &p.plan,
                &w.ticked,
            )
            .and_then(|after| {
                let along = match from {
                    Some(f) => self.write_along(&f.0, &after)?,
                    None => String::new(),
                };
                Ok((after, along))
            }) {
                Ok((after, along)) => {
                    let n = w.ticked.len();
                    if let Some(f) = self.file.as_mut() {
                        // (Alone: the layout does not follow it, the file is
                        // what the list said.)
                        f.edit_alone(
                            &format!("Joint {}'s detail at {n} joint(s)", w.joint),
                            |doc, _| {
                                if let Ok(d) = after.parse::<toml_edit::DocumentMut>() {
                                    *doc = d;
                                }
                            },
                        );
                    }
                    let marked = p
                        .plan
                        .uses
                        .iter()
                        .filter(|u| w.ticked.contains(&u.joint) && u.why_not.is_some())
                        .count();
                    self.message = Some((
                        format!(
                            "joint {}'s detail used at {n} joint(s) (one undo step){}{}. Not \
                             calculated yet: run Results.{along}",
                            w.joint,
                            replaced_words(&p.plan, &w.ticked),
                            if marked == 0 {
                                String::new()
                            } else {
                                format!(", {marked} of them marked as needing a hand detail")
                            }
                        ),
                        false,
                    ));
                    return;
                }
                Err(e) => w.error = Some(e),
            }
        }
        if open && !cancel {
            self.apply_window = Some(w);
        }
    }
}

/// How many of the joints ticked have their own detail replaced, in words
/// (empty: none).
pub(crate) fn replaced_words(plan: &UsePlan, ticked: &BTreeSet<String>) -> String {
    let of = |hand: bool| {
        plan.uses
            .iter()
            .filter(|u| ticked.contains(&u.joint) && u.replaces() && u.by_hand == hand)
            .count()
    };
    match (of(false), of(true)) {
        (0, 0) => String::new(),
        (l, 0) => format!(", {l} of them with their own detail (laid out) replaced"),
        (0, h) => format!(", {h} of them with their own detail (by hand) replaced"),
        (l, h) => format!(
            ", {} of them with their own detail replaced ({l} laid out, {h} by hand)",
            l + h
        ),
    }
}

/// The joints pasted onto that are not of the copy's kind, said.
fn not_of_the_kind(ui: &mut egui::Ui, plan: &UsePlan, only: &[String]) {
    let there =
        |j: &String| plan.uses.iter().any(|u| u.joint == *j) || plan.left.iter().any(|l| l.0 == *j);
    let not: Vec<&str> = only
        .iter()
        .filter(|j| !there(j))
        .map(String::as_str)
        .collect();
    if !not.is_empty() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            format!(
                "Not at {}: other members arrive there, or in other directions. Below: the \
                 joints of this structure it can go to.",
                not.join(", ")
            ),
        );
    }
}

/// The list to tick from; the joints whose ticks were just changed (shown
/// in the 3D view).
fn list(
    ui: &mut egui::Ui,
    plan: &UsePlan,
    ticked: &mut BTreeSet<String>,
    each: &mut bool,
    shown: &mut Shown,
) -> Option<Vec<String>> {
    if plan.uses.is_empty() && plan.left.is_empty() {
        ui.add_space(4.0);
        ui.label("No other joint of this structure is of this kind.");
        ui.label(
            egui::RichText::new(
                "Its members arrive nowhere else in the same classes and directions. A wider \
                 limit above finds joints less alike.",
            )
            .weak(),
        );
        return None;
    }
    let rows = rows(plan, *each);
    let list: Vec<TickRow> = rows.iter().map(|r| r.0.clone()).collect();
    let joints: BTreeMap<&str, &Vec<String>> =
        rows.iter().map(|(r, j)| (r.key.as_str(), j)).collect();
    // A row is ticked when all its joints are.
    let before: BTreeSet<String> = rows
        .iter()
        .filter(|(_, j)| j.iter().all(|x| ticked.contains(x)))
        .map(|(r, _)| r.key.clone())
        .collect();
    let mut on = before.clone();
    tick_rows(
        ui,
        egui::Id::new("apply-detail-list"),
        &kinds(),
        &list,
        shown,
        &mut on,
        220.0,
        "joint",
        |ui, _| {
            ui.checkbox(each, "one row per joint")
                .on_hover_text("Off: joints that differ in the same way share one row");
        },
    );
    let mut changed = Vec::new();
    for key in on.symmetric_difference(&before) {
        for j in joints.get(key.as_str()).into_iter().flat_map(|v| v.iter()) {
            if on.contains(key) {
                ticked.insert(j.clone());
            } else {
                ticked.remove(j);
            }
            changed.push(j.clone());
        }
    }
    ui.label(
        egui::RichText::new(format!(
            "{} of {} joint(s) of this kind ticked{}. A row clicked is shown in the 3D view.",
            ticked.len(),
            plan.uses.len() + plan.left.len(),
            replaced_words(plan, ticked),
        ))
        .weak(),
    );
    if !plan.left.is_empty() {
        egui::CollapsingHeader::new(format!("Cannot take it ({})", plan.left.len()))
            .id_salt("apply-detail-left")
            .default_open(plan.uses.is_empty())
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("apply-detail-left-list")
                    .max_height(100.0)
                    .show(ui, |ui| {
                        for (j, why) in &plan.left {
                            ui.label(
                                egui::RichText::new(format!("{j}: {why}"))
                                    .color(crate::notes::colour(ui, why)),
                            );
                        }
                    });
            });
    }
    (!changed.is_empty()).then_some(changed)
}
