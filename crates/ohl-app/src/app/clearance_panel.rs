// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Clearances: the check run every frame, the windows' requests, the rule
//! files, the Clearances window.

use ohl_structure_edit::Brought;
use ohl_ui::name_taken::{Answer, Outcome, Waiting};

use super::*;

/// Clearances: takes a finished check, starts one when the model changed
/// (with "check after edits" on) or no check ran yet. Its violations are
/// drawn while the Clearances window is open (docked or behind another tab
/// too), taken off the views once it is closed, back when it is opened
/// again (as the other check windows' marks).
pub(super) fn clearance_frame(ctx: &egui::Context, r: &mut Ready) {
    let arrived = r.clearances.poll();
    let shown = r.clearances.open && r.clearances.report.is_some();
    if (arrived || r.clearances_drawn != Some(shown))
        && (shown || r.marks_from == MarksFrom::Clearances)
    {
        r.marks_from = MarksFrom::Clearances;
        let f = if shown { r.clearances.findings() } else { &[] };
        r.view3d.marks = f.iter().map(|f| (f.at, f.target)).collect();
        r.plan.marks = f.iter().map(|f| f.at).collect();
        r.profile.marks.clone_from(&r.view3d.marks);
        r.view3d.dirty.insert(Layer::Clearances);
    }
    r.clearances_drawn = Some(shown);
    // Checks run on demand (Run, Checks menu), or after every edit
    // when asked.
    let again = r.clearances.stale && r.clearances.auto && r.clearances.report.is_some();
    if (again || r.clearances.wanted_with_ground) && r.model.checks_wait().is_none() {
        start_clearance_check(ctx, r);
    }
}

/// The check windows that were pages until 2026-10-27 — Distance between
/// conductors (and under unequal wind), Performed checks, Structure loads
/// —: windows like every check window, docked with their 📌
/// ([`crate::check_help::window`]).
pub(super) fn check_page_windows(ctx: &egui::Context, r: &mut Ready) {
    use crate::dockable::Panel;
    use crate::phase_distance::Kind;
    // The Clearances window (a page until 2026-10-27; decision: "yes
    // standardise").
    let mut open = r.clearances.open;
    crate::check_help::window(
        ctx,
        Panel::Clearances,
        Panel::Clearances.name(),
        [860.0, 760.0],
        &mut open,
        |ui| clearance_panel(ui, r),
    );
    r.clearances.open = open;
    for kind in [Kind::Span, Kind::UnequalWind] {
        let (panel, w) = match kind {
            Kind::Span => (Panel::PhaseDistance, &mut r.phase_distance),
            Kind::UnequalWind => (Panel::UnequalWind, &mut r.unequal_wind),
        };
        let mut open = w.open;
        let model = &r.model;
        let out =
            crate::check_help::window(ctx, panel, kind.title(), [860.0, 780.0], &mut open, |ui| {
                w.ui(ui, model)
            });
        w.open = open;
        w.apply_values(&mut r.model);
        if let Some(out) = out {
            r.phase_distance_out(out, kind);
        }
    }
    let mut open = r.check_library.open;
    let out = crate::check_help::window(
        ctx,
        Panel::CheckLibrary,
        Panel::CheckLibrary.name(),
        [1050.0, 640.0],
        &mut open,
        |ui| r.check_library.ui(ui, &r.model),
    );
    r.check_library.open = open;
    if let Some(out) = out {
        r.check_library_out(out);
    }
    r.loads.poll();
    let mut open = r.loads.open;
    let go = crate::check_help::window(
        ctx,
        Panel::Loads,
        Panel::Loads.name(),
        [860.0, 700.0],
        &mut open,
        |ui| r.loads.ui(ui, &r.model),
    );
    r.loads.open = open;
    if let Some(Some(id)) = go {
        r.go_to(Selection::Structure(id));
    }
    // The window's own page of the user guide (2026-11-15).
    if let Some(anchor) = r.loads.guide.take() {
        let (page, anchor) = crate::loads::guide(anchor);
        r.status = Some(crate::help::section_opened(page, anchor));
    }
    // Make these a group…: the structures in no group selected, Load
    // cases per group opened (New group, Add the selected).
    if let Some(ids) = r.loads.make_group.take() {
        r.go_to_all(ids.into_iter().map(Selection::Structure).collect());
        crate::structure_groups::request_open(ctx, None);
    }
    // Colour structures by usage: the views follow.
    let marks = r.loads.usage_marks();
    if marks != r.model.usage_marks {
        r.model.usage_marks = marks;
        r.view3d.dirty.insert(Layer::Structures);
    }
}

/// Whether a clearance check's wind position is a weather case as the
/// views draw it: still air, or its full wind as the case is given (the
/// views draw each case as it is given, no mirror, since 2026-12-15:
/// [`crate::model::as_shown`]; its other side is solved on the span).
fn drawn_as_shown(state: &ohl_clearance::zone::WindState) -> bool {
    match state.side {
        None => state.full <= 0.0,
        Some(_) => {
            (state.pressure - state.full).abs() < 1e-9
                && crate::model::shown_side(&state.case) == ohl_weather::WindSide::Right
        }
    }
}

impl Ready {
    /// Shows a check result's weather case on its sections (`None`: none
    /// any more), [`crate::result_case`].
    pub(crate) fn show_result_case(&mut self, mut r: Option<crate::result_case::ResultCase>) {
        if r.is_none() && self.model.result_case.is_none() {
            return;
        }
        if let Some(rc) = r.as_mut() {
            rc.colour_from(&self.model.line, self.model.section_display.coloring);
        }
        self.model.result_case = r;
        self.result_case_changed();
    }

    /// The views draw the sections' cases again.
    fn result_case_changed(&mut self) {
        self.view3d.dirty.extend([
            Layer::Wires,
            Layer::OtherCases,
            Layer::Structures,
            Layer::Selection,
        ]);
        self.profile.invalidate();
        self.xsections.invalidate();
        self.drawings.invalidate_preview();
    }

    /// A finding of a Vertical or Radial clearances window clicked: its
    /// span drawn in the weather case it was found in, and at its wind
    /// when the case as drawn does not show that wind.
    pub(crate) fn show_zone_finding(
        &mut self,
        measure: ohl_clearance::Measure,
        p: &crate::clearance_zones::Picked,
    ) {
        let f = &p.finding;
        let state = &p.state;
        let case = self
            .model
            .cases
            .iter()
            .position(|c| c.case.name == state.name);
        let jumper = f.section.starts_with("jumper:");
        let sections = if jumper {
            Vec::new()
        } else {
            vec![f.section.clone()]
        };
        let mut rc = crate::result_case::ResultCase::new(
            crate::result_case::From::Zone(measure),
            p.selection(),
            sections,
            case,
            format!("found in {}", p.says()),
            f.wire,
        );
        // The case as drawn: still air, or its full wind as the case is
        // given (its other side solved on the span).
        let drawn = f.arc.is_none() && f.under.is_none() && drawn_as_shown(state);
        if !drawn && !jumper {
            // Under the parameters it was found with, where they are not those
            // the section is drawn with.
            let (line, under) = (&self.model.line, f.under.as_ref());
            rc.solve_wire(
                &crate::result_case::line_under(line, &f.section, under),
                &self.model.library,
                &f.section,
                f.span,
                state.case.clone(),
                f.arc,
            );
        }
        self.show_result_case(Some(rc));
    }

    /// A row of a check window (`panel`) clicked: its span (`target`,
    /// already selected) drawn in the row's weather case `case`, said
    /// beside it ([`crate::result_case`], 2026-10-27).
    pub(crate) fn show_check_case(
        &mut self,
        panel: crate::dockable::Panel,
        target: Selection,
        case: &str,
    ) {
        let sections = match &target {
            Selection::Span { section, .. } => vec![section.clone()],
            _ => Vec::new(),
        };
        let k = self.model.cases.iter().position(|c| c.case.name == case);
        let at = target
            .focus(&self.model, self.case)
            .unwrap_or(self.model.origin);
        let rc = crate::result_case::ResultCase::new(
            crate::result_case::From::Check(panel),
            target,
            sections,
            k,
            format!("found in {case}"),
            at,
        );
        self.show_result_case(Some(rc));
    }

    /// A finding of the Clearances window clicked: its wire (and the other
    /// wire of a wire rule) drawn in the weather case that governs, at its
    /// wind (decided 2026-10-28: the case and the wind shown on the span);
    /// a case pair's said whole, its first case drawn.
    pub(crate) fn show_clearance_finding(
        &mut self,
        f: &crate::clearance::Finding,
        state: &ohl_clearance::zone::WindState,
    ) {
        let section = |s: &Selection| match s {
            Selection::Span { section, .. } => Some(section.clone()),
            _ => None,
        };
        let sections = std::iter::once(&f.wire)
            .chain(f.other.as_ref())
            .filter_map(section)
            .collect();
        let k = self
            .model
            .cases
            .iter()
            .position(|c| c.case.name == state.name);
        let mut rc = crate::result_case::ResultCase::new(
            crate::result_case::From::Clearances,
            f.wire.clone(),
            sections,
            k,
            format!("found in {}", f.case),
            f.at,
        );
        // The case as drawn (as it is given); else the span at the
        // finding's wind on top.
        let drawn = drawn_as_shown(state);
        if !drawn && let Selection::Span { section, span } = &f.wire {
            rc.solve_wire(
                &self.model.line,
                &self.model.library,
                section,
                *span,
                state.case.clone(),
                None,
            );
        }
        self.show_result_case(Some(rc));
    }

    /// Every frame: the wire of a result's wind, when it came; the
    /// result's case taken off once the selection changed or the window
    /// that drew it closed.
    pub(super) fn result_case_frame(&mut self) {
        use crate::result_case::From;
        let Some(rc) = self.model.result_case.as_mut() else {
            return;
        };
        if rc.poll() {
            self.view3d.dirty.insert(Layer::Selection);
        }
        let open = match rc.from {
            From::Zone(ohl_clearance::Measure::Vertical) => self.vertical_clearances.open,
            From::Zone(ohl_clearance::Measure::Radial) => self.radial_clearances.open,
            From::Clearances => self.clearances.open,
            From::PhaseDistance(crate::phase_distance::Kind::Span) => self.phase_distance.open,
            From::PhaseDistance(crate::phase_distance::Kind::UnequalWind) => self.unequal_wind.open,
            From::Check(crate::dockable::Panel::WireTensions) => self.wire_tensions.open,
            From::Check(crate::dockable::Panel::Lightning) => self.lightning.open,
            From::Check(crate::dockable::Panel::IceShedding) => self.ice_shedding.open,
            From::Check(crate::dockable::Panel::Galloping) => self.galloping.open,
            From::Check(crate::dockable::Panel::Vegetation) => self.vegetation.open,
            From::Check(_) => true,
        };
        if !open || self.selection != rc.selection {
            self.show_result_case(None);
        }
    }
}

/// What every clearance shown is measured to.
pub(crate) const SURFACE_NOTE: &str =
    "Clearances to the conductor's surface (iced in a case with ice).";

/// What a vertical or radial clearance window asks: its violations drawn
/// (layer "Clearance violations"), a span gone to.
impl Ready {
    /// What a Distance between conductors page (of `kind`) asks: a report
    /// saved, the result's weather case shown, its span gone to, its line
    /// drawn (and under unequal wind its two conductors at their winds).
    pub(crate) fn phase_distance_out(
        &mut self,
        out: crate::phase_distance::Out,
        kind: crate::phase_distance::Kind,
    ) {
        if let Some(section) = out.guide {
            // Their own page (2026-11-12).
            self.status = Some(crate::help::section_opened(
                crate::phase_distance::GUIDE,
                section,
            ));
        }
        if let Some((what, command)) = out.apply {
            self.perform(crate::edit::Action::Command { what, command });
        }
        let at = out.measure.as_ref().map(|m| m.0);
        if let Some(target) = out.go {
            self.go_to(target);
            // The pair's sections drawn in the result's case (decided
            // 2026-10-27; the case shown for the line kept).
            if let (Some(name), Some(at)) = (&out.case, at) {
                let k = self.model.cases.iter().position(|c| &c.case.name == name);
                // A case of another name now (a report saved before a
                // rename): said; the pair's wires drawn as computed.
                let missing = if k.is_none() {
                    " (not among the weather cases now: the pair as computed)"
                } else {
                    ""
                };
                let rc = crate::result_case::ResultCase::new(
                    crate::result_case::From::PhaseDistance(kind),
                    self.selection.clone(),
                    out.sections.clone(),
                    k,
                    match &out.wind {
                        Some(w) => format!("found in {name}{missing}, {w}"),
                        None => format!("found in {name}{missing}"),
                    },
                    at,
                );
                self.show_result_case(Some(rc));
            }
        }
        if let Some(m) = out.measure {
            // The view on the line's middle, close enough to read.
            let mid = [0, 1, 2].map(|i| (m.0[i] + m.1[i]) / 2.0);
            if let Some(cam) = self.view3d.camera.as_mut() {
                cam.target = mid;
                cam.distance = cam.distance.min(60.0);
            }
            self.plan.centre_on(mid);
            self.view3d.measure = Some(m);
            self.view3d.measure_from = kind;
        }
        if let Some(w) = out.wires {
            self.view3d.measure_wires = w;
            self.view3d.measure_from = kind;
        }
        if let Some(all) = out.all {
            self.view3d.measure_all[kind as usize] = all;
        }
    }

    /// What the Performed checks page asks: a report opened in its check's
    /// page, a change applied.
    pub(crate) fn check_library_out(&mut self, out: crate::check_library::Out) {
        if let Some(r) = out.open {
            match r.check.as_str() {
                // Why one does not open: said in the status bar (it was
                // only logged before 2026-11-04), as for the other checks.
                crate::phase_distance::CHECK_ID => {
                    if let Err(e) = self.phase_distance.load(&r, &self.model) {
                        self.model.log.push(e.clone());
                        self.status = Some((e, true));
                    }
                }
                crate::phase_distance::UNEQUAL_WIND_CHECK_ID => {
                    if let Err(e) = self.unequal_wind.load(&r, &self.model) {
                        self.model.log.push(e.clone());
                        self.status = Some((e, true));
                    }
                }
                crate::vegetation::CHECK_ID => {
                    if let Err(e) = self.vegetation.load_saved(&r, &self.model) {
                        self.status = Some((e, true));
                    }
                }
                crate::safety_volume::CHECK_ID => {
                    if let Err(e) = self.safety_volume.load_saved(&r, &self.model) {
                        self.status = Some((e, true));
                    }
                }
                crate::ice_shedding::CHECK_ID => {
                    if let Err(e) = self.ice_shedding.load_saved(&r, &self.model) {
                        self.status = Some((e, true));
                    }
                }
                crate::field_saved::MAGNETIC_CHECK_ID => {
                    if let Err(e) = self.magnetic_field.load_saved(&r, &self.model) {
                        self.status = Some((e, true));
                    }
                }
                crate::field_saved::ELECTRIC_CHECK_ID => {
                    if let Err(e) = self.electric_field.load_saved(&r, &self.model) {
                        self.status = Some((e, true));
                    }
                }
                other => self
                    .model
                    .log
                    .push(format!("no page for the check \"{other}\" here")),
            }
        }
        if let Some((what, command)) = out.apply {
            self.perform(crate::edit::Action::Command { what, command });
        }
    }
}

/// What a field window's Results ask (decided 2026-10-31: "in 3D … it
/// should display it in the 3D view when we click on the results"): a cut
/// opened in a cross-section panel (on the wires: the field drawn in it);
/// the 3D view turned to a volume, `layer` (the field's) shown.
pub(crate) fn field_request(
    r: &mut Ready,
    request: crate::field_results::FieldRequest,
    layer: crate::scene::Layer,
) {
    use crate::field_results::FieldRequest;
    match request {
        FieldRequest::OpenCut {
            alignment,
            station,
            width,
        } => {
            r.visible.insert(layer);
            r.open_cut(crate::xsection::CutSpec {
                alignment,
                at: crate::xsection::At::Station(station),
                depth: crate::xsection::DEFAULT_DEPTH,
                width,
            });
        }
        FieldRequest::Look {
            target,
            distance,
            yaw,
        } => {
            r.visible.insert(layer);
            // The view's own camera turned (its field of view and height
            // scale kept); a view not drawn yet takes a plain one.
            let mut camera = r.view3d.camera.unwrap_or(ohl_render::Camera {
                target,
                distance,
                yaw,
                pitch: 0.0,
                fov_y: 45f64.to_radians(),
                exaggeration: 1.0,
                ortho: false,
            });
            camera.target = target;
            camera.distance = distance;
            camera.yaw = yaw;
            camera.pitch = 12f64.to_radians();
            camera.ortho = false;
            r.view3d.set_camera(camera);
            r.open_page = Some((super::Tab::View3d, None));
        }
    }
}

/// What the Wire tensions window asks: go to a span, its preset's
/// weather cases added, its marks drawn (the spans above their allowed
/// tension, else the worst; at the most tensioned support) or taken off.
pub(crate) fn wire_tensions_out(r: &mut Ready, out: crate::wire_tensions::Out) {
    if let Some(section) = out.guide {
        // Its own page (2026-11-12).
        r.status = Some(crate::help::section_opened(
            crate::wire_tensions::GUIDE,
            section,
        ));
    }
    if let Some(target) = out.go {
        r.go_to(target.clone());
        // The span drawn in the row's weather case (2026-10-27).
        if let Some(case) = &out.case {
            r.show_check_case(crate::dockable::Panel::WireTensions, target, case);
        }
    }
    if let Some((plugin, p)) = out.plugin_preset
        && let Some(wc) = &p.weather
        && let Err(e) = crate::rule_editor::preset_cases(r, &plugin, &p.name, &p.weather_text, wc)
    {
        r.status = Some((
            format!("preset {plugin} {}: weather cases: {e}", p.name),
            true,
        ));
    }
    if let Some(marks) = out.marks {
        if marks.is_empty() {
            if r.marks_from == MarksFrom::Tensions {
                r.plan.marks.clear();
                r.view3d.marks.clear();
                r.profile.marks.clear();
                r.view3d.dirty.insert(Layer::Clearances);
            }
        } else {
            r.marks_from = MarksFrom::Tensions;
            r.plan.marks.clone_from(&marks);
            r.view3d.marks = marks.iter().map(|p| (*p, *p)).collect();
            r.profile.marks.clone_from(&r.view3d.marks);
            r.view3d.dirty.insert(Layer::Clearances);
        }
    }
}

/// What the String checks window asks: go to a structure, its preset's
/// weather cases added, its marks drawn (the strings beyond a limit, else
/// the worst; at their wire points) or taken off.
pub(crate) fn string_checks_out(r: &mut Ready, out: crate::string_checks::Out) {
    if let Some(target) = out.go {
        r.go_to(target);
    }
    if let Some((plugin, p)) = out.plugin_preset
        && let Some(wc) = &p.weather
        && let Err(e) = crate::rule_editor::preset_cases(r, &plugin, &p.name, &p.weather_text, wc)
    {
        r.status = Some((
            format!("preset {plugin} {}: weather cases: {e}", p.name),
            true,
        ));
    }
    if let Some(marks) = out.marks {
        if marks.is_empty() {
            if r.marks_from == MarksFrom::Strings {
                r.plan.marks.clear();
                r.view3d.marks.clear();
                r.profile.marks.clear();
                r.view3d.dirty.insert(Layer::Clearances);
            }
        } else {
            r.marks_from = MarksFrom::Strings;
            r.plan.marks.clone_from(&marks);
            r.view3d.marks = marks.iter().map(|p| (*p, *p)).collect();
            r.profile.marks.clone_from(&r.view3d.marks);
            r.view3d.dirty.insert(Layer::Clearances);
        }
    }
}

/// What the Internal clearances window asks: go to a structure, its
/// preset's weather cases added, its marks drawn (the parts too near,
/// else the nearest) or taken off.
pub(crate) fn internal_clearances_out(r: &mut Ready, out: crate::internal_clearances::Out) {
    if let Some(target) = out.go {
        r.go_to(target);
    }
    // The weather case groups' wind study copied into the structures'
    // local conditions (one undoable change, 2026-11-04).
    if let Some(study) = out.convert {
        convert_group_study(r, &study);
    }
    // Strings given their type's shapes again (one undoable change,
    // 2026-12-27).
    if let Some(lost) = out.shapes_back {
        match crate::internal_clearances::shapes_back(&r.model, &lost) {
            // As it is: no string of the structure is given a library entry
            // on the way (`perform` would).
            Ok(Some((what, command))) => {
                r.perform_one(crate::edit::Action::Command { what, command });
            }
            Ok(None) => r.status = Some(("nothing to give again".into(), false)),
            Err(e) => r.status = Some((e, true)),
        }
    }
    // The window's own page of the user guide (2026-11-12).
    if let Some(anchor) = out.guide {
        let (page, anchor) = crate::internal_clearances::guide(anchor);
        r.status = Some(crate::help::section_opened(page, anchor));
    }
    if let Some((plugin, p)) = out.plugin_preset
        && let Some(wc) = &p.weather
        && let Err(e) = crate::rule_editor::preset_cases(r, &plugin, &p.name, &p.weather_text, wc)
    {
        r.status = Some((
            format!("preset {plugin} {}: weather cases: {e}", p.name),
            true,
        ));
    }
    if let Some(marks) = out.marks {
        if marks.is_empty() {
            if r.marks_from == MarksFrom::Internal {
                r.plan.marks.clear();
                r.view3d.marks.clear();
                r.profile.marks.clear();
                r.view3d.dirty.insert(Layer::Clearances);
            }
        } else {
            r.marks_from = MarksFrom::Internal;
            r.plan.marks.clone_from(&marks);
            r.view3d.marks = marks.iter().map(|p| (*p, *p)).collect();
            r.profile.marks.clone_from(&r.view3d.marks);
            r.view3d.dirty.insert(Layer::Clearances);
        }
    }
}

pub(crate) fn clearance_zone_out(
    r: &mut Ready,
    measure: ohl_clearance::Measure,
    out: crate::clearance_zones::Out,
) {
    // A preset's weather cases: the model reads its weather cases again.
    if let Some(p) = out.weather_saved {
        r.library_saved(
            crate::library::LibraryKind::WeatherCases,
            crate::library::PageAction::Saved(p),
        );
    }
    if let Some(p) = out.weather_use {
        r.library_saved(
            crate::library::LibraryKind::WeatherCases,
            crate::library::PageAction::UseForModel(p),
        );
    }
    if let Some((plugin, p)) = out.plugin_preset
        && let Some(wc) = &p.weather
        && let Err(e) = crate::rule_editor::preset_cases(r, &plugin, &p.name, &p.weather_text, wc)
    {
        r.status = Some((
            format!("preset {plugin} {}: weather cases: {e}", p.name),
            true,
        ));
    }
    if let Some(anchor) = out.guide {
        // Each window's own page (the radial's since 2026-11-12).
        let (page, anchor) = crate::clearance_zones::guide(measure, anchor);
        r.status = Some(crate::help::section_opened(page, anchor));
    }
    if out.hide_marks && r.marks_from == MarksFrom::Zone(measure) {
        // Its window closed: its violations off the views.
        r.plan.marks.clear();
        r.view3d.marks.clear();
        r.profile.marks.clear();
        r.view3d.dirty.insert(Layer::Clearances);
    }
    if let Some(marks) = out.marks {
        r.marks_from = MarksFrom::Zone(measure);
        r.plan.marks = marks.iter().map(|m| m.0).collect();
        r.profile.marks.clone_from(&marks);
        r.view3d.marks = marks;
        r.view3d.dirty.insert(Layer::Clearances);
    }
    if let Some((target, at)) = out.go {
        r.go_to(target);
        if let Some(cam) = r.view3d.camera.as_mut() {
            cam.target = at;
            cam.distance = cam.distance.min(80.0);
        }
        r.plan.centre_on(at);
    }
    if let Some(p) = out.picked {
        r.show_zone_finding(measure, &p);
    }
}

/// What the wind of the Clearances window leaves not on the safe side or
/// not checked with `rules`, said under it before Run (the results say
/// it too: [`crate::clearance::safe_side_notes`]).
fn wind_warnings(
    rules: Option<&[ohl_clearance::Rule]>,
    wind: &ohl_clearance::rules::WindSteps,
) -> Vec<&'static str> {
    rules.map_or(Vec::new(), |rules| {
        crate::clearance::safe_side_notes(rules, wind.arc.then(|| wind.margins()), wind.stepped)
    })
}

/// How the swing arc works between the wires (the Clearances window's
/// wind settings; [`ohl_clearance::wire_arc`]).
const WIRE_ARC_HELP: &str = "How the swing arc works between wires: in each windy case one wind \
    blows on every span at once and swings them together. The pressure is taken from 0 (still \
    air) up to the case's own, from each side chosen. At every pressure each span hangs at its \
    own angle about the line through its attachment points: the tangent of the angle grows in \
    proportion to the pressure, from the span's still-air angle to its full blowout's (both \
    solved); its distance from that line goes from the one to the other the same way. So a \
    heavy span swings less than a light one at the same pressure, as it does. The pressures are \
    taken so close together that no point of a wire moves more than 0.1 m between two of them \
    (first the whole line in 1 m steps with every wire 0.5 m thicker: a pair clear there is clear \
    on the whole swing; then only the pairs that may not be, in the 0.1 m steps), and the wires \
    are checked against each other at each, with every rule between wires of the \
    line (its measures, voltages and exclusions as in any case); a rule's case pairs are not \
    swung. Conservative: every wire is taken thicker by half of that movement and by the band \
    margin (the intermediate pressures' real positions lie up to that off the swing; a jumper's \
    margin is yours). A finding says the pressure that governs; it counts as one position per \
    side. The ground and LiDAR points are checked here at the positions solved (still air and \
    the full blowouts, and the steps when ticked); their own windows (Vertical / Radial \
    clearances, Vegetation) check them on the swing arc.";

/// The wind positions the Clearances window checks: every weather case of
/// its rules (decided 2026-10-28: not only the case shown) in its scope,
/// at the wind's positions ([`ohl_clearance::zone::wind_states`]).
pub(crate) fn clearance_states(r: &Ready) -> Vec<ohl_clearance::zone::WindState> {
    let rules = match &r.clearances.rules {
        Some(Ok(rules)) => rules.clone(),
        _ => return Vec::new(),
    };
    let check = &r.clearances.check;
    let cases: Vec<ohl_weather::WeatherCase> =
        r.model.cases.iter().map(|c| c.case.clone()).collect();
    ohl_clearance::zone::wind_states(
        &cases,
        |n| check.takes_case(n) && rules.iter().any(|x| ohl_clearance::applies(x, n)),
        // With the swing arc: each windy case's still air too (the
        // wires swung between it and the full blowouts).
        &r.clearances.wind,
    )
}

pub(crate) fn start_clearance_check(ctx: &egui::Context, r: &mut Ready) {
    // Asked before its ground is there: run once it is
    // ([`clearance_frame`]), never without it.
    r.clearances.wanted_with_ground = r.model.checks_wait().is_some();
    if let Some(why) = r.model.checks_wait() {
        r.status = Some((format!("the clearance check waits: {why}"), false));
        return;
    }
    // Parameters per route (C3's question 14): the finest of the sets
    // of the sections checked.
    r.clearances.set_defaults(
        &crate::route_parameters::window_defaults(&r.model.line, &r.clearances.check).0,
    );
    // The check needs its ground; every position is solved on its thread.
    r.model.ensure_check_ground();
    let states = clearance_states(r);
    let m = &r.model;
    let check = r.clearances.check.clone();
    let arc = r.clearances.wind.arc.then(|| r.clearances.wind.margins());
    // The sections solved: the circuits and routes chosen, and the routes
    // worked on (Versions › Working on…); the other routes' sections within the
    // wire rules' reach read as targets (O17 phase W, decision 17).
    let on = check.wires_on(&m.line).map(|(s, _)| s);
    let worked = m.scope().map(|s| s.sections);
    let in_scope = |s: &ohl_line::Section| {
        check.takes_circuit(&s.circuit_name) && on.as_ref().is_none_or(|on| on.contains(&s.id))
    };
    let worked_routes = crate::clearance::Worked::of(m, &in_scope);
    // An offline working set's file: its export's neighbours are the
    // targets of the rules to other lines (2026-11-23), said with the
    // report.
    let neighbours = m.offline_neighbours();
    // On a network's working set: the wire rules' neighbours are not
    // pulled in here (phase 10), said with the report.
    r.clearances.replica_note = match &r.clearances.rules {
        Some(Ok(rules)) if m.network_replica() && neighbours.is_none() => {
            let voltages = ohl_clearance::case::voltages_of(&m.line).unwrap_or_default();
            let top = m
                .line
                .structures
                .iter()
                .flat_map(|s| s.points.iter().map(|p| p.position[2]))
                .fold(0.0, f64::max);
            let reach = rules
                .iter()
                .filter(|x| {
                    matches!(
                        x.target,
                        ohl_clearance::Target::SameLine { .. } | ohl_clearance::Target::OtherLines
                    )
                })
                .map(|x| x.reach_in_plan(&voltages, &voltages, top))
                .fold(0.0, f64::max);
            ohl_scope::reach::replica_note(
                "the clearances between wires",
                &ohl_scope::reach_of(&ohl_scope::CheckKind::Clearances { wire_rules: reach }),
            )
        }
        _ => None,
    };
    let sections: Vec<String> = m
        .line
        .sections
        .iter()
        .filter(|s| check.takes_circuit(&s.circuit_name))
        .filter(|s| on.as_ref().is_none_or(|on| on.contains(&s.id)))
        .filter(|s| worked.as_ref().is_none_or(|w| w.contains(&s.id)))
        .map(|s| s.id.clone())
        .collect();
    // The ground of the ground rules, named in the results (help review
    // 2026-12-06, Q12).
    r.clearances.ground_notes = match &r.clearances.rules {
        Some(Ok(rules)) => crate::check_ground::notes(
            m,
            rules
                .iter()
                .filter(|r| r.target == ohl_clearance::Target::Ground)
                .map(|r| (r.name.as_str(), r.surface.as_deref())),
        ),
        _ => Vec::new(),
    };
    // What the wires' solve leaves out: said (the worst over the routes'
    // parameters is kept).
    let calcs = match &r.clearances.rules {
        Some(Ok(rules)) => ohl_clearance::calculation::of_rules(rules),
        _ => vec![None],
    };
    let solved = ohl_clearance::check_scope::line_by(&m.line, r.clearances.check.method);
    r.clearances
        .ground_notes
        .extend(ohl_clearance::solve_notes::of(
            &solved,
            Some(&m.library),
            [],
            ohl_clearance::solve_notes::Check {
                every_set: true,
                // (The run says the jumpers' clamps: it knows its targets.)
                sections: Some(&Default::default()),
                ..ohl_clearance::solve_notes::Check::below(&calcs)
            },
        ));
    let cases: Vec<String> = states.iter().map(|s| s.name.clone()).collect();
    r.clearances.start(ctx, |rules| crate::clearance::Input {
        // The weather cases the rules name that are not there, and the
        // files of points gone on without.
        gone: {
            let mut gone = crate::check_ui::cases_not_in_project(m, &rules);
            for words in crate::clearance::missing_points(m, &rules) {
                gone.other(words);
            }
            m.lost_entries_in(&mut gone);
            gone
        },
        // The surfaces the ground rules name (read on the check's thread).
        surfaces: crate::model::NamedSurfaces::of(
            m,
            rules.iter().filter_map(|r| r.surface.clone()),
        ),
        line: ohl_line::Line::clone(&m.line),
        library: m.library.clone(),
        states,
        solved: None,
        // The LiDAR points of the classes of the rules that apply (the time
        // limit).
        points: m.cloud.as_ref().map_or(0, |_| {
            let scope: std::collections::BTreeSet<String> = sections.iter().cloned().collect();
            let wires = ohl_clearance::WiresChecked::of(&m.line, &check, Some(&scope));
            let of: Vec<Vec<u8>> = (rules.iter())
                .map(|r| r.point_classes(|role| m.scheme.codes_with_role(role)))
                .collect();
            let applies = crate::run_points::applies(&cases, &wires);
            crate::run_points::count(
                &m.class_counts,
                &crate::run_points::classes(&rules, &of, applies),
            )
        }),
        sections,
        rules,
        scheme: m.scheme.clone(),
        cloud: m.cloud.clone(),
        survey: m.survey.clone(),
        ground: m.ground_for_checks(),
        corridor: m.sources.corridor,
        check: check.clone(),
        arc,
        progress: Default::default(),
        done: Default::default(),
        cancel: Default::default(),
        neighbours,
        worked: worked_routes,
    });
}

/// The Clearances window's block for an offline working set's file
/// (2026-11-23): its export's neighbours included as the targets of the
/// rules to other lines, which, and that they may be stale — before Run.
fn offline_block(ui: &mut egui::Ui, r: &mut Ready) {
    let Some(n) = r.model.offline_neighbours() else {
        return;
    };
    let lines = match n.as_ref() {
        Ok(n) => {
            let mut v = vec![n.included_words("the targets of the rules to other lines")];
            v.push(n.stale_words());
            v.extend(n.gaps());
            v
        }
        Err(_) => Vec::new(),
    };
    ui.separator();
    crate::offline_neighbours::banner(ui, &n, &lines);
}

/// The three ways to check clearances, in words (the Checks menu and the
/// Clearances window).
pub const CLEARANCES_ABOUT: &str = "To the ground and LiDAR points: rules typed in the \
     windows below. Between the wires of this line: the rules of a rule file, run by Check \
     wire clearances.";

/// Checks › Wire clearances › Add a rule file: a clearance rule file
/// (.ohlr) chosen on the computer, kept in the project (next to a line
/// file) and chosen in the Clearances window.
pub(super) fn add_rule_file(r: &mut Ready) {
    let Some(from) = rfd::FileDialog::new()
        .add_filter(
            "Clearance rules",
            &[ohl_clearance::rules::RULE_FILE_EXTENSION],
        )
        .pick_file()
    else {
        return;
    };
    let kept = keep_rule_file(&r.model, &from);
    rule_file_kept(r, kept);
}

/// The question about a rule file's name, while it waits.
pub(super) fn rule_file_question(ctx: &egui::Context, r: &mut Ready) {
    let Some(waiting) = &r.rule_file_taken else {
        return;
    };
    let Some(answer) = crate::help::ask_name_taken(ctx, &waiting.question) else {
        return;
    };
    let waiting = r.rule_file_taken.take().expect("asked");
    if let Answer::Write(when) = answer {
        let kept = waiting.answered(when);
        rule_file_kept(r, kept);
    }
}

/// The rule file is among the project's: kept there and chosen; or its
/// name is asked about first.
pub(crate) fn rule_file_kept(r: &mut Ready, kept: Result<Outcome, String>) {
    let to = match kept {
        Ok(Outcome::Asked(w)) => {
            r.rule_file_taken = Some(w);
            return;
        }
        Ok(Outcome::Written(at)) => (r.model.store_libraries())
            .and_then(|_| at.into_iter().next().ok_or_else(|| "no file".to_owned())),
        Err(e) => Err(e),
    };
    r.status = Some(match to {
        Ok(to) => {
            r.clearances
                .refresh(&r.model, r.model.sources.rules.as_deref());
            if let Some(k) = r
                .clearances
                .files
                .iter()
                .position(|p| p.file_name() == to.file_name())
            {
                r.clearances.choose(k);
            }
            r.clearances.open = true;
            (
                format!("rule file {}", crate::menu::file_label(&r.model, &to)),
                false,
            )
        }
        Err(e) => (e, true),
    });
}

/// Copies rule file `from` among the project's rules (its working copy, to
/// be kept in the project), else next to the line file; checked first.
/// Nothing is written yet where its name is taken.
pub(crate) fn keep_rule_file(
    model: &crate::model::Model,
    from: &std::path::Path,
) -> Result<Outcome, String> {
    ohl_clearance::RuleSet::load(from)?;
    let name = from.file_name().ok_or("no file name")?;
    let (dir, place) = match (&model.library_dir, &model.editing) {
        (Some(w), Ok(_)) => (w.join("rules"), "the project"),
        _ => (
            ohl_core::files::dir_of(&model.sources.file),
            "the line file's folder",
        ),
    };
    let content = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    Waiting::bring(place, Brought::new([(dir.join(name), content)]), None)
}

/// The id of the Clearances window's body, tabs and footer.
const WINDOW: &str = "clearances-window";

/// The Clearances window's own page of the user guide (decided
/// 2026-11-12: "also do the same on the wire clearance after").
pub const WIRE_GUIDE: &str = "user-guide/wire-clearances";

/// The section of [`WIRE_GUIDE`] a **user guide ↗** of the window opens,
/// for its anchor.
pub fn wire_guide(anchor: &str) -> &'static str {
    match anchor {
        "clearances-what-it-checks" => "1-what-it-checks",
        "clearances-scope" => "2-scope",
        "clearances-rules" => "3-rules",
        "clearances-wind" => "4-model-the-wind-folded",
        "clearances-results" => "7-the-results-and-the-red-marks",
        _ => "what-it-answers",
    }
}

/// Opens the user guide's page of the window at the section of `anchor`
/// (said in the status line).
fn open_wire_guide(r: &mut Ready, anchor: &str) {
    r.status = Some(crate::help::section_opened(WIRE_GUIDE, wire_guide(anchor)));
}

/// The Clearances window (wire clearances: the line's wires among
/// themselves and to other lines; decided 2026-10-27: two windows, this
/// one "with the model itself", the ground windows "to the ground", on
/// the same layout): the Setup tab (what it checks, scope, rules), the
/// Results tab (the findings of the case shown, a click selects the
/// wire), Run in the footer.
pub(super) fn clearance_panel(ui: &mut egui::Ui, r: &mut Ready) {
    let mut check = false;
    if r.clearances.files.is_empty() {
        crate::check_help::body(ui, WINDOW, |ui| clearance_panel_body(ui, r));
        return;
    }
    // Out of date: said at the top, Run again beside.
    {
        let c = &r.clearances;
        if c.stale
            && !c.running()
            && c.report.is_some()
            && crate::revision::banner(ui, "the model or the case shown", true)
        {
            check = true;
        }
    }
    let findings = match &r.clearances.report {
        Some(Ok(rep)) => Some(rep.findings.len()),
        _ => None,
    };
    let why = clearances_why_not(ui.ctx(), r);
    // After every edit: the results come in as the rules are typed; the
    // tab stays where the user is.
    let generation = if r.clearances.auto {
        0
    } else {
        r.clearances.generation
    };
    let tab = crate::check_ui::tabs(
        ui,
        WINDOW,
        findings,
        generation,
        why.is_some() && !r.clearances.running(),
    );
    match tab {
        crate::check_ui::Tab::Setup => {
            crate::check_help::body(ui, WINDOW, |ui| clearance_panel_body(ui, r));
        }
        crate::check_ui::Tab::Results => {
            crate::check_ui::results_area(ui, WINDOW, |ui| clearance_results(ui, r));
        }
    }
    crate::check_help::footer(ui, WINDOW, |ui| {
        let c = &mut r.clearances;
        match c.progress() {
            Some((share, visited, (done, total), elapsed)) => {
                let p = match share {
                    // The wind positions solved first.
                    _ if done < total && visited == 0 => crate::check_ui::Progress::of(
                        std::time::Duration::from_secs_f64(elapsed),
                        done,
                        total,
                    ),
                    // The points read (decided 2026-10-27).
                    Some(f) => crate::check_ui::Progress {
                        fraction: Some(f as f32),
                        text: match (f > 0.02).then(|| elapsed / f * (1.0 - f)) {
                            Some(l) => format!("{elapsed:.0} s, about {l:.0} s left"),
                            None => format!("{elapsed:.0} s"),
                        },
                    },
                    None => crate::check_ui::Progress {
                        fraction: None,
                        text: format!(
                            "{elapsed:.0} s; {} points checked",
                            ohl_clearance::zone::millions(visited)
                        ),
                    },
                };
                let f = crate::check_ui::RunFooter {
                    running: Some(p),
                    ..Default::default()
                };
                if crate::check_ui::run_footer(ui, f, |_| {}) == crate::check_ui::Action::Stop {
                    c.stop();
                }
            }
            None => {
                let f = crate::check_ui::RunFooter {
                    running: None,
                    why_not: why.clone(),
                    hover: "Check wire clearances: the rules of this file, in every weather case \
                            of its rules and its wind positions",
                    scope: crate::check_ui::others_beside_run(
                        ui.ctx(),
                        WINDOW,
                        &r.model,
                        &crate::check_ui::Scope::of_check(&c.check),
                        false,
                    ),
                    info: match &c.report {
                        Some(Ok(rep)) => Some(format!(
                            "{}, checked in {:.1?}",
                            rep.cases_words(),
                            rep.took
                        )),
                        _ => None,
                    },
                    stop: None,
                };
                let auto = &mut c.auto;
                if crate::check_ui::run_footer(ui, f, |ui| {
                    ui.checkbox(auto, "after every edit").on_hover_text(
                        "The check runs again after each edit and change of weather case (the \
                         tab you are on stays)",
                    );
                }) == crate::check_ui::Action::Run
                {
                    check = true;
                }
            }
        }
    });
    if check {
        r.clearances.stale = true;
        start_clearance_check(ui.ctx(), r);
    }
}

/// Why the wire clearances cannot run, if they cannot.
fn clearances_why_not(ctx: &egui::Context, r: &Ready) -> Option<String> {
    let c = &r.clearances;
    match &c.rules {
        None => Some("choose a rule file (3 Rules)".into()),
        Some(Err(_)) => Some("the rule file could not be read (3 Rules)".into()),
        Some(Ok(rules)) if rules.is_empty() => Some("add a rule (3 Rules)".into()),
        Some(Ok(_)) if clearance_states(r).is_empty() => {
            Some("no weather case of the rules is in the model, or ticked (2 Scope)".into())
        }
        Some(Ok(_)) => crate::check_ui::Scope::remembered(ctx, "clearances-scope", &c.check)
            .and_then(|s| s.circuits)
            .filter(|c| c.is_empty())
            .map(|_| "no circuit ticked (2 Scope)".into()),
    }
}

/// The Clearances window's Setup tab, or its first steps without a rule
/// file: true to run the check.
pub(super) fn clearance_panel_body(ui: &mut egui::Ui, r: &mut Ready) -> bool {
    // Parameters per route (C3's question 14): the finest of the sets
    // of the sections checked.
    r.clearances.set_defaults(
        &crate::route_parameters::window_defaults(&r.model.line, &r.clearances.check).0,
    );
    if r.clearances.files.is_empty() {
        ui.label(egui::RichText::new("No clearance rule file in the project yet.").strong());
        ui.label(
            "The clearances between the wires of this line and to exclusion zones are \
             checked by the rules of a clearance rule file (.ohlr): add one, then Check wire \
             clearances (Checks menu or the quick bar). Other lines: `ohl line --other-line`.",
        );
        if ui
            .button("Add a rule file…")
            .on_hover_text(
                "A clearance rule file (.ohlr) kept in the project; examples/starter/rules has \
                 one with invented values to learn with",
            )
            .clicked()
        {
            add_rule_file(r);
        }
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "To the ground and the LiDAR points: the vertical and radial clearance windows \
                 (rules typed there, starting with the ground's).",
            )
            .small()
            .weak(),
        );
        ui.horizontal(|ui| {
            if ui.button("Vertical clearances…").clicked() {
                r.vertical_clearances.show(&r.model);
            }
            if ui.button("Radial clearances…").clicked() {
                r.radial_clearances.show(&r.model);
            }
        });
        return false;
    }
    // The explanations behind the (?) (decided 2026-11-12, as the
    // vertical and radial windows: "move the grey lines into the help").
    let mut guide = crate::check_ui::section_help(
        ui,
        1,
        "What it checks",
        Some("clearances-what-it-checks"),
        Some((
            "The clearances between the wires of this line (and to exclusion zones), by the \
             rules of a rule file, in every weather case of its rules and the wind positions of \
             4 Model.",
            "Each rule gives a vertical and/or radial distance by voltage (a wire pair takes the \
         pair's voltage) between the wires of the line, to the ground or to points, in its \
         weather cases. The check solves the line in every case of the rules (those ticked in \
         2 Scope), at each wind position, and across the cases of a rule's case pairs; rules to \
         other lines are checked by the command line (`ohl line --other-line`).",
        )),
    );
    crate::check_ui::how_computed(
        ui,
        WINDOW,
        "Every span of the circuits and routes in scope is solved in each weather case of the \
         rules, at each wind position (the case's own wind, or the steps from still air to it, \
         from the sides chosen). For each rule, the closest approach of each wire to its targets \
         (another wire's surface, the ground, a LiDAR point) is measured surface to surface — \
         straight up or down for a vertical distance, in any direction for a radial one — and \
         compared with the rule's distance at the wire's (or the pair's) voltage. A case pair \
         takes the first wire in the first case and the second in the second (each case at its \
         own wind). Per rule and wire pair the lowest over every position is listed, with the \
         position that governs. Exclusions near the ends and at structures are the rule's.",
        crate::check_help::radial_zone,
    );
    // To the ground and the LiDAR points: the other two clearance
    // windows (the same layout).
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("To the ground and LiDAR points:").small());
        if ui
            .small_button("Vertical…")
            .on_hover_text("Checks › Ground clearances › Vertical clearances")
            .clicked()
        {
            r.vertical_clearances.show(&r.model);
        }
        if ui
            .small_button("Radial…")
            .on_hover_text("Checks › Ground clearances › Radial clearances")
            .clicked()
        {
            r.radial_clearances.show(&r.model);
        }
    });
    offline_block(ui, r);
    ui.separator();
    guide = guide.or(crate::check_ui::section_help(
        ui,
        2,
        "Scope",
        Some("clearances-scope"),
        Some((
            "The circuits, routes and weather cases checked.",
            "Every circuit, the whole line and every weather case of the rules, unless ticked \
             otherwise. Fewer circuits, routes or cases: fewer sections and positions solved, a \
             faster run; what is not ticked is not checked. Kept in the rule file's [check]. \
             Versions › Working on… narrows the routes further: the other routes' sections within \
             the reach of the rules between this line's wires are then read as targets only.",
        )),
    ));
    // The circuits, routes and alignments checked: kept in the rule
    // file's `[check]`, as the vertical and radial windows keep theirs
    // (decided 2026-10-27).
    let ctx = ui.ctx().clone();
    let mut scope =
        crate::check_ui::Scope::remembered(&ctx, "clearances-scope", &r.clearances.check)
            .unwrap_or_else(|| crate::check_ui::Scope::of_check(&r.clearances.check));
    // The weather cases run (none ticked out: every case of the rules).
    let names: Vec<String> = r.model.cases.iter().map(|c| c.case.name.clone()).collect();
    let mut ticked: Vec<usize> = (0..names.len())
        .filter(|&k| r.clearances.check.takes_case(&names[k]))
        .collect();
    let before = ticked.clone();
    if crate::check_ui::ScopePicker::new("clearances-scope", &r.model.line)
        .route_of(&r.model, crate::check_ui::Others::LeftOut)
        .wires(&mut scope, false)
        .cases(crate::check_ui::Cases::Many(&names, &mut ticked))
        .ui(ui)
    {
        if ticked != before {
            r.clearances.check.cases = if ticked.len() == names.len() {
                Vec::new()
            } else {
                ticked.iter().map(|&k| names[k].clone()).collect()
            };
        }
        scope.write_check(&mut r.clearances.check);
        let saved = r
            .clearances
            .save_check()
            .and_then(|()| r.model.store_libraries().map(|_| ()));
        if let Err(e) = saved {
            r.status = Some((format!("rule file not saved: {e}"), true));
        }
    }
    crate::check_ui::Scope::remember(&ctx, "clearances-scope", &r.clearances.check, scope);
    {
        let states = clearance_states(r);
        let rules: Vec<String> = states.iter().fold(Vec::new(), |mut v, s| {
            if !v.contains(&s.name) {
                v.push(s.name.clone());
            }
            v
        });
        ui.label(
            egui::RichText::new(format!(
                "Run checks {} weather case(s) of the rules ({}) at {} wind position(s)",
                rules.len(),
                rules.join(", "),
                states.len()
            ))
            .small()
            .weak(),
        );
    }
    ui.separator();
    guide = guide.or(crate::check_ui::section_help(
        ui,
        3,
        "Rules",
        Some("clearances-rules"),
        Some((
            "The rule file checked and its rules; click a rule to edit it below.",
            crate::rule_editor::RULES_HELP,
        )),
    ));
    let c = &mut r.clearances;
    let name = |p: &std::path::Path| {
        p.file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
    };
    // The rule file checked: named, with its number of rules (usability
    // pass 2026-10-27: the results come next, the rule editor after them).
    let mut chosen = c.chosen;
    let mut add = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Rule file");
        egui::ComboBox::from_id_salt("rule-file")
            .selected_text(
                chosen
                    .and_then(|k| c.files.get(k))
                    .map_or("choose rules…".into(), |p| name(p)),
            )
            .width(200.0)
            .show_ui(ui, |ui| {
                for (k, p) in c.files.iter().enumerate() {
                    ui.selectable_value(&mut chosen, Some(k), name(p))
                        .on_hover_text(p.display().to_string());
                }
            })
            .response
            .on_hover_text(
                "The rule file checked: its rules, wind and scope are what Run checks (several \
                 may be kept; another one changes the results)",
            );
        if let Some(Ok(rules)) = &c.rules {
            ui.label(egui::RichText::new(format!("{} rules", rules.len())).weak());
        }
        add = ui
            .small_button("Add…")
            .on_hover_text("Another clearance rule file (.ohlr) kept in the project")
            .clicked();
    });
    if chosen != c.chosen
        && let Some(k) = chosen
    {
        c.choose(k);
    }
    if let Some(Err(e)) = &c.rules {
        crate::menu::error_label(ui, e);
    }
    if add {
        add_rule_file(r);
    }
    crate::rule_editor::ui(ui, r);
    ui.separator();
    // The wind positions: the model, folded (check pages' guidelines).
    // The largest pressure of the rules' cases.
    let full = clearance_states(r)
        .iter()
        .map(|s| s.full)
        .fold(0.0, f64::max);
    let mut wind = r.clearances.wind;
    let rules = match &r.clearances.rules {
        Some(Ok(rules)) => Some(rules.clone()),
        _ => None,
    };
    let model = crate::check_ui::model_section(ui, WINDOW, 4, |ui| {
        let mut anchor = None;
        ui.horizontal(|ui| {
            anchor = crate::check_help::heading(ui, "Wind", "clearances-wind");
            crate::check_help::question_both(
                ui,
                "Swing arc here: the wires against each other, swung together by one wind.",
                WIRE_ARC_HELP,
            );
        });
        let changed = ui
            .horizontal_top(|ui| {
                let changed = ui
                    .vertical(|ui| {
                        let changed = crate::check_help::wind_choice_with(
                            ui, WINDOW, &mut wind, true, full, true, true, false,
                        );
                        // Not on the safe side, or not checked here: said
                        // before Run (and in the results).
                        for w in wind_warnings(rules.as_deref(), &wind) {
                            crate::check_help::told_here(ui, ("wind-choice", w), w);
                        }
                        changed
                    })
                    .inner;
                let n = if wind.stepped {
                    (full / wind.step.max(1.0)).ceil() as usize
                } else {
                    0
                };
                crate::check_help::wind_positions(ui, wind.arc, n);
                changed
            })
            .inner;
        (changed, anchor)
    });
    let (changed, anchor) = model.unwrap_or((false, None));
    guide = guide.or(anchor);
    if let Some(a) = guide {
        open_wire_guide(r, a);
    }
    if changed {
        r.clearances.wind = wind;
        let saved = r
            .clearances
            .save_check()
            .and_then(|()| r.model.store_libraries().map(|_| ()));
        if let Err(e) = saved {
            r.status = Some((format!("rule file not saved: {e}"), true));
        }
    }
    false
}

/// The Clearances window's result rows: one per finding (with the
/// spans' structures of `line` for the CSV).
fn clearance_rows(
    rep: &crate::clearance::Report,
    line: &ohl_line::Line,
) -> Vec<crate::check_ui::Row> {
    rep.findings
        .iter()
        .map(|f| {
            use crate::check_ui::Cell;
            let wire = match &f.wire {
                crate::selection::Selection::Span { section, span } => Cell::span(section, *span),
                _ => Cell::text(f.wire_words()),
            };
            let d = ohl_clearance::written::decimals(f.distance, f.required, 2);
            let (required, found) = match f.band {
                Some(b) => (
                    Cell::sorted(format!("b {b:.2} in plan"), b),
                    Cell::sorted(
                        ohl_clearance::zone::screen_text(b, f.at, f.target),
                        f.distance,
                    ),
                ),
                None => (
                    Cell::num(Some(f.required), d),
                    Cell::num(Some(f.distance), d),
                ),
            };
            crate::check_ui::Row::new(
                vec![
                    wire,
                    Cell::text(f.other_words().unwrap_or_else(|| "-".into())),
                    Cell::text(&f.rule),
                    Cell::text(f.measure),
                    required,
                    found.bad(true),
                    // Found less required, as the vertical and
                    // radial windows show it.
                    Cell::sorted(
                        format!("{:+.d$}", f.distance - f.required),
                        f.distance - f.required,
                    )
                    .bad(true),
                    Cell::text(&f.case),
                    Cell::sorted(f.positions.to_string(), f.positions as f64),
                ],
                true,
            )
            .export(crate::check_ui::structures_of(line, &f.wire))
            .export(
                f.other
                    .as_ref()
                    .map(|o| crate::check_ui::structures_of(line, o))
                    .unwrap_or_default(),
            )
        })
        .chain(crate::check_ui::not_checked_rows(
            &rep.not_checked,
            line,
            |span, rule, why| {
                use crate::check_ui::Cell;
                let none = || Cell::num(None, 2);
                vec![
                    span,
                    Cell::text("-"),
                    rule,
                    Cell::text("-"),
                    none(),
                    none(),
                    none(),
                    // (A long text: in the last column but one, so that
                    // the distances stay in view.)
                    why,
                    none(),
                ]
            },
        ))
        .collect()
}

/// The Clearances window's Results tab: the verdict, the findings of the
/// case shown in the shared table (a click selects the wire, draws the
/// case and goes there), the rules' lowest clearances and the notes
/// folded under it.
fn clearance_results(ui: &mut egui::Ui, r: &mut Ready) {
    if let Some(a) = crate::check_help::heading(ui, "Results", "clearances-results") {
        open_wire_guide(r, a);
    }
    let c = &mut r.clearances;
    let mut go: Option<crate::clearance::Finding> = None;
    // A span clicked that was not checked.
    let mut without: Option<ohl_clearance::not_checked::SpanWithout> = None;
    match &c.report {
        Some(Err(e)) => {
            crate::menu::error_label(ui, e);
        }
        Some(Ok(rep)) => {
            let n = rep.findings.len();
            let incomplete = !rep.not_all_checked.is_empty();
            let text = match rep.findings.first() {
                Some(f) => {
                    let d = ohl_clearance::written::decimals(f.distance, f.required, 2);
                    format!(
                        "✖ {n} violation{} in {} — worst {} {:.d$} m of {:.d$} m: {} ({}, {}){}",
                        if n == 1 { "" } else { "s" },
                        rep.cases_words(),
                        f.measure,
                        f.distance,
                        f.required,
                        f.wire_words(),
                        f.rule,
                        f.case,
                        if incomplete { ". NOT ALL CHECKED" } else { "" }
                    )
                }
                // Never passing on what was not checked (2026-11-23).
                None if incomplete => format!(
                    "NOT ALL CHECKED — no violation among what was checked in {}",
                    rep.cases_words()
                ),
                None if rep.rules.is_empty() => format!(
                    "Nothing within reach of the rules in {}: no distance compared",
                    rep.cases_words()
                ),
                None => format!("✔ Every rule met in {}", rep.cases_words()),
            };
            let said: Vec<&String> = rep.not_all_checked.iter().chain(&rep.notes).collect();
            // (No distance within reach of a rule: none was compared.)
            let found = crate::check_ui::Found::of(n > 0 || incomplete, !rep.rules.is_empty());
            if crate::check_ui::verdict(ui, found, &text, n > 0, &said) {
                go = rep.findings.first().cloned();
            }
            // The ground measured to (2026-12-07).
            crate::check_ground::show(ui, &rep.notes);
            // An offline working set's neighbours: visible, not folded.
            crate::field_common::neighbours_ui(ui, "clearances-neighbours", &rep.neighbours);
            // Built once per report, not every frame.
            let key = (c.generation, rep.findings.len());
            let line = &r.model.line;
            let rows = c.rows.get_or_build(key, || clearance_rows(rep, line));
            let notes: Vec<String> = rep
                .rules
                .iter()
                .map(|(rule, text)| format!("{rule}: {text}"))
                .chain(rep.notes.iter().cloned())
                .chain(std::iter::once(SURFACE_NOTE.to_owned()))
                .collect();
            // What was assumed and each rule's lowest, folded above the
            // table; what is not complete and the red ones in sight.
            let id = "clearances-findings";
            let others: Vec<String> = (notes.iter())
                .filter(|n| !crate::check_ground::is_ground_line(n))
                .filter(|n| !rep.not_all_checked.contains(n))
                .cloned()
                .collect();
            crate::check_ui::not_checked_in_sight(ui, id, &rep.not_all_checked, &others);
            crate::check_ui::rest_fold(ui, id, &notes);
            let clicked = crate::check_ui::ResultTable::new(
                "clearances-findings",
                vec![
                    crate::check_ui::Col::text("Wire"),
                    crate::check_ui::Col::text("Other wire"),
                    crate::check_ui::Col::text("Rule"),
                    crate::check_ui::Col::text("Measure"),
                    crate::check_ui::Col::num("Required [m]"),
                    crate::check_ui::Col::num("Found [m]")
                        .tip("The lowest clearance found, to the conductor's surface"),
                    crate::check_ui::Col::num("Margin [m]").tip("Found less required"),
                    crate::check_ui::Col::text("Case")
                        .tip("The weather case and wind position (or case pair) that governs"),
                    crate::check_ui::Col::num("Count")
                        .tip("How many wind positions and case pairs are below the rule"),
                ],
            )
            .rows_kept(rows)
            .group_by(&[2, 0, 3, 7])
            .span_structures(0)
            .other_span_structures(1)
            .csv("wire-clearances.csv")
            .ui(ui);
            if let Some(k) = clicked {
                go = rep.findings.get(k).cloned();
                if go.is_none() {
                    without = rep
                        .not_checked
                        .rows()
                        .get(k - n)
                        .and_then(|r| r.span)
                        .cloned();
                }
            }
        }
        None if c.running() => {
            ui.label("checking…");
        }
        None => {
            ui.label(
                egui::RichText::new(
                    "Not checked yet: Run (below) checks the wires against these rules in every \
                     weather case of the rules.",
                )
                .weak(),
            );
        }
    }
    if let Some(s) = without {
        r.select(crate::check_ui::selection_of(&s));
        if let Some(cam) = r.view3d.camera.as_mut() {
            cam.target = s.at;
        }
        r.plan.centre_on(s.at);
    }
    if let Some(f) = go {
        r.select(f.wire.clone());
        let state = match &r.clearances.report {
            Some(Ok(rep)) => rep.states.get(f.state).cloned(),
            _ => None,
        };
        if let Some(state) = state {
            r.show_clearance_finding(&f, &state);
        }
        if let Some(cam) = r.view3d.camera.as_mut() {
            cam.target = f.at;
            cam.distance = cam.distance.min(80.0);
        }
        r.plan.centre_on(f.at);
    }
}

/// Copies the weather case groups' wind study columns into the
/// structures' local `wind_study` (decided 2026-11-04: "make the wind study
/// local"): the groups' least pressure and cases into the Internal
/// clearances check where it gives none (its rule file saved), then one
/// command (undone as one); what was done in the status.
pub(crate) fn convert_group_study(r: &mut Ready, study: &crate::internal_clearances::GroupStudy) {
    match study.command(&r.model.line) {
        Ok(Some((what, command))) => {
            let said = what.clone();
            // The check's settings first (kept in the project's rule
            // file), so that one Undo takes the structures' values back.
            if r.internal_clearances.take_group_study(study) {
                r.internal_clearances.save(&mut r.model);
            }
            if !r.perform(crate::edit::Action::Command { what, command }) {
                return;
            }
            let mut text = said;
            for n in &study.notes {
                text.push_str("; ");
                text.push_str(n);
            }
            r.status = Some((text, false));
        }
        Ok(None) => {
            r.status = Some((
                "the structures already give the groups' wind study: nothing to copy".into(),
                false,
            ));
        }
        Err(e) => r.status = Some((e, true)),
    }
}

#[cfg(test)]
mod guide_tests {
    use super::*;

    /// Every section the Clearances window's **user guide ↗** buttons
    /// open is a heading of its own page, Wire clearances (2026-11-12;
    /// mdBook's anchors: lower case, spaces as `-`, punctuation dropped).
    #[test]
    fn the_window_links_to_its_own_page() {
        assert_eq!(WIRE_GUIDE, "user-guide/wire-clearances");
        let text = std::fs::read_to_string(
            crate::tests::root().join("docs/user-guide/wire-clearances.md"),
        )
        .unwrap();
        let anchors: Vec<String> = text
            .lines()
            .filter_map(|l| l.strip_prefix('#'))
            .map(|h| {
                h.trim_start_matches('#')
                    .trim()
                    .to_lowercase()
                    .chars()
                    .filter_map(|c| match c {
                        ' ' => Some('-'),
                        c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        for a in [
            "clearances-what-it-checks",
            "clearances-scope",
            "clearances-rules",
            "clearances-wind",
            "clearances-results",
            "anything else",
        ] {
            let s = wire_guide(a);
            assert!(
                anchors.iter().any(|x| x == s),
                "{a}: {s} not in {anchors:?}"
            );
        }
    }

    /// The wind's notes (2026-11-12): the jumpers on the swing arc without
    /// a margin and without steps, the ground and points not on the arc
    /// here; none without the arc.
    #[test]
    fn the_wind_says_what_is_not_on_the_safe_side() {
        let rules = ohl_clearance::RuleSet::parse(
            "[[rule]]\nname = \"pp\"\ntarget = \"same_line\"\nradial = \"3 m\"\n\n\
             [[rule]]\nname = \"g\"\ntarget = \"ground\"\nvertical = \"7 m\"",
        )
        .unwrap()
        .rules;
        let none = ohl_clearance::positions::BandMargins {
            span: 0.15,
            jumper: 0.0,
        };
        let notes = crate::clearance::safe_side_notes(&rules, Some(none), false);
        assert_eq!(
            notes,
            vec![
                ohl_clearance::zone::JUMPER_BAND_NOTE,
                crate::clearance::ARC_GROUND_NOTE
            ]
        );
        // The steps, or a jumper margin: the jumpers are covered.
        let stepped = crate::clearance::safe_side_notes(&rules, Some(none), true);
        assert_eq!(stepped, vec![crate::clearance::ARC_GROUND_NOTE]);
        let margin = ohl_clearance::positions::BandMargins {
            jumper: 0.3,
            ..none
        };
        let with = crate::clearance::safe_side_notes(&rules[..1], Some(margin), false);
        assert!(with.is_empty());
        assert!(crate::clearance::safe_side_notes(&rules, None, false).is_empty());
        // A case pair: said once the wind is swung or stepped.
        let pairs = ohl_clearance::RuleSet::parse(
            "[[rule]]\nname = \"p\"\ntarget = \"same_line\"\nradial = \"3 m\"\n\
             wires = \"sections\"\ncase_pairs = [[\"ice\", \"hot\"]]",
        )
        .unwrap()
        .rules;
        assert_eq!(
            crate::clearance::safe_side_notes(&pairs, None, true),
            vec![crate::clearance::CASE_PAIRS_NOTE]
        );
        assert!(crate::clearance::safe_side_notes(&pairs, None, false).is_empty());
    }
}
