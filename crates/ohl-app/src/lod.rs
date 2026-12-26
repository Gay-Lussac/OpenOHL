// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Level-of-detail settings of the 3D view: per chunked layer, the render
//! distance, the distances from which levels 1 and 2 are drawn, and what
//! each level keeps (the Level of detail table), the distance up to which
//! member and pole solids are drawn (its own setting), and for a point cloud
//! streamed by node ([`crate::octree`]) the point budget and the error
//! allowed on the screen — remembered per user. Display only:
//! calculations always use the full model.

use std::collections::BTreeMap;

use eframe::egui;
use ohl_render::lod::LodRule;

use crate::scene::Layer;

/// How much longer a line code's dashes are drawn at levels 0, 1 and 2
/// (phases' line codes, sections not solved): a dash of a metre and a
/// half is not seen kilometres away, and a long line has thousands of
/// them per span.
pub const DASH_SCALE: [f64; 3] = [1.0, 4.0, 16.0];

/// A body on a wire (a marker ball) at level 1: a dot this big, px (its
/// shape at level 0; clamps, bare points and jumpers' support clamps are
/// drawn at level 0 only).
pub const BODY_DOT_PX: f32 = 4.0;

/// The network's layers (structures, wires, other cases, project lines)
/// are drawn as an overview, level 3, from here on, m: a span as one
/// straight line in its section's colour and a structure as its mast line,
/// nothing else. A pixel of a 1000 px high view is ~17 m there: the sag of
/// a span and the spacing of a circuit's wires are under one or two.
pub const OVERVIEW_FROM: f64 = 20_000.0;

/// The layers drawn in chunks with levels of detail.
pub const CHUNKED: [Layer; 8] = [
    Layer::Ground,
    Layer::Surfaces,
    Layer::Points,
    Layer::Structures,
    Layer::Wires,
    Layer::OtherCases,
    Layer::OtherLines,
    Layer::Drawings,
];

/// What levels 1 and 2 keep of a layer, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailKind {
    /// A regular grid of this spacing, m (terrain).
    Spacing,
    /// This share of the points, % (LiDAR).
    Percent,
    /// This many points per span, at least 2 (wires).
    PerSpan,
    /// Fixed: level 1 mast, arms and strings, level 2 the mast line.
    Structure,
    /// Lines simplified to this tolerance, m; lines and points smaller
    /// left out (drawings).
    Tolerance,
}

impl DetailKind {
    /// The kind of a chunked layer.
    pub fn of(layer: Layer) -> Self {
        match layer {
            Layer::Ground | Layer::Surfaces => DetailKind::Spacing,
            Layer::Points => DetailKind::Percent,
            Layer::Structures => DetailKind::Structure,
            Layer::Drawings => DetailKind::Tolerance,
            _ => DetailKind::PerSpan,
        }
    }

    /// Unit shown after the values.
    pub fn unit(self) -> &'static str {
        match self {
            DetailKind::Spacing => "m grid",
            DetailKind::Percent => "% of points",
            DetailKind::PerSpan => "points per span",
            DetailKind::Structure => "",
            DetailKind::Tolerance => "m tolerance",
        }
    }

    /// What a level keeps, in words (`level` 0, 1, 2).
    pub fn describe(self, level: usize, value: f64) -> String {
        match (self, level) {
            (DetailKind::Spacing, 0) => "every triangle".into(),
            (DetailKind::Percent, 0) => "every point".into(),
            (DetailKind::PerSpan, 0) => {
                "every point, bundles as subconductors, clamps and bodies to their shape".into()
            }
            (DetailKind::Structure, 0) => {
                "members, arms and strings (solids: up to the solids distance below)".into()
            }
            (DetailKind::Tolerance, 0) => "every vertex and point".into(),
            (DetailKind::Tolerance, _) => format!(
                "lines simplified to {value} m; lines and points smaller than that left out"
            ),
            (DetailKind::Structure, 1) => "shaft, arms and strings".into(),
            (DetailKind::Structure, _) => "shaft line".into(),
            (DetailKind::PerSpan, level) => format!(
                "{value:.0} points per span, one line per bundle, line codes {}× longer{}",
                DASH_SCALE[level.min(2)],
                if level == 1 { ", bodies as dots" } else { "" }
            ),
            (k, _) => format!("{value} {}", k.unit()),
        }
    }
}

/// The network's layers are drawn up to here by default, m: a country
/// seen whole.
pub const NETWORK_SEEN: f64 = 2_000_000.0;

/// Whether `layer` is one of the network's: drawn in tiles as large as
/// their level is coarse, with an overview ([`OVERVIEW_FROM`]).
pub fn of_the_network(layer: Layer) -> bool {
    matches!(
        layer,
        Layer::Structures | Layer::Wires | Layer::OtherCases | Layer::OtherLines
    )
}

/// One row of the table.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LodRow {
    /// Not drawn beyond, m.
    pub render_distance: f64,
    /// Level 1, then level 2, from these distances, m.
    pub from: [f64; 2],
    /// What levels 1 and 2 keep ([`DetailKind`]).
    pub detail: [f64; 2],
}

impl LodRow {
    /// The renderer's rule.
    pub fn rule(&self) -> LodRule {
        LodRule {
            render_distance: self.render_distance,
            from: self.from,
        }
    }

    /// The rule of a layer of the network: the overview from
    /// [`OVERVIEW_FROM`], never before level 2.
    pub fn net_rule(&self) -> ohl_render::pyramid::Rule {
        ohl_render::pyramid::Rule {
            render_distance: self.render_distance,
            from: [self.from[0], self.from[1], self.from[1].max(OVERVIEW_FROM)],
        }
    }

    /// The defaults of a layer: a whole country's network stays in view,
    /// the detail falls with the distance.
    pub fn default_for(layer: Layer) -> Self {
        let (render_distance, from, detail) = match layer {
            Layer::Ground | Layer::Surfaces => (30_000.0, [1_500.0, 5_000.0], [8.0, 32.0]),
            Layer::Points => (3_000.0, [500.0, 1_500.0], [25.0, 5.0]),
            Layer::Structures => (NETWORK_SEEN, [2_000.0, 8_000.0], [0.0, 0.0]),
            // About a pixel's error where each level begins (a pixel of a
            // 1000 px high view is ~0.8 m a kilometre away): a drawing's
            // small details (boundary marks, text drawn as lines) are
            // most of its vertices and under a pixel from a few hundred
            // metres (docs/development/performance.md, "DXF drawings").
            Layer::Drawings => (10_000.0, [300.0, 2_000.0], [0.2, 1.5]),
            _ => (NETWORK_SEEN, [1_500.0, 6_000.0], [16.0, 5.0]),
        };
        Self {
            render_distance,
            from,
            detail,
        }
    }

    /// Whether this is a former default of `layer`: a row saved before
    /// the default changed, given the new default when read.
    fn former_default(layer: Layer, row: &LodRow) -> bool {
        let former: &[LodRow] = match layer {
            // Before 2026-10-22: level 1 from 1 km.
            Layer::Drawings => &[LodRow {
                render_distance: 10_000.0,
                from: [1_000.0, 4_000.0],
                detail: [0.5, 2.0],
            }],
            // Before 2026-12-17: not drawn beyond 50 km (a country's
            // network fitted in the view was empty).
            Layer::Structures => &[LodRow {
                render_distance: 50_000.0,
                from: [2_000.0, 8_000.0],
                detail: [0.0, 0.0],
            }],
            Layer::Wires | Layer::OtherCases | Layer::OtherLines => &[LodRow {
                render_distance: 50_000.0,
                from: [1_500.0, 6_000.0],
                detail: [16.0, 5.0],
            }],
            _ => &[],
        };
        former.contains(row)
    }

    /// Checks the values (distances increasing, details in range).
    pub fn check(&self, layer: Layer) -> Result<(), String> {
        let d = [self.from[0], self.from[1], self.render_distance];
        if !(d.iter().all(|v| v.is_finite() && *v >= 0.0) && d[0] <= d[1]) {
            return Err("distances must be ≥ 0, level 1 before level 2".into());
        }
        let ok = match DetailKind::of(layer) {
            DetailKind::Spacing => self.detail.iter().all(|v| (0.5..=1000.0).contains(v)),
            DetailKind::Percent => self.detail.iter().all(|v| *v > 0.0 && *v <= 100.0),
            DetailKind::PerSpan => self.detail.iter().all(|v| (2.0..=1000.0).contains(v)),
            DetailKind::Structure => true,
            DetailKind::Tolerance => self.detail.iter().all(|v| (0.01..=1000.0).contains(v)),
        };
        if ok {
            Ok(())
        } else {
            Err(format!(
                "detail out of range ({})",
                DetailKind::of(layer).unit()
            ))
        }
    }
}

/// How a point cloud streamed by node is drawn ([`crate::octree`]).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PointBudget {
    /// Points drawn at most (all nodes in view together).
    pub budget: u64,
    /// A node is refined while its points lie farther apart on the
    /// screen than this, px.
    pub max_error: f64,
}

impl Default for PointBudget {
    fn default() -> Self {
        Self {
            budget: DEFAULT_POINT_BUDGET,
            max_error: DEFAULT_MAX_ERROR,
        }
    }
}

/// The height model's budget in the 3D view ([`crate::height_view`]).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeightBudget {
    /// Triangles drawn at most (twice this kept on the GPU).
    pub triangles: u64,
    /// A tile is refined while its error looks larger than this on the
    /// screen, px.
    pub max_error: f64,
}

/// The height model's triangles drawn at most by default: 3 million (48
/// bytes each on the GPU: ~140 MB, twice that kept).
pub const DEFAULT_HEIGHT_TRIANGLES: u64 = 3_000_000;
/// The height model's error allowed on the screen by default, px.
pub const DEFAULT_HEIGHT_ERROR: f64 = 2.0;

impl Default for HeightBudget {
    fn default() -> Self {
        Self {
            triangles: DEFAULT_HEIGHT_TRIANGLES,
            max_error: DEFAULT_HEIGHT_ERROR,
        }
    }
}

impl HeightBudget {
    /// Checks the values: 0.2 to 50 million triangles, 0.2 to 50 px.
    pub fn check(&self) -> Result<(), String> {
        if !(200_000..=50_000_000).contains(&self.triangles) {
            return Err("height model budget: 0.2 to 50 million triangles".into());
        }
        if !(self.max_error.is_finite() && (0.2..=50.0).contains(&self.max_error)) {
            return Err("height model error: 0.2 to 50 px".into());
        }
        Ok(())
    }
}

/// The Level of detail page's section of the manual.
pub const HELP: (&str, &str) = ("user-guide/desktop-app", "the-level-of-detail-page");

/// Points drawn at most by default: 5 million (~100 MB on the GPU, 1.5×
/// that kept; drawn in ~16 ms by an Apple M1 Max, 60 frames a
/// second).
pub const DEFAULT_POINT_BUDGET: u64 = 5_000_000;
/// Error allowed on the screen by default, px.
pub const DEFAULT_MAX_ERROR: f64 = 1.5;

impl PointBudget {
    /// Checks the values: 100 000 to 200 million points, 0.1 to 50 px.
    pub fn check(&self) -> Result<(), String> {
        if !(100_000..=200_000_000).contains(&self.budget) {
            return Err("point budget: 0.1 to 200 million points".into());
        }
        if !(self.max_error.is_finite() && (0.1..=50.0).contains(&self.max_error)) {
            return Err("error on the screen: 0.1 to 50 px".into());
        }
        Ok(())
    }
}

/// Member and pole solids are drawn up to this distance by default, m
/// (docs/development/performance.md, "Member and pole solids").
pub const DEFAULT_SOLIDS_DISTANCE: f64 = 400.0;

/// The solids distance allowed, m (0: no solids).
pub const SOLIDS_RANGE: (f64, f64) = (0.0, 50_000.0);

/// The table: a row per chunked layer, the solids distance and the point
/// budget.
#[derive(Debug, Clone, PartialEq)]
pub struct LodSettings {
    rows: BTreeMap<&'static str, LodRow>,
    /// Members with a library profile and poles at levels 2 and 3 are
    /// drawn as solids in the chunks this close to the eye, m (their lines
    /// as their layer's levels say, at every distance); its own setting,
    /// apart from the structures' level 0.
    pub solids: f64,
    /// The point budget of a cloud streamed by node.
    pub points: PointBudget,
    /// The height model's triangle budget and error allowed.
    pub height: HeightBudget,
}

fn key(layer: Layer) -> &'static str {
    match layer {
        Layer::Ground => "terrain",
        Layer::Surfaces => "surfaces",
        Layer::Points => "lidar",
        Layer::Structures => "structures",
        Layer::Wires => "wires",
        Layer::OtherCases => "other-cases",
        Layer::OtherLines => "other-lines",
        Layer::Drawings => "drawings",
        _ => "other",
    }
}

impl Default for LodSettings {
    fn default() -> Self {
        Self {
            rows: CHUNKED
                .iter()
                .map(|l| (key(*l), LodRow::default_for(*l)))
                .collect(),
            solids: DEFAULT_SOLIDS_DISTANCE,
            points: PointBudget::default(),
            height: HeightBudget::default(),
        }
    }
}

impl LodSettings {
    /// The row of `layer` (its default when not chunked).
    pub fn row(&self, layer: Layer) -> LodRow {
        self.rows
            .get(key(layer))
            .copied()
            .unwrap_or_else(|| LodRow::default_for(layer))
    }

    /// Sets the row of `layer` when it reads; the error otherwise.
    pub fn set(&mut self, layer: Layer, row: LodRow) -> Result<(), String> {
        row.check(layer)?;
        self.rows.insert(key(layer), row);
        Ok(())
    }

    /// The rule of the member and pole solids of a layer: drawn (at its
    /// level 0) to the solids distance, never beyond the layer's render
    /// distance.
    pub fn solids_rule(&self, layer: Layer) -> LodRule {
        LodRule {
            render_distance: self.solids.min(self.row(layer).render_distance),
            from: [f64::INFINITY; 2],
        }
    }

    /// Sets the solids distance when it is in [`SOLIDS_RANGE`]; the error
    /// otherwise.
    pub fn set_solids(&mut self, distance: f64) -> Result<(), String> {
        if !(distance.is_finite() && (SOLIDS_RANGE.0..=SOLIDS_RANGE.1).contains(&distance)) {
            return Err(format!(
                "solids distance: {} to {} m",
                SOLIDS_RANGE.0, SOLIDS_RANGE.1
            ));
        }
        self.solids = distance;
        Ok(())
    }

    /// Saved as JSON (per user, with the window layout).
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        if let Ok(text) = serde_json::to_string(&self.rows) {
            storage.set_string("lod", text);
        }
        storage.set_string("lod-solids", format!("{}", self.solids));
        if let Ok(text) = serde_json::to_string(&self.points) {
            storage.set_string("lod-points", text);
        }
        if let Ok(text) = serde_json::to_string(&self.height) {
            storage.set_string("lod-height", text);
        }
    }

    /// As saved; rows that do not read keep their defaults.
    pub fn load(storage: &dyn eframe::Storage) -> Self {
        let mut s = Self::default();
        let saved: BTreeMap<String, LodRow> = storage
            .get_string("lod")
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        for layer in CHUNKED {
            if let Some(row) = saved.get(key(layer))
                && !LodRow::former_default(layer, row)
            {
                let _ = s.set(layer, *row);
            }
        }
        // Settings saved before the solids distance had one: the default.
        if let Some(d) = storage
            .get_string("lod-solids")
            .and_then(|t| t.trim().parse::<f64>().ok())
        {
            let _ = s.set_solids(d);
        }
        if let Some(p) = storage
            .get_string("lod-points")
            .and_then(|t| serde_json::from_str::<PointBudget>(&t).ok())
            .filter(|p| p.check().is_ok())
        {
            s.points = p;
        }
        if let Some(h) = storage
            .get_string("lod-height")
            .and_then(|t| serde_json::from_str::<HeightBudget>(&t).ok())
            .filter(|h| h.check().is_ok())
        {
            s.height = h;
        }
        s
    }

    /// The Level of detail page: a row per layer, every value typed in;
    /// what was drawn in the last frame next to it; then the point budget
    /// of a cloud streamed by node (`streamed`: what it did in the last
    /// frame). Returns whether anything changed.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        stats: &dyn Fn(Layer) -> Option<ohl_render::lod::PlanStats>,
        streamed: Option<crate::octree::StreamStats>,
    ) -> bool {
        let mut changed = false;
        ui.label(
            egui::RichText::new(
                "Display only: calculations, checks and picking always use the full model. \
                 The 3D view is drawn in 256 m chunks; each chunk at the level its distance \
                 from the eye gives, nothing beyond the render distance. Structures and wires \
                 from 20 km (or level 2, where that begins farther): an overview, each span \
                 one straight line in its colour, each structure its shaft line, line codes \
                 and what is on the wires left out.",
            )
            .small()
            .weak(),
        );
        egui::Grid::new("lod-table")
            .striped(true)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                for h in [
                    "layer",
                    "render distance m",
                    "level 1 from m",
                    "level 2 from m",
                    "level 1 keeps",
                    "level 2 keeps",
                    "drawn (levels 0 / 1 / 2 / overview)",
                ] {
                    ui.label(egui::RichText::new(h).strong());
                }
                ui.end_row();
                for layer in CHUNKED {
                    let mut row = self.row(layer);
                    let kind = DetailKind::of(layer);
                    ui.label(layer.name());
                    let edit = |ui: &mut egui::Ui, v: &mut f64, range: (f64, f64)| {
                        let speed = (*v * 0.01).max(0.1);
                        crate::style::field(
                            ui,
                            egui::DragValue::new(v)
                                .range(range.0..=range.1)
                                .speed(speed),
                        )
                        .changed()
                    };
                    let mut c = false;
                    c |= edit(ui, &mut row.render_distance, (0.0, 1e7));
                    c |= edit(ui, &mut row.from[0], (0.0, 1e7));
                    c |= edit(ui, &mut row.from[1], (0.0, 1e7));
                    for k in 0..2 {
                        if kind == DetailKind::Structure {
                            ui.label(kind.describe(k + 1, 0.0));
                            continue;
                        }
                        let range = match kind {
                            DetailKind::Spacing => (0.5, 1000.0),
                            DetailKind::Percent => (0.1, 100.0),
                            DetailKind::Tolerance => (0.01, 1000.0),
                            _ => (2.0, 1000.0),
                        };
                        ui.horizontal(|ui| {
                            c |= edit(ui, &mut row.detail[k], range);
                            ui.label(egui::RichText::new(kind.unit()).small().weak());
                        })
                        .response
                        .on_hover_text(kind.describe(k + 1, row.detail[k]));
                    }
                    match (layer, streamed, stats(layer)) {
                        (Layer::Points, Some(s), _) => ui.label(format!(
                            "{} of {} nodes, {:.2} M points (budget below)",
                            s.drawn,
                            s.nodes,
                            s.points as f64 / 1e6
                        )),
                        (_, _, Some(s)) => ui.label(format!(
                            "{} / {} / {}{} of {} chunks{}",
                            s.drawn[0],
                            s.drawn[1],
                            s.drawn[2],
                            if of_the_network(layer) {
                                format!(" / {}", s.drawn[3])
                            } else {
                                String::new()
                            },
                            s.chunks,
                            if s.pending > 0 {
                                format!(", {} loading", s.pending)
                            } else {
                                String::new()
                            }
                        )),
                        (_, _, None) => ui.label(egui::RichText::new("not shown").weak()),
                    };
                    ui.end_row();
                    // Level 2 never before level 1.
                    row.from[1] = row.from[1].max(row.from[0]);
                    if c && self.set(layer, row).is_ok() {
                        changed = true;
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.label("Member and pole solids up to");
            let mut d = self.solids;
            let r = ui
                .add(
                    egui::DragValue::new(&mut d)
                        .range(SOLIDS_RANGE.0..=SOLIDS_RANGE.1)
                        .speed((self.solids * 0.01).max(1.0))
                        .suffix(" m"),
                )
                .on_hover_text(
                    "Members with a library profile and poles at levels 2 and 3 are drawn as \
                     solids in the chunks this close to the eye (0: never); their lines as the \
                     Structures row says. Apart from the Structures row's level 0.",
                );
            if r.changed() && d != self.solids && self.set_solids(d).is_ok() {
                changed = true;
            }
        });
        ui.separator();
        changed |= self.points_ui(ui, streamed);
        ui.separator();
        changed |= self.height_ui(ui);
        if ui.button("Defaults").clicked() {
            *self = Self::default();
            changed = true;
        }
        changed
    }

    /// The point budget of a cloud streamed by node: points drawn at most
    /// and the error allowed on the screen; what the last frame did.
    fn points_ui(
        &mut self,
        ui: &mut egui::Ui,
        streamed: Option<crate::octree::StreamStats>,
    ) -> bool {
        ui.label(egui::RichText::new("LiDAR point budget").strong());
        ui.label(
            egui::RichText::new(
                "The project's point cloud (or a COPC file) is read by node: the nodes in \
                 view, the coarsest first, refined where their points lie farther apart on \
                 the screen than the error allowed, the nearest first, until the budget is \
                 drawn. The LiDAR row's render distance applies; its levels do not. Points \
                 shown near the camera (the LiDAR settings) thin every node further.",
            )
            .small()
            .weak(),
        );
        let mut p = self.points;
        let mut millions = p.budget as f64 / 1e6;
        let mut c = false;
        egui::Grid::new("lod-points")
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ui.label("points drawn at most");
                c |= ui
                    .add(
                        egui::DragValue::new(&mut millions)
                            .range(0.1..=200.0)
                            .speed(0.1)
                            .max_decimals(1)
                            .suffix(" million"),
                    )
                    .on_hover_text("About 20 bytes of GPU memory per point; 1.5 × this is kept")
                    .changed();
                ui.end_row();
                ui.label("error on the screen");
                c |= ui
                    .add(
                        egui::DragValue::new(&mut p.max_error)
                            .range(0.1..=50.0)
                            .speed(0.05)
                            .max_decimals(2)
                            .suffix(" px"),
                    )
                    .on_hover_text("Smaller: finer nodes (more points) for the same view")
                    .changed();
                ui.end_row();
            });
        match streamed {
            Some(s) => {
                ui.label(format!(
                    "{} of {} nodes drawn, {:.2} M points ({:.2} M wanted{}); {} nodes, \
                     {:.2} M points on the GPU{}",
                    s.drawn,
                    s.nodes,
                    s.points as f64 / 1e6,
                    s.wanted as f64 / 1e6,
                    match (s.memory, s.capped) {
                        (Some(_), _) => ", the memory for the ground and the points reached",
                        (None, true) => ", budget reached",
                        _ => "",
                    },
                    s.cached.0,
                    s.cached.1 as f64 / 1e6,
                    if s.pending > 0 {
                        format!(", {} loading", s.pending)
                    } else {
                        String::new()
                    }
                ));
                if let Some(n) = s.memory {
                    ui.colored_label(ui.visuals().warn_fg_color, crate::memory_limit::coarser(n));
                }
            }
            None => {
                ui.label(egui::RichText::new("no point cloud streamed").weak());
            }
        }
        p.budget = (millions * 1e6).round() as u64;
        if c && p.check().is_ok() && p != self.points {
            self.points = p;
            return true;
        }
        false
    }

    /// The height model's budget: triangles drawn at most and the error
    /// allowed on the screen.
    fn height_ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label(egui::RichText::new("Height model budget").strong());
        ui.label(
            egui::RichText::new(
                "The height model (a background) is drawn by tiles: the coarsest first, the \
                 tile whose error looks largest on the screen refined first, while it looks \
                 larger than the error allowed and the triangles stay within the budget. \
                 Display only: no computed value reads it.",
            )
            .small()
            .weak(),
        );
        let mut h = self.height;
        let mut millions = h.triangles as f64 / 1e6;
        let mut c = false;
        egui::Grid::new("lod-height")
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ui.label("triangles drawn at most");
                c |= ui
                    .add(
                        egui::DragValue::new(&mut millions)
                            .range(0.2..=50.0)
                            .speed(0.1)
                            .max_decimals(1)
                            .suffix(" million"),
                    )
                    .on_hover_text("48 bytes of GPU memory per triangle; twice this is kept")
                    .changed();
                ui.end_row();
                ui.label("error on the screen");
                c |= ui
                    .add(
                        egui::DragValue::new(&mut h.max_error)
                            .range(0.2..=50.0)
                            .speed(0.05)
                            .max_decimals(2)
                            .suffix(" px"),
                    )
                    .on_hover_text("Smaller: finer tiles (more triangles) for the same view")
                    .changed();
                ui.end_row();
            });
        h.triangles = (millions * 1e6).round() as u64;
        if c && h.check().is_ok() && h != self.height {
            self.height = h;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_check_and_default() {
        let s = LodSettings::default();
        for layer in CHUNKED {
            s.row(layer).check(layer).unwrap();
        }
        let mut s = s;
        let mut bad = s.row(Layer::Points);
        bad.detail = [0.0, 5.0];
        assert!(s.set(Layer::Points, bad).is_err());
        let mut bad = s.row(Layer::Wires);
        bad.from = [2000.0, 1000.0];
        assert!(s.set(Layer::Wires, bad).is_err());
        let mut good = s.row(Layer::Ground);
        good.detail = [4.0, 16.0];
        s.set(Layer::Ground, good).unwrap();
        assert_eq!(s.row(Layer::Ground).detail, [4.0, 16.0]);
        s.points.check().unwrap();
        let tiny = PointBudget {
            budget: 10,
            ..s.points
        };
        assert!(tiny.check().is_err());
    }

    /// Rows saved with a former default read as the new default; rows
    /// of the user's own are kept.
    #[test]
    fn former_defaults_give_way_to_the_new_ones() {
        let old = LodRow {
            render_distance: 10_000.0,
            from: [1_000.0, 4_000.0],
            detail: [0.5, 2.0],
        };
        let mut m = Memory::default();
        let mut rows: BTreeMap<String, LodRow> = BTreeMap::new();
        rows.insert("drawings".into(), old);
        m.0.insert("lod".into(), serde_json::to_string(&rows).unwrap());
        let s = LodSettings::load(&m);
        assert_eq!(s.row(Layer::Drawings), LodRow::default_for(Layer::Drawings));
        let own = LodRow {
            from: [1_000.0, 5_000.0],
            ..old
        };
        rows.insert("drawings".into(), own);
        m.0.insert("lod".into(), serde_json::to_string(&rows).unwrap());
        assert_eq!(LodSettings::load(&m).row(Layer::Drawings), own);
    }

    /// A storage in memory.
    #[derive(Default)]
    struct Memory(BTreeMap<String, String>);

    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    /// The solids distance: its default, saved and read again, its own
    /// rule (capped by the layer's render distance), settings saved before
    /// it existed read with the default, values out of range refused.
    #[test]
    fn the_solids_distance_is_its_own_setting() {
        let mut s = LodSettings::default();
        assert_eq!(s.solids, DEFAULT_SOLIDS_DISTANCE);
        // Apart from the structures' level 0 (2 km).
        assert!(s.solids < s.row(Layer::Structures).from[0]);
        let rule = s.solids_rule(Layer::Structures);
        assert_eq!(rule.level(DEFAULT_SOLIDS_DISTANCE - 1.0), Some(0));
        assert_eq!(rule.level(DEFAULT_SOLIDS_DISTANCE + 1.0), None);
        s.set_solids(150.0).unwrap();
        assert!(s.set_solids(-1.0).is_err());
        assert!(s.set_solids(f64::NAN).is_err());
        assert_eq!(s.solids, 150.0);
        let mut row = s.row(Layer::Structures);
        row.render_distance = 100.0;
        row.from = [50.0, 80.0];
        s.set(Layer::Structures, row).unwrap();
        assert_eq!(s.solids_rule(Layer::Structures).render_distance, 100.0);
        let mut m = Memory::default();
        s.save(&mut m);
        assert_eq!(LodSettings::load(&m), s);
        // Saved before: the table only.
        m.0.remove("lod-solids");
        assert_eq!(LodSettings::load(&m).solids, DEFAULT_SOLIDS_DISTANCE);
        assert_eq!(LodSettings::load(&m).row(Layer::Structures), row);
        // Not a number, or out of range: the default.
        m.0.insert("lod-solids".into(), "far".into());
        assert_eq!(LodSettings::load(&m).solids, DEFAULT_SOLIDS_DISTANCE);
        m.0.insert("lod-solids".into(), "1e9".into());
        assert_eq!(LodSettings::load(&m).solids, DEFAULT_SOLIDS_DISTANCE);
    }
}
