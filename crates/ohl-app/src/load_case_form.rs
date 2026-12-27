// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The **Load cases library** as a form (decided 2026-11-03: "design it so
//! that it's easy to understand and use for a human (load cases for
//! structure and load cases library) the library should be where the
//! load cases are saved then on each pylon you should have a load case
//! for structure that can be different per structure and composed of
//! cases from the library"): the file's cases listed on the left (Add,
//! Duplicate, Delete, Rename), the case picked on the right in plain
//! sections — 1 Weather, 2 Wind on the wires, 3 Wires removed and wires
//! broken, 4 Ice and wind on single spans (2026-11-29), 5 Wind on the
//! structures, 6 Ice and snow on the structures, 7 Factors and local
//! conditions, 8 Tags and description, 9 Applies to
//! (2026-11-15: the structures taking the case and how, ticked per
//! structure — the case's own list, [`ohl_line::Line::give_case`]; a
//! change is one command of the project, not part of the file).
//!
//! The form edits the cases ([`ohl_loads::LoadCases`]) and writes the
//! file with `ohl_loads`' own writer ([`ohl_loads::LoadCases::to_toml`],
//! at the lowest version its cases need); the page's **Save** keeps it
//! (in a project one undoable edit, as every library file). A file written
//! from the form loses its comments: **Fields (expert)** edits the text's
//! fields as before.

use std::collections::HashMap;

use eframe::egui;
use ohl_loads::{
    BrokenSpan, BrokenWire, LoadCase, LoadCases, RemovedWire, SpanSide, StructureIce,
    WindDirection, WireCondition, WireSelect, WireSide,
};
use ohl_weather::{WeatherCase, WindSide};

/// The form's state: the cases as edited, and the text they mirror.
#[derive(Debug, Default)]
pub struct Form {
    /// The file's text the cases were read from (or written to).
    mirror: Option<String>,
    /// The cases (none: the file does not read as load cases).
    pub cases: Option<LoadCases>,
    /// Why the file does not read as load cases.
    pub unreadable: Option<String>,
    /// A case being renamed: the name typed.
    renaming: Option<String>,
    /// A rename asked of the project (old name, new name): one command
    /// renaming the case in the file and in the structures' sets
    /// ([`crate::load_case_sets::rename_command`]); taken by the page.
    pub rename: Option<(String, String)>,
    /// Numbers being typed, by field (a number half typed does not read).
    buffers: HashMap<String, String>,
    /// *9 Applies to*: its state.
    applies: AppliesTo,
    /// A change of which structures take a case, asked of the project
    /// (one command, [`crate::load_case_sets::give_command`]); taken by
    /// the page.
    pub give: Option<Give>,
    /// **Add the default cases…** asked: what it adds, shown to confirm.
    adding_defaults: bool,
    /// The default cases were added with one that goes only to some
    /// structures (the 60 N/m ice, at or above 1000 m): its own list to put
    /// in the line (one command, [`crate::default_cases::groups_command`]);
    /// taken by the page.
    pub default_groups: bool,
    /// **Add the default cases…** without the default weather cases they
    /// name (the tick [`ALSO_WEATHER`] unticked; ticked by default).
    skip_weather: bool,
    /// The default weather cases to add with the default load cases (the
    /// weather case file, its own change: one undo step;
    /// [`crate::default_cases::weather_with`]); taken by the page.
    pub default_weather: Vec<String>,
}

/// The tick of **Add the default cases…** adding the default weather
/// cases the default load cases name that the project lacks (2026-11-15:
/// a load case whose weather case is missing cannot be computed).
pub const ALSO_WEATHER: &str =
    "Also add the default weather cases they name that the project lacks";

/// Structures made to take a load case (`take`) and not to (`drop`),
/// through the case's own list (decided 2026-11-15: "manual should always
/// be available where load cases rules are defined … Not per type but
/// per position").
#[derive(Debug, Clone, PartialEq)]
pub struct Give {
    /// The case, by name.
    pub case: String,
    /// The structures to take it.
    pub take: Vec<String>,
    /// The structures not to take it.
    pub drop: Vec<String>,
}

/// The line resolved for *9 Applies to*: (line version, its groups, what
/// each structure takes, the structures' stations).
type Resolved = (
    u64,
    Vec<ohl_line::StructureGroup>,
    ohl_line::CaseSets,
    std::collections::BTreeMap<String, ohl_line::Facts>,
);

/// *9 Applies to*: the ticks being dragged, the line resolved.
#[derive(Debug, Default)]
struct AppliesTo {
    /// The ticks as dragged (case, the structures ticked): asked as one
    /// change when the button is let go.
    pending: Option<(String, Vec<String>)>,
    /// The line resolved (while its version and groups are as they were).
    cache: Option<Resolved>,
    /// The structures listed for a case, with who takes it.
    listed: Option<Listed>,
}

/// *9 Applies to*'s list, made again when the case, the line resolved or
/// the routes worked on changed.
#[derive(Debug)]
struct Listed {
    case: String,
    worked: std::collections::BTreeSet<String>,
    /// The structures taking the case.
    takers: Vec<String>,
    /// Each structure: where it stands, its type, how it takes the case.
    rows: crate::object_list::Rows,
}

/// What the form needs from the project.
pub struct FormContext<'a> {
    /// The project's weather cases (the only ones a case may name).
    pub weather: &'a [WeatherCase],
    /// The line (its sections for the removed and broken wires; none: a
    /// file opened alone).
    pub line: Option<&'a ohl_line::Line>,
    /// The file is the project's own: a rename is one command of the
    /// project, renaming the case in the structures' sets too.
    pub project: bool,
    /// The page has changes not saved (a rename of the project waits for
    /// them to be saved or discarded).
    pub dirty: bool,
    /// The file is the load case library the line uses (*9 Applies to*
    /// shows and changes which structures take its cases).
    pub in_use: bool,
    /// The case names of the library as saved (a case not saved yet
    /// cannot be given to structures); none: not read.
    pub known: Option<&'a [String]>,
    /// The structures selected (the Structures table, a view): *Add the
    /// N selected*.
    pub selected: &'a [String],
    /// The line's version (*9 Applies to* resolves the line again when it
    /// changes).
    pub line_version: u64,
    /// The routes worked on (none: every route): *9 Applies to* lists
    /// their structures first.
    pub work_routes: Option<&'a std::collections::BTreeSet<String>>,
    /// Why the line cannot be changed (read-only), if it cannot.
    pub read_only: Option<&'a str>,
}

impl Form {
    /// Reads the cases again when the file's text changed (opened,
    /// discarded, edited in Fields).
    pub fn sync(&mut self, text: &str) {
        if self.mirror.as_deref() == Some(text) {
            return;
        }
        match LoadCases::read_unchecked(text) {
            Ok(c) => {
                self.cases = Some(c);
                self.unreadable = None;
            }
            Err(e) => {
                self.cases = None;
                self.unreadable = Some(e);
            }
        }
        self.mirror = Some(text.to_owned());
        self.buffers.clear();
        self.renaming = None;
    }

    /// The text of the cases as edited (`ohl_loads`' writer), now
    /// mirrored.
    fn written(&mut self) -> Option<String> {
        let text = self.cases.as_ref()?.to_toml();
        self.mirror = Some(text.clone());
        Some(text)
    }
}

/// A number field: the value shown (or the text being typed), the new
/// value when a number was typed. `label` names it (for screen readers
/// and tests).
fn number(
    ui: &mut egui::Ui,
    buffers: &mut HashMap<String, String>,
    key: &str,
    label: &str,
    value: f64,
    width: f32,
) -> Option<f64> {
    number_or_default(ui, buffers, key, label, value, None, width)
}

/// [`number`] for a value with a default (decided 2026-11-15: "the default
/// should show what the value is even if greyed out"): at the default
/// (`default`: its value and where it comes from), its text greyed with
/// the source in the hover; typing another value gives it.
fn number_or_default(
    ui: &mut egui::Ui,
    buffers: &mut HashMap<String, String>,
    key: &str,
    label: &str,
    value: f64,
    default: Option<(f64, &str)>,
    width: f32,
) -> Option<f64> {
    let l = ui.label(label);
    let mut text = buffers
        .get(key)
        .cloned()
        .unwrap_or_else(|| format_number(value));
    let mut edit = egui::TextEdit::singleline(&mut text)
        .id_salt(("load-case-number", key))
        .desired_width(width);
    let at_default = default.filter(|(d, _)| *d == value && !buffers.contains_key(key));
    if at_default.is_some() {
        edit = edit.text_color(ui.visuals().weak_text_color());
    }
    let mut r = ui.add(edit).labelled_by(l.id);
    if let Some((_, source)) = at_default {
        r = r.on_hover_text(format!("{source} — type another value to change it"));
    }
    let mut out = None;
    if r.changed() {
        if let Ok(v) = text.trim().replace(',', ".").parse::<f64>()
            && v.is_finite()
        {
            out = Some(v);
        }
        buffers.insert(key.to_owned(), text);
    } else if !r.has_focus() {
        buffers.remove(key);
    }
    out
}

/// A value the case does not give, greyed: what applies and where it
/// comes from (decided 2026-11-15).
fn inherited(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    ui.label(egui::RichText::new(text.into()).small().weak())
}

/// A greyed, disabled field showing the value that applies where the case
/// gives none (`label` names it, as the field ticking "own …" opens), with
/// where it comes from beside it.
fn shown(ui: &mut egui::Ui, key: &str, label: &str, value: f64, width: f32, source: &str) {
    let l = ui.label(egui::RichText::new(label).weak());
    let mut text = format_number(value);
    ui.add_enabled(
        false,
        egui::TextEdit::singleline(&mut text)
            .id_salt(("load-case-shown", key))
            .desired_width(width),
    )
    .labelled_by(l.id)
    .on_disabled_hover_text(format!(
        "{source}: not given by the case (tick to give one)"
    ));
    inherited(ui, format!("({source})"));
}

/// A direction in words, its name first: "from the right (90°)", "from
/// 30°".
fn direction_words(d: WindDirection) -> String {
    let a = d.degrees();
    let deg = format_number(a);
    match a {
        0.0 => "from ahead (0°)".into(),
        90.0 => "from the right (90°)".into(),
        180.0 => "from behind (180°)".into(),
        270.0 => "from the left (270°)".into(),
        _ => format!("from {deg}°"),
    }
}

/// The direction the wind on the wires comes from in case `case` with
/// weather case `weather` — the case's wind direction (version 7), else
/// the weather case's at an angle, else across from the side
/// (`wind_from`, the case's or the weather case's) — as the computation
/// takes it: [`LoadCase::structure_wind`]'s direction for the bodies when
/// the case gives them none ("as the wires"; decided 2026-11-15: never a
/// fixed "right" when the wind is at an angle).
pub fn wires_direction(case: &LoadCase, weather: &WeatherCase) -> WindDirection {
    let mut c = case.clone();
    c.on_structure.direction = None;
    c.structure_wind(weather).direction
}

/// A length in m as mm, one decimal.
fn mm(t: f64) -> String {
    format!("{:.1} mm", t * 1000.0)
}

/// The ice case `case` puts on each structure of `line` with weather case
/// `weather` — [`LoadCase::structure_ice_at`], the computation's own — in
/// a few words: "T3 20.0 mm, T5 10.0 mm (2 of 8 structures; the others
/// none)". Err: the computation refuses it (no density).
fn ice_by_structure(
    case: &LoadCase,
    weather: &WeatherCase,
    line: Option<&ohl_line::Line>,
) -> Result<String, String> {
    let Some(line) = line else {
        return Ok("per structure (Structures table › local conditions)".into());
    };
    let mut iced = Vec::new();
    for s in &line.structures {
        if let Some(i) = case.structure_ice_at(weather, Some(s))? {
            iced.push(format!("{} {}", s.id, mm(i.thickness)));
        }
    }
    let n = line.structures.len();
    Ok(if iced.is_empty() {
        "no structure gives local ice (Structures table › local conditions): none".into()
    } else {
        let more = iced.len().saturating_sub(6);
        let mut s = iced.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
        if more > 0 {
            s.push_str(&format!(" and {more} more"));
        }
        format!(
            "{s} ({} of {n} structure(s){}; per structure, see Applies to)",
            iced.len(),
            if iced.len() < n {
                "; the others none"
            } else {
                ""
            }
        )
    })
}

/// What the ice choice of case `case` puts on the structures with weather
/// case `weather`, in words, from [`LoadCase::structure_ice_at`] and
/// [`LoadCase::takes_local_ice`] (the computation's own): for *default*
/// the rule's outcome, for the local ice each structure's, for the wires'
/// ice the thickness it gives. Err: the computation refuses it (a weather
/// case giving its ice per metre of wire for the wires' ice).
fn ice_effect(
    case: &LoadCase,
    weather: &WeatherCase,
    line: Option<&ohl_line::Line>,
) -> Result<String, String> {
    // A density refused is said at the density's row.
    let per_structure = || {
        ice_by_structure(case, weather, line)
            .unwrap_or_else(|_| "per structure — it needs a density (below)".into())
    };
    let factor = case.on_structure.ice_factor;
    Ok(match case.on_structure.ice {
        None if case.takes_local_ice(weather) => {
            format!("default: each structure's local ice — {}", per_structure())
        }
        None if !case.use_local => "default: none here — the case does not take the local \
                                    conditions (Use local conditions, section 7)"
            .into(),
        None => format!(
            "default: none here — weather case \"{}\" has no ice",
            weather.name
        ),
        Some(StructureIce::NoIce) => "no ice on the structures".into(),
        Some(StructureIce::Local) => format!("each structure's local ice — {}", per_structure()),
        Some(StructureIce::Weather) => {
            let wires = mm(weather.ice_thickness.si());
            let f = format_number(factor.unwrap_or(1.0));
            match case.structure_ice_at(weather, None)? {
                Some(i) => format!(
                    "the wires' ice: {wires} × {f} = {} on every structure taking the case",
                    mm(i.thickness)
                ),
                None => format!(
                    "the wires' ice: {wires} × {f} — none: weather case \"{}\" gives no ice \
                     thickness",
                    weather.name
                ),
            }
        }
        Some(StructureIce::Thickness(t)) => match case.structure_ice_at(weather, None) {
            Ok(Some(i)) => format!(
                "{} × {} = {} on every structure taking the case",
                mm(t),
                format_number(factor.unwrap_or(1.0)),
                mm(i.thickness)
            ),
            Ok(None) => "0 mm: no ice on the structures".into(),
            Err(_) => format!("{} on every structure taking the case", mm(t)),
        },
    })
}

/// The density of the ice on the structures where the case gives none, as
/// the computation takes it ([`LoadCase::structure_ice_at`]: with the
/// wires' ice the weather case's or glaze ice, else
/// [`LoadCase::ice_density`]), and where it comes from. Err: none (the
/// computation refuses it).
fn inherited_density(case: &LoadCase, weather: &WeatherCase) -> Result<(f64, String), String> {
    if case.on_structure.ice == Some(StructureIce::Weather) {
        // The computation's value where it puts ice; the same rule's
        // value (glaze ice where the weather case gives none) where the
        // weather case has no thickness.
        let d = match case.structure_ice_at(weather, None) {
            Ok(Some(i)) => i.density,
            _ => weather.ice_density_or_glaze().si(),
        };
        let source = if weather.ice_density.is_some() {
            "the weather case's".to_owned()
        } else {
            "glaze ice, the weather case gives none".to_owned()
        };
        return Ok((d, source));
    }
    case.ice_density(weather)
        .map(|d| (d, "the weather case's".to_owned()))
}

/// The snow coefficients in words, with the standard's values and clauses.
fn snow_about(values: Result<&ohl_line::local::SnowValues, &str>) -> String {
    let given = match values {
        Ok(v) => {
            let c = |c: &ohl_line::local::SnowCoefficient| {
                let space = if c.condition.is_empty() { "" } else { " " };
                format!("{:?}{space}{} ({})", c.value, c.condition, c.clause)
            };
            format!(
                "{}: μ the shape coefficient, {} — taken for a structure's horizontal surfaces, \
                 an assumption the engineer is to confirm for a pylon; C_e the exposure \
                 coefficient, {}; C_T the thermal coefficient, {}.",
                v.standard,
                c(&v.shape),
                c(&v.exposure),
                c(&v.thermal)
            )
        }
        Err(why) => format!(
            "The standard's values are missing: {why}. μ the shape coefficient, C_e the exposure \
             coefficient, C_T the thermal coefficient."
        ),
    };
    format!(
        "{given} q = μ·C_e·C_T·s_k on each member's plan, s_k each structure's snow on the \
         ground (Structures table › local conditions)."
    )
}

/// The snow case `case` puts on each structure of `line` —
/// [`LoadCase::structure_snow_at`], the computation's own — in a few
/// words.
fn snow_by_structure(case: &LoadCase, line: Option<&ohl_line::Line>) -> String {
    let Some(line) = line else {
        return "s_k per structure (Structures table › local conditions)".into();
    };
    let mut snowed: Vec<String> = Vec::new();
    let mut beyond: (Vec<&str>, String) = Default::default();
    for s in &line.structures {
        if let Some(why) = case.structure_snow_beyond(Some(s)) {
            beyond.0.push(&s.id);
            beyond.1 = why;
        }
        match case.structure_snow_at(Some(s)) {
            Ok(Some(o)) => snowed.push(format!(
                "{} s_k {:.2} kN/m², q {:.2} kN/m²",
                s.id,
                o.ground / 1000.0,
                o.load() / 1000.0
            )),
            Ok(None) => {}
            // The standard's values missing: the same at every structure
            // that needs them.
            Err(e) => return e,
        }
    }
    let n = line.structures.len();
    if snowed.is_empty() {
        return "s_k per structure (Structures table › local conditions): NOT ON THE SAFE SIDE: \
                none gives its snow on the ground, so this case's snow is left out and its \
                weight is missing from the loads. Give s_k there, or untick the snow"
            .into();
    }
    let more = snowed.len().saturating_sub(4);
    let mut s = snowed
        .iter()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if more > 0 {
        s.push_str(&format!(" and {more} more"));
    }
    let mut s = format!(
        "s_k per structure (Structures table): {s} ({} of {n} structure(s))",
        snowed.len()
    );
    if snowed.len() < n {
        s.push_str(
            ". The others give no snow on the ground: this case's snow is left out there, NOT ON \
             THE SAFE SIDE (a pole's shaft takes none)",
        );
    }
    if !beyond.0.is_empty() {
        s.push_str(&format!(". At {}: {}", beyond.0.join(", "), beyond.1));
    }
    s
}

/// A number as typed back: no trailing zeros.
fn format_number(x: f64) -> String {
    let t = format!("{x:.6}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" { "0".into() } else { t.into() }
}

/// A section's number of spans and its sets.
fn spans_of(s: &ohl_line::Section) -> (usize, Vec<u32>) {
    let mut sets: Vec<u32> = s.points.iter().map(|p| p.set).collect();
    sets.sort_unstable();
    sets.dedup();
    (s.points.len().saturating_sub(1), sets)
}

/// A heading of the form: number and title, a line saying what it is.
fn heading(ui: &mut egui::Ui, n: u32, title: &str, what: &str) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(format!("{n}  {title}")).strong());
    ui.label(egui::RichText::new(what).small().weak());
}

/// The form: the cases on the left, the one picked on the right. Returns
/// the file's new text when an edit was made. `error`: why the file as
/// edited does not check (shown in a box of its own height).
pub fn ui(
    ui: &mut egui::Ui,
    form: &mut Form,
    item: &mut usize,
    cx: &FormContext<'_>,
    error: Option<&str>,
) -> Option<String> {
    let Some(cases) = form.cases.as_mut() else {
        crate::menu::error_label(
            ui,
            format!(
                "The file does not read as load cases: {} — edit it in Fields (expert).",
                form.unreadable.as_deref().unwrap_or("?")
            ),
        );
        return None;
    };
    let mut changed = false;
    let mut request = None;
    let mut give = None;
    let buffers = &mut form.buffers;
    let applies = &mut form.applies;
    egui::Panel::left(egui::Id::new("load-case-form-list"))
        .resizable(true)
        .default_size(210.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button("Add")
                    .on_hover_text("A new case: the first weather case, every factor 1")
                    .clicked()
                {
                    let taken: Vec<String> = cases.cases.iter().map(|c| c.name.clone()).collect();
                    let name =
                        crate::editors::next_id(taken.iter().map(String::as_str), "new case");
                    let weather = cx
                        .weather
                        .first()
                        .map_or("everyday".to_owned(), |w| w.name.clone());
                    let mut c = LoadCase::from_weather(&weather);
                    c.name = name;
                    c.description.clear();
                    c.tags.clear();
                    cases.cases.push(c);
                    *item = cases.cases.len() - 1;
                    buffers.clear();
                    changed = true;
                }
                if ui
                    .add_enabled(*item < cases.cases.len(), egui::Button::new("Duplicate"))
                    .on_hover_text("A copy of the case picked, under a new name")
                    .clicked()
                {
                    let taken: Vec<String> = cases.cases.iter().map(|c| c.name.clone()).collect();
                    let mut c = cases.cases[*item].clone();
                    c.name = crate::editors::next_id(taken.iter().map(String::as_str), &c.name);
                    cases.cases.insert(*item + 1, c);
                    *item += 1;
                    buffers.clear();
                    changed = true;
                }
                let takers = match (cx.line, cases.cases.get(*item)) {
                    (Some(line), Some(c)) => crate::load_case_sets::takers(line, &c.name),
                    _ => Vec::new(),
                };
                if ui
                    .add_enabled(*item < cases.cases.len(), egui::Button::new("Delete"))
                    .on_hover_text(if takers.is_empty() {
                        "Delete the case picked (no structure group ticks it)".to_owned()
                    } else {
                        format!(
                            "Delete the case picked: group(s) {} tick it; their structures are \
                             then not checked in it (said in the usage and the Structures table)",
                            takers.join(", ")
                        )
                    })
                    .clicked()
                {
                    cases.cases.remove(*item);
                    *item = item.saturating_sub(1);
                    buffers.clear();
                    changed = true;
                }
                if ui
                    .add_enabled(*item < cases.cases.len(), egui::Button::new("Rename"))
                    .on_hover_text(if cx.project {
                        "Give the case picked another name: in the file, in every structure group \
                         ticking it and in its own list (Applies to), one change (undone as one)"
                    } else {
                        "Give the case picked another name (a file outside a project: the \
                         structures' sets naming it are not renamed)"
                    })
                    .clicked()
                {
                    form.renaming = Some(cases.cases[*item].name.clone());
                }
                // OpenOHL's default load cases (decided 2026-11-15): those
                // missing, by name, after a look at what they are.
                if ui
                    .button(crate::default_cases::ADD_BUTTON)
                    .on_hover_text(
                        "OpenOHL's default load cases for the structures — arbitrary values for \
                         checking (not from a design code): those this file lacks (by name) \
                         are added; a case of the same name is never replaced. Save keeps them \
                         (one change, one undo).",
                    )
                    .clicked()
                {
                    form.adding_defaults = !form.adding_defaults;
                }
            });
            if form.adding_defaults {
                let (missing, kept) = crate::default_cases::missing_load_cases(cases);
                let lacking = crate::default_cases::weather_missing(&missing, cx.weather);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    if missing.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "The default load cases are all there (by name): nothing to add.",
                            )
                            .small(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(format!(
                                "Adds {} default case(s), arbitrary values for checking (not from \
                                 a design code): {}",
                                missing.len(),
                                missing
                                    .iter()
                                    .map(|c| c.name.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ))
                            .small(),
                        );
                    }
                    if !kept.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "Already there by name, kept as they are: {}",
                                kept.join(", ")
                            ))
                            .small()
                            .weak(),
                        );
                    }
                    if !lacking.is_empty() {
                        crate::menu::message(
                            ui,
                            egui::RichText::new(format!(
                                "They name weather cases the project does not have: {} — a load \
                                 case whose weather case is missing cannot be computed",
                                lacking.join(", "),
                            ))
                            .small(),
                            Some(ui.visuals().warn_fg_color),
                        );
                        let mut also = !form.skip_weather;
                        if ui
                            .checkbox(&mut also, ALSO_WEATHER)
                            .on_hover_text(
                                "The default weather cases of those names are added to the \
                                 project's weather case file at once (its own change, one undo \
                                 step; a weather case of the same name is never replaced); \
                                 unticked, add them yourself in Project › Criteria › Weather cases \
                                 › Add the default cases…",
                            )
                            .changed()
                        {
                            form.skip_weather = !also;
                        }
                    }
                    ui.horizontal(|ui| {
                        if !missing.is_empty()
                            && ui
                                .button(format!("Add {} case(s)", missing.len()))
                                .clicked()
                        {
                            let first = cases.cases.len();
                            // The 60 N/m ice only at or above 1000 m:
                            // its own list's rule, a command of the line.
                            form.default_groups = missing
                                .iter()
                                .any(|c| c.name == ohl_loads::DEFAULT_HIGH_ICE_CASE);
                            if !form.skip_weather {
                                form.default_weather = lacking.clone();
                            }
                            cases.cases.extend(missing.iter().cloned());
                            *item = first;
                            buffers.clear();
                            changed = true;
                            form.adding_defaults = false;
                        }
                        if ui.button("Cancel").clicked() {
                            form.adding_defaults = false;
                        }
                    });
                });
            }
            if let Some(name) = &mut form.renaming {
                ui.horizontal(|ui| {
                    let l = ui.label("new name");
                    ui.add(egui::TextEdit::singleline(name).desired_width(120.0))
                        .labelled_by(l.id);
                });
                let taken = cases
                    .cases
                    .iter()
                    .enumerate()
                    .any(|(k, c)| k != *item && c.name == name.trim());
                let why = if name.trim().is_empty() {
                    Some("a name, please")
                } else if taken {
                    Some("another case has this name")
                } else if cx.project && cx.dirty {
                    Some(
                        "Save or discard the changes first: the rename is one change of the \
                         project, with the structures' sets",
                    )
                } else {
                    None
                };
                // Some(true): renamed, Some(false): cancelled.
                let mut done = None;
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(why.is_none(), egui::Button::new("OK"))
                        .on_disabled_hover_text(why.unwrap_or(""))
                        .clicked()
                    {
                        done = Some(true);
                    } else if ui.button("Cancel").clicked() {
                        done = Some(false);
                    }
                });
                if done == Some(true)
                    && let Some(c) = cases.cases.get_mut(*item)
                {
                    if cx.project {
                        // One command of the project (the page reads the
                        // file again after it).
                        request = Some((c.name.clone(), name.trim().to_owned()));
                    } else {
                        c.name = name.trim().to_owned();
                        changed = true;
                    }
                }
                if done.is_some() {
                    form.renaming = None;
                }
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("load-case-form-names")
                .show(ui, |ui| {
                    for (k, c) in cases.cases.iter().enumerate() {
                        let bad = c.validate().is_err();
                        let text = if bad {
                            egui::RichText::new(format!("{} ⚠", c.name))
                                .color(ui.visuals().warn_fg_color)
                        } else {
                            egui::RichText::new(&c.name)
                        };
                        if ui
                            .selectable_label(k == *item, text)
                            .on_hover_text(summary(c))
                            .clicked()
                        {
                            *item = k;
                            buffers.clear();
                            form.renaming = None;
                        }
                    }
                });
        });
    egui::CentralPanel::default().show(ui, |ui| {
        if let Some(e) = error {
            // A long error stays in a box of its own height.
            egui::ScrollArea::vertical()
                .id_salt("load-case-form-error")
                .max_height(70.0)
                .show(ui, |ui| {
                    crate::menu::error_label(ui, egui::RichText::new(e).small());
                });
        }
        let Some(case) = cases.cases.get_mut(*item) else {
            ui.label("No case: Add one on the left.");
            return;
        };
        if let Err(e) = case.validate() {
            crate::menu::error_label(ui, egui::RichText::new(e).small());
        }
        egui::ScrollArea::vertical()
            .id_salt("load-case-form-case")
            .auto_shrink(false)
            .show(ui, |ui| {
                changed |= case_ui(ui, case, *item, cx, buffers);
                give = applies_to_ui(ui, &case.name, cx, applies);
            });
    });
    if request.is_some() {
        form.rename = request;
    }
    if give.is_some() {
        form.give = give;
    }
    if changed { form.written() } else { None }
}

/// A case in a few words, for the list's hover.
fn summary(c: &LoadCase) -> String {
    let mut out = format!(
        "weather {}, wires {}, factors V {} T {} L {}, φ {}",
        c.weather,
        c.condition.words(),
        c.vertical,
        c.transverse,
        c.longitudinal,
        c.strength
    );
    for r in &c.removed {
        out.push_str(&format!("; {}", r.describe()));
    }
    for b in c.broken_wires() {
        out.push_str(&format!("; {}", b.describe()));
    }
    if c.use_local {
        out.push_str("; local conditions");
    }
    out
}

/// The case's sections; true when changed.
fn case_ui(
    ui: &mut egui::Ui,
    case: &mut LoadCase,
    item: usize,
    cx: &FormContext<'_>,
    buffers: &mut HashMap<String, String>,
) -> bool {
    let mut changed = false;
    let key = |what: &str| format!("{item}:{what}");
    ui.label(egui::RichText::new(&case.name).heading());
    // 1 Weather.
    heading(
        ui,
        1,
        "Weather",
        "The weather case of the project this load case takes (temperature, wind, ice on the \
         wires), and the wires' condition.",
    );
    let weather = cx.weather.iter().find(|w| w.name == case.weather);
    ui.horizontal(|ui| {
        let l = ui.label("Weather case");
        egui::ComboBox::from_id_salt("load-case-weather")
            .selected_text(if weather.is_some() {
                case.weather.clone()
            } else {
                format!("{} (not in the project)", case.weather)
            })
            .width(220.0)
            .show_ui(ui, |ui| {
                for w in cx.weather {
                    if ui
                        .selectable_label(w.name == case.weather, &w.name)
                        .on_hover_text(w.summary())
                        .clicked()
                        && w.name != case.weather
                    {
                        case.weather = w.name.clone();
                        changed = true;
                    }
                }
            })
            .response
            .labelled_by(l.id)
            .on_hover_text(
                "Only the project's weather cases (Project › Criteria › Weather cases): a load \
                 case naming another is refused when the loads are computed",
            );
    });
    if weather.is_none() {
        crate::menu::error_label(
            ui,
            egui::RichText::new(format!(
                "\"{}\" is not a weather case of the project: pick one",
                case.weather
            ))
            .small(),
        );
    }
    ui.horizontal(|ui| {
        ui.label("Wires");
        egui::ComboBox::from_id_salt("load-case-condition")
            .selected_text(case.condition.words())
            .width(260.0)
            .show_ui(ui, |ui| {
                for c in WireCondition::ALL {
                    if ui
                        .selectable_label(c == case.condition, c.words())
                        .clicked()
                        && c != case.condition
                    {
                        case.condition = c;
                        changed = true;
                    }
                }
            })
            .response
            .on_hover_text(
                "The wires' state: as strung, after creep, after the heaviest load, or the \
                 one that sags more (the line's Creep-Stretch settings)",
            );
        if case.condition == WireCondition::default() {
            inherited(ui, "(the default: as strung)");
        }
    });
    // 2 Wind on the wires: only when the weather case has wind.
    let windy = weather.is_some_and(|w| w.wind_pressure.si() > 0.0);
    if let (true, Some(w)) = (windy, weather) {
        // The weather case's own direction (at an angle, or across from
        // its side), as the computation takes it (the body's default:
        // `LoadCase::structure_wind` of a case giving no direction).
        let theirs = wires_direction(&LoadCase::from_weather(&w.name), w);
        heading(
            ui,
            2,
            "Wind on the wires",
            "Which side the wind on the wires and strings comes from, looking ahead along the \
             line.",
        );
        ui.horizontal(|ui| {
            for (label, value) in [
                (
                    format!("as the weather case: {}", direction_words(theirs)),
                    None,
                ),
                ("from the left".to_owned(), Some(WindSide::Left)),
                ("from the right".to_owned(), Some(WindSide::Right)),
            ] {
                if ui
                    .radio(case.wind_from == value, label)
                    .on_hover_text("No extra time: one solve per section as always")
                    .clicked()
                    && case.wind_from != value
                {
                    case.wind_from = value;
                    changed = true;
                }
            }
        });
        // The direction the wires take in this case: the case's wind
        // direction (version 7, Fields (expert)) over the side above.
        let used = wires_direction(case, w);
        if case.wind_direction.is_some() {
            inherited(
                ui,
                format!(
                    "The wires: {} — the case's wind direction (Fields (expert)), which replaces \
                     the side above",
                    direction_words(used)
                ),
            );
        } else {
            inherited(ui, format!("The wires: {}", direction_words(used)));
        }
        if !case.wind_directions.is_empty() {
            inherited(
                ui,
                format!(
                    "Solved once per direction of the case's set (Fields (expert)): {}",
                    case.wind_directions
                        .iter()
                        .map(|d| direction_words(*d))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            );
        }
    } else if case.wind_from.is_some() {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(
                    "The wind side given has no effect: this weather case has no wind.",
                )
                .small()
                .color(ui.visuals().warn_fg_color),
            );
            if ui.small_button("Clear it").clicked() {
                case.wind_from = None;
                changed = true;
            }
        });
    }
    // 3 Wires removed and wires broken.
    heading(
        ui,
        3,
        "Wires removed and wires broken",
        "Removed: a wire not strung yet (a construction state, e.g. a tension tower with some \
         phases missing) — every span of that section is left out, it puts no load anywhere. \
         Broken: a real break of a wire that is there — that section is solved with the wire \
         of the span gone, the strings at its ends swing to the spans left.",
    );
    changed |= wires_ui(ui, case, cx);
    // 4 Ice and wind on single spans (2026-11-29).
    heading(
        ui,
        4,
        "Ice and wind on single spans",
        "Unbalanced ice and wind: the spans behind or ahead of each structure (or only some of \
         its wires) take their own share of the weather case's ice and wind, or an added \
         weight — relative to the structure whose loads are computed, so each structure is \
         solved with the rules about itself. No rule: every span the weather case.",
    );
    changed |= spans_ui(ui, case, item, cx, buffers);
    // 5 Wind on the structures.
    heading(
        ui,
        5,
        "Wind on the structures",
        "The wind on the structures' own bodies (wind bands, members, poles). The wires keep \
         the weather case's wind.",
    );
    changed |= structure_wind_ui(ui, case, item, weather, buffers);
    // 6 Ice and snow on the structures.
    heading(
        ui,
        6,
        "Ice and snow on the structures",
        "Weight on the structures' members (ice all round each member, snow on its plan) and on \
         poles (ice); the wires' ice is the weather case's.",
    );
    changed |= ice_snow_ui(ui, case, item, weather, cx.line, buffers);
    // 7 Factors and local conditions.
    heading(
        ui,
        7,
        "Factors",
        "Load factors on the vertical, transverse and longitudinal loads, and the strength \
         (resistance) factor φ of the capacity checks.",
    );
    ui.horizontal_wrapped(|ui| {
        for (what, label, value) in [
            ("vertical", "vertical ×", &mut case.vertical),
            ("transverse", "transverse ×", &mut case.transverse),
            ("longitudinal", "longitudinal ×", &mut case.longitudinal),
            ("strength", "strength φ", &mut case.strength),
        ] {
            // 1 (no factor) greyed: the value of a case that gives none.
            if let Some(v) = number_or_default(
                ui,
                buffers,
                &key(what),
                label,
                *value,
                Some((1.0, "1, the default (no factor)")),
                50.0,
            ) && v != *value
            {
                *value = v;
                changed = true;
            }
        }
    });
    if ui
        .checkbox(&mut case.use_local, "Use local conditions")
        .on_hover_text(
            "Takes each structure's local conditions (Structures table): the wires solved with \
             their spans' wind and ice for strength (from the structures' wind_static and \
             wire_ice), the wind on each structure's body times its wind_static. The same as \
             ticking Use local conditions in Checks › Structure loads, for this case always. \
             Cost: the sections solved once more (on the line with the local conditions) when \
             a structure gives some.",
        )
        .changed()
    {
        changed = true;
    }
    // 8 Tags and description.
    heading(
        ui,
        8,
        "Tags and description",
        "What the case stands for (a code clause, a limit state); tags separated by commas.",
    );
    ui.horizontal(|ui| {
        let l = ui.label("Tags");
        let mut tags = buffers
            .get(&key("tags"))
            .cloned()
            .unwrap_or_else(|| case.tags.join(", "));
        let r = ui
            .add(egui::TextEdit::singleline(&mut tags).desired_width(260.0))
            .labelled_by(l.id);
        if r.changed() {
            let new: Vec<String> = tags
                .split(',')
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .collect();
            buffers.insert(key("tags"), tags);
            if new != case.tags {
                case.tags = new;
                changed = true;
            }
        } else if !r.has_focus() {
            buffers.remove(&key("tags"));
        }
    });
    let l = ui.label("Description");
    if ui
        .add(
            egui::TextEdit::multiline(&mut case.description)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(l.id)
        .changed()
    {
        changed = true;
    }
    changed
}

/// *9 Applies to*: the help (the short line, the longer text behind the
/// (?)).
pub const APPLIES_HELP: (&str, &str) = (
    "Which structures take this case: ticked. Tick or untick them here, per structure, whatever \
     its type.",
    "Each row: the structure, its station on its alignment, its type, and how it gets the case \
     — through a structure group (picked there, or by a rule of it: type, line angle, station, \
     dead end), in no group (every case), or picked here. Ticking a structure that does not take \
     the case picks it in the case's own list: it takes the case on top of its groups' cases. \
     Unticking one picked here takes it out; unticking one that gets the case through a group's \
     rule, a group it is picked in, or by being in no group excludes it here: exactly this case \
     leaves it, nothing else changes — or change the rule in Project › Structures › Load cases per \
     group. An exclusion is shown here, in the groups window (the own list) and in the \
     Structures table. Press and drag across rows to give them all one state, shift-click for a \
     range; All, None and Invert act on the rows shown (the search filters them). Each change is \
     one step of Edit › Undo. Nothing is solved again: the case is solved once for the line.",
);

/// The structures selected that do (`true`) or do not take the case, of
/// those in the line.
fn selected_split(
    line: &ohl_line::Line,
    selected: &[String],
    takers: &[String],
) -> [Vec<String>; 2] {
    let there: Vec<String> = selected
        .iter()
        .filter(|s| line.structure(s).is_some())
        .cloned()
        .collect();
    let (held, new): (Vec<String>, Vec<String>) =
        there.into_iter().partition(|s| takers.contains(s));
    [new, held]
}

/// The structures *9 Applies to* lists for case `name`, those of the routes
/// `worked` on first: where each stands, its type, how it takes the case.
fn applies_rows(
    line: &ohl_line::Line,
    worked: Option<&std::collections::BTreeSet<String>>,
    sets: &ohl_line::CaseSets,
    facts: &std::collections::BTreeMap<String, ohl_line::Facts>,
    name: &str,
) -> crate::object_list::Rows {
    use crate::object_list::{Division, Entry, Rows};
    let alignment_name = |id: &str| {
        line.alignments.iter().find(|a| a.id == id).map_or_else(
            || id.to_owned(),
            |a| {
                if a.name.is_empty() {
                    a.id.clone()
                } else {
                    a.name.clone()
                }
            },
        )
    };
    let on = worked.map(|_| crate::model::RoutesOf::of(line));
    let entries = line
        .structures
        .iter()
        .map(|s| {
            let at = facts.get(&s.id).and_then(|f| f.stations.first()).map_or(
                "on no alignment".to_owned(),
                |(a, st)| {
                    // As shown along the alignment (its start station and
                    // station equations).
                    let shown = line.stationing_of(a).shown(*st);
                    format!("{} m on {}", format_station(shown), alignment_name(a))
                },
            );
            let ty = s
                .structure_type
                .as_deref()
                .map_or("no type".to_owned(), |t| format!("type {t}"));
            let how = crate::load_case_sets::why_words(line, &sets.why(&s.id, name));
            Entry::new(
                &s.id,
                format!("{} · {at} · {ty} — {how}", s.id),
                on.as_ref().and_then(|on| on.structures.get(&s.id)),
            )
        })
        .collect();
    let routes: Vec<String> = line.routes.iter().map(|r| r.id.clone()).collect();
    Rows::of(entries, worked, &routes, Division::Routes)
}

/// *9 Applies to* of case `name` (decided 2026-11-15: "manual should
/// always be available where load cases rules are defined and on which
/// pylon they apply with a list of them. Not per type but per
/// position"): the structures taking it and how, a tick per structure of
/// the line (a filter, press-and-drag, shift for a range, All / None /
/// Invert) and *Add / Remove the N selected*; a change asked of the
/// project as one command ([`Give`]).
fn applies_to_ui(
    ui: &mut egui::Ui,
    name: &str,
    cx: &FormContext<'_>,
    st: &mut AppliesTo,
) -> Option<Give> {
    heading(
        ui,
        9,
        "Applies to",
        "The structures of the line that take this case and how each gets it; tick or untick \
         them here — per structure, whatever its type.",
    );
    let Some(line) = cx.line else {
        ui.label(
            egui::RichText::new("No line open: no structures to give the case to.")
                .small()
                .weak(),
        );
        return None;
    };
    if !cx.in_use {
        ui.label(
            egui::RichText::new(
                "This file is not the load case library the line uses: which structures take a \
                 case is shown and changed for the library in use (Use for the model).",
            )
            .small()
            .weak(),
        );
        return None;
    }
    let fresh = st
        .cache
        .as_ref()
        .is_some_and(|(v, g, _, _)| *v == cx.line_version && *g == line.structure_groups);
    if !fresh {
        st.cache = Some((
            cx.line_version,
            line.structure_groups.clone(),
            line.case_sets(),
            line.structure_facts_with_stations(),
        ));
        st.listed = None;
    }
    let (_, _, sets, facts) = st.cache.as_ref().expect("set above");
    let same =
        |l: &Listed| l.case == name && l.worked.iter().eq(cx.work_routes.into_iter().flatten());
    if !st.listed.as_ref().is_some_and(same) {
        st.listed = Some(Listed {
            case: name.to_owned(),
            worked: cx.work_routes.cloned().unwrap_or_default(),
            takers: sets.takers(name),
            rows: applies_rows(line, cx.work_routes, sets, facts, name),
        });
    }
    let Listed { takers, rows, .. } = st.listed.as_ref().expect("set above");
    let n = line.structures.len();
    ui.horizontal_wrapped(|ui| {
        if takers.is_empty() {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "No structure takes this case: it gives no loads and no check anywhere.",
            );
        } else {
            ui.label(format!(
                "Taken by {} of {n} structure(s): {}",
                takers.len(),
                first_ids(takers)
            ));
        }
        crate::check_help::question_both(ui, APPLIES_HELP.0, APPLIES_HELP.1);
    });
    let saved = cx.known.is_none_or(|k| k.iter().any(|c| c == name));
    if let Some(why) = cx.read_only {
        crate::menu::error_label(ui, egui::RichText::new(format!("read-only: {why}")).small());
    }
    if !saved {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            egui::RichText::new(format!(
                "Save the file first: \"{name}\" is not in the line's library yet (structures \
                 take a case by its saved name)."
            ))
            .small(),
        );
    }
    let editable = cx.read_only.is_none() && saved;
    if st.pending.as_ref().is_some_and(|(c, _)| c != name) {
        st.pending = None;
    }
    let mut chosen = Some(
        st.pending
            .as_ref()
            .map_or_else(|| takers.clone(), |p| p.1.clone()),
    );
    let changed = ui
        .add_enabled_ui(editable, |ui| {
            let how = crate::tick_list::How::default();
            let id = ("load-case-applies", name);
            crate::tick_list::object_ticks(ui, id, rows, how, &mut chosen, 220.0)
        })
        .inner;
    // The list reads the pointer itself: greyed, a press changes nothing.
    if changed && editable {
        let ids = chosen.unwrap_or_else(|| line.structures.iter().map(|s| s.id.clone()).collect());
        st.pending = Some((name.to_owned(), ids));
    }
    let mut out = None;
    // Asked when the button is let go: a drag across rows is one change.
    if !ui.input(|i| i.pointer.primary_down())
        && let Some((case, ids)) = st.pending.take()
    {
        let missing = |of: &[String], from: &[String]| -> Vec<String> {
            let from: std::collections::HashSet<&String> = from.iter().collect();
            of.iter().filter(|s| !from.contains(s)).cloned().collect()
        };
        let take = missing(&ids, takers);
        let drop = missing(takers, &ids);
        if !take.is_empty() || !drop.is_empty() {
            out = Some(Give { case, take, drop });
        }
    }
    let [new, held] = selected_split(line, cx.selected, takers);
    ui.add_enabled_ui(editable, |ui| {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !new.is_empty(),
                    egui::Button::new(format!("Add the {} selected", new.len())),
                )
                .on_hover_text(format!(
                    "Give the case to {} (selected in the Structures table or a view)",
                    new.join(", ")
                ))
                .on_disabled_hover_text(
                    "Select structures that do not take it in the Structures table or in a view \
                     first (Shift or Cmd/Ctrl + click for several)",
                )
                .clicked()
            {
                out = Some(Give {
                    case: name.to_owned(),
                    take: new.clone(),
                    drop: Vec::new(),
                });
            }
            if !held.is_empty()
                && ui
                    .button(format!("Remove the {} selected", held.len()))
                    .on_hover_text(format!(
                        "{} not to take the case (taken out of its own list, or excluded here \
                         when a group gives it)",
                        held.join(", ")
                    ))
                    .clicked()
            {
                out = Some(Give {
                    case: name.to_owned(),
                    take: Vec::new(),
                    drop: held.clone(),
                });
            }
        });
    });
    // The case's own list in words: where else it is seen.
    if let Some(k) = sets.own_list(name) {
        let picked = sets.members(k);
        let excluded = sets.excluded(k);
        ui.label(
            egui::RichText::new(format!(
                "Its own list: {} picked here{}{} — also in Project › Structures › Load cases per \
                 group as \"{name} (own list)\".",
                picked.len(),
                if picked.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", first_ids(picked))
                },
                if excluded.is_empty() {
                    String::new()
                } else {
                    format!(", {} excluded ({})", excluded.len(), first_ids(excluded))
                }
            ))
            .small(),
        );
    }
    out
}

/// A station as the rows show it (metres, one decimal).
fn format_station(m: f64) -> String {
    format!("{m:.1}")
}

/// The first ids of `ids` (ten at most, then how many more).
pub(crate) fn first_ids(ids: &[String]) -> String {
    let mut s = ids
        .iter()
        .take(10)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if ids.len() > 10 {
        s.push_str(&format!(" and {} more", ids.len() - 10));
    }
    s
}

/// Section 3: the line's sections, a tick to remove each; per section its
/// spans to break (or every span one at a time) and the set checked.
/// *4 Ice and wind on single spans* (2026-11-29): the case's rules
/// ([`LoadCase::spans`]), one row each — which spans (back, ahead, both,
/// how many), which wires, the factors on the ice load and the wind, the
/// added weight — with Add and Delete, *both ways* (`mirror`), what it
/// does and its time on the line open.
fn spans_ui(
    ui: &mut egui::Ui,
    case: &mut LoadCase,
    item: usize,
    cx: &FormContext<'_>,
    buffers: &mut HashMap<String, String>,
) -> bool {
    let mut changed = false;
    let mut delete = None;
    let n = case.spans.len();
    for (k, rule) in case.spans.iter_mut().enumerate() {
        let key = |what: &str| format!("{item}:spans{k}:{what}");
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Rule {}", k + 1));
            egui::ComboBox::from_id_salt(("load-case-span-side", k))
                .selected_text(match rule.side {
                    SpanSide::Back => "spans behind",
                    SpanSide::Ahead => "spans ahead",
                    SpanSide::Both => "spans both sides",
                })
                .show_ui(ui, |ui| {
                    for (v, words) in [
                        (SpanSide::Back, "spans behind"),
                        (SpanSide::Ahead, "spans ahead"),
                        (SpanSide::Both, "spans both sides"),
                    ] {
                        if ui.selectable_label(rule.side == v, words).clicked() && rule.side != v {
                            rule.side = v;
                            changed = true;
                        }
                    }
                })
                .response
                .on_hover_text(
                    "Relative to the structure whose loads are computed: behind it (towards \
                     the line's start) or ahead",
                );
            let mut all = rule.spans.is_none();
            if ui
                .checkbox(&mut all, "all")
                .on_hover_text(
                    "Every span on that side: of the sections through the structure (level 2), \
                     on along the route through the strain structures (level 3 and 4); untick \
                     to give how many next to it",
                )
                .changed()
            {
                rule.spans = if all { None } else { Some(1) };
                changed = true;
            }
            if let Some(m) = rule.spans
                && let Some(v) =
                    number(ui, buffers, &key("spans"), "next to it", f64::from(m), 30.0)
                && v >= 1.0
                && v.fract() == 0.0
                && v as u32 != m
            {
                rule.spans = Some(v as u32);
                changed = true;
            }
            egui::ComboBox::from_id_salt(("load-case-span-wires", k))
                .selected_text(match rule.wires {
                    WireSelect::All => "every wire",
                    WireSelect::Phases => "phases",
                    WireSelect::Earth => "earth wires",
                })
                .show_ui(ui, |ui| {
                    for (v, words) in [
                        (WireSelect::All, "every wire"),
                        (WireSelect::Phases, "phases"),
                        (WireSelect::Earth, "earth wires"),
                    ] {
                        if ui.selectable_label(rule.wires == v, words).clicked() && rule.wires != v
                        {
                            rule.wires = v;
                            changed = true;
                        }
                    }
                })
                .response
                .on_hover_text(
                    "Phases: wires whose conductor path has an electrical system; earth wires: \
                     those whose path has none",
                );
            egui::ComboBox::from_id_salt(("load-case-span-wire-side", k))
                .selected_text(match rule.wire_side {
                    None => "either side",
                    Some(WireSide::Left) => "left of the centre",
                    Some(WireSide::Right) => "right of the centre",
                })
                .show_ui(ui, |ui| {
                    for (v, words) in [
                        (None, "either side"),
                        (Some(WireSide::Left), "left of the centre"),
                        (Some(WireSide::Right), "right of the centre"),
                    ] {
                        if ui.selectable_label(rule.wire_side == v, words).clicked()
                            && rule.wire_side != v
                        {
                            rule.wire_side = v;
                            changed = true;
                        }
                    }
                })
                .response
                .on_hover_text(
                    "Only the wires attached on that side of the structure's centre line \
                     (looking ahead; a wire within 1 cm of it is on neither): a code's \
                     \"cross-arms on one side\" — torsion",
                );
            for (what, label, value, default) in [
                ("ice", "ice ×", &mut rule.ice, 1.0),
                ("wind", "wind ×", &mut rule.wind, 1.0),
                ("weight", "+ own weight ×", &mut rule.weight, 0.0),
            ] {
                if let Some(v) = number_or_default(
                    ui,
                    buffers,
                    &key(what),
                    label,
                    *value,
                    Some((default, "the default: the weather case as it is")),
                    40.0,
                ) && v != *value
                {
                    *value = v;
                    changed = true;
                }
            }
            if ui
                .small_button("Delete rule")
                .on_hover_text("Deletes this rule")
                .clicked()
            {
                delete = Some(k);
            }
        });
        let mut sets = buffers.get(&key("sets")).cloned().unwrap_or_else(|| {
            rule.sets
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        });
        ui.horizontal(|ui| {
            ui.add_space(40.0);
            let l = ui.label("only sets");
            let r = ui
                .add(egui::TextEdit::singleline(&mut sets).desired_width(80.0))
                .labelled_by(l.id)
                .on_hover_text("The structure's wire points of these sets, separated by commas (empty: every set)");
            if r.changed() {
                let parsed: Result<Vec<u32>, _> = sets
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::parse::<u32>)
                    .collect();
                buffers.insert(key("sets"), sets.clone());
                if let Ok(v) = parsed
                    && v != rule.sets
                {
                    rule.sets = v;
                    changed = true;
                }
            } else if !r.has_focus() {
                buffers.remove(&key("sets"));
            }
            let l = ui.label("only circuit");
            let mut circuit = rule.circuit.clone().unwrap_or_default();
            if ui
                .add(egui::TextEdit::singleline(&mut circuit).desired_width(80.0))
                .labelled_by(l.id)
                .on_hover_text("The wires of this circuit (empty: every circuit)")
                .changed()
            {
                let c = circuit.trim();
                rule.circuit = (!c.is_empty()).then(|| c.to_owned());
                changed = true;
            }
        });
        inherited(ui, rule.describe());
    }
    if let Some(k) = delete {
        case.spans.remove(k);
        buffers.retain(|key, _| !key.starts_with(&format!("{item}:spans")));
        changed = true;
    }
    ui.horizontal(|ui| {
        if ui
            .button("Add a rule")
            .on_hover_text(
                "A rule: which spans and wires, and their share of the ice and wind (the first \
                 rule taking a span of a wire gives it; the others keep the weather case)",
            )
            .clicked()
        {
            case.spans.push(ohl_loads::SpanRule {
                side: if n == 0 {
                    SpanSide::Back
                } else {
                    SpanSide::Ahead
                },
                ..Default::default()
            });
            changed = true;
        }
        if !case.spans.is_empty()
            && ui
                .checkbox(&mut case.mirror, "both ways")
                .on_hover_text(
                    "Also solve the rules with behind and ahead (and left and right) swapped, \
                     each its own case: \"one side\" of a code may be either (the safe side, \
                     the default)",
                )
                .changed()
        {
            changed = true;
        }
    });
    if !case.spans.is_empty() {
        let ways = ohl_loads::spans::expand_mirrors(vec![case.clone()]).len();
        let solves = cx.line.map(ohl_loads::spans::line_solves);
        inherited(
            ui,
            match solves {
                Some((rigid, each)) => format!(
                    "Solved as {ways} case(s); each takes {rigid} line solves at calculation \
                     level 2 ({each} at level 3 and 4: one per structure) instead of one. \
                     Time: about {} times a uniform case's (measured: a line solve with these \
                     rules costs about as much as one without).",
                    ways * rigid
                ),
                None => format!(
                    "Solved as {ways} case(s); each takes about as many line solves as the \
                     longest section has structures (level 3 and 4: one per structure)."
                ),
            },
        );
    }
    changed
}

/// A line of so many sections lists each in *3*; one of more those the case
/// names and those picked.
const FEW_SECTIONS: usize = 40;

/// The line's sections to pick, those of the routes worked on first: made
/// once per version of the line and of the routes.
fn section_rows(
    ctx: &egui::Context,
    line: &ohl_line::Line,
    cx: &FormContext<'_>,
) -> std::sync::Arc<crate::object_list::Rows> {
    type Kept = std::sync::Arc<(
        u64,
        usize,
        std::collections::BTreeSet<String>,
        std::sync::Arc<crate::object_list::Rows>,
    )>;
    let id = egui::Id::new("load-case-section-rows");
    let worked = cx.work_routes.cloned().unwrap_or_default();
    if let Some(k) = ctx.data(|d| d.get_temp::<Kept>(id))
        && k.0 == cx.line_version
        && k.1 == line.sections.len()
        && k.2 == worked
    {
        return k.3.clone();
    }
    let on = crate::model::RoutesOf::of(line);
    let kind = crate::object_list::Kind::SectionEnds;
    let rows = crate::object_list::line_rows(line, &on, &[], cx.work_routes, kind);
    let rows = std::sync::Arc::new(rows);
    let kept: Kept =
        std::sync::Arc::new((cx.line_version, line.sections.len(), worked, rows.clone()));
    ctx.data_mut(|d| d.insert_temp(id, kept));
    rows
}

fn wires_ui(ui: &mut egui::Ui, case: &mut LoadCase, cx: &FormContext<'_>) -> bool {
    let mut changed = false;
    // The sections: the line's — of a line of many, or with routes not
    // worked on, those the case names and those picked in the list —, then
    // those the case names that are not in it.
    let named: std::collections::HashSet<&str> = case
        .removed
        .iter()
        .map(|r| r.section.as_str())
        .chain(case.broken_wires().map(|b| b.section.as_str()))
        .collect();
    let rows = cx.line.map(|l| section_rows(ui.ctx(), l, cx));
    let many = rows
        .as_ref()
        .filter(|r| r.len() > FEW_SECTIONS || r.has_others());
    let picked_id = egui::Id::new("load-case-sections-picked");
    let mut picked: std::collections::BTreeSet<String> = if many.is_some() {
        ui.data(|d| d.get_temp(picked_id)).unwrap_or_default()
    } else {
        Default::default()
    };
    if let Some(rows) = many {
        let how = crate::object_list::Choose::default();
        let text = "+ section…";
        let (add, r) =
            crate::object_list::combo(ui, "load-case-section-add", rows, text, None, how);
        r.on_hover_text(
            "Lists a section of the line below, to remove it or break its wires; those the case \
             removes or breaks are listed already",
        );
        if let Some(s) = add {
            picked.insert(s);
            ui.data_mut(|d| d.insert_temp(picked_id, picked.clone()));
        }
    }
    let mut ids: Vec<String> = cx
        .line
        .map(|l| {
            l.sections
                .iter()
                .map(|s| &s.id)
                .filter(|s| many.is_none() || named.contains(s.as_str()) || picked.contains(*s))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for id in case
        .removed
        .iter()
        .map(|r| r.section.clone())
        .chain(case.broken_wires().map(|b| b.section.clone()))
    {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() && many.is_some() {
        ui.label(
            egui::RichText::new("No section removed or broken: + section… lists one.")
                .small()
                .weak(),
        );
        return false;
    }
    if ids.is_empty() {
        ui.label(
            egui::RichText::new("No line open: no sections to pick (Fields (expert) names them).")
                .small()
                .weak(),
        );
        return false;
    }
    let mut broken: Vec<BrokenWire> = case.broken_wires().cloned().collect();
    egui::ScrollArea::vertical()
        .id_salt("load-case-form-wires")
        .max_height(260.0)
        .show(ui, |ui| {
            for id in &ids {
                let section = cx
                    .line
                    .and_then(|l| l.sections.iter().find(|s| &s.id == id));
                let (n, sets) = section.map_or((0, Vec::new()), spans_of);
                let what = match section {
                    Some(s) if !s.phase_label.is_empty() => {
                        format!("{id} (phase {}, {n} span(s))", s.phase_label)
                    }
                    Some(_) => format!("{id} ({n} span(s))"),
                    None => format!("{id} (not in the line)"),
                };
                let removed = case.removed.iter().any(|r| &r.section == id);
                let breaks: Vec<BrokenSpan> = broken
                    .iter()
                    .filter(|b| &b.section == id)
                    .map(|b| b.span)
                    .collect();
                let header = egui::CollapsingHeader::new(what)
                    .id_salt(("load-case-section", id))
                    .default_open(removed || !breaks.is_empty() || ids.len() <= 4);
                header.show(ui, |ui| {
                    let mut on = removed;
                    if ui
                        .add_enabled(
                            breaks.is_empty(),
                            egui::Checkbox::new(&mut on, format!("{id} removed (not strung)")),
                        )
                        .on_hover_text(
                            "Every span of this section left out of the solve: no loads from \
                             it on any structure (the jumpers and spacers on it too). No extra \
                             time.",
                        )
                        .on_disabled_hover_text("A broken wire of it is ticked below")
                        .changed()
                    {
                        if on {
                            case.removed.push(RemovedWire {
                                section: id.clone(),
                                set: None,
                            });
                        } else {
                            case.removed.retain(|r| &r.section != id);
                        }
                        changed = true;
                    }
                    ui.add_enabled_ui(!removed, |ui| {
                        let mut every = breaks.contains(&BrokenSpan::Every);
                        if ui
                            .checkbox(&mut every, format!("{id} every span broken, one at a time"))
                            .on_hover_text(format!(
                                "Each span of {id} broken on its own, the worst of each force \
                                 kept (the structures' finite-element checks take each break \
                                 on its own). Cost: one solve of the section per span ({n})."
                            ))
                            .changed()
                        {
                            // Its subconductors broken, as before.
                            let subconductors = broken
                                .iter()
                                .find(|b| &b.section == id)
                                .and_then(|b| b.subconductors);
                            broken.retain(|b| &b.section != id);
                            if every {
                                let set = None;
                                broken.push(BrokenWire {
                                    section: id.clone(),
                                    span: BrokenSpan::Every,
                                    set,
                                    subconductors,
                                });
                            }
                            changed = true;
                        }
                        for k in 1..=n {
                            let ends = section.map_or(String::new(), |s| {
                                format!(
                                    " ({}–{})",
                                    s.points[k - 1].structure,
                                    s.points[k].structure
                                )
                            });
                            let mut on = breaks.contains(&BrokenSpan::One(k));
                            if ui
                                .add_enabled(
                                    !every,
                                    egui::Checkbox::new(
                                        &mut on,
                                        format!("{id} span {k}{ends} broken"),
                                    ),
                                )
                                .on_hover_text(
                                    "The wire of this span broken; several ticked break \
                                     together (one solve of the section, the static state after \
                                     the breaks). Cost: one more solve of the section.",
                                )
                                .changed()
                            {
                                if on {
                                    // A span ticked takes what the
                                    // section's other breaks say (their
                                    // set, their subconductors).
                                    let like = broken.iter().find(|b| &b.section == id);
                                    let set = like.and_then(|b| b.set);
                                    let subconductors = like.and_then(|b| b.subconductors);
                                    broken.push(BrokenWire {
                                        section: id.clone(),
                                        span: BrokenSpan::One(k),
                                        set,
                                        subconductors,
                                    });
                                    broken.sort_by_key(|b| {
                                        (
                                            ids.iter().position(|x| *x == b.section),
                                            match b.span {
                                                BrokenSpan::One(k) => k,
                                                BrokenSpan::Every => 0,
                                            },
                                        )
                                    });
                                } else {
                                    broken.retain(|b| {
                                        !(&b.section == id && b.span == BrokenSpan::One(k))
                                    });
                                }
                                changed = true;
                            }
                        }
                        // The set checked (optional): the wire meant.
                        if !breaks.is_empty() && sets.len() > 1 {
                            let now = broken.iter().find(|b| &b.section == id).and_then(|b| b.set);
                            ui.horizontal(|ui| {
                                ui.label("set checked");
                                egui::ComboBox::from_id_salt(("load-case-set", id))
                                    .selected_text(now.map_or("—".into(), |s| s.to_string()))
                                    .show_ui(ui, |ui| {
                                        for s in std::iter::once(None)
                                            .chain(sets.iter().copied().map(Some))
                                        {
                                            if ui
                                                .selectable_label(
                                                    s == now,
                                                    s.map_or("—".into(), |s| s.to_string()),
                                                )
                                                .clicked()
                                                && s != now
                                            {
                                                for b in
                                                    broken.iter_mut().filter(|b| &b.section == id)
                                                {
                                                    b.set = s;
                                                }
                                                changed = true;
                                            }
                                        }
                                    })
                                    .response
                                    .on_hover_text(
                                        "A check that the broken wire is the one meant: a span's \
                                         ends must be of this set (—: not checked)",
                                    );
                            });
                        }
                        // Some subconductors of a bundle (roadmap O22
                        // item 7): how many break.
                        if !breaks.is_empty() {
                            let now = broken
                                .iter()
                                .find(|b| &b.section == id)
                                .and_then(|b| b.subconductors);
                            if let Some(k) =
                                subconductors_ui(ui, id, section.map(|s| s.bundle), now)
                            {
                                for b in broken.iter_mut().filter(|b| &b.section == id) {
                                    b.subconductors = k;
                                }
                                changed = true;
                            }
                        }
                    });
                });
            }
        });
    if changed {
        case.set_broken(broken);
    }
    changed
}

/// The (?) of **subconductors broken** (roadmap O22 item 7, load case
/// file version 5: `subconductors = k` of a broken wire).
pub(crate) const SUBCONDUCTORS_HELP: &str = "How many subconductors of the bundle break in the \
     spans ticked (subconductors = k in the file). All: the whole phase — the default, and the \
     larger unbalance on the structures. Fewer: the wires left keep pulling; the case is solved \
     in both readings, each its own case — the broken ones gone from the span (the larger \
     unbalance along the line) and hanging in the spacers of the wires left (the larger tension \
     of the wires left and the larger vertical loads) — and every check takes both. Which \
     subconductor breaks does not change the loads, so only how many is asked. NOT ON THE SAFE \
     SIDE, said in the case's notes: a set hung from two strings or more at separate points but \
     modelled as one attachment point does not get the couple of the bundle's one-sided pull — \
     add it by hand there. Allowed: 1 to the bundle's subconductors. Cost: one more solve of \
     the section per such case (the second reading).";

/// **subconductors broken** of section `id` (a bundle of `bundle`; none:
/// not in the line), `now` the case's: a choice from 1 to the bundle's
/// number less one, or all (none: the whole phase). A value the bundle
/// cannot have (from the file, or the bundle made smaller) is said in
/// red: the case fails. The value chosen, when changed.
fn subconductors_ui(
    ui: &mut egui::Ui,
    id: &str,
    bundle: Option<u32>,
    now: Option<u32>,
) -> Option<Option<u32>> {
    // A single wire takes no field (unless the file gives one).
    if bundle.is_none_or(|n| n < 2) && now.is_none() {
        return None;
    }
    let mut out = None;
    let all = |n: Option<u32>| match n {
        Some(n) => format!("all {n} (the whole phase)"),
        None => "all (the whole phase)".to_owned(),
    };
    ui.horizontal(|ui| {
        ohl_ui::tool_window::label(ui, "subconductors broken", SUBCONDUCTORS_HELP);
        let shown = now.map_or_else(|| all(bundle), |k| k.to_string());
        egui::ComboBox::from_id_salt(("load-case-subconductors", id))
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui.selectable_label(now.is_none(), all(bundle)).clicked() && now.is_some() {
                    out = Some(None);
                }
                for k in 1..bundle.unwrap_or(1) {
                    if ui.selectable_label(now == Some(k), k.to_string()).clicked()
                        && now != Some(k)
                    {
                        out = Some(Some(k));
                    }
                }
            });
    });
    if let Some(e) = subconductors_problem(bundle, now) {
        crate::menu::error_label(ui, egui::RichText::new(e).small());
    }
    out
}

/// Why `subconductors` broken of a bundle of `bundle` cannot be solved
/// (none: it can; the line not open: not checked).
pub(crate) fn subconductors_problem(
    bundle: Option<u32>,
    subconductors: Option<u32>,
) -> Option<String> {
    match (bundle, subconductors) {
        (_, Some(0)) => {
            Some("0 subconductors broken: give 1 or more (all: the whole phase)".into())
        }
        (Some(n), Some(k)) if k > n => Some(format!(
            "{k} subconductors broken of a bundle of {n}: the case fails — choose 1 to {n}"
        )),
        _ => None,
    }
}

/// How the structures' wind pressure is given.
#[derive(Clone, Copy, PartialEq)]
enum Pressure {
    Off,
    Weather,
    Own,
}

/// Section 4.
fn structure_wind_ui(
    ui: &mut egui::Ui,
    case: &mut LoadCase,
    item: usize,
    weather: Option<&WeatherCase>,
    buffers: &mut HashMap<String, String>,
) -> bool {
    let mut changed = false;
    let key = |what: &str| format!("{item}:{what}");
    let mut own = case.structure.unwrap_or_default();
    let mode = match own.wind_pressure {
        Some(0.0) => Pressure::Off,
        Some(_) => Pressure::Own,
        None => Pressure::Weather,
    };
    let theirs = weather.map_or(0.0, |w| w.wind_pressure.si());
    // What the computation takes (decided 2026-11-15: the defaults shown
    // with their values): the bodies' wind of the case as it is, and the
    // wires' direction ("as the wires").
    let body = weather.map(|w| case.structure_wind(w));
    let wires = weather.map(|w| wires_direction(case, w));
    ui.horizontal_wrapped(|ui| {
        for (label, m, hover) in [
            ("off", Pressure::Off, "No wind on the structures' bodies"),
            (
                "the weather case's",
                Pressure::Weather,
                "The weather case's pressure on the bodies too",
            ),
            (
                "own pressure",
                Pressure::Own,
                "A pressure of this case for the bodies only (a code treating the wind on \
                 towers apart)",
            ),
        ] {
            if ui.radio(mode == m, label).on_hover_text(hover).clicked() && mode != m {
                own.wind_pressure = match m {
                    Pressure::Off => Some(0.0),
                    Pressure::Weather => None,
                    // Starts from the value shown.
                    Pressure::Own => Some(if theirs > 0.0 { theirs } else { 500.0 }),
                };
                changed = true;
            }
        }
        match mode {
            Pressure::Own => {
                if let Some(v) = number(
                    ui,
                    buffers,
                    &key("pressure"),
                    "Pa",
                    own.wind_pressure.unwrap_or(0.0),
                    60.0,
                ) && v >= 0.0
                {
                    own.wind_pressure = Some(v);
                    changed = true;
                }
                if weather.is_some() {
                    inherited(ui, format!("(the weather case's: {theirs:.0} Pa)"));
                }
            }
            Pressure::Weather => match &body {
                Some(b) => shown(
                    ui,
                    &key("pressure"),
                    "Pa",
                    b.pressure,
                    60.0,
                    if b.pressure > 0.0 {
                        "the weather case's"
                    } else {
                        "the weather case's: no wind"
                    },
                ),
                None => {
                    inherited(ui, "(the weather case is not in the project: no value)");
                }
            },
            Pressure::Off => {
                inherited(ui, "no wind on the structures' bodies");
            }
        }
    });
    if mode != Pressure::Off {
        ui.horizontal_wrapped(|ui| {
            ui.label("Direction");
            let d = case.on_structure.direction;
            // Shown and typed in the program's convention (an angle read
            // from an older file shown converted, kept as read until
            // changed).
            let angle = match d {
                Some(a @ (WindDirection::Angle(_) | WindDirection::OldAngle(_))) => {
                    Some(a.degrees())
                }
                _ => None,
            };
            // "as the wires": the direction the wires take in this case
            // (decided 2026-11-15: never a fixed side when the wind is at
            // an angle).
            let as_wires = match wires {
                Some(w) => format!("as the wires: {}", direction_words(w)),
                None => "as the wires".to_owned(),
            };
            for (label, value) in [
                (as_wires, None),
                ("from the left".to_owned(), Some(WindDirection::Left)),
                ("from the right".to_owned(), Some(WindDirection::Right)),
                ("from ahead".to_owned(), Some(WindDirection::Ahead)),
                ("from behind".to_owned(), Some(WindDirection::Back)),
            ] {
                if ui.selectable_label(d == value, label).clicked() && d != value {
                    case.on_structure.direction = value;
                    changed = true;
                }
            }
            if ui
                .selectable_label(angle.is_some(), "at an angle")
                .on_hover_text(
                    "The angle the wind comes from, in the structure's axes: 0° from ahead, \
                     90° from the right, 180° from behind, 270° from the left (clockwise). A \
                     wind band's area is taken all along the direction (an approximation, see \
                     the theory: Structure wind)",
                )
                .clicked()
                && angle.is_none()
            {
                case.on_structure.direction =
                    Some(WindDirection::Angle(d.map_or(0.0, WindDirection::degrees)));
                changed = true;
            }
            if let Some(a) = angle
                && let Some(v) = number(ui, buffers, &key("angle"), "angle °", a, 50.0)
                && v != a
            {
                case.on_structure.direction = Some(WindDirection::Angle(v));
                changed = true;
            }
            if d.is_none() && body.is_some_and(|b| b.relative_to_line) {
                inherited(
                    ui,
                    "(relative to the line at each structure: turned into the axes of a \
                     structure turned off the line's direction)",
                );
            }
        });
        // The factor the computation takes: the case's own, else its
        // transverse factor (`BodyWind::factor`).
        let factor = body.map_or(case.transverse, |b| b.factor);
        ui.horizontal_wrapped(|ui| {
            let mut has = own.wind_factor.is_some();
            if ui
                .checkbox(&mut has, "own factor")
                .on_hover_text(format!(
                    "A factor on the bodies' pressure of this case (unticked: the transverse \
                     factor, {})",
                    case.transverse
                ))
                .changed()
            {
                // Starts from the value shown.
                own.wind_factor = has.then_some(factor);
                changed = true;
            }
            match own.wind_factor {
                Some(f) => {
                    if let Some(v) = number(ui, buffers, &key("wind factor"), "×", f, 50.0)
                        && v != f
                    {
                        own.wind_factor = Some(v);
                        changed = true;
                    }
                }
                None => shown(
                    ui,
                    &key("wind factor"),
                    "×",
                    factor,
                    50.0,
                    "the transverse factor",
                ),
            }
            if let Some(b) = body {
                inherited(
                    ui,
                    format!(
                        "= {} Pa on the bodies{}",
                        format_number(b.factored()),
                        if case.use_local {
                            ", × each structure's wind_static where it gives one"
                        } else {
                            ""
                        }
                    ),
                );
            }
        });
    }
    if changed {
        case.structure = (!own.is_empty()).then_some(own);
    }
    changed
}

/// How the structures' ice is given.
#[derive(Clone, Copy, PartialEq)]
enum Ice {
    /// Not given: the local ice where the case takes the local conditions
    /// and its weather case has ice, else none.
    ByWeather,
    None,
    Local,
    Thickness,
    /// The weather case's ice on the wires (version 6).
    Weather,
}

/// Section 5.
fn ice_snow_ui(
    ui: &mut egui::Ui,
    case: &mut LoadCase,
    item: usize,
    weather: Option<&WeatherCase>,
    line: Option<&ohl_line::Line>,
    buffers: &mut HashMap<String, String>,
) -> bool {
    let mut changed = false;
    let key = |what: &str| format!("{item}:{what}");
    // The local ice a case taking the local conditions puts on the
    // structures when its weather case has ice (decided 2026-11-04).
    let local_ice = case.use_local && weather.is_some_and(WeatherCase::has_ice);
    // What applies where the case gives nothing (decided 2026-11-15: the
    // defaults shown with their values), from the computation's own
    // functions: the ice on the structures, its density, the snow.
    let ice_effect = weather.map(|w| ice_effect(case, w, line));
    let density = weather.map(|w| inherited_density(case, w));
    let snow_text = snow_by_structure(case, line);
    // The standard's values, SIA 261's of the bundled plugin.
    let snow_values = ohl_loads::snow_values();
    let snow_factor = case.on_structure.snow_factor(snow_values.ok());
    let o = &mut case.on_structure;
    let mode = match o.ice {
        None => Ice::ByWeather,
        Some(StructureIce::NoIce) => Ice::None,
        Some(StructureIce::Local) => Ice::Local,
        Some(StructureIce::Thickness(_)) => Ice::Thickness,
        Some(StructureIce::Weather) => Ice::Weather,
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Ice");
        for (label, m, hover) in [
            (
                "default",
                Ice::ByWeather,
                "Each structure's local ice when the case takes the local conditions (its Use \
                 local conditions, or a check's switch) and its weather case has ice; else no \
                 ice on the structures",
            ),
            (
                "none",
                Ice::None,
                "No ice on the structures, not even their local ice when the case takes the \
                 local conditions",
            ),
            (
                "the structures' local ice",
                Ice::Local,
                "Each structure's own ice thickness (Structures table › local conditions: \
                 ice on the structure); none where it gives none",
            ),
            (
                "the wires' ice",
                Ice::Weather,
                "The weather case's ice thickness on the wires, on every structure taking this \
                 case (with a factor below to make it more or less); refused when the weather \
                 case gives its ice as a load per metre of wire",
            ),
            (
                "a thickness",
                Ice::Thickness,
                "The same radial thickness on every structure taking this case",
            ),
        ] {
            if ui.radio(mode == m, label).on_hover_text(hover).clicked() && mode != m {
                o.ice = match m {
                    Ice::ByWeather => None,
                    Ice::None => Some(StructureIce::NoIce),
                    Ice::Local => Some(StructureIce::Local),
                    Ice::Thickness => Some(StructureIce::Thickness(0.01)),
                    Ice::Weather => Some(StructureIce::Weather),
                };
                if m == Ice::None || (m == Ice::ByWeather && !local_ice) {
                    o.ice_density = None;
                    o.ice_factor = None;
                }
                changed = true;
            }
        }
        if let Some(StructureIce::Thickness(t)) = o.ice
            && let Some(v) = number(ui, buffers, &key("ice"), "mm", t * 1000.0, 50.0)
            && v >= 0.0
        {
            o.ice = Some(StructureIce::Thickness(v / 1000.0));
            changed = true;
        }
    });
    match ice_effect {
        Some(Ok(text)) => {
            inherited(ui, text);
        }
        Some(Err(e)) => {
            crate::menu::error_label(ui, egui::RichText::new(e).small());
        }
        None => {}
    }
    let iced = matches!(
        o.ice,
        Some(StructureIce::Local | StructureIce::Thickness(_) | StructureIce::Weather)
    ) || (o.ice.is_none()
        && (local_ice || o.ice_density.is_some() || o.ice_factor.is_some()));
    if iced {
        let wires = weather.map_or(String::new(), |w| {
            format!(" (the wires': {:.0} mm)", w.ice_thickness.si() * 1000.0)
        });
        ui.horizontal_wrapped(|ui| {
            let mut has = o.ice_factor.is_some();
            if ui
                .checkbox(&mut has, "factor on the thickness")
                .on_hover_text(format!(
                    "The structures' ice thickness, whichever it is above, times this factor \
                     (unticked: 1) — e.g. 0.5 with the wires' ice: half the wires' thickness on \
                     the bodies{wires}. Its weight is then times the vertical factor as before."
                ))
                .changed()
            {
                // Starts from the value shown (none given: 1).
                o.ice_factor = has.then_some(1.0);
                changed = true;
            }
            match o.ice_factor {
                Some(f) => {
                    if let Some(v) = number(ui, buffers, &key("ice factor"), "×", f, 50.0)
                        && v != f
                        && v >= 0.0
                    {
                        o.ice_factor = Some(v);
                        changed = true;
                    }
                }
                None => shown(ui, &key("ice factor"), "×", 1.0, 50.0, "none given: 1"),
            }
        });
    }
    if iced && !(o.ice.is_none() && !local_ice && o.ice_density.is_none()) {
        let by_weather = o.ice == Some(StructureIce::Weather);
        ui.horizontal_wrapped(|ui| {
            let mut has = o.ice_density.is_some();
            let hover = match &density {
                Some(Ok((d, source))) => format!("Unticked: {source}, {d:.0} kg/m³"),
                _ if by_weather => {
                    "Unticked: the wires' — glaze ice, the weather case giving no density"
                        .to_owned()
                }
                _ => "Unticked: the weather case's — it gives none, so a density is needed \
                      here (none is made up)"
                    .to_owned(),
            };
            if ui
                .checkbox(&mut has, "own density")
                .on_hover_text(hover)
                .changed()
            {
                // Starts from the value shown; none shown, glaze ice, the
                // weather cases' density when none is given (help review
                // question 36; before 2026-12-08, 900).
                let start = match &density {
                    Some(Ok((d, _))) => *d,
                    _ => ohl_weather::GLAZE_ICE_DENSITY,
                };
                o.ice_density = has.then_some(start);
                changed = true;
            }
            match (o.ice_density, &density) {
                (Some(d), _) => {
                    if let Some(v) = number(ui, buffers, &key("density"), "kg/m³", d, 60.0)
                        && v != d
                    {
                        o.ice_density = Some(v);
                        changed = true;
                    }
                }
                (None, Some(Ok((d, source)))) => {
                    shown(ui, &key("density"), "kg/m³", *d, 60.0, source);
                }
                (None, Some(Err(_))) => {
                    crate::menu::error_label(
                        ui,
                        egui::RichText::new("the weather case gives no density: tick own density")
                            .small(),
                    );
                }
                (None, None) => {}
            }
        });
    }
    let about = snow_about(snow_values);
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut o.snow, "Snow on the structures")
            .on_hover_text(&about)
            .changed()
        {
            if !o.snow {
                o.snow_shape = None;
                o.snow_exposure = None;
                o.snow_thermal = None;
            }
            changed = true;
        }
        if o.snow {
            for (what, label, standard, value) in [
                ("mu", "μ", snow_values.map(|v| &v.shape), &mut o.snow_shape),
                (
                    "ce",
                    "C_e",
                    snow_values.map(|v| &v.exposure),
                    &mut o.snow_exposure,
                ),
                (
                    "ct",
                    "C_T",
                    snow_values.map(|v| &v.thermal),
                    &mut o.snow_thermal,
                ),
            ] {
                // Not given: the default, greyed (typing another value
                // gives it; typing the default back clears it). No
                // standard's value: 0, said, until one is given.
                let (default, source) = match (standard, snow_values) {
                    (Ok(c), Ok(v)) => {
                        (c.value, format!("the default, {} {}", v.standard, c.clause))
                    }
                    _ => (0.0, "none: the standard's value is missing".to_owned()),
                };
                let now = value.unwrap_or(default);
                let at = value.is_none().then_some((default, source.as_str()));
                if let Some(v) = number_or_default(ui, buffers, &key(what), label, now, at, 40.0)
                    && v != now
                    && v >= 0.0
                {
                    *value = (v != default).then_some(v);
                    changed = true;
                }
            }
            ui.label("(about)").on_hover_text(&about);
        }
    });
    if o.snow {
        let given = o.snow_shape.is_some() || o.snow_exposure.is_some() || o.snow_thermal.is_some();
        let text = format!(
            "μ·C_e·C_T = {}{}; {snow_text}",
            snow_factor.map_or("not known".to_owned(), format_number),
            if given { "" } else { " (the defaults)" }
        );
        if ohl_document::is_warning(&text) {
            ui.colored_label(ui.visuals().error_fg_color, text);
        } else {
            inherited(ui, text);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The help of the snow coefficients: the standard's values with their
    /// clauses; without them, why, and no value.
    #[test]
    fn the_snow_coefficients_say_their_source() {
        let c = |value, clause: &str, condition: &str| ohl_line::local::SnowCoefficient {
            value,
            clause: clause.into(),
            condition: condition.into(),
        };
        let values = ohl_line::local::SnowValues {
            standard: "Code 1".into(),
            ground: ohl_line::local::GroundSnow {
                base: 1.0,
                altitude: 1.0,
                least: 0.0,
                source: "(1)".into(),
                up_to: None,
            },
            shape: c(0.7, "1.1", "on a flat surface"),
            exposure: c(1.0, "1.2", ""),
            thermal: c(1.0, "1.3", ""),
        };
        let s = snow_about(Ok(&values));
        assert!(
            s.starts_with(
                "Code 1: μ the shape coefficient, 0.7 on a flat surface (1.1) — taken for"
            ) && s.contains("C_e the exposure coefficient, 1.0 (1.2); C_T"),
            "{s}"
        );
        assert!(snow_about(Err("the plugin is gone")).contains("missing: the plugin is gone"));
    }

    #[test]
    fn numbers_are_written_back_plainly() {
        assert_eq!(format_number(1.0), "1");
        assert_eq!(format_number(1.35), "1.35");
        assert_eq!(format_number(-0.0), "0");
    }
}
