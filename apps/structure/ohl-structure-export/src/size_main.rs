// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-structure-size` — the member sizer of OHL-Structure (roadmap O49
//! stage 1, 2026-11-26; built, in active development, not approved yet)
//! on a structure file (`.ohls`): per member group the lightest section of
//! the section library in its family that passes the structure's code
//! check, the code's limits and the joint-fit limits, the forces solved
//! again until the choice settles, then a full run with the chosen
//! sections. Prints the proposal, one line per group; `-o` writes the
//! structure file with every change (or those of `--accept`) taken.
//!
//! `--create` (stage 2, 2026-11-28) works on a **level 2 outline**
//! (members without a section): a first section per member from its role
//! and length (the program's own starting rule), groups proposed for the
//! members without one, then the sizer from that start
//! ([`ohl_structure_link::outline_members`]). `-o` then writes the
//! structure with the created members (those of `--accept`); a group no
//! section passes for stays an outline member, said (exit status 2).
//!
//! `--to-level-4` (stage 4, 2026-12-09) goes on to level 4: the members
//! created (an outline) or sized, every joint laid out (Lay out joints'
//! defaults, as `ohl-structure-layout` takes them), then the loop — the
//! joints left not whole ask their host member a floor, the members sized
//! again, the joints laid out again — the best round written with `-o`
//! ([`ohl_structure_link::level_four`]).
//!
//! ```bash
//! ohl-structure-size outline.ohls --to-level-4 --loads loads.csv -o tower.ohls
//! ohl-structure-size tower.ohls --sections Sections --loads tower-loads.csv
//! ohl-structure-size tower.ohls --target 0.9 --split web -o tower-sized.ohls
//! ohl-structure-size outline.ohls --create --loads loads.csv -o tower.ohls
//! ```
//!
//! A tool of its own beside `ohl-structure-report`: the command line
//! (`ohl-cli`) is a core crate and never depends on the structure
//! application's crates.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use ohl_structure_link::outline_members::{self as outline, Family, Role};
use ohl_structure_link::sizing::{self, Settings, SizingInput};
use ohl_structure_loads::LoadTable;
use ohl_structures::LibraryItem as _;

/// Proposes the lightest passing section for each member group.
#[derive(Parser)]
#[command(name = "ohl-structure-size", version)]
struct Args {
    /// Structure file (.ohls), level 3 (members with sections); with
    /// --create a level 2 outline (members without a section).
    file: PathBuf,
    /// Section library files (.ohlsec) or folders, the only sections
    /// proposed; the first one giving an id wins (default: the `Sections`
    /// folder beside the file, if there is one).
    #[arg(long, num_args = 1..)]
    sections: Vec<PathBuf>,
    /// A load table (CSV, as the structure application writes it) instead
    /// of the file's own load cases evaluated without line values.
    #[arg(long)]
    loads: Option<PathBuf>,
    /// Size for this case only (default: every case of the table).
    #[arg(long)]
    case: Option<String>,
    /// The largest usage a chosen section may have (1: its capacity).
    #[arg(long, default_value_t = 1.0)]
    target: f64,
    /// Leave the joint-fit limits out (the leg taking its bolt, the length
    /// for the bolts): a chosen member may then not be connectable.
    #[arg(long)]
    no_joint_fit: bool,
    /// The most rounds of forces and choice (at least 2: one round cannot
    /// show a choice holds with its own forces).
    #[arg(long, default_value_t = sizing::DEFAULT_ROUNDS)]
    rounds: usize,
    /// Split this group: each member (with its mirror images) sized alone
    /// (repeatable).
    #[arg(long)]
    split: Vec<String>,
    /// Leave this group as it is (repeatable).
    #[arg(long)]
    keep: Vec<String>,
    /// How far a group goes back when its lighter choice makes the
    /// structure not solve: `bisection` (the default: half-way to the
    /// section that solved each time, a later round down to the section
    /// above the one that failed), `halving` (half-way, never lighter than
    /// the section taken back to) or `whole` (all the way at once, the rule
    /// until 2026-12-06).
    #[arg(
        long,
        default_value = "bisection",
        value_name = "bisection|halving|whole"
    )]
    take_back: String,
    /// Leave out the release: the groups taken back after a round are not
    /// tried at their lighter choice again (the rule until 2026-12-09).
    #[arg(long)]
    no_release: bool,
    /// Where the final run does not solve with the chosen sections, refuse
    /// (the rule until 2026-12-10; by default the groups not at the
    /// sections last solved go back to them until it solves, said).
    #[arg(long)]
    no_final_solved: bool,
    /// Print each group's joint-fit problems before and after, in words.
    #[arg(long)]
    problems: bool,
    /// Write the structure file with the changes taken here.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// With -o: take only these groups' changes (repeatable; default every
    /// change).
    #[arg(long, requires = "output")]
    accept: Vec<String>,
    /// Create the members of a level 2 outline: a first section for every
    /// member without one (from its role and length), groups proposed for
    /// the members without one, then the sizer from that start.
    #[arg(long)]
    create: bool,
    /// With --create: the first choice's largest slenderness L_k/r of a
    /// role, as `leg=100` (roles: leg, diagonal, horizontal, redundant;
    /// repeatable; defaults 100, 150, 150, 200 — the program's own).
    #[arg(long, requires = "create", value_name = "ROLE=VALUE")]
    start_slenderness: Vec<String>,
    /// With --create: the first choice's largest axial force as a share of
    /// A·f_y (the program's own starting value).
    #[arg(long, requires = "create", default_value_t = outline::START_STRESS)]
    start_stress: f64,
    /// With --create: propose no groups (each member without a group is
    /// sized alone).
    #[arg(long, requires = "create")]
    no_groups: bool,
    /// With --create: the longest piece of a proposed leg group, m (the
    /// shop's longest bar): a leg running on in line longer than it is
    /// spliced at a joint, from its lowest end up (default: none, a leg in
    /// line one group).
    #[arg(long, requires = "create", value_name = "METRES")]
    longest_piece: Option<f64>,
    /// With --create: the section family of a role, as
    /// `leg=equal_angle:s355` (a shape's name in files and a material's id;
    /// repeatable; default: the library's equal angles of its most used
    /// steel).
    #[arg(long, requires = "create", value_name = "ROLE=SHAPE:MATERIAL")]
    family: Vec<String>,
    /// With --create: size this group too although its section is given by
    /// hand (repeatable; default: sections given by hand are kept).
    #[arg(long, requires = "create")]
    replace: Vec<String>,
    /// With --create: where the first choice does not solve, start heavier
    /// only the groups of the members the solver names (the rule until
    /// 2026-12-09; by default also those meeting at the joints its
    /// buckling mode moves most).
    #[arg(long, requires = "create")]
    heavier_named_only: bool,
    /// With --create: where the first choice's buckling mode returns to a
    /// joint held in one line or one plane whose groups were already
    /// started heavier, go on with the tries up to the most (the rule until
    /// 2026-12-10; by default refused at once, the joints, the members
    /// holding them and their plane named).
    #[arg(long, requires = "create")]
    heavier_every_try: bool,
    /// Go on to level 4 (stage 4): the members created (an outline: the
    /// --create settings apply) or sized, every joint laid out, then the
    /// loop (the joints left not whole ask their host member wider legs,
    /// the members sized again, the joints laid out again); -o writes the
    /// best round (the most joints whole, then the least member steel).
    #[arg(long)]
    to_level_4: bool,
    /// With --to-level-4: the most rounds after the first layout.
    #[arg(long, requires = "to_level_4", default_value_t = ohl_structure_link::level_four::DEFAULT_ROUNDS)]
    loop_rounds: usize,
    /// With --to-level-4: the loop stops after this many rounds in a row
    /// that gain no joint whole (0: never, on to the most rounds — the rule
    /// until 2026-12-09).
    #[arg(long, requires = "to_level_4", default_value_t = ohl_structure_link::level_four::STOP_WITHOUT_GAIN)]
    stop_without_gain: usize,
    /// With --to-level-4: a floor asked only by a joint left for a reason
    /// wider legs can help (a bolt or an edge distance that does not fit, a
    /// clash, no room) and kept only where its joints laid out better
    /// (false: every joint left asks, every floor kept — the rule until
    /// 2026-12-10).
    #[arg(long, requires = "to_level_4", action = clap::ArgAction::Set, default_value_t = ohl_structure_link::level_four::FLOORS_WHERE_HELPS)]
    floors_where_helps: bool,
    /// With --to-level-4: Orient angles on each round's level 3 file before
    /// its layout, the rolls in the file replaced (false: the rolls as the
    /// file gives them — the rule until 2026-12-10).
    #[arg(long, requires = "to_level_4", action = clap::ArgAction::Set, default_value_t = ohl_structure_link::level_four::ORIENT)]
    orient_angles: bool,
    /// With --to-level-4: the time limit of the run, minutes (looked at
    /// between the steps; the best round so far kept).
    #[arg(long, requires = "to_level_4", default_value_t = 60)]
    time_limit: u64,
    /// With --to-level-4: bolt library files (.ohlb) or folders (default:
    /// the `Bolts` folder beside the file, else the program's).
    #[arg(long, num_args = 1.., requires = "to_level_4")]
    bolts: Vec<PathBuf>,
    /// With --to-level-4: the bolt diameter, mm, for the ends without bolts
    /// of their own (as `ohl-structure-layout`).
    #[arg(long, requires = "to_level_4", default_value_t = 16.0)]
    bolt_diameter: f64,
    /// With --to-level-4: how many threads Lay out joints plans joints on
    /// side by side (0: one per core of the machine; 1: one after another;
    /// as `ohl-structure-layout --threads`). The result is the same on any
    /// number.
    #[arg(long, requires = "to_level_4", default_value_t = 0)]
    threads: usize,
}

/// `role=value` split, the role known.
fn role_value(text: &str) -> Result<(Role, &str), String> {
    let (role, value) = text
        .split_once('=')
        .ok_or_else(|| format!("\"{text}\": expected role=value"))?;
    let role = Role::named(role.trim())
        .ok_or_else(|| format!("\"{role}\": no role (leg, diagonal, horizontal, redundant)"))?;
    Ok((role, value.trim()))
}

/// The settings of `--create` from the arguments.
fn create_settings(args: &Args, sizing: Settings) -> Result<outline::Settings, String> {
    let mut s = outline::Settings {
        sizing,
        start_stress: args.start_stress,
        propose_groups: !args.no_groups,
        longest_piece: args.longest_piece,
        replace: args.replace.clone(),
        heavier_named_only: args.heavier_named_only,
        heavier_every_try: args.heavier_every_try,
        ..outline::Settings::default()
    };
    for x in &args.start_slenderness {
        let (role, v) = role_value(x)?;
        s.start_slenderness[role.place()] = v
            .parse()
            .map_err(|_| format!("\"{x}\": the slenderness is not a number"))?;
    }
    for x in &args.family {
        let (role, v) = role_value(x)?;
        let (shape, material) = match v.split_once(':') {
            Some((a, b)) => (a, Some(b.to_owned())),
            None => (v, None),
        };
        s.families[role.place()] = Some(Family {
            shape: shape.to_owned(),
            material,
        });
    }
    Ok(s)
}

fn run(args: &Args) -> Result<bool, String> {
    let file = &args.file;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    // Joints and members written inline (`member = [{…}]`) as one table
    // each: the form every step finds them in (the same data).
    let text = ohl_structure_edit::edits::in_tables_form(&text);
    let dir = file.parent();
    let paths: Vec<PathBuf> = if args.sections.is_empty() {
        dir.map(|d| d.join("Sections"))
            .filter(|p| p.exists())
            .into_iter()
            .collect()
    } else {
        args.sections.clone()
    };
    let (library, left_out) = ohl_structure_export::load_sections(&paths)?;
    for id in left_out {
        eprintln!("note: section library: \"{id}\" given twice, the first one kept");
    }
    let (own, recipes) = ohl_structure_export::own_load_table(&text, &library)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let table = match &args.loads {
        Some(p) => {
            let mut table = std::fs::read_to_string(p)
                .map_err(|e| format!("{}: {e}", p.display()))
                .and_then(|t| {
                    LoadTable::from_csv(&t).map_err(|e| format!("{}: {e}", p.display()))
                })?;
            // A value of the table that is not the one the file's load cases
            // give was typed by hand: kept whatever sections are chosen (the
            // others on the members worked out again for them).
            let typed = table.overrides_over(&own);
            table.apply(&typed);
            table
        }
        None => own,
    };
    let cases = ohl_structure_link::cases_to_run(&table, &recipes, args.case.as_deref());
    if cases.is_empty() {
        return Err("no case in the load table".into());
    }
    let structure = ohl_structures::StructureType::parse(file, &text).map_err(|e| e.message)?;
    let settings = Settings {
        target: args.target,
        joint_fit: !args.no_joint_fit,
        rounds: args.rounds,
        split: args.split.clone(),
        keep: args.keep.clone(),
        take_back: sizing::TakeBack::named(&args.take_back).ok_or_else(|| {
            format!(
                "--take-back {}: \"halving\", \"bisection\" or \"whole\" expected",
                args.take_back
            )
        })?,
        room: Default::default(),
        release: !args.no_release,
        floors: Default::default(),
        final_solved: !args.no_final_solved,
    };
    if args.to_level_4 {
        ohl_structure_link::set_layout_threads(args.threads);
        let set = create_settings(args, settings)?;
        let (bolts, unread) = ohl_structure_export::load_bolts(&args.bolts, Some(file));
        for e in unread {
            eprintln!("note: bolt library: {e}");
        }
        let layout = ohl_structure_link::LayoutSettings {
            bolt: Some(ohl_structure_link::BoltArea::picked(
                None,
                args.bolt_diameter / 1000.0,
                None,
            )),
            ..Default::default()
        };
        let l4 = ohl_structure_link::level_four::Settings {
            create: set,
            rounds: args.loop_rounds,
            time_limit: std::time::Duration::from_secs(args.time_limit * 60),
            stop_without_gain: args.stop_without_gain,
            floors_where_helps: args.floors_where_helps,
            orient: args.orient_angles,
        };
        eprintln!(
            "… estimated: at most about {} of processor time with every round",
            ohl_structure_link::level_four::duration_words(
                ohl_structure_link::level_four::estimate(
                    &structure,
                    args.loop_rounds,
                    args.orient_angles
                )
            )
        );
        let r = ohl_structure_link::level_four::run(
            &ohl_structure_link::level_four::Input {
                structure: &structure,
                text: &text,
                dir,
                sections: &library,
                bolts: &bolts,
                table: &table,
                recipes: &recipes,
                cases: &cases,
                layout: &layout,
            },
            &l4,
            &ohl_core::budget::Budget::new(),
            &|step| eprintln!("… {step}"),
        )?;
        for line in ohl_structure_link::level_four::summary(&r) {
            println!("{line}");
        }
        if let Some(out) = &args.output {
            ohl_structure_edit::write_whole(out, r.text.as_bytes())
                .map_err(|e| format!("{}: {e}", out.display()))?;
            println!("→ {}", out.display());
        }
        return Ok(r.passes());
    }
    if args.create {
        let set = create_settings(args, settings)?;
        let c = outline::create(
            &outline::Input {
                structure: &structure,
                text: &text,
                dir,
                sections: &library,
                table: &table,
                recipes: &recipes,
                cases: &cases,
                settings: &set,
            },
            &ohl_core::budget::Budget::new(),
            &|step| eprintln!("… {step}"),
        )?;
        for line in outline::summary(&c) {
            println!("{line}");
        }
        if args.problems {
            for g in &c.sizing.groups {
                for p in &g.problems[1] {
                    println!("joint fit after: {} · {p}", g.group.name);
                }
            }
        }
        if let Some(out) = &args.output {
            let accepted: Vec<String> = if args.accept.is_empty() {
                c.takeable()
            } else {
                args.accept.clone()
            };
            let created = outline::apply(&text, &c, &accepted)?;
            ohl_structure_edit::write_whole(out, created.as_bytes())
                .map_err(|e| format!("{}: {e}", out.display()))?;
            println!("→ {}", out.display());
        }
        return Ok(c.left_bare() == 0 && c.sizing.over_target.is_empty());
    }
    let s = sizing::size_with(
        &SizingInput {
            structure: &structure,
            text: &text,
            dir,
            bolts: None,
            sections: &library,
            table: &table,
            recipes: &recipes,
            cases: &cases,
            extension: None,
            settings: &settings,
        },
        &ohl_core::budget::Budget::new(),
        &|step| eprintln!("… {step}"),
    )?;
    for line in sizing::summary(&s) {
        println!("{line}");
    }
    if args.problems {
        for g in &s.groups {
            for (when, list) in ["before", "after"].iter().zip(&g.problems) {
                for p in list {
                    println!("joint fit {when}: {} · {p}", g.group.name);
                }
            }
        }
    }
    if let Some(out) = &args.output {
        let accepted: Vec<String> = if args.accept.is_empty() {
            s.groups.iter().map(|g| g.group.name.clone()).collect()
        } else {
            args.accept.clone()
        };
        let sized = sizing::apply(&text, &s, &accepted)?;
        ohl_structure_edit::write_whole(out, sized.as_bytes())
            .map_err(|e| format!("{}: {e}", out.display()))?;
        println!("→ {}", out.display());
    }
    Ok(s.over_target.is_empty())
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        // A member above the target in the final run, or (--create) a
        // member left without a section: said, exit 2.
        Ok(false) => ExitCode::from(2),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
