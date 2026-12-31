// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tools used: the cross-section, members picked, snaps, the held tool
//! used at a point, the Link tool.

use super::*;

/// The height of the ground at an E and N (their bits, and which ground),
/// made off the window's thread.
pub(super) type HeightMade =
    crate::off_thread::Piece<([u64; 2], usize), Result<Option<f64>, String>>;

impl Ready {
    /// Opens the Cross-section window (C, View › Cross-section…): at the
    /// structure selected, mid-span of the span selected, else the start
    /// of the alignment the profile shows.
    pub fn open_cut_dialog(&mut self) {
        let alignment = self.profile_alignment();
        let width = self.drawings.line_width();
        self.xsections
            .open_dialog(&self.model, &self.selection, alignment, width);
        self.popup_open = false;
    }

    /// The first alignment of what the profile shows (by default the
    /// first route worked on, else the one with most structures).
    pub(crate) fn profile_alignment(&mut self) -> Option<String> {
        let views = self.model.alignment_views();
        let show = self
            .profile
            .show
            .clone()
            .unwrap_or_else(|| crate::profile::default_show(&self.model, &views));
        views
            .iter()
            .find(|v| match &show {
                crate::profile::Show::Route(r) => &v.route == r,
                crate::profile::Show::Alignment(a) => &v.id == a,
                crate::profile::Show::All => true,
            })
            .map(|v| v.id.clone())
    }

    /// Opens cut `spec` in a tab of its own.
    pub fn open_cut(&mut self, spec: crate::xsection::CutSpec) {
        let id = self.xsections.open(spec);
        self.open_page = Some((Tab::CrossSection(id), None));
    }

    /// Opens a cut at structure `id` at once (its menu: Cross-section
    /// here), the depth by default, the line width across.
    pub fn cross_section_at(&mut self, id: &str) {
        let views = self.model.alignment_views();
        let preferred = self.profile_alignment().unwrap_or_default();
        let d = crate::xsection::Dialog::new(
            &self.model,
            &views,
            &Selection::Structure(id.to_owned()),
            Some(preferred),
            self.drawings.line_width(),
        );
        if let Some(spec) = d.spec(&views) {
            self.open_cut(spec);
        }
    }

    /// Selects member `member` of structure `structure` in the structure
    /// screen (the Structure types page's pylon workspace) when it is open
    /// on the structure's type; whether it was.
    pub fn select_member(&mut self, structure: &str, member: &str) -> bool {
        let Some(type_id) = self
            .model
            .line
            .structure(structure)
            .and_then(|s| s.structure_type.clone())
        else {
            return false;
        };
        let Some(page) = self
            .libraries
            .get_mut(&crate::library::LibraryKind::StructureTypes)
        else {
            return false;
        };
        let w = &mut page.workspace;
        if !w.on || w.shown().is_none_or(|t| t.id != type_id) {
            return false;
        }
        w.selected = vec![crate::type_workspace::Handle::Member(member.to_owned())];
        w.redraw();
        true
    }

    /// What can be clicked now: the Snap menu's choice, and strings
    /// while a tool that works on them is held.
    pub fn effective_snaps(&self) -> crate::selection::Snaps {
        let mut s = self.snaps.clone();
        if self.hotbar.tool().picks_strings() {
            s.0.insert(crate::selection::Snap::Attachment);
        }
        if self.hotbar.tool().picks_points() {
            s.0.insert(crate::selection::Snap::Point);
        }
        // The rigid links shown are clicked like their attachment points.
        if self.visible.contains(&Layer::RigidLinks) {
            s.0.insert(crate::selection::Snap::RigidLink);
        }
        if self.hotbar.tool().picks_spans() {
            s.0.insert(crate::selection::Snap::Span);
        }
        if self.hotbar.tool().picks_jumpers() {
            s.0.insert(crate::selection::Snap::Jumper);
        }
        if self.hotbar.tool().picks_alignment() {
            s.0.insert(crate::selection::Snap::AlignmentPoint);
        }
        // New alignment points snap onto the LiDAR points shown, and onto
        // structures. (Onto the survey points only where Edit › Snap has
        // them drawn, 2026-12-31: before, a click on the ground took one
        // that nobody saw.)
        if matches!(
            self.hotbar.tool(),
            crate::tools::Tool::NewAlignment
                | crate::tools::Tool::AddAlignment
                | crate::tools::Tool::EditAlignment
        ) {
            s.0.insert(crate::selection::Snap::Structure);
            if self.visible.contains(&Layer::Points) {
                s.0.insert(crate::selection::Snap::LidarPoint);
            }
        }
        s
    }

    /// Uses `tool` on `target` as a click with it held would (a
    /// right-click's menu): the tool held before is held again after,
    /// unless `keep` (a tool of several clicks: it stays held for them).
    pub fn use_tool_as(&mut self, tool: crate::tools::Tool, target: Selection, keep: bool) {
        let before = self.hotbar.clone();
        self.hotbar.hold(tool);
        self.use_tool(crate::selection::Use {
            target,
            at: None,
            on: None,
        });
        if !keep {
            self.hotbar = before;
        }
    }

    /// Uses the held tool on what was clicked with the tool button in a
    /// view (a left-click; Select held: a right-click, before its menu):
    /// Select selects, Go to opens its window, the editing tools act on
    /// the object (or, Add structure, on the ground point).
    pub fn use_tool(&mut self, u: crate::selection::Use) {
        // A window the click opens, or one it changes to another object,
        // opens next to the click (not where an earlier one was, maybe
        // off screen).
        let before = (
            self.editor.clone(),
            self.goto.clone(),
            self.coord_dialog.clone(),
            self.move_dialog.clone(),
            self.point_delete.clone(),
            self.spread_delete.clone(),
        );
        self.use_tool_at(u);
        log::info!(
            "{}: window {}{}",
            self.hotbar.tool().name(),
            self.editor
                .as_ref()
                .map_or("none".to_owned(), |f| format!("\"{}\"", f.title())),
            self.status
                .as_ref()
                .map_or(String::new(), |(s, _)| format!("; status: {s}"))
        );
        if (self.editor.is_some() && self.editor != before.0)
            || (self.goto.is_some() && self.goto != before.1)
            || (self.coord_dialog.is_some() && self.coord_dialog != before.2)
            || (self.move_dialog.is_some() && self.move_dialog != before.3)
            || (self.point_delete.is_some() && self.point_delete != before.4)
            || (self.spread_delete.is_some() && self.spread_delete != before.5)
        {
            self.popup_open = false;
        }
    }

    pub(super) fn use_tool_at(&mut self, u: crate::selection::Use) {
        use crate::tools::Tool;
        let tool = self.hotbar.tool();
        // The Edit tool on a kept measurement or note: its window.
        let annotation = self.clicked_annotation.take();
        if tool == Tool::Edit
            && let Some(id) = annotation
        {
            self.measuring.edit(&id);
            return;
        }
        // Follow and snap: the first click picks the object; then a click
        // keeps the measurement found.
        if tool == Tool::Follow {
            self.follow_click(tool, &u);
            return;
        }
        // Edit LiDAR points: a corner of the area being drawn (the ground
        // under the pointer, in the view as it is). No window yet (the
        // tool just taken, or its window closed by Escape or Cancel): this
        // corner the first of a new area, the window opening only when
        // Enter closes it ([`crate::lidar_window::frame`]).
        if tool == Tool::LidarEdit {
            let at = u.at.or_else(|| u.target.focus(&self.model, self.case));
            let w = self
                .lidar_window
                .get_or_insert_with(crate::lidar_window::LidarWindow::new);
            let res = match at {
                None => Err("Edit LiDAR points: no ground under the pointer".to_owned()),
                Some(at) => w.corner(at),
            };
            if let Err(e) = res {
                self.status = Some((e, true));
            }
            return;
        }
        // The Note tool: a note's window on what was clicked.
        if tool == Tool::Note {
            self.note_click(tool, &u);
            return;
        }
        // A measuring tool: a pick (no editing rights needed).
        if let Some(kind) = tool.measure() {
            self.measure_click(tool, kind, &u);
            return;
        }
        let target = u.target;
        match tool {
            Tool::Select => {
                self.select(target);
                return;
            }
            Tool::GoTo => {
                self.goto = Some(match &target {
                    Selection::Structure(id) => id.clone(),
                    _ => self
                        .model
                        .line
                        .structures
                        .first()
                        .map(|s| s.id.clone())
                        .unwrap_or_default(),
                });
                return;
            }
            _ => {}
        }
        // A LiDAR point: its window (read-only for a viewer).
        if tool == Tool::Edit
            && let Selection::LidarPoint(p) = &target
        {
            match crate::lidar_edit::PointsForm::of(&self.model, &[*p]) {
                Ok(f) => self.editor = Some(crate::editors::Form::Points(f)),
                Err(e) => self.status = Some((e, true)),
            }
            self.select(target);
            return;
        }
        if let Err(why) = self.model.can_edit() {
            self.status = Some((format!("{}: read-only — {why}", tool.name()), true));
            return;
        }
        // A spread is deleted as itself; the other tools act on its span
        // (adding on it where the wire was clicked, editing its section).
        let target = match target {
            Selection::Spread { section, index } if tool != Tool::Delete => {
                match spread_span(&self.model.line, &section, index) {
                    Some(span) => Selection::Span { section, span },
                    None => Selection::Spread { section, index },
                }
            }
            t => t,
        };
        match (tool, &target) {
            (Tool::Move, Selection::Structure(id)) => {
                let id = id.clone();
                self.select(target);
                self.use_tool_on(&id);
            }
            (Tool::Station, _) => {
                let target = target.clone();
                self.station_click(&target, u.at);
            }
            (Tool::Replace, Selection::Structure(id)) => {
                let id = id.clone();
                self.select(target);
                self.start_replace(&id);
            }
            // A point on several alignments: which to take it off (a window).
            (Tool::Delete, Selection::AlignmentPoint { id })
                if self.model.line.point_alignments(id).len() > 1 =>
            {
                let on = self.model.line.point_alignments(id);
                self.point_delete = Some((id.clone(), on.into_iter().map(|a| (a, true)).collect()));
                self.select(target);
            }
            (Tool::Delete, _) => {
                if deletable(&self.model.line, &target) {
                    self.select(target.clone());
                    self.delete_object(&target);
                } else {
                    self.hint(tool);
                }
            }
            _ => self.use_edit_tool(tool, target, u.at, u.on),
        }
    }

    /// The Follow tool: the first click picks the object, the next keeps
    /// the measurement found.
    fn follow_click(&mut self, tool: crate::tools::Tool, u: &crate::selection::Use) {
        let f = &mut self.measuring.follow;
        // On nothing that can be followed: the object selected (a
        // left click first, then the tool's), if it can be.
        let subject = crate::follow::Subject::of_part(&self.model, &u.target).or_else(|| {
            f.subject
                .is_none()
                .then(|| crate::follow::Subject::of_part(&self.model, &self.selection))
                .flatten()
        });
        match (&f.live, subject) {
            (Some(m), _) if f.subject.is_some() => {
                let user = self.model.user_name();
                let time = self
                    .model
                    .session()
                    .and_then(|s| s.now().ok())
                    .unwrap_or_default();
                self.measuring.done.push(m.clone().clicked(&self.model));
                let k = self.measuring.done.len() - 1;
                self.measuring.keep(k, &user, time);
                self.measuring.open = true;
            }
            (_, Some(subject)) => {
                f.subject = Some(subject.clone());
                f.live = None;
                self.select(subject.selection());
            }
            _ => self.hint(tool),
        }
    }

    /// The Note tool: a note's window on what was clicked.
    fn note_click(&mut self, tool: crate::tools::Tool, u: &crate::selection::Use) {
        let anchor = crate::measure::anchor_of(&self.model, self.case, u);
        let pick = anchor
            .as_ref()
            .and_then(|a| crate::measure::pick_of(&self.model, self.case, a));
        match (anchor, pick) {
            (Some(anchor), Some(pick)) => {
                self.measuring.note = Some(crate::measure::NoteDraft {
                    anchor,
                    what: pick.what,
                    text: String::new(),
                });
                self.measuring.note_opened = true;
            }
            _ => self.not_measured(tool, u),
        }
    }

    /// A measuring tool: a pick of what was clicked.
    fn measure_click(
        &mut self,
        tool: crate::tools::Tool,
        kind: crate::measure::Kind,
        u: &crate::selection::Use,
    ) {
        let case_name = self
            .model
            .cases
            .get(self.case)
            .map_or(String::new(), |c| c.case.name.clone());
        // The tools measure to the checks' ground (decided 2026-12-07):
        // read when it is not.
        self.model.ensure_check_ground();
        match crate::measure::resolve(&self.model, self.case, u) {
            Some(pick) => {
                self.status = self
                    .measuring
                    .click(&self.model, kind, &case_name, pick)
                    .err()
                    .map(|e| (e, true));
            }
            None => self.not_measured(tool, u),
        }
    }

    /// A click a measuring tool takes nothing from: the wire is not
    /// calculated (its routes not worked on), else how the tool is used.
    fn not_measured(&mut self, tool: crate::tools::Tool, u: &crate::selection::Use) {
        match crate::measure::not_calculated(&self.model, self.case, &u.target) {
            Some(why) => self.status = Some((why, true)),
            None => self.hint(tool),
        }
    }

    /// The Edit and Add jumper tools on `target` (the ground under the
    /// click `at`, the point of a wire clicked `on`); the other tools:
    /// [`Ready::use_add_tool`].
    fn use_edit_tool(
        &mut self,
        tool: crate::tools::Tool,
        target: Selection,
        at: Option<[f64; 3]>,
        on: Option<[f64; 3]>,
    ) {
        use crate::editors::{Form, StringForm};
        use crate::tools::Tool;
        let model = &self.model;
        // Add jumper on a post itself, its wire point with a set: as on its
        // top, where a jumper ends.
        let target = match &target {
            Selection::String { structure, label } if tool == Tool::AddJumper => {
                post_end(&model.line, structure, label).unwrap_or(target)
            }
            _ => target,
        };
        match (tool, &target) {
            // Its pylon: the type in the pylon workspace, a structure
            // without a type in the structure editor (as Strings and points… in
            // Properties).
            (Tool::Edit, Selection::Structure(id)) => {
                let (id, typed) = (
                    id.clone(),
                    model
                        .line
                        .structure(id)
                        .and_then(|s| s.structure_type.clone()),
                );
                self.select(target);
                match typed {
                    Some(t) => self.edit_placed_type(&t, &id),
                    None => self.edit_structure(&id),
                }
                // The page or the structure screen needs the cursor.
                self.release_mouse = true;
            }
            (Tool::Edit, Selection::Attachment { structure, set }) => {
                self.editor = StringForm::of(model, structure, *set).map(Form::String);
                self.select(target);
            }
            (Tool::Edit, Selection::String { structure, label }) => {
                self.editor = StringForm::of_string(model, structure, label).map(Form::String);
                self.select(target);
            }
            (Tool::Edit, Selection::AlignmentPoint { id }) => {
                self.editor = crate::editors::AlignmentForm::of(model, id).map(Form::Alignment);
                self.select(target);
            }
            // A point: its own window (place, label, object).
            (Tool::Edit, Selection::JumperPoint { jumper, label }) => {
                self.editor =
                    crate::span_tool::SpanForm::edit_point(model, self.case, jumper, true, label)
                        .map(Form::Span);
                self.select(target);
            }
            (Tool::Edit, Selection::SpanPoint { section, label }) => {
                self.editor =
                    crate::span_tool::SpanForm::edit_point(model, self.case, section, false, label)
                        .map(Form::Span);
                self.select(target);
            }
            (Tool::Edit, Selection::Jumper(id)) => {
                // Its window, as a section's (it frees the mouse).
                self.editor =
                    crate::editors::JumperForm::of(model, id).map(|f| Form::Jumper(Box::new(f)));
                self.select(target);
            }
            (Tool::AddJumper, Selection::Structure(_)) => self.add_missing_jumpers(&target),
            // A suspension string or a post of the structure (to a wire
            // point without a set: not one holding a wire), after the first end: the
            // jumper passes through a clamp on it, in click order.
            (Tool::AddJumper, Selection::String { .. }) if self.jumper_from.is_some() => {
                self.jumper_through_string(&target)
            }
            // A tap: a clamp on a span point or on a jumper point.
            (Tool::AddJumper, Selection::SpanPoint { .. } | Selection::JumperPoint { .. }) => {
                self.jumper_tap_click(&target)
            }
            (Tool::AddJumper, Selection::Attachment { structure, set })
                if self.jumper_tap.is_some() =>
            {
                let p = ohl_line::SectionPoint::new(structure.clone(), *set);
                let tap = self.jumper_tap.take().expect("checked");
                match crate::editors::new_tap_jumper(
                    model,
                    ohl_line::JumperEnd::tap(tap.clone()),
                    ohl_line::JumperEnd::Wire(p),
                ) {
                    Ok(j) => {
                        let what = format!("added jumper {} from the tap {}", j.id, tap.text());
                        self.add_jumper(j, what, true);
                    }
                    Err(e) => self.status = Some((e, true)),
                }
            }
            (Tool::AddJumper, Selection::Attachment { .. }) => self.jumper_end_click(&target),
            _ => self.use_add_tool(tool, target, at, on),
        }
    }

    /// Add jumper on a structure: the jumpers missing there, added.
    fn add_missing_jumpers(&mut self, target: &Selection) {
        let model = &self.model;
        let Selection::Structure(id) = target else {
            return;
        };
        let (jumpers, unpaired) = crate::editors::missing_jumpers(model, id);
        let id = id.clone();
        if jumpers.is_empty() {
            self.status = Some((
                format!(
                    "Add jumper: none missing at {id}{}",
                    if unpaired.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", unpaired.join("; "))
                    }
                ),
                !unpaired.is_empty(),
            ));
            return;
        }
        let n = jumpers.len();
        let commands = jumpers
            .iter()
            .map(|j| ohl_session::Command::Put {
                kind: ohl_session::Kind::Jumper,
                id: j.id.clone(),
                value: serde_json::to_value(j).expect("a jumper"),
                ord: None,
            })
            .collect();
        if self.perform(crate::edit::Action::Command {
            what: format!("added {n} jumpers at {id}"),
            command: ohl_session::Command::Batch { commands },
        }) && !unpaired.is_empty()
        {
            self.status = Some((
                format!(
                    "added {n} jumpers at {id}; not joined: {}",
                    unpaired.join("; ")
                ),
                false,
            ));
        }
    }

    /// Add jumper on a suspension string or a post, after the first end: the
    /// jumper passes through a clamp on it.
    fn jumper_through_string(&mut self, target: &Selection) {
        let model = &self.model;
        let Selection::String { structure, label } = target else {
            return;
        };
        let st = model.line.structure(structure);
        let wire = st.and_then(|s| s.string(label)).map(|x| x.wire.clone());
        let helping = st.zip(wire.as_ref()).is_some_and(|(s, w)| {
            s.wire(w).is_some_and(|w| w.set.is_none())
                && !s
                    .component(w)
                    .wires
                    .iter()
                    .any(|&i| s.wires[i].set.is_some())
        });
        match wire {
            Some(w) if helping => {
                if self
                    .jumper_via
                    .iter()
                    .any(|v| v.0 == *structure && v.1 == w)
                {
                    self.status = Some((
                        format!("Add jumper: {structure} {w} holds the jumper already"),
                        true,
                    ));
                    return;
                }
                self.jumper_via.push((structure.clone(), w));
                let via: Vec<String> = self
                    .jumper_via
                    .iter()
                    .map(|v| format!("{} {}", v.0, v.1))
                    .collect();
                let from = self.jumper_from.clone().expect("checked");
                self.status = Some((
                    format!(
                        "Add jumper from {} set {} through {}: click more suspension strings or posts, then the other end",
                        from.structure,
                        from.set,
                        via.join(", ")
                    ),
                    false,
                ));
            }
            _ => {
                self.status = Some((
                    format!(
                        "Add jumper: {structure} {label} holds a wire (its wire point has a set): click a suspension string or a post to a wire point without a set, or the other end"
                    ),
                    true,
                ));
            }
        }
    }

    /// Add jumper on a span point or a jumper point: a tap on its clamp
    /// (the jumper's first end, or its other end).
    fn jumper_tap_click(&mut self, target: &Selection) {
        let model = &self.model;
        let (tap, object) = match &target {
            Selection::SpanPoint { section, label } => (
                ohl_line::Tap::Span(ohl_line::SpanPointRef {
                    section: section.clone(),
                    point: label.clone(),
                }),
                model
                    .line
                    .sections
                    .iter()
                    .find(|s| &s.id == section)
                    .and_then(|s| s.span_points.iter().find(|p| &p.label == label))
                    .and_then(|p| p.object.clone()),
            ),
            Selection::JumperPoint { jumper, label } => (
                ohl_line::Tap::Jumper {
                    jumper: jumper.clone(),
                    point: label.clone(),
                },
                model
                    .line
                    .jumpers
                    .iter()
                    .find(|j| &j.id == jumper)
                    .and_then(|j| j.points.iter().find(|p| &p.label == label))
                    .and_then(|p| p.object.clone()),
            ),
            _ => unreachable!("matched"),
        };
        if let Some(o) = object
            .as_ref()
            .filter(|o| o.kind == ohl_line::ObjectKind::Clamp)
            && !o.takes_tap()
        {
            self.status = Some((
                format!(
                    "Add jumper: {} holds a spacer clamp, which holds an interphase spacer's end — a jumper starts from a tap clamp (Edit the point: object, a tap clamp)",
                    tap.text()
                ),
                true,
            ));
            return;
        }
        if !object.is_some_and(|o| o.kind == ohl_line::ObjectKind::Clamp) {
            self.status = Some((
                format!(
                    "Add jumper: {} holds no clamp — put a clamp object there (Add on span, object, a tap clamp template), then start the jumper from it",
                    tap.text()
                ),
                true,
            ));
            return;
        }
        let first = match (self.jumper_from.take(), self.jumper_tap.take()) {
            (_, Some(t)) if t == tap => {
                self.status = Some(("Add jumper: cancelled".into(), false));
                return;
            }
            (_, Some(t)) => Some(ohl_line::JumperEnd::tap(t)),
            (Some(p), None) => Some(ohl_line::JumperEnd::Wire(p)),
            (None, None) => None,
        };
        match first {
            None => {
                self.status = Some((
                    format!(
                        "Add jumper from the tap {}: click its other end (a string, or another tap's clamp; the same one again or Escape: cancel)",
                        tap.text()
                    ),
                    false,
                ));
                self.jumper_tap = Some(tap);
            }
            Some(from) => {
                match crate::editors::new_tap_jumper(
                    model,
                    from,
                    ohl_line::JumperEnd::tap(tap.clone()),
                ) {
                    Ok(j) => {
                        let what = format!("added jumper {} on the tap {}", j.id, tap.text());
                        self.add_jumper(j, what, true);
                    }
                    Err(e) => self.status = Some((e, true)),
                }
            }
        }
    }

    /// Add jumper on a string holding a section's wire: the jumper's
    /// first end, or its other end (the jumper made).
    fn jumper_end_click(&mut self, target: &Selection) {
        let model = &self.model;
        let Selection::Attachment { structure, set } = target else {
            return;
        };
        let p = ohl_line::SectionPoint::new(structure.clone(), *set);
        // A jumper ends where a section's wire is clamped, or at a post
        // insulator (2026-12-26). A wire point on a string whose set no
        // section uses is refused (a string the jumper should pass through,
        // its set given by mistake — else one jumper would be laid as
        // several).
        let wire = model.line.wire_point(&p).map(|w| w.label.clone());
        let post = wire.as_ref().is_some_and(|w| {
            let st = model.line.structure(structure);
            st.is_some_and(|s| s.any_post_at(w).is_some())
        });
        if !post && !model.line.sections.iter().any(|s| s.points.contains(&p)) {
            let wire = wire.map_or(String::new(), |w| format!(" (wire point {w})"));
            self.status = Some((
                format!(
                    "Add jumper: set {set} on {structure}{wire} holds no section and is no post insulator, so no jumper ends there. To pass the jumper through this string, untick its wire point's set in the string window (Edit on the string); then click it between the jumper's ends"
                ),
                true,
            ));
            return;
        }
        // At a post both are possible: said how the other goes.
        let through = if post {
            ". It ends at this post; to pass it through the post instead, untick its wire point's set (Edit on the post) and click it between the jumper's ends"
        } else {
            ""
        };
        match self.jumper_from.take() {
            None => {
                self.status = Some((
                    format!(
                        "Add jumper from {structure} set {set}: click the suspension strings and posts it passes through in order (if any), then the other end (the same one again or Escape: cancel){through}"
                    ),
                    false,
                ));
                self.jumper_from = Some(p);
                self.jumper_via.clear();
            }
            Some(from) if from == p => {
                self.jumper_via.clear();
                self.status = Some(("Add jumper: cancelled".into(), false));
            }
            Some(from) if !self.jumper_via.is_empty() => {
                let via = std::mem::take(&mut self.jumper_via);
                match crate::editors::new_jumper_through(model, &from, &p, &via) {
                    Ok(j) => {
                        let what = format!(
                            "added jumper {} through {} strings or posts",
                            j.id,
                            via.len()
                        );
                        // Its window: the lengths between its clamps.
                        self.add_jumper(j, what, true);
                    }
                    Err(e) => self.status = Some((e, true)),
                }
            }
            // Its window first (decided 2026-10-25): how it is
            // given always asked, the length offered the least
            // between its ends; added on Apply.
            Some(from) => match crate::editors::new_jumper(model, &from, &p, &[]) {
                Ok(j) => {
                    self.status = Some((
                        format!(
                            "Add jumper {}: choose how it is given (length, sag or rigid) in its window, then Apply{through}",
                            j.id
                        ),
                        false,
                    ));
                    self.editor = Some(crate::editors::Form::Jumper(Box::new(
                        crate::editors::JumperForm::new(model, j),
                    )));
                }
                Err(e) => self.status = Some((e, true)),
            },
        }
    }

    /// The alignment, On span, Add string, Add structure, Link and String
    /// wire tools on `target`, and what no tool acts on.
    fn use_add_tool(
        &mut self,
        tool: crate::tools::Tool,
        target: Selection,
        at: Option<[f64; 3]>,
        on: Option<[f64; 3]>,
    ) {
        use crate::editors::{Form, SectionForm, StringForm, StructureForm};
        use crate::tools::Tool;
        let model = &self.model;
        match (tool, &target) {
            (Tool::NewAlignment | Tool::AddAlignment | Tool::EditAlignment, _) => {
                self.alignment_click(tool, target, at)
            }
            (Tool::OnSpan, Selection::Jumper(id)) => {
                self.editor =
                    crate::span_tool::SpanForm::on_jumper(model, self.case, id, on).map(Form::Span);
                self.say_not_calculated(&target);
                self.select(target);
            }
            (Tool::OnSpan, Selection::Span { section, span }) => {
                self.editor = crate::span_tool::SpanForm::new(model, self.case, section, *span, on)
                    .map(Form::Span);
                self.say_not_calculated(&target);
                self.select(target);
            }
            // A spacer: from a span point to another.
            (Tool::AddString, Selection::SpanPoint { .. }) => self.spacer_click(target),
            (Tool::Edit, Selection::Span { section, .. }) => {
                self.editor = SectionForm::of(model, section).map(Form::Section);
                self.select(target);
            }
            (Tool::Edit, Selection::Spacer(id)) => {
                self.editor = crate::span_tool::SpacerForm::of(model, id).map(Form::Spacer);
                self.select(target);
            }
            // On a free alignment point: on it, tied to it (a point with a
            // structure already: where it is, the window gives the place).
            (Tool::AddStructure, Selection::AlignmentPoint { id }) => {
                let free = crate::editors::alignment_points(&model.line)
                    .into_iter()
                    .find(|p| p.4 == *id && p.3.is_none());
                let at = free
                    .as_ref()
                    .map(|p| p.2)
                    .or(at)
                    .or_else(|| model.line.alignment_point(id).map(|p| p.position))
                    .unwrap_or_else(|| structure_spot(model));
                let mut f = StructureForm::new_at(model, at);
                if let Some(p) = free {
                    f.place_on(model, (p.0, p.1));
                }
                self.editor = Some(Form::Structure(f));
                self.select(target);
            }
            // Where it was clicked; with no ground there, the first free
            // alignment point (the window gives its place).
            (Tool::AddStructure, _) => {
                let at = at.unwrap_or_else(|| structure_spot(model));
                self.editor = Some(Form::Structure(StructureForm::new_at(model, at)));
            }
            (
                Tool::AddString,
                Selection::Structure(id) | Selection::Attachment { structure: id, .. },
            ) => {
                self.editor = StringForm::new_on(model, id).map(Form::String);
                self.select(Selection::Structure(id.clone()));
            }
            (Tool::AddString, Selection::Point { structure, label }) => {
                self.editor = StringForm::hanging_from(model, structure, label).map(Form::String);
                self.select(target);
            }
            // On the ground: a post support — a new structure without a
            // type, a post insulator on its pedestal (2026-11-14).
            (Tool::AddPost, Selection::None) if at.is_some() => {
                let mut f = StructureForm::new_at(model, at.unwrap_or_default());
                f.structure_type = None;
                f.extension = None;
                f.post_support = Some(Default::default());
                self.editor = Some(Form::Structure(f));
            }
            // A post insulator standing on the point clicked, else on a
            // point of the structure (decided 2026-11-14).
            (Tool::AddPost, Selection::Point { structure, label }) => {
                self.editor = StringForm::post_on(model, structure, Some(label)).map(Form::String);
                self.select(target);
            }
            (
                Tool::AddPost,
                Selection::Structure(id) | Selection::Attachment { structure: id, .. },
            ) => {
                self.editor = StringForm::post_on(model, id, None).map(Form::String);
                self.select(Selection::Structure(id.clone()));
            }
            (Tool::Link | Tool::MovePoint, Selection::Point { .. }) => self.link_click(target),
            (Tool::Link | Tool::MovePoint, _) => {
                if self.link_from.take().is_some() {
                    self.status = Some((
                        format!(
                            "{}: cancelled (click a ringed joint to link the point)",
                            tool.name()
                        ),
                        false,
                    ));
                } else {
                    self.hint(tool);
                }
            }
            (Tool::StringWire, Selection::Attachment { .. }) => self.string_wire_click(&target),
            (_, Selection::None) => {
                self.status = Some((
                    format!("{}: nothing here — {}", tool.name(), tool.help()),
                    true,
                ));
            }
            _ => self.hint(tool),
        }
    }

    /// The alignment tools: the point clicked placed, or its coordinates
    /// asked for.
    fn alignment_click(
        &mut self,
        tool: crate::tools::Tool,
        target: Selection,
        at: Option<[f64; 3]>,
    ) {
        use crate::tools::Tool;
        let model = &self.model;
        use crate::alignment_tools::{CoordDialog, CoordFor};
        let stored = model.stored_line().unwrap_or(&model.line);
        // What was clicked gives the point: an alignment
        // point (used as it is: a junction), a structure (tied
        // under it), a survey or LiDAR point shown (its
        // coordinates); else the coordinates are asked for. A new
        // point has no id yet. What was taken is said.
        let what = match &target {
            Selection::Structure(id) => format!("a point under structure {id}"),
            t => t.describe(),
        };
        let point = match &target {
            Selection::AlignmentPoint { id } => stored.alignment_point(id).cloned(),
            Selection::Structure(id) => {
                model.line.structure(id).map(|s| ohl_line::AlignmentPoint {
                    structure: Some(s.id.clone()),
                    ..ohl_line::AlignmentPoint::free("", s.position)
                })
            }
            Selection::SurveyPoint(_) | Selection::LidarPoint(_) => {
                crate::selection::position(model, &target)
                    .map(|p| ohl_line::AlignmentPoint::free("", p))
            }
            _ => None,
        };
        match tool {
            // Always its window: the coordinates (from what was
            // clicked) and whether it joins the nearest alignment.
            Tool::AddAlignment => match point {
                Some(p) if !p.id.is_empty() => {
                    self.status = Some((
                        format!("there is an alignment point here already: {}", p.id),
                        true,
                    ));
                }
                Some(p) => {
                    let mut d = CoordDialog::on(CoordFor::AddAlignment, p.position, what);
                    d.structure = p.structure;
                    self.coord_dialog = Some(d);
                }
                None => self.coord_dialog = Some(CoordDialog::new(CoordFor::AddAlignment, at)),
            },
            _ => {
                let purpose = if tool == Tool::NewAlignment {
                    CoordFor::NewAlignment
                } else {
                    CoordFor::Reroute
                };
                match point {
                    Some(p) => self.place_alignment_point(purpose, p, &what),
                    None => self.coord_dialog = Some(CoordDialog::new(purpose, at)),
                }
            }
        }
    }

    /// Whether the tool held takes a point by its coordinates now: an
    /// alignment tool (Edit alignment: once it has its first point, one of
    /// an alignment).
    pub(crate) fn types_points(&self) -> bool {
        use crate::tools::Tool;
        match self.hotbar.tool() {
            Tool::NewAlignment | Tool::AddAlignment => self.model.can_edit().is_ok(),
            Tool::EditAlignment => self.reroute && self.model.can_edit().is_ok(),
            _ => false,
        }
    }

    /// Type coordinates…: the window of the next point, nothing in it yet.
    pub(crate) fn type_coordinates(&mut self) {
        use crate::alignment_tools::{CoordDialog, CoordFor};
        self.coord_dialog = Some(CoordDialog::new(
            match self.hotbar.tool() {
                crate::tools::Tool::AddAlignment => CoordFor::AddAlignment,
                crate::tools::Tool::EditAlignment => CoordFor::Reroute,
                _ => CoordFor::NewAlignment,
            },
            None,
        ));
        self.popup_open = false;
    }

    /// The height the coordinates window offers: that of the ground at the
    /// E and N in it, looked for when they change, on a thread of its own
    /// where the ground there is not made yet.
    pub(crate) fn coordinates_height(&mut self, ctx: &egui::Context) {
        use crate::alignment_tools::Offer;
        let wanted = self.coord_dialog.as_ref().and_then(|d| d.height_wanted());
        let Some([x, y]) = wanted else {
            self.coord_ground = None;
            return;
        };
        let offer = match self.model.ground.as_ref() {
            None => Offer::NoGround,
            Some(g) => match g.height_there(x, y) {
                (Some(z), true) => Offer::Ground(z),
                (None, true) => Offer::Outside,
                (_, false) => {
                    let key = ([x, y].map(f64::to_bits), std::sync::Arc::as_ptr(g) as usize);
                    let polled = (self.coord_ground.as_ref())
                        .filter(|p| p.key == key)
                        .map(crate::off_thread::Piece::poll);
                    match polled {
                        None => {
                            let g = g.clone();
                            self.coord_ground =
                                Some(crate::off_thread::Piece::start(ctx, key, move |_| {
                                    let z = crate::job::on_ground(|| Ok(g.height(x, y)));
                                    crate::off_thread::dropped(g);
                                    Some(z)
                                }));
                            Offer::Making
                        }
                        Some(None) => Offer::Making,
                        Some(Some(Some(Ok(Some(z))))) => Offer::Ground(z),
                        Some(Some(Some(Ok(None)))) => Offer::Outside,
                        Some(Some(Some(Err(why)))) => Offer::Failed(why),
                        Some(Some(None)) => Offer::Failed("its thread ended".into()),
                    }
                }
            },
        };
        if let Some(d) = &mut self.coord_dialog {
            d.offer(offer);
        }
    }

    /// Add string on a span point: a spacer from it, or to it.
    fn spacer_click(&mut self, target: Selection) {
        use crate::editors::Form;
        let model = &self.model;
        let Selection::SpanPoint { section, label } = &target else {
            return;
        };
        let p = ohl_line::SpanPointRef {
            section: section.clone(),
            point: label.clone(),
        };
        match self.spacer_from.take() {
            None => {
                self.status = Some((
                    format!(
                        "Add spacer from {section} span point {label}: click the span point at its other end (the same one again or Escape: cancel)"
                    ),
                    false,
                ));
                self.spacer_from = Some(p);
            }
            Some(from) if from == p => {
                self.status = Some(("Add spacer: cancelled".into(), false));
            }
            Some(from) => {
                self.editor = Some(Form::Spacer(crate::span_tool::SpacerForm::new(
                    model, from, p,
                )));
            }
        }
        self.select(target);
    }

    /// The Link tool on a structure's point: the joints it may be linked
    /// to, ringed.
    pub(crate) fn link_click(&mut self, target: Selection) {
        let Selection::Point { structure, label } = &target else {
            return;
        };
        let tool = self.hotbar.tool();
        let name = if tool == crate::tools::Tool::MovePoint {
            "Move attachment point"
        } else {
            "Link"
        };
        // Move attachment point: several points at the place clicked, one
        // chosen first (decided 2026-11-15).
        if tool == crate::tools::Tool::MovePoint {
            let here = crate::link_tool::sharing(&self.model, structure, label);
            if here.len() > 1 {
                self.status = Some((
                    format!(
                        "{name}: {} points of {structure} are here ({}) — choose one",
                        here.len(),
                        here.join(", ")
                    ),
                    false,
                ));
                self.point_chooser = Some(crate::link_tool::PointChooser {
                    structure: structure.clone(),
                    labels: here,
                });
                self.select(target);
                return;
            }
        }
        match crate::link_tool::overlay(&self.model, structure, label) {
            Ok(o) => {
                self.status = Some((
                    format!(
                        "{name} {label} of {structure}: click a ringed joint of its \
                                 type ({} joint(s) it may be linked to; Escape: cancel)",
                        o.joints.len()
                    ),
                    false,
                ));
                self.link_from = Some((structure.clone(), label.clone()));
            }
            Err(e) => {
                self.link_from = None;
                self.status = Some((format!("{name}: {e}"), true));
            }
        }
        self.select(target);
    }

    /// String wire on a string: the next point of the section.
    fn string_wire_click(&mut self, target: &Selection) {
        let Selection::Attachment { structure, set } = target else {
            return;
        };
        let p = ohl_line::SectionPoint::new(structure.clone(), *set);
        if self.chain.last() == Some(&p) {
            return;
        }
        if self.chain.contains(&p) {
            self.status = Some((
                format!("String wire: {structure} set {set} is in the section already"),
                true,
            ));
            return;
        }
        self.chain.push(p);
        self.update_draft();
        self.status = Some((
            format!(
                "String wire: {} points — click the next string, Enter: section, Backspace: undo a point, Escape: cancel",
                self.chain.len()
            ),
            false,
        ));
    }

    /// The Link tool's overlay of the 3D view: the point chosen and the
    /// joints it may be linked to (none: the tool not held, or no point
    /// chosen; a point whose structure went is dropped).
    pub fn link_overlay(&mut self) -> Option<crate::link_tool::LinkOverlay> {
        if !matches!(
            self.hotbar.tool(),
            crate::tools::Tool::Link | crate::tools::Tool::MovePoint
        ) {
            self.link_from = None;
            return None;
        }
        let (id, label) = self.link_from.clone()?;
        match crate::link_tool::overlay(&self.model, &id, &label) {
            Ok(mut o) => {
                if let Some(old) = &self.view3d.link
                    && old.structure == o.structure
                    && old.label == o.label
                {
                    o.hovered.clone_from(&old.hovered);
                }
                Some(o)
            }
            Err(_) => {
                self.link_from = None;
                None
            }
        }
    }

    /// The Link tool's second click: the point chosen linked to `joint`
    /// where it is (one command).
    pub fn link_to_joint(&mut self, joint: &str) {
        let Some((id, label)) = self.link_from.take() else {
            return;
        };
        let moving = self.hotbar.tool() == crate::tools::Tool::MovePoint;
        let name = if moving {
            "Move attachment point"
        } else {
            "Link"
        };
        match crate::link_tool::window_for(&self.model, &id, &label, joint, moving) {
            // Asked first: onto the joint or its position kept (the point
            // not on it), and for a move this structure or the type.
            Ok(Some(w)) => {
                self.status = Some((
                    format!(
                        "{name} {label} of {id} to joint {joint}: {}",
                        if w.ask_how {
                            "not on the joint — onto it, or its position kept?"
                        } else {
                            "this structure only, or the type?"
                        }
                    ),
                    false,
                ));
                self.link_window = Some(w);
            }
            // On the joint: linked onto it at once.
            Ok(None) => {
                self.apply_link(&id, &label, joint, ohl_structure_edit::links::LinkHow::Onto);
            }
            Err(e) => self.status = Some((format!("{name}: {e}"), true)),
        }
    }

    /// Attachment point `label` of structure `id` linked to joint `joint`
    /// as `how` says: this structure's own link, one command (one undo).
    pub fn apply_link(
        &mut self,
        id: &str,
        label: &str,
        joint: &str,
        how: ohl_structure_edit::links::LinkHow,
    ) -> bool {
        match crate::link_tool::move_command(&self.model, id, label, joint, how) {
            Ok((what, command)) => {
                let done = self.perform(crate::edit::Action::Command { what, command });
                self.selection = Selection::Point {
                    structure: id.to_owned(),
                    label: label.to_owned(),
                };
                done
            }
            Err(e) => {
                self.status = Some((format!("Link: {e}"), true));
                false
            }
        }
    }

    /// The point moved in its type's file (every structure of the type):
    /// the file written with the edit functions OHL-Structure uses, then
    /// kept in the project and read again as a save of the Structure
    /// types page; the line follows. Err: why not (nothing written).
    pub fn apply_type_move(
        &mut self,
        id: &str,
        label: &str,
        joint: &str,
        how: ohl_structure_edit::links::LinkHow,
    ) -> Result<(), String> {
        let path = self
            .model
            .line
            .structure(id)
            .and_then(|s| s.structure_type.as_deref())
            .and_then(|t| self.model.types.as_ref()?.0.path(t))
            .map(std::path::Path::to_path_buf);
        let open_there = path
            .as_deref()
            .is_some_and(|p| self.structure_apps.is_open(p));
        let (path, text, what) =
            crate::link_tool::type_edit(&self.model, id, label, joint, how, open_there)?;
        ohl_structure_edit::write_whole(&path, text.as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        log::info!("{what}");
        self.library_saved(
            crate::library::LibraryKind::StructureTypes,
            crate::library::PageAction::Saved(path.clone()),
        );
        self.show_type_as_written(&path);
        self.status = Some((what, false));
        self.selection = Selection::Point {
            structure: id.to_owned(),
            label: label.to_owned(),
        };
        Ok(())
    }

    /// No window opened on `target` because it is not calculated (its
    /// routes not worked on): why, in the status bar.
    fn say_not_calculated(&mut self, target: &Selection) {
        if self.editor.is_none()
            && let Some(why) = crate::measure::not_calculated(&self.model, self.case, target)
        {
            self.status = Some((why, true));
        }
    }

    /// "Tool: what to click" in the status bar.
    pub(super) fn hint(&mut self, tool: crate::tools::Tool) {
        self.status = Some((format!("{}: {}", tool.name(), tool.help()), true));
    }
}

/// The wire point post insulator `label` of `structure` holds, where a
/// jumper can end: it has a set. None: not a post, or without a set (a
/// jumper passes through its clamp).
fn post_end(line: &ohl_line::Line, structure: &str, label: &str) -> Option<Selection> {
    let st = line.structure(structure)?;
    let post = st.string(label).filter(|x| x.post)?;
    Some(Selection::Attachment {
        structure: structure.to_owned(),
        set: st.wire(&post.wire)?.set?,
    })
}
