// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **A tool's click in a 3D view on ground not made yet** (2026-12-21: a
//! click from high over a country made the pieces of the ground under
//! 20 km of its ray on the window's thread, seconds in one frame). Ground
//! made in pieces is made where it is asked for: where the click's ray
//! crosses only pieces that are there, or the tool wants none, the click
//! is used at once; else the pieces are made on a thread of their own and
//! the click is used when they are there, on the point it would have found
//! at once (the same code on the same ground, to the bit). Meanwhile the
//! view says so; Escape gives the click up, a newer click replaces it,
//! another tool or a change of the line drops it.
//!
//! **Where the project's ground does not reach under the click** no point
//! is made up (2026-12-21): a measuring tool and a note take none and say
//! so; a tool that places something there (a structure, a corner of an area
//! of LiDAR points) takes the height of what the view looks at, and says
//! it. Without any ground in the project: that height, as always. (An
//! alignment point's window takes the click's E and N only: it offers the
//! height of the ground there, and none where there is none, 2026-12-31.)

use super::*;
use crate::edit::GroundRay;
use crate::selection::Use;
use crate::tools::Tool;

/// How long after a click its wait is said, s (most are there before).
const SAID_AFTER: f64 = 0.15;

/// A click waiting for its ground.
pub struct Waiting {
    /// The tool held, the line's version and the ground it was made on.
    tool: Tool,
    line: u64,
    ground: std::sync::Arc<ohl_terrain::Terrain>,
    /// What was clicked, and the kept measurement or note there.
    used: Use,
    annotation: Option<String>,
    ray: GroundRay,
    /// Where (window points) and since when.
    at: egui::Pos2,
    since: std::time::Instant,
    piece: Piece,
}

type Piece = crate::off_thread::Piece<(), Result<Option<[f64; 3]>, String>>;

impl Tool {
    /// Whether a click of this tool on `target` uses the ground under it
    /// ([`Ready::use_tool`]): where the object clicked says it all, the
    /// ground is not looked for.
    pub(crate) fn wants_ground(self, target: &Selection) -> bool {
        match self {
            Tool::NewAlignment
            | Tool::AddAlignment
            | Tool::EditAlignment
            | Tool::AddStructure
            | Tool::Station
            | Tool::LidarEdit => true,
            Tool::AddPost | Tool::Note => *target == Selection::None,
            t => t.measure().is_some() && *target == Selection::None,
        }
    }

    /// Whether this tool places something where there is no ground too (a
    /// route laid out beyond the ground of the project, an area drawn round
    /// the edge of the LiDAR points): at the height of what the view looks
    /// at, said. The others (measuring, notes) then take no point: what
    /// they give would be a height and a distance to nowhere.
    fn places_without_ground(self) -> bool {
        matches!(
            self,
            Tool::NewAlignment
                | Tool::AddAlignment
                | Tool::EditAlignment
                | Tool::AddStructure
                | Tool::Station
                | Tool::AddPost
                | Tool::LidarEdit
        )
    }
}

impl Ready {
    /// The click `used` of the tool held on what the view found, its ray
    /// `ray`: given back to be used now, with its ground, or kept until
    /// its ground is made ([`waiting_frame`]).
    pub(crate) fn click_on_ground(
        &mut self,
        ctx: &egui::Context,
        mut used: Use,
        annotation: Option<String>,
        ray: GroundRay,
    ) -> Option<(Use, Option<String>)> {
        // (A newer click replaces the one that waits.)
        self.click_waits = None;
        let tool = self.hotbar.tool();
        let wants = tool.wants_ground(&used.target);
        if wants {
            let (at, certain) = self.model.ground_hit_there(&ray);
            if !certain && let Some(ground) = self.model.ground.clone() {
                self.wait_for(ctx, tool, used, annotation, ray, ground);
                return None;
            }
            used.at = at;
            if at.is_none() && self.no_ground_clicked(tool, &mut used, &ray) {
                return None;
            }
        }
        // The ground the tool measures to.
        if tool.measure().is_some() {
            self.model.ensure_check_ground();
            if let Some(ground) =
                crate::measure::ground_missing(&self.model, self.case, tool, &used)
            {
                self.wait_for(ctx, tool, used, annotation, ray, ground);
                return None;
            }
        }
        Some((used, annotation))
    }

    /// The click `used` on no ground, its ray `ray` certain to meet none of
    /// the project's: true where nothing is done with it, said why. A tool
    /// that places something there takes the height of what the view looks
    /// at, said.
    fn no_ground_clicked(&mut self, tool: Tool, used: &mut Use, ray: &GroundRay) -> bool {
        let on_nothing = used.target == Selection::None;
        if self.model.ground.is_none() {
            return false;
        }
        if !tool.places_without_ground() {
            if !on_nothing {
                return false;
            }
            self.status = Some((
                format!(
                    "{}: there is no ground under the click (the project's ground does not \
                     reach there): no point taken — click where the ground is, or on an object",
                    tool.name()
                ),
                true,
            ));
            return true;
        }
        used.at = ray.level();
        if matches!(
            tool,
            Tool::NewAlignment | Tool::AddAlignment | Tool::EditAlignment
        ) {
            return false;
        }
        self.no_ground_said = used.at.filter(|_| on_nothing).map(|p| {
            format!(
                "{}: there is no ground under the click: the point is taken at {:.1} m, the \
                 height of what the view looks at — check where it lies",
                tool.name(),
                p[2]
            )
        });
        if self.no_ground_said.is_some() {
            self.status = None;
        }
        false
    }

    /// Says that the click just used was on no ground, unless the tool said
    /// something else.
    pub(crate) fn say_no_ground(&mut self) {
        if let Some(w) = self.no_ground_said.take()
            && !self.status.as_ref().is_some_and(|s| s.1)
        {
            self.status = Some((w, true));
        }
    }

    fn wait_for(
        &mut self,
        ctx: &egui::Context,
        tool: Tool,
        used: Use,
        annotation: Option<String>,
        ray: GroundRay,
        ground: std::sync::Arc<ohl_terrain::Terrain>,
    ) {
        let at = if self.view3d.captured {
            self.view3d.rect.map(|r| r.center())
        } else {
            ctx.pointer_latest_pos()
        };
        self.click_waits = Some(Waiting {
            piece: self.making(ctx, tool, &used, ray, ground.clone()),
            tool,
            line: self.model.line_version,
            ground,
            used,
            annotation,
            ray,
            at: at.unwrap_or_default(),
            since: std::time::Instant::now(),
        });
    }

    /// The ground of a click made on a thread of its own: the point its
    /// ray meets, and what the tool measures to there.
    fn making(
        &self,
        ctx: &egui::Context,
        tool: Tool,
        used: &Use,
        ray: GroundRay,
        ground: std::sync::Arc<ohl_terrain::Terrain>,
    ) -> Piece {
        let wants = tool.wants_ground(&used.target);
        let measures = crate::measure::GroundAsked::of(&self.model, self.case, tool, used);
        crate::off_thread::Piece::start(ctx, (), move |cancel| {
            let answer = crate::job::on_ground(|| {
                let at = wants
                    .then(|| ray.meets(Some(&ground), &|| cancel.is_set()))
                    .flatten();
                if let Some(m) = measures.filter(|_| !cancel.is_set()) {
                    m.make();
                }
                Ok(at)
            });
            crate::off_thread::dropped(ground);
            (!cancel.is_set()).then_some(answer)
        })
    }

    /// Whether a click waits for its ground (the tests, the benchmarks).
    #[cfg(test)]
    pub(crate) fn click_waits(&self) -> bool {
        self.click_waits.is_some()
    }
}

/// Escape gives up the click that waits for its ground: taken when the
/// frame begins, before it frees the mouse or closes a window.
pub(super) fn escape_gives_up(ctx: &egui::Context, r: &mut Ready) {
    if r.click_waits.is_some()
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        r.click_waits = None;
        r.status = Some(("The click was given up".into(), false));
    }
}

/// Where the wait is said.
pub(super) fn said_id() -> egui::Id {
    egui::Id::new("click waits for its ground")
}

/// The click that waits for its ground, each frame: used when it is there.
pub(super) fn waiting_frame(ctx: &egui::Context, r: &mut Ready) {
    let Some(mut w) = r.click_waits.take() else {
        return;
    };
    // (Another tool taken: the click was the other one's.)
    if w.tool != r.hotbar.tool() {
        return;
    }
    if w.line != r.model.line_version {
        r.status = Some((
            "The line changed while the ground under the click was made: click again".into(),
            true,
        ));
        return;
    }
    let Some(ground) = r.model.ground.clone() else {
        return;
    };
    // Another ground (LiDAR points edited, another surface): found on it.
    // (The same with some of its pieces let go: the same point.)
    if !ground.same_ground(&w.ground) {
        w.piece = r.making(ctx, w.tool, &w.used, w.ray, ground.clone());
        w.ground = ground;
    }
    match w.piece.poll() {
        None => {
            ctx.set_cursor_icon(egui::CursorIcon::Progress);
            let waited = w.since.elapsed().as_secs_f64();
            if waited > SAID_AFTER {
                egui::Area::new(said_id())
                    .order(egui::Order::Foreground)
                    .fixed_pos(w.at + egui::vec2(16.0, 16.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(format!(
                                    "Making the ground under the click… {waited:.0} s (Escape: \
                                     give up)"
                                ));
                            });
                        });
                    });
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            r.click_waits = Some(w);
        }
        Some(Some(Ok(at))) => {
            if w.tool.wants_ground(&w.used.target) {
                w.used.at = at;
                if at.is_none() && r.no_ground_clicked(w.tool, &mut w.used, &w.ray) {
                    ctx.request_repaint();
                    return;
                }
            }
            r.clicked_annotation = w.annotation;
            r.use_tool(w.used);
            r.say_no_ground();
            ctx.request_repaint();
        }
        Some(Some(Err(why))) => r.status = Some((why, true)),
        // (Its thread ended without it: never seen.)
        Some(None) => {
            r.status = Some((
                "The ground under the click could not be made: click again".into(),
                true,
            ));
        }
    }
}
