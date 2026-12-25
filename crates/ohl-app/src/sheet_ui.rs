// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The sheet template part of Plans & sheets › Profile sheets…: the template
//! chosen (built in, the project's, the library folder's, a plugin's), the
//! values of its fields and the revisions, the other versions of the line
//! drawn with it in their roles, and the template's other options
//! (corridor, lines below the lowest conductor, band rows, elevation
//! labels). Kept with the drawing settings of the project line.
//!
//! The project's templates are library files of the project line (kind
//! [`KIND`], each with its images embedded): a template loaded from a
//! file is kept there, so the project travels whole.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use ohl_drawing::template::{EXTENSION, TemplateImage};
use ohl_drawing::{Revision, SheetFields, SheetTemplate};
use ohl_ui::name_taken::{Answer, Question, WhenTaken};
use serde::{Deserialize, Serialize};

use crate::model::Model;

/// The project library kind of sheet templates.
pub const KIND: &str = "sheet-templates";

/// The roles offered for a version of the line (the template's own too).
pub const ROLES: [&str; 5] = ["existing", "project", "removal", "decommissioned", "other"];

/// A version of the line drawn with it: a project line, its role, its
/// label (`{name}`, `{voltage}`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionChoice {
    /// The project line.
    pub line: String,
    /// Its role (a key of the template's `[roles]`).
    pub role: String,
    /// Its label.
    pub label: String,
}

/// The weather cases of one circuit on the sheets (none: the
/// template's, else the case shown).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CircuitCases {
    /// The case its wires are drawn in (a name or a temperature, as the
    /// template's `[cases]`).
    pub drawn: Option<String>,
    /// The case of its stringing tension (the `stringing` band).
    pub stringing: Option<String>,
}

/// The sheet template and what goes with it, as the export window and the
/// drawing settings keep them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetChoice {
    /// The template: `default`, `project:NAME`, `library:NAME`,
    /// `plugin:PLUGIN/NAME` or `file:PATH`.
    pub template: String,
    /// The sheets turned to portrait.
    pub portrait: bool,
    /// The values of the template's fields and the revisions.
    pub fields: SheetFields,
    /// Other versions of the line drawn with it.
    pub versions: Vec<VersionChoice>,
    /// The role of the line itself ("": none).
    pub role: String,
    /// The corridor's half width, m (none: the template's).
    pub corridor: Option<f64>,
    /// Lines below the lowest conductor (the project's ground rules).
    pub conductor_clearance: bool,
    /// The template's band rows.
    pub bands: bool,
    /// The elevations' own scale (none: the horizontal one).
    pub elevation_scale: Option<f64>,
    /// What is written at each elevation.
    pub elevation_labels: Vec<String>,
    /// The elevations as stick figures (none: as the template says).
    #[serde(default)]
    pub elevation_stick: Option<bool>,
    /// The LiDAR classes drawn, codes comma separated (none: the
    /// template's `[lidar] classes`).
    pub lidar_classes: Option<String>,
    /// The weather cases per circuit (its system's name; "": the earth
    /// wires): drawn and of the stringing band, over the template's
    /// `[cases]` (2026-10-23).
    #[serde(default)]
    pub circuit_cases: std::collections::BTreeMap<String, CircuitCases>,
    /// The preset *Plan submission* of the weather cases drawn: the top
    /// wires at their least sag, the others at their largest, over
    /// `circuit_cases`' drawn cases (the profile sheets only;
    /// [`crate::drawings::plan_submission`]; 2026-12-07).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plan_submission: bool,
    /// The project's drawings (DXF) under the plan, on or off (none: as
    /// the template's `[plan_background] drawings` says).
    pub background_drawings: Option<bool>,
    /// The project's orthophotos under the plan, on or off (none: as the
    /// template's `[plan_background] orthophoto` says).
    pub background_photo: Option<bool>,
    /// The project's drawings under the key map, on or off (none: as the
    /// template's `[key_map] drawings` says; 2026-10-23).
    pub key_map_drawings: Option<bool>,
    /// The project's orthophotos under the key map, on or off (none: as
    /// the template's `[key_map] orthophoto` says; 2026-10-23).
    pub key_map_photo: Option<bool>,
    /// The name the files written take in place of the route's (empty:
    /// the route's; decided 2026-11-11).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Where the profile's two side terrain lines run: `corridor`,
    /// `distance` or `lowest_arm` (none: as the template's `[corridor]
    /// profile_lines` says; 2026-11-10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_lines: Option<String>,
    /// Their distance from the axis, m (none: the template's, else
    /// [`PROFILE_DISTANCE`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_distance: Option<f64>,
    /// Under the lowest arm: the circuits whose wires count (none: the
    /// template's, else every circuit with a system).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_circuits: Option<Vec<String>>,
}

/// The distance of the profile's side lines from the axis first offered,
/// m (neither the window nor the template gives one).
pub const PROFILE_DISTANCE: f64 = 10.0;

/// The choices of where the profile's side lines run: key (none: the
/// template's), words, what it does to the drawing.
const PROFILE_LINES: [(Option<&str>, &str, &str); 4] = [
    (
        None,
        "as the template says",
        "The template's [corridor] profile_lines (the corridor's edges unless it says otherwise)",
    ),
    (
        Some("corridor"),
        "the corridor's edges",
        "The profile's two side lines are the ground along the corridor's edges (± its width): \
         they move with the corridor's width",
    ),
    (
        Some("distance"),
        "at a distance from the axis",
        "The profile's two side lines are the ground at this distance left and right of the \
         axis, whatever the corridor's width; the plan shows the two lines too, in the same pens",
    ),
    (
        Some("lowest_arm"),
        "under the lowest arm",
        "The profile's two side lines are the ground exactly under the outermost conductor of \
         the lowest arm on each side, as it hangs in still air (no blowout, no extra distance), \
         span by span; the plan shows the two lines too. A side without a conductor of the \
         circuits ticked has no line",
    ),
];

impl SheetChoice {
    /// Where the profile's side lines run as the window says, over
    /// template `t` (none: as the template says).
    pub fn profile_line_choice(
        &self,
        t: &SheetTemplate,
    ) -> Result<Option<ohl_drawing::ProfileLines>, String> {
        let Some(word) = self.profile_lines.as_deref() else {
            return Ok(None);
        };
        let distance = self
            .profile_distance
            .or(t.corridor.profile_distance.map(|d| d.0))
            .unwrap_or(PROFILE_DISTANCE);
        ohl_drawing::ProfileLines::parse(word, Some(distance)).map(Some)
    }

    /// The same, a choice that does not read taken as the template's.
    pub fn profile_line_mode(&self, t: &SheetTemplate) -> ohl_drawing::ProfileLines {
        self.profile_line_choice(t)
            .ok()
            .flatten()
            .unwrap_or_else(|| t.corridor.profile_line_mode())
    }
}

/// The line's circuits for the side lines under the lowest arm (name,
/// ticked by default), kept until the line changes.
fn profile_circuit_list(ui: &egui::Ui, model: &Model) -> Arc<Vec<(String, bool)>> {
    type Kept = (u64, Arc<Vec<(String, bool)>>);
    let key = egui::Id::new("drawings-profile-circuit-list");
    if let Some((version, list)) = ui.data(|d| d.get_temp::<Kept>(key))
        && version == model.line_version
    {
        return list;
    }
    let list = Arc::new(ohl_drawing::side_lines::circuits(&model.line));
    ui.data_mut(|d| d.insert_temp::<Kept>(key, (model.line_version, list.clone())));
    list
}

/// Where the profile's two side lines run (Profile sheets › More of the
/// template; decided 2026-11-10): the choice, the distance, and the
/// circuits counted under the lowest arm in a tick menu that stays open.
pub fn profile_lines_ui(ui: &mut egui::Ui, s: &mut SheetChoice, t: &SheetTemplate, model: &Model) {
    ui.horizontal(|ui| {
        let label = ui.label("profile side lines");
        let words = |key: Option<&str>| {
            PROFILE_LINES
                .iter()
                .find(|c| c.0 == key)
                .map_or("as the template says", |c| c.1)
        };
        egui::ComboBox::from_id_salt("drawings-profile-lines")
            .selected_text(words(s.profile_lines.as_deref()))
            .show_ui(ui, |ui| {
                for (key, text, tip) in PROFILE_LINES {
                    ui.selectable_value(&mut s.profile_lines, key.map(str::to_owned), text)
                        .on_hover_text(tip);
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text(
                "Where the two terrain lines left and right of the axis are taken for the \
                 profile: the corridor's edges, a fixed distance from the axis, or under the \
                 outermost conductors of the lowest arm. Only the two side lines change (and, \
                 away from the corridor's edges, the plan shows them); the ground on the axis \
                 and the corridor stay",
            );
        match s.profile_line_mode(t) {
            ohl_drawing::ProfileLines::Distance(d) if s.profile_lines.is_some() => {
                let mut d = d;
                if ui
                    .add(
                        egui::DragValue::new(&mut d)
                            .range(0.1..=10_000.0)
                            .speed(0.5)
                            .suffix(" m"),
                    )
                    .on_hover_text(
                        "The distance of the two side lines from the axis: the profile shows \
                         the ground this far left and right of it",
                    )
                    .changed()
                {
                    s.profile_distance = Some(d);
                }
            }
            ohl_drawing::ProfileLines::LowestArm => profile_circuits_menu(ui, s, t, model),
            _ => {}
        }
    });
}

/// The tick menu of the circuits counted under the lowest arm.
fn profile_circuits_menu(ui: &mut egui::Ui, s: &mut SheetChoice, t: &SheetTemplate, model: &Model) {
    use crate::object_list;
    let all = profile_circuit_list(ui, model);
    let given = s
        .profile_circuits
        .as_ref()
        .or(t.corridor.profile_circuits.as_ref());
    let on = |name: &str, default: bool| given.map_or(default, |g| g.iter().any(|x| x == name));
    let ticked: Vec<String> = all
        .iter()
        .filter(|(n, live)| on(n, *live))
        .map(|(n, _)| n.clone())
        .collect();
    let title = format!("Circuits: {} of {}", ticked.len(), all.len());
    crate::menu::options_menu(ui, &title, |ui| {
        ui.set_min_width(260.0);
        ui.label(
            egui::RichText::new(
                "The side lines follow the outermost conductor of the lowest arm among the \
                 circuits ticked (by default the phase conductors: every circuit with a system, \
                 no earth wires). Unticking a circuit moves the line to the next conductor.",
            )
            .small()
            .weak(),
        );
        if ui
            .small_button("Default")
            .on_hover_text(
                "As the template says, else every circuit with a system (the phase conductors)",
            )
            .clicked()
        {
            s.profile_circuits = None;
            return;
        }
        let id = "drawings-profile-circuits";
        let rows = object_list::kept_for(ui.ctx(), egui::Id::new(id), model, &all, || {
            let of = model.object_rows(object_list::Kind::Circuits);
            let entries = all
                .iter()
                .map(|(n, live)| {
                    let name = crate::check_ui::circuit_label(n);
                    let label = if *live {
                        name
                    } else {
                        format!("{name} (earthed)")
                    };
                    let routes = of.find(n).map(|r| r.routes().to_vec());
                    object_list::Entry::new(n, label, routes.as_ref())
                })
                .collect();
            model.divided(entries, object_list::Division::Routes)
        });
        let mut chosen = Some(ticked);
        let how = crate::tick_list::How::default();
        if crate::tick_list::object_ticks(ui, id, &rows, how, &mut chosen, 160.0) {
            // (The list's "All" means every row: written out here, where
            // none means the default.)
            s.profile_circuits =
                Some(chosen.unwrap_or_else(|| all.iter().map(|(n, _)| n.clone()).collect()));
        }
    });
}

/// LiDAR class codes written `2, 3, 5` (empty: none).
pub fn parse_classes(text: &str) -> Result<Vec<u8>, String> {
    text.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.parse::<u8>()
                .map_err(|_| format!("LiDAR class \"{t}\": a code from 0 to 255"))
        })
        .collect()
}

impl Default for SheetChoice {
    fn default() -> Self {
        Self {
            template: "default".into(),
            portrait: false,
            fields: SheetFields::default(),
            versions: Vec::new(),
            role: String::new(),
            corridor: None,
            conductor_clearance: false,
            bands: true,
            elevation_scale: None,
            elevation_labels: Vec::new(),
            elevation_stick: None,
            lidar_classes: None,
            circuit_cases: Default::default(),
            plan_submission: false,
            background_drawings: None,
            background_photo: None,
            key_map_drawings: None,
            key_map_photo: None,
            name: String::new(),
            profile_lines: None,
            profile_distance: None,
            profile_circuits: None,
        }
    }
}

/// The templates the plugins give: key `plugin:PLUGIN/NAME`, the template
/// or why it does not read, its description.
pub type PluginTemplates = Arc<Vec<(String, Result<Arc<SheetTemplate>, String>, String)>>;

/// A template offered in the window.
#[derive(Debug, Clone)]
pub struct Offer {
    /// Its key ([`SheetChoice::template`]).
    pub key: String,
    /// Its group: Built-in, Project, Library, or the plugin's name.
    pub group: String,
    /// Its name.
    pub name: String,
    /// What it is for, or why it does not read.
    pub about: String,
    /// It reads.
    pub ok: bool,
}

/// The project's templates: name, text.
fn project_texts(model: &Model) -> Vec<(String, String)> {
    model
        .session()
        .and_then(|s| s.library_files(KIND).ok())
        .unwrap_or_default()
}

/// The library folder's template files.
fn library_files() -> Vec<PathBuf> {
    ohl_core::files::files_with_extension(&ohl_core::files::shipped_library(KIND), EXTENSION)
}

fn stem(name: &str) -> String {
    name.trim_end_matches(&format!(".{EXTENSION}")).to_owned()
}

/// Every template offered: built in, the project's, the library folder's,
/// the plugins'.
pub fn offers(model: &Model, plugins: &PluginTemplates) -> Vec<Offer> {
    let mut out = vec![Offer {
        key: "default".into(),
        group: "Built-in".into(),
        name: "default".into(),
        about: "The sheets as OpenOHL draws them without a template of yours".into(),
        ok: true,
    }];
    let about = |t: &Result<SheetTemplate, String>| match t {
        Ok(t) => (t.description.clone(), true),
        Err(e) => (e.clone(), false),
    };
    for (name, text) in project_texts(model) {
        let (a, ok) = about(&SheetTemplate::parse(&text, None, &[]));
        out.push(Offer {
            key: format!("project:{}", stem(&name)),
            group: "Project".into(),
            name: stem(&name),
            about: a,
            ok,
        });
    }
    for p in library_files() {
        let name = p
            .file_stem()
            .map_or(String::new(), |s| s.to_string_lossy().into_owned());
        let (a, ok) = about(&SheetTemplate::load(&p));
        out.push(Offer {
            key: format!("library:{name}"),
            group: "Library".into(),
            name,
            about: a,
            ok,
        });
    }
    for (key, t, description) in plugins.iter() {
        let full = key.trim_start_matches("plugin:");
        let (plugin, name) = full.split_once('/').unwrap_or((full, ""));
        out.push(Offer {
            key: key.clone(),
            group: plugin.to_owned(),
            name: name.to_owned(),
            about: match t {
                Ok(_) => description.clone(),
                Err(e) => e.clone(),
            },
            ok: t.is_ok(),
        });
    }
    out
}

/// How long a template read from a file or the project is used again
/// without reading it (the window and the preview ask every frame).
const TEMPLATES_KEPT: std::time::Duration = std::time::Duration::from_secs(1);

/// Templates read lately, by key: when, for which library revision of the
/// project, and what came out.
type Kept<T> = std::collections::HashMap<String, (std::time::Instant, u64, T)>;

/// A template read, or why not.
type Read = Result<Arc<SheetTemplate>, String>;

static RESOLVED: std::sync::Mutex<Option<Kept<Read>>> = std::sync::Mutex::new(None);
static OFFERED: std::sync::Mutex<Option<Kept<Vec<Offer>>>> = std::sync::Mutex::new(None);

/// [`resolve`] for what is drawn every frame: a template read from the
/// project, the library folder or a file kept for up to a second, and while
/// the project's libraries are unchanged (the plugins' are in memory).
pub fn resolve_kept(
    model: &Model,
    key: &str,
    plugins: &PluginTemplates,
) -> Result<Arc<SheetTemplate>, String> {
    if key.starts_with("plugin:") {
        return resolve(model, key, plugins);
    }
    let stamp = model.revisions.libraries;
    let now = std::time::Instant::now();
    // Per project (another one opened reads its own).
    let kept_as = format!("{}\n{key}", model.sources.file.display());
    if let Ok(m) = RESOLVED.lock()
        && let Some((at, s, r)) = m.as_ref().and_then(|m| m.get(&kept_as))
        && *s == stamp
        && now.duration_since(*at) < TEMPLATES_KEPT
    {
        return r.clone();
    }
    let r = resolve(model, key, plugins);
    if let Ok(mut m) = RESOLVED.lock() {
        m.get_or_insert_with(Default::default)
            .insert(kept_as, (now, stamp, r.clone()));
    }
    r
}

/// [`offers`] kept as [`resolve_kept`] keeps templates.
pub fn offers_kept(model: &Model, plugins: &PluginTemplates) -> Vec<Offer> {
    let stamp = model.revisions.libraries;
    let now = std::time::Instant::now();
    // The plugins' templates are part of it: their keys too.
    let key: String = std::iter::once(model.sources.file.display().to_string())
        .chain(plugins.iter().map(|(k, ..)| k.clone()))
        .collect::<Vec<_>>()
        .join("\n");
    if let Ok(m) = OFFERED.lock()
        && let Some((at, s, o)) = m.as_ref().and_then(|m| m.get(&key))
        && *s == stamp
        && now.duration_since(*at) < TEMPLATES_KEPT
    {
        return o.clone();
    }
    let o = offers(model, plugins);
    if let Ok(mut m) = OFFERED.lock() {
        let m = m.get_or_insert_with(Default::default);
        m.clear();
        m.insert(key, (now, stamp, o.clone()));
    }
    o
}

/// The template `key` names.
pub fn resolve(
    model: &Model,
    key: &str,
    plugins: &PluginTemplates,
) -> Result<Arc<SheetTemplate>, String> {
    let (kind, name) = key.split_once(':').unwrap_or((key, ""));
    match kind {
        "default" | "" => Ok(Arc::new(SheetTemplate::builtin())),
        "project" => project_texts(model)
            .into_iter()
            .find(|(n, _)| stem(n) == name)
            .ok_or_else(|| format!("the project has no sheet template \"{name}\""))
            .and_then(|(_, text)| SheetTemplate::parse(&text, None, &[]))
            .map(Arc::new),
        "library" => library_files()
            .into_iter()
            .find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == name))
            .ok_or_else(|| format!("no sheet template \"{name}\" in the library folder"))
            .and_then(|p| SheetTemplate::load(&p))
            .map(Arc::new),
        "plugin" => plugins.iter().find(|(k, ..)| k == key).map_or_else(
            || {
                Err(format!(
                    "the plugin's sheet template \"{name}\" is not there (the plugin turned \
                         off or not read yet?)"
                ))
            },
            |(_, t, _)| t.clone(),
        ),
        // Only a file the user loaded, or one beside the project.
        "file" => crate::named_files::of_project(&model.sources.file, name)
            .map_err(|e| format!("the sheet template {e}: not read. Load it again with Load file…"))
            .and_then(|p| SheetTemplate::load(&p))
            .map(Arc::new),
        _ => Err(format!("sheet template \"{key}\": not known")),
    }
}

/// Reads the plugins' templates in the background (WebAssembly plugins
/// are compiled: under a second each).
/// The project's `edits` of their values are applied
/// ([`crate::preset_edits`]).
pub fn read_plugins(
    dirs: Vec<(String, PathBuf)>,
    edits: crate::preset_edits::Edits,
) -> Receiver<PluginTemplates> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let host = ohl_plugins::WasmHost::new();
        let mut out = Vec::new();
        for (plugin, dir) in dirs {
            let list = match &host {
                Ok(h) => h.sheet_templates(&dir).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            match list {
                Ok(list) => {
                    for t in list {
                        let images: Vec<TemplateImage> = t
                            .images
                            .into_iter()
                            .map(|(name, media_type, bytes)| TemplateImage {
                                name,
                                media_type,
                                bytes,
                            })
                            .collect();
                        let mut description = t.description;
                        let item = format!("sheet:{}", t.name);
                        let mine = edits.get(&plugin).map_or(&[][..], Vec::as_slice);
                        let (text, _) = crate::preset_edits::apply(&t.template, &item, mine);
                        let n = mine.iter().filter(|e| e.item == item).count();
                        if n > 0 {
                            description = format!(
                                "{description} ({n} value{} changed in this project)",
                                if n == 1 { "" } else { "s" }
                            );
                        }
                        out.push((
                            format!("plugin:{plugin}/{}", t.name),
                            SheetTemplate::parse(&text, t.dir.as_deref(), &images)
                                .map(Arc::new)
                                .map_err(|e| format!("plugin {plugin}, {}: {e}", t.name)),
                            description,
                        ));
                    }
                }
                Err(e) => out.push((format!("plugin:{plugin}/"), Err(e), String::new())),
            }
        }
        let _ = tx.send(Arc::new(out));
    });
    rx
}

/// What the template row asks of the window.
#[derive(Debug)]
pub enum Action {
    /// Keep the template file in the project (or use it from the file).
    Load(PathBuf),
    /// Write the template chosen to a file.
    SaveAs(PathBuf),
    /// Keep a template whose name is taken, as answered.
    Keep(TemplateTaken, WhenTaken),
}

/// A template file whose name the project has with another content: asked
/// first.
#[derive(Debug, Clone)]
pub struct TemplateTaken {
    path: PathBuf,
    /// The project's file of that name, and what it says.
    there: (String, String),
    /// The name it gets when both are kept.
    free: String,
}

/// The question about a template's name, while it waits; its answer.
pub fn taken_ui(ctx: &egui::Context, waiting: &mut Option<TemplateTaken>) -> Option<Action> {
    let t = waiting.as_ref()?;
    let question = Question {
        place: "the project".into(),
        taken: vec![(t.there.0.clone(), t.free.clone())],
        of: 1,
        only_one: None,
    };
    let answer = crate::help::ask_name_taken(ctx, &question)?;
    let t = waiting.take()?;
    match answer {
        Answer::Write(when) => Some(Action::Keep(t, when)),
        Answer::Cancel => None,
    }
}

/// Keeps template file `path` in the project, `asked` what the user said
/// about its name; without a project (or read-only) it is used from its
/// file. The template's key, or what is to be asked first.
fn keep_template(
    model: &mut Model,
    path: PathBuf,
    asked: Option<(TemplateTaken, WhenTaken)>,
) -> Result<Result<String, TemplateTaken>, String> {
    let t = SheetTemplate::load(&path)?;
    crate::named_files::give(&path);
    let text = t.embedded();
    let mut name = format!(
        "{}.{EXTENSION}",
        path.file_stem()
            .map_or("template".to_owned(), |s| s.to_string_lossy().into_owned())
    );
    if model.can_edit().is_ok() {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let texts = project_texts(model);
        if let Some(there) = texts.iter().find(|(n, _)| same(n, &name)).cloned() {
            if there.1 == text {
                return Ok(Ok(format!("project:{}", stem(&there.0))));
            }
            let free =
                ohl_structure_edit::free_name(&name, |c| texts.iter().any(|(n, _)| same(n, c)));
            name = match asked {
                Some((t, WhenTaken::Overwrite)) if t.there == there => there.0,
                Some((t, WhenTaken::KeepBoth)) if t.there == there && t.free == free => free,
                _ => return Ok(Err(TemplateTaken { path, there, free })),
            };
        }
    }
    let key = format!("project:{}", stem(&name));
    let op = ohl_server::Op::PutLibrary {
        kind: KIND.into(),
        name,
        text,
    };
    Ok(Ok(match model.project_op("sheet template", op) {
        Ok(_) => key,
        // No project (or read-only): used from its file.
        Err(_) => format!("file:{}", path.display()),
    }))
}

/// The template row: a dropdown grouped by source, Load file…, Save as
/// file….
/// `id` tells the windows' rows apart; `template` the key chosen.
pub fn template_ui(
    ui: &mut egui::Ui,
    id: &str,
    template: &mut String,
    offers: &[Offer],
) -> Option<Action> {
    let mut action = None;
    let shown = offers
        .iter()
        .find(|o| o.key == *template)
        .map_or(template.clone(), |o| format!("{} › {}", o.group, o.name));
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt((id, "template"))
            .selected_text(shown)
            .width(260.0)
            .show_ui(ui, |ui| {
                let mut group = String::new();
                for o in offers {
                    if o.group != group {
                        group = o.group.clone();
                        ui.label(egui::RichText::new(&group).small().strong());
                    }
                    let text = if o.ok {
                        format!("   {}", o.name)
                    } else {
                        format!("   {} ⚠", o.name)
                    };
                    let r =
                        ui.add_enabled(o.ok, egui::Button::selectable(*template == o.key, text));
                    let r = if o.about.is_empty() {
                        r
                    } else {
                        r.on_hover_text(&o.about)
                    };
                    if r.clicked() {
                        *template = o.key.clone();
                    }
                }
            })
            .response
            .on_hover_text(
                "The sheet template: page, frame, title block, band rows, legend, key map, \
                 styles — built in, the project's, the library folder's (libraries/\
                 sheet-templates) or a plugin's",
            );
        if ui
            .button("Load file…")
            .on_hover_text("A .ohlsheet file, kept in the project with its images")
            .clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("Sheet templates", &[EXTENSION])
                .pick_file()
        {
            action = Some(Action::Load(p));
        }
        if ui
            .button("Save as file…")
            .on_hover_text("The template chosen as a .ohlsheet file (its images embedded), to edit")
            .clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("Sheet templates", &[EXTENSION])
                .set_file_name(format!(
                    "{}.{EXTENSION}",
                    stem(template.rsplit([':', '/']).next().unwrap_or("template"))
                ))
                .save_file()
        {
            action = Some(Action::SaveAs(p));
        }
    });
    action
}

/// Does `action` for the template `template` of a window: a file loaded
/// into the project (or, without one, used from the file: `template` then
/// its `file:` key), or the template chosen written to a file. A name that
/// is taken: what is to be asked first ([`taken_ui`]).
pub fn template_action(
    model: &mut Model,
    template: &mut String,
    plugins: &PluginTemplates,
    action: Action,
) -> Result<Option<TemplateTaken>, String> {
    let kept = match action {
        Action::Load(path) => keep_template(model, path, None)?,
        Action::Keep(t, when) => keep_template(model, t.path.clone(), Some((t, when)))?,
        Action::SaveAs(path) => {
            let t = resolve(model, template, plugins)?;
            ohl_structure_edit::write_whole(&path, t.embedded().as_bytes())
                .map_err(|e| format!("{}: {e}", path.display()))?;
            return Ok(None);
        }
    };
    Ok(match kept {
        Ok(key) => {
            *template = key;
            None
        }
        Err(taken) => Some(taken),
    })
}

/// The fields of template `t` (required marked *), the per-sheet ones as
/// a small table of sheet and value.
pub fn fields_ui(ui: &mut egui::Ui, t: &SheetTemplate, f: &mut SheetFields) {
    if t.fields.is_empty() {
        ui.label(egui::RichText::new("The template asks for no values.").weak());
        return;
    }
    egui::Grid::new("drawings-fields")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            for field in &t.fields {
                let label = if field.label.is_empty() {
                    field.key.clone()
                } else {
                    field.label.clone()
                };
                ui.label(if field.required {
                    format!("{label} *")
                } else {
                    label
                })
                .on_hover_text(format!("{{{}}} in the template", field.key));
                if field.per_sheet {
                    ui.vertical(|ui| {
                        let rows = f.per_sheet.entry(field.key.clone()).or_default();
                        let mut gone = None;
                        let mut moved = None;
                        for (n, value) in rows.iter_mut() {
                            ui.horizontal(|ui| {
                                let mut k = *n;
                                ui.label("sheet");
                                crate::style::field(
                                    ui,
                                    egui::DragValue::new(&mut k).range(1..=999),
                                );
                                if k != *n {
                                    moved = Some((*n, k));
                                }
                                ui.add(egui::TextEdit::singleline(value).desired_width(200.0));
                                if ui.small_button("×").clicked() {
                                    gone = Some(*n);
                                }
                            });
                        }
                        if let Some(n) = gone {
                            rows.remove(&n);
                        }
                        if let Some((from, to)) = moved
                            && !rows.contains_key(&to)
                            && let Some(v) = rows.remove(&from)
                        {
                            rows.insert(to, v);
                        }
                        if ui.small_button("+ a sheet's value").clicked() {
                            let next = rows.keys().max().map_or(1, |k| k + 1);
                            rows.insert(next, field.default.clone());
                        }
                    });
                } else {
                    let value = f
                        .values
                        .entry(field.key.clone())
                        .or_insert_with(|| field.default.clone());
                    ui.add(egui::TextEdit::singleline(value).desired_width(260.0));
                }
                ui.end_row();
            }
        });
    if let Some(why) = t.missing_fields(f) {
        ui.label(
            egui::RichText::new(why)
                .small()
                .color(ui.visuals().warn_fg_color),
        );
    }
}

/// The revision table's rows (oldest first): edited, added (empty, or the
/// project's last version commit), deleted.
pub fn revisions_ui(ui: &mut egui::Ui, f: &mut SheetFields, last_commit: Option<Revision>) {
    let mut gone = None;
    egui::ScrollArea::vertical()
        .id_salt("drawings-revisions")
        .max_height(140.0)
        .show(ui, |ui| {
            egui::Grid::new("drawings-revisions-grid")
                .num_columns(6)
                .spacing([6.0, 3.0])
                .show(ui, |ui| {
                    for h in ["Rev", "Date", "What changed", "By", "Checked", ""] {
                        ui.label(egui::RichText::new(h).small().strong());
                    }
                    ui.end_row();
                    for (k, r) in f.revisions.iter_mut().enumerate() {
                        ui.add(egui::TextEdit::singleline(&mut r.index).desired_width(30.0));
                        ui.add(egui::TextEdit::singleline(&mut r.date).desired_width(80.0));
                        ui.add(egui::TextEdit::singleline(&mut r.text).desired_width(200.0));
                        ui.add(egui::TextEdit::singleline(&mut r.by).desired_width(50.0));
                        ui.add(egui::TextEdit::singleline(&mut r.checked).desired_width(50.0));
                        if ui
                            .small_button("×")
                            .on_hover_text("Delete the row")
                            .clicked()
                        {
                            gone = Some(k);
                        }
                        ui.end_row();
                    }
                });
        });
    if let Some(k) = gone {
        f.revisions.remove(k);
    }
    ui.horizontal(|ui| {
        if ui.button("Add a row").clicked() {
            let index = next_index(f.revisions.last().map(|r| r.index.as_str()));
            f.revisions.push(Revision {
                index,
                date: ohl_drawing::today(),
                ..Revision::default()
            });
        }
        let enabled = last_commit.is_some();
        if ui
            .add_enabled(enabled, egui::Button::new("Add the last version commit"))
            .on_hover_text(
                "A row from the project's last commit (Versions): its date, message and author",
            )
            .clicked()
            && let Some(c) = last_commit
        {
            let index = next_index(f.revisions.last().map(|r| r.index.as_str()));
            f.revisions.push(Revision { index, ..c });
        }
    });
}

/// The index after `last`: A → B, 3 → 4, none → A.
pub fn next_index(last: Option<&str>) -> String {
    match last.map(str::trim) {
        None | Some("") => "A".into(),
        Some(t) => {
            if let Ok(n) = t.parse::<u32>() {
                return (n + 1).to_string();
            }
            let mut chars: Vec<char> = t.chars().collect();
            match chars.last_mut() {
                Some(c) if c.is_ascii_uppercase() && *c != 'Z' => {
                    *c = char::from(*c as u8 + 1);
                    chars.into_iter().collect()
                }
                _ => format!("{t}1"),
            }
        }
    }
}

/// The last version commit of the project as a revision row.
pub fn last_commit(model: &Model) -> Option<Revision> {
    let r = model.session()?.revisions().ok()?.into_iter().next()?;
    Some(Revision {
        index: String::new(),
        date: r.time.get(..10).unwrap_or(&r.time).to_owned(),
        text: r.message.lines().next().unwrap_or_default().to_owned(),
        by: r.author,
        checked: String::new(),
    })
}

/// The other versions drawn: project lines with their roles; `lines` the
/// project lines one may add, `roles` the roles offered.
pub fn versions_ui(
    ui: &mut egui::Ui,
    choice: &mut SheetChoice,
    lines: &[String],
    roles: &[String],
) {
    let mut gone = None;
    for (k, v) in choice.versions.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(&v.line);
            egui::ComboBox::from_id_salt(("drawings-version-role", k))
                .selected_text(&v.role)
                .show_ui(ui, |ui| {
                    for r in roles {
                        ui.selectable_value(&mut v.role, r.clone(), r);
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut v.label)
                    .hint_text("{name}")
                    .desired_width(140.0),
            )
            .on_hover_text("Its label in the plan and the legend: {name}, {voltage}");
            if ui.small_button("×").clicked() {
                gone = Some(k);
            }
        });
    }
    if let Some(k) = gone {
        choice.versions.remove(k);
    }
    let free: Vec<&String> = lines
        .iter()
        .filter(|l| !choice.versions.iter().any(|v| &v.line == *l))
        .collect();
    if free.is_empty() {
        if choice.versions.is_empty() {
            ui.label(egui::RichText::new("No other branch (Versions › Working on…)").weak());
        }
        return;
    }
    egui::ComboBox::from_id_salt("drawings-version-add")
        .selected_text("Add a branch…")
        .show_ui(ui, |ui| {
            for l in free {
                if ui.selectable_label(false, l).clicked() {
                    choice.versions.push(VersionChoice {
                        line: l.clone(),
                        role: "existing".into(),
                        label: "{name}".into(),
                    });
                }
            }
        });
}

/// The roles offered with template `t`: its own, then the usual ones.
pub fn roles(t: &SheetTemplate) -> Vec<String> {
    let mut out: Vec<String> = t.roles.keys().cloned().collect();
    for r in ROLES {
        if !out.iter().any(|x| x == r) {
            out.push(r.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revision_indexes_follow() {
        assert_eq!(next_index(None), "A");
        assert_eq!(next_index(Some("A")), "B");
        assert_eq!(next_index(Some("3")), "4");
        assert_eq!(next_index(Some("Z")), "Z1");
    }
}
