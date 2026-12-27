// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Design steps** panel (2026-12-21, in place of the To do list):
//! what the structure still needs, in the order of the work, each step
//! with its state in numbers and one button that opens the window where it
//! is done. A lattice (or portal) structure and a pole have lists of their
//! own. Worked out from the file, the load table and the last run each
//! time; nothing is stored, and editing stays free: the list follows.
//!
//! What fails and what is NOT ON THE SAFE SIDE are steps of their own, and
//! what the program does not look at is said as a step: no line says
//! "done" of something nobody checked.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;
use ohl_structure_edit::{Missing, Need, Place};
use ohl_structures::StructureType;
use ohl_structures::structures::StructureKind;

use crate::app::{StructureApp, ok_color};
use crate::design_state::{DesignState, Tone};
use crate::layout::Panel;

/// How a step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The structure has it.
    Done,
    /// Something is missing.
    Open,
    /// Something fails.
    Bad,
    /// A result that may be too good, or not known.
    Doubt,
    /// Nothing the program checks, or something it can still add.
    Note,
}

impl Status {
    /// Its sign, beside the colour.
    pub fn sign(self) -> &'static str {
        match self {
            Status::Done => "✔",
            Status::Open => "○",
            Status::Bad => "✖",
            Status::Doubt => "⚠",
            Status::Note => "–",
        }
    }

    /// In words, for the hover.
    pub fn words(self) -> &'static str {
        match self {
            Status::Done => "The structure has it",
            Status::Open => "Still to do",
            Status::Bad => "Something fails",
            Status::Doubt => "A result may be too good here, or is not known",
            Status::Note => "Nothing is checked here: it is for you to judge",
        }
    }

    /// It asks for something before the design can be judged.
    pub fn calls(self) -> bool {
        matches!(self, Status::Open | Status::Bad)
    }

    fn color(self, ui: &egui::Ui) -> egui::Color32 {
        match self {
            Status::Done => ok_color(ui),
            Status::Open => ui.visuals().warn_fg_color,
            Status::Bad => {
                let [r, g, b, _] = crate::results_tab::DOES_NOT_FIT_COLOUR;
                egui::Color32::from_rgb(r, g, b)
            }
            Status::Doubt => {
                let [r, g, b, _] = crate::results_tab::NOT_SAFE_COLOUR;
                egui::Color32::from_rgb(r, g, b)
            }
            Status::Note => ui.visuals().weak_text_color(),
        }
    }
}

/// What a step's button does.
#[derive(Debug, Clone, PartialEq)]
pub enum Go {
    /// A panel to the front.
    Panel(Panel),
    /// The window that proposes the whole body.
    Body,
    /// The window for loads without a line.
    HandLoads,
    /// Every joint at the lowest level pinned.
    SupportFeet,
    /// The window that creates the members from the outline.
    CreateMembers,
    /// The window that chooses the members' sections.
    ChooseMembers,
    /// The window that turns the angles.
    Orient,
    /// Every load case run.
    Run,
    /// The joints laid out.
    LayOutJoints,
    /// The structure report.
    Report,
    /// The file saved.
    Save,
}

/// One line under a step.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// Something missing or worth a look: a click shows it.
    Go(Missing),
    /// A member that fails: a click selects it and shows its result.
    Member(String, String),
    /// Words only.
    Words(String),
}

/// One step of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// What the design needs.
    pub title: &'static str,
    /// How it stands.
    pub status: Status,
    /// What there is, in numbers, or what is missing.
    pub detail: String,
    /// The lines under it (shown while it is open).
    pub items: Vec<Item>,
    /// Its buttons: text, hover, what it does; the first is the way on.
    pub buttons: Vec<(&'static str, &'static str, Go)>,
    /// The design can be judged without it.
    pub optional: bool,
}

impl Step {
    fn new(title: &'static str, status: Status, detail: impl Into<String>) -> Self {
        Self {
            title,
            status,
            detail: detail.into(),
            items: Vec::new(),
            buttons: Vec::new(),
            optional: false,
        }
    }

    fn button(mut self, text: &'static str, tip: &'static str, go: Go) -> Self {
        self.buttons.push((text, tip, go));
        self
    }

    fn items(mut self, items: impl IntoIterator<Item = Item>) -> Self {
        self.items.extend(items);
        self
    }

    fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}

/// What the steps are worked out from, besides the structure.
pub struct Facts<'a> {
    /// The structure.
    pub t: &'a StructureType,
    /// What the next level lacks, and the advice.
    pub items: &'a [Missing],
    /// The load cases of the load table.
    pub cases: usize,
    /// Of them, cases whose loads come from a line.
    pub line_cases: usize,
    /// What is known of the design.
    pub state: DesignState,
    /// The angles that Orient angles would turn (none: being worked out).
    pub to_turn: Option<usize>,
    /// The height extension of the last run (none: as written).
    pub ran_on: Option<String>,
    /// The file has unsaved changes.
    pub dirty: bool,
    /// The structure stands in a line (its name there).
    pub placed: Option<String>,
}

fn many(n: usize, one: &str, more: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {more}"),
    }
}

/// Lines listed under a step before the rest is counted.
const LISTED: usize = 8;

fn listed(all: Vec<Item>) -> Vec<Item> {
    let n = all.len();
    let mut out: Vec<Item> = all.into_iter().take(LISTED).collect();
    if n > LISTED {
        out.push(Item::Words(format!("… and {} more", n - LISTED)));
    }
    out
}

impl Facts<'_> {
    /// What the next level lacks at `places`.
    fn lacks(&self, places: &[Place]) -> Vec<Item> {
        self.items
            .iter()
            .filter(|m| m.need == Need::Level && places.contains(&m.place))
            .cloned()
            .map(Item::Go)
            .collect()
    }

    /// Advice that says NOT ON THE SAFE SIDE or not checked.
    fn doubts(&self, place: Place) -> Vec<Item> {
        self.items
            .iter()
            .filter(|m| {
                m.need == Need::Advice
                    && m.place == place
                    && crate::notes::tone(&m.reason) == ohl_ui::notes::Tone::Red
            })
            .cloned()
            .map(Item::Go)
            .collect()
    }

    fn points(&self) -> Step {
        let t = self.t;
        let mut lacks = self.lacks(&[Place::Points]);
        let detached = self.doubts(Place::Points);
        let tip = "The points where the wires' strings hang, with their insulators: Attachment \
                   points & insulators";
        let go = Go::Panel(Panel::PointsInsulators);
        if t.points.is_empty() {
            return Step::new(
                "Attachment points",
                Status::Open,
                "none yet: where the wires hang decides the arms and the body",
            )
            .button("Attachment points", tip, go);
        }
        let status = match (lacks.is_empty(), detached.is_empty()) {
            (false, _) => Status::Open,
            (true, false) => Status::Doubt,
            (true, true) => Status::Done,
        };
        lacks.extend(detached);
        Step::new(
            "Attachment points",
            status,
            format!(
                "{}, {}",
                many(t.points.len(), "point", "points"),
                many(t.strings.len(), "insulator string", "insulator strings")
            ),
        )
        .items(listed(lacks))
        .button("Attachment points", tip, go)
    }

    fn body(&self) -> Step {
        let t = self.t;
        let tip = "Widths, panels, arms, peak and feet proposed from the height and the attachment \
                   points, with a live picture: Body › Body from the attachment points";
        if t.members.is_empty() {
            return Step::new(
                "Body",
                Status::Open,
                "no member yet: legs, panels, arms and peak are proposed from the points",
            )
            .button("Propose the body…", tip, Go::Body)
            .button(
                "Generators",
                "One part at a time: Body › Generators",
                Go::Panel(Panel::Generators),
            );
        }
        let level = self.lacks(&[Place::Body]);
        Step::new(
            "Body",
            if level.is_empty() {
                Status::Done
            } else {
                Status::Open
            },
            format!(
                "{}, {}",
                many(t.nodes.len(), "joint", "joints"),
                many(t.members.len(), "member", "members")
            ),
        )
        .items(level)
        .button(
            "Generators",
            "What each generator made, to change and build again: Body › Generators",
            Go::Panel(Panel::Generators),
        )
    }

    fn feet(&self) -> Step {
        let t = self.t;
        let held = t.nodes.iter().filter(|n| n.support.is_some()).count();
        let tip = "Every joint at the lowest level held in place, free to turn (pinned)";
        if t.nodes.is_empty() {
            return Step::new("Feet", Status::Open, "no joint yet: the body first");
        }
        if held == 0 {
            return Step::new(
                "Feet",
                Status::Open,
                "no joint is supported: the structure stands on nothing",
            )
            .button("Support the feet", tip, Go::SupportFeet);
        }
        let lacks = self.lacks(&[Place::Joints]);
        Step::new(
            "Feet",
            if lacks.is_empty() {
                Status::Done
            } else {
                Status::Open
            },
            format!("{} supported", many(held, "joint", "joints")),
        )
        .items(listed(lacks))
        .button(
            "Supports",
            "Each supported joint and how it is held: Design › Supports",
            Go::Panel(Panel::Supports),
        )
    }

    fn loads(&self) -> Step {
        let step = match self.cases {
            0 => Step::new(
                "Load cases",
                Status::Open,
                "none yet: without loads nothing can be chosen or calculated",
            ),
            n => {
                let from = match self.line_cases {
                    0 => "typed by hand, not from a line".to_owned(),
                    k if k == n => "from the line".to_owned(),
                    k => format!("{k} from the line, {} typed by hand", n - k),
                };
                Step::new(
                    "Load cases",
                    Status::Done,
                    format!("{}, {from}", many(n, "case", "cases")),
                )
            }
        };
        let step = match self.line_cases {
            0 => step.button(
                "Loads without a line…",
                "From wind span, weight span, tension and line angle, or forces typed. When it \
                 stands in a line, open it from there: its loads come with it",
                Go::HandLoads,
            ),
            _ => step,
        };
        step.button(
            "Load case editor",
            "Every load case with what it takes: Loads › Load case editor",
            Go::Panel(Panel::LoadRecipes),
        )
    }

    fn sections(&self) -> Step {
        let t = self.t;
        if t.members.is_empty() {
            return Step::new(
                "Cross-sections",
                Status::Open,
                "no member yet: the body first",
            );
        }
        let bare = ohl_structure_link::outline_members::bare_members(t);
        let used: BTreeSet<&str> = t
            .members
            .iter()
            .filter_map(|m| m.section.as_deref())
            .collect();
        if bare > 0 {
            return Step::new(
                "Cross-sections",
                Status::Open,
                format!(
                    "{} of {} without one",
                    many(bare, "member", "members"),
                    t.members.len()
                ),
            )
            .items(listed(self.lacks(&[Place::Members, Place::CreateMembers])))
            .button(
                "Create the members…",
                "Proposes a section for every member without one and groups them, from the \
                 loads there are; nothing is written before Apply",
                Go::CreateMembers,
            );
        }
        Step::new(
            "Cross-sections",
            Status::Done,
            format!(
                "{} with {}",
                many(t.members.len(), "member", "members"),
                many(used.len(), "different section", "different sections")
            ),
        )
        .button(
            "Choose the members…",
            "The lightest section per group that passes, from the loads there are; nothing is \
             written before Apply",
            Go::ChooseMembers,
        )
    }

    fn angles(&self) -> Option<Step> {
        let t = self.t;
        if t.members.is_empty() || !t.detail().is_design() {
            return None;
        }
        let tip = "Legs heel out with their flanges in the faces, bracing flat in its face: \
                   Design › Orient angles";
        Some(match self.to_turn {
            Some(0) => Step::new(
                "Angles turned",
                Status::Done,
                "legs heel out, bracing in the faces",
            ),
            Some(n) => Step::new(
                "Angles turned",
                Status::Open,
                format!(
                    "{} not turned into the faces: most joints cannot be laid out like this",
                    many(n, "angle is", "angles are")
                ),
            )
            .button("Orient angles…", tip, Go::Orient),
            None => Step::new("Angles turned", Status::Note, "being looked at…"),
        })
    }

    fn check(&self) -> Step {
        let title = "Check";
        let run = (
            "Calculate",
            "Every load case, the forces and the usage of every part: Results › Run",
        );
        let show = "Usage per part and case: Results › FE results";
        let results = Go::Panel(Panel::Results);
        match &self.state {
            DesignState::NotComplete => Step::new(title, Status::Open, "after the steps above"),
            DesignState::NoLoads => Step::new(title, Status::Open, "needs a load case"),
            DesignState::NotCalculated { .. } => Step::new(
                title,
                Status::Open,
                "not calculated: nothing says yet whether it stands",
            )
            .button(run.0, run.1, Go::Run),
            DesignState::OutOfDate => Step::new(
                title,
                Status::Open,
                "the structure or its loads changed since the last calculation",
            )
            .button(run.0, run.1, Go::Run),
            DesignState::Running => Step::new(title, Status::Open, "calculating…"),
            DesignState::Failed(e) => Step::new(title, Status::Bad, "the calculation failed")
                .items([Item::Words(e.clone())])
                .button("Results", show, results),
            DesignState::Calculated {
                verdict: v,
                left,
                incomplete,
            } => {
                let mut items: Vec<Item> = v
                    .unsolved
                    .iter()
                    .map(|(c, e)| Item::Words(format!("case {c} not solved: {e}")))
                    .collect();
                items.extend(by_cause(&v.over));
                if *left > 0 {
                    items.push(Item::Words(format!(
                        "{} not calculated",
                        many(*left, "load case", "load cases")
                    )));
                }
                if *incomplete > 0 {
                    items.push(Item::Words(format!(
                        "{} lack a wire the line did not solve",
                        many(*incomplete, "case", "cases")
                    )));
                }
                let status = match self.state.tone() {
                    Tone::Good => Status::Done,
                    Tone::Bad => Status::Bad,
                    Tone::Doubt => Status::Doubt,
                    Tone::Open => Status::Open,
                };
                let detail = match status {
                    Status::Bad => v.failing_words(),
                    _ if v.largest.is_none() => "nothing could be checked".into(),
                    _ => format!(
                        "largest usage {} in {}",
                        v.largest_words(),
                        many(v.cases, "load case", "load cases")
                    ),
                };
                let step = Step::new(title, status, detail).items(listed(items));
                let step = match (v.members_over.is_empty(), *left > 0) {
                    (false, _) => step.button(
                        "Choose the members…",
                        "The lightest section per group that passes; nothing is written before \
                         Apply",
                        Go::ChooseMembers,
                    ),
                    (true, true) => step.button(run.0, run.1, Go::Run),
                    _ => step,
                };
                step.button("Results", show, results)
            }
        }
    }

    fn assumptions(&self) -> Option<Step> {
        let DesignState::Calculated { verdict: v, .. } = &self.state else {
            return None;
        };
        let title = "Not on the safe side";
        if !v.in_doubt() {
            return Some(Step::new(
                title,
                Status::Done,
                "the calculation names nothing that could make its result too good",
            ));
        }
        let mut items: Vec<Item> = v
            .not_safe_notes
            .iter()
            .map(|n| Item::Words(n.clone()))
            .collect();
        if !v.not_safe.is_empty() {
            items.push(Item::Words(format!(
                "{} checked in part only: the usage may be too low",
                many(v.not_safe.len(), "part", "parts")
            )));
        }
        if !v.unchecked.is_empty() {
            items.push(Item::Words(format!(
                "{} not checked: no capacity known",
                many(v.unchecked.len(), "part", "parts")
            )));
        }
        Some(
            Step::new(
                title,
                Status::Doubt,
                format!(
                    "{} to read: the usage may be too low",
                    many(items.len(), "point", "points")
                ),
            )
            .items(listed(items))
            .button(
                "Results",
                "What each means, and what makes it safe: Results › FE results",
                Go::Panel(Panel::Results),
            ),
        )
    }

    fn heights(&self) -> Option<Step> {
        let t = self.t;
        let n = t.extensions.len();
        if n == 0 {
            return None;
        }
        let lacks = self.lacks(&[Place::Extensions]);
        if !lacks.is_empty() {
            return Some(
                Step::new(
                    "Every height",
                    Status::Open,
                    format!("{} not complete", many(n, "extension", "extensions")),
                )
                .items(listed(lacks))
                .button(
                    "Extensions",
                    "The height extensions, their pieces and legs: Body › Extensions",
                    Go::Panel(Panel::Extensions),
                ),
            );
        }
        let detail = match &self.state {
            DesignState::Calculated { .. } => format!(
                "calculated {} only; the structure has {}: calculate each height",
                self.ran_on
                    .as_deref()
                    .map_or("as written".to_owned(), |e| format!("on extension {e}")),
                many(n, "extension", "extensions")
            ),
            _ => format!(
                "{}: a calculation is of one height at a time",
                many(n, "extension", "extensions")
            ),
        };
        Some(Step::new("Every height", Status::Note, detail).button(
            "Results",
            "The extension to calculate is chosen there: Results › FE results",
            Go::Panel(Panel::Results),
        ))
    }

    fn joints(&self) -> Option<Step> {
        let t = self.t;
        if !matches!(t.kind, StructureKind::Lattice | StructureKind::Portal)
            || t.members.is_empty()
            || !t.detail().is_design()
        {
            return None;
        }
        let bare = t.ends_without_joint_details();
        let ends = t.members.len() * 2;
        let provisional = t.provisional_bolts().len();
        let step = if bare.is_empty() && provisional == 0 {
            Step::new(
                "Joints",
                Status::Done,
                "every member end has its connection",
            )
        } else if bare.is_empty() {
            Step::new(
                "Joints",
                Status::Note,
                format!(
                    "every member end has its connection; {} still to be chosen",
                    many(provisional, "provisional bolt", "provisional bolts")
                ),
            )
        } else {
            let joints: BTreeSet<&str> = bare.iter().map(|(_, j)| *j).collect();
            Step::new(
                "Joints",
                Status::Note,
                format!(
                    "{} of {ends} member ends without a connection, at {}: until then the \
                     members are checked in the simple form and no joint is",
                    bare.len(),
                    many(joints.len(), "joint", "joints")
                ),
            )
        };
        Some(
            step.optional()
                .button(
                    "Lay out joints…",
                    "Places the member ends so that they fit, with a preview of each joint: \
                     Design › Lay out joints",
                    Go::LayOutJoints,
                )
                .button(
                    "Joint details",
                    "One joint at a time, by hand: Design › Joint details",
                    Go::Panel(Panel::JointDetails),
                ),
        )
    }

    fn not_looked_at(&self) -> Step {
        let list = not_looked_at(self.t);
        Step::new(
            "Not looked at by the program",
            Status::Note,
            format!("{} for you to judge", many(list.len(), "point", "points")),
        )
        .items(list.iter().map(|s| Item::Words((*s).to_owned())))
    }

    fn report(&self) -> Step {
        let ready = matches!(self.state, DesignState::Calculated { .. });
        let step = Step::new(
            "Weight and report",
            Status::Note,
            if ready {
                "the report carries what fails and what is not on the safe side with it"
            } else {
                "the weight is there at any time, the report after a calculation"
            },
        )
        .optional();
        let step = if ready {
            step.button(
                "Structure report…",
                "Model, loads, results, usage and assumptions in one file",
                Go::Report,
            )
        } else {
            step
        };
        if self.t.members.is_empty() {
            step
        } else {
            step.button(
                "Weight & quantities",
                "The weight and the part list: Design › Weight & quantities",
                Go::Panel(Panel::Quantities),
            )
        }
    }

    fn back(&self) -> Step {
        let to = match &self.placed {
            Some(p) => format!("{p}: the line application reads the file again once it is saved"),
            None => "a line's project takes the file as a structure type".into(),
        };
        if self.dirty {
            Step::new("Into the line", Status::Open, format!("not saved; {to}"))
                .optional()
                .button("Save", "File › Save", Go::Save)
        } else {
            Step::new("Into the line", Status::Note, format!("saved; {to}")).optional()
        }
    }

    fn shaft(&self) -> Step {
        let t = self.t;
        let outline = t.detail().level() >= 2;
        let tip = "The pole's length and its diameters or widths over the height: Body › Pole";
        Step::new(
            "Shaft",
            if outline { Status::Done } else { Status::Open },
            if outline {
                "its outline is there"
            } else {
                "no outline yet: the diameter or width at two heights at least"
            },
        )
        .button("Pole", tip, Go::Panel(Panel::Pole))
    }

    fn material(&self) -> Step {
        let t = self.t;
        let lacks: Vec<Item> = match t.detail().level() {
            0 | 1 => Vec::new(),
            _ => self.lacks(&[Place::Pole]),
        };
        let tip = "Material, strength and wall of the shaft: Design › Pole design";
        let step = if t.detail().level() < 2 {
            Step::new("Material and wall", Status::Open, "after the outline")
        } else if lacks.is_empty() && t.detail().is_design() {
            Step::new("Material and wall", Status::Done, "given")
        } else {
            Step::new("Material and wall", Status::Open, "not all given").items(lacks)
        };
        step.button("Pole design", tip, Go::Panel(Panel::PoleDesign))
    }

    /// The steps of the structure's kind, in the order of the work.
    pub fn steps(&self) -> Vec<Step> {
        let mut out = vec![self.points()];
        if is_pole(self.t) {
            out.push(self.shaft());
            out.push(self.material());
            out.push(self.loads());
        } else {
            out.push(self.body());
            out.push(self.feet());
            out.push(self.loads());
            out.push(self.sections());
            out.extend(self.angles());
        }
        out.push(self.check());
        out.extend(self.assumptions());
        out.extend(self.heights());
        out.extend(self.joints());
        out.push(self.not_looked_at());
        out.push(self.report());
        out.push(self.back());
        out
    }
}

/// A pole described by its shaft (no joints and members).
fn is_pole(t: &StructureType) -> bool {
    t.members.is_empty() && (t.kind == StructureKind::Pole || t.pole.is_some())
}

/// What no calculation of the program covers for this kind of structure.
fn not_looked_at(t: &StructureType) -> Vec<&'static str> {
    let mut out = Vec::new();
    if is_pole(t) {
        out.push("the arms, how they are fixed to the shaft, and the wind on them; equipment that is not \
             given (Loads \u{203a} Equipment)");
        out.push("slip joints, flange joints, holes and door openings");
        out.push(
            "the foundation or embedment (calculated in OHL-Foundations), the base plate and its \
             anchors (the reactions are given)",
        );
        out.push("how far the top moves, against a limit");
        out.push("vibration in steady wind, and fatigue");
    } else {
        out.push(
            "the foundation (calculated in OHL-Foundations), the stubs, base plates and anchors \
             (the reactions are given)",
        );
        out.push("how far the structure moves, against a limit");
        out.push("a structure or a member that does not stand quite straight");
        out.push("vibration and fatigue");
    }
    out.push(
        "whether the load cases are all a design needs: broken wire, one-sided pull, ice, wind \
         from other directions, erection and maintenance",
    );
    out
}

/// A check's words with the cause first: what a person can act on, in a
/// sentence. The numbers as the check gives them stay on the hover.
pub fn plain_reason(governs: &str) -> String {
    // How far the member is free: "KL/r 210 (v over J1–J4 (18.15 m), from
    // the bracing)".
    let free = governs
        .split_once(", from the bracing)")
        .and_then(|(a, _)| {
            let open = a.rfind(" over ")?;
            Some(a[open + 6..].trim().to_owned())
        });
    let slender = governs
        .split_once("KL/r ")
        .and_then(|(_, r)| r.split_once(" above "))
        .filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .map(|(k, r)| {
            let limit: String = r.chars().take_while(char::is_ascii_digit).collect();
            format!("too slender: KL/r {k}, at most {limit}")
        });
    if governs.contains("not counted as bracing (KL/r above its limit") {
        let length = match &free {
            Some(f) => format!("it is taken as free over {f}"),
            None => "it is taken as free over the longer length".to_owned(),
        };
        return format!(
            "its bracing is too slender itself (KL/r over the limit) and does not hold it: \
             {length}. A stronger bracing helps, not a bigger member here"
        );
    }
    if let Some(s) = slender {
        return match free {
            Some(f) => format!("{s}; free over {f}"),
            None => s,
        };
    }
    if let Some(f) = free {
        return format!("it buckles, free over {f}");
    }
    // The check's own first words; the rest on the hover.
    // What it assumed, in square brackets, by its first words.
    if let Some((words, assumed)) = governs.split_once(" [assumed: ") {
        let what = assumed.split([':', ']', ';']).next().unwrap_or(assumed);
        return format!("{words}; assumed: {what}");
    }
    let first = governs.split("; ").next().unwrap_or(governs);
    match first.char_indices().nth(140) {
        Some((k, _)) => format!("{}…", &first[..k]),
        None => first.to_owned(),
    }
}

/// The parts over 100 % by what governs them: the worst of each cause, how
/// many more there are of it (172 members with one cause are one line to
/// act on, not 172).
pub fn by_cause(over: &[crate::design_state::Over]) -> Vec<Item> {
    let cause = |o: &crate::design_state::Over| -> (bool, String) {
        let r = plain_reason(&o.governs);
        let end = r
            .find(|c: char| matches!(c, ':' | ',' | ';') || c.is_ascii_digit())
            .unwrap_or(r.len());
        (o.member.is_some(), r[..end].trim().to_owned())
    };
    let mut groups: Vec<((bool, String), Vec<&crate::design_state::Over>)> = Vec::new();
    for o in over {
        let c = cause(o);
        match groups.iter_mut().find(|g| g.0 == c) {
            Some(g) => g.1.push(o),
            None => groups.push((c, vec![o])),
        }
    }
    groups
        .into_iter()
        .filter_map(|(_, of)| {
            let worst = of
                .iter()
                .copied()
                .reduce(|a, b| if b.usage > a.usage { b } else { a })?;
            let mut text = format!("{}: {}", worst.words(), plain_reason(&worst.governs));
            if of.len() > 1 {
                text.push_str(&format!(" ({} more for the same reason)", of.len() - 1));
            }
            Some(match &worst.member {
                Some(m) => Item::Member(m.clone(), text),
                None => Item::Words(text),
            })
        })
        .collect()
}

/// The step to go on with: what fails, else the first that is open and
/// needed.
pub fn next(steps: &[Step]) -> Option<usize> {
    steps
        .iter()
        .position(|s| s.status == Status::Bad && !s.optional)
        .or_else(|| steps.iter().position(|s| s.status.calls() && !s.optional))
        .or_else(|| {
            steps
                .iter()
                .position(|s| s.status == Status::Doubt && !s.optional)
        })
}

/// What the steps were worked out from: the file's and the libraries'
/// changes, the loads' and the runs', the angles to turn, unsaved changes,
/// where it stands in a line.
type Key = ([u64; 4], bool, Option<usize>, bool, Option<String>);

/// What the panel keeps between frames: which steps are unfolded, and how
/// many angles Orient angles would turn.
#[derive(Default)]
pub struct StepsPanel {
    /// Steps unfolded or folded by hand (else: only the next one is open).
    open: std::collections::BTreeMap<&'static str, bool>,
    /// The step last shown as the next one.
    next: Option<&'static str>,
    /// The steps as last worked out, and what from.
    made: Option<(Key, Arc<Vec<Step>>)>,
    turn: Option<((u64, u64), usize)>,
    job: Option<((u64, u64), Receiver<usize>)>,
}

impl StepsPanel {
    /// The angles to turn are being counted beside the panel (the answer
    /// not taken yet).
    #[cfg(test)]
    pub(crate) fn working(&self) -> bool {
        self.job.is_some()
    }
}

impl StructureApp {
    /// How many angles Orient angles would turn, worked out beside the
    /// window (none: not known yet).
    fn angles_to_turn(&mut self, ctx: &egui::Context) -> Option<usize> {
        let f = self.file.as_ref()?;
        let key = (f.revision(), self.libs_stamp);
        if let Some((k, rx)) = &self.steps.job {
            match rx.try_recv() {
                Ok(n) => {
                    self.steps.turn = Some((*k, n));
                    self.steps.job = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.steps.turn = Some((*k, 0));
                    self.steps.job = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some((k, n)) = &self.steps.turn
            && *k == key
        {
            return Some(*n);
        }
        let bare = ohl_structure_link::without_turn(f.structure(), &self.loads.sections);
        if bare.is_empty() {
            self.steps.turn = Some((key, 0));
            return Some(0);
        }
        if self.steps.job.is_none() {
            let (tx, rx) = channel();
            let (text, lib) = (f.text(), self.loads.sections.clone());
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let n =
                    ohl_structure_link::orient_new(&text, &lib, None, false).map_or(0, |(_, n)| n);
                let _ = tx.send(n);
                ctx.request_repaint();
            });
            self.steps.job = Some((key, rx));
        }
        None
    }

    /// The design's steps now (worked out again when something they are
    /// worked out from changed).
    pub(crate) fn design_steps(&mut self, ctx: &egui::Context) -> Arc<Vec<Step>> {
        let state = self.design_state();
        let to_turn = self.angles_to_turn(ctx);
        let placed = self.loads.placed_title();
        let Some((_, items)) = self.open_items() else {
            return Arc::default();
        };
        let Some(f) = &self.file else {
            return Arc::default();
        };
        let dirty = f.dirty() || self.loads.overrides_dirty;
        let key: Key = (
            [
                f.revision(),
                self.libs_stamp,
                self.loads.generation(),
                self.results.generation,
            ],
            self.results.running(),
            to_turn,
            dirty,
            placed.clone(),
        );
        if let Some((k, s)) = &self.steps.made
            && *k == key
        {
            return s.clone();
        }
        self.loads.refresh(f);
        let (cases, line_cases) = self.loads.case_counts();
        let t = f.structure_arc();
        let steps = Arc::new(
            Facts {
                t: &t,
                items: &items,
                cases,
                line_cases,
                state,
                to_turn,
                ran_on: self.results.ran_extension().map(str::to_owned),
                dirty,
                placed,
            }
            .steps(),
        );
        self.steps.made = Some((key, steps.clone()));
        steps
    }

    /// Does what a step's button says.
    pub(crate) fn take_step(&mut self, ctx: &egui::Context, go: &Go) {
        match go {
            Go::Panel(p) => self.focus_request = Some(*p),
            Go::Body => self.open_body_window(),
            Go::HandLoads => self.open_hand_loads(),
            Go::SupportFeet => {
                self.support_feet();
            }
            Go::CreateMembers => self.open_create_window(),
            Go::ChooseMembers => self.open_sizing_window(),
            Go::Orient => self.open_orient_window(),
            Go::Run => {
                self.results.case.clear();
                self.run_results(ctx);
                self.focus_request = Some(Panel::Results);
            }
            Go::LayOutJoints => {
                self.open_layout_window(None);
            }
            Go::Report => self.report_dialog(),
            Go::Save => {
                self.save(None);
            }
        }
    }

    /// The Design steps panel ([`Panel::Level`]).
    pub(crate) fn steps_ui(&mut self, ui: &mut egui::Ui) {
        let steps = self.design_steps(ui.ctx());
        if steps.is_empty() {
            return;
        }
        let next = next(&steps);
        let name = next.map(|k| steps[k].title);
        if self.steps.next != name {
            // Gone on to another step: folded as it comes.
            self.steps.next = name;
            self.steps.open.clear();
        }
        let mut go: Option<Go> = None;
        let mut show: Option<Item> = None;
        let level = self.file.as_ref().map(|f| {
            (
                f.structure().detail().level(),
                f.structure().detail().name(),
            )
        });
        if let Some((n, name)) = level {
            ui.label(
                egui::RichText::new(format!(
                    "Level {n} of 4 ({name}). Steps in the order of the work; do them in any \
                     order you like."
                ))
                .weak(),
            );
            ui.add_space(4.0);
        }
        for (k, s) in steps.iter().enumerate() {
            let is_next = next == Some(k);
            let open = *self.steps.open.get(s.title).unwrap_or(&is_next);
            let frame = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(8, 5))
                .corner_radius(4.0);
            let frame = if is_next {
                frame
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(ui.visuals().selection.stroke)
            } else {
                frame
            };
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = format!("{}. {}", k + 1, s.title);
                let head = ui
                    .horizontal_wrapped(|ui| {
                        ui.colored_label(s.status.color(ui), s.status.sign())
                            .on_hover_text(s.status.words());
                        let text = egui::RichText::new(title).strong();
                        let r = ui
                            .add(egui::Label::new(text).sense(egui::Sense::click()))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if open { "Fold" } else { "Show more" });
                        if s.optional {
                            ui.label(egui::RichText::new("optional").weak().small());
                        }
                        r
                    })
                    .inner;
                if head.clicked() {
                    self.steps.open.insert(s.title, !open);
                }
                ui.indent(("design-step", k), |ui| {
                    let detail = egui::RichText::new(&s.detail);
                    let detail = match s.status {
                        Status::Bad | Status::Doubt | Status::Open
                            if is_next || s.status == Status::Bad =>
                        {
                            detail.color(s.status.color(ui))
                        }
                        _ => detail,
                    };
                    let detail = match crate::notes::tone(&s.detail) {
                        ohl_ui::notes::Tone::Red => detail.color(ui.visuals().error_fg_color),
                        _ => detail,
                    };
                    ui.add(egui::Label::new(detail).wrap());
                    if !open {
                        return;
                    }
                    // What to do before what it is about: in sight however
                    // long the list.
                    if !s.buttons.is_empty() {
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            for (n, (text, tip, g)) in s.buttons.iter().enumerate() {
                                let text = egui::RichText::new(*text);
                                let text = if n == 0 && is_next {
                                    text.strong()
                                } else {
                                    text
                                };
                                if ui.button(text).on_hover_text(*tip).clicked() {
                                    go = Some(g.clone());
                                }
                            }
                        });
                    }
                    for i in &s.items {
                        if item_ui(ui, i) {
                            show = Some(i.clone());
                        }
                    }
                });
            });
            ui.add_space(2.0);
        }
        self.advice_ui(ui, &mut show);
        if let Some(g) = go {
            self.take_step(ui.ctx(), &g);
        }
        match show {
            Some(Item::Go(m)) => self.go_to(&m),
            Some(Item::Member(m, _)) => {
                self.selected = vec![ohl_structure_edit::Handle::Member(m)];
                self.focus_request = Some(Panel::Results);
            }
            _ => {}
        }
    }

    /// What reads but is worth a look, folded at the end of the list.
    fn advice_ui(&mut self, ui: &mut egui::Ui, show: &mut Option<Item>) {
        let Some((_, items)) = self.open_items() else {
            return;
        };
        let advice: Vec<&Missing> = items.iter().filter(|m| m.need == Need::Advice).collect();
        if advice.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(format!("Worth a look ({})", advice.len()))
            .id_salt("advice")
            .show(ui, |ui| {
                for m in advice {
                    let i = Item::Go(m.clone());
                    if item_ui(ui, &i) {
                        *show = Some(i);
                    }
                }
            });
    }
}

/// One line under a step; whether it was clicked.
fn item_ui(ui: &mut egui::Ui, i: &Item) -> bool {
    let (text, tip) = match i {
        Item::Words(w) => {
            let colour = crate::notes::red_or(ui, w, ui.visuals().text_color());
            let text = egui::RichText::new(format!("• {w}")).color(colour);
            ui.add(egui::Label::new(text).wrap());
            return false;
        }
        Item::Go(m) => (
            m.reason.clone(),
            if m.target.is_some() {
                "Show it in its table and select it"
            } else {
                "Show where it is done"
            },
        ),
        Item::Member(_, w) => (w.clone(), "Select it and show its result"),
    };
    let colour = crate::notes::red_or(ui, &text, ui.visuals().hyperlink_color);
    let text = egui::RichText::new(format!("• {text}")).color(colour);
    ui.link(text).on_hover_text(tip).clicked()
}
