// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Paste members** (2026-12-21): the window that opens when a copied part
//! of a structure is pasted. One question first: which of its joints goes on
//! which joint here (a click in the 3D view), the part drawn there before
//! anything is written. Turned, mirrored, also at the mirrored places, with
//! its joints' details: each a choice beside it. The button writes it as one
//! undo step ([`ohl_structure_link::paste_part`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_structure_edit::Handle;
use ohl_structure_edit::clip::Clip;
use ohl_structure_link::bring_along::Brought;
use ohl_structure_link::joint_kinds::{Map, maps};
use ohl_structure_link::make_room::{Room, make_room};
use ohl_structure_link::paste_arm::{Reach, fitted_arm, points_out};
use ohl_structure_link::paste_fit::{Fitted, fitted};
use ohl_structure_link::paste_part::{PartAsk, Pasted, Placed, images, paste_part};
use ohl_structures::{LibraryItem, StructureType};

use crate::app::StructureApp;

/// Its page and section of the manual.
pub(crate) const PASTE_PAGE: (&str, &str) = ("user-guide/structure-tools", PASTE_ANCHOR);
const PASTE_ANCHOR: &str = "paste-members";

/// The colour of the members a paste takes out, in the 3D view.
pub(crate) const GOES: [u8; 4] = [240, 60, 50, 255];

/// The window.
pub(crate) struct PasteWindow {
    clip: Clip,
    part: StructureType,
    /// The copy's joint that is put somewhere, and the joint here.
    held: String,
    pub onto: Option<String>,
    /// Quarter turns, and mirrored before.
    pub turn: usize,
    pub mirrored: bool,
    /// A panel or an arm: stretched to the legs there.
    pub stretch: bool,
    /// An arm: from where its tip is as far as it was.
    pub reach: Reach,
    /// The joint the turn was last chosen for.
    turned_for: Option<String>,
    /// The panels a generator made there made ordinary members.
    pub ordinary: bool,
    /// In place of the bracing there.
    pub in_place: bool,
    pub images: bool,
    pub details: bool,
    pub new_groups: bool,
    /// What it makes: worked out beside the window.
    pub tried: Option<(u64, Result<Tried, String>)>,
    job: Option<(u64, Receiver<Result<Tried, String>>)>,
}

/// The copy pasted on a copy of the file.
pub(crate) struct Tried {
    pub made: Pasted,
    /// The copy made ready for this structure's libraries, and what of it
    /// the paste writes there, in words.
    brought: Brought,
    along: Vec<String>,
    /// What is given up or goes to make room for it.
    room: Vec<String>,
}

/// The map of `turn` quarter turns, mirrored across x before.
fn map(turn: usize, mirrored: bool) -> Map {
    let (c, s) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][turn % 4];
    let f = if mirrored { -1.0 } else { 1.0 };
    let want = [[c * f, -s, 0.0], [s * f, c, 0.0], [0.0, 0.0, 1.0]];
    let same = |m: &Map| (0..3).all(|i| (0..3).all(|k| (m.m[i][k] - want[i][k]).abs() < 1e-9));
    let all = maps();
    let k = all.iter().position(same).unwrap_or(0);
    all[k]
}

impl PasteWindow {
    /// For the copied part `clip`, put on joint `onto` (none: to be picked).
    pub(crate) fn new(clip: Clip, onto: Option<String>) -> Result<Self, String> {
        let (_, part) = clip.structure()?;
        // Its lowest joint, the first of them: what it stands on.
        let z = |n: &ohl_structures::structures::TypeNode| n.point[2].si();
        let held = part
            .nodes
            .iter()
            .reduce(|a, b| if z(b) < z(a) - 1e-3 { b } else { a })
            .map(|n| n.id.clone())
            .ok_or("The copy holds no joint")?;
        // The same name here: most often a paste in the same structure.
        Ok(Self {
            clip,
            part,
            held,
            onto,
            turn: 0,
            mirrored: false,
            stretch: true,
            reach: Reach::Axis,
            turned_for: None,
            ordinary: false,
            in_place: true,
            images: true,
            details: true,
            new_groups: true,
            tried: None,
            job: None,
        })
    }

    /// The copy stretched to the legs at the joint picked, where it is a panel
    /// or an arm; or why not there.
    fn fit(&self, t: &StructureType) -> Option<Result<Fitted, String>> {
        let onto = self.onto.as_deref()?;
        let map = map(self.turn, self.mirrored);
        fitted(&self.part, &map, t, onto)
            .map(Ok)
            .or_else(|| fitted_arm(&self.part, &self.clip.open, &map, t, onto, self.reach))
    }

    /// Where it goes: each place (its mirrored ones too).
    fn places(&self, t: &StructureType, fit: Option<&Result<Fitted, String>>) -> Vec<Placed> {
        if self.stretch
            && let Some(f) = fit
        {
            return match f {
                // (A panel is the whole width of the body: no image of it.)
                Ok(f) if f.reaches.is_none() => vec![f.at.clone()],
                Ok(f) => self.with_images(t, f.at.clone()),
                Err(_) => Vec::new(),
            };
        }
        let Some(to) = self
            .onto
            .as_ref()
            .and_then(|j| t.nodes.iter().find(|n| n.id == *j))
            .map(|n| n.point.map(|v| v.si()))
        else {
            return Vec::new();
        };
        let Some(p) = Placed::held(&self.part, map(self.turn, self.mirrored), &self.held, to)
        else {
            return Vec::new();
        };
        self.with_images(t, p)
    }

    fn with_images(&self, t: &StructureType, p: Placed) -> Vec<Placed> {
        let mut out = vec![p];
        if self.images {
            for s in images(t) {
                out.push(out[0].image(s));
            }
        }
        out
    }

    /// Its members as they would lie, drawn in the 3D view.
    pub(crate) fn ghost(&self, t: &StructureType) -> Vec<[[f64; 3]; 2]> {
        self.places(t, self.fit(t).as_ref())
            .iter()
            .flat_map(|p| p.lines(&self.part))
            .collect()
    }

    /// What it shows is worked out, for what is chosen now.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> bool {
        self.job.is_none() && self.tried.is_some()
    }

    fn key(&self, revision: u64, libs: u64) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (revision, libs, &self.held, &self.onto, self.turn).hash(&mut h);
        (
            self.mirrored,
            (self.stretch, self.ordinary, self.in_place, self.reach),
            self.images,
            self.details,
            self.new_groups,
        )
            .hash(&mut h);
        h.finish()
    }
}

impl StructureApp {
    /// The part to be pasted as it would lie, in the 3D view.
    pub(crate) fn paste_ghost(&self) -> Vec<[[f64; 3]; 2]> {
        match (&self.paste_window, &self.file) {
            (Some(w), Some(f)) => w.ghost(f.structure()),
            _ => Vec::new(),
        }
    }

    /// The members the paste would take out, drawn in [`GOES`].
    pub(crate) fn paste_removes(&self) -> Vec<String> {
        match (&self.paste_window, &self.file) {
            (Some(w), Some(f)) if w.stretch && w.in_place => match w.fit(f.structure()) {
                Some(Ok(f)) => f.there,
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// The window; its section of the manual: [`PASTE_PAGE`].
    pub(crate) fn paste_window(&mut self, ctx: &egui::Context) {
        let Some(mut w) = self.paste_window.take() else {
            return;
        };
        let bolts = self.bolt_library();
        // The joint clicked in the 3D view (or in the lists): where it goes.
        if let [Handle::Joint(j)] = self.selected.as_slice() {
            w.onto = Some(j.clone());
        }
        // An arm onto a leg on the other side: turned there to start with.
        if w.onto != w.turned_for
            && let (Some(j), Some(f)) = (&w.onto, &self.file)
            && let Some(p) = f.structure().nodes.iter().find(|n| n.id == *j)
            && let Some((k, side)) = points_out(&w.part, &w.clip.open, &map(w.turn, w.mirrored))
            && side * p.point[k].si() < -1e-3
        {
            w.turn = (w.turn + 2) % 4;
        }
        w.turned_for.clone_from(&w.onto);
        let Some(revision) = self.file.as_ref().map(|f| f.revision()) else {
            return;
        };
        let key = w.key(revision, self.libs_stamp);
        let stale = w.tried.as_ref().is_none_or(|x| x.0 != key);
        let brought = (stale && w.job.is_none() && w.onto.is_some()).then(|| self.brought(&w.clip));
        let Some(f) = self.file.as_ref() else {
            return;
        };
        let t = f.structure();
        let fit = w.fit(t);
        let places = w.places(t, fit.as_ref());
        // A generator would build its own bracing again across the pasted one.
        let refused = w.stretch
            && fit.as_ref().is_some_and(|f| match f {
                Ok(f) => !w.ordinary && !f.made_by.is_empty(),
                Err(_) => true,
            });
        // A panel, and no arm: the whole width of the body.
        let whole = w.stretch && matches!(&fit, Some(Ok(f)) if f.reaches.is_none());
        let has_images = !images(t).is_empty();
        let groups = other_sections(&w.part, t);
        if let Some((k, rx)) = &w.job {
            match rx.try_recv() {
                Ok(r) => {
                    w.tried = Some((*k, r));
                    w.job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(_) => w.job = None,
            }
        }
        let fresh = w.tried.as_ref().is_some_and(|x| x.0 == key);
        if !fresh
            && !places.is_empty()
            && !refused
            && w.job.is_none()
            && let Some(brought) = brought
        {
            let text: Arc<str> = f.text().into();
            let dir = f
                .path()
                .and_then(|p| p.parent())
                .map(std::path::Path::to_owned);
            let (details, new_groups) = (w.details, w.new_groups);
            let room = fit.clone().and_then(Result::ok).filter(|_| w.stretch);
            let fit_notes = room.as_ref().map(|f| f.notes.clone()).unwrap_or_default();
            let (ordinary, in_place) = (w.ordinary, w.in_place);
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let brought = match brought {
                    Ok(b) => b,
                    Err(e) => return drop(tx.send(Err(e))),
                };
                let ask = PartAsk {
                    sections: &brought.sections,
                    bolts: &bolts.0,
                    dir: dir.as_deref(),
                    details,
                    new_groups,
                };
                let r = (|| -> Result<(Pasted, Vec<String>, Vec<String>), String> {
                    let room = match &room {
                        Some(f) => make_room(&text, f, ordinary, in_place)?,
                        None => Room::default(),
                    };
                    let text: &str = if room.text.is_empty() {
                        &text
                    } else {
                        &room.text
                    };
                    let mut made = paste_part(text, &brought.clip, &places, &ask)?;
                    let t = StructureType::parse(std::path::Path::new("s.ohls"), &made.text)
                        .map_err(|e| e.to_string())?;
                    made.notes.extend(brought.notes.iter().cloned());
                    made.notes.extend(room.loose(&t));
                    made.notes.extend(fit_notes);
                    let along = brought.words(&t, false);
                    Ok((made, along, room.words))
                })()
                .map(|(made, along, room)| Tried {
                    made,
                    brought,
                    along,
                    room,
                });
                let _ = tx.send(r);
            });
            w.job = Some((key, rx));
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let (mut open, mut apply, mut cancel) = (true, false, false);
        egui::Window::new(format!("Paste members from {}", w.clip.source))
            .id(egui::Id::new("paste-members-window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .show(ctx, |ui| {
                ohl_ui::tool_window::intro(
                    ui,
                    "Click the joint in the 3D view where the part goes. It is drawn there before \
                     anything is written.",
                    "The copied members are put down with new names. A joint that lands within a \
                     millimetre of one here is that joint; a member between two joints that have \
                     one already is not pasted again, so nothing is doubled. Each cross-section is \
                     turned as its place asks. The details of the joints that were copied whole \
                     come along where they fit; one that does not fit is left out and said. \
                     Supports, points, strings and loads do not come along. Nothing is written \
                     before the button below (one undo step), and nothing pasted counts as \
                     passing: run Results after.",
                    PASTE_ANCHOR,
                    || crate::help::open_section(PASTE_PAGE.0, PASTE_PAGE.1),
                );
                ui.horizontal_wrapped(|ui| {
                    if w.stretch && fit.is_some() {
                        // (All four corners land: none of them is held.)
                        ui.label("Put it at the height of joint");
                    } else {
                        ui.label("Put its joint");
                        egui::ComboBox::from_id_salt("paste-held")
                            .selected_text(&w.held)
                            .show_ui(ui, |ui| {
                                for j in &w.part.nodes {
                                    ui.selectable_value(&mut w.held, j.id.clone(), &j.id);
                                }
                            });
                        ui.label("on joint");
                    }
                    match &w.onto {
                        Some(j) => ui.strong(j),
                        None => ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "… click one in the 3D view",
                        ),
                    };
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Turned by");
                    for (k, words) in ["0°", "90°", "180°", "270°"].iter().enumerate() {
                        ui.selectable_value(&mut w.turn, k, *words)
                            .on_hover_text("About the vertical, seen from above, to the left");
                    }
                    ui.checkbox(&mut w.mirrored, "mirrored")
                        .on_hover_text("Left and right swapped, before it is turned");
                });
                if let Some(f) = &fit {
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(&mut w.stretch, true, "stretched to the legs here")
                            .on_hover_text(
                                "A panel: its four corners at the bottom go onto the legs at this \
                                 height, its four at the top onto their next level, what is \
                                 between in proportion; where the body ends here, the legs run on \
                                 straight. An arm: its root goes onto the two legs of the face it \
                                 points out of, its chords stay straight",
                            );
                        ui.radio_value(&mut w.stretch, false, "as it is");
                    });
                    if w.stretch {
                        match f {
                            Ok(f) => {
                                ui.label(egui::RichText::new(&f.words).weak());
                                reach_choice(ui, f, &mut w.reach);
                                room_choices(ui, f, &mut w.ordinary, &mut w.in_place);
                            }
                            Err(e) => {
                                ui.colored_label(ui.visuals().warn_fg_color, e);
                            }
                        }
                    }
                }
                if has_images && !whole {
                    ui.checkbox(&mut w.images, "also at its mirrored places")
                        .on_hover_text(
                            "The structure has a mirror symmetry: the part is put down at the \
                             other side too, mirrored",
                        );
                }
                ui.checkbox(&mut w.details, "with the joints' details")
                    .on_hover_text(
                        "Plates, bolts and connections of the joints whose members were all \
                         copied, where they fit",
                    );
                if !groups.is_empty() {
                    ui.checkbox(&mut w.new_groups, "keep the copy's sections")
                        .on_hover_text(format!(
                            "{} has another section here. On: the pasted members keep theirs, in \
                             a group of their own. Off: they take the section the group has here",
                            groups.join(", ")
                        ));
                }
                ui.separator();
                let ready = match (&w.onto, &w.tried) {
                    (None, _) => None,
                    _ if refused => None,
                    (_, Some((k, r))) if *k == key => Some(r),
                    _ => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Trying it on a copy…");
                        });
                        None
                    }
                };
                let mut writable = true;
                match ready {
                    Some(Ok(p)) => {
                        for x in &p.room {
                            ui.label(x);
                        }
                        summary(ui, &p.made);
                        writable = self.along_words(ui, &p.along);
                    }
                    Some(Err(e)) => {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    }
                    None => {}
                }
                let made = ready
                    .and_then(|r| r.as_ref().ok())
                    .map_or(0, |p| p.made.members.len());
                ui.label(egui::RichText::new("Not calculated by this: run Results after.").weak());
                use ohl_ui::tool_window::{Keys, Pressed, buttons};
                match buttons(
                    ui,
                    &match made {
                        0 => "Paste".to_owned(),
                        n => format!("Paste {n} member(s)"),
                    },
                    made > 0 && writable,
                    Some(match (&w.onto, ready) {
                        (None, _) => "Click the joint where it goes first",
                        _ if refused => match &fit {
                            Some(Ok(_)) => "Tick \"Make these panels ordinary members\" first",
                            _ => "It cannot go there: see above",
                        },
                        (_, Some(Ok(_))) if !writable => {
                            "What it brings along cannot be written: see above"
                        }
                        (_, Some(Ok(_))) => "Every one of its members is there already",
                        (_, Some(Err(_))) => "It cannot be pasted: see above",
                        _ => "It is being tried",
                    }),
                    Keys::Both,
                ) {
                    Some(Pressed::Action) => apply = true,
                    Some(Pressed::Cancel) => cancel = true,
                    None => {}
                }
            });
        if apply
            && let Some((k, Ok(x))) = &w.tried
            && *k == key
        {
            let p = &x.made;
            let after = p.text.clone();
            let along = match self.write_along(&x.brought, &after) {
                Ok(s) => s,
                Err(e) => {
                    self.message = Some((e, true));
                    self.paste_window = Some(w);
                    return;
                }
            };
            if let Some(f) = self.file.as_mut() {
                f.edit_alone(&format!("Paste {} member(s)", p.members.len()), |doc, _| {
                    if let Ok(d) = after.parse::<toml_edit::DocumentMut>() {
                        *doc = d;
                    }
                });
            }
            self.selected = p.members.iter().cloned().map(Handle::Member).collect();
            self.message = Some((
                format!(
                    "pasted: {} member(s), {} joint(s), {} detail(s) (one undo step). Not \
                     calculated yet: run Results.{along}",
                    p.members.len(),
                    p.joints.len(),
                    p.detailed.len()
                ),
                false,
            ));
            return;
        }
        if open && !cancel {
            self.paste_window = Some(w);
        }
    }
}

/// An arm: from where its tip is as far as the copy's, both distances said.
fn reach_choice(ui: &mut egui::Ui, f: &Fitted, reach: &mut Reach) {
    let Some(r) = &f.reaches else { return };
    ui.label("The tip stays as far");
    for (v, words, hover) in [
        (
            Reach::Axis,
            format!(
                "from the body's axis: {:.2} m ({:.2} m from its face here)",
                r.axis[0], r.axis[1]
            ),
            "The wire hangs as far from the middle of the line as where it was copied; the arm \
             becomes longer or shorter",
        ),
        (
            Reach::Face,
            format!(
                "from its face: {:.2} m ({:.2} m from the axis here)",
                r.face[1], r.face[0]
            ),
            "The arm stands as far out of the body as where it was copied; the wire hangs nearer \
             to the middle of the line or farther from it: look at the clearances",
        ),
    ] {
        ui.radio_value(reach, v, words).on_hover_text(hover);
    }
}

/// What is asked about the bracing of the panel there.
fn room_choices(ui: &mut egui::Ui, f: &Fitted, ordinary: &mut bool, in_place: &mut bool) {
    if f.there.is_empty() {
        return;
    }
    if !f.made_by.is_empty() {
        if !*ordinary {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "The bracing there is made by generator {}, which would build it again across \
                     the pasted one.",
                    f.made_by.join(", ")
                ),
            );
        }
        ui.checkbox(ordinary, "Make these panels ordinary members")
            .on_hover_text(
                "The generator gives up the panels from this height up. They keep their names, \
                 sections and joint details and are changed one by one from then on, as members \
                 drawn by hand. The panels below stay the generator's. Part of the same one undo \
                 step",
            );
        ui.label(
            egui::RichText::new(format!(
                "Afterwards generator {} takes no new panel on top: go on by pasting or drawing.",
                f.made_by.join(", ")
            ))
            .weak(),
        );
    }
    ui.checkbox(
        in_place,
        format!(
            "In place of the {} bracing member(s) there{}",
            f.there.len(),
            if *in_place { " (drawn red)" } else { "" }
        ),
    )
    .on_hover_text(format!(
        "On: they go, with their connections, drawn red in the 3D view until then. Off: they stay, and the pasted ones lie across \
         them; a member that is the same is not pasted again. {}",
        f.there.join(", ")
    ));
}

/// The groups of `part` whose members have another section in `t`.
fn other_sections(part: &StructureType, t: &StructureType) -> Vec<String> {
    let mut there: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    for m in &t.members {
        if let Some(g) = &m.group {
            there.entry(g).or_insert(m.section.as_deref());
        }
    }
    part.members
        .iter()
        .filter_map(|m| {
            let g = m.group.as_deref()?;
            (*there.get(g)? != m.section.as_deref()).then(|| g.to_owned())
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// What it makes, and what is left out or has to be looked at.
fn summary(ui: &mut egui::Ui, p: &Pasted) {
    let mut words = format!(
        "{} new member(s), {} new joint(s); lands on {} joint(s) here",
        p.members.len(),
        p.joints.len(),
        p.on.len()
    );
    if !p.kept.is_empty() {
        words.push_str(&format!("; {} member(s) there already, kept", p.kept.len()));
    }
    if !p.detailed.is_empty() {
        words.push_str(&format!(
            "; {} joint(s) with their detail",
            p.detailed.len()
        ));
    }
    ui.label(words);
    if !p.notes.is_empty() {
        egui::CollapsingHeader::new(format!("To look at ({})", p.notes.len()))
            .id_salt("paste-notes")
            .default_open(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(140.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for n in &p.notes {
                            ui.label(n);
                        }
                    });
            });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn each_turn_and_mirror_is_one_of_the_eight_maps() {
        let mut seen = Vec::new();
        for mirrored in [false, true] {
            for turn in 0..4 {
                let m = super::map(turn, mirrored);
                assert_eq!(m.mirrors, mirrored);
                assert!(!seen.contains(&m.name), "{}", m.name);
                seen.push(m.name);
            }
        }
        assert_eq!(super::map(1, false).apply([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]);
    }
}
