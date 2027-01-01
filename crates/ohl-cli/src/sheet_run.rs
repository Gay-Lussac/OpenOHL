// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Sheet templates on the command line: finding one by name (built in, a
//! file, the project's, the library folder's, a plugin's), the values of
//! its fields and the revisions, the other versions of the line drawn with
//! it, and `ohl sheet-templates` (the list, and writing them out).

use std::path::{Path, PathBuf};

use ohl_drawing::template::{EXTENSION, SheetTemplate, TemplateImage};
use ohl_drawing::{Revision, SheetFields};
use ohl_reports::heights::Tops;

/// The project library kind of sheet templates (`library` objects of a
/// project line, each its template with its images embedded).
pub const KIND: &str = "sheet-templates";

/// A template found: where from, its name, the template (or why it does
/// not read).
pub struct Found {
    /// `built-in`, `project`, `library`, or `plugin NAME`.
    pub source: String,
    /// Its name (`PLUGIN/PRESET` for a plugin's).
    pub name: String,
    /// The template, or why it does not read.
    pub template: Result<SheetTemplate, String>,
}

/// The templates of a project file's current line.
fn project_templates(project: &Path) -> Vec<Found> {
    if !crate::project::is_project(project) {
        return Vec::new();
    }
    let Ok(session) = crate::project::open_read_only(project) else {
        return Vec::new();
    };
    session
        .library_files(KIND)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, text)| Found {
            source: "project".into(),
            name: name.trim_end_matches(&format!(".{EXTENSION}")).to_owned(),
            template: SheetTemplate::parse(&text, None, &[]),
        })
        .collect()
}

/// The templates of the library folder (`libraries/sheet-templates`):
/// its copy of the built-in template, unchanged, is not listed twice (it
/// is there to be copied).
fn library_templates() -> Vec<Found> {
    let dir = ohl_core::files::shipped_library(KIND);
    ohl_core::files::files_with_extension(&dir, EXTENSION)
        .into_iter()
        .filter(|p| {
            std::fs::read_to_string(p).map_or(true, |t| t != ohl_drawing::template::BUILTIN)
        })
        .map(|p| Found {
            source: "library".into(),
            name: p
                .file_stem()
                .map_or(String::new(), |s| s.to_string_lossy().into_owned()),
            template: SheetTemplate::load(&p),
        })
        .collect()
}

/// The templates the plugins in `roots` give (a plugin that does not
/// load: one entry saying why).
pub fn plugin_templates(roots: &[PathBuf]) -> Vec<Found> {
    let found = ohl_plugins::discover_sheet_templates(roots);
    if found.is_empty() {
        return Vec::new();
    }
    let host = match ohl_plugins::WasmHost::new() {
        Ok(h) => h,
        Err(e) => {
            return vec![Found {
                source: "plugins".into(),
                name: String::new(),
                template: Err(e.to_string()),
            }];
        }
    };
    let mut out = Vec::new();
    for f in found {
        let plugin = f.name();
        match host.sheet_templates(&f.dir) {
            Ok(list) => out.extend(list.into_iter().map(|t| {
                let images: Vec<TemplateImage> = t
                    .images
                    .into_iter()
                    .map(|(name, media_type, bytes)| TemplateImage {
                        name,
                        media_type,
                        bytes,
                    })
                    .collect();
                Found {
                    source: format!("plugin {plugin}"),
                    name: format!("{plugin}/{}", t.name),
                    template: SheetTemplate::parse(&t.template, t.dir.as_deref(), &images)
                        .map_err(|e| format!("plugin {plugin}, template {}: {e}", t.name)),
                }
            })),
            Err(e) => out.push(Found {
                source: format!("plugin {plugin}"),
                name: format!("{plugin}/"),
                template: Err(e.to_string()),
            }),
        }
    }
    out
}

/// Every template: built in, the project's, the library folder's, the
/// plugins'.
pub fn all(project: Option<&Path>, plugins: &[PathBuf]) -> Vec<Found> {
    let mut out = vec![Found {
        source: "built-in".into(),
        name: "default".into(),
        template: Ok(SheetTemplate::builtin()),
    }];
    if let Some(p) = project {
        out.extend(project_templates(p));
    }
    out.extend(library_templates());
    out.extend(plugin_templates(plugins));
    out
}

/// The template `spec` names: `default`, a template file, a template of
/// the project or the library folder by name, or `PLUGIN/PRESET`.
pub fn resolve(
    spec: &str,
    project: Option<&Path>,
    plugins: &[PathBuf],
) -> Result<SheetTemplate, String> {
    if spec == "default" {
        return Ok(SheetTemplate::builtin());
    }
    let path = Path::new(spec);
    if path.is_file() {
        return SheetTemplate::load(path);
    }
    let mut known = Vec::new();
    // The project's and the library's first; plugins only when named so.
    let local: Vec<Found> = project
        .map(project_templates)
        .unwrap_or_default()
        .into_iter()
        .chain(library_templates())
        .collect();
    for f in local {
        if f.name == spec {
            return f.template;
        }
        known.push(f.name);
    }
    if spec.contains('/') {
        for f in plugin_templates(plugins) {
            if f.name == spec {
                return f.template;
            }
            known.push(f.name);
        }
    }
    Err(format!(
        "sheet template \"{spec}\": not a file, nor one of default{}{} (plugins: PLUGIN/PRESET \
         with --plugin)",
        if known.is_empty() { "" } else { ", " },
        known.join(", ")
    ))
}

/// The plan set `spec` names (`ohl drawing --set`): a `.ohlset` file, or
/// `PLUGIN/NAME` — set NAME of plugin PLUGIN of `plugins` (its manifest's
/// `[[plan-set]]`); the set, and the plugin giving it.
pub fn plan_set(
    spec: &str,
    plugins: &[PathBuf],
) -> Result<(ohl_drawing::plan_set::PlanSet, Option<String>), String> {
    use ohl_drawing::plan_set::PlanSet;
    let path = Path::new(spec);
    if path.is_file() {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let set = PlanSet::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        return Ok((set, None));
    }
    let mut known = Vec::new();
    for f in ohl_plugins::discover_sheet_templates(plugins) {
        let plugin = f.name();
        let Ok(sets) = ohl_plugins::plan_sets(&f.dir) else {
            continue;
        };
        for (name, text) in sets {
            let full = format!("{plugin}/{name}");
            if full == spec {
                let set = PlanSet::parse(&text).map_err(|e| format!("{full}: {e}"))?;
                return Ok((set, Some(plugin)));
            }
            known.push(full);
        }
    }
    Err(format!(
        "plan set \"{spec}\": not a file{}{} (plugins' sets: PLUGIN/NAME with --plugin)",
        if known.is_empty() {
            ""
        } else {
            ", nor one of "
        },
        known.join(", ")
    ))
}

/// The template a plan set's drawing names, as [`resolve`] reads it: of
/// the set's `plugin` first, else another plugin's of that name, else
/// `name` as given (a file, `default`, the project's or the library
/// folder's) — as the app chooses it.
pub fn set_template(name: &str, plugin: Option<&str>, plugins: &[PathBuf]) -> String {
    if name == "default" || Path::new(name).is_file() || name.contains('/') {
        return name.to_owned();
    }
    let found: Vec<String> = plugin_templates(plugins)
        .into_iter()
        .map(|f| f.name)
        .filter(|n| n.ends_with(&format!("/{name}")))
        .collect();
    if let Some(p) = plugin
        && let Some(own) = found.iter().find(|n| **n == format!("{p}/{name}"))
    {
        return own.clone();
    }
    found.into_iter().next().unwrap_or_else(|| name.to_owned())
}

/// The values of the template's fields: from a fields file (TOML: keys, or
/// `[values]`, `[per_sheet.<key>]`, `[[revision]]`), then each
/// `KEY=VALUE` (`KEY@SHEET=VALUE` for one sheet), then the revisions
/// `INDEX;DATE;TEXT;BY;CHECKED`.
pub fn fields(
    file: Option<&Path>,
    given: &[String],
    revisions: &[String],
) -> Result<SheetFields, String> {
    let mut out = match file {
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            SheetFields::parse(&text).map_err(|e| format!("{}: {e}", p.display()))?
        }
        None => SheetFields::default(),
    };
    for g in given {
        let (key, value) = g
            .split_once('=')
            .ok_or_else(|| format!("--field {g}: write KEY=VALUE"))?;
        match key.split_once('@') {
            Some((k, n)) => {
                let n: usize = n
                    .trim()
                    .parse()
                    .map_err(|_| format!("--field {g}: KEY@SHEET with a sheet number"))?;
                out.per_sheet
                    .entry(k.trim().to_owned())
                    .or_default()
                    .insert(n, value.to_owned());
            }
            None => {
                out.values.insert(key.trim().to_owned(), value.to_owned());
            }
        }
    }
    out.revisions
        .extend(revisions.iter().map(|r| Revision::parse(r)));
    Ok(out)
}

/// A `--version LINE=ROLE[:LABEL]`: the line (a project line's name, or a
/// line file), its role, its label (`{name}` and `{voltage}` filled when
/// drawn; default `{name}`).
pub fn parse_version(text: &str) -> Result<(String, String, String), String> {
    let (line, rest) = text
        .rsplit_once('=')
        .ok_or_else(|| format!("--version {text}: write LINE=ROLE or LINE=ROLE:LABEL"))?;
    let (role, label) = rest.split_once(':').unwrap_or((rest, "{name}"));
    if line.trim().is_empty() || role.trim().is_empty() {
        return Err(format!("--version {text}: write LINE=ROLE"));
    }
    Ok((
        line.trim().to_owned(),
        role.trim().to_owned(),
        label.to_owned(),
    ))
}

/// The line `name` names for `--version`: a project line of `project`
/// (when it is a project file holding one so named), else a line file;
/// its typed structures resolved from `structures` and `insulators`. A branch
/// whose library files, or whose routes' releases, are others than the line
/// worked on's takes its own (2026-12-31; before, this line's), said; with its
/// wires then (none: this line's), and what its structure types add to its
/// structures' tops.
pub fn version_line(
    project: &Path,
    name: &str,
    structures: &Path,
    insulators: &Path,
) -> Result<(ohl_line::Line, Option<ohl_cables::Library>, Tops), String> {
    if crate::project::is_project(project) {
        let session = crate::project::open_read_only(project)?;
        if let Ok(line) = session.line_named(name) {
            let mut kinds = Vec::new();
            let mut own = |kind: &str, words| -> Result<Vec<(String, String)>, String> {
                let err = |e: ohl_session::SessionError| e.to_string();
                let theirs = session.line_engine_library_files(name, kind).map_err(err)?;
                if theirs == session.engine_library_files(kind).map_err(err)?
                    || session
                        .line_library_files(name, kind)
                        .map_err(err)?
                        .is_empty()
                {
                    return Ok(Vec::new());
                }
                kinds.push(words);
                Ok(theirs)
            };
            let wires = own("cables", "wires")?;
            let (types, assemblies) = crate::parts_run::libraries_of(
                &own("structures", "structure types")?,
                &own("insulators", "insulators")?,
                structures,
                insulators,
            )?;
            if !kinds.is_empty() {
                println!(
                    "version {name}: its own library files: {}",
                    kinds.join(", ")
                );
            }
            let line = line
                .resolve(&types, &assemblies)
                .map_err(|e| format!("branch {name}: {e}"))?;
            let mut library = ohl_cables::Library::default();
            for (file, text) in &wires {
                library
                    .add_toml(Path::new(file), text)
                    .map_err(|e| format!("branch {name}, {file}: {e}"))?;
            }
            let tops = Tops::of_line(&line, &types);
            return Ok((line, (!wires.is_empty()).then_some(library), tops));
        }
    }
    let path = Path::new(name);
    if !path.is_file() {
        return Err(format!(
            "--version {name}: neither a branch of {} nor a line file",
            project.display()
        ));
    }
    let dir = crate::project::structures_dir(path, None);
    let dir = if dir.is_dir() {
        dir
    } else {
        structures.to_path_buf()
    };
    let (line, types) = crate::project::load_resolved(path, &dir, insulators)?;
    let tops = Tops::of_line(&line, &types);
    Ok((line, None, tops))
}

/// `--profile-lines` and `--profile-distance` over `template`'s
/// `[corridor]`: where the profile's side lines run (none: as the
/// template says). A distance alone asks for the lines at that distance;
/// `distance` without one takes the template's.
pub fn profile_lines(
    word: Option<&str>,
    distance: Option<f64>,
    template: &ohl_drawing::SheetTemplate,
) -> Result<Option<ohl_drawing::ProfileLines>, String> {
    let word = match (word, distance) {
        (Some(w), _) => w,
        (None, Some(_)) => "distance",
        (None, None) => return Ok(None),
    };
    let distance = distance.or(template.corridor.profile_distance.map(|d| d.0));
    ohl_drawing::ProfileLines::parse(word, distance)
        .map(Some)
        .map_err(|e| format!("--profile-lines: {e} (--profile-distance)"))
}

/// `--profile-circuits`: the circuits counted for the side lines under
/// the lowest arm, each one of `line`'s.
pub fn profile_circuits(
    line: &ohl_line::Line,
    names: Option<&[String]>,
) -> Result<Option<Vec<String>>, String> {
    let Some(names) = names else {
        return Ok(None);
    };
    let known = ohl_drawing::side_lines::circuits(line);
    for n in names {
        if !known.iter().any(|(k, _)| k == n) {
            return Err(format!(
                "--profile-circuits: no circuit \"{n}\" (circuits: {})",
                known
                    .iter()
                    .map(|(k, _)| k.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(Some(names.to_vec()))
}

/// The sections as solved in still air for the side lines under the
/// lowest arm: of the case drawn (`drawn`) when it has no wind, else of
/// the first solved case without wind (none: every case has wind).
pub fn still_shapes(
    solved: &[(
        ohl_weather::WeatherCase,
        Vec<ohl_line::solve::SectionShape>,
        Vec<ohl_line::jumper::JumperShape>,
    )],
    drawn: usize,
) -> Option<&[ohl_line::solve::SectionShape]> {
    let wind: Vec<bool> = solved
        .iter()
        .map(|(c, _, _)| c.wind_pressure.si() != 0.0)
        .collect();
    ohl_drawing::side_lines::still_case(&wind, drawn).map(|k| solved[k].1.as_slice())
}

/// `ohl sheet-templates`: lists every template (source, name, page,
/// fields); with `out`, writes each as `.ohlsheet` (its images embedded)
/// into that folder.
pub fn list(project: Option<&Path>, plugins: &[PathBuf], out: Option<&Path>) -> Result<(), String> {
    let found = all(project, plugins);
    if let Some(dir) = out {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    for f in &found {
        match &f.template {
            Ok(t) => {
                let page = t.page().map_or("the export's".to_owned(), |p| {
                    format!("{} ({:.0} × {:.0} mm)", p.name, p.width, p.height)
                });
                let fields: Vec<String> = t
                    .fields
                    .iter()
                    .map(|x| format!("{}{}", x.key, if x.required { "*" } else { "" }))
                    .collect();
                println!(
                    "{:<10} {:<28} page {page}; fields: {}{}",
                    f.source,
                    f.name,
                    if fields.is_empty() {
                        "none".into()
                    } else {
                        fields.join(", ")
                    },
                    if t.description.is_empty() {
                        String::new()
                    } else {
                        format!(" — {}", t.description)
                    }
                );
                if let Some(dir) = out {
                    let file = dir.join(format!(
                        "{}.{EXTENSION}",
                        ohl_drawing::export::file_stem(&f.name.replace('/', "-"))
                    ));
                    ohl_files::write_whole(&file, t.embedded().as_bytes())
                        .map_err(|e| format!("{}: {e}", file.display()))?;
                }
            }
            Err(e) => println!("{:<10} {:<28} does not read: {e}", f.source, f.name),
        }
    }
    if out.is_some() {
        println!("(written, images embedded, * marks a required field)");
    } else {
        println!("(* marks a required field)");
    }
    Ok(())
}

/// The LiDAR points the sheets draw (`[lidar] profile` / `plan` and some
/// class chosen): read once from `--pointcloud` or `--lidar`, only the
/// classes drawn, within the corridor (else the line width) of the routes
/// drawn (`routes`; none: every one); the options with the class scheme's
/// names and colours (`--lidar-classes`, else the one stored with the
/// points, else ASPRS). Nothing is thinned here.
#[allow(clippy::type_complexity)]
pub fn sheet_lidar(
    line: &ohl_line::Line,
    mut options: ohl_drawing::Options,
    lidar: Option<&Path>,
    pointcloud: Option<&str>,
    scheme_file: Option<&Path>,
    routes: &[String],
) -> Result<(ohl_drawing::Options, Vec<([f64; 3], u8)>), String> {
    if !options.draws_lidar() {
        return Ok((options, Vec::new()));
    }
    let source: Box<dyn ohl_pointcloud::PointSource> = match (pointcloud, lidar) {
        (Some(spec), _) => ohl_pointcloud::of_spec::open_whole_read_only(spec)?,
        (None, Some(dir)) => Box::new(ohl_pointcloud::TileSource {
            tiles: ohl_lidar::tiles_in(dir).map_err(|e| e.to_string())?,
            scheme: None,
        }),
        (None, None) => {
            println!(
                "  warning: the sheet template draws LiDAR points: give --lidar or --pointcloud"
            );
            return Ok((options, Vec::new()));
        }
    };
    let scheme = match (scheme_file, source.class_scheme()) {
        (Some(p), _) => ohl_lidar::ClassScheme::load(p)?,
        (None, Some(text)) => ohl_lidar::ClassScheme::parse(&text)?,
        (None, None) => ohl_lidar::ClassScheme::asprs(),
    };
    options.class_names = scheme
        .classes
        .iter()
        .map(|c| (c.code, (c.name.clone(), c.rgb())))
        .collect();
    let classes = options.lidar_class_list();
    let width = options.lidar_half_width();
    let centrelines: Vec<Vec<[f64; 2]>> = line
        .alignment_views()
        .iter()
        .filter(|r| routes.is_empty() || routes.contains(&r.id))
        .map(|r| r.centreline(line).iter().map(|p| [p[0], p[1]]).collect())
        .collect();
    let corridor = ohl_lidar::Corridor::new(&centrelines, width);
    // Exit clause: ~1 min per 10⁸ points from LAZ; 30 min is far beyond.
    let budget = ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(1800));
    let mut points = Vec::new();
    let stats = source.visit(
        Some(&corridor),
        Some(&classes),
        &budget,
        &mut |x, y, z, c| points.push(([x, y, z], c)),
    )?;
    println!(
        "sheet LiDAR: {} — {} points of the classes {classes:?} within ±{width} m ({} decoded)",
        source.describe(),
        points.len(),
        stats.points_read
    );
    if let Some(n) = source.missing() {
        println!("  warning: {n}");
    }
    Ok((options, points))
}

/// The plan's backgrounds as the command line asks: `drawings` and
/// `photos` (none: the template's choice; an empty list: on, the
/// template's names else every one; names: those), `off` (neither,
/// whatever the template says), `dpi`.
pub struct BackgroundArgs<'a> {
    pub drawings: Option<&'a [String]>,
    pub photos: Option<&'a [String]>,
    pub off: bool,
    pub dpi: Option<f64>,
    /// The key map's drawings and orthophotos asked for.
    pub key_drawings: bool,
    pub key_photo: bool,
    /// The route or situation plans asked for: every drawing and the
    /// orthophotos read for them.
    pub plans: bool,
}

/// The project's drawings and orthophotos read for the plan.
#[derive(Default)]
pub struct PlanBackgrounds {
    /// The drawings: name, drawing.
    pub drawings: Vec<(String, ohl_background::Drawing)>,
    /// The key map's drawings (every one of the project): name, drawing.
    pub key_drawings: Vec<(String, ohl_background::Drawing)>,
    /// The route and situation plans' drawings (every one of the
    /// project): name, drawing.
    pub map_drawings: Vec<(String, ohl_background::Drawing)>,
    /// The orthophotos: their layers in words, where they are read.
    pub photo: Option<(String, std::sync::Arc<ohl_background::Mosaic>)>,
}

impl PlanBackgrounds {
    /// Gives route drawing `d` the backgrounds (the drawings within
    /// `options`' reach).
    pub fn apply(&self, d: &mut ohl_drawing::RouteDrawing, options: &ohl_drawing::Options) {
        for (name, drawing) in &self.drawings {
            d.add_background_drawing(name, drawing, options.background_half_width());
        }
        for (name, drawing) in &self.key_drawings {
            d.add_key_map_drawing(name, drawing);
        }
        // The plans': within 1 km of the line (the route plan's municipal
        // boundaries; the situation plans' parcels), points 5 cm apart.
        for (name, drawing) in &self.map_drawings {
            d.add_map_drawing(name, drawing, 1000.0, 0.05);
        }
        if let Some((name, source)) = &self.photo {
            d.set_photo(name, Some(source.clone()));
        }
    }

    /// Once everything is written: refused where the project file changed
    /// while the orthophotos were read from it.
    pub fn unchanged(&self) -> Result<(), String> {
        (self.photo.iter()).try_for_each(|(_, m)| m.unchanged().map_err(|e| e.to_string()))
    }
}

/// The options with the command line's background choices over the
/// template's, and the backgrounds they ask for read from project file
/// `file` (the line's, else `--backgrounds`). Nothing is read when none
/// is asked for.
///
/// Expected cost: the drawings read whole (≈ 0.1 s per 100 000 lines);
/// the orthophotos' tiles are read later, as each sheet needs them.
pub fn plan_backgrounds(
    options: ohl_drawing::Options,
    args: &BackgroundArgs<'_>,
    file: Option<&Path>,
) -> Result<(ohl_drawing::Options, PlanBackgrounds), String> {
    use ohl_drawing::template::Choice;
    let mut options = options;
    if let Some(dpi) = args.dpi {
        if !(10.0..=600.0).contains(&dpi) {
            return Err(format!(
                "--plan-background-dpi {dpi}: give 10 to 600 dots per inch"
            ));
        }
        options.background_dpi = Some(dpi);
    }
    if args.off {
        options.background_drawings = Some(false);
        options.background_photo = Some(false);
    }
    if args.key_drawings {
        options.key_map_drawings = Some(true);
    }
    if args.key_photo {
        options.key_map_photo = Some(true);
    }
    // Names given: the template's choice replaced.
    let named = |n: &[String]| Choice::Named(n.iter().map(|s| s.trim().to_owned()).collect());
    let mut template = (*options.template).clone();
    let mut changed = false;
    for (given, switch, choice) in [
        (
            args.drawings,
            &mut options.background_drawings,
            &mut template.plan_background.drawings,
        ),
        (
            args.photos,
            &mut options.background_photo,
            &mut template.plan_background.orthophoto,
        ),
    ] {
        match given {
            Some([]) => *switch = Some(true),
            Some(n) => {
                *switch = Some(true);
                *choice = named(n);
                changed = true;
            }
            None => {}
        }
    }
    if changed {
        options.template = std::sync::Arc::new(template);
    }
    let (drawings, photos) = (options.plan_drawings(), options.plan_photos());
    let (key_drawings, key_photo) = (options.key_map_drawings_on(), options.key_map_photo_on());
    let mut out = PlanBackgrounds::default();
    if !drawings.on() && !photos.on() && !key_drawings && !key_photo && !args.plans {
        return Ok((options, out));
    }
    let Some(file) = file.filter(|f| crate::project::is_project(f) && f.is_file()) else {
        println!(
            "  warning: plan backgrounds asked for, but no project file holds them (give \
             --backgrounds FILE.ohl)"
        );
        return Ok((options, out));
    };
    let store = ohl_background::Store::open_read_only(file).map_err(|e| e.to_string())?;
    if key_drawings {
        for info in store.drawings().map_err(|e| e.to_string())? {
            let d = store.drawing(&info.name).map_err(|e| e.to_string())?;
            out.key_drawings.push((info.name.clone(), d));
        }
        println!(
            "key map backgrounds: {} drawing(s) under the key map",
            out.key_drawings.len()
        );
    }
    if args.plans {
        for info in store.drawings().map_err(|e| e.to_string())? {
            let d = store.drawing(&info.name).map_err(|e| e.to_string())?;
            out.map_drawings.push((info.name.clone(), d));
        }
    }
    if drawings.on() {
        let infos = store.drawings().map_err(|e| e.to_string())?;
        for n in drawings.names().unwrap_or_default() {
            if !infos.iter().any(|i| &i.name == n) {
                println!("  warning: the project has no drawing \"{n}\"");
            }
        }
        for info in infos.iter().filter(|i| drawings.takes(&i.name)) {
            let d = store.drawing(&info.name).map_err(|e| e.to_string())?;
            out.drawings.push((info.name.clone(), d));
        }
        println!(
            "plan backgrounds: {} drawing(s) under the plan",
            out.drawings.len()
        );
    }
    if photos.on() || key_photo || args.plans {
        // The plan's layers as named; the key map's and the route and
        // situation plans' alone: the maps, when the project has any,
        // else every layer (2026-10-25, roadmap O16).
        let maps = store.map_layers().map_err(|e| e.to_string())?;
        let layers = if photos.on() {
            photos.names()
        } else if maps.is_empty() {
            None
        } else {
            Some(&maps[..])
        };
        match ohl_background::Mosaic::open_read_only(file, layers).map_err(|e| e.to_string())? {
            Some(m) => {
                let name = m.layers().join(", ");
                println!(
                    "plan backgrounds: orthophoto {name} ({} image(s)) under the plan",
                    m.images().len()
                );
                out.photo = Some((name, std::sync::Arc::new(m)));
            }
            None => println!("  warning: the project has no orthophoto of the layers asked for"),
        }
    }
    store.unchanged().map_err(|e| e.to_string())?;
    Ok((options, out))
}

/// The annotations drawn by hand on the sheets of project `file` (the
/// desktop application's Sheet preview places them; roadmap O26 item 1),
/// as the drawings read them, and the tables they place (item 2) and a
/// set's `appendix` takes (item 3), made from `line` as read, the
/// project's check reports, `ground` (none: the structures' heights above
/// their bases), the wire `library`, the parts library `parts` (or why
/// there is none), the `equipment` on the structures and
/// their highest points with it (`tops`); a line file has no annotations and no reports.
pub fn sheet_annotations(
    file: &Path,
    line: &ohl_line::Line,
    ground: Option<&ohl_terrain::Terrain>,
    (appendix, library, parts, equipment, tops): (
        &[String],
        &ohl_cables::Library,
        Result<&ohl_bom::parts::PartsLibrary, &str>,
        &ohl_bom::equipment::OfLine,
        &Tops,
    ),
) -> Result<
    (
        std::sync::Arc<Vec<ohl_drawing::annotation::SheetAnnotation>>,
        std::sync::Arc<ohl_drawing::inset::Tables>,
    ),
    String,
> {
    let project = crate::project::is_project(file) && file.is_file();
    let session = project
        .then(|| crate::project::open_read_only(file))
        .transpose()?;
    let list: Vec<ohl_drawing::annotation::SheetAnnotation> = session
        .iter()
        .flat_map(|s| s.sheet_annotations())
        .filter_map(|a| {
            serde_json::to_value(&a)
                .ok()
                .and_then(|v| serde_json::from_value(v).ok())
        })
        .collect();
    let keys = ohl_drawing::inset::sources_with(&list, appendix);
    let tables = if keys.is_empty() {
        Default::default()
    } else {
        let t = std::time::Instant::now();
        let made = ohl_reports::sheet_tables::tables(
            &keys,
            line,
            session.as_ref(),
            ground.map(|g| ohl_reports::Ground {
                terrain: g,
                words: "the ground of this run",
            }),
            Some(library),
            parts,
            (equipment, tops),
        );
        println!(
            "  tables on the sheets: {} source{} read ({:.0?})",
            keys.len(),
            if keys.len() == 1 { "" } else { "s" },
            t.elapsed()
        );
        made
    };
    Ok((std::sync::Arc::new(list), std::sync::Arc::new(tables)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_and_versions_parse() {
        let f = fields(
            None,
            &["project_no=P-1".into(), "remarks@2=see note".into()],
            &["A;2026-10-20;first issue;AB;CD".into()],
        )
        .unwrap();
        assert_eq!(f.values["project_no"], "P-1");
        assert_eq!(f.per_sheet["remarks"][&2], "see note");
        assert_eq!(f.revisions[0].checked, "CD");
        assert!(fields(None, &["nothing".into()], &[]).is_err());
        assert_eq!(
            parse_version("as built=existing").unwrap(),
            ("as built".into(), "existing".into(), "{name}".into())
        );
        assert_eq!(
            parse_version("other.ohl.json=other:{name} {voltage}")
                .unwrap()
                .2,
            "{name} {voltage}"
        );
        assert!(parse_version("=x").is_err());
        assert!(resolve("default", None, &[]).is_ok());
        assert!(
            resolve("no-such", None, &[])
                .unwrap_err()
                .contains("no-such")
        );
    }
}
