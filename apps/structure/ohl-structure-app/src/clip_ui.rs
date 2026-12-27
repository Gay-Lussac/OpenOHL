// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Copy, Cut and Paste** (2026-12-21; Edit menu, Cmd/Ctrl+C, X, V): what
//! is selected goes to the system clipboard as text
//! ([`ohl_structure_edit::clip`]), so it can be pasted in another window
//! too. A joint: its detail, pasted through the window *Use this detail at
//! other joints*, which says at each joint whether it fits. A member end:
//! its bolts, leg, gauges and distances. A member: its section and data. A
//! plate: its thickness and steel. The **Paint a member** tool gives one
//! member's section and data to each member clicked.
//!
//! Nothing pasted counts as passing: the message says that nothing is
//! calculated yet.

use eframe::egui;
use ohl_structure_edit::Handle;
use ohl_structure_edit::clip::{self, Clip, What};
use ohl_structure_link::bring_along::Brought;

use crate::app::StructureApp;
use crate::apply_window::ApplyWindow;
use crate::joint_panel::Picked;

/// Said after what changes the steel.
const NOT_CALCULATED: &str = "The results are out of date: run Results";

/// What Copy would take of the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Taken {
    Joint(String),
    End(String, String),
    Member(String),
    Plate(String),
    /// Members, and joints beside theirs.
    Part(Vec<String>, Vec<String>),
}

impl Taken {
    /// In words, after Copy ("joint L4A's detail").
    pub(crate) fn words(&self) -> String {
        match self {
            Taken::Joint(j) => format!("joint {j}'s detail"),
            Taken::End(m, j) => format!("{m}'s end at {j}"),
            Taken::Member(m) => format!("member {m}'s section and data"),
            Taken::Plate(p) => format!("plate {p}'s thickness and steel"),
            Taken::Part(m, _) => format!("{} members with their joints", m.len()),
        }
    }

    fn can_be_cut(&self) -> bool {
        matches!(self, Taken::Joint(_) | Taken::End(..) | Taken::Part(..))
    }
}

/// Members painted in one use of the tool.
pub(crate) struct Painter {
    from: Clip,
    ids: Vec<String>,
    /// The file's revision after the last one painted (another since: the
    /// next is a step of its own).
    revision: Option<u64>,
}

impl StructureApp {
    /// What Copy takes, or why nothing.
    pub(crate) fn copy_takes(&self) -> Result<Taken, String> {
        let f = self.file.as_ref().ok_or("No structure open")?;
        // A plate or a bolt picked in the joint shown.
        if let Some(p) = &self.joints.picked {
            let shown = self.joints.joint.as_deref();
            let at = |j: &str| {
                shown == Some(j)
                    && self
                        .selected
                        .iter()
                        .all(|h| *h == Handle::Joint(j.to_owned()))
            };
            match p {
                Picked::Plate(id) => {
                    let t = f.structure();
                    if t.plates.iter().any(|x| x.id == *id && at(&x.joint)) {
                        return Ok(Taken::Plate(id.clone()));
                    }
                }
                Picked::Bolt { member, joint, .. } if at(joint) => {
                    return Ok(Taken::End(member.clone(), joint.clone()));
                }
                Picked::Bolt { .. } => {}
            }
        }
        match self.selected.as_slice() {
            [Handle::Joint(j)] => Ok(Taken::Joint(j.clone())),
            [Handle::Member(m)] => Ok(Taken::Member(m.clone())),
            [Handle::Member(_), Handle::Joint(_)] | [Handle::Joint(_), Handle::Member(_)] => {
                match self.selected_ends().pop() {
                    Some((m, j)) => Ok(Taken::End(m, j)),
                    None => Err("That member does not end at that joint".to_owned()),
                }
            }
            [] => Err("Nothing is selected".to_owned()),
            more => {
                let mut m = Vec::new();
                let mut j = Vec::new();
                for h in more {
                    match h {
                        Handle::Member(x) => m.push(x.clone()),
                        Handle::Joint(x) => j.push(x.clone()),
                        _ => {}
                    }
                }
                if m.is_empty() {
                    return Err(
                        "Select one joint (its detail), one member (its section and data), a \
                         member and its joint (that end), or several members (a part)"
                            .to_owned(),
                    );
                }
                Ok(Taken::Part(m, j))
            }
        }
    }

    /// The member ends the selection says: each member selected at each
    /// joint selected that it ends at; else a bolt picked.
    fn selected_ends(&self) -> Vec<(String, String)> {
        let Some(f) = &self.file else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for h in &self.selected {
            if let Handle::Member(m) = h
                && let Some(x) = f.structure().members.iter().find(|x| x.id == *m)
            {
                for j in &x.nodes {
                    if self.selected.contains(&Handle::Joint(j.clone())) {
                        out.push((m.clone(), j.clone()));
                    }
                }
            }
        }
        if out.is_empty()
            && let Some(Picked::Bolt { member, joint, .. }) = &self.joints.picked
        {
            out.push((member.clone(), joint.clone()));
        }
        out
    }

    fn selected_members(&self) -> Vec<String> {
        self.selected
            .iter()
            .filter_map(|h| match h {
                Handle::Member(m) => Some(m.clone()),
                _ => None,
            })
            .collect()
    }

    /// `what`'s copy, or why there is none.
    pub(crate) fn clip_of(&self, what: &Taken) -> Result<Clip, String> {
        let f = self.file.as_ref().ok_or("No structure open")?;
        let (doc, t) = (f.doc(), f.structure());
        match what {
            Taken::Joint(j) => ohl_structure_link::clip_joint::copy_joint(doc, t, j),
            Taken::End(m, j) => {
                clip::copy_end(doc, t, m, j).ok_or(format!("{m} at {j}: nothing given at this end"))
            }
            Taken::Member(m) => clip::copy_member(doc, t, m).ok_or(format!("no member {m}")),
            Taken::Plate(p) => clip::copy_plate(doc, t, p).ok_or(format!("no plate {p}")),
            Taken::Part(m, j) => ohl_structure_link::paste_part::copy_part(
                doc,
                t,
                &m.iter().cloned().collect(),
                &j.iter().cloned().collect(),
            ),
        }
    }

    /// Copy (`cut`: and take it out).
    pub(crate) fn copy_selected(&mut self, ctx: &egui::Context, cut: bool) {
        let what = match self.copy_takes() {
            Ok(w) => w,
            Err(e) => return self.say(e, true),
        };
        if cut && !what.can_be_cut() {
            return self.say(
                format!(
                    "{} cannot be cut out: copy it, or delete what it belongs to",
                    what.words()
                ),
                true,
            );
        }
        let mut clip = match self.clip_of(&what) {
            Ok(c) => c,
            Err(e) => return self.say(e, true),
        };
        self.give_used(&mut clip);
        ctx.copy_text(clip.text());
        if !cut {
            return self.say(format!("copied: {}", what.words()), false);
        }
        // Members are deleted as Delete selected does, asked first.
        if let Taken::Part(m, _) = &what {
            self.selected = m.iter().cloned().map(Handle::Member).collect();
            self.ask_delete();
            return self.say(format!("copied: {}", what.words()), false);
        }
        if let Some(f) = self.file.as_mut() {
            // (Alone: the layout would lay out again what is cut.)
            f.edit_alone(&format!("Cut {}", what.words()), |doc, t| match &what {
                Taken::Joint(j) => {
                    ohl_structure_link::clip_joint::cut_joint(doc, t, j);
                }
                Taken::End(m, j) => {
                    ohl_structure_edit::connection_edits::clear_connection(doc, m, j);
                }
                Taken::Member(_) | Taken::Plate(_) | Taken::Part(..) => {}
            });
        }
        self.joints.picked = None;
        self.say(
            format!("cut: {} (one undo step). {NOT_CALCULATED}", what.words()),
            false,
        );
    }

    /// Load cases `which` (their places in the list) copied.
    pub(crate) fn copy_cases(&mut self, ctx: &egui::Context, which: &[usize]) {
        let Some(f) = &self.file else { return };
        if let Some(c) = clip::copy_cases(f.doc(), f.structure(), which) {
            ctx.copy_text(c.text());
            self.say(format!("copied: {}", c.of), false);
        }
    }

    /// The pole copied, with its section and material.
    pub(crate) fn copy_pole(&mut self, ctx: &egui::Context) {
        let Some(f) = &self.file else { return };
        if let Some(mut c) = clip::copy_pole(f.doc(), f.structure()) {
            self.give_used(&mut c);
            ctx.copy_text(c.text());
            self.say(format!("copied: {}", c.of), false);
        }
    }

    fn say(&mut self, words: String, wrong: bool) {
        self.message = Some((words, wrong));
    }

    /// Paste `text`, the clipboard's, onto what is selected.
    pub(crate) fn paste_text(&mut self, text: &str) {
        if self.file.is_none() {
            return self.say("Open or make a structure first".to_owned(), true);
        }
        match Clip::read(text) {
            Ok(c) => self.paste_clip(c),
            Err(e) => self.say(e, true),
        }
    }

    fn paste_clip(&mut self, c: Clip) {
        match c.what {
            What::Joint => {
                let onto: Vec<String> = self.picked_joints();
                match ApplyWindow::pasting(c, onto) {
                    Ok(w) => self.apply_window = Some(w),
                    Err(e) => self.say(e, true),
                }
            }
            What::LoadCases => {
                let Some(f) = self.file.as_mut() else { return };
                match f.edit(&format!("Paste {}", c.words()), |doc, _| {
                    clip::paste_cases(doc, &c)
                }) {
                    Ok(p) => self.say(cases_words(&p), false),
                    Err(e) => self.say(e, true),
                }
            }
            What::Equipment => {
                if let Some(f) = self.file.as_mut() {
                    let names = f.edit(&format!("Paste {}", c.words()), |doc, _| {
                        clip::paste_equipment(doc, &c)
                    });
                    let what = c.words();
                    self.say(
                        format!(
                            "{what}: here as {} (one undo step). {NOT_CALCULATED}",
                            names.join(", ")
                        ),
                        false,
                    );
                }
            }
            What::Pole => {
                let was = self
                    .file
                    .as_ref()
                    .is_some_and(|f| f.structure().pole.is_some());
                match self.paste_rows(&c, &|doc, c| clip::paste_pole(doc, c)) {
                    Ok(more) => self.say(
                        format!(
                            "{}{} (one undo step). {NOT_CALCULATED}.{more}",
                            c.words(),
                            if was {
                                ", in the place of the one here"
                            } else {
                                ""
                            }
                        ),
                        false,
                    ),
                    Err(e) => self.say(e, true),
                }
            }
            What::Part => {
                let onto = self.picked_joints().into_iter().next();
                match crate::paste_window::PasteWindow::new(c, onto) {
                    Ok(w) => self.paste_window = Some(w),
                    Err(e) => self.say(e, true),
                }
            }
            What::End => {
                let ends = self.selected_ends();
                if ends.is_empty() {
                    return self.say(
                        format!(
                            "The clipboard holds {}: select the members and the joint of the ends \
                             to give it to, or pick a bolt of one in the Detail view",
                            c.words()
                        ),
                        true,
                    );
                }
                let before = self.file.as_ref().map_or(String::new(), |f| f.text());
                let brought = match self.brought(&c) {
                    Ok(b) => b,
                    Err(e) => return self.say(e, true),
                };
                if let Some(f) = self.file.as_mut() {
                    f.edit(&format!("Paste {}", c.words()), |doc, _| {
                        clip::paste_end(doc, &brought.clip, &ends)
                    });
                }
                let more = notes_of(&brought);
                let at = ends.iter().map(|(_, j)| j.clone()).collect();
                self.look_for_misfits(before, at);
                self.say(
                    format!(
                        "{}: on {} member end(s) (what each bolts onto kept; one undo step). \
                         {NOT_CALCULATED}.{more}",
                        c.words(),
                        ends.len()
                    ),
                    false,
                );
            }
            What::Member => {
                let ids = self.selected_members();
                if ids.is_empty() {
                    return self.say(
                        format!(
                            "The clipboard holds {}: select the members to give it to",
                            c.words()
                        ),
                        true,
                    );
                }
                let before = self.file.as_ref().map_or(String::new(), |f| f.text());
                let pasted = self.paste_rows(&c, &|doc, c| {
                    clip::paste_member(doc, c, &ids);
                });
                let more = match pasted {
                    Ok(m) => m,
                    Err(e) => return self.say(e, true),
                };
                let at = self.joints_of(&ids);
                self.look_for_misfits(before, at);
                self.say(
                    format!(
                        "{}: on {} member(s) (one undo step). {NOT_CALCULATED}.{more}",
                        c.words(),
                        ids.len()
                    ),
                    false,
                );
            }
            What::Plate => {
                let Some(Picked::Plate(id)) = self.joints.picked.clone() else {
                    return self.say(
                        format!(
                            "The clipboard holds {}: pick the plate to give it to in the Detail \
                             view",
                            c.words()
                        ),
                        true,
                    );
                };
                let before = self.file.as_ref().map_or(String::new(), |f| f.text());
                let pasted = self.paste_rows(&c, &|doc, c| {
                    clip::paste_plate(doc, c, std::slice::from_ref(&id));
                });
                let more = match pasted {
                    Ok(m) => m,
                    Err(e) => return self.say(e, true),
                };
                let at = self.joint_of_plate(&id);
                self.look_for_misfits(before, at);
                self.say(
                    format!(
                        "{}: on plate {id} (one undo step). {NOT_CALCULATED}.{more}",
                        c.words()
                    ),
                    false,
                );
            }
        }
    }

    /// A member's or a plate's copy `c` written by `put`, with what it names
    /// of the libraries where it is missing. What more to say.
    fn paste_rows(
        &mut self,
        c: &Clip,
        put: &dyn Fn(&mut toml_edit::DocumentMut, &Clip),
    ) -> Result<String, String> {
        let brought = self.brought(c)?;
        self.section_there(&brought)?;
        let f = self.file.as_ref().ok_or("No structure open")?;
        let mut doc = f.doc().clone();
        put(&mut doc, &brought.clip);
        let along = self.write_along(&brought, &doc.to_string())?;
        if let Some(f) = self.file.as_mut() {
            f.edit(&format!("Paste {}", c.words()), |doc, _| {
                put(doc, &brought.clip);
            });
        }
        Ok(format!("{along}{}", notes_of(&brought)))
    }

    /// The section a member copy names is one of this structure's libraries,
    /// or comes along.
    fn section_there(&self, b: &Brought) -> Result<(), String> {
        let id = b
            .clip
            .table("fields")
            .and_then(|t| t.get("section"))
            .and_then(|v| v.as_str());
        match id {
            Some(id) if b.sections.section(id).is_none() => Err(format!(
                "The copy's section {id} is in none of this structure's section libraries, nor \
                 in one where it was copied: add it here first (Libraries)"
            )),
            _ => Ok(()),
        }
    }

    /// Copy, cut and paste asked with the keyboard, when no field and no
    /// text selected on the screen takes them.
    pub(crate) fn clip_keys(&mut self, ctx: &egui::Context) {
        let text_selected = ctx
            .plugin_opt::<egui::text_selection::LabelSelectionState>()
            .is_some_and(|p| p.lock().has_selection());
        let (mut copy, mut cut, mut paste) = (false, false, None);
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Copy if !text_selected => {
                    copy = true;
                    false
                }
                egui::Event::Cut if !text_selected => {
                    cut = true;
                    false
                }
                egui::Event::Paste(s) => {
                    paste = Some(s.clone());
                    false
                }
                _ => true,
            });
        });
        if copy || cut {
            self.copy_selected(ctx, cut);
        }
        if let Some(text) = paste {
            self.paste_text(&text);
        }
    }

    /// Edit › Copy, Cut, Paste (and the right-click menu's).
    pub(crate) fn clip_menu(&mut self, ui: &mut egui::Ui) {
        let what = self.copy_takes();
        let (words, cut) = match &what {
            Ok(w) => (w.words(), w.can_be_cut()),
            Err(_) => (String::new(), false),
        };
        let why = what.as_ref().err().cloned().unwrap_or_default();
        let entry = crate::menus::entry;
        if entry(
            ui,
            None,
            format!("Copy {words}").trim_end(),
            Some(crate::menus::shortcut("Ctrl+C")),
            what.is_ok(),
            "To the clipboard, as text: paste it here, or in another window with another \
             structure",
            &why,
        ) {
            self.copy_selected(ui.ctx(), false);
        }
        if entry(
            ui,
            None,
            &if cut {
                format!("Cut {words}")
            } else {
                "Cut".to_owned()
            },
            Some(crate::menus::shortcut("Ctrl+X")),
            cut,
            "Copies it, and takes it out of this structure (one undo step); the members stay",
            if what.is_ok() {
                "Only a joint's detail, a member end or several members can be cut: copy it, or \
                 delete it"
            } else {
                &why
            },
        ) {
            self.copy_selected(ui.ctx(), true);
        }
        if entry(
            ui,
            None,
            "Paste",
            Some(crate::menus::shortcut("Ctrl+V")),
            self.file.is_some(),
            "What was copied, onto what is selected: a joint's detail opens the list of the \
             joints it fits; an end, a member or a plate is given to those selected",
            "No structure open",
        ) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        }
        let keep = matches!(what, Ok(Taken::Joint(_) | Taken::Part(..)));
        if entry(
            ui,
            None,
            "Keep as a detail…",
            None,
            keep,
            "A joint's detail or several members kept as a file beside the structure, with a \
             name: used again here or in another structure with Use a kept detail…",
            if what.is_ok() {
                "Select one joint (its detail) or several members (a part)"
            } else {
                &why
            },
        ) {
            self.open_keep_window();
        }
        if entry(
            ui,
            None,
            "Use a kept detail…",
            None,
            self.file.is_some(),
            "A detail kept beside the structure, or one of the invented examples shipped: put \
             down as if pasted",
            "No structure open",
        ) {
            self.open_use_window();
        }
    }

    /// The Paint a member tool: a click on member `m`. The first is the one
    /// painted from; each of the others gets its section and data.
    pub(crate) fn paint_click(&mut self, m: &str) {
        self.selected = vec![Handle::Member(m.to_owned())];
        if self.painter.is_none() {
            match self.clip_of(&Taken::Member(m.to_owned())) {
                Ok(from) => {
                    self.painter = Some(Painter {
                        from,
                        ids: Vec::new(),
                        revision: None,
                    });
                    self.say(
                        format!(
                            "painting with {m}'s section and data: click the members to give it \
                             to; Escape stops"
                        ),
                        false,
                    );
                }
                Err(e) => self.say(e, true),
            }
            return;
        }
        let (Some(p), Some(f)) = (&mut self.painter, &mut self.file) else {
            return;
        };
        if m == p.from.of || p.ids.iter().any(|x| x == m) {
            return;
        }
        // One use is one undo step: the ones before are painted again with
        // this one, unless something else changed the file since.
        if p.revision == Some(f.revision()) {
            f.undo();
        } else {
            p.ids.clear();
        }
        p.ids.push(m.to_owned());
        let before = f.text();
        let (from, ids) = (p.from.clone(), p.ids.clone());
        f.edit(
            &format!("Paint {} member(s) as {}", ids.len(), from.of),
            |doc, _| clip::paste_member(doc, &from, &ids),
        );
        p.revision = Some(f.revision());
        let at = self.joints_of(&ids);
        self.look_for_misfits(before, at);
        let (n, of) = (ids.len(), from.of);
        self.say(
            format!(
                "{n} member(s) given {of}'s section and data (one undo step). {NOT_CALCULATED}"
            ),
            false,
        );
    }
}

/// What became of the load cases pasted.
fn cases_words(p: &clip::CasesPasted) -> String {
    let mut s = format!(
        "{} load case(s) pasted (one undo step)",
        p.added.len() + p.renamed.len()
    );
    for (a, b) in &p.renamed {
        s.push_str(&format!(
            "; another \"{a}\" is here and stays, the pasted one is \"{b}\""
        ));
    }
    if !p.there.is_empty() {
        s.push_str(&format!("; the same here already: {}", p.there.join(", ")));
    }
    s.push_str(
        ". A point or line result a case names that is not here is marked missing in the load \
         table",
    );
    s
}

/// What a copy made ready for this structure has to say, after a message.
fn notes_of(b: &Brought) -> String {
    b.notes.iter().map(|n| format!(" {n}.")).collect()
}

impl Painter {
    /// What it paints with, in the strip.
    pub(crate) fn words(&self) -> String {
        format!("with {}'s section and data", self.from.of)
    }
}
