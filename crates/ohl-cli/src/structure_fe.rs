// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl structures fe` and `ohl structures pole`: one structure model or
//! pole checked with the loads of a structure-loads CSV (`ohl line
//! --loads-csv`) or the model's own loads.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ohl_structures::LibraryItem;
use ohl_structures_fe::{Loads, Model, NodalLoad, Pole, PoleLoad};

use crate::verdict::{Verdict, left_out_words};

/// Arguments of `ohl structures fe`.
#[derive(clap::Args)]
pub struct FeArgs {
    /// Structure model: a structure type holding its members (.ohls) or a
    /// model file (.ohlfe).
    model: PathBuf,
    /// Structure loads (CSV of `ohl line --loads-csv`): the factored loads
    /// at the attachments, applied at the model's attachment nodes
    /// (default: the model's own [[load]]s).
    #[arg(long, requires = "structure")]
    loads: Option<PathBuf>,
    /// The structure whose loads to take from the CSV.
    #[arg(long)]
    structure: Option<String>,
    /// Load case to run, by name (repeatable; default: every case).
    #[arg(long)]
    case: Vec<String>,
    /// Strength factor on the capacities.
    #[arg(long, default_value_t = 1.0)]
    strength: f64,
    /// Factor on the members' self-weight (0: none).
    #[arg(long, default_value_t = 1.0)]
    weight_factor: f64,
    /// First order (no P-Delta), whatever the model says.
    #[arg(long)]
    linear: bool,
    /// Member capacities, whatever the model says: `asce10-97` (ASCE
    /// 10-97, the default), `sia263-2013` (SIA 263:2013, design values
    /// with γ_M: the bundled plugin sia263), `simple` (Euler buckling,
    /// gross yield: not a design code, unsafe compared with design codes)
    /// or a plugin's method `plugin:<plugin>/<method>`.
    #[arg(long)]
    capacity: Option<String>,
    /// What the tension-only members carry in compression, whatever the
    /// model says: `buckling` (up to their own buckling load, the default)
    /// or `none` (no compression: slack as soon as shortened; a joint
    /// held only by them when shortened is then free and the case refused,
    /// naming it).
    #[arg(long, value_name = "buckling|none")]
    tension_compression: Option<String>,
    /// Also check each redundant member for this percentage of the
    /// compression in the member it braces (1 to 2.5 % is common practice,
    /// ASCE 10-97 commentary C3.7.4), whatever the model says; 0: off.
    #[arg(long, value_name = "PERCENT")]
    redundant_force: Option<f64>,
    /// Also check every member (cables excepted, whatever its slope) for
    /// this vertical load at mid-length, alone ("1100 N": ASCE 10-97
    /// commentary C2.2), whatever the model says; 0: off.
    #[arg(long, value_name = "FORCE")]
    climbing_load: Option<String>,
    /// A plugin giving member capacities (its folder; its
    /// `member-capacity` export): `--capacity` names its method.
    #[arg(long, requires = "capacity")]
    capacity_plugin: Option<PathBuf>,
    /// Members printed per case, worst first.
    #[arg(long, default_value_t = 10)]
    top: usize,
    /// Write every member of every case as CSV.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Cross-section library (.ohlsec file or folder): a member's cross-section is
    /// looked up there first, then in the model's [[section]] tables.
    #[arg(long)]
    sections: Option<PathBuf>,
    /// Bolt library (.ohlb file or folder): the bolts the structure's
    /// connections name (`bolts = { bolt = "…" }`); default: the `Bolts`
    /// folder next to the structure file. The connections and their bolts
    /// go into the member check only when the structure file sets
    /// `joint_details = true` and is level 4 (every member end with its
    /// joint detail); otherwise the members are checked in the simple
    /// form and this library is not used — the output says which.
    #[arg(long)]
    bolts: Option<PathBuf>,
    /// Member wind: factored wind pressure, Pa, on the members whose
    /// cross-section comes from the cross-section library (their profiles' widths,
    /// the model's drag factor), added to every case.
    #[arg(long, default_value_t = 0.0)]
    wind: f64,
    /// Direction the member wind blows to, degrees from the structure's x
    /// axis (right of the line) towards y (ahead).
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    wind_dir: f64,
    /// The member wind's law on members inclined to the wind:
    /// `inclination` (default: the cross-section library's [wind]
    /// member_law, else the inclination factors of SIA 261 Tab. 74) or
    /// `sin2` (the cross-flow law sin²θ, for comparison only: not on the
    /// safe side).
    #[arg(long)]
    member_wind_law: Option<String>,
    /// The structure standing on its extension (by name): the
    /// extension's joints and members added, its leg extensions lowering
    /// their supports (a structure file only).
    #[arg(long)]
    extension: Option<String>,
    /// End releases from the joints' bolts (an option, off by default): a
    /// frame end with one bolt pinned, one with one row of bolts in one leg
    /// free out of that leg's plane. Each case is solved without it too,
    /// its effect printed and each member's usage the larger of the two
    /// (the forces are shared differently; neither solve lowers a usage).
    #[arg(long)]
    end_releases: bool,
    /// Bolt slip (an option, off by default): each bolted end slips by its
    /// hole clearance before its bolts bear (friction not counted). Each
    /// case is solved without it too, its effect printed and each member's
    /// usage the larger of the two (larger deflections; the forces shared
    /// differently, the members it relieves checked as without it).
    #[arg(long)]
    bolt_slip: bool,
}

/// Arguments of `ohl structures pole`.
#[derive(clap::Args)]
pub struct PoleArgs {
    /// Pole (.ohlp); none: the structure type's own pole (its `[pole]`
    /// table, or the `.ohlp` it names).
    pole: Option<PathBuf>,
    /// Structure type (.ohls): where the attachments are.
    #[arg(long = "type")]
    structure_type: PathBuf,
    /// Cross-section library (.ohlsec file or folder): a `[pole]`'s cross-section.
    #[arg(long)]
    sections: Option<PathBuf>,
    /// Structure loads (CSV of `ohl line --loads-csv`).
    #[arg(long)]
    loads: PathBuf,
    /// The structure whose loads to take.
    #[arg(long)]
    structure: String,
    /// Load case to run, by name (repeatable; default: every case).
    #[arg(long)]
    case: Vec<String>,
    /// Factored wind pressure on the pole, Pa.
    #[arg(long, default_value_t = 0.0)]
    wind_pressure: f64,
    /// Side the wind comes from, looking ahead: left or right.
    #[arg(long, default_value = "right")]
    wind_from: String,
    /// Strength factor on the capacity.
    #[arg(long, default_value_t = 1.0)]
    strength: f64,
    /// No P-Delta amplification.
    #[arg(long)]
    no_p_delta: bool,
}

/// What is said of a structure's equipment where a check has no load case to
/// take its wind and factors from; none: no equipment.
fn equipment_left_out(t: &ohl_structures::StructureType) -> Option<String> {
    let names: Vec<String> = (t.equipment.iter().enumerate())
        .map(|(k, e)| e.name(k))
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "NOT ON THE SAFE SIDE: the equipment on the structure ({}) is not in this check: it \
             has factored loads, not the load case that gives the equipment's wind, ice and \
             factors, so the structure can carry more than computed. Check it in the line (ohl \
             usage, OHL-Design) or in OHL-Structure, which take it in every load case",
            names.join(", ")
        )
    })
}

/// Splits one CSV record (fields may be quoted).
fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                chars.next();
                fields.last_mut().expect("one field").push('"');
            }
            ('"', _) => quoted = !quoted,
            (',', false) => fields.push(String::new()),
            (c, _) => fields.last_mut().expect("one field").push(c),
        }
    }
    fields
}

/// Factored loads of one structure by case: (point label, [transverse,
/// longitudinal, vertical down]), in file order (the wind on the structure
/// body, at no point, left out).
type CaseLoads = Vec<(String, Vec<(String, [f64; 3])>)>;

fn read_loads(path: &Path, structure: &str, cases: &[String]) -> Result<CaseLoads, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = text.lines();
    let header = csv_fields(lines.next().unwrap_or_default());
    let col = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("{}: no column {name}", path.display()))
    };
    let (c_case, c_structure, c_point) = (col("case")?, col("structure")?, col("point")?);
    let forces = [
        col("factored_transverse")?,
        col("factored_longitudinal")?,
        col("factored_vertical")?,
    ];
    let mut out: CaseLoads = Vec::new();
    let mut known = std::collections::BTreeSet::new();
    for (k, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let f = csv_fields(line);
        let get = |c: usize| f.get(c).map(String::as_str).unwrap_or_default();
        let bad = |what: &str| format!("{} line {}: {what}", path.display(), k + 2);
        known.insert(get(c_structure).to_owned());
        if get(c_structure) != structure {
            continue;
        }
        let case = get(c_case).to_owned();
        if !cases.is_empty() && !cases.iter().any(|c| ohl_weather::name_matches(c, &case)) {
            continue;
        }
        let point = get(c_point).to_owned();
        if point.is_empty() {
            continue;
        }
        let mut v = [0.0; 3];
        for (x, c) in v.iter_mut().zip(forces) {
            *x = get(c).parse().map_err(|_| bad("force"))?;
        }
        let pos = match out.iter().position(|(c, _)| *c == case) {
            Some(p) => p,
            None => {
                out.push((case, Vec::new()));
                out.len() - 1
            }
        };
        let list = &mut out[pos].1;
        match list.iter_mut().find(|(p, _)| *p == point) {
            Some((_, sum)) => {
                for (a, b) in sum.iter_mut().zip(v) {
                    *a += b;
                }
            }
            None => list.push((point, v)),
        }
    }
    if out.is_empty() {
        return Err(format!(
            "{}: no loads of structure {structure}{} (structures: {})",
            path.display(),
            if cases.is_empty() {
                String::new()
            } else {
                format!(" in cases {}", cases.join(", "))
            },
            known.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(out)
}

/// `ohl structures fe`.
///
/// Its [`Verdict`] (2026-12-29): a member over 100 % in a load case or by
/// the climbing load is not kept; members without a capacity or with part of
/// their check not done are not checked.
pub fn fe(args: &FeArgs) -> Result<Verdict, String> {
    let sections = match &args.sections {
        Some(p) => ohl_sections::SectionLibrary::load(p)?,
        None => ohl_sections::SectionLibrary::default(),
    };
    let (bolts, errors) = match &args.bolts {
        Some(p) => ohl_structures::bolts::BoltLibrary::load_all(std::slice::from_ref(p)),
        None => ohl_structures::bolts::BoltLibrary::beside(
            args.model.parent().unwrap_or(Path::new(".")),
        ),
    };
    if !errors.is_empty() {
        return Err(format!("bolt library: {}", errors.join("; ")));
    }
    let mut model = Model::load_with_bolts(
        &args.model,
        &sections,
        Some(&bolts),
        args.extension.as_deref(),
    )?;
    if args.linear {
        model.analysis.nonlinear = false;
    }
    if let Some(t) = &args.tension_compression {
        model.analysis.tension_compression = ohl_structures_fe::TensionCompression::parse(t)
            .map_err(|e| format!("--tension-compression: {e}"))?;
    }
    if let Some(r) = args.redundant_force {
        model.analysis.redundant_force = (r != 0.0).then_some(r / 100.0);
    }
    if let Some(c) = &args.climbing_load {
        let f: ohl_core::units::Force =
            c.parse().map_err(|e| format!("--climbing-load {c}: {e}"))?;
        model.analysis.climbing_load = (f.si() != 0.0).then_some(f.si());
    }
    if args.redundant_force.is_some() || args.climbing_load.is_some() {
        model.check()?;
    }
    model.analysis.end_releases = args.end_releases;
    model.analysis.bolt_slip = args.bolt_slip;
    ohl_structures_fe::joint_stiffness::apply(&mut model);
    if let Some(c) = &args.capacity
        && args.capacity_plugin.is_none()
    {
        // Asked for on the command line, whatever the model says — also
        // instead of a plugin's method the file names (a bundled plugin's
        // method by its old name, `sia263-2013`, or `plugin:<plugin>/<method>`).
        match ohl_structures_fe::model::PluginMethod::parse(c) {
            Some(p) => model.capacity_plugin = Some(p?),
            None => {
                model.analysis.capacity = ohl_structures_fe::CapacityMethod::parse(c)?;
                model.capacity_plugin = None;
            }
        }
    }
    // A `member-capacity` plugin (`--capacity-plugin`): its capacities
    // replace the design code's in the usage below; the design code's
    // plugin (by default the bundled asce10) still gives the solve's cap on
    // the tension-only members, as the core's ASCE 10-97 did before
    // 2026-11-18.
    // The member check by the plugin the file names
    // (`[analysis] capacity = "plugin:<plugin>/<method>"`): looked for in
    // `Plugins/` beside the file, then in the user's plugin folder; not
    // found: refused, the plugin named.
    let model = ohl_member_check::find(model, args.model.parent())?;
    // With end releases or bolt slip, the model without them, solved too
    // for the options' effect.
    let plain = model.joint_stiffness.is_some().then(|| {
        let mut m = model.clone();
        m.analysis.end_releases = false;
        m.analysis.bolt_slip = false;
        ohl_structures_fe::joint_stiffness::apply(&mut m);
        m
    });
    let plugin = match &args.capacity_plugin {
        None => None,
        Some(dir) => {
            let host = ohl_plugins::WasmHost::new().map_err(|e| e.to_string())?;
            let method = args.capacity.clone().unwrap_or_default();
            let methods = host
                .member_capacity_methods(dir)
                .map_err(|e| e.to_string())?;
            if !methods.iter().any(|m| m.name == method) {
                return Err(format!(
                    "{}: no member-capacity method \"{method}\" (it gives: {})",
                    dir.display(),
                    methods
                        .iter()
                        .map(|m| m.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            Some((host, dir.clone(), method))
        }
    };
    let weight = if model.analysis.self_weight {
        args.weight_factor
    } else {
        0.0
    };
    println!(
        "model {}: {} nodes, {} members, {:.1} kN of members{}; {}",
        if model.name.is_empty() {
            args.model.display().to_string()
        } else {
            model.name.clone()
        },
        model.nodes.len(),
        model.members.len(),
        model.steel_weight() / 1000.0,
        if model.weight() == model.steel_weight() {
            String::new()
        } else {
            format!(
                " ({:.1} kN with the dead-load factors)",
                model.weight() / 1000.0
            )
        },
        if model.analysis.nonlinear {
            "P-Delta"
        } else {
            "first order"
        }
    );
    // A bolt's strength that is not its grade's (2026-12-25), as in
    // OHL-Structure's results; once, it is the same in every case. (A model
    // file, `.ohlfe`, has no structure type to read it from.)
    if ohl_core::files::has_extension(
        &args.model,
        ohl_structures::structures::STRUCTURE_FILE_EXTENSION,
    ) {
        let text = std::fs::read_to_string(&args.model)
            .map_err(|e| format!("{}: {e}", args.model.display()))?;
        let t =
            ohl_structures::StructureType::parse(&args.model, &text).map_err(|e| e.to_string())?;
        for note in ohl_member_check::bolt_strengths::notes(&t, &model, &bolts) {
            println!("  {note}");
        }
        if let Some(note) = equipment_left_out(&t) {
            println!("  {note}");
        }
    }
    let a = args.wind_dir.to_radians();
    // Drag and shielding factors from the cross-section library's [wind] when
    // given; else the model's generic drag and no shielding (said).
    // --member-wind-law replaces the library's member law.
    let factors = match &args.member_wind_law {
        None => sections.wind.clone(),
        Some(law) => {
            let mut f = sections.wind.clone().unwrap_or_default();
            f.member_law = ohl_sections::MemberLaw::parse(law)
                .map_err(|e| format!("--member-wind-law: {e}"))?;
            Some(f)
        }
    };
    let member_wind = model.member_wind_with(
        args.wind,
        [a.cos(), a.sin(), 0.0],
        factors.as_ref(),
        ohl_member_check::load_values::wind(),
    );
    if args.wind != 0.0 {
        if !model.has_profiles() {
            return Err(
                "--wind: no member's cross-section comes from a cross-section library (give --sections)".into(),
            );
        }
        let total = member_wind.total();
        println!(
            "member wind {:.0} Pa to {:.0}°: {:.1} / {:.1} / {:.1} kN",
            args.wind,
            args.wind_dir,
            total[0] / 1000.0,
            total[1] / 1000.0,
            total[2] / 1000.0,
        );
        for n in &member_wind.notes {
            println!("  {n}");
        }
    }
    let spread = member_wind.member_forces();
    let wind = member_wind.loads;
    let runs: Vec<(String, Vec<NodalLoad>)> = match (&args.loads, &args.structure) {
        (Some(path), Some(structure)) => read_loads(path, structure, &args.case)?
            .into_iter()
            .map(|(case, at)| {
                let mut nodal = Vec::new();
                for (point, [t, l, v]) in at {
                    let at = model.point_load(&point, [t, l, -v]).ok_or_else(|| {
                        format!("{case}: the model has no node for point {point}")
                    })?;
                    if let Some(n) = &at.note {
                        println!("  {case}: {n}");
                    }
                    nodal.extend(at.loads);
                }
                Ok((case, nodal))
            })
            .collect::<Result<_, String>>()?,
        _ => {
            if model.loads.is_empty() && weight == 0.0 && wind.is_empty() {
                return Err("the model has no [[load]]; give --loads and --structure".into());
            }
            vec![("model".into(), model.loads.clone())]
        }
    };
    // The climbing check (alone, not a load case): a column of its own
    // when it is on.
    let climbing = ohl_structures_fe::check::climbing_check(&model);
    let mut climbing_of: Vec<Option<&ohl_structures_fe::check::Climbing>> =
        vec![None; model.members.len()];
    for c in &climbing {
        climbing_of[c.member] = Some(c);
    }
    let climbing_on = model.analysis.climbing_load.is_some();
    let mut csv = String::from(if climbing_on {
        "case,member,kind,section,axial_n,usage,governs,climbing\n"
    } else {
        "case,member,kind,section,axial_n,usage,governs\n"
    });
    // Every case solved first: a plugin's member check is one call with
    // all of them.
    let mut solved = Vec::new();
    let mut solved_plain: Vec<(
        ohl_structures_fe::Solution,
        Vec<ohl_structures_fe::MemberUsage>,
        std::time::Duration,
    )> = Vec::new();
    for (case, mut nodal) in runs {
        nodal.extend(wind.iter().copied());
        let started = std::time::Instant::now();
        let loads = Loads {
            nodal,
            self_weight: weight,
            member: spread.clone(),
            prescribed: Vec::new(),
        };
        let (s, usage) = ohl_structures_fe::analyse(
            &model,
            &loads,
            args.strength,
            &ohl_structures_fe::default_budget(),
        )
        .map_err(|e| format!("{case}: {}", ohl_structures_fe::refusal_text(&model, &e)))?;
        let took = started.elapsed();
        if let Some(p) = &plain {
            let started = std::time::Instant::now();
            let without = ohl_structures_fe::analyse(
                p,
                &loads,
                args.strength,
                &ohl_structures_fe::default_budget(),
            )
            .map_err(|e| {
                format!(
                    "{case} (without the joint options): {}",
                    ohl_structures_fe::refusal_text(p, &e)
                )
            })?;
            solved_plain.push((without.0, without.1, started.elapsed()));
        }
        solved.push((case, s, usage, took));
    }
    if let Some(p) = &plain {
        let cases: Vec<ohl_member_check::Solved> = solved
            .iter()
            .zip(&solved_plain)
            .map(|((case, _, _, _), (s, _, _))| ohl_member_check::Solved {
                name: case,
                strength: args.strength,
                self_weight: weight,
                solution: s,
                moved: None,
            })
            .collect();
        if let Some(c) = ohl_member_check::check(p, &cases).transpose()? {
            for (run, usage) in solved_plain.iter_mut().zip(c.usage) {
                run.1 = usage;
            }
        }
    }
    // A `member-capacity` plugin's capacities replace the code's below:
    // the code's plugin is not asked for the usage then.
    let by_plugin = if plugin.is_some() {
        None
    } else {
        let cases: Vec<ohl_member_check::Solved> = solved
            .iter()
            .map(|(case, s, _, _)| ohl_member_check::Solved {
                name: case,
                strength: args.strength,
                self_weight: weight,
                solution: s,
                moved: None,
            })
            .collect();
        ohl_member_check::check(&model, &cases).transpose()?
    };
    let plugin_notes = by_plugin.as_ref().map(|c| c.notes.clone());
    if let Some(c) = by_plugin {
        for (run, usage) in solved.iter_mut().zip(c.usage) {
            run.2 = usage;
        }
    }
    // Members over 100 %, and the lines that say something was not checked,
    // over the cases.
    let (mut broken, mut left_out) = (0, 0);
    for (n, (case, s, mut usage, took)) in solved.into_iter().enumerate() {
        if let Some((host, dir, method)) = &plugin {
            let given = plugin_capacities(host, dir, method, args.strength, &model, &s)
                .map_err(|e| format!("{case}: {e}"))?;
            usage = ohl_structures_fe::check::member_usage_with(
                &model,
                &s,
                args.strength,
                Some(&given),
            );
            // The solve without the joint options by the same capacities.
            if let (Some(p), Some(run)) = (&plain, solved_plain.get_mut(n)) {
                let given = plugin_capacities(host, dir, method, args.strength, p, &run.0)
                    .map_err(|e| format!("{case} (without the joint options): {e}"))?;
                run.1 = ohl_structures_fe::check::member_usage_with(
                    p,
                    &run.0,
                    args.strength,
                    Some(&given),
                );
            }
        }
        let (worst_node, worst_d) = s
            .displacements
            .iter()
            .enumerate()
            .map(|(k, d)| (k, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, 0.0));
        let reaction: [f64; 3] = s.reactions.iter().fold([0.0; 3], |a, r| {
            [a[0] + r.force[0], a[1] + r.force[1], a[2] + r.force[2]]
        });
        println!(
            "{case}: {} iterations in {:.1?}, largest displacement {:.1} mm at {}, \
             reactions {:.1} / {:.1} / {:.1} kN",
            s.iterations,
            took,
            worst_d * 1000.0,
            model.nodes[worst_node].id,
            reaction[0] / 1000.0,
            reaction[1] / 1000.0,
            reaction[2] / 1000.0
        );
        if let Some(note) = ohl_member_check::no_density_note(&model) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::dead_load_note(&model) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::stabilisation_note(&model, &s) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::tension_only_note(&model, &s) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::kept_active_note(&model, &s) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::convergence_note(&s) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::local_displacement_note(&model, &s) {
            println!("  {note}");
        }
        if let Some(note) = ohl_member_check::cut::cut_members_note(&model) {
            println!("  {note}");
        }
        if let Some(note) = ohl_member_check::angle_frames_note(&model) {
            println!("  {note}");
        }
        if let Some(note) = ohl_member_check::no_self_weight_note(&model) {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::eccentricity_note(&model, &s) {
            println!("  {note}");
        }
        if let Some(note) = model.joint_use.note() {
            println!("  {note}");
        }
        if let Some(note) = ohl_structures_fe::joint_stiffness_note(&model) {
            println!("  {note}");
        }
        // Each member's axial force as listed: that of the solve whose
        // usage governs it.
        let mut axial: Vec<f64> = s.members.iter().map(|m| m.axial).collect();
        if let Some((s0, u0, took0)) = solved_plain.get(n) {
            println!(
                "  {}",
                ohl_structures_fe::joint_stiffness::effect(
                    &model,
                    (&s, &usage, took),
                    (s0, u0, *took0)
                )
                .words()
            );
            // Each member's usage the larger of with and without the joint
            // options (2026-11-24): neither option lowers a usage.
            let mut without = 0;
            for u in &mut usage {
                if let Some(w) = u0.iter().find(|w| w.member == u.member)
                    && ohl_structures_fe::joint_stiffness::governs_without(u.usage, w.usage)
                {
                    *u = w.clone();
                    u.governs = format!("{} (without the joint options)", w.governs);
                    axial[u.member] = s0.members[u.member].axial;
                    without += 1;
                }
            }
            println!(
                "  joint options: each member's usage the larger of with and without them — {without} \
                 member(s) from the solve without them (said in what governs; their axial force \
                 in the CSV that solve's)"
            );
        }
        for note in &model.bolt_grade_notes {
            println!("  {note}");
        }
        match &plugin {
            None => println!(
                "  {}",
                plugin_notes
                    .as_ref()
                    .and_then(|v| v.get(n).cloned())
                    .unwrap_or_else(|| ohl_structures_fe::check::capacity_note(&model, &usage))
            ),
            Some((_, dir, method)) => println!(
                "  member capacities: method {method} of the plugin in {} (not checked by OpenOHL)",
                dir.display()
            ),
        }
        let mut sorted: Vec<&ohl_structures_fe::MemberUsage> =
            usage.iter().filter(|u| u.usage.is_some()).collect();
        sorted.sort_by(|a, b| b.usage.unwrap_or(0.0).total_cmp(&a.usage.unwrap_or(0.0)));
        let before = left_out;
        // Members without a result of the plugin's check: never passing,
        // said with how many (each is in the CSV).
        let unchecked: Vec<&str> = usage
            .iter()
            .filter(|u| u.usage.is_none() && u.governs.starts_with(ohl_member_check::NOT_CHECKED))
            .map(|u| model.members[u.member].id.as_str())
            .collect();
        if !unchecked.is_empty() {
            left_out += 1;
            println!(
                "  {}: {} member(s) without a result of the member check, so an overload there \
                 would not be found (each member's line says why): {}{}",
                ohl_member_check::NOT_CHECKED,
                unchecked.len(),
                unchecked[..unchecked.len().min(10)].join(", "),
                if unchecked.len() > 10 { ", …" } else { "" }
            );
        }
        // Members with part of their check not done or a limit of the code
        // exceeded, and members without a known capacity (2026-12-21:
        // before, only in the lines of the most used).
        let of = |pick: &dyn Fn(&ohl_structures_fe::MemberUsage) -> bool| {
            let ids: Vec<&str> = usage
                .iter()
                .filter(|u| pick(u))
                .map(|u| model.members[u.member].id.as_str())
                .collect();
            (!ids.is_empty()).then(|| {
                format!(
                    "{} member(s): {}{}",
                    ids.len(),
                    ids[..ids.len().min(10)].join(", "),
                    if ids.len() > 10 { ", …" } else { "" }
                )
            })
        };
        if let Some(w) = of(&|u| ohl_member_check::marked(&u.governs)) {
            left_out += 1;
            println!(
                "  NOT ON THE SAFE SIDE: part of their check not done or a limit of the code \
                 exceeded (what governs each says which): {w}"
            );
        }
        if let Some(w) = of(&|u| {
            u.usage.is_none()
                && u.governs != ohl_structures_fe::check::NOT_CHECKED
                && !u.governs.starts_with(ohl_member_check::NOT_CHECKED)
        }) {
            left_out += 1;
            println!("  NOT ON THE SAFE SIDE: no capacity known, not checked: {w}");
        }
        if sorted.is_empty() && left_out == before {
            left_out += 1;
            println!(
                "  {}: no member has a capacity, so an overload would not be found",
                ohl_member_check::NOT_CHECKED
            );
        }
        for u in sorted.iter().take(args.top) {
            let m = &model.members[u.member];
            println!(
                "  {:<12} {:>7.1} %  {:<6} {}",
                m.id,
                u.usage.unwrap_or(0.0) * 100.0,
                m.kind.as_str(),
                u.governs
            );
        }
        let over = sorted.iter().filter(|u| u.usage > Some(1.0)).count();
        broken += over;
        if over > 0 {
            println!("  {over} members over 100 %");
        }
        for u in &usage {
            let m = &model.members[u.member];
            let _ = write!(
                csv,
                "{},{},{},{},{:.1},{},{}",
                ohl_core::text::csv_field(&case),
                ohl_core::text::csv_field(&m.id),
                m.kind.as_str(),
                ohl_core::text::csv_field(&model.sections[m.section].id),
                axial[u.member],
                u.usage
                    .map_or(String::new(), |x| format!("{:.1}", x * 100.0)),
                ohl_core::text::csv_field(&u.governs)
            );
            if climbing_on {
                let _ = write!(
                    csv,
                    ",{}",
                    climbing_of[u.member]
                        .and_then(|c| c.usage)
                        .map_or(String::new(), |x| format!("{:.1}", x * 100.0))
                );
            }
            csv.push('\n');
        }
    }
    // The climbing check: its own list, apart from the load cases.
    if let Some(note) = ohl_structures_fe::check::climbing_note(&model, &climbing) {
        println!("climbing: {note}");
        let over = |c: &&ohl_structures_fe::check::Climbing| {
            c.usage.is_some_and(|u| {
                ohl_structures_fe::check::classify_usage(u)
                    == ohl_structures_fe::check::UsageClass::Over
            })
        };
        broken += climbing.iter().filter(over).count();
        left_out += usize::from(climbing.iter().any(|c| c.usage.is_none()));
        let mut worst: Vec<&ohl_structures_fe::check::Climbing> = climbing.iter().collect();
        worst.sort_by(|a, b| {
            ohl_structures_fe::check::usage_order(
                b.usage.unwrap_or(f64::NAN),
                a.usage.unwrap_or(f64::NAN),
            )
        });
        for c in worst.iter().take(args.top) {
            println!(
                "  {:<12} {:>7}  {}",
                model.members[c.member].id,
                c.usage
                    .map_or("—".to_owned(), |u| format!("{:.1} %", u * 100.0)),
                c.words
            );
        }
    }
    if let Some(out) = &args.csv {
        std::fs::write(out, csv).map_err(|e| format!("{}: {e}", out.display()))?;
        println!("written to {}", out.display());
    }
    println!(
        "{}{}",
        match broken {
            0 => "no member over 100 %".to_owned(),
            n => format!("NOT KEPT: {n} time(s) a member over 100 %"),
        },
        left_out_words(left_out)
    );
    Ok(Verdict::of(broken, left_out))
}

/// The capacities of `model`'s members in solution `s` by `method` of the
/// plugin in `dir` (its `member-capacity` export), one per member.
fn plugin_capacities(
    host: &ohl_plugins::WasmHost,
    dir: &Path,
    method: &str,
    strength: f64,
    model: &Model,
    s: &ohl_structures_fe::Solution,
) -> Result<Vec<ohl_structures_fe::capacity::Capacity>, String> {
    let inputs: Vec<ohl_plugins::MemberInput> =
        ohl_structures_fe::capacity::capacity_inputs(model, s)
            .into_iter()
            .map(|c| ohl_plugins::MemberInput {
                id: c.id,
                kind: c.kind,
                shape: c.shape,
                dimensions: c.dimensions,
                area: c.area,
                iy: c.iy,
                iz: c.iz,
                iv: c.iv,
                wy: c.wy,
                wz: c.wz,
                e: c.e,
                fy: c.fy,
                fu: c.fu,
                length: c.length,
                k: c.k,
                lk: c.lk,
                design: c.design,
                axial: c.axial,
                moments: c.moments.to_vec(),
                partner_axial: c.partner_axial,
            })
            .collect();
    let results = host
        .member_capacities(dir, method, strength, &inputs)
        .map_err(|e| e.to_string())?;
    Ok(results
        .into_iter()
        .map(|r| ohl_structures_fe::capacity::Capacity {
            compression: r.compression.map(|c| (c, r.compression_governs.clone())),
            tension: r.tension.map(|t| (t, r.tension_governs.clone())),
            kl_r: None,
            compression_assumed: r.notes.clone(),
            tension_assumed: r.notes,
            limit: None,
            joints: Vec::new(),
        })
        .collect())
}

/// `ohl structures pole`. Its [`Verdict`] (2026-12-29): a load case over
/// 100 % is not kept; one whose check says it was not all done is not
/// checked.
pub fn pole(args: &PoleArgs) -> Result<Verdict, String> {
    let text = std::fs::read_to_string(&args.structure_type)
        .map_err(|e| format!("{}: {e}", args.structure_type.display()))?;
    let t = ohl_structures::StructureType::parse(&args.structure_type, &text)
        .map_err(|e| e.to_string())?;
    let pole = match &args.pole {
        Some(p) => Pole::load(p)?.with_wind_values(ohl_member_check::load_values::wind()),
        None => {
            let sections = match &args.sections {
                Some(p) => ohl_sections::SectionLibrary::load(p)?,
                None => ohl_sections::SectionLibrary::default(),
            };
            let dir = args
                .structure_type
                .parent()
                .unwrap_or(Path::new("."))
                .to_path_buf();
            ohl_structures_fe::pole::structure_pole(
                &t,
                &dir,
                &sections,
                ohl_member_check::load_values::wind(),
            )
            .ok_or_else(|| format!("type {} has no pole: give a .ohlp file", t.id))??
        }
    };
    if let Some(note) = equipment_left_out(&t) {
        println!("{note}");
    }
    let side = match args.wind_from.as_str() {
        "right" => -1.0,
        "left" => 1.0,
        other => return Err(format!("--wind-from {other}: write left or right")),
    };
    let wind = [side * args.wind_pressure, 0.0];
    println!(
        "pole {}: {:.1} m above ground, diameter {:.0} → {:.0} mm",
        pole.id,
        pole.height(),
        pole.ground_diameter * 1000.0,
        pole.top_diameter * 1000.0
    );
    let mut by_case: Vec<(String, Vec<PoleLoad>)> = Vec::new();
    for (case, at) in read_loads(&args.loads, &args.structure, &args.case)? {
        let mut loads = Vec::new();
        for (label, [tr, lo, ve]) in at {
            let point = t
                .load_local(&label, None)
                .ok_or_else(|| format!("type {} has no point {label}", t.id))?;
            loads.push(PoleLoad {
                point,
                force: [tr, lo, -ve],
                moment: [0.0; 3],
            });
        }
        by_case.push((case, loads));
    }
    // Its shaft by its design code's plugin where one checks it, with the
    // structure's parameter file for it: asked once with every load case.
    let code = ohl_member_check::pole::find(&pole, args.structure_type.parent());
    let cases: Vec<ohl_structures_fe::PoleLoading> = by_case
        .iter()
        .map(|(name, loads)| ohl_structures_fe::PoleLoading {
            name,
            loads,
            wind,
            strength: args.strength,
            self_weight: 1.0,
            lean: [0.0; 2],
        })
        .collect();
    let checked = ohl_loads::pole::check_loadings(
        &pole,
        &cases,
        !args.no_p_delta,
        &code,
        &ohl_structures_fe::default_budget(),
    );
    let (mut broken, mut left_out) = (0, 0);
    for ((case, _), c) in by_case.iter().zip(checked) {
        let c = c?;
        // (No number is over too.)
        broken += usize::from(c.usage.is_nan() || c.usage > 1.0);
        left_out += ohl_clearance::not_checked::left_out(std::slice::from_ref(&c.governs));
        println!(
            "{case}: {:.1} %  {}; ground line {:.1} kN m (wind on the pole {:.1})",
            c.usage * 100.0,
            c.governs,
            c.ground_moment / 1000.0,
            c.wind_moment / 1000.0
        );
    }
    println!(
        "{}{}",
        match broken {
            0 => "no load case over 100 %".to_owned(),
            n => format!("NOT KEPT: {n} load case(s) over 100 %"),
        },
        left_out_words(left_out)
    );
    Ok(Verdict::of(broken, left_out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_csv_is_read_per_case_and_attachment() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-fe-cli-{}", std::process::id())),
        );
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("loads.csv");
        std::fs::write(
            &path,
            "case,structure,point,label,sets,x,y,z,transverse,longitudinal,vertical,\
             factored_transverse,factored_longitudinal,factored_vertical\n\
             wind,T2,A1-1,\"a, b\",1,0,0,0,1,2,3,10,20,30\n\
             wind,T2,A1-1,,1,0,0,0,1,2,3,1,2,3\n\
             wind,T2,,wind on the structure,,0,0,0,1,2,3,7,7,7\n\
             wind,T3,A1-1,,1,0,0,0,1,2,3,5,5,5\n\
             ice,T2,A1-2,,3001,0,0,0,1,2,3,4,5,6\n",
        )
        .unwrap();
        let r = read_loads(&path, "T2", &[]).unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].0, "wind");
        assert_eq!(r[0].1, vec![("A1-1".to_owned(), [11.0, 22.0, 33.0])]);
        assert_eq!(r[1].1, vec![("A1-2".to_owned(), [4.0, 5.0, 6.0])]);
        assert_eq!(read_loads(&path, "T2", &["ice".into()]).unwrap().len(), 1);
        let e = read_loads(&path, "T9", &[]).unwrap_err();
        assert!(e.contains("T2, T3"), "{e}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
