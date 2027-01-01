// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Checks › Electrical › **Electric field…** (roadmap O18 step 5, decided
//! 2026-10-29; built, in active development, not approved yet): the
//! electric field of the line's voltages ([`ohl_electrical::electric`]) in
//! a weather case — a voltage per circuit (the system's nominal unless
//! given; 0: voltage-free), 3D or 2D, the jumpers, the ground plane's
//! radius, the profiles' height and width, the stations, an optional
//! limit, points from a CSV — and on Run the charges per wire, the
//! profiles plotted (E against the distance from the axis), a table per
//! profile and per point with the limit's margin, the notes; Export CSV.
//! The model's pieces, the levels drawn and the views (the cross-section
//! panels, volumes) in [`views`], as for the magnetic field. Out of date
//! like the other checks when the line or the ground changes. Not yet:
//! isolines from above.
//!
//! The window's inputs are kept in the project, per project line
//! ([`SETTING`]), written when a run starts or the window closes.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use eframe::egui;
use ohl_document::limit;
use ohl_electrical::electric::{self, CircuitVoltage, ElectricField, Settings};
use ohl_electrical::limit::{Judged, Kind, Limited};
use ohl_electrical::magnetic::{self, Model as FieldModel, StationSpec};
use ohl_line::electrical::SystemKind;

#[path = "electric_views.rs"]
pub mod views;

use crate::check_help as help;
use crate::check_ui;
use crate::field_common::{
    self, FieldPage, FieldShared, FieldStart, KeepStep, Spans, Stations, StoredCommon,
    beside_stations,
};
use crate::field_limit::{self, Cells};
use crate::field_overlay::Level;
use crate::field_results::{self, ResultRow, RowAction};
use crate::job::save_csv;
#[cfg(test)]
use crate::magnetic_field::views::VolumeSetup;
use crate::model::Model;
use ohl_session::reports::CheckReport;

/// The answer: the field and the weather case.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The field.
    pub field: ElectricField,
    /// The weather case's name.
    pub case: String,
    /// The page it is of.
    pub page: FieldPage,
    /// The 3D model's charges (for the cross-section panels' cuts).
    pub charges: Option<Arc<electric::Charges3d>>,
    /// The ground plane's radius the run took, m.
    pub radius: f64,
    /// The ground model the run took.
    pub ground_model: electric::GroundModel,
    /// The volumes' surfaces (level, mesh), in their order.
    pub meshes: Vec<(f64, Arc<ohl_electrical::contour::Mesh>)>,
    /// Its places against the limit given (none: no limit).
    pub judged: Option<Judged>,
    /// The points computed and the pieces, for the speed.
    pub work: f64,
    /// The conductor surface gradients of the 2D cross-sections (decided
    /// 2026-11-04: 2D only), when asked.
    pub gradient: Option<ohl_electrical::surface_gradient::SurfaceGradients>,
}

impl Answer {
    /// What is said with the results: the field's notes, then those of the
    /// surface gradients that the field's do not say already (2027-01-01;
    /// before, those stood in grey under the gradients' own table).
    pub(crate) fn notes(&self) -> impl Iterator<Item = &String> {
        let said = &self.field.notes;
        let more = self.gradient.iter().flat_map(|g| &g.notes);
        said.iter().chain(more.filter(|n| !said.contains(n)))
    }
}

impl field_common::RunAnswer for Answer {
    fn work(&self) -> f64 {
        self.work
    }

    fn volumes(&self) -> &[magnetic::FieldVolume] {
        &self.field.volumes
    }
}

/// The results header's method: 2D, or 3D over the ground model the run
/// actually took — the tiled floor or a plane under each point (decided
/// 2026-12-06, the help review: it named the plane's images also after a
/// run on the tiled floor).
pub(crate) fn method_said(model: FieldModel, ground: &electric::GroundModel) -> &'static str {
    match (model, ground) {
        (FieldModel::TwoD, _) => "2D (infinite line charges over level ground)",
        (FieldModel::ThreeD, electric::GroundModel::Tiled(_)) => {
            "3D (the wires as solved, over a tiled conducting floor on the terrain)"
        }
        (FieldModel::ThreeD, electric::GroundModel::Plane) => {
            "3D (the wires as solved, their images in a plane under each point)"
        }
    }
}

/// A duration in words (the magnetic window's).
fn magnetic_duration(s: f64) -> String {
    crate::magnetic_field::views::duration(s)
}

/// The structures' steel for the electric field (decided 2026-10-31): a
/// structure type's members and pole at levels 2 and 3 as placed (each
/// member's radius from its section's solid, else 5 cm), else the
/// structure's own stick drawing (5 cm); the structures with neither
/// (level 1) left out, by id.
pub(crate) fn steel_of(model: &Model) -> (Vec<electric::SteelMember>, Vec<String>) {
    steel_of_these(model, &|_| true)
}

/// [`steel_of`] for the structures `these` says, in the line's order.
pub(crate) fn steel_of_these(
    model: &Model,
    these: &dyn Fn(&ohl_line::Structure) -> bool,
) -> (Vec<electric::SteelMember>, Vec<String>) {
    const DEFAULT_RADIUS: f64 = 0.05;
    let mut steel = Vec::new();
    let mut left_out = Vec::new();
    let versions = model.type_versions();
    for st in model.line.structures.iter().filter(|st| these(st)) {
        let member = |points: Vec<[f64; 3]>, radius: f64| electric::SteelMember {
            structure: st.id.clone(),
            points,
            radius,
        };
        if let Some(b) = crate::scene::drawn_body(&model.bodies, &versions, st).map(|b| b.made()) {
            let at = crate::scene::type_origin(st);
            for (points, radius) in b.placed_steel(at, st.orientation_deg, DEFAULT_RADIUS) {
                steel.push(member(points, radius));
            }
        } else if !st.members.is_empty() {
            for m in &st.members {
                steel.push(member(m.to_vec(), DEFAULT_RADIUS));
            }
        } else {
            left_out.push(st.id.clone());
        }
    }
    (steel, left_out)
}

/// What the steel was counted for: the line's version, the routes worked
/// on.
type SteelKey = (u64, std::collections::BTreeSet<String>);

/// The default levels, kV/m: display only (no limit).
pub fn default_levels() -> Vec<Level> {
    vec![
        Level {
            value: 1.0,
            rgb: [70, 150, 255],
            on: true,
        },
        Level {
            value: 5.0,
            rgb: [255, 170, 40],
            on: true,
        },
        Level {
            value: 10.0,
            rgb: [230, 50, 50],
            on: false,
        },
    ]
}

/// The Electric field window.
pub struct ElectricFieldWindow {
    /// What both field windows have (reached through `Deref` from outside).
    pub common: FieldShared<Answer>,

    /// The voltage between phases given per circuit (by its label), kV;
    /// a circuit not here: its system's nominal.
    voltages: BTreeMap<String, f64>,
    /// The ground plane under a point is fitted over this distance, m.
    ground_radius: f64,
    /// The ground a tiled conducting floor (the default; decided
    /// 2026-10-29), else a plane under each point.
    tiled: bool,
    /// The structures' steel earthed (decided 2026-10-31: off by default).
    steel: bool,
    /// The steel counted, by line version and routes worked on: structures
    /// with members, their members, pieces of steel, structures left out.
    steel_seen: Option<(SteelKey, [usize; 4])>,
    /// The steel made on the window's thread as before 2026-12-21 (tests:
    /// the same run either way).
    #[cfg(test)]
    pub(crate) steel_made_here: bool,
    /// The floor's fine tiles, m.
    tile: f64,
    /// The tiles under the cuts across the line, m (coarser by default;
    /// decided 2026-10-29).
    cut_tile: f64,
    /// The tiles under the volumes, m.
    volume_tile: f64,
    /// The smallest tile under the volumes whose floor fits the memory a
    /// floor may take (worked out with the volumes' estimate; decided
    /// 2026-11-12: no choice that is refused or too large).
    volume_tile_min: f64,
    /// The volumes' floor margin, m (2026-11-01).
    volume_margin: f64,
    /// 3D: the stretches each span is cut into (2026-11-01).
    stretches: usize,
    /// 2D: the conductor surface gradients at the spans' lowest points and
    /// ends too (decided 2026-11-04: "only for the 2D cuts for the noise").
    gradient: bool,
    /// The floors' solves of the last run against their expected time.
    floor_speed: Option<f64>,
    /// The last run's charges (3D) and its ground plane's radius.
    charges: Option<(Arc<electric::Charges3d>, f64, electric::GroundModel, f64)>,
}

impl std::ops::Deref for ElectricFieldWindow {
    type Target = FieldShared<Answer>;

    fn deref(&self) -> &Self::Target {
        &self.common
    }
}

impl std::ops::DerefMut for ElectricFieldWindow {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.common
    }
}

impl Default for ElectricFieldWindow {
    fn default() -> Self {
        let d = Settings::default();
        Self {
            common: FieldShared::new(FieldStart {
                jumpers: d.jumpers,
                height: d.height,
                width: d.width,
                step: d.step,
                levels: default_levels(),
                volume_width: 50.0,
                cut_width: 60.0,
            }),
            voltages: BTreeMap::new(),
            ground_radius: d.ground_radius,
            tiled: true,
            steel: false,
            steel_seen: None,
            #[cfg(test)]
            steel_made_here: false,
            tile: 2.0,
            cut_tile: 8.0,
            volume_tile: 8.0,
            volume_tile_min: 2.0,
            volume_margin: electric::VOLUME_MARGIN,
            stretches: electric::STRETCHES,
            gradient: true,
            floor_speed: None,
            charges: None,
        }
    }
}

/// The project setting holding the window's inputs (per project line:
/// `app.electric_field.<line>`).
pub const SETTING: &str = "app.electric_field";

/// The id of the window's body, tabs and footer.
const WINDOW: &str = "electric-field-window";

/// The window's own page of the user guide (decided 2026-11-12: the
/// field windows reviewed as the vertical clearances were); its headings'
/// **user guide ↗** open its sections.
pub const GUIDE: &str = "user-guide/electric-field";

/// The window's inputs as kept in the project (JSON).
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Stored {
    /// What both field windows keep.
    #[serde(flatten)]
    common: StoredCommon,

    /// kV between phases per circuit label (absent: the nominal).
    voltages: BTreeMap<String, f64>,
    ground_radius: Option<f64>,
    tiled: Option<bool>,
    /// The structures' steel earthed (2026-10-31).
    steel: bool,
    tile: Option<f64>,
    cut_tile: Option<f64>,
    volume_tile: Option<f64>,
    /// The volumes' floor margin, m (2026-11-01).
    volume_margin: Option<f64>,
    /// 3D: the stretches per span (2026-11-01; absent: the default).
    stretches: Option<usize>,
    /// 2D: the surface gradients too (2026-11-04; absent: yes).
    gradient: Option<bool>,
}

/// What the voltages' grid says of a circuit at its system's nominal
/// voltage.
pub const NOMINAL_VOLTAGE_LABEL: &str = "the system's nominal — not on the safe side";

/// Its hover text: the effect and what to do.
pub const NOMINAL_VOLTAGE_HELP: &str = "No highest operating voltage is given for this system and \
     none is typed here: the field is computed at the nominal voltage. The highest operating \
     voltage gives a higher field, in proportion — the result says NOT ON THE SAFE SIDE. Give \
     it in Project › Sections › Electrical systems (max kV), or type the voltage here.";

/// What the grid says of a circuit at its system's highest operating
/// voltage.
pub const HIGHEST_VOLTAGE_LABEL: &str = "the system's highest operating";

impl ElectricFieldWindow {
    /// The inputs as kept in the project.
    fn stored(&mut self, model: &Model) -> Stored {
        Stored {
            common: self.common.stored_common(model),
            voltages: self.voltages.clone(),
            ground_radius: Some(self.ground_radius),
            tiled: Some(self.tiled),
            steel: self.steel,
            tile: Some(self.tile),
            cut_tile: Some(self.cut_tile),
            volume_tile: Some(self.volume_tile),
            volume_margin: Some(self.volume_margin),
            stretches: Some(self.stretches),
            gradient: Some(self.gradient),
        }
    }

    /// Reads the inputs from the project when not read yet for the line
    /// worked on, and writes them into it when they changed — once a run
    /// starts or the window closes, not while a value is dragged or typed.
    /// A project this user cannot change keeps them for the session.
    pub fn keep(&mut self, model: &mut Model, ctx: &egui::Context) {
        match self.common.keep_step(model, ctx, SETTING) {
            KeepStep::Nothing => {}
            KeepStep::Read => self.load(model),
            KeepStep::Write(key) => {
                let stored = self.stored(model);
                self.common
                    .write_inputs(model, key, &stored, "electric field inputs");
            }
        }
    }

    /// Takes the inputs kept in the project for the line worked on; what
    /// is no longer there (a case, a span) falls back to the default.
    fn load(&mut self, model: &Model) {
        let Some((key, st)) = self.common.kept::<Stored>(model, SETTING) else {
            return;
        };
        let st = st.unwrap_or_default();
        self.take(model, st);
        self.common.saved = serde_json::to_string(&self.stored(model))
            .ok()
            .map(|json| (key, json));
    }

    /// Takes inputs kept (in the project or with a saved run).
    fn take(&mut self, model: &Model, st: Stored) {
        self.common.take_common(model, st.common);
        let d = Self::default();
        self.voltages = st.voltages;
        self.ground_radius = st.ground_radius.unwrap_or(d.ground_radius);
        self.tiled = st.tiled.unwrap_or(d.tiled);
        self.steel = st.steel;
        self.tile = st.tile.unwrap_or(d.tile);
        self.cut_tile = st.cut_tile.unwrap_or(d.cut_tile);
        self.volume_tile = st.volume_tile.unwrap_or(d.volume_tile);
        self.volume_margin = st.volume_margin.unwrap_or(d.volume_margin);
        self.stretches = st.stretches.unwrap_or(d.stretches);
        self.gradient = st.gradient.unwrap_or(d.gradient);
    }

    /// The steel counted ([`steel_of`]): structures with members, members,
    /// pieces of steel, structures left out — once per version of the line
    /// and routes worked on. Of the structures of the part worked on
    /// (2026-12-21: on a country every structure's body was made for it
    /// when the window opened, 1.9 s and 1 GB): a count shown, the field
    /// computed at their spans.
    pub(super) fn steel_counts(&mut self, model: &Model) -> [usize; 4] {
        let key = (model.line_version, model.work_routes.clone());
        if let Some((k, c)) = &self.steel_seen
            && *k == key
        {
            return *c;
        }
        let (steel, left_out) = match model.worked_part() {
            Some(part) => {
                let ids: std::collections::HashSet<&str> =
                    part.line.structures.iter().map(|s| s.id.as_str()).collect();
                steel_of_these(model, &|st| ids.contains(st.id.as_str()))
            }
            None => steel_of(model),
        };
        let structures: std::collections::BTreeSet<&str> =
            steel.iter().map(|m| m.structure.as_str()).collect();
        let pieces: usize = steel
            .iter()
            .flat_map(|m| m.points.windows(2))
            .map(|w| {
                let l = ((w[1][0] - w[0][0]).powi(2)
                    + (w[1][1] - w[0][1]).powi(2)
                    + (w[1][2] - w[0][2]).powi(2))
                .sqrt();
                (l / electric::STEEL_PIECE).ceil().max(1.0) as usize
            })
            .sum();
        let c = [structures.len(), steel.len(), pieces, left_out.len()];
        self.steel_seen = Some((key, c));
        c
    }

    /// About how long a floor of `tiles` takes here, s: as measured on
    /// the floors of the last run (as expected before one).
    fn floor_seconds(&self, tiles: usize) -> f64 {
        electric::TiledFloor::seconds(tiles) * self.floor_speed.unwrap_or(1.0)
    }

    /// The ground a tiled floor or a plane under each point (tests).
    #[cfg(test)]
    pub fn set_tiled(&mut self, on: bool) {
        self.tiled = on;
    }

    /// The structures' steel earthed or not (tests).
    #[cfg(test)]
    pub fn set_steel(&mut self, on: bool) {
        self.steel = on;
    }

    /// Gives a circuit's voltage between phases, kV (tests).
    #[cfg(test)]
    pub fn set_voltage(&mut self, circuit: &str, kv: f64) {
        self.voltages.insert(circuit.to_owned(), kv);
    }

    /// A circuit's voltage given, kV (tests).
    #[cfg(test)]
    pub fn voltage_of(&self, circuit: &str) -> Option<f64> {
        self.voltages.get(circuit).copied()
    }

    /// Ticks span `k` only (tests).
    #[cfg(test)]
    pub fn tick_only(&mut self, model: &Model, k: usize) {
        let spans = self.common.spans(model);
        self.common.span_pick.only(model, &spans, k);
        // Its volume ticked too (the tests' volume over one span).
        self.common.span_pick.volume.insert(spans[k].clone());
    }

    /// The quick ground, the plane under each point (tests).
    #[cfg(test)]
    pub fn use_plane_ground(&mut self) {
        self.tiled = false;
    }

    /// The modelling settings of the inputs (decided 2026-11-12: in 4
    /// Model, folded, with the steel and the wire pieces): the profiles'
    /// model, the jumpers, the stretches per span, the ground and its
    /// tiles.
    /// The page computes by the 2D-only method (the profiles, 2D only).
    pub(super) fn two_d_page(&self) -> bool {
        self.common.page == FieldPage::Profiles && self.common.two_d
    }

    pub(super) fn model_inputs_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let page = self.common.page;
        egui::Grid::new("electric-field-model-inputs")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                // The jumpers, the stretches, the ground: the 3D model's.
                if !self.two_d_page() {
                    ui.label("Jumpers");
                    ui.checkbox(&mut self.common.jumpers, "carry their phase's charge")
                        .on_hover_text(
                            "A jumper at a section's end at that section's charge per metre, as \
                             solved in the weather case (3D). Off: all left out — NOT ON THE \
                             SAFE SIDE near the structures: left out is the jumpers' charge, so \
                             their field near a structure (below a jumper, beside the tower) is \
                             missing; what makes it safe is to keep them on (the default). \
                             Jumpers not at a section's end are left out, said",
                        );
                    ui.end_row();
                    // Each span's charge along it (decided 2026-11-01: a
                    // parameter, its sensitivity in the theory).
                    ui.label("Stretches per span");
                    ui.horizontal(|ui| {
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.stretches)
                                .range(1..=128)
                                .speed(0.2),
                        )
                        .on_hover_text(
                            "3D: each span cut into this many stretches along it, each at the \
                             charge of its own cross-section (the charge follows the sag)",
                        );
                        help::explain(ui, "the time hardly changes", STRETCHES_EFFECT);
                    });
                    ui.end_row();
                    ui.label("Ground");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.tiled, true, "tiled floor");
                        ui.radio_value(&mut self.tiled, false, "plane under each point");
                        if self.tiled {
                            if page == FieldPage::Profiles {
                            ui.label("tiles: profiles and points");
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut self.tile)
                                    .range(1.0..=8.0)
                                    .speed(0.1)
                                    .suffix(" m"),
                            )
                            .on_hover_text(
                                "The tiles under the profiles and points: finer, a floor closer to the \
                                 terrain (4 m to 2 m moved the profiles 1–3 %), far longer (1 m about 8 \
                                 times as long)",
                            );
                            }
                            if page == FieldPage::Cuts {
                            ui.label("tiles: cuts");
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut self.cut_tile)
                                    .range(1.0..=32.0)
                                    .speed(0.1)
                                    .suffix(" m"),
                            )
                            .on_hover_text(
                                "The tiles under the cuts: finer, a closer floor, far longer",
                            );
                            }
                            if page == FieldPage::Volumes {
                            ui.label("tiles: volumes");
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut self.volume_tile)
                                    .range(self.volume_tile_min.max(2.0)..=32.0)
                                    .speed(0.1)
                                    .suffix(" m"),
                            )
                            .on_hover_text(format!(
                                "The tiles under the volumes. At least {} m here: a smaller \
                                 tile's floor would not fit the {:.0} GB a floor may take \
                                 (longest volume, its width and reach).",
                                self.volume_tile_min.max(2.0),
                                electric::floor_memory() / 1e9
                            ));
                            ui.label("reaching");
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut self.volume_margin)
                                    .range(20.0..=1000.0)
                                    .speed(1.0)
                                    .suffix(" m"),
                            )
                            .on_hover_text(
                                "How far the floor under a volume reaches beyond it every way",
                            );
                            }
                        } else {
                            ui.label("fitted over ±");
                            crate::style::field(
                                ui,
                                egui::DragValue::new(&mut self.ground_radius)
                                    .range(0.5..=500.0)
                                    .speed(0.5)
                                    .suffix(" m"),
                            )
                            .on_hover_text(
                                "The plane under each point fitted over this distance: short, the \
                                 ground right under the point; long, the slope at large",
                            );
                        }
                    });
                    ui.end_row();
                    ui.label("");
                    if self.tiled {
                        let floor = electric::TiledFloor {
                            fine: self.tile,
                            ..Default::default()
                        };
                        let tiles = floor.tiles(self.common.width);
                        let volume_width = self
                            .common
                            .volume
                            .as_ref()
                            .map_or(self.common.width, |v| v.width);
                        let floors = match self.common.stations {
                            Stations::EverySpan => {
                                let spans = self.common.spans(model);
                                self.common.span_pick.chosen(model, &spans).0.len()
                            }
                            Stations::Beside { .. } => {
                                let spans = self.common.spans(model);
                                2 * self.common.span_pick.chosen(model, &spans).0.len()
                            }
                            Stations::One { .. } => 1,
                        };
                        help::explain(
                            ui,
                            &format!(
                                "≈ {tiles} tiles, {} per floor, {floors} floor(s) for the \
                                 profiles; a cut ≈ {} tiles, {}; a volume over one span ≈ {} \
                                 tiles, {}",
                                magnetic_duration(self.floor_seconds(tiles)),
                                electric::TiledFloor {
                                    fine: self.cut_tile,
                                    coarse: self.cut_tile.max(8.0),
                                    ..Default::default()
                                }
                                .tiles(self.common.width),
                                magnetic_duration(
                                    self.floor_seconds(
                                        electric::TiledFloor {
                                            fine: self.cut_tile,
                                            coarse: self.cut_tile.max(8.0),
                                            ..Default::default()
                                        }
                                        .tiles(self.common.width)
                                    )
                                ),
                                electric::Floor::tiles_under(
                                    400.0,
                                    volume_width,
                                    self.volume_tile,
                                    self.volume_margin
                                ),
                                magnetic_duration(self.floor_seconds(
                                    electric::Floor::tiles_under(
                                        400.0,
                                        volume_width,
                                        self.volume_tile,
                                        self.volume_margin
                                    )
                                )),
                            ),
                            "The terrain as a conducting floor of tiles around each profile, \
                             group of points and cut (decided 2026-10-29: \"keep the tiled \
                             implementation\"). It follows hollows and ridges: on a real line the \
                             plane read the largest field up to 8 % low on bumps and up to 24 % \
                             high in a hollow. From 4 m to 2 m tiles the profiles moved 1–3 %; 1 m \
                             tiles take about 8 times as long. Cuts across the line and volumes on \
                             coarser tiles by default (decided 2026-10-29). Measured against the \
                             exact field on even ground, a volume's floor of 16 m tiles is 9.8 % \
                             off the largest value, of 8 m 2.9 %, of 4 m 0.5 % (some 20 times as \
                             long); 2 m tiles need the floor in parts and gain only with the full \
                             margin (with 50 m beyond: 4 m 1.2 %, 2 m 1.1 % — the margin then the \
                             limit; see the theory). Square tiles of the fine size within 30 m along the line and 10 m \
                             beyond the profiles across, 8 m beyond, to 200 m every way, each \
                             carrying a uniform charge solved so that the floor is at zero \
                             potential. Volumes take a floor of their own tiles along their \
                             whole run and 100 m beyond. The times at the speed of the last run's \
                             floors here (before one: as measured on a laptop). See the theory \
                             page, Electric field.",
                        );
                    } else {
                        help::explain(
                            ui,
                            "Quick; up to 8 % low on bumps: not on the safe side",
                            "The ground under each point a plane fitted over ± this distance, \
                             the charges' images in it: quick (no floor to solve), exact for \
                             level or evenly sloping ground; on a real line it read the largest \
                             field up to 8 % low on bumps (not conservative) and in a hollow up \
                             to 24 % high. A short distance follows the ground right under the point (a bank, \
                             a ditch), a long one the slope at large. See the theory page, \
                             Electric field.",
                        );
                    }
                    ui.end_row();
                }
            });
    }

    /// The conductor surface gradient asked (section 3: what is
    /// computed; 2D only).
    fn gradient_ui(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("electric-field-gradient")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                // The conductor surface gradient (decided 2026-11-04: 2D
                // only, for the noise).
                ui.label("Surface gradient");
                ui.add_enabled_ui(self.common.page != FieldPage::Volumes, |ui| {
                    ui.checkbox(
                        &mut self.gradient,
                        "2D, per span: lowest point and both ends",
                    )
                    .on_hover_text(GRADIENT_EFFECT);
                });
                ui.end_row();
            });
    }

    fn spans_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let spans = self.common.spans(model);
        self.common.spans_ui(ui, "electric-field", model, &spans);
        if self.common.page != FieldPage::Profiles {
            self.sizes_ui(ui, model, &spans);
        }
        if self.common.page != FieldPage::Volumes {
            self.gradient_ui(ui);
        }
    }

    /// The Results list (decided 2026-10-31, validated): every profile, cut
    /// and volume of `a` with its largest value; Plot, Open cut, Show in
    /// 3D.
    fn output_rows(&self, model: &Model, a: &Answer) -> Vec<ResultRow> {
        let mut rows = Vec::new();
        let judged = a.judged.as_ref();
        for (k, p) in a.field.profiles.iter().enumerate() {
            rows.push(ResultRow {
                kind: "Profile",
                place: format!("{}–{} at {:.0} m", p.from, p.to, p.at),
                max: format!("{} kV/m", limit::shown(p.max_kv_m, a.field.limit_kv_m, 3)),
                over: field_limit::over_text(judged, Kind::Profile, k),
                note: format!("at {:.0} m from the axis", p.max_offset),
                button: "Show plot",
                action: RowAction::Plot(k),
                drawn: None,
            });
        }
        for (k, c) in a.field.cuts.iter().enumerate() {
            let (max, note) = field_limit::cut(judged, k, c, "kV/m", 2);
            rows.push(ResultRow {
                kind: "Cut",
                place: format!(
                    "{} at station {:.0} m{} (span {}–{})",
                    c.alignment,
                    // As shown along the alignment (its start station and
                    // equations).
                    model.line.stationing_of(&c.alignment).shown(c.station),
                    if c.angle_point { ", angle point" } else { "" },
                    c.from,
                    c.to
                ),
                max,
                over: field_limit::over_text(judged, Kind::Cut, k),
                note,
                button: "Open cut",
                action: field_results::open_cut(c, self.common.cut_width),
                drawn: Some(k),
            });
        }
        let per = a
            .field
            .volumes
            .first()
            .map_or(1, |v| v.values.surfaces.len().max(1));
        for (k, v) in a.field.volumes.iter().enumerate() {
            let meshes = a
                .meshes
                .iter()
                .skip(k * per)
                .take(per)
                .map(|m| m.1.as_ref());
            let levels: Vec<String> = v
                .values
                .surfaces
                .iter()
                .map(|s| format!("{}", s.0))
                .collect();
            let left: usize = v.values.left_out.iter().sum();
            rows.push(ResultRow {
                kind: "Volume",
                place: match &v.label {
                    Some(l) => format!("{}–{} ({l})", v.from, v.to),
                    None => format!("{}–{}", v.from, v.to),
                },
                max: format!("{} kV/m", levels.join(", ")),
                over: None,
                note: field_limit::volume(
                    judged,
                    if left > 0 {
                        format!("{left} thin piece(s) left out")
                    } else {
                        String::new()
                    },
                ),
                button: "Show in 3D",
                action: match field_results::centre(meshes) {
                    Some(c) => {
                        field_results::look(model, &v.from, &v.to, c, v.values.bounds.path.length())
                    }
                    None => RowAction::None,
                },
                drawn: Some(k),
            });
        }
        rows
    }

    /// Sets the views (tests): the cross-section panels every `cuts` m, the
    /// volumes' step `volume` m (their spans: [`Self::tick_only`]).
    #[cfg(test)]
    pub fn set_views(&mut self, cuts: Option<f64>, volume: Option<f64>) {
        self.common.in_cuts = cuts;
        self.common.volume = volume.map(|step| VolumeSetup {
            step,
            width: self.common.width,
        });
        // A volume asked: the 3D volumes page (2026-11-12: a run makes
        // the page shown).
        if volume.is_some() {
            self.common.page = FieldPage::Volumes;
        } else if self.common.page == FieldPage::Volumes {
            self.common.page = FieldPage::Profiles;
        }
    }

    /// The views (tests): the panels' and the volume's step.
    #[cfg(test)]
    pub fn views(&self) -> (Option<f64>, Option<f64>) {
        (
            self.common.in_cuts,
            self.common.volume.as_ref().map(|v| v.step),
        )
    }

    /// The panels' cuts' values, kV/m (tests).
    #[cfg(test)]
    pub fn panel_values(&self) -> Vec<Arc<ohl_electrical::field_views::CutValues>> {
        self.common
            .panel
            .done
            .iter()
            .map(|c| c.values.clone())
            .collect()
    }

    /// A circuit's voltage between phases: given, else its system's
    /// nominal (none: DC, or no such system).
    fn voltage(&self, model: &Model, c: &ohl_electrical::parameters::CircuitKey) -> Option<f64> {
        self.voltage_used(model, c).map(|v| v.kv)
    }

    /// A circuit's voltage between phases as a run takes it, and where it
    /// comes from (decided 2026-11-11): given here, else its system's
    /// highest operating voltage, else its nominal (none: DC, or no such
    /// system).
    pub fn voltage_used(
        &self,
        model: &Model,
        c: &ohl_electrical::parameters::CircuitKey,
    ) -> Option<ohl_electrical::electric::VoltageUsed> {
        let system = model.line.systems.iter().find(|s| s.id == c.system)?;
        if system.kind == SystemKind::Dc {
            return None;
        }
        Some(ohl_electrical::electric::circuit_voltage(
            system.voltage_kv,
            system.highest_voltage_kv,
            self.voltages.get(&c.label()).copied(),
        ))
    }

    /// The settings as the engine takes them, without the structures'
    /// steel ([`steel_of`]: made by the run, off the window's thread).
    fn settings(&mut self, model: &Model) -> Settings {
        let spans = self.common.spans(model);
        let stations = match &self.common.stations {
            Stations::EverySpan => match self.common.span_pick.chosen(model, &spans) {
                (_, true) => Vec::new(),
                (chosen, false) => chosen
                    .into_iter()
                    .map(|k| StationSpec {
                        from: spans[k].0.clone(),
                        to: spans[k].1.clone(),
                        fraction: None,
                    })
                    .collect(),
            },
            Stations::One { span, fraction } => spans
                .get(*span)
                .map(|(from, to)| StationSpec {
                    from: from.clone(),
                    to: to.clone(),
                    fraction: *fraction,
                })
                .into_iter()
                .collect(),
            Stations::Beside { distance } => {
                let (mut chosen, _) = self.common.span_pick.chosen(model, &spans);
                chosen.sort_unstable();
                beside_stations(model, &spans, &chosen, *distance)
            }
        };
        Settings {
            model: if self.common.two_d {
                FieldModel::TwoD
            } else {
                FieldModel::ThreeD
            },
            voltages: self
                .voltages
                .iter()
                .map(|(c, &kv)| CircuitVoltage {
                    circuit: c.clone(),
                    kv,
                })
                .collect(),
            height: self.common.height,
            width: self.common.width,
            step: self.common.step,
            stations,
            profiles: self.common.page == FieldPage::Profiles,
            // The CSV's points with the profiles; the buildings' places
            // with the cuts (2026-11-12: their page).
            points: {
                let mut v = if self.common.page == FieldPage::Profiles {
                    self.common
                        .points
                        .as_ref()
                        .map(|p| p.1.clone())
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if self.common.page == FieldPage::Cuts
                    && let Some(b) = &self.common.buildings
                {
                    v.extend(b.points());
                }
                v
            },
            limit_kv_m: self.common.limit,
            ground_radius: self.ground_radius,
            ground_model: if self.tiled {
                electric::GroundModel::Tiled(electric::TiledFloor {
                    fine: self.tile,
                    ..Default::default()
                })
            } else {
                electric::GroundModel::Plane
            },
            cut_tile: self.cut_tile,
            volume_tile: self.volume_tile,
            volume_margin: self.volume_margin,
            stretches: self.stretches,
            jumpers: self.common.jumpers,
            piece_length: self.common.piece_length,
            // The cuts asked in the table (decided 2026-10-31: "for the 2D
            // cuts it should be asked at which stations we want one").
            cuts: if self.common.page != FieldPage::Cuts {
                Vec::new()
            } else {
                self.common
                    .span_pick
                    .cut_places(model, &spans)
                    .0
                    .into_iter()
                    .map(|at| magnetic::CutSpec {
                        at,
                        width: self.common.cut_width,
                        above: self.common.cut_above,
                        step: self.common.cut_step,
                        label: None,
                    })
                    .chain(self.common.buildings.iter().flat_map(|b| b.cut_specs()))
                    .collect()
            },
            // A volume: one along each run of spans following each other
            // with Volume ticked (continuous across the line angles).
            volumes: match (&self.common.volume, self.common.page) {
                (Some(v), FieldPage::Volumes) => self
                    .common
                    .span_pick
                    .volume_runs(model, &spans)
                    .into_iter()
                    .map(|((from, to), _)| magnetic::VolumeSpec {
                        from,
                        to,
                        width: v.width,
                        above: crate::magnetic_field::views::ABOVE,
                        step: v.step,
                    })
                    .collect(),
                _ => Vec::new(),
            },
            levels: crate::field_preset::with_levels(
                crate::field_overlay::shown(&self.common.levels)
                    .iter()
                    .map(|l| l.value)
                    .collect(),
                self.common
                    .buildings
                    .as_ref()
                    .map(|b| b.levels_kv_m.as_slice()),
            ),
            steel: Vec::new(),
            steel_left_out: Vec::new(),
            equipment_left_out: Vec::new(),
        }
    }

    /// What a run of `page` is asked ([`FieldShared::asked`]).
    fn asked(&self, model: &Model, page: FieldPage) -> crate::revision::Asked {
        let a = self
            .common
            .asked(model, page)
            .the("the voltages", &self.voltages)
            .the("the structures' steel", &self.steel)
            .the("the stretches per span", &self.stretches)
            .the(
                "the ground model",
                &(self.ground_radius, self.tiled.then_some(self.tile)),
            );
        match page {
            FieldPage::Profiles => a.the("the surface gradients", &self.gradient),
            // (The gradients are taken where the profiles are.)
            FieldPage::Cuts => a.the("the tiles under the cuts", &self.cut_tile).the(
                "the surface gradients",
                &self.gradient.then(|| self.common.places()),
            ),
            FieldPage::Volumes => a.the(
                "the floor under the volumes",
                &(self.volume_tile, self.volume_margin),
            ),
        }
    }

    /// What the last run was computed from that changed since, or was
    /// asked otherwise than its page is set now, in words (`None`:
    /// nothing, or no answer).
    pub fn out_of_date(&self, model: &Model) -> Option<String> {
        let Some(Ok(a)) = &self.common.job.result else {
            return None;
        };
        self.common.out_of_date(model, || self.asked(model, a.page))
    }

    /// Starts a run on the case's solved sections (what is the same in both
    /// field windows: [`FieldShared::prepare`]).
    pub fn start(&mut self, model: &Model, ctx: &egui::Context) {
        if !self.common.begin(model) {
            return;
        }
        // Refused before anything starts when a floor would not fit
        // (decided 2026-11-12), whichever way the run was asked for.
        let spans = self.common.spans(model);
        if let Some(why) = self.memory_block(model, &spans) {
            self.common.job.result = Some(Err(why));
            return;
        }
        // An offline working set's other lines (2026-11-24): solved
        // together with this line after its run, by the network's code.
        let neighbours = crate::offline_neighbours::ElectricNeighbours::of(model);
        let settings = self.settings(model);
        let Some(run) = self
            .common
            .prepare::<ElectricField>(model, neighbours.is_some())
        else {
            return;
        };
        let mut steps = steps_of(&settings);
        // The structures' steel, when earthed: made by the run from a copy
        // of the model (2026-12-21: every structure's body made on the
        // window's thread, 1.9 s on a country), the same steel.
        #[cfg(not(test))]
        let here = false;
        #[cfg(test)]
        let here = self.steel_made_here;
        if self.steel && here {
            give_steel(&mut steps, model);
        }
        let steel_from = (self.steel && !here).then(|| model.shared_copy());
        // The surface gradients of the 2D cross-sections (2026-11-04):
        // the profiles' spans, their lowest points and both ends.
        let gradient_settings =
            (self.common.page != FieldPage::Volumes && self.gradient).then(|| {
                ohl_electrical::surface_gradient::Settings {
                    voltages: settings.voltages.clone(),
                    stations: settings.stations.clone(),
                    ..Default::default()
                }
            });
        let page = self.common.page;
        let asked = self.asked(model, page);
        let job = &mut self.common.job;
        job.start_at(ctx, model.revision(), asked, move || {
            run.plan_steps::<ElectricField>(&steps, usize::from(gradient_settings.is_some()));
            let progress = run.progress.clone();
            if let Some(m) = steel_from {
                progress.set_stage("the structures' steel");
                give_steel(&mut steps, &m);
                crate::off_thread::dropped(m);
            }
            // (`work`: each point sums every piece twice, the charges and
            // their images.)
            let done = run.run(
                &steps,
                settings.jumpers,
                |src| {
                    let Some(gs) = &gradient_settings else {
                        return Ok(None);
                    };
                    progress.next_step("the surface gradients (2D)");
                    ohl_electrical::surface_gradient::run(src, gs).map(Some)
                },
                |line, case, field: &mut ElectricField| {
                    let Some(nb) = &neighbours else {
                        return Vec::new();
                    };
                    progress.set_stage("the export's other lines near, solved together");
                    nb.add(line, case, &settings.voltages, field)
                },
            )?;
            Ok(Answer {
                judged: done.field.judged(),
                field: done.field,
                case: done.case,
                page,
                charges: done.pieces,
                radius: settings.ground_radius,
                ground_model: settings.ground_model,
                meshes: done.meshes,
                work: done.work,
                gradient: done.after,
            })
        });
    }

    /// Gives system `key` its own weather case (tests).
    #[cfg(test)]
    pub fn set_system_case(&mut self, key: &str, case: &str) {
        self.common
            .per_system
            .insert(key.to_owned(), (Some(case.to_owned()), None));
    }

    /// Sets the name a run is saved as (tests).
    #[cfg(test)]
    pub fn set_save_name(&mut self, name: &str) {
        self.common.saving.name = name.to_owned();
    }

    /// The saved run `r` shown: its inputs set, its field and surfaces,
    /// with what changed on the line since it was saved.
    pub fn load_saved(&mut self, r: &CheckReport, model: &Model) -> Result<(), String> {
        let (case, mut field, meshes, with) =
            crate::field_saved::read::<ElectricField>(&r.results)?;
        if let Some(st) = crate::field_saved::inputs::<Stored>(&r.parameters) {
            self.take(model, st);
        }
        if !with && !field.volumes.is_empty() {
            field.notes.push(
                "Saved without its volumes' surfaces (too large): run it again to see them.".into(),
            );
        }
        let ground_model = r
            .results
            .get("ground_model")
            .and_then(|g| serde_json::from_value(g.clone()).ok())
            .unwrap_or(electric::GroundModel::Plane);
        let radius = r
            .results
            .get("radius")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(self.ground_radius);
        let asked = self.asked(model, self.common.page);
        field.judge();
        let answer = Answer {
            judged: field.judged(),
            field,
            case,
            page: self.common.page,
            charges: None,
            radius,
            ground_model,
            meshes,
            work: 0.0,
            gradient: r
                .results
                .get("gradient")
                .and_then(|g| serde_json::from_value(g.clone()).ok()),
        };
        self.charges = None;
        self.common.show_saved(model, r, asked, answer);
        Ok(())
    }

    /// The run shown as report `name` of the performed checks.
    fn check_report(&mut self, model: &Model, name: &str) -> Result<CheckReport, String> {
        crate::revision::refuse_to_save(self.out_of_date(model))?;
        let inputs = self.stored(model);
        let Some(Ok(a)) = &self.common.job.result else {
            return Err("run it first".into());
        };
        let (mut results, triangles) = crate::field_saved::results(&a.case, &a.field, &a.meshes)?;
        results["radius"] = serde_json::json!(a.radius);
        results["ground_model"] =
            serde_json::to_value(a.ground_model).map_err(|e| e.to_string())?;
        if let Some(g) = &a.gradient {
            results["gradient"] = serde_json::to_value(g).map_err(|e| e.to_string())?;
        }
        let largest = a
            .field
            .profiles
            .iter()
            .map(|p| p.max_kv_m)
            .fold(0.0, f64::max);
        let summary = format!(
            "\"{}\": {} profile(s), largest {} kV/m{}; {} cut(s), {} volume(s){}{}{}",
            a.case,
            a.field.profiles.len(),
            limit::shown(largest, a.field.limit_kv_m, 3),
            a.field
                .limit_kv_m
                .map_or(String::new(), |l| format!(" (limit {l} kV/m)")),
            a.field.cuts.len(),
            a.field.volumes.len(),
            if triangles > crate::field_saved::MAX_SAVED_TRIANGLES {
                " (surfaces not saved)"
            } else {
                ""
            },
            field_limit::summary(a.judged.as_ref()),
            crate::field_unsolved::summary(&a.field.notes),
        );
        let summary = summary + &a.gradient.as_ref().map_or(String::new(), without_gradient);
        crate::field_saved::report(
            model,
            (crate::field_saved::ELECTRIC_CHECK_ID, "Electric field"),
            name,
            summary,
            crate::field_saved::parameters(&inputs, self.common.job.stamp.loads_per(model)),
            results,
        )
    }

    /// The window.
    pub fn ui(&mut self, ctx: &egui::Context, model: &Model) {
        let generation = self.common.job.generation;
        self.common.job.poll();
        if !self.common.job.running() {
            // The floors' speed here for the estimates (the time a floor
            // takes on this computer against the one measured).
            if let Some(f) = self.common.progress.take().and_then(|p| p.floor_speed()) {
                self.floor_speed = Some(f);
            }
        }
        if self.common.job.generation != generation {
            // A new answer: its charges for the panels, its speed and its
            // volumes' share for the estimates.
            self.charges = None;
            if let Some(Ok(a)) = &self.common.job.result {
                self.charges = a
                    .charges
                    .clone()
                    .map(|c| (c, a.radius, a.ground_model, self.cut_tile));
            }
            self.common.learn();
        }
        if !self.common.open {
            return;
        }
        let mut open = true;
        let mut run = false;
        let stale = self.out_of_date(model);
        help::window(
            ctx,
            crate::dockable::Panel::ElectricField,
            "Electric field",
            [860.0, 760.0],
            &mut open,
            |ui| {
                let names: Vec<String> = model.cases.iter().map(|c| c.case.name.clone()).collect();
                let circuits = magnetic::circuits(&model.line);
                let why = if names.is_empty() {
                    Some("no weather case in the model".to_owned())
                } else if circuits.is_empty() {
                    Some(
                        "no circuit: assign the systems (Project › Sections › Electrical systems)"
                            .to_owned(),
                    )
                } else if !circuits
                    .iter()
                    .any(|c| self.voltage(model, c).is_some_and(|v| v > 0.0))
                {
                    Some("every circuit voltage-free: give one a voltage (2 Scope)".to_owned())
                } else if let Some(why) = self.common.page_blocker(model) {
                    Some(why)
                } else {
                    let spans = self.common.spans(model);
                    self.memory_block(model, &spans)
                };
                let tab = check_ui::tabs(
                    ui,
                    WINDOW,
                    None,
                    self.common.job.generation,
                    why.is_some() && !self.common.job.running(),
                );
                match tab {
                    check_ui::Tab::Setup => help::body(ui, WINDOW, |ui| {
                        // Three pages (decided 2026-11-12), each with only
                        // what its output needs; Run makes the page shown.
                        field_common::page_ui(ui, &mut self.common.page);
                        ui.separator();
                        let page = self.common.page;
                        if let Some(a) =
                            check_ui::section(ui, 1, "What it computes", Some(page.guide()))
                        {
                            self.common.guide = Some(a);
                        }
                        let (short, long) = what_it_computes(page);
                        help::explain(ui, short, long);
                        ui.horizontal(|ui| match page {
                            FieldPage::Profiles => {
                                crate::field_help::profile(
                                    ui,
                                    crate::field_help::Field::Electric,
                                    self.common.width,
                                    self.common.step,
                                    self.common.height,
                                );
                                crate::field_help::sources(
                                    ui,
                                    crate::field_help::Field::Electric,
                                    self.tiled && !self.common.two_d,
                                );
                            }
                            FieldPage::Cuts => {
                                crate::field_help::cut(ui, self.common.cut_step);
                            }
                            FieldPage::Volumes => {
                                crate::field_help::sources(
                                    ui,
                                    crate::field_help::Field::Electric,
                                    self.tiled,
                                );
                            }
                        });
                        ui.separator();
                        if let Some(a) = check_ui::section(ui, 2, "Scope", Some(page.guide())) {
                            self.common.guide = Some(a);
                        }
                        check_ui::ScopePicker::new(WINDOW, &model.line)
                            .route_of(model, check_ui::Others::LeftOut)
                            .cases(check_ui::Cases::One(&names, &mut self.common.case))
                            .ui(ui);
                        // How the wires are solved (decided 2026-11-01).
                        ui.horizontal(|ui| {
                            ui.label("Wires by");
                            crate::rule_table::calculation_combo(
                                ui,
                                "field-calculation",
                                &mut self.common.calculation,
                            );
                            // Its explanation behind the (?) (decided
                            // 2026-11-12: no grey lines between fields).
                            help::question(ui, field_common::WIRES_BY_HELP);
                        });
                        crate::field_systems::ui(ui, WINDOW, model, &mut self.common.per_system);
                        crate::field_ground::ui(ui, WINDOW, model, &mut self.common.ground_from);
                        self.inputs_ui(ui, model);
                        ui.separator();
                        if let Some(a) =
                            check_ui::section(ui, 3, "What and where", Some(page.guide()))
                        {
                            self.common.guide = Some(a);
                        }
                        match page {
                            FieldPage::Profiles => field_common::profiles_method_ui(
                                ui,
                                &mut self.common.two_d,
                                &PROFILES_3D,
                                &PROFILES_2D,
                                TWO_D_ASSUMES,
                            ),
                            FieldPage::Cuts => field_common::cuts_method_ui(ui, &CUTS_3D),
                            FieldPage::Volumes => {}
                        }
                        self.spans_ui(ui, model);
                        let spans = self.common.spans(model);
                        self.views_ui(ui, model, &spans);
                    }),
                    check_ui::Tab::Results => check_ui::results_area(ui, WINDOW, |ui| {
                        egui::ScrollArea::both()
                            .id_salt("electric-field-results")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.results_ui(ui, model, &stale, &mut run));
                    }),
                }
                help::footer(ui, WINDOW, |ui| {
                    let running = self.common.progress.as_ref().map(|p| {
                        field_common::run_progress(p, self.common.job.elapsed().unwrap_or_default())
                    });
                    let f = check_ui::RunFooter {
                        running,
                        why_not: why.clone(),
                        hover: "Compute the field from the wires as solved in the weather case \
                                chosen",
                        scope: None,
                        info: Some(match self.common.job.took {
                            Some(t) => format!("{} · last run {t:.1?}", self.summary(model)),
                            None => self.summary(model),
                        }),
                        stop: None,
                    };
                    match check_ui::run_footer(ui, f, |_| {}) {
                        check_ui::Action::Run => run = true,
                        check_ui::Action::Stop => {
                            if let Some(p) = &self.common.progress {
                                p.cancel.store(true, Ordering::Relaxed);
                            }
                        }
                        check_ui::Action::None => {}
                    }
                });
            },
        );
        // Closed: its inputs kept in the project (the next frame).
        if self.common.open && !open {
            self.common.commit = true;
        }
        self.common.open = open;
        if run {
            self.start(model, ctx);
        }
    }

    fn inputs_ui(&mut self, ui: &mut egui::Ui, model: &Model) {
        let circuits = magnetic::circuits(&model.line);
        if circuits.is_empty() {
            ui.label(
                egui::RichText::new(
                    "No section carries a system's phase: assign the systems (Project › Electrical \
                     systems) to get circuits.",
                )
                .color(ui.visuals().warn_fg_color),
            );
        }
        egui::Grid::new("electric-field-voltages")
            .striped(true)
            .spacing(help::GRID_SPACING)
            .show(ui, |ui| {
                for h in ["circuit", "system", "voltage between phases", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for c in &circuits {
                    let label = c.label();
                    ui.label(&label);
                    ui.label(&c.system);
                    let used = self.voltage_used(model, c);
                    let Some(mut kv) = used.map(|v| v.kv) else {
                        ui.label(egui::RichText::new("DC: left out").weak())
                            .on_hover_text("A static field with space charge: not computed");
                        ui.label("");
                        ui.end_row();
                        continue;
                    };
                    // What it falls back on when none is typed here.
                    let system = model.line.systems.iter().find(|s| s.id == c.system);
                    let nominal = system.map_or(0.0, |s| s.voltage_kv);
                    let highest = system.and_then(|s| s.highest_voltage_kv);
                    let r = crate::style::field(
                        ui,
                        egui::DragValue::new(&mut kv)
                            .range(0.0..=2000.0)
                            .speed(1.0)
                            .suffix(" kV"),
                    )
                    .on_hover_text(
                        "rms, between phases; each phase at it over √3 to earth at its \
                         system's phase angle (L1 0°, L2 −120°, L3 +120° unless the system gives \
                         others). 0: voltage-free (at earth potential, like the earth wires)",
                    );
                    if r.changed() {
                        self.voltages.insert(label.clone(), kv);
                    }
                    ui.horizontal(|ui| {
                        use ohl_electrical::electric::VoltageSource;
                        let given = self.voltages.contains_key(&label);
                        let source = used.map(|v| v.source);
                        if kv == 0.0 {
                            ui.label(egui::RichText::new("voltage-free").weak());
                        } else if source == Some(VoltageSource::Nominal) {
                            // Said where it is chosen, as in the results.
                            ui.label(
                                egui::RichText::new(NOMINAL_VOLTAGE_LABEL)
                                    .color(ui.visuals().error_fg_color),
                            )
                            .on_hover_text(NOMINAL_VOLTAGE_HELP);
                        } else {
                            ui.label(
                                egui::RichText::new(match source {
                                    Some(VoltageSource::Highest) => HIGHEST_VOLTAGE_LABEL,
                                    _ => "given",
                                })
                                .weak(),
                            );
                        }
                        let (back, to) = match highest {
                            Some(u) => ("highest", format!("highest operating voltage, {u} kV")),
                            None => ("nominal", format!("nominal voltage, {nominal} kV")),
                        };
                        if given
                            && ui
                                .small_button(back)
                                .on_hover_text(format!("Back to the system's {to}"))
                                .clicked()
                        {
                            self.voltages.remove(&label);
                        }
                    });
                    ui.end_row();
                }
            });
        help::explain(
            ui,
            "Default: the system's highest operating voltage, else its nominal — not on the \
             safe side, said; 0 kV: voltage-free.",
            "Each circuit at its system's highest operating voltage where the line gives one \
             (Electrical systems, max kV), else at its nominal, unless a voltage is given here. \
             The NISV guide (BAFU 2007, 8.7.3) asks the highest operating voltage, the largest \
             sag (the weather case) and, on a double circuit built to compensate, one circuit \
             voltage-free. Which governs is yours to choose; no voltage is built in or filled \
             in: the highest operating voltage is your value. A higher voltage raises the \
             field in proportion (10 % more voltage: 10 % more field); the time is the same. \
             The results always say which voltage each circuit was computed at.",
        );
        ui.add_space(4.0);
        egui::Grid::new("electric-field-settings")
            .num_columns(2)
            .spacing([10.0, 4.0])
            .show(ui, |ui| {
                ui.label("Limit [kV/m]");
                ui.horizontal(|ui| {
                    let mut given = self.common.limit.is_some();
                    ui.checkbox(&mut given, "given").on_hover_text(
                        "Your limit, kV/m: the margin at every point. None is built in (an \
                         ordinance's values come from its parameter file)",
                    );
                    if !given {
                        self.common.limit = None;
                    } else {
                        let l = self.common.limit.get_or_insert(5.0);
                        crate::style::field(
                            ui,
                            egui::DragValue::new(l)
                                .range(0.001..=1000.0)
                                .speed(0.01)
                                .suffix(" kV/m"),
                        );
                    }
                });
                ui.end_row();
                if self.common.page == FieldPage::Profiles {
                    ui.label("Points");
                    ui.horizontal(|ui| {
                        if ui
                            .button("Points from CSV…")
                            .on_hover_text(
                                "A CSV file with a header naming x, y and z (elevation) or height \
                             (above the ground), optionally name: e.g. places of sensitive use",
                            )
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("CSV", &["csv", "txt"])
                                .pick_file()
                        {
                            match std::fs::read_to_string(&path)
                                .map_err(|e| e.to_string())
                                .and_then(|t| magnetic::parse_points(&t).map(|p| (t, p)))
                            {
                                Ok((text, p)) => {
                                    let name = path.file_name().map_or(String::new(), |n| {
                                        n.to_string_lossy().into_owned()
                                    });
                                    self.common.points = Some((name, p));
                                    self.common.points_text = Some(text);
                                    self.common.points_error = None;
                                }
                                Err(e) => {
                                    self.common.points_error =
                                        Some(format!("{}: {e}", path.display()))
                                }
                            }
                        }
                        if let Some((name, p)) = &self.common.points {
                            ui.label(format!("{} points from {name}", p.len()));
                            if ui.small_button("Clear").clicked() {
                                self.common.points = None;
                                self.common.points_text = None;
                            }
                        }
                    });
                    ui.end_row();
                }
                if self.common.page == FieldPage::Cuts
                    && crate::field_preset::row(ui, &mut self.common.buildings, true)
                {
                    self.common.commit = true;
                }
            });
        if let Some(e) = &self.common.points_error {
            crate::menu::error_label(ui, e.as_str());
        }
    }

    fn results_ui(
        &mut self,
        ui: &mut egui::Ui,
        model: &Model,
        stale: &Option<String>,
        run: &mut bool,
    ) {
        // The outputs listed first (decided 2026-10-31): a click shows one.
        if let Some(Ok(a)) = &self.common.job.result {
            // Wires missing from the outputs: said before them.
            crate::field_unsolved::first(ui, &a.field.notes);
            if let Some(what) = stale {
                *run |= crate::revision::banner(ui, what, !self.common.job.running());
            }
            // Then what the limit says, and every note before the list: what
            // is over it, what is not checked.
            // (Both from one list: the verdict counts what the headings show.)
            let notes: Vec<String> = a.notes().cloned().collect();
            field_limit::verdict(ui, a.judged.as_ref(), &notes);
            let notes = (notes.iter()).filter(|n| !crate::field_unsolved::is(n));
            crate::field_common::notes_ui(ui, "electric-field-notes", notes);
            let rows = self.output_rows(model, a);
            match field_results::list(ui, "electric-field", &rows, &mut self.common.hidden) {
                Some(RowAction::Plot(k)) => {
                    self.common.shown = k;
                    self.common.reveal = true;
                }
                Some(RowAction::Ask(r)) => self.common.requests.push(r),
                _ => {}
            }
            ui.separator();
        }
        // Save in Performed checks (decided 2026-11-01).
        if matches!(self.common.job.result, Some(Ok(_)))
            && let Some(name) = self.common.saving.ui(ui, model)
        {
            let r = self.check_report(model, &name).map(|report| {
                self.common.apply =
                    Some((format!("saved the electric field {name}"), report.put()));
            });
            self.common.saving.outcome(&name, &r);
        }
        let answer = match &self.common.job.result {
            None => {
                ui.label("Run to compute the field.");
                return;
            }
            Some(Err(e)) => {
                crate::menu::error_label(ui, e.as_str());
                return;
            }
            Some(Ok(a)) => a,
        };
        let m = &answer.field;
        ui.horizontal(|ui| {
            ui.label(format!(
                "In \"{}\"; {}; {} m above the ground{}",
                answer.case,
                method_said(m.model, &answer.ground_model),
                m.height,
                m.limit_kv_m
                    .map_or(String::new(), |l| format!("; limit {l} kV/m"))
            ));
            if ui.button("Export CSV…").clicked() {
                save_csv("electric-field.csv", &electric::csv(m));
            }
        });
        // The 2D-only method's assumptions said with its results.
        if m.model == FieldModel::TwoD && !m.profiles.is_empty() {
            let said = TWO_D_ASSUMES;
            ui.colored_label(help::note_colour(ui, said), said);
        }
        if !m.charges.is_empty() {
            egui::CollapsingHeader::new(format!("Charges per wire ({})", m.charges.len()))
                .id_salt("electric-field-charges")
                .show(ui, |ui| {
                    help::list(
                        ui,
                        "electric-field-charges",
                        help::LIST_HEIGHT,
                        egui::ScrollArea::vertical().id_salt("electric-field-charges-scroll"),
                        |ui| {
                            egui::Grid::new("electric-field-charges-grid")
                                .striped(true)
                                .spacing(help::GRID_SPACING)
                                .show(ui, |ui| {
                                    for h in ["section", "span", "kV to earth", "nC/m", "Hz"] {
                                        ui.strong(h);
                                    }
                                    ui.end_row();
                                    for c in &m.charges {
                                        ui.label(&c.section);
                                        ui.label(format!("{}–{}", c.from, c.to));
                                        ui.label(format!("{:.2}", c.kv));
                                        ui.label(format!("{:.2}", c.nc_per_m));
                                        ui.label(format!("{}", c.frequency_hz));
                                        ui.end_row();
                                    }
                                });
                        },
                    );
                });
        }
        ui.label(
            egui::RichText::new(
                "Not yet: isolines from above (the plan); places of sensitive use as objects of \
                 the project.",
            )
            .small()
            .weak(),
        );
        if let Some(g) = &answer.gradient {
            gradient_ui(ui, g);
        }
        self.views_results_ui(ui, m, &answer.meshes);
        if !m.profiles.is_empty() {
            ui.separator();
            self.common.shown = self.common.shown.min(m.profiles.len() - 1);
            let header = ui
                .horizontal(|ui| {
                    ui.strong("Profile");
                    let name =
                        |p: &electric::Profile| format!("{}–{} at {:.1} m", p.from, p.to, p.at);
                    egui::ComboBox::from_id_salt("electric-field-profile")
                        .selected_text(name(&m.profiles[self.common.shown]))
                        .show_ui(ui, |ui| {
                            for (k, p) in m.profiles.iter().enumerate() {
                                ui.selectable_value(&mut self.common.shown, k, name(p));
                            }
                        });
                })
                .response
                .rect;
            let drawn = {
                let p = &m.profiles[self.common.shown];
                let values: Vec<(f64, f64)> =
                    p.points.iter().map(|q| (q.offset, q.e_kv_m)).collect();
                field_common::plot(
                    ui,
                    &field_common::ProfilePlot {
                        values: &values,
                        faint: None,
                        axis: "E kV/m",
                        unit: "kV/m",
                        hover: &|k| {
                            let q = &p.points[k];
                            format!("{:.1} m: {:.4} kV/m", q.offset, q.e_kv_m)
                        },
                    },
                    m.limit_kv_m,
                )
            };
            // The list's Show plot (2026-11-01: the plot sat below the
            // notes and views, out of sight): the results scroll to it.
            if std::mem::take(&mut self.common.reveal) {
                ui.scroll_to_rect(header.union(drawn), Some(egui::Align::TOP));
            }
            help::list(
                ui,
                "electric-field-profiles",
                help::LIST_HEIGHT,
                egui::ScrollArea::vertical().id_salt("electric-field-profiles-scroll"),
                |ui| {
                    egui::Grid::new("electric-field-profiles")
                        .striped(true)
                        .spacing(help::GRID_SPACING)
                        .show(ui, |ui| {
                            for h in ["span", "station m", "max kV/m", "at m", "margin kV/m"] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for (k, p) in m.profiles.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        k == self.common.shown,
                                        format!("{}–{}", p.from, p.to),
                                    )
                                    .clicked()
                                {
                                    self.common.shown = k;
                                }
                                ui.label(format!("{:.1}", p.at));
                                let largest = Cells::new(p.max_kv_m, m.limit_kv_m, 3);
                                largest.value(ui);
                                ui.label(format!("{:.1}", p.max_offset));
                                largest.margin(ui);
                                ui.end_row();
                            }
                        });
                },
            );
        }
        if !m.points.is_empty() {
            ui.separator();
            ui.strong("Points");
            help::list(
                ui,
                "electric-field-points",
                help::LIST_HEIGHT,
                egui::ScrollArea::vertical().id_salt("electric-field-points-scroll"),
                |ui| {
                    egui::Grid::new("electric-field-points")
                        .striped(true)
                        .spacing(help::GRID_SPACING)
                        .show(ui, |ui| {
                            for h in [
                                "name",
                                "x m",
                                "y m",
                                "z m",
                                "height m",
                                "E kV/m",
                                "margin kV/m",
                            ] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for p in &m.points {
                                ui.label(&p.name);
                                ui.label(format!("{:.2}", p.x));
                                ui.label(format!("{:.2}", p.y));
                                ui.label(format!("{:.2}", p.z));
                                ui.label(format!("{:.2}", p.height));
                                let value = Cells::new(p.e_kv_m, m.limit_kv_m, 4);
                                value.value(ui);
                                value.margin(ui);
                                ui.end_row();
                            }
                        });
                },
            );
        }
    }
}

/// What a saved run's summary adds of the cross-sections that have no surface
/// gradient.
fn without_gradient(g: &ohl_electrical::surface_gradient::SurfaceGradients) -> String {
    match g.cuts.iter().filter(|c| c.no_value.is_some()).count() {
        0 => String::new(),
        n => format!(
            "; {}: no surface gradient at {n} of {} cross-sections",
            ohl_document::NOT_CHECKED,
            g.cuts.len()
        ),
    }
}

/// The surface gradients of the 2D cross-sections: one row per bundle. (Their
/// notes stand with the field's: [`Answer::notes`].)
fn gradient_ui(ui: &mut egui::Ui, g: &ohl_electrical::surface_gradient::SurfaceGradients) {
    let rows: usize = g.cuts.iter().map(|c| c.bundles.len()).sum();
    egui::CollapsingHeader::new(format!(
        "Conductor surface gradient, 2D ({} cross-sections, {rows} rows{})",
        g.cuts.len(),
        match g.cuts.iter().filter(|c| c.no_value.is_some()).count() {
            0 => String::new(),
            n => format!("; {n} {}", ohl_document::NOT_CHECKED),
        }
    ))
    .id_salt("electric-field-gradient")
    .show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "kV/cm rms (peak √2 times); {} line charges per subconductor, {} points round it",
                    g.charges, g.points
                ))
                .small()
                .weak(),
            );
            if ui
                .button("Export CSV…")
                .on_hover_text("Every subconductor: its largest gradient, where, its mean; its bundle's values")
                .clicked()
            {
                save_csv(
                    "surface-gradient.csv",
                    &ohl_electrical::surface_gradient::csv(g),
                );
            }
        });
        help::list(
            ui,
            "electric-field-gradient",
            help::LIST_HEIGHT,
            egui::ScrollArea::vertical().id_salt("electric-field-gradient-scroll"),
            |ui| {
                egui::Grid::new("electric-field-gradient-grid")
                    .striped(true)
                    .spacing(help::GRID_SPACING)
                    .show(ui, |ui| {
                        for (h, tip) in [
                            ("span", "The span's structures"),
                            ("station m", "From the span's first structure"),
                            ("where", "lowest: the lowest phase's lowest point; start, end: at the structures, the first cross-section every wire reaches; given: the station asked"),
                            ("section", "The wire's section"),
                            ("circuit", "Its circuit; earth wire: at earth potential"),
                            ("phase", "Its phase"),
                            ("n", "Subconductors"),
                            ("avg max kV/cm", "The average maximum: the mean over the subconductors of each one's largest surface gradient — what corona noise formulas take"),
                            ("max kV/cm", "The largest surface gradient of any subconductor"),
                            ("Markt–Mengele", "Markt–Mengele's average maximum from the bundle's charge (the equivalent wire), a cross-check"),
                        ] {
                            ui.strong(h).on_hover_text(tip);
                        }
                        ui.end_row();
                        for c in &g.cuts {
                            if let Some(why) = &c.no_value {
                                ui.label(format!("{}–{}", c.from, c.to));
                                ui.label(format!("{:.1}", c.at));
                                ui.label(&c.place);
                                let said = format!("{}: {why}", ohl_document::NOT_CHECKED);
                                ui.colored_label(help::note_colour(ui, &said), said);
                                ui.end_row();
                            }
                            for b in &c.bundles {
                                ui.label(format!("{}–{}", c.from, c.to));
                                ui.label(format!("{:.1}", c.at));
                                ui.label(&c.place);
                                ui.label(&b.section);
                                ui.label(if b.circuit.is_empty() {
                                    "earth wire"
                                } else {
                                    &b.circuit
                                });
                                ui.label(&b.phase);
                                ui.label(b.count.to_string());
                                ui.label(format!("{:.3}", b.average_max_kv_cm));
                                ui.label(format!("{:.3}", b.max_kv_cm));
                                ui.label(format!("{:.3}", b.markt_mengele_kv_cm));
                                ui.end_row();
                            }
                        }
                    });
            },
        );
    });
}

/// Gives every step the steel of `model`'s structures ([`steel_of`]).
fn give_steel(steps: &mut [field_common::Step<ElectricField>], model: &Model) {
    let (steel, left_out) = steel_of(model);
    let versions = model.type_versions();
    let equipped: Vec<_> = (model.line.structures.iter())
        .filter(|st| model.type_index.equipped(&versions, st).is_some())
        .map(|st| electric::EquippedStructure {
            structure: st.id.clone(),
            at: [st.position[0], st.position[1]],
        })
        .collect();
    for (_, s) in steps {
        s.steel = steel.clone();
        s.steel_left_out = left_out.clone();
        s.equipment_left_out.clone_from(&equipped);
    }
}

/// A run's steps (decided 2026-11-01): 2D — the cuts (the charges in 3D),
/// then the profiles and points (by their model); 3D — the volumes. Each
/// with what it computes in words; none empty.
fn steps_of(all: &Settings) -> Vec<field_common::Step<ElectricField>> {
    let none = Settings {
        profiles: false,
        stations: Vec::new(),
        points: Vec::new(),
        cuts: Vec::new(),
        volumes: Vec::new(),
        ..all.clone()
    };
    let mut out = Vec::new();
    if !all.cuts.is_empty() {
        out.push((
            format!("{} cut(s)", all.cuts.len()),
            Settings {
                model: FieldModel::ThreeD,
                cuts: all.cuts.clone(),
                // The buildings' places with the cuts (no profile asked).
                points: if all.profiles {
                    Vec::new()
                } else {
                    all.points.clone()
                },
                ..none.clone()
            },
        ));
    }
    if all.profiles {
        out.push((
            "the profiles".to_owned(),
            Settings {
                profiles: true,
                stations: all.stations.clone(),
                points: all.points.clone(),
                ..none.clone()
            },
        ));
    }
    if !all.volumes.is_empty() {
        out.push((
            format!("{} volume(s)", all.volumes.len()),
            Settings {
                model: FieldModel::ThreeD,
                volumes: all.volumes.clone(),
                ..none
            },
        ));
    }
    out
}

/// What the surface gradient option does (its effect and time, measured).
const GRADIENT_EFFECT: &str = "The conductor surface gradient (kV/cm rms) by a charge simulation of every subconductor (8 line charges in each, within 0.01 % of 64 on line cross-sections; 360 points round it) over level, perfectly conducting ground at each cross-section: the profiles' spans at their lowest points and at both ends. Per bundle the average maximum (what corona noise formulas take), the maximum and Markt–Mengele's value. Only in 2D (not in 3D). It changes no field value; measured some milliseconds per cross-section. Off: not computed";

/// What the stretches per span change, measured (the theory's
/// sensitivity table; filled from it).
const STRETCHES_EFFECT: &str = "measured against 64, a profile's largest value near a structure: 4: 1.2 % off, 8: 0.16 %, 16: 0.03 %, 24 (default): 0.005 %; the time hardly changes";

/// What a page computes: its line and what is behind its (?).
fn what_it_computes(page: FieldPage) -> (&'static str, &'static str) {
    const ALL: &str = "The electric field strength (kV/m, the rms of the vector) of the line's \
        voltages, from the wires where they hang in a weather case: the charge per metre of \
        every wire from the cross-section where it is (q = inv(P) · V, the line parameters' \
        potential coefficients). Trees and buildings are not modelled. A limit is yours to \
        give; none is built in. Built, in active development, not approved yet.";
    match page {
        FieldPage::Profiles => (
            "E (kV/m) across each span ticked, at a height above the ground, and at points from \
             CSV: plotted and listed in Results.",
            ALL,
        ),
        FieldPage::Cuts => (
            "Isolines of E (kV/m) in vertical planes across the line at the stations asked: \
             Results › Open cut shows each on the wires.",
            ALL,
        ),
        FieldPage::Volumes => (
            "Surfaces of E (kV/m) at the levels around the wires over the spans with Volume \
             ticked: Results › Show in 3D.",
            ALL,
        ),
    }
}

/// The profiles from the 3D model.
const PROFILES_3D: field_common::MethodText = field_common::MethodText {
    short: "The wires and jumpers as solved, over the ground (a tiled floor by default); for \
            any span and terrain; the time in 4 Model.",
    long: "The wires as solved (sag, line angles, the line's length) and the jumpers as pieces \
           of uniform charge, each span in stretches at its own cross-section's charge, over \
           the ground as a tiled conducting floor (or a plane under each point; 4 Model), the \
           structures' steel optional. Every point sums every piece of charge twice (the \
           charges and their images). It sees what the span does along it and the terrain.",
};

/// What the 2D-only method assumes, said where it is chosen and in its
/// results. (Of a line angle or a structure near a profile the electric
/// field's results do not warn, unlike the magnetic field's.)
const TWO_D_ASSUMES: &str = "2D only assumes infinitely long, straight, parallel conductors at \
     the section's heights over level ground (no sag along the span, no line angle, no jumpers, \
     no structures): NOT ON THE SAFE SIDE near a line angle, a structure or a crossing, which is \
     not looked for, and on ground that rises across the line, which the notes say from 5° on: \
     the real field can be higher there. Use the 3D method there.";

/// The profiles by the 2D-only method.
const PROFILES_2D: field_common::MethodText = field_common::MethodText {
    short: "Infinite line charges at the section's heights over level ground; enough on long \
            straight spans over level ground away from structures; in a moment.",
    long: "Each wire an infinitely long straight line charge where it crosses the profile, over \
           level ground at the cross-section (the charges' images in it), the classic \
           cross-section method. No sag along the span, no line angle, no jumpers, no \
           structures; of the terrain only the height under the line and the points' own. \
           Under the lowest point close to 3D on a long level span; not valid near a line \
           angle or a structure (not looked for) or on ground that rises across the line (said \
           in the notes from 5° on). The width and step change only the points shown; a profile takes a moment.",
};

/// The cuts from the 3D model (the only method the engine has for cuts).
const CUTS_3D: field_common::MethodText = field_common::MethodText {
    short: "The wires and jumpers as solved over the ground (the cuts' tiles, 4 Model); the \
            time beside the cuts' sizes below.",
    long: "The 3D model of the profiles at every point of the cut's lattice: the wires and \
           jumpers as pieces of uniform charge over the ground (a tiled floor of the cuts' own \
           tiles, or a plane under each point; 4 Model); the isolines drawn straight between \
           the points. Finer steps and wider cuts take longer (said beside them).",
};

#[cfg(test)]
mod method_tests {
    use super::*;

    /// The results header names the ground the run took (decided
    /// 2026-12-06, the help review).
    #[test]
    fn the_header_names_the_ground_model_used() {
        let tiled = electric::GroundModel::Tiled(electric::TiledFloor::default());
        let plane = electric::GroundModel::Plane;
        let t = method_said(FieldModel::ThreeD, &tiled);
        assert!(t.starts_with("3D") && t.contains("tiled"), "{t}");
        assert!(!t.contains("plane"), "{t}");
        let p = method_said(FieldModel::ThreeD, &plane);
        assert!(
            p.starts_with("3D") && p.contains("plane under each point"),
            "{p}"
        );
        assert!(!p.contains("tiled"), "{p}");
        assert!(method_said(FieldModel::TwoD, &tiled).starts_with("2D"));
        assert!(method_said(FieldModel::TwoD, &plane).starts_with("2D"));
    }
}
