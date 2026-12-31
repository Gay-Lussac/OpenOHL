// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Project › Terrain › Coordinate system: say which system the project's coordinates
//! are in and the vertical datum of its heights (Define), convert points
//! between systems (Calculator), move the
//! whole project into another system (Reproject, into a new project file).

use std::path::{Path, PathBuf};

use eframe::egui;
use ohl_crs::{Crs, Heights, Transformation};

use crate::model::Model;

/// How a coordinate system is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Category {
    /// From the EPSG list.
    #[default]
    Epsg,
    /// A proj4 string.
    Proj4,
    /// A `.prj` file (WKT or proj4).
    Prj,
}

impl Category {
    const ALL: [Category; 3] = [Category::Epsg, Category::Proj4, Category::Prj];

    fn name(self) -> &'static str {
        match self {
            Category::Epsg => "EPSG",
            Category::Proj4 => "proj4 string",
            Category::Prj => "PRJ file (WKT or proj4)",
        }
    }
}

/// Chooses a coordinate system: from the EPSG list (searched), as a proj4
/// string or from a `.prj` file. `spec` is what [`Crs::parse`] takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picker {
    /// How it is given.
    pub category: Category,
    /// The search typed: an EPSG code (with or without `EPSG:`) or words
    /// of the name, area of use or unit ([`ohl_crs::search`]).
    pub filter: String,
    /// The systems found for the search (query, rows): searched again
    /// only when the search changes.
    found: Option<(String, Vec<&'static ohl_crs::Known>)>,
    /// The proj4 string typed.
    pub proj4: String,
    /// The system chosen.
    pub spec: String,
    /// Why the last PRJ file could not be read.
    prj_error: Option<String>,
}

impl Picker {
    /// Starting at `spec` (the EPSG list for an EPSG code or nothing, else
    /// the proj4 string).
    pub fn new(spec: &str) -> Self {
        let spec = spec.trim();
        let proj4 = spec.starts_with('+');
        Self {
            category: if proj4 {
                Category::Proj4
            } else {
                Category::Epsg
            },
            proj4: if proj4 {
                spec.to_owned()
            } else {
                String::new()
            },
            spec: if Crs::parse(spec).is_ok() {
                spec.to_owned()
            } else {
                String::new()
            },
            ..Self::default()
        }
    }

    /// The system chosen, if valid.
    pub fn crs(&self) -> Result<Crs, String> {
        if self.spec.is_empty() {
            return Err("choose a coordinate system".into());
        }
        Crs::parse(&self.spec)
    }

    /// The chooser. `id` keeps two of them apart in one window.
    pub fn ui(&mut self, ui: &mut egui::Ui, id: &str) {
        ui.label("Coordinate system category");
        egui::ComboBox::from_id_salt(format!("{id}-category"))
            .selected_text(self.category.name())
            .width(260.0)
            .show_ui(ui, |ui| {
                for c in Category::ALL {
                    ui.selectable_value(&mut self.category, c, c.name());
                }
            });
        match self.category {
            Category::Epsg => {
                let search = ui
                    .horizontal(|ui| {
                        ui.label("Search");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.filter)
                                .id_salt(format!("{id}-filter"))
                                .hint_text("code, name, area or unit: 2056, LV95, UTM 32N")
                                .desired_width(240.0),
                        )
                        .on_hover_text(
                            "An EPSG code (typed whole, it is chosen), or words of the name, \
                             area of use or unit in any order; Enter takes the first row",
                        )
                    })
                    .inner;
                let rows = self.rows().to_vec();
                // A code typed whole is chosen; Enter takes the first row.
                if search.changed()
                    && let Some(k) = rows
                        .first()
                        .filter(|k| Some(k.code) == typed_code(&self.filter))
                {
                    self.spec = k.spec();
                }
                if search.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(k) = rows.first()
                {
                    self.spec = k.spec();
                }
                let chosen = self.spec.to_ascii_uppercase();
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(format!("{id}-list"))
                        .min_scrolled_height(180.0)
                        .max_height(180.0)
                        .auto_shrink([false, false])
                        .show_rows(ui, 18.0, rows.len(), |ui, range| {
                            for k in &rows[range] {
                                let spec = k.spec();
                                if ui
                                    .selectable_label(chosen == spec, row_text(k))
                                    .on_hover_text(row_hover(k))
                                    .clicked()
                                {
                                    self.spec = spec;
                                }
                            }
                        });
                });
                ui.label(
                    egui::RichText::new(format!(
                        "{} systems listed: code, name, unit{} — the systems this program can \
                         transform (geocentric ones left out)",
                        rows.len(),
                        if rows.iter().any(|k| k.area.is_some()) {
                            ", area of use where the registry gives it"
                        } else {
                            ""
                        }
                    ))
                    .small()
                    .weak(),
                );
            }
            Category::Proj4 => {
                let r = ui.add(
                    egui::TextEdit::multiline(&mut self.proj4)
                        .id_salt(format!("{id}-proj4"))
                        .hint_text(
                            "+proj=tmerc +lat_0=… +lon_0=… +k=… +x_0=… +y_0=… +ellps=… +units=m",
                        )
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                if r.changed() {
                    self.spec = self.proj4.trim().to_owned();
                }
            }
            Category::Prj => {
                if ui
                    .button("Select PRJ file…")
                    .on_hover_text(
                        "WKT naming its EPSG code or the name of an EPSG system, or a proj4 \
                         string",
                    )
                    .clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Projection", &["prj", "wkt", "txt"])
                        .pick_file()
                {
                    self.read_prj(&path);
                }
                if let Some(e) = &self.prj_error {
                    crate::menu::error_label(ui, e);
                }
            }
        }
        let shown = if self.spec.is_empty() {
            egui::RichText::new("Chosen: none").weak()
        } else {
            match Crs::parse(&self.spec) {
                Ok(c) => {
                    let known = typed_code(&self.spec).and_then(ohl_crs::known_code);
                    egui::RichText::new(format!(
                        "Chosen: {}{}{}",
                        ohl_crs::describe(&self.spec),
                        match known {
                            Some(k) if k.geographic => format!(" — geographic ({})", k.unit),
                            Some(k) => format!(" — {}", k.unit),
                            None if c.is_geographic() => " — geographic (degrees)".into(),
                            None => String::new(),
                        },
                        known
                            .and_then(|k| k.area)
                            .map_or(String::new(), |a| format!(" — {a}"))
                    ))
                    .strong()
                }
                Err(e) => egui::RichText::new(e).color(ui.visuals().error_fg_color),
            }
        };
        ui.label(shown);
    }

    /// The systems found for the search typed ([`ohl_crs::search`]).
    pub fn rows(&mut self) -> &[&'static ohl_crs::Known] {
        if self.found.as_ref().is_none_or(|(q, _)| *q != self.filter) {
            self.found = Some((self.filter.clone(), ohl_crs::search(&self.filter)));
        }
        &self.found.as_ref().expect("searched").1
    }

    /// Takes the system of a `.prj` file.
    pub fn read_prj(&mut self, path: &Path) {
        match std::fs::read_to_string(path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|t| ohl_crs::from_prj(&t))
        {
            Ok(spec) => {
                self.spec = spec;
                self.prj_error = None;
            }
            Err(e) => self.prj_error = Some(e),
        }
    }
}

/// The EPSG code typed (`2056`, `EPSG:2056`), if the search is one.
fn typed_code(search: &str) -> Option<u16> {
    let lower = search.trim().to_ascii_lowercase();
    lower
        .strip_prefix("epsg:")
        .unwrap_or(&lower)
        .trim()
        .parse()
        .ok()
}

/// A row of the list: code, name, unit, area of use (when known).
pub fn row_text(k: &ohl_crs::Known) -> String {
    let mut text = format!("{:>5}  {}  ·  {}", k.code, k.name, k.unit);
    if let Some(a) = k.area {
        text.push_str("  ·  ");
        text.push_str(a);
    }
    text
}

/// A row's hover text: the same, spelled out.
fn row_hover(k: &ohl_crs::Known) -> String {
    format!(
        "EPSG:{} — {}\nCoordinates: {} in {}\nArea of use: {}",
        k.code,
        k.name,
        if k.geographic {
            "longitude, latitude"
        } else {
            "easting, northing"
        },
        k.unit,
        k.area.unwrap_or("not given by the registry's definition")
    )
}

/// Project › Terrain › Coordinate system › Define: the system the project's
/// coordinates are in and the vertical datum of its heights (nothing
/// moves).
#[derive(Debug, Clone, Default)]
pub struct Define {
    /// The chooser.
    pub picker: Picker,
    /// The height datum's name as typed (`LN02`).
    pub datum_name: String,
    /// Its EPSG code as typed (`5728`, `EPSG:5728`).
    pub datum_epsg: String,
}

impl Define {
    /// The project's system and height datum.
    pub fn new(model: &Model) -> Self {
        let h = model.line.height_datum.clone().unwrap_or_default();
        Self {
            picker: Picker::new(&model.line.crs),
            datum_name: h.name,
            datum_epsg: h.epsg.map(|c| c.to_string()).unwrap_or_default(),
        }
    }

    /// The system chosen; nothing chosen: the project's, kept.
    pub fn crs_or<'a>(&'a self, model: &'a Model) -> &'a str {
        match self.picker.spec.trim() {
            "" => model.line.crs.trim(),
            spec => spec,
        }
    }

    /// The height datum typed (none: not given), or why it does not read.
    pub fn height_datum(&self) -> Result<Option<ohl_line::HeightDatum>, String> {
        ohl_line::HeightDatum::parse(&self.datum_name, &self.datum_epsg)
    }
}

/// What the sheets' `{height_datum}` reads for the datum `datum` and the
/// coordinate system `crs`: the datum, else the vertical part of the
/// system, else none (the template's text for an empty field).
pub fn sheet_height_datum(datum: Option<&ohl_line::HeightDatum>, crs: &str) -> Option<String> {
    datum
        .map(ohl_line::HeightDatum::label)
        .filter(|s| !s.is_empty())
        .or_else(|| Some(ohl_drawing::height_datum_of(crs)).filter(|s| !s.is_empty()))
}

/// The project's height datum in words, for the menus and properties.
pub fn describe_height_datum(model: &Model) -> String {
    match &model.line.height_datum {
        Some(h) => h.label(),
        None => match sheet_height_datum(None, &model.line.crs) {
            Some(v) => format!("not given ({v} from the coordinate system)"),
            None => "not given".into(),
        },
    }
}

/// Project › Terrain › Coordinate system › Calculator: points from one system to
/// another.
#[derive(Debug, Clone)]
pub struct Calculator {
    /// From.
    pub from: Picker,
    /// To.
    pub to: Picker,
    /// Heights through the datum shift (ellipsoidal) or kept.
    pub ellipsoidal: bool,
    /// Points typed: one per line, `X Y [Z]`.
    pub input: String,
    /// The converted points (or why not).
    pub output: String,
}

impl Calculator {
    /// From the project's system to WGS84 longitude, latitude.
    pub fn new(model: &Model) -> Self {
        Self {
            from: Picker::new(&model.line.crs),
            to: Picker::new("EPSG:4326"),
            ellipsoidal: false,
            input: String::new(),
            output: String::new(),
        }
    }

    /// Converts the points typed.
    pub fn compute(&mut self) {
        self.output = match convert(
            &self.from.spec,
            &self.to.spec,
            self.ellipsoidal,
            &self.input,
        ) {
            Ok(text) => text,
            Err(e) => format!("— {e}"),
        };
    }
}

/// Converts points given one per line (`X Y [Z]`, separated by spaces,
/// commas, semicolons or tabs; empty lines and lines starting with `#`
/// kept as they are) from `from` to `to`. Geographic output in degrees
/// with 9 decimals (0.1 mm), projected with 4.
pub fn convert(from: &str, to: &str, ellipsoidal: bool, input: &str) -> Result<String, String> {
    let (a, b) = (Crs::parse(from)?, Crs::parse(to)?);
    let t = Transformation::new(
        &a,
        &b,
        if ellipsoidal {
            Heights::Ellipsoidal
        } else {
            Heights::Keep
        },
    );
    let digits = if b.is_geographic() { 9 } else { 4 };
    let mut out = Vec::new();
    for (n, line) in input.lines().enumerate() {
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') {
            out.push(line.to_owned());
            continue;
        }
        let values: Vec<f64> = text
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter(|s| !s.is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(|_| format!("line {}: \"{text}\" is not X Y [Z]", n + 1))?;
        if !(values.len() == 2 || values.len() == 3) {
            return Err(format!("line {}: give X Y or X Y Z", n + 1));
        }
        let p = t
            .point([values[0], values[1], values.get(2).copied().unwrap_or(0.0)])
            .map_err(|e| format!("line {}: {e}", n + 1))?;
        out.push(if values.len() == 3 {
            format!("{:.digits$} {:.digits$} {:.4}", p[0], p[1], p[2])
        } else {
            format!("{:.digits$} {:.digits$}", p[0], p[1])
        });
    }
    Ok(out.join("\n"))
}

/// Project › Terrain › Coordinate system › Reproject: the project moved into another
/// system, written as a new project file.
#[derive(Debug, Clone)]
pub struct Reproject {
    /// The target.
    pub to: Picker,
    /// The new project file.
    pub path: String,
    /// Why it cannot start.
    pub error: Option<String>,
}

impl Reproject {
    /// Into the system chosen, as a file next to the project's.
    pub fn new() -> Self {
        Self {
            to: Picker::default(),
            path: String::new(),
            error: None,
        }
    }
}

/// The new project's file: `<name> <EPSG code>.ohl` next to `file`.
pub fn default_path(file: &Path, spec: &str) -> PathBuf {
    let stem = file
        .file_stem()
        .map_or_else(|| "project".into(), |s| s.to_string_lossy().into_owned());
    let tag: String = spec
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    file.with_file_name(format!("{stem} {tag}.ohl"))
}

/// The page and section the **Coordinate system: user guide ↗** (Define…)
/// opens.
pub const DEFINE_HELP: (&str, &str) = ("user-guide/coordinates", "coordinate-system-define");
/// The page and section the **Coordinate system calculator: user guide ↗**
/// opens.
pub const CALCULATOR_HELP: (&str, &str) =
    ("user-guide/coordinates", "coordinate-system-calculator");
/// The page and section the **Reproject project: user guide ↗** opens.
pub const REPROJECT_HELP: (&str, &str) = ("user-guide/coordinates", "reproject-project");

/// The coordinate system windows and the reprojection running.
#[derive(Debug, Default)]
pub struct Windows {
    /// Define, when open.
    pub define: Option<Define>,
    /// Calculator, when open.
    pub calculator: Option<Calculator>,
    /// Reproject, when open.
    pub reproject: Option<Reproject>,
    /// The reprojection running, and the new file.
    pub job: Option<(crate::survey_io::Job, PathBuf)>,
}

/// What the windows ask of the application.
pub enum Request {
    /// Define: set the line's coordinate system and height datum (an
    /// edit).
    Define {
        /// The coordinate system.
        crs: String,
        /// The height datum (none: not given).
        height_datum: Option<ohl_line::HeightDatum>,
    },
    /// Open this project (the reprojected one).
    Open(PathBuf),
}

impl Windows {
    /// The open windows; returns what the application does next.
    pub fn show(&mut self, ctx: &egui::Context, model: &Model) -> Option<Request> {
        let mut request = None;
        if let Some(d) = &mut self.define {
            let mut open = true;
            let (mut ok, mut cancel) = (false, false);
            crate::menu::window("Coordinate system: define")
                .open(&mut open)
                .default_width(560.0)
                .show(ctx, |ui| {
                    ui.label(
                        "The coordinate system the project's coordinates are in. Setting it does \
                         not move the project; it is needed for any cartographic calculation \
                         (imports and exports in other systems, longitude and latitude, \
                         reprojecting).",
                    );
                    crate::help::guide_button(ui, "Coordinate system", DEFINE_HELP);
                    ui.label(format!("Now: {}", ohl_crs::describe(&model.line.crs)));
                    ui.label(format!(
                        "Height datum now: {}",
                        describe_height_datum(model)
                    ));
                    ui.separator();
                    d.picker.ui(ui, "define");
                    let valid = d.picker.crs();
                    if let Ok(c) = &valid
                        && c.is_geographic()
                    {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            "Lines are designed in a projected system in metres: choose a \
                             projected system",
                        );
                    }
                    // Unchanged, or nothing chosen (a local system no
                    // cartographic one reads): kept as it is.
                    let crs_ok = valid.as_ref().is_ok_and(|c| !c.is_geographic())
                        || d.picker.spec.trim().is_empty()
                        || d.picker.spec.trim() == model.line.crs.trim();
                    ui.separator();
                    ui.strong("Height datum");
                    ui.label(
                        egui::RichText::new(
                            "The vertical datum the heights are in (optional): its name and, \
                             when it has one, the EPSG code of its vertical system. Written on \
                             the sheets ({height_datum}); nothing is converted.",
                        )
                        .small()
                        .weak(),
                    );
                    egui::Grid::new("define-height-datum")
                        .num_columns(2)
                        .show(ui, |ui| {
                            ui.label("Name");
                            ui.add(
                                egui::TextEdit::singleline(&mut d.datum_name)
                                    .hint_text("e.g. LN02, LHN95")
                                    .desired_width(160.0),
                            );
                            ui.end_row();
                            ui.label("EPSG code");
                            ui.add(
                                egui::TextEdit::singleline(&mut d.datum_epsg)
                                    .hint_text("e.g. 5728 (optional)")
                                    .desired_width(160.0),
                            );
                            ui.end_row();
                        });
                    let datum = d.height_datum();
                    match &datum {
                        Ok(h) => {
                            let on_sheets = sheet_height_datum(h.as_ref(), d.crs_or(model))
                                .unwrap_or_else(|| "the template's text for an empty field".into());
                            ui.label(
                                egui::RichText::new(format!("On the sheets: {on_sheets}"))
                                    .small()
                                    .weak(),
                            );
                        }
                        Err(e) => {
                            crate::menu::error_label(ui, e.as_str());
                        }
                    }
                    if let Err(why) = model.can_edit() {
                        crate::menu::error_label(ui, format!("read-only: {why}"));
                    }
                    ui.horizontal(|ui| {
                        ok = ui
                            .add_enabled(
                                model.can_edit().is_ok() && crs_ok && datum.is_ok(),
                                egui::Button::new("OK"),
                            )
                            .clicked();
                        cancel = ui.button("Cancel").clicked();
                    });
                });
            if ok && let Ok(height_datum) = d.height_datum() {
                request = Some(Request::Define {
                    crs: d.crs_or(model).to_owned(),
                    height_datum,
                });
            }
            if !open || ok || cancel {
                self.define = None;
            }
        }
        if let Some(c) = &mut self.calculator {
            let mut open = true;
            crate::menu::window("Coordinate system calculator")
                .open(&mut open)
                .default_width(760.0)
                .show(ctx, |ui| {
                    crate::help::guide_button(ui, "Coordinate system calculator", CALCULATOR_HELP);
                    let before = (
                        c.from.spec.clone(),
                        c.to.spec.clone(),
                        c.ellipsoidal,
                        c.input.clone(),
                    );
                    ui.columns(2, |cols| {
                        cols[0].strong("From");
                        c.from.ui(&mut cols[0], "calc-from");
                        cols[1].strong("To");
                        c.to.ui(&mut cols[1], "calc-to");
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Swap").clicked() {
                            std::mem::swap(&mut c.from, &mut c.to);
                            // The results become the points.
                            if !c.output.starts_with('—') {
                                c.input = std::mem::take(&mut c.output);
                            }
                        }
                        ui.checkbox(&mut c.ellipsoidal, "Heights are ellipsoidal")
                            .on_hover_text(
                                "Ticked: heights go through the datum shift (GNSS heights). \
                                 Unticked: heights are kept as they are (heights above the \
                                 geoid, as on lines and surveys)",
                            );
                    });
                    ui.label(
                        egui::RichText::new(
                            "One point per line: X Y or X Y Z (east, north; longitude, latitude \
                             in degrees), separated by spaces, commas or tabs",
                        )
                        .small(),
                    );
                    ui.columns(2, |cols| {
                        cols[0].add(
                            egui::TextEdit::multiline(&mut c.input)
                                .id_salt("calc-input")
                                .code_editor()
                                .desired_rows(8)
                                .desired_width(f32::INFINITY),
                        );
                        let mut out = c.output.as_str();
                        cols[1].add(
                            egui::TextEdit::multiline(&mut out)
                                .id_salt("calc-output")
                                .code_editor()
                                .desired_rows(8)
                                .desired_width(f32::INFINITY),
                        );
                        if cols[1].button("Copy").clicked() {
                            cols[1].ctx().copy_text(c.output.clone());
                        }
                    });
                    if before
                        != (
                            c.from.spec.clone(),
                            c.to.spec.clone(),
                            c.ellipsoidal,
                            c.input.clone(),
                        )
                    {
                        c.compute();
                    }
                });
            if !open {
                self.calculator = None;
            }
        }
        if let Some(rp) = &mut self.reproject {
            let mut open = true;
            let mut start = None;
            let mut cancel = false;
            crate::menu::window("Reproject project")
                .open(&mut open)
                .default_width(560.0)
                .show(ctx, |ui| {
                    let from = Crs::parse(&model.line.crs);
                    ui.label(
                        "Moves the whole project into another coordinate system — the working \
                         line, the branches saved, the terrain surfaces, the point clouds \
                         and the DXF drawings — and writes it as a new project file; this one \
                         is not changed. Orthophotos are left out: import them again in the new \
                         system.",
                    );
                    crate::help::guide_button(ui, "Reproject project", REPROJECT_HELP);
                    ui.label(format!("From: {}", ohl_crs::describe(&model.line.crs)));
                    if from.is_err() {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            "The project's coordinate system is not defined: Project › Terrain › \
                             Coordinate system › Define first",
                        );
                    }
                    ui.separator();
                    ui.strong("To");
                    let before = rp.to.spec.clone();
                    rp.to.ui(ui, "reproject");
                    if rp.to.spec != before && !rp.to.spec.is_empty() {
                        rp.path = default_path(&model.sources.file, &rp.to.spec)
                            .display()
                            .to_string();
                    }
                    ui.horizontal(|ui| {
                        ui.label("New project file");
                        ui.add(
                            egui::TextEdit::singleline(&mut rp.path)
                                .id_salt("reproject-path")
                                .desired_width(320.0),
                        );
                        if ui.button("Choose…").clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .add_filter(
                                    "OpenOHL project",
                                    &[ohl_core::files::PROJECT_EXTENSION],
                                )
                                .set_file_name(
                                    Path::new(&rp.path)
                                        .file_name()
                                        .map_or_else(String::new, |n| {
                                            n.to_string_lossy().into_owned()
                                        }),
                                )
                                .save_file()
                        {
                            rp.path = p
                                .with_extension(ohl_core::files::PROJECT_EXTENSION)
                                .display()
                                .to_string();
                        }
                    });
                    ui.label(
                        egui::RichText::new(
                            "Heights are kept (heights above the geoid). Grid distances change \
                             with the projection's scale: check spans and stringing after. The \
                             history of versions stays in the old system.",
                        )
                        .small()
                        .weak(),
                    );
                    if let Some(e) = &rp.error {
                        crate::menu::error_label(ui, e);
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                from.is_ok() && !rp.to.spec.is_empty() && self.job.is_none(),
                                egui::Button::new("Reproject into the new project"),
                            )
                            .clicked()
                        {
                            start = Some(());
                        }
                        cancel = ui.button("Cancel").clicked();
                    });
                });
            if start.is_some() {
                match check(model, &rp.to.spec, Path::new(rp.path.trim())) {
                    Ok((from, to, path)) => {
                        let job = start_job(ctx, model, from, to, path.clone());
                        self.job = Some((job, path));
                        self.reproject = None;
                    }
                    Err(e) => rp.error = Some(e),
                }
            } else if !open || cancel {
                self.reproject = None;
            }
        }
        if let Some((job, path)) = &mut self.job
            && crate::survey_io::job_window(ctx, job)
        {
            if matches!(job.done, Some(Ok(_))) {
                request = Some(Request::Open(path.clone()));
            }
            self.job = None;
        }
        request
    }
}

/// What a reprojection needs: the two systems and a new file, or why not.
fn check(model: &Model, to: &str, path: &Path) -> Result<(Crs, Crs, PathBuf), String> {
    let e = model.editing.as_ref().map_err(Clone::clone)?;
    e.session
        .require(&e.user, ohl_session::Role::Admin)
        .map_err(|_| "only an admin of the project can reproject it".to_owned())?;
    let file = &model.sources.file;
    if !ohl_core::files::is_project_file(file) {
        return Err("a project (.ohl) is reprojected; a line file with ohl crs line".into());
    }
    let from = Crs::parse(&model.line.crs)
        .map_err(|e| format!("the project's coordinate system: {e} — define it first"))?;
    let to = Crs::parse(to)?;
    if to.is_geographic() {
        return Err(
            "lines are designed in a projected coordinate system in metres: choose a projected \
             system"
                .into(),
        );
    }
    if from == to {
        return Err("the project is in that system already".into());
    }
    if path.as_os_str().is_empty() {
        return Err("give the new project file".into());
    }
    let path = path.with_extension(ohl_core::files::PROJECT_EXTENSION);
    if path.exists() {
        return Err(format!(
            "{} exists already: choose another name (a project is never replaced)",
            path.display()
        ));
    }
    Ok((from, to, path))
}

/// Copies the project to `path` and moves the copy, in the background.
fn start_job(
    ctx: &egui::Context,
    model: &Model,
    from: Crs,
    to: Crs,
    path: PathBuf,
) -> crate::survey_io::Job {
    let source = model.sources.file.clone();
    let user = model
        .editing
        .as_ref()
        .map(|e| e.user.clone())
        .unwrap_or_default();
    let title = format!("Reproject into {}", ohl_crs::describe(to.name()));
    crate::survey_io::Job::start(title, false, ctx, move |report| {
        let result = reproject_file(&source, &path, &from, &to, &user, report);
        if result.is_err() {
            for end in ["", "-wal", "-shm"] {
                let mut p = path.clone().into_os_string();
                p.push(end);
                let _ = std::fs::remove_file(p);
            }
        }
        result
    })
}

/// Writes project `source` moved from `from` into `to` as project `path`
/// (a new file): every project line and the surfaces
/// ([`ohl_session::Session::reproject`]), then each point cloud
/// ([`ohl_pointcloud::Store::reproject_cloud`]). Heights kept.
///
/// Cost: copying the file (about as long as reading it) and ~1 µs per
/// LiDAR point. Exit clause: the point clouds' budget (the default, very
/// long).
pub fn reproject_file(
    source: &Path,
    path: &Path,
    from: &Crs,
    to: &Crs,
    user: &str,
    report: &dyn Fn(String, f32),
) -> Result<String, String> {
    let t = Transformation::new(from, to, Heights::Keep);
    let moved = |p: &mut [[f64; 3]]| t.points(p);
    report("copying the project…".into(), 0.0);
    ohl_session::Session::open(source)
        .and_then(|s| s.copy_to(path))
        .map_err(|e| e.to_string())?;
    report("moving the branches and the surfaces…".into(), 0.05);
    let mut session = ohl_session::Session::open(path).map_err(|e| e.to_string())?;
    let lines = session
        .reproject(user, to.name(), &moved)
        .map_err(|e| e.to_string())?;
    let surfaces = session.surfaces().map_err(|e| e.to_string())?.len();
    session.checkpoint().map_err(|e| e.to_string())?;
    drop(session);
    let mut store = ohl_pointcloud::Store::open(path).map_err(|e| e.to_string())?;
    let clouds = store.clouds().map_err(|e| e.to_string())?;
    let budget = ohl_core::budget::Budget::new();
    let mut points = 0;
    for (k, cloud) in clouds.iter().enumerate() {
        let share = 0.9 / clouds.len() as f32;
        let name = cloud.name.clone();
        store
            .reproject_cloud(cloud, to.name(), &moved, &budget, |done, total| {
                report(
                    format!("point cloud {name}: {done} of {total} points"),
                    0.1 + share * (k as f32 + done as f32 / total.max(1) as f32),
                );
            })
            .map_err(|e| e.to_string())?;
        points += cloud.points;
    }
    drop(store);
    report("moving the drawings…".into(), 0.98);
    let images = ohl_background::Store::open(path)
        .and_then(|s| s.reproject(to.name(), &moved))
        .map_err(|e| e.to_string())?;
    // The height model lies on the old system's grid: left out (imported
    // again in the new system), said below.
    let height = ohl_background::height::HeightStore::open(path).and_then(|s| s.delete())?;
    ohl_session::Session::open(path)
        .and_then(|s| s.checkpoint())
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "{} ➡ {}: {lines} branch(es), {surfaces} surface(s) and {} point \
         cloud(s) ({points} points) moved into {}. It opens when you close this window. Check \
         spans and stringing: grid distances change with the projection's scale.",
        ohl_crs::describe(from.name()),
        ohl_crs::describe(to.name()),
        clouds.len(),
        path.display()
    ) + &if images > 0 {
        format!(
            " The {images} orthophoto(s) are not in the new project: import them again in the \
             new system."
        )
    } else {
        String::new()
    } + if height {
        " The height model is not in the new project: import it again in the new system."
    } else {
        ""
    })
}

/// [`check`] for the tests.
#[cfg(test)]
pub fn reproject_check_for_tests(model: &Model, to: &str, path: &Path) -> Result<(), String> {
    check(model, to, path).map(|_| ())
}
