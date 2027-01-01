// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Plans & sheets › Profile sheets: plan and profile sheets and profile exports of
//! the routes (SVG, DXF, PDF, PNG, CSV, XML) at chosen scales and station
//! range, written in the background (a progress bar; the views stay
//! usable). The same files as `ohl drawing`.
//!
//! The window's settings (formats, scales, sheets, line width, break
//! clearance, options, the sheet preview on or off) are kept in the
//! project, per project line ([`SETTING`]): there when the project is
//! opened again; a project without them opens with the defaults. The
//! **line width** is one setting for the drawings and the profile view:
//! what is shown along the line in both. The sheet template, its fields,
//! the revisions and the other versions drawn are kept with them
//! ([`crate::sheet_ui`]); a sheet is previewed as the export draws it.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use ohl_drawing::export::{Export, Format};
use ohl_line::jumper::JumperShape;
use ohl_line::solve::SectionShape;
use ohl_line::{AlignmentView, Line};
use ohl_reports::heights::Tops;
use ohl_terrain::Terrain;
use serde::{Deserialize, Serialize};

use crate::model::Model;
use crate::object_list;
use crate::sheet_ui::{PluginTemplates, SheetChoice};
use crate::survey_io::Job;

/// The sheet choices other than a paper size ("" = one continuous
/// drawing, "template": the sheet template's, "optimised": the size and
/// orientation chosen from the ticked sizes).
const SPECIAL_PAGES: [&str; 3] = ["", "template", "optimised"];

/// Whether `page` is a sheet choice the window knows.
fn known_page(page: &str) -> bool {
    SPECIAL_PAGES.contains(&page) || ohl_drawing::page_format(page).is_some()
}

/// The orientations the optimiser may choose ([`DrawingsWindow::paper_orientation`]).
const ORIENTATIONS: [(&str, &str); 3] = [
    ("both", "landscape or portrait"),
    ("landscape", "landscape only"),
    ("portrait", "portrait only"),
];

/// The Profile sheets window.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawingsWindow {
    /// Route by index; `None`: every route.
    pub route: Option<usize>,
    /// Formats ticked.
    pub formats: Vec<Format>,
    /// Sheet format, or "" for one continuous drawing.
    pub page: String,
    /// The paper sizes offered and the optimiser's choice
    /// ([`ohl_drawing::paper::PAPER_SIZES`] names).
    pub paper_sizes: Vec<String>,
    /// The optimiser may put a route's sheets on different sizes of one
    /// standard.
    pub mixed_sizes: bool,
    /// The optimiser puts every route on the same paper.
    pub same_paper: bool,
    /// The orientations the optimiser may choose: `both`, `landscape`,
    /// `portrait`.
    pub paper_orientation: String,
    /// The optimiser's candidates for the first route, as last compared
    /// (lines of text, or why not).
    pub paper_report: Option<Result<Vec<String>, String>>,
    /// Horizontal scale denominator.
    pub hscale: f64,
    /// Vertical scale denominator.
    pub vscale: f64,
    /// Only a station range.
    pub range: bool,
    /// Its first and last station, m.
    pub from: f64,
    /// Last station, m.
    pub to: f64,
    /// Further station ranges (from, to; m, as shown), each its own
    /// series of sheets after the first's, numbered on (with
    /// [`DrawingsWindow::range`] only).
    pub more_ranges: Vec<[f64; 2]>,
    /// The profile alone.
    pub profile_only: bool,
    /// Required-clearance line above the ground, m.
    pub clearance: Option<f64>,
    /// Every other weather case dashed, each solved first (else the case
    /// shown only).
    pub all_cases: bool,
    /// PNG resolution, dpi.
    pub dpi: f64,
    /// The DXF version (none: the sheet template's `[dxf] version`).
    pub dxf_version: Option<ohl_drawing::dxf::DxfVersion>,
    /// The plan straightened along the route or the true plan (none:
    /// the sheet template's `[layout] plan_view`).
    pub plan_view: Option<ohl_drawing::template::PlanView>,
    /// Line width: half width of the plan, m — what is shown along the
    /// line in the drawings and in the profile view (one setting).
    pub line_width: f64,
    /// Clearance on paper between a sheet break and every other
    /// structure's drawing, mm.
    pub break_clearance: f64,
    /// The structures' elevations on the plan (off by default).
    pub elevations: ohl_drawing::Elevations,
    /// The isoclearance lines of the last Checks › Vegetation run, drawn
    /// on the plan (layer OHL_ISOCLEARANCE): (clearance, points), the top
    /// line.
    pub isoclearance: Option<Arc<IsoLines>>,
    /// Side ground profiles at these offsets, m (right positive).
    pub side_offsets: Vec<f64>,
    /// Scale of the plan across the line (none: the horizontal scale).
    pub plan_scale: Option<f64>,
    /// Logos of the title block: file and width on paper, mm.
    pub logos: Vec<(PathBuf, f64)>,
    /// The clearance line from the project's ground rule (when there is
    /// one), else [`DrawingsWindow::clearance`].
    pub clearance_rule: bool,
    /// The ground rule the clearance lines take, by name (none: for each
    /// circuit the largest of its voltage; decided 2026-10-24).
    pub ground_rule: Option<String>,
    /// The violations of the last clearance check drawn as markers.
    pub markers_on: bool,
    /// The project's clearance rules for the ground (Checks › Ground
    /// clearances, else the rule file chosen), taken when the window
    /// opens.
    pub ground_rules: Arc<Vec<ohl_clearance::Rule>>,
    /// The violations of the last clearance check (Checks › Clearances):
    /// point and label, taken when the window opens.
    pub markers: Arc<Vec<([f64; 3], String)>>,
    /// The sheet template and what goes with it.
    pub sheet: SheetChoice,
    /// The plugins' templates (read in the background).
    pub plugin_templates: PluginTemplates,
    /// The sheet shown in the window's preview (none: no preview).
    pub sheet_preview: Option<usize>,
    /// The sheet number the preview shows when ticked (kept while off).
    pub preview_sheet: usize,
    /// A page of the set besides its sheets the preview shows instead of
    /// a sheet, by its number (`0` the title page, `0.1` …, `A1` …; none:
    /// the sheet [`DrawingsWindow::sheet_preview`]).
    pub preview_page: Option<String>,
    /// The route the sheet preview shows, by id (none: the first route
    /// drawn).
    pub preview_route: Option<String>,
    /// Output folder.
    pub out: Option<PathBuf>,
    /// Why it cannot start.
    pub error: Option<String>,
}

impl Default for DrawingsWindow {
    fn default() -> Self {
        Self {
            route: None,
            formats: vec![Format::Pdf],
            page: "A3".into(),
            paper_sizes: ohl_drawing::paper::default_sizes(),
            mixed_sizes: false,
            same_paper: false,
            paper_orientation: "both".into(),
            paper_report: None,
            hscale: 2000.0,
            vscale: 200.0,
            range: false,
            from: 0.0,
            to: 1000.0,
            more_ranges: Vec::new(),
            profile_only: false,
            clearance: None,
            all_cases: false,
            dpi: 150.0,
            dxf_version: None,
            plan_view: None,
            line_width: DEFAULT_LINE_WIDTH,
            break_clearance: ohl_drawing::BREAK_CLEARANCE_MM,
            elevations: ohl_drawing::Elevations::default(),
            isoclearance: None,
            side_offsets: Vec::new(),
            plan_scale: None,
            logos: Vec::new(),
            clearance_rule: true,
            ground_rule: None,
            markers_on: true,
            ground_rules: Arc::default(),
            markers: Arc::default(),
            sheet: SheetChoice::default(),
            plugin_templates: Arc::default(),
            sheet_preview: None,
            preview_sheet: 1,
            preview_page: None,
            preview_route: None,
            out: None,
            error: None,
        }
    }
}

/// The required vertical clearance to the ground of `rules`: the largest
/// of the ground rules over the line's voltages `kvs`
/// ([`Model::line_voltages`]), with the rule's name (none: no ground rule
/// with a vertical distance).
pub fn ground_rule_clearance(rules: &[ohl_clearance::Rule], kvs: &[f64]) -> Option<(f64, String)> {
    rules
        .iter()
        .filter(|r| r.target == ohl_clearance::Target::Ground)
        .filter_map(|r| Some((r.vertical.as_ref()?.largest(kvs), r.name.clone())))
        .filter(|(d, _)| d.is_finite() && *d > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The ground rules the drawings take: the one called `chosen` (none, or
/// not among them: all of them, each circuit its largest).
pub fn chosen_ground_rules(
    rules: &[ohl_clearance::Rule],
    chosen: Option<&str>,
) -> Vec<ohl_clearance::Rule> {
    match chosen {
        Some(n) if rules.iter().any(|r| r.name == n) => {
            rules.iter().filter(|r| r.name == n).cloned().collect()
        }
        _ => rules.to_vec(),
    }
}

/// Isoclearance lines: (clearance m, points on the ground), and the top
/// line (for the colours).
pub type IsoLines = (Vec<(f64, Vec<[f64; 3]>)>, f64);

/// The line width by default, m (the drawings' plan half width).
pub const DEFAULT_LINE_WIDTH: f64 = 40.0;

/// The elevations' base offsets accepted, mm on paper.
pub const ELEVATION_OFFSETS: std::ops::RangeInclusive<f64> = 0.0..=500.0;

/// The line widths accepted, m.
pub const LINE_WIDTHS: std::ops::RangeInclusive<f64> = 1.0..=2000.0;

/// The project setting keeping the drawing settings: one per project
/// line, `app.drawings.<line>` ([`setting_key`]), a [`DrawingSettings`]
/// as JSON. Like the project's other settings it is not undone and
/// follows everyone on a server (a designer changes it).
pub const SETTING: &str = "app.drawings";

/// The key of project line `line`'s drawing settings.
pub fn setting_key(line: &str) -> String {
    format!("{SETTING}.{line}")
}

/// The drawing settings kept in the project ([`SETTING`]): the export
/// window's, without the route, the output folder (this computer's) and
/// the message. Missing values take the defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawingSettings {
    /// Formats ticked (`svg`, `dxf`, `pdf`, `png`, `csv`, `xml`).
    pub formats: Vec<String>,
    /// Sheet format, or "" for one continuous drawing.
    pub page: String,
    /// The paper sizes ticked (offered, and the optimiser's choice).
    pub paper_sizes: Vec<String>,
    /// The optimiser may mix sizes of one standard on a route.
    pub mixed_sizes: bool,
    /// The optimiser puts every route on the same paper.
    pub same_paper: bool,
    /// The orientations the optimiser may choose.
    pub paper_orientation: String,
    /// Horizontal scale denominator.
    pub hscale: f64,
    /// Vertical scale denominator.
    pub vscale: f64,
    /// Only a station range.
    pub range: bool,
    /// Its first station, m.
    pub from: f64,
    /// Its last station, m.
    pub to: f64,
    /// Further station ranges (from, to), m: each its own series of
    /// sheets (none in projects saved before 2026-12-13).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub more_ranges: Vec<[f64; 2]>,
    /// The profile alone.
    pub profile_only: bool,
    /// Required-clearance line above the ground, m.
    pub clearance: Option<f64>,
    /// Every other weather case dashed, each solved first.
    pub all_cases: bool,
    /// PNG resolution, dpi.
    pub dpi: f64,
    /// The DXF version, `R12` or `R2010` (empty: the sheet template's;
    /// none in projects saved before 2026-12-13).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dxf_version: String,
    /// The plan, `straightened` or `true` (empty: the sheet template's;
    /// none in projects saved before 2026-12-13).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan_view: String,
    /// Line width (half width), m: the drawings' and the profile's.
    pub line_width: f64,
    /// Sheet break clearance on paper, mm.
    pub break_clearance: f64,
    /// The structures' elevations on the plan: `off`, `above` or `below`.
    pub elevations: String,
    /// From the line to the elevations' base, mm on paper.
    pub elevation_offset: f64,
    /// Angle between the line and the elevations' height, degrees.
    pub elevation_rotation: f64,
    /// The sheet preview on.
    pub preview: bool,
    /// Side ground profiles at these offsets, m.
    pub side_offsets: Vec<f64>,
    /// Scale of the plan across the line (none: the horizontal scale).
    pub plan_scale: Option<f64>,
    /// Logos of the title block: file and width, mm.
    pub logos: Vec<LogoSetting>,
    /// The clearance line from the project's ground rule.
    pub clearance_rule: bool,
    /// The ground rule the clearance lines take, by name (none: the
    /// largest for each circuit).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ground_rule: Option<String>,
    /// The last clearance check's violations as markers.
    pub markers: bool,
    /// The sheet template, its fields, the revisions, the versions drawn.
    pub sheet: SheetChoice,
}

/// A logo of the drawing settings: its file and width on paper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogoSetting {
    /// The image file (SVG, PNG or JPEG) on this computer.
    pub file: PathBuf,
    /// Width on paper, mm.
    pub width: f64,
}

impl Default for DrawingSettings {
    fn default() -> Self {
        Self::of(&DrawingsWindow::default(), false)
    }
}

impl DrawingSettings {
    /// The settings of window `w`, the preview on or not.
    pub fn of(w: &DrawingsWindow, preview: bool) -> Self {
        Self {
            formats: w.formats.iter().map(|f| f.name().to_owned()).collect(),
            page: w.page.clone(),
            paper_sizes: w.paper_sizes.clone(),
            mixed_sizes: w.mixed_sizes,
            same_paper: w.same_paper,
            paper_orientation: w.paper_orientation.clone(),
            hscale: w.hscale,
            vscale: w.vscale,
            range: w.range,
            from: w.from,
            to: w.to,
            more_ranges: w.more_ranges.clone(),
            profile_only: w.profile_only,
            clearance: w.clearance,
            all_cases: w.all_cases,
            dpi: w.dpi,
            dxf_version: w
                .dxf_version
                .map_or_else(String::new, |v| v.name().to_owned()),
            plan_view: w.plan_view.map_or_else(String::new, |v| v.key().to_owned()),
            line_width: w.line_width,
            break_clearance: w.break_clearance,
            elevations: w.elevations.place.key().to_owned(),
            elevation_offset: w.elevations.offset_mm,
            elevation_rotation: w.elevations.rotation_deg,
            preview,
            side_offsets: w.side_offsets.clone(),
            plan_scale: w.plan_scale,
            logos: w
                .logos
                .iter()
                .map(|(file, width)| LogoSetting {
                    file: file.clone(),
                    width: *width,
                })
                .collect(),
            clearance_rule: w.clearance_rule,
            ground_rule: w.ground_rule.clone(),
            markers: w.markers_on,
            sheet: w.sheet.clone(),
        }
    }

    /// Puts them into window `w` (its route, folder and message kept);
    /// a value out of range (a file edited by hand) takes the default.
    pub fn apply(&self, w: &mut DrawingsWindow) {
        let d = DrawingsWindow::default();
        let ok = |v: f64, range: std::ops::RangeInclusive<f64>, default: f64| {
            if range.contains(&v) { v } else { default }
        };
        w.formats = Format::ALL
            .into_iter()
            .filter(|f| self.formats.iter().any(|n| n == f.name()))
            .collect();
        w.page = if known_page(&self.page) {
            self.page.clone()
        } else {
            d.page.clone()
        };
        let sizes: Vec<String> = self
            .paper_sizes
            .iter()
            .filter(|n| ohl_drawing::page_format(n).is_some())
            .cloned()
            .collect();
        w.paper_sizes = if sizes.is_empty() {
            d.paper_sizes
        } else {
            sizes
        };
        w.mixed_sizes = self.mixed_sizes;
        w.same_paper = self.same_paper;
        w.paper_orientation = if ORIENTATIONS
            .iter()
            .any(|(k, _)| *k == self.paper_orientation)
        {
            self.paper_orientation.clone()
        } else {
            d.paper_orientation
        };
        w.hscale = ok(self.hscale, 10.0..=100_000.0, d.hscale);
        w.vscale = ok(self.vscale, 10.0..=100_000.0, d.vscale);
        w.range = self.range;
        w.from = if self.from.is_finite() {
            self.from
        } else {
            d.from
        };
        w.to = if self.to.is_finite() { self.to } else { d.to };
        w.more_ranges = self
            .more_ranges
            .iter()
            .copied()
            .filter(|r| r.iter().all(|s| s.is_finite()))
            .collect();
        w.profile_only = self.profile_only;
        w.clearance = self.clearance.filter(|c| c.is_finite() && *c >= 0.0);
        w.all_cases = self.all_cases;
        w.dpi = ok(self.dpi, 10.0..=2400.0, d.dpi);
        w.dxf_version = ohl_drawing::dxf::DxfVersion::parse(&self.dxf_version);
        w.plan_view = ohl_drawing::template::PlanView::parse(&self.plan_view);
        w.line_width = ok(self.line_width, LINE_WIDTHS, d.line_width);
        w.break_clearance =
            ohl_drawing::check_break_clearance(self.break_clearance).unwrap_or(d.break_clearance);
        w.elevations = ohl_drawing::Elevations {
            place: ohl_drawing::ElevationPlace::parse(&self.elevations)
                .unwrap_or(d.elevations.place),
            offset_mm: ok(
                self.elevation_offset,
                ELEVATION_OFFSETS,
                d.elevations.offset_mm,
            ),
            rotation_deg: ok(
                self.elevation_rotation,
                -180.0..=180.0,
                d.elevations.rotation_deg,
            ),
            ..d.elevations
        };
        w.side_offsets = self
            .side_offsets
            .iter()
            .copied()
            .filter(|o| o.is_finite() && o.abs() <= *LINE_WIDTHS.end())
            .collect();
        w.plan_scale = self.plan_scale.filter(|s| (10.0..=100_000.0).contains(s));
        w.logos = self
            .logos
            .iter()
            .filter(|l| (1.0..=500.0).contains(&l.width))
            .map(|l| (l.file.clone(), l.width))
            .collect();
        w.clearance_rule = self.clearance_rule;
        w.ground_rule = self.ground_rule.clone();
        w.markers_on = self.markers;
        w.sheet = self.sheet.clone();
        if w.sheet.template.is_empty() {
            w.sheet.template = "default".into();
        }
        w.sheet.corridor = w.sheet.corridor.filter(|c| (0.0..=10_000.0).contains(c));
        let distance = w.sheet.profile_distance;
        w.sheet.profile_distance = distance.filter(|d| (0.1..=10_000.0).contains(d));
        w.sheet.elevation_scale = w
            .sheet
            .elevation_scale
            .filter(|s| (10.0..=100_000.0).contains(s));
    }
}

/// The drawings window, the export it started and the sheet preview.
#[derive(Debug, Default)]
pub struct Drawings {
    /// The window, when open.
    pub window: Option<DrawingsWindow>,
    /// The settings of the window when it was last closed (for this
    /// session: the next window starts from them, the preview uses them).
    pub last: DrawingsWindow,
    /// The export running (or finished, until closed).
    pub job: Option<Job>,
    /// Show the export's sheets over the profile and the plan (the sheet
    /// preview; off by default).
    pub preview_on: bool,
    /// The preview made, for what (the settings and the case).
    preview: Option<(PreviewKey, Result<Preview, String>)>,
    /// The settings as last read from or written to the project: the
    /// setting's key and the JSON ([`Drawings::save`] writes them again
    /// when they differ).
    saved: Option<(String, String)>,
    /// The plugins giving sheet templates (name, folder), as last given.
    template_plugins: Vec<(String, PathBuf)>,
    /// The project's edits of the plugins' templates they were read with.
    template_edits: crate::preset_edits::Edits,
    /// A template file of the window whose name is taken: asked first.
    template_taken: Option<crate::sheet_ui::TemplateTaken>,
    /// Their templates being read.
    template_job: Option<std::sync::mpsc::Receiver<PluginTemplates>>,
    /// The sheet previewed in the window: for what, the image (or why
    /// not), the sheets' count and warnings.
    sheet_image: Option<(SheetKey, Result<SheetImage, String>)>,
    /// Settings changed since the sheet image: what, and since when (it
    /// is drawn again once they settle, [`PREVIEW_SETTLE`]).
    sheet_pending: Option<(SheetKey, std::time::Instant)>,
    /// Likewise for the sheet preview over the views.
    preview_pending: Option<(PreviewKey, std::time::Instant)>,
    /// The line or its solutions changed since the preview over the views
    /// was made (when last): it stays drawn and is made again once the
    /// edits settle ([`PREVIEW_SETTLE`]).
    preview_stale: Option<std::time::Instant>,
    /// The sheet being drawn in the background: for what, and where its
    /// pixels come.
    sheet_job: Option<(
        SheetKey,
        std::sync::mpsc::Receiver<Result<SheetPixels, String>>,
    )>,
    /// The sheet preview over the views being laid out in the background
    /// (decided 2026-11-12: with the optimised paper a change of the
    /// settings froze the window while the sizes were compared): for
    /// what, and where it comes.
    preview_job: Option<(
        PreviewKey,
        std::sync::mpsc::Receiver<Result<Preview, String>>,
    )>,
    /// The annotation tools of the Sheet preview window (their changes
    /// are performed by the application as any edit).
    pub annotate: crate::sheet_annotate::Annotate,
}

/// A sheet previewed, for the tests: the route's sheet count, the
/// sheet's warnings and its number.
#[cfg(test)]
pub type SheetPreviewed = (usize, Vec<String>, usize);

/// What a sheet preview was made for: the settings (without the sheet
/// and route shown), the case, the route, the sheet, the project's
/// annotations, line and reports ([`crate::sheet_annotate::stamp`]) and
/// the set's other page shown instead of the sheet.
type SheetKey = (
    DrawingsWindow,
    usize,
    Option<String>,
    usize,
    u64,
    Option<String>,
);

/// How long the settings must stay unchanged before a preview is drawn
/// again (typing in a field draws once, not at every key).
pub(crate) const PREVIEW_SETTLE: std::time::Duration = std::time::Duration::from_millis(500);

/// A sheet drawn for the window.
pub struct SheetImage {
    /// On screen.
    pub texture: egui::TextureHandle,
    /// Its size, mm.
    pub size: [f64; 2],
    /// How many sheets its route has.
    pub sheets: usize,
    /// The sheet shown (1-based; the last when one past it was asked).
    pub number: usize,
    /// Its route.
    pub route: String,
    /// The routes the export draws (to choose from).
    pub routes: Vec<String>,
    /// The sheet's warnings.
    pub warnings: Vec<String>,
    /// Its profile is cut or stepped: the vertical scale (1 to so much) at
    /// which every sheet of the route has its whole profile.
    pub fits_at: Option<f64>,
    /// Where its plan and profile are (the annotations placed by it).
    pub place: Option<ohl_drawing::annotation::SheetPlace>,
    /// The set's pages besides its sheets.
    pub pages: SetPageList,
    /// The page shown instead of a sheet (its number), if one is.
    pub page: Option<String>,
}

/// The pages of a set besides its sheets, as the Sheet preview lists
/// them: those before the sheets, those after (number, what it holds).
pub type SetPageList = (Vec<(String, String)>, Vec<(String, String)>);

/// Where the Sheet preview stands in a set: a page besides the sheets (by
/// its number) or a sheet.
#[derive(Debug, Clone, PartialEq)]
enum PreviewAt {
    /// A page before or after the sheets.
    Page(String),
    /// A plan and profile sheet (1-based).
    Sheet(usize),
}

/// Every page of a set in order — the pages before the sheets, the
/// `sheets`, the pages after — each with its words in the picker.
fn preview_order(pages: &SetPageList, sheets: usize) -> Vec<(PreviewAt, String)> {
    let page = |(label, what): &(String, String)| {
        (
            PreviewAt::Page(label.clone()),
            format!("Page {label}: {what}"),
        )
    };
    pages
        .0
        .iter()
        .map(page)
        .chain((1..=sheets.max(1)).map(|k| (PreviewAt::Sheet(k), format!("Sheet {k} of {sheets}"))))
        .chain(pages.1.iter().map(page))
        .collect()
}

impl std::fmt::Debug for SheetImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SheetImage")
            .field("size", &self.size)
            .field("sheets", &self.sheets)
            .field("warnings", &self.warnings)
            .finish_non_exhaustive()
    }
}

/// What a preview was made for: the settings that shape the sheets and
/// the weather case shown.
type PreviewKey = (DrawingsWindow, usize);

/// The export's sheets of one alignment, laid out by the export's own
/// code ([`ohl_drawing::sheet_layout`]).
#[derive(Debug, Clone)]
pub struct PreviewRoute {
    /// The alignment (a route of the export).
    pub id: String,
    /// Its centreline (for the plan).
    pub centreline: Vec<[f64; 3]>,
    /// Its sheets: stations, structures at the ends, warnings.
    pub sheets: Vec<ohl_drawing::SheetLayout>,
    /// The structures' elevations the sheets' plan carries (none when
    /// off), in the route's (station, offset).
    pub elevations: Vec<ohl_drawing::ElevationDrawing>,
    /// The lines below the lowest conductor the sheets' profile carries
    /// (none when not asked for), by station and height.
    pub curves: Vec<ohl_drawing::curves::Curve>,
}

/// The export's sheets, as Plans & sheets › Profile sheets… would write them now.
#[derive(Debug, Clone)]
pub struct Preview {
    /// The sheets' paper in words (none: the export writes one continuous
    /// drawing).
    pub paper: Option<String>,
    /// The sheets of every alignment.
    pub routes: Vec<PreviewRoute>,
    /// The sheets have a plan above the profile.
    pub plan: bool,
    /// The line width (half width of the plan), m.
    pub line_width: f64,
}

impl Preview {
    /// The export's warnings, as the export writes them.
    pub fn warnings(&self) -> Vec<String> {
        self.routes
            .iter()
            .flat_map(|r| {
                r.sheets.iter().flat_map(move |s| {
                    s.warnings
                        .iter()
                        .map(move |w| format!("route {}: sheet {}: {w}", r.id, s.number))
                })
            })
            .collect()
    }

    /// The sheets of alignment `id`.
    pub fn route(&self, id: &str) -> Option<&PreviewRoute> {
        self.routes.iter().find(|r| r.id == id)
    }
}

/// The sheets the export would write with settings `w` for `model`
/// showing case `case`, laid out by the export's own code.
///
/// Expected cost: what the export takes to collect the drawing data
/// (under a second per route), without writing anything.
#[cfg(test)]
pub fn preview(model: &Model, case: usize, w: &DrawingsWindow) -> Result<Preview, String> {
    preview_of(&preview_input(model, case, w)?)
}

/// What the sheet preview lays out: the model's data for every route (cheap,
/// on the screen's thread).
fn preview_input(model: &Model, case: usize, w: &DrawingsWindow) -> Result<Input, String> {
    let every = DrawingsWindow {
        route: None,
        ..w.clone()
    };
    Input::prepare(model, case, &every, PathBuf::new(), true)
}

/// The sheets of the sheet preview from its input (the layout: in the
/// background).
fn preview_of(input: &Input) -> Result<Preview, String> {
    let options = input.route_options();
    let export = input.common_export(&options)?;
    let mut routes = Vec::new();
    let mut papers = Vec::new();
    if export.paged() {
        for route in &input.routes {
            let d = input.drawing(route)?;
            let sheets = match (&export.optimise, &export.page) {
                (Some(opt), _) => {
                    let best = ohl_drawing::paper::best(&d, &options, opt)
                        .ok_or("no paper size to lay the sheets out on")?;
                    papers.push(format!("{}: {}", route.id, best.sizes()));
                    best.layout
                }
                (None, Some(page)) => ohl_drawing::sheet_layout(&d, &options, page),
                (None, None) => Vec::new(),
            };
            routes.push(PreviewRoute {
                id: route.id.clone(),
                sheets,
                elevations: ohl_drawing::elevations(&d, &options),
                curves: ohl_drawing::curves::curves(
                    &d,
                    &options.conductor_clearance,
                    &options.template.conductor_clearance.circuits,
                    &options.template.conductor_clearance.label,
                )
                .0,
                centreline: d.centreline,
            });
        }
    }
    let paper = match (&export.optimise, &export.page) {
        (Some(_), _) => Some(format!("optimised ({})", papers.join("; "))),
        (None, Some(p)) => Some(p.name.clone()),
        (None, None) => None,
    };
    Ok(Preview {
        paper,
        routes,
        plan: options.plan,
        line_width: options.plan_half_width,
    })
}

/// The key of each section's circuit for [`crate::sheet_ui::CircuitCases`],
/// by section id: [`ohl_drawing::circuit_keys`] (its system's name; a
/// branch's circuit name, else its conductor path's system), "" for the
/// earth wires — the same keys as the sheets' sag and stringing bands
/// (2026-12-09). Before (help review fix round 4, Q3), every section
/// without a system was keyed as the earth wires.
pub fn circuit_keys(line: &ohl_line::Line) -> std::collections::BTreeMap<String, String> {
    ohl_drawing::circuit_keys(line)
        .into_iter()
        .map(|(id, key)| (id, key.unwrap_or_default()))
        .collect()
}

/// The weather cases the sheets draw and take the stringing tension
/// from, per circuit key ([`circuit_keys`]): model case indices (none:
/// the case shown, for the drawn ones; no stringing band data for the
/// others).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SheetCases {
    /// Drawn, per key.
    pub drawn: std::collections::BTreeMap<String, Option<usize>>,
    /// Stringing, per key.
    pub stringing: std::collections::BTreeMap<String, Option<usize>>,
    /// The preset *Plan submission*, once every weather case is solved:
    /// the case each section is drawn in, over `drawn`
    /// ([`plan_submission`]).
    pub plan: Option<PlanSubmission>,
    /// The preset asked for: the weather cases still to solve before it
    /// can choose.
    pub waiting: Vec<usize>,
}

/// The preset *Plan submission* of the weather cases drawn: a plan
/// submission's longitudinal profile shows the top conductor at its
/// least sag and the lowest at its largest (ESTI No. 235, 2.2.2 a),
/// p. 8; help review, question 29).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanSubmission {
    /// Per section id: the weather case it is drawn in.
    pub by_section: std::collections::BTreeMap<String, usize>,
    /// The sections taken as top wires (drawn at their least sag).
    pub top: std::collections::BTreeSet<String>,
    /// What the sheet says: which wires in which cases.
    pub note: String,
}

/// Heights within this of the highest (lowest) wire of a span are the top
/// (lowest) wires of it, m: the level tolerance of the profile's lines
/// under the lowest arm.
pub const PLAN_SUBMISSION_LEVEL: f64 = 0.5;

/// The preset *Plan submission* over `model`, every weather case solved:
///
/// 1. each section's height in each span: the mean height of its two
///    clamps (in the first weather case without wind, else the first);
///    the spans grouped by their two structures;
/// 2. in each span the wires within [`PLAN_SUBMISSION_LEVEL`] of the
///    highest are its top wires, those within it of the lowest its lowest
///    wires (earth wires count: an earth wire is a wire connected to the
///    earth, LeV Annex 1, 5);
/// 3. each section's sag in a case: the largest vertical distance below
///    the chord of its spans, in the case as it is drawn;
/// 4. a section that is a top wire of a span and the lowest of none is
///    drawn in the case of its least sag; every other (the lowest wires,
///    those between, a wire alone in its span) in the case of its largest
///    sag. Ties: the first case.
pub fn plan_submission(model: &Model) -> PlanSubmission {
    use std::collections::{BTreeMap, BTreeSet};
    let line = &model.line;
    let still = model
        .cases
        .iter()
        .position(|c| c.case.wind_pressure.si() == 0.0)
        .unwrap_or(0);
    // Each span's wires: (section, mean clamp height), by its structures.
    let mut spans: BTreeMap<(String, String), Vec<(String, f64)>> = BTreeMap::new();
    if let Some(c) = model.cases.get(still) {
        for sec in &line.sections {
            let Some(shape) = c.shapes.iter().find(|x| x.section == sec.id) else {
                continue;
            };
            for (k, w) in sec.points.windows(2).enumerate() {
                let (Some(a), Some(b)) = (shape.clamps.get(k), shape.clamps.get(k + 1)) else {
                    continue;
                };
                let mut key = [w[0].structure.clone(), w[1].structure.clone()];
                key.sort();
                let [k0, k1] = key;
                spans
                    .entry((k0, k1))
                    .or_default()
                    .push((sec.id.clone(), 0.5 * (a[2] + b[2])));
            }
        }
    }
    let (mut top, mut lowest) = (BTreeSet::new(), BTreeSet::new());
    for wires in spans.values() {
        let hi = wires.iter().map(|w| w.1).fold(f64::NEG_INFINITY, f64::max);
        let lo = wires.iter().map(|w| w.1).fold(f64::INFINITY, f64::min);
        for (id, z) in wires {
            if *z >= hi - PLAN_SUBMISSION_LEVEL {
                top.insert(id.clone());
            }
            if *z <= lo + PLAN_SUBMISSION_LEVEL {
                lowest.insert(id.clone());
            }
        }
    }
    top.retain(|id| !lowest.contains(id));
    // Each section's sag in each case: its spans' largest.
    let sag = |sec: &str, k: usize| -> Option<f64> {
        model.cases[k]
            .shapes
            .iter()
            .find(|x| x.section == sec)
            .into_iter()
            .flat_map(|x| x.spans.iter().map(|s| s.sag))
            .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))))
    };
    let mut out = PlanSubmission::default();
    let (mut least_names, mut largest_names) = (Vec::new(), Vec::new());
    for sec in &line.sections {
        let least = top.contains(&sec.id);
        let mut best: Option<(usize, f64)> = None;
        for k in 0..model.cases.len() {
            let Some(v) = sag(&sec.id, k) else {
                continue;
            };
            let better = best.is_none_or(|(_, b)| if least { v < b } else { v > b });
            if better {
                best = Some((k, v));
            }
        }
        let Some((k, _)) = best else {
            continue;
        };
        out.by_section.insert(sec.id.clone(), k);
        let names = if least {
            &mut least_names
        } else {
            &mut largest_names
        };
        let n = model.cases[k].case.name.clone();
        if !names.contains(&n) {
            names.push(n);
        }
    }
    out.top = top;
    let cases = |v: &[String]| {
        if v.len() == 1 {
            format!("case {}", v[0])
        } else {
            format!("cases {}", v.join(", "))
        }
    };
    out.note = match (least_names.is_empty(), largest_names.is_empty()) {
        (false, false) => format!(
            "Plan submission: the top wires at their least sag ({}), the lowest and the others at \
             their largest sag ({})",
            cases(&least_names),
            cases(&largest_names)
        ),
        (true, false) => format!(
            "Plan submission: every wire at its largest sag ({}; no wire above the lowest)",
            cases(&largest_names)
        ),
        (false, true) => format!(
            "Plan submission: the top wires at their least sag ({})",
            cases(&least_names)
        ),
        (true, true) => String::new(),
    };
    out
}

impl SheetCases {
    /// The cases of `choice` (the window's, per circuit) over `template`'s
    /// `[cases]` in `model`; an error names a choice no case matches.
    /// With `plan_submission` the preset *Plan submission* over them,
    /// once every case is solved ([`plan_submission`]; until then
    /// `waiting`).
    pub fn of(
        model: &Model,
        template: &ohl_drawing::SheetTemplate,
        choice: &std::collections::BTreeMap<String, crate::sheet_ui::CircuitCases>,
        plan_submission: bool,
    ) -> Result<Self, String> {
        let cases: Vec<(String, f64, bool)> = model
            .cases
            .iter()
            .map(|c| {
                let w = &c.case;
                (
                    w.name.clone(),
                    w.temperature.celsius(),
                    w.wind_pressure.si() == 0.0
                        && w.ice_thickness.si() == 0.0
                        && w.ice_load.is_none(),
                )
            })
            .collect();
        let pick = |c: Option<&String>, what: &str| -> Result<Option<usize>, String> {
            match c {
                None => Ok(None),
                Some(c) => ohl_drawing::template::CasesSpec::pick(c, &cases)
                    .map(Some)
                    .ok_or_else(|| {
                        format!(
                            "{what}: no weather case \"{c}\" in the project (a case's name, or a \
                             temperature with a still case without ice at it)"
                        )
                    }),
            }
        };
        let mut keys: Vec<String> = circuit_keys(&model.line).into_values().collect();
        keys.sort();
        keys.dedup();
        let t = &template.cases;
        let mut out = Self::default();
        for k in keys {
            let own = choice.get(&k);
            let name = if k.is_empty() {
                "earth wires".to_owned()
            } else {
                k.clone()
            };
            let default = if k.is_empty() {
                &t.earth_wires
            } else {
                &t.conductors
            };
            let drawn = own.and_then(|c| c.drawn.as_ref()).or(default.as_ref());
            let stringing = own
                .and_then(|c| c.stringing.as_ref())
                .or(t.stringing.as_ref());
            out.drawn
                .insert(k.clone(), pick(drawn, &format!("{name}, drawn"))?);
            out.stringing
                .insert(k, pick(stringing, &format!("{name}, stringing"))?);
        }
        if plan_submission {
            out.waiting = (0..model.cases.len())
                .filter(|&k| !model.cases[k].ready)
                .collect();
            if out.waiting.is_empty() {
                out.plan = Some(self::plan_submission(model));
            }
        }
        Ok(out)
    }

    /// The cases to solve for them (with the preset, every case until it
    /// has chosen).
    pub fn needed(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self
            .drawn
            .values()
            .chain(self.stringing.values())
            .flatten()
            .copied()
            .chain(self.waiting.iter().copied())
            .chain(
                self.plan
                    .iter()
                    .flat_map(|p| p.by_section.values().copied()),
            )
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Whether any circuit is drawn in a case other than the one shown.
    pub fn mixed(&self) -> bool {
        self.drawn.values().any(Option::is_some)
            || self.plan.as_ref().is_some_and(|p| !p.by_section.is_empty())
    }

    /// The case section `section` (of circuit key `key`) is drawn in: the
    /// preset's, else its circuit's (none: the case shown).
    pub fn drawn_for(&self, section: &str, key: &str) -> Option<usize> {
        self.plan
            .as_ref()
            .and_then(|p| p.by_section.get(section).copied())
            .or_else(|| self.drawn.get(key).copied().flatten())
    }
}

/// The weather case the profile's side lines under the lowest arm take
/// the wires from: the case shown when it has no wind, else the first
/// without wind (none: every case has wind).
fn still_case(model: &Model, case: usize) -> Option<usize> {
    let wind: Vec<bool> = model
        .cases
        .iter()
        .map(|c| c.case.wind_pressure.si() != 0.0)
        .collect();
    ohl_drawing::side_lines::still_case(&wind, case)
}

/// The weather cases a sheet takes the wires of the case shown from
/// (`case`, the others shown with it, the sections' own): solved for the
/// **whole line** before anything is drawn, whatever the routes worked on
/// (Versions › Working on…).
pub fn shown_cases(model: &Model, case: usize) -> std::collections::BTreeSet<usize> {
    let mut v: std::collections::BTreeSet<usize> = model.shown(case).into_iter().collect();
    v.insert(case);
    if model.cases_shown == crate::model::CasesShown::PerSection {
        v.extend(model.display_cases().values().flatten().copied());
    }
    v.extend(model.result_case.as_ref().and_then(|r| r.case));
    v.retain(|k| *k < model.cases.len());
    v
}

/// The weather case to solve for the profile sheets' side lines when
/// `sheet` over template `t` asks for those under the lowest arm
/// ([`still_case`]; none: not asked for, or every case has wind).
pub fn still_wanted(
    model: &Model,
    case: usize,
    sheet: &SheetChoice,
    t: &ohl_drawing::SheetTemplate,
) -> Option<usize> {
    (sheet.profile_line_mode(t) == ohl_drawing::ProfileLines::LowestArm)
        .then(|| still_case(model, case))
        .flatten()
}

/// The sections solved in still air ([`still_case`]) when `options` ask
/// for the side lines under the lowest arm (else none; none too when
/// every case has wind: the sheets then say so); an error while that
/// case is being solved.
fn still_shapes(
    model: &Model,
    case: usize,
    options: &ohl_drawing::Options,
) -> Result<Option<Vec<SectionShape>>, String> {
    if options.profile_line_mode() != ohl_drawing::ProfileLines::LowestArm {
        return Ok(None);
    }
    match still_case(model, case).and_then(|k| model.cases.get(k)) {
        Some(c) if c.ready => Ok(Some(c.shapes.clone())),
        Some(c) => Err(format!(
            "weather case \"{}\" (still air, for the profile's side lines) is being solved: the \
             sheets follow once it is",
            c.case.name
        )),
        None => Ok(None),
    }
}

/// The sections and jumpers of the model's line that are not among those
/// drawn (`drawn`: the case's name, the sections, the jumpers) because they
/// did not solve, with why: in that case, else in the one they are drawn in.
fn not_solved_in(
    model: &Model,
    drawn: &(String, Vec<SectionShape>, Vec<JumperShape>),
) -> Vec<(String, String)> {
    let (name, shapes, jumpers) = drawn;
    let there: std::collections::HashSet<&str> = shapes
        .iter()
        .map(|s| s.section.as_str())
        .chain(jumpers.iter().map(|j| j.jumper.as_str()))
        .collect();
    let of = |own: bool| {
        model
            .cases
            .iter()
            .filter(move |c| (&c.case.name == name) == own)
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for (id, why) in of(true).chain(of(false)).flat_map(|c| c.not_solved()) {
        if !there.contains(id.as_str()) && !out.iter().any(|o| o.0 == id) {
            out.push((id, why));
        }
    }
    out
}

/// What an export needs, taken from the model (sent to the background).
pub struct Input {
    /// The line.
    pub line: Line,
    /// Its structure types' bodies (levels 2 and 3: members drawn on their
    /// own layer).
    pub bodies: Arc<ohl_structures_fe::drawn::Bodies>,
    /// Routes to draw.
    pub routes: Vec<AlignmentView>,
    /// Solved cases: name, sections, jumpers; the first drawn solid.
    pub cases: Vec<(String, Vec<SectionShape>, Vec<JumperShape>)>,
    /// Ground surface.
    pub ground: Option<Arc<Terrain>>,
    /// What the ground and the LiDAR points drawn are without: files of an
    /// import gone on without.
    pub missing: Vec<String>,
    /// Drawing options (without the station range: set per route).
    pub options: ohl_drawing::Options,
    /// Station range.
    pub range: Option<[f64; 2]>,
    /// Further station ranges, each its own series of sheets
    /// ([`ohl_drawing::Options::more_stations`]).
    pub more_ranges: Vec<[f64; 2]>,
    /// Formats and sheets.
    pub export: Export,
    /// With the optimised layout: one paper for every route.
    pub same_paper: bool,
    /// Isoclearance lines on the plan.
    pub isoclearance: Option<Arc<IsoLines>>,
    /// Violation markers: point, label.
    pub markers: Arc<Vec<([f64; 3], String)>>,
    /// Other versions of the line drawn with it.
    pub versions: Vec<Version>,
    /// The wires of the line and its versions that are not drawn because
    /// they did not solve, with why ([`ohl_drawing::not_drawn`]).
    pub not_drawn: Vec<String>,
    /// What the types add to the structures' tops, where a sheet writes
    /// their heights.
    pub tops: Tops,
    /// LiDAR points loaded of the classes drawn: (x, y, z), class (none
    /// unless the template draws them).
    pub lidar: Arc<Vec<([f64; 3], u8)>>,
    /// The stringing case(s) and the sections solved in them (the
    /// `stringing` band; none: no stringing case chosen).
    pub stringing: Option<(String, Vec<SectionShape>)>,
    /// The sections solved in still air, for the profile's side lines
    /// under the lowest arm ([`still_shapes`]; none: not asked for, or no
    /// case without wind).
    pub still: Option<Vec<SectionShape>>,
    /// The project's drawings drawn under the plan: name, drawing (none
    /// unless the template or the window asks).
    pub plan_drawings: Vec<(String, Arc<ohl_background::Drawing>)>,
    /// The project's drawings drawn under the key map (none unless asked).
    pub key_drawings: Vec<(String, Arc<ohl_background::Drawing>)>,
    /// The project's drawings drawn under the route and situation plans
    /// (every one; none unless those plans are asked: [`Input::for_plans`]).
    pub map_drawings: Vec<(String, Arc<ohl_background::Drawing>)>,
    /// The project file whose orthophotos are drawn under the plan and
    /// the image layers (none: every one); none unless asked.
    pub plan_photo: Option<(PathBuf, Option<Vec<String>>)>,
    /// The orthophotos, opened when first drawn (in the background): the
    /// layers in words and where they are read; none: none there.
    photo_source: PhotoSource,
    /// Output folder.
    pub out: PathBuf,
    /// The name the files take in place of the application's (empty:
    /// the application's).
    pub name: String,
}

/// The orthophotos under the plan, opened once.
type PhotoSource =
    std::sync::OnceLock<Option<(String, Arc<dyn ohl_drawing::background::PhotoSource>)>>;

/// Another version of the line drawn with it: a project line in its role,
/// solved in the cases drawn (name, sections, jumpers).
pub struct Version {
    /// The project line.
    pub name: String,
    /// Its role.
    pub role: String,
    /// Its label.
    pub label: String,
    /// Its line.
    pub line: Line,
    /// Solved in each case drawn.
    pub solved: Vec<(String, Vec<SectionShape>, Vec<JumperShape>)>,
    /// What its types add to its structures' tops (none asked for: nothing).
    pub tops: Tops,
}

/// What the types of the line worked on add to its structures' highest points:
/// their equipment, their poles.
fn tops(model: &Model) -> Tops {
    (model.types.as_ref())
        .filter(|_| model.type_index.adds_to_heights())
        .map_or_else(Tops::default, |(types, _)| {
            Tops::of_line(&model.line, types)
        })
}

/// [`tops`] of the branch `name`, whose line is `line`: by its own structure
/// types where they differ.
///
/// Expected cost: its structure types read when they differ.
fn tops_of_branch(model: &Model, name: &str, line: &Line) -> Result<Tops, String> {
    let own = model.line_libraries(name)?.types;
    Ok((own.as_ref().or(model.types.as_ref()))
        .map_or_else(Tops::default, |(types, _)| Tops::of_line(line, types)))
}

/// The tables the annotations `list` place on the sheets (roadmap O26
/// item 2), made from `model`'s line as saved, its project's check
/// reports and the checks' ground ([`ohl_reports::sheet_tables`]); none
/// placed: none made.
pub fn sheet_tables(
    model: &Model,
    list: &[ohl_drawing::annotation::SheetAnnotation],
    appendix: &[String],
) -> ohl_drawing::inset::Tables {
    let keys = ohl_drawing::inset::sources_with(list, appendix);
    if keys.is_empty() {
        return Default::default();
    }
    let ground = model.ground_for_checks();
    let words = crate::reports::ground_words(model);
    // The parts library read only when a table takes it.
    let parts = if keys.iter().any(|k| k.trim() == "parts") {
        crate::parts_bill::library_or_why(model)
    } else {
        Err(String::new())
    };
    ohl_reports::sheet_tables::tables(
        &keys,
        &model.line,
        model.session(),
        ground.as_deref().map(|t| ohl_reports::Ground {
            terrain: t,
            words: &words,
        }),
        Some(&model.library),
        parts.as_ref().map_err(String::as_str),
        (
            &model.type_index.on_line(&model.line),
            &match keys.iter().any(|k| k.trim() == "heights") {
                true => tops(model),
                false => Tops::default(),
            },
        ),
    )
}

/// The branch `v` drawn beside the line worked on, solved in the cases drawn
/// (`cases`, by name): as shown next to the line when it is, else read here. What
/// did not solve is added to `not_drawn`.
///
/// Expected cost: none solved again of a branch shown in those cases; else its
/// structures resolved and the whole line solved once per case.
pub(crate) fn version_of(
    model: &Model,
    v: &crate::sheet_ui::VersionChoice,
    cases: &[(String, Vec<SectionShape>, Vec<JumperShape>)],
    not_drawn: &mut Vec<(String, String)>,
) -> Result<Version, String> {
    let shown = model.other_lines.iter().find(|o| o.name == v.line);
    let (line, own) = match shown {
        Some(o) => (Line::clone(&o.line), o.library.clone()),
        // Its own libraries (2026-12-31: this line's, before).
        None => {
            let (mut line, own) = model.branch_line(&v.line)?;
            let weather: Vec<ohl_weather::WeatherCase> =
                model.cases.iter().map(|c| c.case.clone()).collect();
            line.set_weather_cases(&weather);
            (line, own.cables)
        }
    };
    let library = own.as_ref().unwrap_or(&model.library);
    let mut solved = Vec::new();
    for (name, _, _) in cases {
        let Some(k) = model.cases.iter().position(|c| &c.case.name == name) else {
            continue;
        };
        let case = || model.cases[k].case.clone();
        let here;
        let s: &crate::model::Solved = match shown {
            // As the main line and the views draw it: as it is given
            // (2026-12-15).
            Some(o) => match o.cases.get(k) {
                Some(c) if c.solved_as_shown() => c,
                // Not solved in that case yet (shown in others).
                Some(_) => {
                    here = crate::model::Solved::as_shown(&line, library, case());
                    &here
                }
                None => continue,
            },
            None => {
                here = crate::model::Solved::new(&line, library, case());
                &here
            }
        };
        not_drawn.extend(ohl_drawing::not_drawn(&v.line, name, &s.not_solved()));
        solved.push((name.clone(), s.shapes.clone(), s.jumpers.clone()));
    }
    Ok(Version {
        name: v.line.clone(),
        role: v.role.clone(),
        label: if v.label.is_empty() {
            "{name}".into()
        } else {
            v.label.clone()
        },
        line,
        solved,
        tops: Tops::default(),
    })
}

impl Input {
    /// The export the window asks for, from `model` showing case `case`.
    pub fn new(model: &Model, case: usize, w: &DrawingsWindow) -> Result<Self, String> {
        let out = w.out.clone().ok_or("choose an output folder")?;
        if w.formats.is_empty() {
            return Err("tick a format".into());
        }
        Self::prepare(model, case, w, out, true)
    }

    /// The export of `w` into `out`, the folder and formats not checked;
    /// without `template_cases` every wire in the case shown (the phase
    /// plan, a schematic: no case to wait for).
    fn prepare(
        model: &Model,
        case: usize,
        w: &DrawingsWindow,
        out: PathBuf,
        template_cases: bool,
    ) -> Result<Self, String> {
        model.ground_waits().map_or(Ok(()), Err)?;
        let break_clearance = ohl_drawing::check_break_clearance(w.break_clearance)?;
        if !(w.line_width.is_finite() && w.line_width > 0.0) {
            return Err(format!(
                "line width ±{} m: give a positive width",
                w.line_width
            ));
        }
        let all = model.line.alignment_views();
        let routes = match w.route {
            Some(k) => vec![all.get(k).ok_or("no such route")?.clone()],
            None => all,
        };
        if routes.is_empty() {
            return Err("the line has no route".into());
        }
        let template = crate::sheet_ui::resolve(model, &w.sheet.template, &w.plugin_templates)?;
        // Resolved here: the other plans write the sheets' version.
        let dxf = w.dxf_version.unwrap_or(template.dxf.version);
        let mut optimise = None;
        let page = match w.page.as_str() {
            "" => None,
            "template" if template.optimise().is_some() => {
                optimise = template.optimise();
                None
            }
            "template" => Some(
                template
                    .page()
                    .ok_or("the sheet template gives no page format: choose one")?,
            ),
            "optimised" => {
                optimise = Some(w.optimise()?);
                None
            }
            p => Some(ohl_drawing::page_format(p).ok_or("unknown sheet format")?),
        };
        let page = page.map(|p| if w.sheet.portrait { p.portrait() } else { p });
        // The cases per circuit (the window's over the template's): the
        // first drawing's wires each in their circuit's case, and the
        // stringing band's tensions.
        let picks = if template_cases {
            SheetCases::of(
                model,
                &template,
                &w.sheet.circuit_cases,
                w.sheet.plan_submission,
            )?
        } else {
            SheetCases::default()
        };
        if !picks.waiting.is_empty() {
            return Err(format!(
                "{} of {} weather cases are being solved (Plan submission compares the sags of \
                 every case): the sheets follow once they are",
                picks.waiting.len(),
                model.cases.len()
            ));
        }
        let solved_case = |k: usize| -> Result<&crate::model::Solved, String> {
            let c = model.cases.get(k).ok_or("no such weather case")?;
            if c.ready {
                Ok(c)
            } else {
                Err(format!(
                    "weather case \"{}\" is being solved: the sheets follow once it is",
                    c.case.name
                ))
            }
        };
        // The cases the views' wires are taken from, the whole line: with
        // routes ticked the views hold those routes' only.
        for k in shown_cases(model, case) {
            solved_case(k)?;
        }
        let circuit_keys = circuit_keys(&model.line);
        let key_of = |id: &str| circuit_keys.get(id).cloned().unwrap_or_default();
        // A jumper's case: that of the section at its first wire end.
        let jumper_case = |id: &str| {
            let j = model.line.jumpers.iter().find(|j| j.id == id)?;
            let ohl_line::JumperEnd::Wire(p) = &j.from else {
                return None;
            };
            let s = model.line.sections.iter().find(|s| s.points.contains(p))?;
            picks.drawn_for(&s.id, &key_of(&s.id))
        };
        let first_mixed = if picks.mixed() {
            let mut names: Vec<String> = Vec::new();
            let mut shapes = Vec::new();
            let mut swapped = std::collections::BTreeSet::new();
            for s in model.shapes_shown(case) {
                match picks.drawn_for(&s.section, &key_of(&s.section)) {
                    Some(_) if swapped.contains(&s.section) => {}
                    Some(k) if k != case => {
                        swapped.insert(s.section.clone());
                        let c = solved_case(k)?;
                        if !names.contains(&c.case.name) {
                            names.push(c.case.name.clone());
                        }
                        shapes.extend(c.shapes.iter().find(|y| y.section == s.section).cloned());
                    }
                    _ => {
                        let n = &model.cases[case].case.name;
                        if !names.contains(n) {
                            names.push(n.clone());
                        }
                        shapes.push(s);
                    }
                }
            }
            let mut jumpers = Vec::new();
            for j in &model.cases[case].jumpers {
                match jumper_case(&j.jumper) {
                    Some(k) if k != case => jumpers.extend(
                        solved_case(k)?
                            .jumpers
                            .iter()
                            .find(|y| y.jumper == j.jumper)
                            .cloned(),
                    ),
                    _ => jumpers.push(j.clone()),
                }
            }
            Some((names.join(" / "), shapes, jumpers))
        } else {
            None
        };
        let stringing = if picks.stringing.values().any(Option::is_some) {
            let mut names: Vec<String> = Vec::new();
            let mut shapes = Vec::new();
            for s in &model.line.sections {
                if let Some(k) = picks.stringing.get(&key_of(&s.id)).copied().flatten() {
                    let c = solved_case(k)?;
                    if !names.contains(&c.case.name) {
                        names.push(c.case.name.clone());
                    }
                    shapes.extend(c.shapes.iter().find(|y| y.section == s.id).cloned());
                }
            }
            Some((names.join(" / "), shapes))
        } else {
            None
        };
        // The case shown first (solid), then every other one: each solved
        // first (in the background while the window is open, `show`),
        // the sheets waiting for them — never a case left out unsaid.
        let mut order = vec![case];
        if w.all_cases {
            let pending = model.cases.iter().filter(|c| !c.ready).count();
            if pending > 0 {
                return Err(format!(
                    "{pending} of {} weather cases are being solved (the other weather cases \
                     drawn too): the sheets follow once they are",
                    model.cases.len()
                ));
            }
            order.extend((0..model.cases.len()).filter(|&k| k != case));
        }
        // The case shown as the views show it (each section in its display
        // cases); every other case from its own solution, as it is given
        // (one side; the other is a case of its own).
        let cases: Vec<_> = order
            .into_iter()
            .enumerate()
            .filter_map(|(i, k)| {
                let solved = model.cases.get(k)?;
                if i == 0
                    && let Some(f) = &first_mixed
                {
                    return Some(f.clone());
                }
                let (shapes, jumpers) = if i == 0 {
                    (model.shapes_shown(k), solved.jumpers.clone())
                } else {
                    (solved.shapes.clone(), solved.jumpers.clone())
                };
                Some((solved.case.name.clone(), shapes, jumpers))
            })
            .collect();
        // Their wires that did not solve: named on the sheets, with why in
        // the messages.
        let mut not_drawn: Vec<(String, String)> = cases
            .iter()
            .filter_map(|c| {
                let failed = not_solved_in(model, c);
                ohl_drawing::not_drawn(&model.line.name, &c.0, &failed)
            })
            .collect();
        let first = cases.first().ok_or("no solved weather case")?;
        let names: Vec<String> = cases
            .iter()
            .enumerate()
            .map(|(k, c)| match k {
                0 => format!("{} (solid)", c.0),
                _ => format!("{} ({})", c.0, ohl_drawing::case_dash_name(k)),
            })
            .collect();
        let mut title = vec![
            model.line.name.clone(),
            if names.len() > 1 {
                format!("Weather cases: {}", names.join(", "))
            } else {
                format!("Weather case: {}", first.0)
            },
        ];
        // The preset said on the sheet (help review, question 29).
        if let Some(p) = picks.plan.as_ref().filter(|p| !p.note.is_empty()) {
            title.push(p.note.clone());
        }
        let logos = w
            .logos
            .iter()
            .map(|(file, width)| {
                let file = crate::named_files::logo(&model.sources.file, file)?;
                ohl_drawing::Logo::from_file(&file, *width)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let ground_rules = chosen_ground_rules(&w.ground_rules, w.ground_rule.as_deref());
        let clearance = match ground_rule_clearance(&ground_rules, &model.line_voltages()) {
            Some((d, _)) if w.clearance_rule => Some(d),
            _ => w.clearance,
        };
        let s = &w.sheet;
        let conductor_clearance = if s.conductor_clearance || template.conductor_clearance.show {
            ohl_drawing::curves::conductor_clearances(&model.line, &ground_rules).0
        } else {
            Vec::new()
        };
        let line_name = model
            .session()
            .map_or(String::new(), |x| x.current_line().to_owned());
        let project = model.sources.file.file_name().map_or(String::new(), |n| {
            n.to_string_lossy()
                .split('.')
                .next()
                .unwrap_or_default()
                .to_owned()
        });
        // Other versions: project lines, solved in the cases drawn (those
        // shown next to the line already solved).
        let mut versions = Vec::new();
        for v in &s.versions {
            versions.push(version_of(model, v, &cases, &mut not_drawn)?);
        }
        title.extend(not_drawn.iter().map(|n| n.0.clone()));
        // The annotations drawn by hand and the tables they place, made
        // from the line as saved and the reports kept with it.
        let annotations = crate::sheet_annotate::of_model(model);
        let tables = sheet_tables(model, &annotations, &s.fields.pages.appendix);
        let mut options = ohl_drawing::Options {
            horizontal_scale: w.hscale,
            vertical_scale: w.vscale,
            clearance,
            title,
            plan: !w.profile_only,
            plan_view: w.plan_view,
            plan_half_width: w.line_width,
            break_clearance,
            side_offsets: w.side_offsets.clone(),
            plan_offset_scale: w.plan_scale,
            logos,
            fields: s.fields.clone(),
            info: ohl_drawing::SheetInfo {
                project,
                line: if line_name.is_empty() {
                    model.line.name.clone()
                } else {
                    line_name
                },
                crs: model.line.crs.clone(),
                date: ohl_drawing::today(),
                cases: cases
                    .iter()
                    .map(|c| c.0.clone())
                    .collect::<Vec<_>>()
                    .join(", "),
                height_datum: model.line.height_datum_label(),
            },
            role: (!s.role.is_empty()).then(|| s.role.clone()),
            corridor: s.corridor,
            profile_lines: s.profile_line_choice(&template)?,
            profile_circuits: s.profile_circuits.clone(),
            conductor_clearance,
            bands: s.bands,
            lidar_classes: s
                .lidar_classes
                .as_deref()
                .map(crate::sheet_ui::parse_classes)
                .transpose()?,
            class_names: model
                .scheme
                .classes
                .iter()
                .map(|c| {
                    (
                        c.code,
                        (
                            c.name.clone(),
                            crate::scene::class_color(&model.scheme, c.code),
                        ),
                    )
                })
                .collect(),
            annotations: Arc::new(annotations),
            tables: Arc::new(tables),
            ..Default::default()
        }
        .with_template(template);
        // The structures' material lists (roadmap O26 item 4), from the
        // line as saved, when the template shows them.
        // The parts form from the parts library (O31 part 2).
        if options.template.structure_materials.show {
            let lists = if options.template.structure_materials.form
                == ohl_drawing::materials::Form::Parts
            {
                let parts = crate::parts_bill::library_or_why(model);
                ohl_reports::sheet_tables::materials_with_parts(
                    &model.line,
                    parts.as_ref().map_err(String::as_str),
                )
            } else {
                ohl_reports::sheet_tables::materials(&model.line)
            };
            options.materials = Some(Arc::new(lists));
        }
        // The LiDAR points loaded (the project's point budget), of the
        // classes drawn: each route keeps those within its corridor.
        let lidar = if options.draws_lidar() {
            let mut wanted = [false; 256];
            for c in options.lidar_class_list() {
                wanted[c as usize] = true;
            }
            Arc::new(
                model
                    .points
                    .iter()
                    .filter(|(_, c)| wanted[*c as usize])
                    .map(|(q, c)| {
                        (
                            [0, 1, 2].map(|k| model.origin[k] + f64::from(q[k]) / 1000.0),
                            *c,
                        )
                    })
                    .collect(),
            )
        } else {
            Arc::default()
        };
        // The window's elevations over the template's when it sets them.
        if w.elevations.place != ohl_drawing::ElevationPlace::Off {
            options.elevations.place = w.elevations.place;
            options.elevations.offset_mm = w.elevations.offset_mm;
            options.elevations.rotation_deg = w.elevations.rotation_deg;
        }
        if s.elevation_scale.is_some() {
            options.elevations.scale = s.elevation_scale;
        }
        if !s.elevation_labels.is_empty() {
            options.elevations.labels = ohl_drawing::ElevationLabels::parse(&s.elevation_labels)?;
        }
        if let Some(stick) = s.elevation_stick {
            options.elevations.stick = stick;
        }
        // The project's drawings and orthophotos under the plan: the
        // window's ticks over the template's choice. The drawings are
        // those read with the project; the orthophotos' tiles are read
        // from the project file as the sheets are drawn (in the
        // background).
        options.background_drawings = s.background_drawings;
        options.background_photo = s.background_photo;
        options.key_map_drawings = s.key_map_drawings;
        options.key_map_photo = s.key_map_photo;
        let chosen = options.plan_drawings();
        let plan_drawings = model
            .backgrounds
            .drawings
            .iter()
            .filter(|d| chosen.takes(&d.info.name))
            .map(|d| (d.info.name.clone(), d.drawing.clone()))
            .collect();
        // The key map's: every drawing of the project, north up.
        let key_drawings = if options.key_map_drawings_on() {
            model
                .backgrounds
                .drawings
                .iter()
                .map(|d| (d.info.name.clone(), d.drawing.clone()))
                .collect()
        } else {
            Vec::new()
        };
        let photos = options.plan_photos();
        let key_photo = options.key_map_photo_on();
        let plan_photo =
            ((photos.on() || key_photo) && !model.backgrounds.images.is_empty()).then(|| {
                (
                    model.sources.file.clone(),
                    // The plan's layers; the key map's alone: the maps,
                    // else every one.
                    if photos.on() {
                        photos.names().map(<[String]>::to_vec)
                    } else {
                        model.backgrounds.plan_layers()
                    },
                )
            });
        // On the sheets themselves too: they are what is passed on.
        options.not_all_checked = crate::check_ground::missing_drawn(model, options.draws_lidar());
        // The heights written: with the equipment on the structures.
        let mut own_tops = Tops::default();
        if options.writes_heights() {
            own_tops = tops(model);
            for v in &mut versions {
                v.tops = tops_of_branch(model, &v.name, &v.line)?;
            }
            let all = std::iter::once(&own_tops).chain(versions.iter().map(|v| &v.tops));
            options.also_not_all_checked(all.filter_map(Tops::on_sheets).next());
        }
        Ok(Self {
            tops: own_tops,
            line: ohl_line::Line::clone(&model.line),
            bodies: model.bodies.clone(),
            routes,
            ground: model.ground.clone(),
            missing: crate::check_ground::missing_shown(model, options.draws_lidar()),
            still: still_shapes(model, case, &options)?,
            options,
            versions,
            markers: if w.markers_on {
                w.markers.clone()
            } else {
                Arc::default()
            },
            range: w.range.then_some([w.from.min(w.to), w.from.max(w.to)]),
            more_ranges: if w.range {
                w.more_ranges.clone()
            } else {
                Vec::new()
            },
            export: Export {
                formats: w.formats.clone(),
                page,
                optimise,
                dpi: w.dpi,
                dxf: Some(dxf),
                ..Export::default()
            },
            same_paper: w.same_paper,
            cases,
            isoclearance: w.isoclearance.clone(),
            lidar,
            stringing,
            not_drawn: not_drawn.into_iter().map(|n| n.1).collect(),
            plan_drawings,
            key_drawings,
            map_drawings: Vec::new(),
            plan_photo,
            photo_source: PhotoSource::new(),
            out,
            name: w.sheet.name.trim().to_owned(),
        })
    }

    /// The orthophotos under the plan, opened on first use (none: none
    /// asked for, or none of the layers asked for in the project).
    fn photo(&self) -> Option<&(String, Arc<dyn ohl_drawing::background::PhotoSource>)> {
        self.photo_source
            .get_or_init(|| {
                let (file, layers) = self.plan_photo.as_ref()?;
                let mosaic = ohl_background::Mosaic::open(file, layers.as_deref())
                    .ok()
                    .flatten()?;
                let name = mosaic.layers().join(", ");
                Some((
                    name,
                    Arc::new(mosaic) as Arc<dyn ohl_drawing::background::PhotoSource>,
                ))
            })
            .as_ref()
    }

    /// The drawing data of `route` ([`Self::drawing`]) with the project's
    /// drawings and orthophotos under the plan, when asked for (what the
    /// sheets draw; the layout does not depend on them).
    ///
    /// Expected cost: the drawings' lines near the route straightened
    /// (≈ 1 µs per piece of 2 m and segment of the centreline).
    pub fn drawing_with_backgrounds(
        &self,
        route: &AlignmentView,
    ) -> Result<ohl_drawing::RouteDrawing, String> {
        let mut d = self.drawing(route)?;
        for (name, drawing) in &self.plan_drawings {
            d.add_background_drawing(name, drawing, self.options.background_half_width());
        }
        for (name, drawing) in &self.key_drawings {
            d.add_key_map_drawing(name, drawing);
        }
        // The route and situation plans': within 1 km, 5 cm apart.
        for (name, drawing) in &self.map_drawings {
            d.add_map_drawing(name, drawing, 1000.0, 0.05);
        }
        if let Some((name, source)) = self.photo() {
            d.set_photo(name, Some(source.clone()));
        }
        Ok(d)
    }

    /// The drawing data of `route`: the first case's wires solid, the
    /// others' dashed.
    pub fn drawing(&self, route: &AlignmentView) -> Result<ohl_drawing::RouteDrawing, String> {
        let (_, shapes, jumpers) = &self.cases[0];
        let mut d = ohl_drawing::build(
            &self.line,
            route,
            shapes,
            jumpers,
            self.ground.as_deref(),
            &self.markers,
            &self.options,
        )?;
        crate::scene::set_drawn_members(&mut d, &self.line, &self.bodies);
        if let Some((name, shapes)) = &self.stringing {
            d.set_stringing(&self.line, shapes, name);
        }
        // The sags of the wires as drawn (each circuit in its case).
        d.set_sags(&self.line, shapes);
        d.set_lowest_arm_lines(
            &self.line,
            route,
            self.still.as_deref(),
            self.ground.as_deref(),
            &self.options,
        );
        if !self.lidar.is_empty() {
            d.set_lidar(
                self.lidar.iter().copied(),
                &self.options.lidar_class_list(),
                self.options.lidar_half_width(),
            );
        }
        if let Some(lines) = &self.isoclearance {
            d.set_isoclearance(&lines.0, lines.1);
        }
        d.set_case(&self.cases[0].0);
        for (k, (name, shapes, jumpers)) in self.cases.iter().enumerate().skip(1) {
            let other =
                ohl_drawing::build(&self.line, route, shapes, jumpers, None, &[], &self.options)?;
            for mut w in other.wires {
                w.label = format!("{} — {name}", w.label);
                w.dash = Some(ohl_drawing::case_dash(k));
                w.case = name.clone();
                d.wires.push(w);
            }
        }
        d.not_drawn.clone_from(&self.not_drawn);
        for v in &self.versions {
            for (k, (case, shapes, jumpers)) in v.solved.iter().enumerate() {
                d.add_version(
                    &v.line,
                    shapes,
                    jumpers,
                    &v.name,
                    &v.role,
                    &v.label,
                    self.options.plan_half_width,
                    (case, (k > 0).then(|| ohl_drawing::case_dash(k))),
                );
            }
            v.tops.give(&mut d, Some(&v.name));
        }
        self.tops.give(&mut d, None);
        // What the project removes of an existing line, in its own role.
        let own: Vec<_> = self
            .cases
            .iter()
            .map(|(name, shapes, jumpers)| {
                (
                    name.as_str(),
                    &self.line,
                    shapes.as_slice(),
                    jumpers.as_slice(),
                )
            })
            .collect();
        d.split_removed(&self.options, &own);
        Ok(d)
    }

    /// The export, with the optimised layout narrowed to one paper (or
    /// one standard) for every route when [`Self::same_paper`] asks.
    ///
    /// Expected cost: the routes' drawing data and their candidates once
    /// more (seconds for a long line).
    pub fn common_export(&self, options: &ohl_drawing::Options) -> Result<Export, String> {
        let mut export = self.export.clone();
        if self.same_paper
            && self.routes.len() > 1
            && let Some(opt) = &self.export.optimise
        {
            let ds = self
                .routes
                .iter()
                .map(|r| self.drawing(r))
                .collect::<Result<Vec<_>, _>>()?;
            let all: Vec<_> = ds.iter().map(|d| (d, options)).collect();
            export.optimise = Some(ohl_drawing::paper::common_choice(&all, opt));
        }
        Ok(export)
    }

    /// The options of each route's drawings (with the station range).
    pub fn route_options(&self) -> ohl_drawing::Options {
        ohl_drawing::Options {
            stations: self.range,
            more_stations: self.more_ranges.clone(),
            ..self.options.clone()
        }
    }
}

/// The Profile sheets window's own page of the user guide (decided
/// 2026-11-13).
pub const SHEETS_GUIDE: &str = "user-guide/profile-sheets";

/// The Sheet preview window's section of the Profile sheets page (the
/// help review, decided 2026-12-06: every window opens its own section).
pub const SHEET_WINDOW_HELP: (&str, &str) =
    ("user-guide/profile-sheets", "the-sheet-preview-window");

/// The sheet preview over the views' section (View › Sheet preview, the
/// Profile page's Profile sheets menu).
pub const PREVIEW_MENU_HELP: (&str, &str) = ("user-guide/drawings", "sheet-preview");

/// Which of the other plans (Plans & sheets › Route plan…, Situation plans…, Phase plan…; decided 2026-10-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanKind {
    /// The route plan (north up, 1:5000 to 1:25 000).
    Route,
    /// The situation plans (north up, 1:500 to 1:2000).
    Situation,
    /// The phase plan (the structures where the arrangement changes).
    Phase,
}

impl PlanKind {
    /// In words.
    pub fn title(self) -> &'static str {
        match self {
            PlanKind::Route => "Route plan",
            PlanKind::Situation => "Situation plans",
            PlanKind::Phase => "Phase plan",
        }
    }
}

/// One of the other plans to write: which, its paper and, for the route
/// and situation plans, scale and backgrounds.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanRequest {
    /// Which plan.
    pub kind: PlanKind,
    /// Only this route (index in the line's routes), else every route.
    pub route: Option<usize>,
    /// Its paper (a standard size), or [`AUTOMATIC_PAPER`] (the route
    /// plan: the smallest that holds each route on one sheet).
    pub page: String,
    /// Its scale (1:…; the route and situation plans).
    pub scale: f64,
    /// The project's drawings under it.
    pub drawings: bool,
    /// The orthophotos under it.
    pub photo: bool,
    /// The corridor drawn at the line width.
    pub corridor: bool,
    /// The phase plan: alignments drawn together in one plan (decided
    /// 2026-11-03: "choose which routes and alignments are part of 1
    /// plan"); an alignment in none its own plan, as before.
    pub groups: Vec<PhaseGroup>,
}

/// The route plan's paper chosen per route ([`ohl_drawing::plans::map_paper`]:
/// the smallest A size, landscape or portrait, that holds the route on one
/// sheet at the plan's scale; else A0 with the fewest sheets; decided
/// 2026-11-13).
pub const AUTOMATIC_PAPER: &str = "automatic";

/// Alignments drawn in one phase plan.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct PhaseGroup {
    /// The plan's name (its files' and title's).
    pub name: String,
    /// The alignments, by id (drawn in the line's order).
    pub alignments: Vec<String>,
}

/// A name as a file name: letters, digits, `-` and `_`, the rest `-`.
fn file_safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if s.is_empty() { "plan".into() } else { s }
}

impl Input {
    /// The export of the other plans: the Profile sheets window's settings
    /// (template, title fields, routes, cases), every project drawing and
    /// the orthophotos read for the route and situation plans.
    pub fn for_plans(
        model: &Model,
        case: usize,
        w: &DrawingsWindow,
        out: PathBuf,
        req: &PlanRequest,
    ) -> Result<Self, String> {
        let phase = req.kind == PlanKind::Phase;
        // (These plans draw no profile: no side lines, no still-air case
        // to wait for.)
        let mut w = w.clone();
        w.route = req.route;
        w.sheet.profile_lines = Some(ohl_drawing::ProfileLines::Corridor.key().into());
        // The preset Plan submission is the profile's: the plans draw each
        // circuit in its case.
        w.sheet.plan_submission = false;
        let mut input = Self::prepare(model, case, &w, out, !phase)?;
        if req.kind != PlanKind::Phase {
            if req.drawings {
                input.map_drawings = model
                    .backgrounds
                    .drawings
                    .iter()
                    .map(|d| (d.info.name.clone(), d.drawing.clone()))
                    .collect();
            }
            // The route and situation plans: the maps, when the project
            // has any, else every layer (2026-10-25, roadmap O16).
            if req.photo && input.plan_photo.is_none() && !model.backgrounds.images.is_empty() {
                input.plan_photo =
                    Some((model.sources.file.clone(), model.backgrounds.plan_layers()));
            }
        }
        Ok(input)
    }
}

/// Writes plan `req` of every route of `input`, reporting progress per
/// route. Exit clause: 30 minutes per route.
pub fn run_plans(
    input: &Input,
    req: &PlanRequest,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    run_plans_kept(input, req, report, &mut Vec::new())
}

/// [`run_plans`], the sheets drawn added to `pages` when the export keeps
/// them ([`Export::keep_pages`]).
fn run_plans_kept(
    input: &Input,
    req: &PlanRequest,
    report: &dyn Fn(String, f32),
    pages: &mut Vec<ohl_drawing::model::Drawing>,
) -> Result<String, String> {
    let started = std::time::Instant::now();
    let budget =
        ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(30 * 60));
    // The automatic paper is the route plan's only; any other plan given
    // it (a plan set) takes A3, as before it existed.
    let automatic = req.page == AUTOMATIC_PAPER;
    let page = if automatic {
        ohl_drawing::page_format("A3").ok_or("paper A3: not a size")?
    } else {
        ohl_drawing::page_format(&req.page)
            .ok_or_else(|| format!("paper \"{}\": not a size", req.page))?
    };
    let mut notes = Vec::new();
    let options = input.route_options();
    let (mut files, mut warnings) = (0, input.missing.clone());
    // The phase plans of alignments drawn together first; the others
    // each its own as before.
    let grouped: Vec<&PhaseGroup> = if req.kind == PlanKind::Phase {
        req.groups
            .iter()
            .filter(|g| !g.alignments.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    // The plans written (a name given: each one's own after it when
    // there are several).
    let drawn = grouped.len()
        + input
            .routes
            .iter()
            .filter(|r| !grouped.iter().any(|g| g.alignments.contains(&r.id)))
            .count();
    for (k, g) in grouped.iter().enumerate() {
        report(
            format!("phase plan {} ({} of {})", g.name, k + 1, grouped.len()),
            0.0,
        );
        let mut ds = Vec::new();
        for route in input.routes.iter().filter(|r| g.alignments.contains(&r.id)) {
            ds.push(input.drawing_with_backgrounds(route)?);
        }
        for a in &g.alignments {
            if !input.routes.iter().any(|r| &r.id == a) {
                warnings.push(format!("phase plan {}: no alignment {a}", g.name));
            }
        }
        let Some(first) = ds.first() else {
            continue;
        };
        let mut first = first.clone();
        first.name = g.name.clone();
        let mut refs: Vec<&ohl_drawing::RouteDrawing> = vec![&first];
        refs.extend(ds.iter().skip(1));
        let sheets = ohl_drawing::plans::phase_plan_of(&refs, &options, &page);
        let stem = match ohl_drawing::export::named(&input.name, &g.name, drawn > 1) {
            s if s.is_empty() => format!("{}-phase-plan", file_safe(&g.name)),
            s => s,
        };
        let mut written = ohl_drawing::export::write_plan(
            sheets,
            &input.export,
            &stem,
            &format!("{} — {}", req.kind.title(), g.name),
            &input.out,
            &budget,
        )?;
        pages.append(&mut written.pages);
        files += written.files.len();
        warnings.extend(
            written
                .warnings
                .into_iter()
                .map(|w| format!("phase plan {}: {w}", g.name)),
        );
    }
    let alone: Vec<&AlignmentView> = input
        .routes
        .iter()
        .filter(|r| !grouped.iter().any(|g| g.alignments.contains(&r.id)))
        .collect();
    let n = alone.len();
    for (r, route) in alone.into_iter().enumerate() {
        let named = ohl_drawing::export::named(&input.name, &route.id, drawn > 1);
        report(
            format!("route {} ({} of {n})", route.id, r + 1),
            r as f32 / n.max(1) as f32,
        );
        let d = input.drawing_with_backgrounds(route)?;
        let (sheets, what) = match req.kind {
            PlanKind::Phase => (
                ohl_drawing::plans::phase_plan(&d, &options, &page),
                "phase-plan",
            ),
            PlanKind::Route | PlanKind::Situation => {
                use ohl_drawing::plans::{MapKind, MapPlan, map_plan};
                let kind = if req.kind == PlanKind::Route {
                    MapKind::Route
                } else {
                    MapKind::Situation
                };
                let plan = MapPlan {
                    scale: req.scale,
                    drawings: req.drawings,
                    photo: req.photo.then_some(0.4),
                    ..MapPlan::new(kind, req.corridor.then_some(options.plan_half_width))
                };
                let chosen = (automatic && req.kind == PlanKind::Route)
                    .then(|| ohl_drawing::plans::map_paper(&d, &options, &plan))
                    .flatten();
                let page = match chosen {
                    Some((p, n)) => {
                        notes.push(if n == 1 {
                            format!(
                                "route {}: paper {}, the smallest that holds it on one sheet at 1:{}",
                                route.id,
                                p.name,
                                ohl_drawing::template::format_number(req.scale, "")
                            )
                        } else {
                            format!(
                                "route {}: no paper up to A0 holds it on one sheet at 1:{}: {}, {n} sheets",
                                route.id,
                                ohl_drawing::template::format_number(req.scale, ""),
                                p.name
                            )
                        });
                        p
                    }
                    None => page.clone(),
                };
                (map_plan(&d, &options, &page, &plan), kind.file_name())
            }
        };
        let mut written = ohl_drawing::export::write_plan(
            sheets,
            &input.export,
            &if named.is_empty() {
                format!("{}-{what}", route.id)
            } else {
                named
            },
            &format!("{} — {}", req.kind.title(), d.name),
            &input.out,
            &budget,
        )?;
        pages.append(&mut written.pages);
        files += written.files.len();
        warnings.extend(
            written
                .warnings
                .into_iter()
                .map(|w| format!("route {}: {w}", route.id)),
        );
    }
    report("done".into(), 1.0);
    let mut text = format!(
        "{}: {} written to {} in {:.1?}",
        req.kind.title(),
        crate::check_ui::count(files, "file"),
        input.out.display(),
        started.elapsed()
    );
    for n in notes {
        text.push('\n');
        text.push_str(&n);
    }
    for w in warnings {
        text.push_str("\n⚠ ");
        text.push_str(&w);
    }
    Ok(text)
}

/// The plan sets of the plugins `dirs` (name, folder): plugin, set name,
/// the set or why it does not read.
pub fn plugin_plan_sets(
    dirs: &[(String, PathBuf)],
) -> Vec<(
    String,
    String,
    Result<ohl_drawing::plan_set::PlanSet, String>,
)> {
    let mut out = Vec::new();
    for (plugin, dir) in dirs {
        match ohl_plugins::plan_sets(dir) {
            Ok(list) => {
                for (name, text) in list {
                    let set = ohl_drawing::plan_set::PlanSet::parse(&text)
                        .map_err(|e| format!("{plugin}/{name}: {e}"));
                    out.push((plugin.clone(), name, set));
                }
            }
            Err(e) => out.push((plugin.clone(), String::new(), Err(e.to_string()))),
        }
    }
    out
}

/// The template key of template `name` for a set of `plugin`: that
/// plugin's, else another plugin's of that name, else the project's.
pub fn set_template_key(w: &DrawingsWindow, plugin: &str, name: &str) -> String {
    let own = format!("plugin:{plugin}/{name}");
    if w.plugin_templates.iter().any(|(k, ..)| *k == own) {
        return own;
    }
    w.plugin_templates
        .iter()
        .map(|(k, ..)| k)
        .find(|k| k.starts_with("plugin:") && k.ends_with(&format!("/{name}")))
        .cloned()
        .unwrap_or_else(|| format!("project:{name}"))
}

/// What a set's drawing is written with: the export's input, and for a
/// plan its request (none: the profile sheets).
pub type SetJob = Vec<(String, Input, Option<PlanRequest>)>;

/// The inputs of plan set `set` (of `plugin`): each drawing with the
/// Profile sheets window's settings, a plan with its own template and
/// values (`plans`, from its window), the set's template, paper and scales
/// over them,
/// written in `formats` into `out`; their sheets kept for the set's one
/// PDF with `one_pdf` ([`run_plan_set`]). A set's second drawing of a
/// kind is named apart, `-2` after the route's name, its third `-3` …
/// (decided 2026-10-25).
#[allow(clippy::too_many_arguments)]
pub fn plan_set_inputs(
    model: &Model,
    case: usize,
    w: &DrawingsWindow,
    plans: &[(PlanKind, crate::plans_window::PlanSheet)],
    plugin: &str,
    set: &ohl_drawing::plan_set::PlanSet,
    formats: &[Format],
    one_pdf: bool,
    out: PathBuf,
    name: &str,
) -> Result<SetJob, String> {
    use ohl_drawing::plan_set::SetKind;
    let mut jobs = Vec::new();
    let suffixes = ohl_drawing::plan_set::suffixes(set);
    for (k, d) in set.drawings.iter().enumerate() {
        let keep = |mut input: Input| {
            input.export.keep_pages = one_pdf;
            input.export.suffix = suffixes[k].clone();
            // A name given to the set: before each drawing's own word.
            input.name = if name.is_empty() {
                String::new()
            } else {
                format!("{name}-{}", d.kind.as_str())
            };
            input
        };
        let at = |e: String| format!("{} drawing {} ({}): {e}", set.name, k + 1, d.kind.as_str());
        let mut ww = w.clone();
        ww.formats = formats.to_vec();
        // A plan its own plan's template and values (decided 2026-11-08),
        // the profile sheets the sheets window's; the set's template wins.
        let own = |kind: PlanKind| plans.iter().find(|(k, _)| *k == kind).map(|(_, s)| s);
        let kind_of = match d.kind {
            SetKind::Route => Some(PlanKind::Route),
            SetKind::Situation => Some(PlanKind::Situation),
            SetKind::Phase => Some(PlanKind::Phase),
            SetKind::Sheets => None,
        };
        if let Some(s) = kind_of.and_then(own) {
            ww.sheet.template = s.template.clone();
            ww.sheet.fields = s.fields.clone();
        }
        if let Some(t) = &d.template {
            ww.sheet.template = set_template_key(w, plugin, t);
        }
        match d.kind {
            SetKind::Sheets => {
                if let Some(p) = &d.page {
                    ww.page = p.clone();
                }
                if let Some(h) = d.scale {
                    ww.hscale = h;
                }
                if let Some(v) = d.vertical_scale {
                    ww.vscale = v;
                }
                let input = Input::new(model, case, &{
                    let mut x = ww;
                    x.out = Some(out.clone());
                    x
                })
                .map_err(at)?;
                jobs.push(("plan and profile".to_owned(), keep(input), None));
            }
            SetKind::Route | SetKind::Situation | SetKind::Phase => {
                let kind = match d.kind {
                    SetKind::Route => PlanKind::Route,
                    SetKind::Situation => PlanKind::Situation,
                    _ => PlanKind::Phase,
                };
                let req = PlanRequest {
                    kind,
                    route: ww.route,
                    page: d.page.clone().unwrap_or_else(|| "A3".into()),
                    scale: d.scale.unwrap_or(match kind {
                        PlanKind::Route => 10_000.0,
                        _ => 1000.0,
                    }),
                    drawings: true,
                    photo: true,
                    corridor: true,
                    groups: Vec::new(),
                };
                let input = Input::for_plans(model, case, &ww, out.clone(), &req).map_err(at)?;
                jobs.push((kind.title().to_lowercase(), keep(input), Some(req)));
            }
        }
    }
    Ok(jobs)
}

/// Writes every drawing of a plan set, in order, reporting progress; with
/// `one_pdf` (the set's name; its inputs made with it, [`plan_set_inputs`])
/// also every sheet of them, in order, into one PDF `<name>.pdf` in the
/// first drawing's folder. A continuous drawing (no paper) is not in it:
/// said in the result.
pub fn run_plan_set(
    jobs: &SetJob,
    one_pdf: Option<&str>,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    let n = jobs.len();
    let mut texts = Vec::new();
    let mut pages = Vec::new();
    for (k, (what, input, req)) in jobs.iter().enumerate() {
        let part = |t: String, f: f32| report(format!("{what}: {t}"), (k as f32 + f) / n as f32);
        let text = match req {
            None => run_kept(input, &part, &mut pages)?,
            Some(r) => run_plans_kept(input, r, &part, &mut pages)?,
        };
        texts.push(format!("{what} — {text}"));
        if one_pdf.is_some() && req.is_none() && !input.export.paged() {
            texts.push(format!(
                "⚠ {what}: one continuous drawing (no paper chosen): not in the one PDF"
            ));
        }
    }
    if let (Some(name), Some((_, input, _))) = (one_pdf, jobs.first()) {
        if pages.is_empty() {
            texts.push("⚠ one PDF: no sheets to put into it".into());
        } else {
            let path = ohl_drawing::export::write_one_pdf(&pages, name, &input.out)?;
            texts.push(format!(
                "one PDF — {} pages in {}",
                pages.len(),
                path.display()
            ));
        }
    }
    report("done".into(), 1.0);
    Ok(texts.join("\n"))
}

/// Writes the drawings of `input`, reporting progress per route.
///
/// Expected cost: under a second per route for SVG, DXF, PDF, CSV and
/// XML; ≈ 0.5 s per sheet for PNG. Exit clause: 30 minutes per route.
pub fn run(input: &Input, report: &dyn Fn(String, f32)) -> Result<String, String> {
    run_kept(input, report, &mut Vec::new())
}

/// [`run`], the sheets drawn added to `pages` when the export keeps them
/// ([`Export::keep_pages`]).
fn run_kept(
    input: &Input,
    report: &dyn Fn(String, f32),
    pages: &mut Vec<ohl_drawing::model::Drawing>,
) -> Result<String, String> {
    let started = std::time::Instant::now();
    let budget =
        ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(30 * 60));
    let (mut files, mut warnings) = (0, input.missing.clone());
    let n = input.routes.len();
    let options = input.route_options();
    let export = input.common_export(&options)?;
    for (r, route) in input.routes.iter().enumerate() {
        report(
            format!("route {} ({} of {n})", route.id, r + 1),
            r as f32 / n as f32,
        );
        let d = input.drawing_with_backgrounds(route)?;
        let named = ohl_drawing::export::Export {
            name: ohl_drawing::export::named(&input.name, &route.id, n > 1),
            ..export.clone()
        };
        let mut written =
            ohl_drawing::export::write_route(&d, &options, &named, &input.out, &budget)?;
        pages.append(&mut written.pages);
        if let Some(paper) = &written.paper {
            warnings.push(format!("route {}: optimised layout {paper}", route.id));
        }
        files += written.files.len();
        warnings.extend(
            written
                .warnings
                .into_iter()
                .map(|w| format!("route {}: {w}", route.id)),
        );
    }
    report("done".into(), 1.0);
    let mut text = format!(
        "{} written to {} in {:.1?}",
        crate::check_ui::count(files, "file"),
        input.out.display(),
        started.elapsed()
    );
    for w in warnings {
        text.push_str("\n⚠ ");
        text.push_str(&w);
    }
    Ok(text)
}

/// The pages of a set besides its sheets (roadmap O26 item 3,
/// [`ohl_drawing::pages`]): the title page on or off (the template's by
/// default), the project's notes, the appendix's tables in order.
fn set_pages_ui(
    ui: &mut egui::Ui,
    p: &mut ohl_drawing::template::SetPagesChoice,
    t: &ohl_drawing::SheetTemplate,
    model: &Model,
) {
    let spec = &t.set_pages;
    let mut title = p.title_page.unwrap_or(spec.title_page);
    if ui
        .checkbox(&mut title, "a title page with the drawing list")
        .on_hover_text(format!(
            "Sheet 0: the template's title lines and the list of every page of the set \
             (the template's choice: {})",
            if spec.title_page { "on" } else { "off" }
        ))
        .changed()
    {
        p.title_page = (title != spec.title_page).then_some(title);
    }
    ui.label("Notes (paragraphs parted by an empty line)")
        .on_hover_text(format!(
            "Written on notes pages 0.1, 0.2 … after the template's {} standard note(s); empty: \
         no notes pages unless the template has notes",
            spec.notes.len()
        ));
    ui.add(
        egui::TextEdit::multiline(&mut p.notes)
            .desired_rows(4)
            .desired_width(f32::INFINITY)
            .hint_text("e.g. Heights above the datum named in the title block."),
    );
    ui.label("Appendix (pages A1, A2 … after the sheets)")
        .on_hover_text(
            "Each table ticked, in the order ticked, from the line as saved and the check \
         reports kept with it; continued over as many pages as it needs. A report saved \
         before the line changed says OUT OF DATE on every page it is on.",
        );
    let offered = ohl_reports::sheet_tables::offered_appendix(model.session());
    for (key, name) in &offered {
        let mut on = p.appendix.contains(key);
        if ui.checkbox(&mut on, name).changed() {
            if on {
                p.appendix.push(key.clone());
            } else {
                p.appendix.retain(|k| k != key);
            }
        }
    }
    // A table chosen that is no longer offered (a report gone): said.
    let mut gone = None;
    for (k, key) in p.appendix.iter().enumerate() {
        if !offered.iter().any(|(o, _)| o == key) {
            ui.horizontal(|ui| {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("⚠ {key}: not available (the appendix says so)"),
                );
                if ui.small_button("×").on_hover_text("Remove it").clicked() {
                    gone = Some(k);
                }
            });
        }
    }
    if let Some(k) = gone {
        p.appendix.remove(k);
    }
}

/// The standard paper sizes as ticks, by standard: the sizes offered
/// and those the optimiser may choose (at least one stays ticked).
fn paper_sizes_ui(ui: &mut egui::Ui, ticked: &mut Vec<String>) {
    use ohl_drawing::paper::{PAPER_SIZES, Standard};
    for standard in [
        Standard::IsoA,
        Standard::IsoB,
        Standard::Ansi,
        Standard::Arch,
    ] {
        ui.label(egui::RichText::new(standard.name()).small().strong());
        ui.horizontal_wrapped(|ui| {
            for p in PAPER_SIZES.iter().filter(|p| p.standard == standard) {
                let mut on = ticked.iter().any(|t| t == p.name);
                let r = ui
                    .checkbox(&mut on, p.name)
                    .on_hover_text(format!("{:.0} × {:.0} mm", p.long, p.short));
                if r.changed() {
                    if on {
                        ticked.push(p.name.to_owned());
                    } else if ticked.len() > 1 {
                        ticked.retain(|t| t != p.name);
                    }
                }
            }
        });
    }
}

/// Resolution of the orthophoto under the plan in the sheet preview, dpi
/// (the preview is about 1600 pixels across the sheet: ≈ 100 dpi on A3,
/// 50 on A1).
const PREVIEW_PHOTO_DPI: f64 = 60.0;

/// A sheet drawn for the window as pixels (made in the background).
struct SheetPixels {
    /// Its size, mm.
    size: [f64; 2],
    /// How many sheets its route has.
    sheets: usize,
    /// The sheet shown (1-based).
    number: usize,
    /// Its route.
    route: String,
    /// The routes the export draws.
    routes: Vec<String>,
    /// The sheet's warnings.
    warnings: Vec<String>,
    /// [`SheetImage::fits_at`].
    fits_at: Option<f64>,
    /// Where its plan and profile are.
    place: Option<ohl_drawing::annotation::SheetPlace>,
    /// The set's pages besides its sheets.
    pages: SetPageList,
    /// The page shown instead of a sheet.
    page: Option<String>,
    /// Width and height, pixels.
    px: [usize; 2],
    /// RGBA, unmultiplied.
    rgba: Vec<u8>,
}

impl SheetPixels {
    /// On screen.
    fn image(self, ctx: &egui::Context) -> SheetImage {
        let image = egui::ColorImage::from_rgba_unmultiplied(self.px, &self.rgba);
        SheetImage {
            texture: ctx.load_texture("drawings-sheet-preview", image, Default::default()),
            size: self.size,
            sheets: self.sheets,
            number: self.number,
            route: self.route,
            routes: self.routes,
            warnings: self.warnings,
            fits_at: self.fits_at,
            place: self.place,
            pages: self.pages,
            page: self.page,
        }
    }
}

/// Sheet `n` of route `route` ([`DrawingsWindow::preview_route`], else the
/// first `input` draws) as pixels (about 1600 pixels wide), with the
/// route's sheet count and the sheet's warnings. A sheet past the route's
/// last shows the last. With `page`, that page of the set besides its
/// sheets (a title page `0`, notes `0.1` …, an appendix `A1` …) in place
/// of the sheet, when the set has it (else the sheet).
///
/// Expected cost: the route's drawing data and layout (well under a
/// second), the set's other pages when it has them (milliseconds: no sheet
/// drawn for them), the sheet drawn (≈ 0.05 s) and rendered (≈ 1 s for a
/// full A1 sheet); run in the background.
fn sheet_pixels(
    input: &Input,
    route: Option<&str>,
    n: usize,
    page: Option<&str>,
) -> Result<SheetPixels, String> {
    if !input.export.paged() {
        return Err("one continuous drawing: choose a sheet format to preview a sheet".into());
    }
    let mut options = input.route_options();
    let export = input.common_export(&options)?;
    // The orthophoto at the preview's resolution (about that of the
    // pixels on screen), not the export's.
    options.background_dpi = Some(
        PREVIEW_PHOTO_DPI.min(
            options
                .background_dpi
                .unwrap_or(options.template.plan_background.dpi),
        ),
    );
    let routes: Vec<String> = input.routes.iter().map(|r| r.id.clone()).collect();
    let route = route
        .and_then(|id| input.routes.iter().find(|r| r.id == id))
        .or(input.routes.first())
        .ok_or("no route")?;
    let d = input.drawing_with_backgrounds(route)?;
    // Laid out, then only the sheet shown drawn.
    type Draw<'a> = Box<dyn Fn(usize) -> Option<ohl_drawing::Sheet> + 'a>;
    let (layout, draw): (Vec<ohl_drawing::SheetLayout>, Draw) =
        match (&export.optimise, &export.page) {
            (Some(opt), _) => {
                let best = ohl_drawing::paper::best(&d, &options, opt)
                    .ok_or("no paper size to lay the sheets out on")?;
                let (d, options) = (&d, &options);
                (
                    best.layout.clone(),
                    Box::new(move |k| ohl_drawing::paper::draw_one(d, options, &best, k)),
                )
            }
            (None, Some(page)) => {
                let layout = ohl_drawing::sheet_layout(&d, &options, page);
                let (d, options, page) = (&d, &options, page.clone());
                (
                    layout,
                    Box::new(move |k| ohl_drawing::sheet(d, options, &page, k)),
                )
            }
            (None, None) => (Vec::new(), Box::new(|_| None)),
        };
    let count = layout.len();
    // The set's pages besides its sheets (a title page, notes, an
    // appendix), made from the layout without drawing the sheets.
    let set = ohl_drawing::pages::of_layout(&d, &options, &layout);
    let listed = |pages: &[ohl_drawing::pages::SetPage]| -> Vec<(String, String)> {
        pages
            .iter()
            .map(|p| (p.label.clone(), p.what.clone()))
            .collect()
    };
    let pages = (listed(&set.front), listed(&set.back));
    let number = n.clamp(1, count.max(1));
    // Too high for its panel: the scale at which the route's sheets fit.
    let fits_at = (page.is_none() && layout.get(number - 1).is_some_and(|s| s.too_high))
        .then(|| {
            ohl_drawing::vertical_scale_that_fits(&options, |o| {
                match (&export.optimise, &export.page) {
                    (Some(opt), _) => {
                        ohl_drawing::paper::best(&d, o, opt).map_or_else(Vec::new, |c| c.layout)
                    }
                    (None, Some(page)) => ohl_drawing::sheet_layout(&d, o, page),
                    (None, None) => Vec::new(),
                }
            })
        })
        .flatten();
    let other = page.and_then(|l| set.front.iter().chain(&set.back).find(|p| p.label == l));
    let (drawing, size, warnings, place, shown) = match other {
        Some(p) => (
            p.drawing.clone(),
            [p.page.width, p.page.height],
            p.warnings.clone(),
            None,
            Some(p.label.clone()),
        ),
        None => {
            let sheet = draw(number).ok_or_else(|| format!("route {} has no sheet", route.id))?;
            (
                sheet.drawing,
                [sheet.page.width, sheet.page.height],
                sheet.warnings,
                sheet.place,
                None,
            )
        }
    };
    let dpi = 1600.0 / (size[0] / 25.4);
    let (wpx, hpx, rgba) = ohl_drawing::png::render_rgba(&drawing, dpi, 4.0e6)?;
    Ok(SheetPixels {
        size,
        sheets: count,
        number,
        route: route.id.clone(),
        routes,
        warnings,
        fits_at,
        place,
        pages,
        page: shown,
        px: [wpx as usize, hpx as usize],
        rgba,
    })
}

/// Where the Sheet preview opens first, and how large: beside the Profile
/// sheets window, on the side with more room. Where there is too little (a
/// small screen) over the edge of that window, its values and Export clear.
fn preview_beside(ctx: &egui::Context) -> (egui::Pos2, egui::Vec2) {
    const GAP: f32 = 8.0;
    let screen = ctx.content_rect();
    let edge = egui::Rect::from_min_max(screen.right_top(), screen.right_top());
    let settings = crate::export_form::place(ctx, "Profile sheets").unwrap_or(edge);
    let (left, right) = (
        settings.left() - screen.left(),
        screen.right() - settings.right(),
    );
    // (Its margins and frame are not in a window's size.)
    let width = (left.max(right) - 2.0 * GAP - 16.0).clamp(440.0, 900.0);
    let x = if left >= right {
        screen.left() + GAP
    } else {
        (settings.right() + GAP).min(screen.right() - width - GAP - 16.0)
    };
    let y = settings.top().max(screen.top() + GAP);
    let height = (screen.bottom() - y - 60.0).clamp(300.0, 680.0);
    (egui::pos2(x, y), egui::vec2(width, height))
}

/// The **Plan** row of the settings grid: as the template says (none),
/// straightened along the route or the true plan; `template` the sheet
/// template chosen (its `[layout] plan_view`).
fn plan_view_row(
    ui: &mut egui::Ui,
    chosen: &mut Option<ohl_drawing::template::PlanView>,
    template: Option<&ohl_drawing::SheetTemplate>,
) {
    use ohl_drawing::template::PlanView;
    let own = template.map_or(PlanView::Straightened, |t| t.layout.plan_view);
    let words = |v: Option<PlanView>| match v {
        None => format!("as the template ({})", own.key()),
        Some(v) => v.words().to_owned(),
    };
    let help = |v: PlanView| match v {
        PlanView::Straightened => {
            "Station by offset: each station stands right above its place in the profile; at \
             a bend the ground is stretched or shown twice"
        }
        PlanView::True => {
            "The plan in project coordinates, each sheet turned so its chord runs along the \
             paper, at the horizontal scale both ways, a north arrow on each; on a bend a \
             station stands apart from its place in the profile (said on the sheet, ticks \
             with the stations on the axis); what leaves the panel is cut and warned. Same \
             time to draw"
        }
    };
    ui.label("Plan");
    egui::ComboBox::from_id_salt("drawings-plan-view")
        .selected_text(words(*chosen))
        .show_ui(ui, |ui| {
            for v in [None, Some(PlanView::Straightened), Some(PlanView::True)] {
                ui.selectable_value(chosen, v, words(v))
                    .on_hover_text(help(v.unwrap_or(own)));
            }
        })
        .response
        .on_hover_text(help(chosen.unwrap_or(own)));
    ui.end_row();
}

/// The **DXF version** row of the settings grid: as the template says
/// (none), R12 or R2010; `template` the sheet template chosen (its
/// `[dxf] version`).
fn dxf_version_row(
    ui: &mut egui::Ui,
    chosen: &mut Option<ohl_drawing::dxf::DxfVersion>,
    template: Option<&ohl_drawing::SheetTemplate>,
) {
    use ohl_drawing::dxf::DxfVersion;
    let own = template.map_or(DxfVersion::R12, |t| t.dxf.version);
    let words = |v: Option<DxfVersion>| match v {
        None => format!("as the template ({own})"),
        Some(v) => v.name().to_owned(),
    };
    ui.label("DXF version");
    egui::ComboBox::from_id_salt("drawings-dxf-version")
        .selected_text(words(*chosen))
        .show_ui(ui, |ui| {
            for v in [None, Some(DxfVersion::R12), Some(DxfVersion::R2010)] {
                ui.selectable_value(chosen, v, words(v))
                    .on_hover_text(v.unwrap_or(own).description());
            }
        })
        .response
        .on_hover_text(format!(
            "{}. R12 opens in every CAD program; R2010 keeps the line weights, the true \
             colours, the tables' white ground and the images (written beside each DXF: keep \
             them in its folder). Same drawing, about the same time.",
            chosen.unwrap_or(own).description()
        ));
    ui.end_row();
}

impl DrawingsWindow {
    /// The optimiser of the window's ticked sizes, orientations and
    /// mixing.
    pub fn optimise(&self) -> Result<ohl_drawing::paper::Optimise, String> {
        let mut o = ohl_drawing::paper::Optimise::from_names(&self.paper_sizes, self.mixed_sizes)?;
        match self.paper_orientation.as_str() {
            "landscape" => o.portrait = false,
            "portrait" => o.landscape = false,
            _ => {}
        }
        Ok(o)
    }

    /// The optimiser's candidates for the first route the window draws,
    /// best first, as lines of text.
    ///
    /// Expected cost: the route's drawing data and one layout per size,
    /// orientation and (mixed) standard: under a second for most routes,
    /// seconds for a long one.
    fn compare_papers(&self, model: &Model, case: usize) -> Result<Vec<String>, String> {
        let input = Input::prepare(model, case, self, PathBuf::new(), true)?;
        let opt = match &input.export.optimise {
            Some(o) => o.clone(),
            None => self.optimise()?,
        };
        let route = input.routes.first().ok_or("no route")?;
        let d = input.drawing(route)?;
        let options = input.route_options();
        let lines = ohl_drawing::paper::candidates(&d, &options, &opt)
            .iter()
            .map(|c| {
                format!(
                    "{}: {} sheet(s) ({}), {} warning(s), {:.2} m² empty of {:.2} m², {:.0} % filled",
                    c.label,
                    c.sheets(),
                    c.sizes(),
                    c.warnings,
                    c.empty,
                    c.area,
                    c.fill * 100.0
                )
            })
            .collect();
        Ok(lines)
    }

    /// The window; `Some(job)` once started.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        case: usize,
        open: &mut bool,
        preview_on: &mut bool,
        action: &mut Option<crate::sheet_ui::Action>,
    ) -> Option<Job> {
        let mut job = None;
        let routes = model.alignment_views();
        let offers = crate::sheet_ui::offers_kept(model, &self.plugin_templates);
        let template =
            crate::sheet_ui::resolve_kept(model, &self.sheet.template, &self.plugin_templates);
        crate::export_form::window(ctx, "Profile sheets", open, |ui| {
            crate::export_form::body(ui, "Profile sheets", |ui| {
                if let Some(e) = crate::export_form::intro(
                    ui,
                    "The routes' profile sheets and profile exports. The route plan, \
                 situation plans and phase plan take this window's weather cases, each \
                 with its own template and route.",
                    (SHEETS_GUIDE, ""),
                ) {
                    self.error = Some(e);
                }
                crate::export_form::grid(ui, "drawings-grid", |ui| {
                    ui.label("Template");
                    ui.vertical(|ui| {
                        if let Some(a) = crate::sheet_ui::template_ui(
                            ui,
                            "drawings",
                            &mut self.sheet.template,
                            &offers,
                        ) {
                            *action = Some(a);
                        }
                        if let Err(e) = &template {
                            crate::menu::error_label(ui, e);
                        }
                    });
                    ui.end_row();

                    ui.label("Route");
                    let name = |k: Option<usize>| match k.and_then(|k| routes.get(k)) {
                        Some(r) => format!("{} {}", r.id, r.name),
                        None => "every route".into(),
                    };
                    let at = self.route.and_then(|k| routes.get(k)).map(|r| r.id.clone());
                    let (picked, _) =
                        route_combo(ui, "drawings-route", model, name(self.route), at.as_deref());
                    if let Some(id) = picked {
                        self.route = routes.iter().position(|r| r.id == id);
                    }
                    ui.end_row();

                    ui.label("Paper");
                    let template_page = template
                        .as_ref()
                        .ok()
                        .and_then(|t| t.page())
                        .map(|p| format!("the template's: {}", p.name));
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let fixed = |p: &str| format!("{p}, split at structures");
                            egui::ComboBox::from_id_salt("drawings-page")
                                .selected_text(match self.page.as_str() {
                                    "" => "one continuous drawing".to_owned(),
                                    "template" => template_page
                                        .clone()
                                        .unwrap_or("the template's (none: choose one)".into()),
                                    "optimised" => "optimised from the ticked sizes".to_owned(),
                                    p => p.to_owned(),
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.page,
                                        String::new(),
                                        "one continuous drawing",
                                    );
                                    if let Some(t) = &template_page {
                                        ui.selectable_value(
                                            &mut self.page,
                                            "template".into(),
                                            fixed(t),
                                        );
                                    }
                                    ui.selectable_value(
                                        &mut self.page,
                                        "optimised".into(),
                                        "optimised: size and orientation from the ticked sizes",
                                    );
                                    for p in self.paper_sizes.clone() {
                                        ui.selectable_value(&mut self.page, p.clone(), fixed(&p));
                                    }
                                });
                            if self.page != "optimised" {
                                ui.add_enabled(
                                    !self.page.is_empty(),
                                    egui::Checkbox::new(&mut self.sheet.portrait, "portrait"),
                                );
                            }
                        });
                        if self.page == "optimised" {
                            ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt("drawings-orientation")
                                    .selected_text(
                                        ORIENTATIONS
                                            .iter()
                                            .find(|(k, _)| *k == self.paper_orientation)
                                            .map_or("landscape or portrait", |(_, t)| *t),
                                    )
                                    .show_ui(ui, |ui| {
                                        for (k, t) in ORIENTATIONS {
                                            ui.selectable_value(
                                                &mut self.paper_orientation,
                                                k.to_owned(),
                                                t,
                                            );
                                        }
                                    });
                                ui.checkbox(&mut self.mixed_sizes, "different sizes allowed")
                                    .on_hover_text(
                                        "A route's sheets may take different sizes of one \
                                             standard (e.g. A3 and A4), to use less paper",
                                    );
                                ui.add_enabled(
                                    self.route.is_none() && routes.len() > 1,
                                    egui::Checkbox::new(
                                        &mut self.same_paper,
                                        "same paper on every route",
                                    ),
                                );
                            });
                            ui.label(
                                egui::RichText::new(
                                    "Chosen per route: the fewest warnings, then the least \
                                         empty paper in the panels, then the least paper, \
                                         then the fewest sheets (then the smallest largest \
                                         sheet). The scales stay as set.",
                                )
                                .small()
                                .weak(),
                            );
                            ui.horizontal(|ui| {
                                if ui
                                    .button("Compare sizes")
                                    .on_hover_text(
                                        "Every candidate for the first route drawn, best first",
                                    )
                                    .clicked()
                                {
                                    self.paper_report = Some(self.compare_papers(model, case));
                                }
                                if self.paper_report.is_some() && ui.button("Hide").clicked() {
                                    self.paper_report = None;
                                }
                            });
                            match &self.paper_report {
                                Some(Ok(lines)) => {
                                    egui::ScrollArea::vertical()
                                        .id_salt("drawings-paper-report")
                                        .max_height(120.0)
                                        .show(ui, |ui| {
                                            for l in lines {
                                                ui.label(egui::RichText::new(l).small());
                                            }
                                        });
                                }
                                Some(Err(e)) => {
                                    crate::menu::error_label(ui, e);
                                }
                                None => {}
                            }
                        }
                        egui::CollapsingHeader::new(format!(
                            "Paper sizes ({} ticked)",
                            self.paper_sizes.len()
                        ))
                        .id_salt("drawings-paper-sizes")
                        .show(ui, |ui| {
                            paper_sizes_ui(ui, &mut self.paper_sizes);
                        });
                    });
                    ui.end_row();

                    ui.label("Scale");
                    ui.horizontal(|ui| {
                        ui.label("horizontal 1:");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.hscale)
                                .range(10.0..=100_000.0)
                                .speed(10.0),
                        );
                        ui.label("vertical 1:");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.vscale)
                                .range(10.0..=100_000.0)
                                .speed(10.0),
                        );
                    });
                    ui.end_row();

                    ui.label("Line width");
                    ui.horizontal(|ui| {
                        ui.label("±");
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.line_width)
                                .range(LINE_WIDTHS)
                                .suffix(" m")
                                .speed(1.0),
                        )
                        .on_hover_text(LINE_WIDTH_HELP);
                    });
                    ui.end_row();

                    ui.label("Sheet breaks");
                    ui.horizontal(|ui| {
                        crate::style::field(
                            ui,
                            egui::DragValue::new(&mut self.break_clearance)
                                .range(0.0..=ohl_drawing::MAX_BREAK_CLEARANCE_MM)
                                .suffix(" mm")
                                .speed(0.1)
                                .max_decimals(1),
                        )
                        .on_hover_text(
                            "Clearance on paper between a sheet break and what is drawn \
                                 of every other structure (0 to 20 mm)",
                        );
                        ui.label("on paper clear of other structures");
                    });
                    ui.end_row();

                    ui.label("Stations").on_hover_text(
                        "As shown along the alignment: with its start station and station \
                     equations (Alignments table)",
                    );
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.range, "from");
                            ui.add_enabled(
                                self.range,
                                egui::DragValue::new(&mut self.from).suffix(" m").speed(5.0),
                            );
                            ui.label("to");
                            ui.add_enabled(
                                self.range,
                                egui::DragValue::new(&mut self.to).suffix(" m").speed(5.0),
                            );
                            if self.range
                                && ui
                                    .small_button("+ a range")
                                    .on_hover_text(
                                        "Another station range: its own series of sheets in the \
                                     same set, numbered on after the one before (in station \
                                     order)",
                                    )
                                    .clicked()
                            {
                                let end = self
                                    .more_ranges
                                    .iter()
                                    .map(|r| r[1])
                                    .fold(self.from.max(self.to), f64::max);
                                self.more_ranges.push([end, end + 1000.0]);
                            }
                        });
                        let mut gone = None;
                        for (k, r) in self.more_ranges.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(self.range, |ui| {
                                    ui.label(format!("range {}: from", k + 2));
                                    ui.add(egui::DragValue::new(&mut r[0]).suffix(" m").speed(5.0));
                                    ui.label("to");
                                    ui.add(egui::DragValue::new(&mut r[1]).suffix(" m").speed(5.0));
                                    if ui
                                        .small_button("×")
                                        .on_hover_text("Remove this range")
                                        .clicked()
                                    {
                                        gone = Some(k);
                                    }
                                });
                            });
                        }
                        if let Some(k) = gone {
                            self.more_ranges.remove(k);
                        }
                        if self.range
                            && !self.more_ranges.is_empty()
                            && let Err(why) = ohl_drawing::check_station_ranges(
                                &std::iter::once([self.from, self.to])
                                    .chain(self.more_ranges.iter().copied())
                                    .collect::<Vec<_>>(),
                            )
                        {
                            ui.colored_label(ui.visuals().warn_fg_color, format!("⚠ {why}"));
                        }
                    });
                    ui.end_row();

                    ui.label("Clearance line");
                    ui.horizontal(|ui| {
                        let mut on = self.clearance.is_some();
                        let chosen =
                            chosen_ground_rules(&self.ground_rules, self.ground_rule.as_deref());
                        let rule = ground_rule_clearance(&chosen, &model.line_voltages());
                        let from_rule = self.clearance_rule && rule.is_some();
                        ui.add_enabled(!from_rule, egui::Checkbox::new(&mut on, "ground +"));
                        let mut c = self.clearance.unwrap_or(7.0);
                        ui.add_enabled(
                            on && !from_rule,
                            egui::DragValue::new(&mut c)
                                .range(0.0..=100.0)
                                .suffix(" m")
                                .speed(0.1),
                        );
                        self.clearance = on.then_some(c);
                        // Which ground rule (decided 2026-10-24): the
                        // largest for each circuit, or one by name.
                        let names: Vec<String> =
                            self.ground_rules.iter().map(|r| r.name.clone()).collect();
                        if !names.is_empty() {
                            let shown = self
                                .ground_rule
                                .clone()
                                .filter(|n| names.contains(n))
                                .unwrap_or_else(|| "the largest for each circuit".into());
                            egui::ComboBox::from_id_salt("drawings-ground-rule")
                                .selected_text(shown)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.ground_rule,
                                        None,
                                        "the largest for each circuit",
                                    );
                                    for n in &names {
                                        ui.selectable_value(
                                            &mut self.ground_rule,
                                            Some(n.clone()),
                                            n,
                                        );
                                    }
                                })
                                .response
                                .on_hover_text(
                                    "The ground rule the clearance line and the lines below \
                                         the lowest conductor take: one of the project's, or for \
                                         each circuit the largest of its voltage",
                                );
                        }
                        if let Some((d, name)) = rule {
                            ui.checkbox(
                                &mut self.clearance_rule,
                                format!("from the ground rule \"{name}\" ({d} m)"),
                            )
                            .on_hover_text(
                                "The project's clearance rule for the ground (Checks › \
                                     Ground clearances, else the rule file chosen): its largest \
                                     vertical distance over the line's voltages",
                            );
                        }
                    });
                    ui.end_row();

                    ui.label("Side profiles");
                    ui.horizontal_wrapped(|ui| {
                        let mut gone = None;
                        for (k, o) in self.side_offsets.iter_mut().enumerate() {
                            crate::style::field(
                                ui,
                                egui::DragValue::new(o)
                                    .range(-2000.0..=2000.0)
                                    .suffix(" m")
                                    .speed(0.5),
                            )
                            .on_hover_text("Offset from the axis, right positive");
                            if ui.small_button("×").on_hover_text("Leave it out").clicked() {
                                gone = Some(k);
                            }
                        }
                        if let Some(k) = gone {
                            self.side_offsets.remove(k);
                        }
                        if ui
                            .small_button("+")
                            .on_hover_text("A ground profile beside the axis (dashed)")
                            .clicked()
                        {
                            let next = self.side_offsets.last().map_or(10.0, |o| -o);
                            self.side_offsets.push(next);
                        }
                    });
                    ui.end_row();

                    plan_view_row(ui, &mut self.plan_view, template.as_deref().ok());

                    ui.label("Plan across");
                    ui.horizontal(|ui| {
                        let mut on = self.plan_scale.is_some();
                        ui.checkbox(&mut on, "own scale 1:").on_hover_text(
                            "The plan across the line at its own scale (along it the \
                                     horizontal scale, to line up with the profile)",
                        );
                        let mut k = self.plan_scale.unwrap_or(self.hscale / 2.0);
                        ui.add_enabled(
                            on,
                            egui::DragValue::new(&mut k)
                                .range(10.0..=100_000.0)
                                .speed(10.0),
                        );
                        self.plan_scale = on.then_some(k);
                    });
                    ui.end_row();

                    ui.label("Logos");
                    ui.vertical(|ui| {
                        let mut gone = None;
                        for (k, (file, width)) in self.logos.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    file.file_name().map_or(String::new(), |n| {
                                        n.to_string_lossy().into_owned()
                                    }),
                                )
                                .on_hover_text(file.display().to_string());
                                crate::style::field(
                                    ui,
                                    egui::DragValue::new(width)
                                        .range(1.0..=500.0)
                                        .suffix(" mm")
                                        .speed(0.5),
                                );
                                if ui.small_button("×").clicked() {
                                    gone = Some(k);
                                }
                            });
                        }
                        if let Some(k) = gone {
                            self.logos.remove(k);
                        }
                        if ui
                            .button("Add a logo…")
                            .on_hover_text("SVG, PNG or JPEG, in the title block")
                            .clicked()
                            && let Some(file) = rfd::FileDialog::new()
                                .add_filter("Images", &["svg", "png", "jpg", "jpeg"])
                                .pick_file()
                        {
                            crate::named_files::give_logo(&file);
                            self.logos.push((file, 30.0));
                        }
                    });
                    ui.end_row();

                    ui.label("Elevations");
                    ui.horizontal(|ui| {
                        let e = &mut self.elevations;
                        egui::ComboBox::from_id_salt("drawings-elevations")
                            .selected_text(e.place.key())
                            .show_ui(ui, |ui| {
                                for p in ohl_drawing::ElevationPlace::ALL {
                                    ui.selectable_value(&mut e.place, p, p.key());
                                }
                            })
                            .response
                            .on_hover_text(
                                "Each structure seen along the line on the plan, at the \
                                     horizontal scale, a leader from where it stands \
                                     (layer OHL_ELEVATIONS)",
                            );
                        let on = e.place != ohl_drawing::ElevationPlace::Off;
                        ui.label("base");
                        ui.add_enabled(
                            on,
                            egui::DragValue::new(&mut e.offset_mm)
                                .range(ELEVATION_OFFSETS)
                                .suffix(" mm")
                                .speed(0.5),
                        )
                        .on_hover_text("From the line to the elevation's base, on paper");
                        ui.label("at");
                        ui.add_enabled(
                            on,
                            egui::DragValue::new(&mut e.rotation_deg)
                                .range(-180.0..=180.0)
                                .suffix("°")
                                .speed(1.0),
                        )
                        .on_hover_text(
                            "Angle between the line and the elevation's height \
                                 (90°: standing perpendicular to the line)",
                        );
                    });
                    ui.end_row();

                    ui.label("PNG");
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut self.dpi)
                            .range(30.0..=600.0)
                            .suffix(" dpi"),
                    );
                    ui.end_row();

                    crate::export_form::formats_row(ui, &Format::ALL, &mut self.formats);
                    if self.formats.contains(&Format::Dxf) {
                        dxf_version_row(ui, &mut self.dxf_version, template.as_deref().ok());
                    }
                });
                if let Ok(t) = &template {
                    sheet_sections(ui, &mut self.sheet, t, model);
                }
                ui.horizontal(|ui| {
                    let mut on = self.sheet_preview.is_some();
                    ui.checkbox(&mut on, "Preview sheet").on_hover_text(
                        "One sheet as the export draws it, in a window of its own (its \
                             route and sheet chosen there too)",
                    );
                    let mut n = self.sheet_preview.unwrap_or(self.preview_sheet).max(1);
                    crate::style::field(
                        ui,
                        egui::DragValue::new(&mut n).range(1..=999).prefix("sheet "),
                    );
                    if n != self.preview_sheet {
                        // A sheet chosen here: the sheet, not a title page,
                        // notes or appendix page chosen in the preview.
                        self.preview_page = None;
                    }
                    self.preview_sheet = n;
                    self.sheet_preview = on.then_some(n);
                });
                ui.checkbox(&mut self.profile_only, "the profile alone (no plan)");
                ui.checkbox(&mut self.all_cases, "the other weather cases too (dashed)");
                if !self.markers.is_empty() {
                    ui.checkbox(
                        &mut self.markers_on,
                        format!(
                            "the violations of the last clearance check ({}) as markers",
                            self.markers.len()
                        ),
                    );
                }
                ui.checkbox(preview_on, PREVIEW_TICK)
                    .on_hover_text(PREVIEW_HELP);
                ui.label(
                    egui::RichText::new(
                        "DXF: sheets in mm (R12 or R2010), plus the plan in project coordinates \
                         and the profile (station × exaggerated height) in metres. PDF: a page \
                         per sheet. CSV/XML: the profile's numbers.",
                    )
                    .small()
                    .weak(),
                );
                if let Some(lines) = &self.isoclearance {
                    let mut keep = true;
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "Isoclearance lines of Checks › Vegetation: {} on the plan (OHL_ISOCLEARANCE)",
                            lines.0.len()
                        ));
                        if ui.button("Leave them out").clicked() {
                            keep = false;
                        }
                    });
                    if !keep {
                        self.isoclearance = None;
                    }
                }
                // Last: what the files are called; where they go is under it
                // (decided 2026-11-11).
                ui.separator();
                crate::export_form::grid(ui, "drawings-grid-out", |ui| {
                    crate::export_form::name_row(
                        ui,
                        "drawings",
                        &mut self.sheet.name,
                        "the route's name",
                    );
                });
            });
            let (folder, error) = ((&mut self.out, None), self.error.as_deref());
            if crate::export_form::footer(ui, "Profile sheets", folder, error, false) {
                match Input::new(model, case, self) {
                    Ok(input) => {
                        self.error = None;
                        job = Some(Job::start(
                            "Exporting drawings".into(),
                            false,
                            ctx,
                            move |report| run(&input, report),
                        ));
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        });
        job
    }
}

/// The hover text of the preset *Plan submission*.
pub const PLAN_SUBMISSION_HOVER: &str = "As a plan submission's longitudinal profile asks (ESTI \
     No. 235, 2.2.2 a)): the top conductor at its least sag, the lowest at its largest. In each \
     span the wires within 0.5 m of the highest are its top wires (earth wires count), those \
     within 0.5 m of the lowest its lowest; a top wire is drawn in the weather case of its least \
     sag, every other wire in that of its largest, of all the project's cases (each solved first). \
     Said on the sheet. Over the cases chosen per circuit below.";

/// The preset's choice for the window: worked out again when a case is
/// solved again (none until every case is solved).
fn plan_submission_cached(ui: &egui::Ui, model: &Model) -> Option<Arc<PlanSubmission>> {
    if model.cases.iter().any(|c| !c.ready) {
        return None;
    }
    let key: Vec<u64> = (0..model.cases.len())
        .map(|k| model.drawn_serials(k))
        .collect();
    let id = egui::Id::new("drawings-plan-submission");
    type Kept = (Vec<u64>, Arc<PlanSubmission>);
    if let Some((k, p)) = ui.ctx().data(|d| d.get_temp::<Kept>(id))
        && k == key
    {
        return Some(p);
    }
    let p = Arc::new(plan_submission(model));
    ui.ctx()
        .data_mut(|d| d.insert_temp::<Kept>(id, (key, Arc::clone(&p))));
    Some(p)
}

/// The sheet template's sections of the export window: its values and
/// Per circuit (each system, and the earth wires) the weather case its
/// wires are drawn in and that of its stringing tension (the
/// `stringing` band): the template's (`[cases]`) or the case shown
/// unless chosen; or the preset *Plan submission* over the drawn ones
/// ([`plan_submission`]).
fn circuit_cases_ui(
    ui: &mut egui::Ui,
    s: &mut SheetChoice,
    t: &ohl_drawing::SheetTemplate,
    model: &Model,
) {
    let circuit_keys = circuit_keys(&model.line);
    let mut keys: Vec<String> = circuit_keys.values().cloned().collect();
    keys.sort();
    keys.dedup();
    let names: Vec<String> = model.cases.iter().map(|c| c.case.name.clone()).collect();
    ui.checkbox(
        &mut s.plan_submission,
        "Plan submission: the top wires at their least sag, the others at their largest",
    )
    .on_hover_text(PLAN_SUBMISSION_HOVER);
    let plan = s
        .plan_submission
        .then(|| plan_submission_cached(ui, model))
        .flatten();
    if s.plan_submission {
        let waiting = model.cases.iter().filter(|c| !c.ready).count();
        let said = match &plan {
            Some(p) => p.note.clone(),
            None => format!(
                "{waiting} of {} weather cases still to solve: every case is compared (solved in \
                 the background while the window is open)",
                model.cases.len()
            ),
        };
        ui.label(egui::RichText::new(said).small().weak());
    }
    ui.label(
        egui::RichText::new(
            "A case's name, else the template's (a temperature: the still case at it), else the \
             case shown. The stringing tension is written by a \"stringing\" band row.",
        )
        .small()
        .weak(),
    );
    let s_plan = s.plan_submission;
    egui::Grid::new("drawings-circuit-cases-grid")
        .num_columns(3)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.strong("Circuit");
            ui.strong("Drawn");
            ui.strong("Stringing");
            ui.end_row();
            for k in keys {
                let label = if k.is_empty() {
                    "earth wires".to_owned()
                } else {
                    k.clone()
                };
                ui.label(&label);
                let entry = s.circuit_cases.entry(k.clone()).or_default();
                let default_drawn = if k.is_empty() {
                    &t.cases.earth_wires
                } else {
                    &t.cases.conductors
                };
                for (id, value, default, none) in [
                    ("drawn", &mut entry.drawn, default_drawn, "the case shown"),
                    (
                        "stringing",
                        &mut entry.stringing,
                        &t.cases.stringing,
                        "none",
                    ),
                ] {
                    let fallback = match default {
                        Some(d) => format!("the template's: {d}"),
                        None => none.to_owned(),
                    };
                    // The preset chooses the drawn cases: those it took.
                    if id == "drawn" && s_plan {
                        let mut taken: Vec<&str> = Vec::new();
                        if let Some(p) = &plan {
                            for sec in model
                                .line
                                .sections
                                .iter()
                                .filter(|x| circuit_keys.get(&x.id) == Some(&k))
                            {
                                if let Some(n) =
                                    p.by_section.get(&sec.id).and_then(|&c| names.get(c))
                                    && !taken.contains(&n.as_str())
                                {
                                    taken.push(n);
                                }
                            }
                        }
                        ui.label(if taken.is_empty() {
                            "Plan submission".to_owned()
                        } else {
                            format!("Plan submission: {}", taken.join(" / "))
                        });
                        continue;
                    }
                    egui::ComboBox::from_id_salt(("drawings-circuit-case", &k, id))
                        .width(200.0)
                        .selected_text(value.clone().unwrap_or_else(|| fallback.clone()))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(value, None, &fallback);
                            for n in &names {
                                ui.selectable_value(value, Some(n.clone()), n);
                            }
                        });
                }
                ui.end_row();
            }
        });
    // Rows left at the defaults are not kept.
    s.circuit_cases
        .retain(|_, c| c.drawn.is_some() || c.stringing.is_some());
}

/// revisions, the versions of the line, its other options.
/// The drop-down `id` of the alignments a drawing is made of, *every
/// route* first, those of the routes worked on before the others; `text`
/// on it, `current` the one chosen. The one picked (empty: every route)
/// and the button.
pub(crate) fn route_combo(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    model: &Model,
    text: String,
    current: Option<&str>,
) -> (Option<String>, egui::Response) {
    let rows = model.object_rows(object_list::Kind::Alignments);
    let how = object_list::Choose {
        current: Some(current.unwrap_or("")),
        first: &[("", "every route")],
        note: "Not on the routes worked on: its wires are not calculated until it is \
               (Versions › Working on…); the drawing says what it leaves out.",
    };
    object_list::combo(ui, id, &rows, text, None, how)
}

/// The ticks of the plan's backgrounds: the project's drawings and
/// orthophotos under the plan, over the template's `[plan_background]`
/// (a tick changed is kept; the template's choice of names stays).
fn plan_background_ui(
    ui: &mut egui::Ui,
    s: &mut SheetChoice,
    t: &ohl_drawing::SheetTemplate,
    model: &Model,
) {
    let b = &t.plan_background;
    let loaded = &model.backgrounds;
    let named = |c: &ohl_drawing::template::Choice| {
        c.names().map_or(String::new(), |n| {
            format!(" (the template's: {})", n.join(", "))
        })
    };
    ui.horizontal(|ui| {
        let mut on = s.background_drawings.unwrap_or(b.drawings.on());
        let r = ui
            .add_enabled(
                !loaded.drawings.is_empty(),
                egui::Checkbox::new(
                    &mut on,
                    format!(
                        "the project's drawings under the plan{}",
                        named(&b.drawings)
                    ),
                ),
            )
            .on_hover_text(
                "Its DXF drawings (Project › Terrain › Backgrounds) straightened along the line like \
                 everything else in the plan, on the layer OHL_BACKGROUND_DRAWINGS, under \
                 everything else",
            );
        if r.changed() {
            s.background_drawings = Some(on);
        }
        if loaded.drawings.is_empty() {
            ui.weak("(the project has none)");
        }
    });
    ui.horizontal(|ui| {
        let mut on = s.background_photo.unwrap_or(b.orthophoto.on());
        let r = ui
            .add_enabled(
                !loaded.images.is_empty(),
                egui::Checkbox::new(
                    &mut on,
                    format!(
                        "the project's orthophotos under the plan{}",
                        named(&b.orthophoto)
                    ),
                ),
            )
            .on_hover_text(format!(
                "Its orthophotos (Project › Terrain › Backgrounds) resampled along the line at {:.0} dpi, \
                 under a {:.0} % white veil (the template's [plan_background]); SVG, PDF and \
                 PNG (DXF has no images)",
                b.dpi,
                b.veil * 100.0
            ));
        if r.changed() {
            s.background_photo = Some(on);
        }
        if loaded.images.is_empty() {
            ui.weak("(the project has none)");
        }
    });
    // The key map's (north up, the whole drawings and orthophotos around
    // the route).
    let k = &t.key_map;
    let keyed = k.place != "off";
    ui.horizontal(|ui| {
        let mut on = s.key_map_drawings.unwrap_or(k.drawings);
        let r = ui
            .add_enabled(
                keyed && !loaded.drawings.is_empty(),
                egui::Checkbox::new(&mut on, "the project's drawings under the key map"),
            )
            .on_hover_text(
                "Its DXF drawings (Project › Terrain › Backgrounds) around the route, north up, thin, \
                 under the route in the small map (the template's [key_map] drawings)",
            );
        if r.changed() {
            s.key_map_drawings = Some(on);
        }
    });
    ui.horizontal(|ui| {
        let mut on = s.key_map_photo.unwrap_or(k.orthophoto);
        let r = ui
            .add_enabled(
                keyed && !loaded.images.is_empty(),
                egui::Checkbox::new(&mut on, "the project's orthophotos under the key map"),
            )
            .on_hover_text(format!(
                "Its orthophotos (Project › Terrain › Backgrounds) around the route, north up, under a \
                 {:.0} % white veil (the template's [key_map] orthophoto, veil); SVG, PDF and PNG",
                k.veil * 100.0
            ));
        if r.changed() {
            s.key_map_photo = Some(on);
        }
        if !keyed {
            ui.weak("(the template has no key map)");
        }
    });
}

fn sheet_sections(
    ui: &mut egui::Ui,
    s: &mut SheetChoice,
    t: &ohl_drawing::SheetTemplate,
    model: &Model,
) {
    egui::CollapsingHeader::new("Values of the template (title block, band rows)")
        .id_salt("drawings-values")
        .show(ui, |ui| crate::sheet_ui::fields_ui(ui, t, &mut s.fields));
    egui::CollapsingHeader::new("Weather cases per circuit (drawn, stringing tension)")
        .id_salt("drawings-circuit-cases")
        .show(ui, |ui| circuit_cases_ui(ui, s, t, model));
    if t.revisions.place != "off" {
        egui::CollapsingHeader::new(format!("Revisions ({})", s.fields.revisions.len()))
            .id_salt("drawings-revisions")
            .show(ui, |ui| {
                crate::sheet_ui::revisions_ui(
                    ui,
                    &mut s.fields,
                    crate::sheet_ui::last_commit(model),
                )
            });
    }
    let p = &s.fields.pages;
    let chosen = usize::from(p.title_page.unwrap_or(t.set_pages.title_page))
        + usize::from(!p.notes.trim().is_empty())
        + p.appendix.len();
    egui::CollapsingHeader::new(format!("Title, notes and appendix pages ({chosen})"))
        .id_salt("drawings-set-pages")
        .show(ui, |ui| set_pages_ui(ui, &mut s.fields.pages, t, model));
    egui::CollapsingHeader::new("Versions of the line, roles")
        .id_salt("drawings-versions")
        .show(ui, |ui| {
            let roles = crate::sheet_ui::roles(t);
            ui.horizontal(|ui| {
                ui.label("This line");
                egui::ComboBox::from_id_salt("drawings-own-role")
                    .selected_text(if s.role.is_empty() {
                        "as it is"
                    } else {
                        &s.role
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.role, String::new(), "as it is");
                        for r in &roles {
                            ui.selectable_value(&mut s.role, r.clone(), r);
                        }
                    })
                    .response
                    .on_hover_text("Its style: the template's [roles] (e.g. new thick)");
            });
            let current = model
                .session()
                .map_or(String::new(), |x| x.current_line().to_owned());
            let lines: Vec<String> = model
                .session()
                .and_then(|x| x.lines().ok())
                .unwrap_or_default()
                .into_iter()
                .map(|l| l.name)
                .filter(|n| *n != current)
                .collect();
            crate::sheet_ui::versions_ui(ui, s, &lines, &roles);
        });
    egui::CollapsingHeader::new("More of the template")
        .id_salt("drawings-more")
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut on = s.corridor.is_some();
                let shown = s.corridor.or(t.corridor.width.map(|w| w.0)).unwrap_or(25.0);
                ui.checkbox(&mut on, "corridor ±").on_hover_text(
                    "Its edges in the plan and the key map (default: the template's)",
                );
                let mut w = shown;
                ui.add_enabled(
                    on,
                    egui::DragValue::new(&mut w)
                        .range(0.0..=10_000.0)
                        .suffix(" m"),
                );
                s.corridor = on.then_some(w);
            });
            ui.horizontal(|ui| {
                let mut own = s.lidar_classes.is_some();
                let shown = t.lidar.profile || t.lidar.plan;
                ui.add_enabled(
                    shown,
                    egui::Checkbox::new(&mut own, "LiDAR classes"),
                )
                .on_hover_text(
                    "The LiDAR points loaded within the corridor (else the line width), as dots \
                     where the template draws them ([lidar] profile, plan); these classes instead \
                     of the template's",
                );
                let mut text = s.lidar_classes.clone().unwrap_or_else(|| {
                    t.lidar
                        .classes
                        .iter()
                        .map(u8::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                });
                ui.add_enabled(
                    shown && own,
                    egui::TextEdit::singleline(&mut text).desired_width(120.0),
                );
                s.lidar_classes = own.then_some(text);
                if !shown {
                    ui.weak("(the template draws none)");
                }
            });
            crate::sheet_ui::profile_lines_ui(ui, s, t, model);
            plan_background_ui(ui, s, t, model);
            ui.checkbox(
                &mut s.conductor_clearance,
                "lines below the lowest conductor (the project's ground rules)",
            )
            .on_hover_text(
                "For each circuit its lowest conductor lowered by the ground clearance its rule \
                 requires (by voltage; the rule's weather cases, else the largest sag drawn)",
            );
            ui.add_enabled(
                !t.bands.is_empty(),
                egui::Checkbox::new(&mut s.bands, "the template's band rows"),
            );
            ui.horizontal(|ui| {
                let mut on = s.elevation_scale.is_some();
                ui.checkbox(&mut on, "elevations at 1:");
                let mut k = s.elevation_scale.or(t.elevations.scale).unwrap_or(1000.0);
                ui.add_enabled(
                    on,
                    egui::DragValue::new(&mut k)
                        .range(10.0..=100_000.0)
                        .speed(10.0),
                );
                s.elevation_scale = on.then_some(k);
            });
            ui.horizontal(|ui| {
                ui.label("elevation labels:");
                for (key, text) in [
                    ("number", "number"),
                    ("type", "type"),
                    ("height", "height"),
                    ("string_length", "vertical string length"),
                    ("dimensions", "heights to and between the arms"),
                    ("arm_heights", "arm heights"),
                ] {
                    let mut on = s.elevation_labels.iter().any(|l| l == key);
                    if ui.checkbox(&mut on, text).changed() {
                        s.elevation_labels.retain(|l| l != key);
                        if on {
                            s.elevation_labels.push(key.to_owned());
                        }
                    }
                }
            });
            let mut stick = s.elevation_stick.or(t.elevations.stick).unwrap_or(false);
            if ui
                .checkbox(&mut stick, "elevations as stick figures")
                .on_hover_text(
                    "The stick figure even where the full structure (members, a pole's \
                     outline) exists: easier to read at a small scale",
                )
                .changed()
            {
                s.elevation_stick = Some(stick);
            }
        });
}

impl Drawings {
    /// The drawing settings kept in `model`'s project for the project
    /// line worked on (the defaults when there are none).
    pub fn loaded(model: &Model) -> Self {
        let mut d = Self::default();
        d.load(model);
        d
    }

    /// Reads the drawing settings of the project line worked on from the
    /// project (after opening it, switching lines, or another user
    /// changing them); a project without them gets the defaults.
    pub fn load(&mut self, model: &Model) {
        let Some(session) = model.session() else {
            return;
        };
        let key = setting_key(session.current_line());
        let stored: DrawingSettings = session
            .setting(&key)
            .ok()
            .flatten()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        stored.apply(&mut self.last);
        if let Some(w) = &mut self.window {
            stored.apply(w);
        }
        self.preview_on = stored.preview;
        self.preview = None;
        self.saved = serde_json::to_string(&self.stored())
            .ok()
            .map(|json| (key, json));
    }

    /// The settings as they are kept in the project.
    pub fn stored(&self) -> DrawingSettings {
        DrawingSettings::of(self.settings(), self.preview_on)
    }

    /// Writes the drawing settings into the project when they changed
    /// (each frame; not while a value is being dragged or typed). A
    /// project this user cannot change keeps them for the session.
    pub fn save(&mut self, model: &mut Model, ctx: &egui::Context) {
        let Some(line) = model.session().map(|s| s.current_line().to_owned()) else {
            return;
        };
        let key = setting_key(&line);
        if self.saved.as_ref().is_some_and(|(k, _)| *k != key) {
            // Another project line worked on: its own settings.
            self.load(model);
            return;
        }
        let Ok(json) = serde_json::to_string(&self.stored()) else {
            return;
        };
        if self.saved.as_ref().is_some_and(|(_, j)| *j == json)
            || ctx.input(|i| i.pointer.any_down())
            || ctx.memory(|m| m.focused().is_some())
        {
            return;
        }
        let op = ohl_server::Op::SetSetting {
            key: key.clone(),
            value: Some(json.clone()),
        };
        // (Read-only for this user: kept for the session.)
        let _ = model.project_op("drawing settings", op);
        self.saved = Some((key, json));
    }

    /// The line width, m: the drawings' and the profile view's.
    pub fn line_width(&self) -> f64 {
        self.settings().line_width
    }

    /// Sets the line width (from the profile view too).
    pub fn set_line_width(&mut self, width: f64) {
        let w = width.clamp(*LINE_WIDTHS.start(), *LINE_WIDTHS.end());
        if let Some(win) = &mut self.window {
            win.line_width = w;
        }
        self.last.line_width = w;
    }

    /// The window (if open) and the job's window, each frame.
    pub fn show(&mut self, ctx: &egui::Context, model: &mut Model, case: usize) {
        // The weather cases the sheets draw per circuit, solved when they
        // are not yet (the export and the preview wait for them).
        if self.window.is_some() || self.preview_on {
            let s = self.settings().sheet.clone();
            if let Ok(t) =
                crate::sheet_ui::resolve_kept(model, &s.template, &self.settings().plugin_templates)
                && let Ok(p) = SheetCases::of(model, &t, &s.circuit_cases, s.plan_submission)
            {
                // (The whole line, whatever the routes worked on.)
                model.want_whole(p.needed(), ctx);
                // The still-air case of the side lines under the lowest arm.
                model.want_whole(still_wanted(model, case, &s, &t), ctx);
            }
            model.want_whole(shown_cases(model, case), ctx);
            // The other weather cases drawn too: every case, solved in the
            // background (not kept up at once by the edits meanwhile).
            if self.settings().all_cases {
                model.want_later(0..model.cases.len(), ctx);
            }
        }
        // The sheet preview over the views is drawn again once the
        // settings settle: a frame then.
        if self.preview_pending.is_some() || self.preview_stale.is_some() {
            ctx.request_repaint_after(PREVIEW_SETTLE);
        }
        // The plugins' templates, once read.
        if let Some(rx) = &self.template_job
            && let Ok(list) = rx.try_recv()
        {
            self.template_job = None;
            self.last.plugin_templates = list.clone();
            if let Some(w) = &mut self.window {
                w.plugin_templates = list;
            }
        }
        let mut action = None;
        if self.window.is_none() {
            self.template_taken = None;
        }
        let answered = crate::sheet_ui::taken_ui(ctx, &mut self.template_taken);
        if let Some(w) = &mut self.window {
            let mut open = true;
            if let Some(job) = w.ui(
                ctx,
                model,
                case,
                &mut open,
                &mut self.preview_on,
                &mut action,
            ) {
                self.job = Some(job);
            }
            if !open {
                self.last = self.window.take().unwrap_or_default();
                self.last.error = None;
            }
        }
        if let Some(a) = answered.or(action) {
            let message = self.template_action(model, a);
            if let Some(w) = &mut self.window {
                w.error = message.err();
            }
        }
        self.sheet_window(ctx, model, case);
        if let Some(job) = &mut self.job
            && crate::survey_io::job_window(ctx, job)
        {
            self.job = None;
        }
    }

    /// Loads a template file into the project (or uses it from the file
    /// without one), or writes the template chosen to a file.
    fn template_action(
        &mut self,
        model: &mut Model,
        action: crate::sheet_ui::Action,
    ) -> Result<(), String> {
        let Some(w) = &mut self.window else {
            return Ok(());
        };
        let template = &mut w.sheet.template;
        self.template_taken =
            crate::sheet_ui::template_action(model, template, &w.plugin_templates, action)?;
        Ok(())
    }

    /// The window of the sheet previewed (when asked): drawn by the
    /// export's own code, again when a setting or the case changes (once
    /// the settings have stayed unchanged for [`PREVIEW_SETTLE`]; another
    /// sheet or route at once). The window chooses the route and steps
    /// through the sheets.
    fn sheet_window(&mut self, ctx: &egui::Context, model: &Model, case: usize) {
        let Some(w) = &mut self.window else {
            self.sheet_image = None;
            self.sheet_pending = None;
            self.sheet_job = None;
            return;
        };
        let Some(n) = w.sheet_preview else {
            self.sheet_image = None;
            self.sheet_pending = None;
            self.sheet_job = None;
            return;
        };
        let settings = DrawingsWindow {
            formats: Vec::new(),
            dpi: 0.0,
            out: None,
            error: None,
            sheet_preview: None,
            preview_sheet: 1,
            preview_page: None,
            preview_route: None,
            paper_report: None,
            ..w.clone()
        };
        let key: SheetKey = (
            settings,
            case,
            w.preview_route.clone(),
            n,
            crate::sheet_annotate::stamp(model),
            w.preview_page.clone(),
        );
        let current = self.sheet_image.as_ref().map(|(k, _)| k);
        if current != Some(&key) {
            // Only the sheet, the route, the annotations, the line or its
            // reports: at once; other settings: once they settle.
            let navigation = current.is_some_and(|k| k.0 == key.0 && k.1 == key.1);
            let settled = match &self.sheet_pending {
                Some((k, since)) if *k == key => since.elapsed() >= PREVIEW_SETTLE,
                _ => false,
            };
            let running = self.sheet_job.as_ref().is_some_and(|(k, _)| *k == key);
            if running {
            } else if current.is_none() || navigation || settled {
                // Prepared here (the model's data, cheap), drawn and
                // rendered in the background.
                self.sheet_pending = None;
                match Input::prepare(model, case, &key.0, PathBuf::new(), true) {
                    Err(e) => self.sheet_image = Some((key, Err(e))),
                    Ok(input) => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (route, page, ctx2) = (key.2.clone(), key.5.clone(), ctx.clone());
                        std::thread::spawn(move || {
                            let _ = tx.send(crate::job::on_ground(|| {
                                sheet_pixels(&input, route.as_deref(), n, page.as_deref())
                            }));
                            ctx2.request_repaint();
                        });
                        self.sheet_job = Some((key, rx));
                    }
                }
            } else {
                if self.sheet_pending.as_ref().is_none_or(|(k, _)| *k != key) {
                    self.sheet_pending = Some((key, std::time::Instant::now()));
                }
                ctx.request_repaint_after(PREVIEW_SETTLE);
            }
        }
        // The sheet drawn in the background, once there.
        if let Some((k, rx)) = &self.sheet_job {
            match rx.try_recv() {
                Ok(made) => {
                    let k = k.clone();
                    self.sheet_image = Some((k, made.map(|p| p.image(ctx))));
                    self.sheet_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.sheet_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let waiting = self.sheet_pending.is_some() || self.sheet_job.is_some();
        let mut open = true;
        let (mut number, mut route) = (n, w.preview_route.clone());
        let mut other_page = w.preview_page.clone();
        let annotations = crate::sheet_annotate::of_model(model);
        let annotate = &mut self.annotate;
        annotate.set_known(&annotations);
        if annotate.wants_sources() {
            annotate.sources = ohl_reports::sheet_tables::offered(model.session());
        }
        let user = model.user_name();
        let kept = |id: &str| {
            model
                .session()
                .and_then(|s| s.sheet_annotations().into_iter().find(|a| a.id == id))
        };
        let time = || {
            model
                .session()
                .and_then(|s| s.now().ok())
                .unwrap_or_default()
        };
        // First opened beside the settings, as wide as there is room.
        let (at, size) = preview_beside(ctx);
        let vscale = w.vscale;
        let mut fitting = None;
        egui::Window::new("Sheet preview")
            .open(&mut open)
            .default_pos(at)
            .default_size(size)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Sheet preview", SHEET_WINDOW_HELP);
                annotate.toolbar(ui);
                annotate.selected_row(ui, &annotations);
                if let Some(e) = &annotate.error {
                    crate::menu::error_label(ui, egui::RichText::new(e).small());
                }
                let image = self.sheet_image.as_ref().and_then(|(_, r)| r.as_ref().ok());
                ui.horizontal(|ui| {
                    if let Some(img) = image
                        && img.routes.len() > 1
                    {
                        ui.label("Route");
                        // Those the drawing has, the routes worked on first.
                        let entries = img
                            .routes
                            .iter()
                            .map(|r| {
                                let of = model.line.alignment_by_id(r).map(|a| a.route.clone());
                                object_list::Entry {
                                    key: r.clone(),
                                    label: r.clone(),
                                    routes: vec![of.unwrap_or_else(|| r.clone())],
                                }
                            })
                            .collect();
                        let rows = model.divided(entries, object_list::Division::None);
                        let how = object_list::Choose {
                            current: Some(&img.route),
                            ..Default::default()
                        };
                        let (picked, _) = object_list::combo(
                            ui,
                            "sheet-preview-route",
                            &rows,
                            img.route.clone(),
                            None,
                            how,
                        );
                        if let Some(r) = picked {
                            route = Some(r);
                            number = 1;
                            other_page = None;
                        }
                    }
                    // Every page of the set in order: a title page and
                    // notes before the sheets, an appendix after, when the
                    // set has them; ◀ ▶ step through them all.
                    let count = image.map_or(1, |i| i.sheets.max(1));
                    let no_pages: SetPageList = Default::default();
                    let order = preview_order(image.map_or(&no_pages, |i| &i.pages), count);
                    let at = match image.and_then(|i| i.page.clone()) {
                        Some(label) => PreviewAt::Page(label),
                        None => PreviewAt::Sheet(image.map_or(n, |i| i.number)),
                    };
                    let k = order.iter().position(|(a, _)| *a == at).unwrap_or(0);
                    let mut go = None;
                    if ui.add_enabled(k > 0, egui::Button::new("◀")).clicked() {
                        go = Some(k - 1);
                    }
                    let words = order.get(k).map_or_else(String::new, |(_, w)| w.clone());
                    if order.len() > count {
                        egui::ComboBox::from_id_salt("sheet-preview-page")
                            .selected_text(words)
                            .height(400.0)
                            .show_ui(ui, |ui| {
                                for (j, (_, w)) in order.iter().enumerate() {
                                    if ui.selectable_label(j == k, w).clicked() {
                                        go = Some(j);
                                    }
                                }
                            })
                            .response
                            .on_hover_text(
                                "The set's title page, notes and appendix besides its sheets, \
                                 as the export writes them (annotations go on the sheets)",
                            );
                    } else {
                        ui.label(words);
                    }
                    if ui
                        .add_enabled(k + 1 < order.len(), egui::Button::new("▶"))
                        .clicked()
                    {
                        go = Some(k + 1);
                    }
                    match go.and_then(|j| order.get(j)) {
                        Some((PreviewAt::Sheet(s), _)) => {
                            number = *s;
                            other_page = None;
                        }
                        Some((PreviewAt::Page(l), _)) => other_page = Some(l.clone()),
                        None => {}
                    }
                    if waiting {
                        ui.label(egui::RichText::new("updating…").small().weak());
                    }
                });
                match self.sheet_image.as_ref().map(|(_, r)| r) {
                    Some(Ok(img)) => {
                        ui.label(
                            egui::RichText::new(format!(
                                "{:.0} × {:.0} mm, as the export draws it",
                                img.size[0], img.size[1]
                            ))
                            .small(),
                        );
                        crate::check_help::told(
                            ui,
                            "sheet-preview-warnings",
                            90.0,
                            &img.warnings,
                            crate::check_help::Tone::Warning,
                        );
                        if let Some(v) = img.fits_at.filter(|v| *v > vscale)
                            && ui
                                .button(format!("Use 1:{v:.0}"))
                                .on_hover_text(format!(
                                    "Sets Scale › vertical 1: to {v:.0} (now {vscale:.0}): the \
                                     first usual scale at which every sheet of this route has \
                                     its whole profile in its panel. The template stays as it is."
                                ))
                                .clicked()
                        {
                            fitting = Some(v);
                        }
                        let avail = ui.available_width().max(200.0);
                        let k = avail / img.size[0] as f32;
                        egui::ScrollArea::both()
                            .id_salt("sheet-preview-image")
                            .show(ui, |ui| {
                                let r = ui.add(
                                    egui::Image::new(egui::load::SizedTexture::new(
                                        img.texture.id(),
                                        [avail, img.size[1] as f32 * k],
                                    ))
                                    .sense(egui::Sense::click_and_drag()),
                                );
                                if let Some(place) = &img.place {
                                    annotate.on_sheet(
                                        ui,
                                        &r,
                                        k,
                                        place,
                                        &annotations,
                                        &kept,
                                        &user,
                                        &time,
                                    );
                                }
                            });
                    }
                    Some(Err(e)) => {
                        crate::menu::error_label(ui, e);
                    }
                    None => {}
                }
            });
        if let Some(v) = fitting {
            w.vscale = v;
        }
        if !open {
            w.sheet_preview = None;
        } else if number != n || route != w.preview_route || other_page != w.preview_page {
            w.sheet_preview = Some(number);
            w.preview_sheet = number;
            w.preview_route = route;
            w.preview_page = other_page;
        }
    }

    /// The sheet previewed in the window, if any: its route's sheet count
    /// and its warnings, or why it could not be drawn.
    /// (The sheets' count, the warnings, the sheet shown.)
    #[cfg(test)]
    pub fn sheet_previewed(&self) -> Option<Result<SheetPreviewed, String>> {
        self.sheet_image.as_ref().map(|(_, r)| match r {
            Ok(i) => Ok((i.sheets, i.warnings.clone(), i.number)),
            Err(e) => Err(e.clone()),
        })
    }

    /// The set's other pages the preview lists (before, after the sheets)
    /// and the one it shows instead of a sheet, if any.
    #[cfg(test)]
    pub fn sheet_previewed_pages(&self) -> Option<(SetPageList, Option<String>)> {
        let (_, image) = self.sheet_image.as_ref()?;
        let i = image.as_ref().ok()?;
        Some((i.pages.clone(), i.page.clone()))
    }

    /// The sheet previewed in the window: where its plan and profile are,
    /// and the annotations' stamp it was drawn with.
    #[cfg(test)]
    pub fn sheet_place(&self) -> Option<(ohl_drawing::annotation::SheetPlace, u64)> {
        let (key, image) = self.sheet_image.as_ref()?;
        Some((image.as_ref().ok()?.place.clone()?, key.4))
    }

    /// Whether a sheet preview is being drawn (in the background).
    #[cfg(test)]
    pub fn sheet_drawing(&self) -> bool {
        self.sheet_job.is_some() || self.sheet_pending.is_some()
    }

    /// The plugins giving sheet templates or plan sets: name, folder.
    pub fn template_plugin_dirs(&self) -> &[(String, PathBuf)] {
        &self.template_plugins
    }

    /// Reads the sheet templates of the plugins `dirs` (name, folder) in
    /// the background when they changed.
    pub fn set_template_plugins(
        &mut self,
        dirs: Vec<(String, PathBuf)>,
        edits: crate::preset_edits::Edits,
    ) {
        if dirs == self.template_plugins && edits == self.template_edits {
            return;
        }
        self.template_plugins = dirs.clone();
        self.template_edits = edits.clone();
        if dirs.is_empty() {
            self.last.plugin_templates = Arc::default();
            if let Some(w) = &mut self.window {
                w.plugin_templates = Arc::default();
            }
            return;
        }
        self.template_job = Some(crate::sheet_ui::read_plugins(dirs, edits));
    }

    /// Opens the window (with the settings it had when last closed); the
    /// plugins' sheet templates read again (a template file changed since
    /// is taken without restarting).
    pub fn open(&mut self) {
        if self.window.is_none() {
            self.window = Some(self.last.clone());
            if !self.template_plugins.is_empty() {
                self.template_job = Some(crate::sheet_ui::read_plugins(
                    self.template_plugins.clone(),
                    self.template_edits.clone(),
                ));
            }
        }
    }

    /// Gives the drawings the project's ground rules and the last
    /// clearance check's violations (when the window opens).
    pub fn set_checks(
        &mut self,
        ground_rules: Vec<ohl_clearance::Rule>,
        markers: Vec<([f64; 3], String)>,
    ) {
        let (rules, markers) = (Arc::new(ground_rules), Arc::new(markers));
        self.last.ground_rules = rules.clone();
        self.last.markers = markers.clone();
        if let Some(w) = &mut self.window {
            w.ground_rules = rules;
            w.markers = markers;
        }
    }

    /// Gives the drawings the isoclearance lines of a vegetation run (none:
    /// without them).
    pub fn set_isoclearance(&mut self, lines: Option<Arc<IsoLines>>) {
        self.last.isoclearance = lines.clone();
        if let Some(w) = &mut self.window {
            w.isoclearance = lines;
        }
    }

    /// The export settings: the window's, or those it had when closed.
    pub fn settings(&self) -> &DrawingsWindow {
        self.window.as_ref().unwrap_or(&self.last)
    }

    /// Marks the preview out of date (after the line or the solved cases
    /// changed): it stays drawn and is made again once the edits settle.
    pub fn invalidate_preview(&mut self) {
        if self.preview.is_some() {
            self.preview_stale = Some(std::time::Instant::now());
        }
    }

    /// The sheet preview when it is on: made again when the settings or
    /// the case change (and after [`Self::invalidate_preview`]).
    pub fn preview(
        &mut self,
        ctx: &egui::Context,
        model: &Model,
        case: usize,
    ) -> Option<&Result<Preview, String>> {
        if !self.preview_on {
            self.preview_job = None;
            return None;
        }
        // The layout made in the background, once there.
        if let Some((k, rx)) = &self.preview_job {
            match rx.try_recv() {
                Ok(made) => {
                    let k = k.clone();
                    self.preview = Some((k, made));
                    self.preview_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.preview_job = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        // Only what shapes the sheets (not the folder, formats, message,
        // the sheet previewed, the fields' values written on them).
        let s = self.settings();
        let key: PreviewKey = (
            DrawingsWindow {
                route: None,
                formats: Vec::new(),
                dpi: 0.0,
                out: None,
                error: None,
                paper_report: None,
                sheet_preview: None,
                preview_sheet: 1,
                preview_page: None,
                preview_route: None,
                sheet: crate::sheet_ui::SheetChoice {
                    fields: Default::default(),
                    ..s.sheet.clone()
                },
                ..s.clone()
            },
            case,
        );
        // The line changed: made again once the edits settle (the old one
        // drawn meanwhile).
        if let Some(since) = self.preview_stale
            && self.preview.as_ref().is_some_and(|(k, _)| *k == key)
            && since.elapsed() >= PREVIEW_SETTLE
        {
            self.start_preview(ctx, model, case, key.clone());
            self.preview_stale = None;
        }
        if self.preview.as_ref().is_none_or(|(k, _)| *k != key) {
            self.preview_stale = None;
            // Drawn at once the first time, else once the settings settle.
            let settled = match &self.preview_pending {
                Some((k, since)) if *k == key => since.elapsed() >= PREVIEW_SETTLE,
                _ => false,
            };
            let running = self.preview_job.as_ref().is_some_and(|(k, _)| *k == key);
            if running {
            } else if self.preview.is_none() || settled {
                self.start_preview(ctx, model, case, key);
                self.preview_pending = None;
            } else if self.preview_pending.as_ref().is_none_or(|(k, _)| *k != key) {
                self.preview_pending = Some((key, std::time::Instant::now()));
            }
        }
        self.preview.as_ref().map(|(_, p)| p)
    }

    /// Lays the preview out for `key` in the background (the model's data
    /// read here); the old preview stays drawn meanwhile.
    fn start_preview(&mut self, ctx: &egui::Context, model: &Model, case: usize, key: PreviewKey) {
        match preview_input(model, case, &key.0) {
            Err(e) => {
                self.preview = Some((key, Err(e)));
                self.preview_job = None;
            }
            Ok(input) => {
                let (tx, rx) = std::sync::mpsc::channel();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::job::on_ground(|| preview_of(&input)));
                    ctx.request_repaint();
                });
                self.preview_job = Some((key, rx));
            }
        }
    }

    /// The sheet preview's options, in a menu of ticks (it stays open on
    /// a tick); its button opens the drawing settings.
    pub fn preview_menu(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.preview_on, PREVIEW_TICK)
            .on_hover_text(PREVIEW_HELP);
        let s = self.settings();
        let text = if s.page.is_empty() {
            "Export settings: one continuous drawing (no sheets). Choose a sheet format in \
             the drawing settings."
                .to_owned()
        } else {
            format!(
                "Export settings: {} at 1:{} / 1:{}{}, line width ±{} m, breaks {} mm clear \
                 of other structures{}",
                s.page,
                s.hscale,
                s.vscale,
                if s.profile_only {
                    ", the profile alone"
                } else if s.plan_view == Some(ohl_drawing::template::PlanView::True) {
                    ", the true plan and profile"
                } else {
                    ", plan and profile"
                },
                s.line_width,
                s.break_clearance,
                if s.range {
                    let mut t = format!(", stations {} to {}", s.from, s.to);
                    for r in &s.more_ranges {
                        t.push_str(&format!(", {} to {}", r[0], r[1]));
                    }
                    t
                } else {
                    String::new()
                }
            )
        };
        ui.label(egui::RichText::new(text).small().weak());
        if ui.button("Profile sheets…").clicked() {
            self.open();
            ui.close();
        }
        crate::help::guide_button(ui, "Sheet preview", PREVIEW_MENU_HELP);
    }
}

/// What the line width is (the export window and the profile view).
pub const LINE_WIDTH_HELP: &str = "How far left and right of the alignment the line is shown, \
     in the drawings (the plan's half width) and in the profile view (one setting, kept with the \
     branch): the ground at both edges, the survey and LiDAR points and the 3D drawings \
     within it projected on the profile; structures beside the line (connections) only within \
     it, wires cut at it. Where sheets end does not depend on it";

/// The sheet preview's tick.
pub const PREVIEW_TICK: &str = "Show the export's sheets over the profile and the plan";

/// What the sheet preview shows.
const PREVIEW_HELP: &str = "Sheet edges (match lines), sheet numbers and the export's warnings \
     over the continuous profile and the plan, laid out by the export itself with the settings \
     of Plans & sheets › Profile sheets…; nothing is computed differently";

#[cfg(test)]
mod ground_rule_tests {
    use super::*;

    /// The ground rule chosen for the drawings: that one alone; none (or
    /// one no longer among the project's): every rule, the largest taken.
    #[test]
    fn the_chosen_ground_rule_is_taken() {
        let mut rules = ohl_clearance::RuleSet::ground(7.0).rules;
        let mut nine = rules[0].clone();
        nine.name = "roads".into();
        nine.vertical = Some(ohl_clearance::rules::Requirement::Fixed(9.0));
        rules.push(nine);
        let kvs = crate::tests::synthetic().line_voltages();
        let take = |c: Option<&str>| ground_rule_clearance(&chosen_ground_rules(&rules, c), &kvs);
        assert_eq!(take(None), Some((9.0, "roads".into())));
        assert_eq!(take(Some("ground")), Some((7.0, "ground".into())));
        assert_eq!(take(Some("gone")), Some((9.0, "roads".into())));
    }
}
