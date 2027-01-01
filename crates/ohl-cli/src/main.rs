// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl` — the OpenOHL command-line interface.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use ohl_core::units::UnitSystem;

use crate::verdict::Verdict;

mod analysis_run;
mod bench_branch_page;
mod bench_branch_rights;
mod bench_route_merge;
mod bench_util;
mod chosen;
mod clearance_run;
mod code_run;
mod cost_run;
#[cfg(test)]
mod csv_limits;
mod electrical_run;
mod feet_run;
mod flexible_run;
mod ground;
mod height_run;
mod ice_shedding_run;
mod internal_run;
mod io_run;
mod lightning_run;
mod links_run;
mod local;
mod made_cases_run;
mod network_background_run;
mod network_bench;
mod network_bench_library;
mod network_bench_model;
mod network_bench_rights;
mod network_bench_scale;
mod network_bench_scoped;
mod network_bench_versions;
mod network_bench_ws;
mod network_library_run;
mod network_offline_run;
mod network_rights_run;
mod network_run;
mod output;
mod parts_run;
mod pointcloud_dedup;
mod project;
mod reference_run;
mod report_run;
mod rule_stretches;
mod safety_run;
mod sagtension_job;
mod sheet_run;
mod solved;
mod staking_run;
mod stringing_run;
mod strings_run;
mod structure_app_run;
mod structure_fe;
mod surface;
mod synth_run;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
mod tensions_run;
mod thermal_run;
mod verdict;
mod versions;
mod wires;
mod zones_run;

#[derive(Parser)]
#[command(
    name = "ohl",
    version,
    about = "OpenOHL — open-source overhead line design (OHL-Design, OHL-Structure, ohl)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// The most jumper cut lengths kept between weather cases (O17, item
    /// 14's question 30): about twice the line's jumpers are kept, never
    /// more than this (default 1 000 000, about 70 MB at most); the least
    /// recently used dropped when full. Changes the time only, never the
    /// results.
    #[arg(long, global = true, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    jumper_cuts_kept: Option<u64>,
    /// The file the jumpers' cut lengths are kept in between runs, so that
    /// a line solved again does not cut its jumpers to their sags again
    /// (default: `jumper-cuts.bin` in OpenOHL's folder in the system's
    /// cache folder, or the one `OHL_JUMPER_CUTS_FILE` names); "off": none.
    /// Changes the time only, never the results; the file may be deleted.
    #[arg(long, global = true, value_name = "FILE")]
    jumper_cuts_file: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Print version and build information.
    Info,
    /// Run validation cases and report against their reference results.
    Validate {
        /// Case file or directory of case files.
        #[arg(default_value = "benchmarks")]
        path: PathBuf,
        /// Also write the report as Markdown to this file.
        #[arg(long)]
        report: Option<PathBuf>,
        /// List the calculations available to validation cases and exit.
        #[arg(long)]
        list: bool,
    },
    /// Sag-tension of a tension section from a TOML job file.
    Sagtension {
        /// Job file (see examples/sagtension/).
        job: PathBuf,
        /// Units used in the report.
        #[arg(long, value_enum, default_value = "metric")]
        units: Units,
        /// Write the stringing chart as CSV (SI units) to this file.
        #[arg(long)]
        csv: Option<PathBuf>,
    },
    /// Solve a line model (.ohl.json) in 3D for one weather state; with
    /// clearance rules (`--rules`, `--clearance`) check its wires by them.
    /// Exit status 0: solved, every rule checked and kept; 1: clearances
    /// below a rule; 2: an error; 3: none below, but not all checked.
    Line(Box<LineArgs>),
    /// Bill of materials of a line, priced with a cost file (.ohlcost).
    Bom(Box<cost_run::BomArgs>),
    /// Bill of parts of a line from a parts library (.ohlparts): per part
    /// over the line, a route or chosen structures, each row traceable to
    /// its structure, type or insulator assembly; CSV and an exchange file
    /// (JSON).
    Parts(Box<parts_run::PartsArgs>),
    /// Optimum structure spotting along a route: the least-cost structures
    /// (types, extensions, positions) keeping the ground clearance.
    Spot(Box<cost_run::SpotArgs>),
    /// Staking table: every structure's station, offset, line angle,
    /// spans, coordinates, ground and bearing, and the feet of the typed
    /// structures, for setting them out on site; asked, the points set out
    /// (hubs, reference stakes, guy anchors), the legs and guys to the
    /// ground with the extension to choose, a sheet per structure.
    Staking(Box<staking_run::StakingArgs>),
    /// Stringing chart of chosen sections over a range of temperatures
    /// (initial in the blocks as the section window's Sagging panel, or
    /// initial and final as the line is solved): per span the sag, the
    /// horizontal tension, the catenary constant and the return times of
    /// two numbers of waves, each section's ruling span; or with --pull
    /// the clipping offsets of one pull through consecutive sections. Text,
    /// CSV and a printable HTML page.
    Stringing(Box<stringing_run::StringingArgs>),
    /// Reports of a line as documents: the line summary (statistics,
    /// structures, the spans' attachment, mid and low points in one
    /// weather case with the ground under them, the sections with their
    /// sagging data and wire lengths, the circuits), the criteria report,
    /// the structure heights flagged above a limit, the clearance reports,
    /// the wind and weight spans, the departure angles and the blowout, the
    /// usage of wires, strings and structures, or the alignment points; a
    /// printable HTML page, CSV, KML and zipped shapefiles.
    Report(Box<report_run::ReportArgs>),
    /// Plan and profile drawings and profile exports of a solved line:
    /// SVG, DXF, PDF, PNG sheets and the profile as CSV or XML, for a
    /// station range at chosen scales; the route, situation and phase
    /// plans (--plans); a plan set's drawings in one go (--set, one PDF
    /// with --set-pdf). Takes every option of `ohl line`.
    Drawing(Box<DrawingArgs>),
    /// The sheet templates the drawings may use: built in, the project's,
    /// the library folder's (libraries/sheet-templates) and the plugins'
    /// (name, source, page, fields); with --out, written as .ohlsheet
    /// files, their images embedded.
    SheetTemplates {
        /// A project file (.ohl): its own templates too.
        #[arg(long)]
        project: Option<PathBuf>,
        /// A plugin directory giving templates (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
        /// Write them into this folder.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Structure and insulator libraries; structure analysis (finite
    /// elements, poles); a structure's results from OHL-Structure
    /// (`analyse`, `report`: its headless tool, a program of its own).
    #[command(alias = "structure")]
    Structures {
        #[command(subcommand)]
        command: StructuresCommand,
    },
    /// Vertical or radial clearances to the ground and LiDAR classes in
    /// the wind, by a rule file: the check of the desktop clearance
    /// windows. Exit status 0: all checked, no violation; 1: violations;
    /// 2: an error; 3: no violation found, but not all checked.
    Zones(Box<zones_run::ZonesArgs>),
    /// Safety volumes for work near the line: the space within a distance
    /// (by voltage) of the wires in every position of the weather cases
    /// (blowouts, wind steps, swing arc), one closed mesh per wire or
    /// circuit, written as georeferenced DXF (+ .prj), IFC4 and KML/KMZ.
    SafetyVolume(Box<safety_run::SafetyArgs>),
    /// The wire tension check: every span of every wire in each weather
    /// case of the `[[tension_rule]]` tables of a rule file — tension
    /// (maximum at the most tensioned support, or horizontal), allowed
    /// (factor × RTS), usage, pass or fail. Exit status 0: all checked and
    /// within; 1: some above; 2: an error; 3: none above, but not all
    /// checked.
    Tensions(Box<tensions_run::TensionsArgs>),
    /// The lightning shielding check: per phase and span, in each weather
    /// case of the `[[lightning_rule]]` tables of a rule file, whether the
    /// shielding wires cover it — by a fixed shielding angle or the
    /// rolling sphere (electrogeometric model), in cross-sections square
    /// to the span: the length exposed, where it is worst, the margin.
    /// Exit status 0: every phase checked and covered; 1: some exposed;
    /// 2: an error; 3: none exposed, but not all checked.
    Lightning(Box<lightning_run::LightningArgs>),
    /// The conductor jump when the ice drops (ice shedding): per iced
    /// weather case of the `[[ice_shedding_rule]]` tables of a rule file,
    /// each span of the wires named jumps, by the rule's rebound factor × its
    /// static rise (iced to bare) or followed over time (`method =
    /// "dynamic"`), against each other wire of its span: the clearance before
    /// and after, the required.
    /// Exit status 0: every clearance checked and kept; 1: some not; 2: an
    /// error; 3: none too small, but not all checked.
    IceShedding(Box<ice_shedding_run::IceSheddingArgs>),
    /// The string check: every string in each weather case of the
    /// `[[string_rule]]` tables of a rule file — its load against its own
    /// maximum load, its swing against its own and the rule's limits, the
    /// suspension strings' uplift (going slack). Exit status 0: all
    /// checked and within; 1: some beyond; 2: an error; 3: none beyond, but
    /// not all checked.
    Strings(Box<strings_run::StringsArgs>),
    /// The internal clearances: at every structure with a body (levels 2
    /// and 3), the conductors near it, its jumpers and its strings' wire
    /// points as solved in each weather case of the `[[internal_rule]]`
    /// tables of a rule file, against every member of the body (to the
    /// members' surfaces where their profiles are known). Exit status 0:
    /// all checked and kept; 1: some too near; 2: an error; 3: none too
    /// near, but not all checked.
    Internal(Box<internal_run::InternalArgs>),
    /// Galloping ellipses and blowout against the right of way. Exit status
    /// 0: all checked and kept; 1: a pair below the required clearance or a
    /// wire beyond the right of way; 2: an error; 3: none, but not all
    /// checked. (Before 2026-12-28 0 with findings as well, and 1 for an
    /// error.)
    Clearance {
        #[command(subcommand)]
        command: analysis_run::ClearanceCommand,
    },
    /// LiDAR point clouds (LAS / LAZ).
    Lidar {
        #[command(subcommand)]
        command: LidarCommand,
    },
    /// Project file (.ohl): import/export, commands, undo, log, users,
    /// revisions, branches, merges, reviews.
    Project {
        #[command(subcommand)]
        command: project::ProjectCommand,
    },
    /// Coordinate systems: describe, transform points or a whole line.
    Crs {
        #[command(subcommand)]
        command: CrsCommand,
    },
    /// Point clouds stored in a project file.
    Pointcloud {
        #[command(subcommand)]
        command: PointcloudCommand,
    },
    /// File formats for import and export (built-in and from plugins).
    Formats {
        /// File-format plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
    },
    /// Read a file into a line file (.ohl.json).
    Import {
        /// File to read.
        file: PathBuf,
        /// Format id (default: from the file extension; see ohl formats).
        #[arg(long)]
        format: Option<String>,
        /// Line to update (e.g. structure positions into an existing line).
        #[arg(long)]
        into: Option<PathBuf>,
        /// Output line file.
        #[arg(long)]
        out: PathBuf,
        /// Format option KEY=VALUE (repeatable).
        #[arg(long = "option")]
        options: Vec<String>,
        /// File-format plugin directory (repeatable).
        #[arg(long)]
        plugin: Vec<PathBuf>,
    },
    /// Terrain surfaces (TINs) kept in a project file.
    Surface {
        #[command(subcommand)]
        command: surface::SurfaceCommand,
    },
    /// Thermal ratings: ampacity, conductor temperature, transient, and
    /// the clearance-limited temperature of a line (IEEE 738, CIGRE TB 601
    /// / TB 207).
    Thermal {
        #[command(subcommand)]
        command: thermal_run::ThermalCommand,
    },
    /// Electrical calculations: line parameters (series impedance with
    /// earth return, capacitance, sequence values) from the line as
    /// modelled.
    Electrical {
        #[command(subcommand)]
        command: electrical_run::ElectricalCommand,
    },
    /// Design codes (plugins): weather and load cases from a parameter
    /// file.
    Code {
        #[command(subcommand)]
        command: code_run::CodeCommand,
    },
    /// Inspect plugins.
    Plugin {
        #[command(subcommand)]
        command: PluginCommand,
    },
    /// The synthetic country (invented lines of the target size) to
    /// measure the session and the server on.
    Synth {
        #[command(subcommand)]
        command: synth_run::SynthCommand,
    },
    /// A country server's database (PostgreSQL with PostGIS, pre-alpha):
    /// project files imported into the network, one model exported as a
    /// project file, the models listed, the store measured.
    Network {
        #[command(subcommand)]
        command: network_run::NetworkCommand,
    },
    /// Host a project for several users (server mode, pre-alpha): prints the
    /// invitation to give them; runs until stopped (Ctrl+C: every edit is
    /// already in the project file).
    Serve {
        /// Project file (.ohl).
        project: PathBuf,
        /// Address and port to listen on (UDP: QUIC).
        #[arg(long, default_value = "0.0.0.0:4433")]
        bind: std::net::SocketAddr,
        /// Host name or address in the invitation (default: this
        /// computer's address on the local network).
        #[arg(long)]
        advertise: Option<String>,
        /// Secret of the general invitation (default: a random one; give
        /// one to keep the general invitation across restarts). Only the
        /// general access code is made from it: anybody holding that
        /// invitation can guess a short one, so it never protects the
        /// users' personal invitations.
        #[arg(long)]
        code: Option<String>,
        /// File keeping the key of the personal invitations (made with a
        /// random key when missing, readable by its owner only; keep it
        /// private, never next to a shared project). Default: with --code,
        /// PROJECT.server-key beside the project; else a random key for
        /// this run. The server's certificate, which every invitation
        /// names, is kept beside it (FILE.tls).
        #[arg(long, value_name = "FILE")]
        keys: Option<PathBuf>,
        /// Role of users the project does not know: viewer, designer, or
        /// none (refused).
        #[arg(long, default_value = "viewer")]
        newcomers: String,
        /// Stop after this many seconds (default: run until stopped).
        #[arg(long)]
        seconds: Option<u64>,
        /// Print the personal invitation of this user of the project
        /// (repeatable): users the project knows join only with theirs.
        #[arg(long)]
        invite: Vec<String>,
        /// Also serve the web client on this TCP port (same address as
        /// --bind): browsers join with a link. HTTPS with the server's
        /// self-signed certificate: browsers warn once; compare the
        /// fingerprint printed here before accepting it. The access code
        /// is in the link: hand it out like an invitation.
        #[arg(long, value_name = "PORT")]
        web: Option<u16>,
        /// Connections at once (more wait for a free one).
        #[arg(long, default_value_t = ohl_server::server::MAX_QUIC)]
        max_connections: usize,
        /// Connections of one address not joined yet, this computer's too
        /// (behind a reverse proxy every user comes from it: raise this).
        #[arg(long, default_value_t = ohl_server::server::MAX_PENDING)]
        max_per_address: usize,
    },
}

/// Arguments of `ohl line`.
#[derive(clap::Args, Clone)]
struct LineArgs {
    /// Line file (.ohl.json) or project file (.ohl).
    file: PathBuf,
    /// Wire library: .ohlw file or directory (default: a project's own,
    /// else the shipped libraries/cables, in the current folder or next to
    /// the program).
    #[arg(long)]
    library: Option<PathBuf>,
    /// Structure type directory (.ohls structure files), for typed structures
    /// (default: a project's own, else the `Structures` folder next to the
    /// line or project file).
    #[arg(long)]
    structures: Option<PathBuf>,
    /// Cross-section library (.ohlsec file or folder) the structure models'
    /// members refer to (default: a project's own, else the `Sections`
    /// folder next to the line or project file, if there is one).
    #[arg(long)]
    sections: Option<PathBuf>,
    /// Insulator assembly library directory (.ohli) (default: a project's
    /// own, else the shipped libraries/insulators).
    #[arg(long)]
    insulators: Option<PathBuf>,
    /// Wire temperature, °C.
    #[arg(long, default_value_t = 15.0)]
    temperature: f64,
    /// Wind pressure on the wires, Pa (perpendicular to each span).
    #[arg(long, default_value_t = 0.0)]
    wind_pressure: f64,
    /// Side the wind comes from, looking ahead along the line: left or
    /// right.
    #[arg(long, default_value = "right")]
    wind_from: String,
    /// Radial ice thickness, mm.
    #[arg(long, default_value_t = 0.0)]
    ice_thickness: f64,
    /// Or: ice load, N/m (instead of a thickness).
    #[arg(long)]
    ice_load: Option<f64>,
    /// Per what metre of the wire the finite elements carry the ice and
    /// wind: `stretched` (the real wire, exact; the default) or
    /// `unstretched` (the former treatment, as other programs appear to do
    /// it: about T/EA, 0.1 %, less ice and wind — a simplification on the
    /// unsafe side). Default: the line file's (`solver.loads_per`).
    #[arg(long, value_parser = parse_loads_per)]
    loads_per: Option<ohl_line::LoadsPer>,
    /// How a section in the blocks shares its wire between its spans:
    /// `sheaves` (over frictionless sheaves, the wire's tension equal on
    /// both sides of each; the default) or `equal_h` (simplified: one
    /// horizontal tension in every span). Default: the line file's
    /// (`solver.blocks`).
    #[arg(long, value_parser = parse_blocks)]
    blocks: Option<ohl_line::InTheBlocks>,
    /// Ice density, kg/m³ (default 913, glaze ice): with a thickness, the
    /// ice weight; with a load, the iced diameter for the wind.
    #[arg(long)]
    ice_density: Option<f64>,
    /// Weather case file (.ohlwc; for a project, also the name of one of
    /// its own): solve and check its cases (all, or those chosen with
    /// --case / --tag) instead of the single case of --temperature,
    /// --wind-pressure and the ice options.
    #[arg(long)]
    weather: Option<PathBuf>,
    /// Weather case to run, by name (`*` and `?` wildcards; repeatable).
    #[arg(long)]
    case: Vec<String>,
    /// Weather cases to run, by tag (repeatable).
    #[arg(long)]
    tag: Vec<String>,
    /// Write a 3D page of the line (HTML): one file for a browser, which needs
    /// no internet.
    #[arg(long)]
    html: Option<PathBuf>,
    /// Write all wire points as CSV.
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Write one row per span (tensions, sag, mid and low points) as CSV.
    #[arg(long)]
    spans_csv: Option<PathBuf>,
    /// Load cases (.ohllc; for a project, also the name of one of its
    /// own): the loads on the structures in each (their weather cases from
    /// --weather).
    #[arg(long, requires = "weather")]
    load_cases: Option<PathBuf>,
    /// Write the structure loads (every attachment, every load case) as CSV.
    #[arg(long, requires = "load_cases")]
    loads_csv: Option<PathBuf>,
    /// Write how much of its capacity each structure uses (its type's
    /// allowable spans and loads, structure model and pole; every load
    /// case) as CSV.
    #[arg(long, requires = "load_cases")]
    usage_csv: Option<PathBuf>,
    /// Print stationing, offsets and line angles of every route.
    #[arg(long)]
    stations: bool,
    /// Survey points (CSV / XYZ) for the terrain surface: enables the
    /// ground clearance check and draws the ground in the viewer.
    #[arg(long)]
    terrain: Option<PathBuf>,
    /// LiDAR tiles (LAS/LAZ file or directory): terrain surface built from
    /// the classes with the ground role, inside a corridor along the spans.
    #[arg(long, conflicts_with = "terrain")]
    lidar: Option<PathBuf>,
    /// Point cloud stored in a project file (`FILE.ohl`, or `FILE.ohl#name`
    /// when it holds several), or a COPC file (`FILE.copc.laz`): only the
    /// blocks or octree nodes of the corridor are read, much faster than
    /// reading tiles.
    #[arg(long, conflicts_with_all = ["terrain", "lidar"])]
    pointcloud: Option<String>,
    /// Class scheme (.ohlc) of the LiDAR; default ASPRS LAS 1.4.
    #[arg(long)]
    lidar_classes: Option<PathBuf>,
    /// Role of the classes that make the terrain surface.
    #[arg(long, default_value = "ground")]
    ground_role: String,
    /// Half width of the LiDAR corridor around the spans, m.
    #[arg(long, default_value_t = 60.0)]
    corridor: f64,
    /// Longest triangle side of the LiDAR terrain surface, m (no ground is
    /// invented across larger gaps).
    #[arg(long, default_value_t = 50.0)]
    max_edge: f64,
    /// Thin the LiDAR ground points: lowest point per square cell of this
    /// size, m.
    #[arg(long)]
    thin: Option<f64>,
    /// Required vertical ground clearance, m (a ground rule; adds to
    /// --rules).
    #[arg(long)]
    clearance: Option<f64>,
    /// Clearance rules (.ohlr; for a project, also the name of one of its
    /// own): vertical and radial clearances to the ground, LiDAR classes,
    /// other lines and wires of this line.
    #[arg(long)]
    rules: Option<PathBuf>,
    /// The clearance rules with the structures' local conditions: their
    /// factors on the wind and the ice of their spans, as **Use local
    /// conditions** in OHL-Design (also when the rule file says `local =
    /// true` under `[check]`). The tensions, sags and drawings stay in the
    /// weather cases as written.
    #[arg(long = "local")]
    local_rules: bool,
    /// Another line for wire-to-wire clearances (repeatable), solved in the
    /// same weather: a line file (.ohl.json) with the same libraries, a
    /// project (.ohl) with its own.
    #[arg(long)]
    other_line: Vec<PathBuf>,
    /// Check the clearance rules only on the sections and jumpers on this
    /// route, by id (repeatable; with `--clearance-alignment`: on either;
    /// `ohl drawing` takes `--route` for the route drawn). An id the line
    /// does not have is refused.
    #[arg(long = "clearance-route")]
    routes: Vec<String>,
    /// Check the clearance rules only on the sections and jumpers on this
    /// alignment, by id (repeatable). An id the line does not have is
    /// refused.
    #[arg(long = "clearance-alignment")]
    alignments: Vec<String>,
    /// Write every clearance found (per rule, wire and measure) as CSV.
    #[arg(long)]
    clearance_csv: Option<PathBuf>,
    /// How long, in seconds, the rules may be checked against the LiDAR
    /// points where there are too many to be held at once (above some 4
    /// million; default: 15 minutes and 20 s per million points, for each
    /// weather case). Ended there, the points not compared are said as not
    /// checked and the exit status is 3, or 1 where something is not kept.
    #[arg(long, value_name = "SECONDS")]
    time_limit: Option<u64>,
    /// The most points of the rules held in memory (13 bytes each): more are
    /// read a second time, a stretch of as many at a time, with the same
    /// results.
    #[arg(long, hide = true, default_value_t = ohl_io::rule_points::STRETCH)]
    held_points: usize,
    /// How much memory, in bytes, the pieces of the LiDAR ground made along
    /// the line may take before those farthest away are let go, with the same
    /// results (the largest number: the ground made at once).
    #[arg(long, hide = true, default_value_t = ohl_io::ground_walk::HELD)]
    held_ground: usize,
    /// Write a plan and profile sheet (SVG) and profile CSV per route into
    /// this directory.
    #[arg(long)]
    drawings: Option<PathBuf>,
    /// Horizontal scale of the drawings: 1:2000 or 2000.
    #[arg(long, default_value = "2000", value_parser = scale)]
    hscale: f64,
    /// Vertical scale of the profile: 1:200 or 200.
    #[arg(long, default_value = "200", value_parser = scale)]
    vscale: f64,
    /// Side ground profile at this offset, m (right positive; repeatable).
    #[arg(long, allow_hyphen_values = true)]
    side_offset: Vec<f64>,
    /// Line width of the drawings, m: the half width of the plan; what is
    /// drawn along the line (a structure beside the line only within it,
    /// wires cut at it). Also --line-width.
    #[arg(long, alias = "line-width", default_value_t = 40.0)]
    plan_width: f64,
    /// Scale of the plan across the line, 1:1000 or 1000 (default: the
    /// horizontal scale).
    #[arg(long, value_parser = scale)]
    plan_scale: Option<f64>,
    /// Split the drawings over sheets of this format, at structures: a
    /// standard paper size (A0–A4, A3x3 …, B1–B4, "ANSI A"–"ANSI E",
    /// "ARCH A"–"ARCH E"; landscape), WIDTHxHEIGHT in mm, or `optimised`:
    /// the size and orientation with the fewest warnings and the least
    /// paper, from --paper-sizes.
    #[arg(long)]
    page: Option<String>,
    /// With --page optimised: the sizes it may choose from, comma-separated
    /// (default A0,A1,A2,A3,A4).
    #[arg(long, value_delimiter = ',')]
    paper_sizes: Vec<String>,
    /// With --page optimised: different sizes of one standard on a route's
    /// sheets (a short sheet on a smaller size).
    #[arg(long)]
    mixed_sizes: bool,
    /// With --page optimised: the same paper (or, with --mixed-sizes, the
    /// same standard and orientation) on every route.
    #[arg(long)]
    same_paper: bool,
    /// Clearance on paper, mm, between a sheet break and what is drawn of
    /// every other structure (0 to 20).
    #[arg(long, default_value_t = ohl_drawing::BREAK_CLEARANCE_MM, value_parser = break_clearance)]
    break_clearance: f64,
    /// Logo for the sheets' title block: FILE (SVG, PNG, JPEG) or
    /// FILE:WIDTH_MM (repeatable).
    #[arg(long)]
    logo: Vec<String>,
    /// Sheet template of the sheets: `default`, a .ohlsheet file, a
    /// template of the project or of the library folder by name, or
    /// PLUGIN/PRESET (a plugin of --plugin); its page unless --page.
    #[arg(long)]
    sheet_template: Option<String>,
    /// A value of the template's fields: KEY=VALUE, or KEY@SHEET=VALUE for
    /// one sheet (repeatable).
    #[arg(long = "field")]
    field: Vec<String>,
    /// The template's fields from a TOML file (KEY = "value",
    /// [per_sheet.KEY] SHEET = "value", [[revision]] index, date, text,
    /// by, checked).
    #[arg(long)]
    fields: Option<PathBuf>,
    /// A row of the revision table: "INDEX;DATE;TEXT;BY;CHECKED"
    /// (repeatable, oldest first).
    #[arg(long)]
    revision: Vec<String>,
    /// Orientation of the sheets: landscape or portrait (with --page
    /// optimised: the only one allowed; default both).
    #[arg(long, value_parser = ["landscape", "portrait"])]
    orientation: Option<String>,
    /// Corridor on the sheets: its edges at ± this many metres from the
    /// axis in the plan and the key map (default: the template's).
    #[arg(long)]
    corridor_width: Option<f64>,
    /// Where the two side terrain lines of the sheets' profile run
    /// (default: the template's `[corridor] profile_lines`): corridor (its
    /// edges), distance (--profile-distance either side of the axis,
    /// whatever the corridor's width) or lowest_arm (the terrain under
    /// the outermost conductors of the lowest arm in still air). Other
    /// than corridor, the two lines are drawn in the plan too.
    #[arg(long, value_parser = ["corridor", "distance", "lowest_arm"])]
    profile_lines: Option<String>,
    /// The distance of the profile's side lines from the axis, m (alone:
    /// as with --profile-lines distance; default: the template's
    /// `[corridor] profile_distance`).
    #[arg(long, value_name = "M")]
    profile_distance: Option<f64>,
    /// With the side lines under the lowest arm: the circuits whose wires
    /// count, NAME,NAME… (default: the template's `[corridor]
    /// profile_circuits`, else every circuit with a system — the phase
    /// conductors, no earth wires).
    #[arg(long, value_delimiter = ',', value_name = "NAMES")]
    profile_circuits: Option<Vec<String>>,
    /// LiDAR classes drawn on the sheets as dots, by code (e.g.
    /// 2,3,5,14; default: the template's `[lidar] classes`; where: the
    /// template's `[lidar] profile` / `plan`): the points of --lidar or
    /// --pointcloud within the corridor (else the line width).
    #[arg(long, value_delimiter = ',')]
    sheet_lidar_classes: Option<Vec<u8>>,
    /// Another version of the line drawn with it: LINE=ROLE or
    /// LINE=ROLE:LABEL (repeatable) — LINE a project line (of a project
    /// file) or a line file, ROLE a role of the template's [roles]
    /// (existing, project, removal, decommissioned, other …), LABEL with
    /// {name} and {voltage}.
    #[arg(long = "version", value_name = "LINE=ROLE")]
    versions: Vec<String>,
    /// The role of the line itself on the sheets (e.g. project).
    #[arg(long)]
    role: Option<String>,
    /// Lines below the lowest conductor of each circuit, lowered by its
    /// ground clearance from the rules (--rules, --clearance).
    #[arg(long)]
    conductor_clearance: bool,
    /// Leave out the template's band rows.
    #[arg(long)]
    no_bands: bool,
    /// The project's drawings (DXF) under the sheets' plan, straightened
    /// along the line (layer OHL_BACKGROUND_DRAWINGS): alone, those the
    /// template names (else every one); or NAME,NAME… (default: the
    /// template's `[plan_background] drawings`).
    #[arg(long, value_delimiter = ',', num_args = 0.., value_name = "NAMES")]
    plan_drawings: Option<Vec<String>>,
    /// The project's orthophotos under the sheets' plan, resampled along
    /// the line (layer OHL_BACKGROUND_PHOTO; SVG, PDF, PNG): alone, the
    /// image layers the template names (else every one); or
    /// LAYER,LAYER… (default: the template's `[plan_background]
    /// orthophoto`).
    #[arg(long, value_delimiter = ',', num_args = 0.., value_name = "LAYERS")]
    plan_orthophoto: Option<Vec<String>>,
    /// Neither drawings nor orthophotos under the plan, whatever the
    /// template says.
    #[arg(long, conflicts_with_all = ["plan_drawings", "plan_orthophoto"])]
    no_plan_backgrounds: bool,
    /// Resolution of the orthophoto under the plan, dots per inch
    /// (default: the template's `[plan_background] dpi`, 200).
    #[arg(long)]
    plan_background_dpi: Option<f64>,
    /// The project's drawings (DXF) under the sheets' key map, north up
    /// (default: the template's `[key_map] drawings`).
    #[arg(long)]
    key_map_drawings: bool,
    /// The project's orthophotos under the sheets' key map, north up
    /// (default: the template's `[key_map] orthophoto`).
    #[arg(long)]
    key_map_orthophoto: bool,
    /// The project file (.ohl) whose drawings and orthophotos go under the
    /// plan (default: the line's, when it is a project file).
    #[arg(long)]
    backgrounds: Option<PathBuf>,
    /// Export the solved line (every weather case): FILE (format from the
    /// extension) or FORMAT=FILE, e.g. kmz=line.kmz (repeatable; see ohl
    /// formats).
    #[arg(long)]
    export: Vec<String>,
    /// Export format option KEY=VALUE (repeatable), e.g. crs=EPSG:2056.
    #[arg(long = "option")]
    export_options: Vec<String>,
    /// File-format plugin directory (repeatable).
    #[arg(long)]
    plugin: Vec<PathBuf>,
    /// The structures in the wire solve for this run, over the line's
    /// setting (Project › Criteria › Calculation options; in active
    /// development): rigid (calculation level 2) or linear (level 3: each
    /// structure with a model, or a pole with an elasticity, a linear
    /// stiffness at its attachment points). At level 3 the weather cases
    /// are solved again with the structures flexible (the points'
    /// displacements and the change against rigid printed), and with
    /// --load-cases the structure loads and usage take it (each load the
    /// larger of rigid and level 3, the checks the worse: never below
    /// rigid). Full (level 4): from level 3's solution, each such
    /// structure solved in full (P-Delta, tension-only members and guys)
    /// in every pass, the structures side by side; a structure whose full
    /// solve fails in a case is taken linear there and said failing. The
    /// tables, clearances, drawings and files written stay rigid (level
    /// 2), said.
    #[arg(long, value_parser = analysis_run::parse_structures_as, conflicts_with = "calculation_level")]
    structures_as: Option<ohl_line::StructuresInSolve>,
    /// The same as --structures-as by the level's number: 2 (rigid), 3
    /// (linear) or 4 (full).
    #[arg(long, value_parser = parse_calculation_level)]
    calculation_level: Option<ohl_line::solve::flexible::CalculationLevel>,
    /// The line's reference state of the structures (in active
    /// development): use (default) — when it is current against the
    /// libraries and the weather cases, every weather case is solved with
    /// the structures as deflected in the reference case; ignore — as
    /// drawn. A state out of date is never used (said).
    #[arg(long, value_parser = reference_run::parse_use, default_value = "use", action = clap::ArgAction::Set)]
    structure_reference: bool,
    /// Solve the structures in this weather case (of --weather) at
    /// calculation level 3 (4 when the line's setting or --structures-as
    /// is full) and take it as the line's reference state for this run
    /// (printed: each structure's largest move, the times). "each
    /// section's own case": each section in its own conditions from the
    /// Sections table (its first display case, else still air without
    /// ice, its conductor temperature replaced by its display
    /// temperature; a section with neither refused, listed).
    #[arg(long, value_name = "CASE", requires = "weather")]
    solve_reference: Option<String>,
    /// With --solve-reference: write the line with its reference state to
    /// this line file (.ohl.json; the input is not changed).
    #[arg(long, value_name = "FILE", requires = "solve_reference")]
    save_reference: Option<PathBuf>,
    /// With --solve-reference on a project (.ohl): keep the state solved
    /// in the project as this user — one logged, undoable command, as
    /// OHL-Design's Solve and keep.
    #[arg(long, value_name = "USER", requires = "solve_reference")]
    keep_reference: Option<String>,
}

/// A calculation level for `--calculation-level` (2, 3 or 4).
fn parse_calculation_level(
    text: &str,
) -> Result<ohl_line::solve::flexible::CalculationLevel, String> {
    let n: u8 = text
        .trim()
        .parse()
        .map_err(|_| format!("calculation level \"{text}\": give 2, 3 or 4"))?;
    ohl_line::solve::flexible::CalculationLevel::from_number(n)
}

/// Arguments of `ohl drawing`.
#[derive(clap::Args)]
struct DrawingArgs {
    #[command(flatten)]
    line: LineArgs,
    /// Route to draw, by id (repeatable; default: every route).
    #[arg(long)]
    route: Vec<String>,
    /// Formats: svg, dxf, pdf, png, csv, xml (comma-separated or
    /// repeated).
    #[arg(long, value_delimiter = ',', default_value = "svg")]
    format: Vec<String>,
    /// First station drawn: metres or km+m, e.g. 0+250 (default: the
    /// route's start). Repeatable with --to: several station ranges, the
    /// n-th --from with the n-th --to, each its own series of sheets in
    /// the set, numbered on (ranges may not overlap).
    #[arg(long, value_parser = station, allow_hyphen_values = true)]
    from: Vec<f64>,
    /// Last station drawn (default: the route's end); repeatable as
    /// --from.
    #[arg(long, value_parser = station, allow_hyphen_values = true)]
    to: Vec<f64>,
    /// The profile alone, without the plan.
    #[arg(long)]
    profile_only: bool,
    /// The plan of the sheets: straightened along the route (each station
    /// above its place in the profile) or true (the plan in project
    /// coordinates, each sheet turned so its chord runs along the paper,
    /// at the horizontal scale both ways, a north arrow on each; on a
    /// bend the sheet says how far a station stands apart in plan and
    /// profile, and what the plan cuts at its edge is warned);
    /// default: the sheet template's `[layout] plan_view`, else
    /// straightened.
    #[arg(long, value_parser = plan_view, value_name = "straightened|true")]
    plan_view: Option<ohl_drawing::template::PlanView>,
    /// Also the other plans of each route (comma-separated), on the
    /// sheets' paper (else A3) with the template's frame and title block:
    /// `phase` — the phase plan, every wire a track along the line and
    /// each run of structures with the same arrangement a column, with
    /// the circuits' table (`<route>-phase-plan-NN`); `route` — the route
    /// plan, north up at --route-plan-scale; `situation` — the situation
    /// plans at --situation-scale; both over the project's drawings and
    /// orthophotos, with the corridor at the line width.
    #[arg(long, value_delimiter = ',')]
    plans: Vec<String>,
    /// The route plan's scale, 1:5000 to 1:25 000.
    #[arg(long, default_value = "10000")]
    route_plan_scale: String,
    /// The situation plans' scale, 1:500 to 1:2000.
    #[arg(long, default_value = "1000")]
    situation_scale: String,
    /// A plan set (roadmap O14): a .ohlset file, or PLUGIN/NAME — a set of
    /// a plugin of --plugin. Writes each of its drawings in order (the
    /// line solved once), with its own template, paper and scales over
    /// --sheet-template, --page, --hscale, --vscale, --route-plan-scale
    /// and --situation-scale; instead of the sheets and --plans. A
    /// set's second drawing of a kind is named apart: `-2` after the
    /// route's name (`<route>-2-sheet-01.svg`, `<route>-situation-plan-2.pdf`),
    /// the third `-3` ….
    #[arg(long, conflicts_with = "plans", value_name = "FILE|PLUGIN/NAME")]
    set: Option<String>,
    /// With --set: also every sheet of the set's drawings — the
    /// plan-and-profile sheets of every route, then the plans, in the
    /// set's order — in one PDF, `<set name>.pdf` in --out, besides the
    /// files of --format (a drawing without paper is not in it).
    #[arg(long, requires = "set")]
    set_pdf: bool,
    /// Resolution of PNG images, dots per inch.
    #[arg(long, default_value_t = 150.0)]
    dpi: f64,
    /// The version of the DXF files (--format dxf): R12 (opens in every
    /// CAD program; no line weights, true colours, fills or images) or
    /// R2010 (line weights, true colours, the tables' white ground, PNG
    /// and JPEG logos and the orthophoto as images written beside each
    /// file); default: the sheet template's `[dxf] version`, else R12.
    #[arg(long, value_parser = dxf_version, value_name = "R12|R2010")]
    dxf_version: Option<ohl_drawing::dxf::DxfVersion>,
    /// Structures' elevations on the plan: off, above or below the line
    /// (each structure seen along the line, a leader from where it stands;
    /// layer OHL_ELEVATIONS); default: the sheet template's, else off.
    #[arg(long, value_parser = elevation_place)]
    elevations: Option<ohl_drawing::ElevationPlace>,
    /// From the line to the elevations' base, mm on paper (default 10).
    #[arg(long)]
    elevation_offset: Option<f64>,
    /// Angle between the line and the elevations' height, degrees (90,
    /// the default: standing perpendicular to the line).
    #[arg(long, allow_hyphen_values = true)]
    elevation_rotation: Option<f64>,
    /// Scale of the elevations, 1:1000 or 1000 (default: the horizontal
    /// scale).
    #[arg(long, value_parser = scale)]
    elevation_scale: Option<f64>,
    /// What is written at each elevation: number, type, height,
    /// string_length (vertical strings), dimensions (base to the first
    /// arm, between the arms, to the top), arm_heights (comma-separated).
    #[arg(long, value_delimiter = ',')]
    elevation_labels: Vec<String>,
    /// The elevations as stick figures even where the members or a pole's
    /// outline exist (levels 2 and 3).
    #[arg(long)]
    elevation_stick: bool,
    /// Isoclearance lines on the plan every this many metres (layer
    /// OHL_ISOCLEARANCE): the ground's clearance to the wires of the cases
    /// drawn (the worst of them; a windy case blown left and right), over
    /// the line width. Needs the ground.
    #[arg(long)]
    isoclearance_interval: Option<f64>,
    /// Isoclearance lines above this clearance are not drawn, m.
    #[arg(long, default_value_t = 40.0)]
    isoclearance_max: f64,
    /// Grid spacing of the isoclearance lines, m.
    #[arg(long, default_value_t = 1.0)]
    isoclearance_spacing: f64,
    /// The isoclearance lines also along each span's swing arc between its
    /// left and right blowout.
    #[arg(long)]
    isoclearance_swing_arc: bool,
    /// Output directory (created).
    #[arg(long)]
    out: PathBuf,
}

/// The plan of the sheets: straightened or true.
fn plan_view(text: &str) -> Result<ohl_drawing::template::PlanView, String> {
    ohl_drawing::template::PlanView::parse(text)
        .ok_or_else(|| format!("{text}: write straightened or true"))
}

/// The DXF version: R12 or R2010.
fn dxf_version(text: &str) -> Result<ohl_drawing::dxf::DxfVersion, String> {
    ohl_drawing::dxf::DxfVersion::parse(text).ok_or_else(|| format!("{text}: write R12 or R2010"))
}

/// Where the elevations go: off, above or below.
fn elevation_place(text: &str) -> Result<ohl_drawing::ElevationPlace, String> {
    ohl_drawing::ElevationPlace::parse(text)
        .ok_or_else(|| format!("{text}: write off, above or below"))
}

/// A scale denominator from `1:2000` or `2000`.
fn scale(text: &str) -> Result<f64, String> {
    ohl_drawing::parse_scale(text).ok_or_else(|| format!("{text}: write 1:2000 or 2000"))
}

/// A sheet break clearance on paper, mm (0 to the maximum).
fn break_clearance(text: &str) -> Result<f64, String> {
    let mm: f64 = text
        .trim()
        .trim_end_matches("mm")
        .trim()
        .parse()
        .map_err(|_| format!("{text}: write a clearance in mm, e.g. 2"))?;
    ohl_drawing::check_break_clearance(mm)
}

/// A station from metres or `km+m`.
fn station(text: &str) -> Result<f64, String> {
    ohl_drawing::parse_station(text).ok_or_else(|| format!("{text}: write 1250 or 1+250"))
}

/// What drawings to write, where.
struct DrawingSpec {
    /// Routes by id (empty: every route).
    routes: Vec<String>,
    /// Formats, sheets, resolution.
    export: ohl_drawing::export::Export,
    /// Station ranges: the n-th from with the n-th to (ends default to
    /// the route's).
    from: Vec<f64>,
    to: Vec<f64>,
    /// The profile alone.
    profile_only: bool,
    /// The plan straightened or true (none: the template's).
    plan_view: Option<ohl_drawing::template::PlanView>,
    /// The plan-and-profile sheets written (a plan set's plan: not).
    sheets: bool,
    /// The sheet template over --sheet-template (a plan set's).
    template: Option<String>,
    /// The paper over --page (a plan set's).
    page: Option<String>,
    /// The horizontal and vertical scales over --hscale and --vscale (a
    /// plan set's).
    scales: (Option<f64>, Option<f64>),
    /// The other plans (`phase`, `route`, `situation`).
    plans: Vec<String>,
    /// The route plan's and the situation plans' scales.
    map_scales: (f64, f64),
    /// The structures' elevations on the plan, as given (none: the
    /// template's, else the defaults).
    elevations: ElevationChoice,
    /// Isoclearance lines on the plan, with the swing arcs or not.
    isoclearance: Option<(ohl_clearance::isoclearance::IsoParams, bool)>,
    /// Output directory.
    out: PathBuf,
}

/// The elevations as the command line gives them (none: not given).
#[derive(Clone, Default)]
struct ElevationChoice {
    place: Option<ohl_drawing::ElevationPlace>,
    offset: Option<f64>,
    rotation: Option<f64>,
    scale: Option<f64>,
    labels: Vec<String>,
    stick: bool,
}

impl ElevationChoice {
    /// `e` with what is given.
    fn over(&self, mut e: ohl_drawing::Elevations) -> Result<ohl_drawing::Elevations, String> {
        if let Some(p) = self.place {
            e.place = p;
        }
        if let Some(o) = self.offset {
            e.offset_mm = o;
        }
        if let Some(r) = self.rotation {
            e.rotation_deg = r;
        }
        if self.scale.is_some() {
            e.scale = self.scale;
        }
        if !self.labels.is_empty() {
            e.labels = ohl_drawing::ElevationLabels::parse(&self.labels)?;
        }
        if self.stick {
            e.stick = true;
        }
        Ok(e)
    }
}

/// `ohl drawing`: solves the line like `ohl line`, then writes the
/// drawings asked for.
fn drawing_command(args: &DrawingArgs) -> ExitCode {
    let formats: Result<Vec<_>, String> = args
        .format
        .iter()
        .map(|f| {
            ohl_drawing::export::Format::parse(f)
                .ok_or_else(|| format!("unknown format \"{f}\" (svg, dxf, pdf, png, csv or xml)"))
        })
        .collect();
    let formats = match formats {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let spec = DrawingSpec {
        routes: args.route.clone(),
        export: ohl_drawing::export::Export {
            formats,
            page: None, // from --page, read with the other drawing options
            optimise: None,
            dpi: args.dpi,
            dxf: args.dxf_version,
            ..Default::default()
        },
        from: args.from.clone(),
        to: args.to.clone(),
        profile_only: args.profile_only,
        plan_view: args.plan_view,
        sheets: true,
        template: None,
        page: None,
        scales: (None, None),
        plans: args.plans.clone(),
        map_scales: (
            ohl_drawing::parse_scale(&args.route_plan_scale).unwrap_or(10_000.0),
            ohl_drawing::parse_scale(&args.situation_scale).unwrap_or(1000.0),
        ),
        elevations: ElevationChoice {
            place: args.elevations,
            offset: args.elevation_offset,
            rotation: args.elevation_rotation,
            scale: args.elevation_scale,
            labels: args.elevation_labels.clone(),
            stick: args.elevation_stick,
        },
        isoclearance: args.isoclearance_interval.map(|interval| {
            (
                ohl_clearance::isoclearance::IsoParams {
                    interval,
                    max_level: args.isoclearance_max,
                    spacing: args.isoclearance_spacing,
                    ..Default::default()
                },
                args.isoclearance_swing_arc,
            )
        }),
        out: args.out.clone(),
    };
    let Some(given) = &args.set else {
        return line(&args.line, &[spec], None);
    };
    match set_specs(given, &spec, &args.line) {
        Ok((name, specs)) => line(&args.line, &specs, args.set_pdf.then_some(name.as_str())),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The drawings of plan set `given` (a file, or PLUGIN/NAME of a plugin of
/// --plugin), each `base` with the set's template, paper and scales over
/// it; and the set's name. A set's second drawing of a kind is named
/// apart ([`ohl_drawing::plan_set::suffixes`]).
fn set_specs(
    given: &str,
    base: &DrawingSpec,
    line: &LineArgs,
) -> Result<(String, Vec<DrawingSpec>), String> {
    use ohl_drawing::plan_set::SetKind;
    let (set, plugin) = sheet_run::plan_set(given, &line.plugin)?;
    let suffixes = ohl_drawing::plan_set::suffixes(&set);
    let mut specs = Vec::new();
    for (k, d) in set.drawings.iter().enumerate() {
        let template = d
            .template
            .as_ref()
            .map(|t| sheet_run::set_template(t, plugin.as_deref(), &line.plugin));
        let sheets = d.kind == SetKind::Sheets;
        let mut map_scales = base.map_scales;
        match d.kind {
            SetKind::Route => map_scales.0 = d.scale.unwrap_or(map_scales.0),
            SetKind::Situation => map_scales.1 = d.scale.unwrap_or(map_scales.1),
            _ => {}
        }
        specs.push(DrawingSpec {
            routes: base.routes.clone(),
            export: ohl_drawing::export::Export {
                suffix: suffixes[k].clone(),
                ..base.export.clone()
            },
            from: base.from.clone(),
            to: base.to.clone(),
            profile_only: base.profile_only,
            plan_view: base.plan_view,
            sheets,
            template,
            page: d.page.clone(),
            scales: if sheets {
                (d.scale, d.vertical_scale)
            } else {
                (None, None)
            },
            plans: if sheets {
                Vec::new()
            } else {
                vec![d.kind.as_str().to_owned()]
            },
            map_scales,
            elevations: base.elevations.clone(),
            isoclearance: base.isoclearance,
            out: base.out.clone(),
        });
    }
    Ok((set.name, specs))
}

#[derive(Clone, Copy, ValueEnum)]
enum Units {
    Metric,
    Us,
}

#[derive(Subcommand)]
enum StructuresCommand {
    /// Derive draft structure types (.ohls) and insulator assemblies (.ohli)
    /// from a line's attachment geometry, plus a copy of the line that
    /// references them; reports how closely the types reproduce the line.
    Derive {
        /// Line file (.ohl.json).
        file: PathBuf,
        /// Output directory (created): structures/, insulators/, typed line;
        /// with --inline-strings: the project folder, structure files go to its
        /// Structures/ folder.
        #[arg(long)]
        out: PathBuf,
        /// Write simple structure files: the strings in each structure type
        /// (length, weight, top and bottom labels), no insulator library.
        #[arg(long)]
        inline_strings: bool,
    },
    /// Finite-element analysis of a structure model (a full-design .ohls,
    /// or an .ohlfe): member
    /// forces and usage under the loads of one structure (a CSV of `ohl
    /// line --loads-csv`) or the model's own loads.
    Fe(structure_fe::FeArgs),
    /// A structure's attachment points: the joints they are linked to, the
    /// offsets, which are unlinked; with --to, how they match another
    /// type's joints (exact, or the nearest attach joint offered).
    Points(links_run::PointsArgs),
    /// Link an attachment point of a typed structure to a joint of its
    /// type (at an offset), relink it, or unlink it, in a line file (a
    /// project: the command link_point / unlink_point, `ohl project
    /// apply`).
    Link(links_run::LinkArgs),
    /// A placed structure's measured foot movements in a line file (its
    /// feet's settlement, a pole's tilt; decided 2026-11-16): listed, set or
    /// cleared. The structure is modelled from its plans and moved by
    /// them.
    Feet(feet_run::FeetArgs),
    /// Pole check (.ohlp, or the type's own [pole]): bending moment along
    /// the pole from the loads at a structure type's attachments, wind,
    /// P-Delta.
    Pole(structure_fe::PoleArgs),
    /// A structure's results as OHL-Structure gives them (its load cases
    /// solved on an extension, the pole check), from its headless tool
    /// `ohl-structure-report` (next to ohl, on the PATH or named by
    /// OHL_STRUCTURE_REPORT), asked in JSON.
    #[command(alias = "analyze")]
    Analyse(structure_app_run::StructureRunArgs),
    /// The same, and OHL-Structure's structure report (HTML) with the
    /// members' results (CSV) beside it.
    Report(structure_app_run::StructureReportArgs),
    /// The load cases a design-code plugin makes for every structure of a
    /// line: the kinds proposed, to confirm in a file; the cases made for
    /// those confirmed, their run, a table (CSV) and a report. By
    /// OHL-Structure's headless tool, as `analyse`.
    MadeCases(made_cases_run::MadeCasesArgs),
}

#[derive(Subcommand)]
enum LidarCommand {
    /// Tiles, point counts and bounds; with --classes, point counts per
    /// class (reads every point).
    Info {
        /// LAS / LAZ file or directory of tiles.
        path: PathBuf,
        /// Count points per class.
        #[arg(long)]
        classes: bool,
        /// Class scheme (.ohlc) naming the classes; default ASPRS LAS 1.4.
        #[arg(long)]
        scheme: Option<PathBuf>,
    },
    /// Classify unclassified points: ground (progressive morphological
    /// filter), then vegetation classes by height above the ground.
    Classify(analysis_run::ClassifyArgs),
    /// Vegetation near the wires of each weather case: encroaching now and
    /// after growth, and trees that could fall onto them. Exit status 0:
    /// all checked, no tree too near and none that could fall in; 1: some;
    /// 2: an error; 3: none found, but not all checked. (Before 2026-12-28
    /// 0 with trees too near as well, and 1 for an error.)
    Vegetation(Box<analysis_run::VegetationArgs>),
    /// Catenaries fitted to the points of wire classes, span by span,
    /// compared with the model; the conductor temperature at the survey.
    FitWires(Box<analysis_run::FitArgs>),
}

#[derive(Subcommand)]
enum CrsCommand {
    /// What a coordinate system is (EPSG:<code> or a proj4 string).
    Info {
        /// Coordinate system.
        spec: String,
    },
    /// Transform points: X Y [Z] … (geographic: longitude latitude, degrees).
    Transform {
        /// From (e.g. EPSG:2056).
        #[arg(long)]
        from: String,
        /// To (e.g. EPSG:4326).
        #[arg(long)]
        to: String,
        /// Heights are ellipsoidal and go through the datum shift (default:
        /// kept as they are).
        #[arg(long)]
        ellipsoidal: bool,
        /// Coordinates: X Y (Z defaults to 0), repeated for more points
        /// with --points 3.
        #[arg(allow_hyphen_values = true, num_args = 2..)]
        values: Vec<f64>,
        /// Values per point: 2 (X Y) or 3 (X Y Z).
        #[arg(long, default_value_t = 2)]
        points: usize,
    },
    /// Move a whole line into another projected coordinate system.
    Line {
        /// Line file (.ohl.json).
        file: PathBuf,
        /// Its coordinate system (default: the line's `crs`).
        #[arg(long)]
        from: Option<String>,
        /// Target coordinate system (projected, metres).
        #[arg(long)]
        to: String,
        /// Output line file.
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum PointcloudCommand {
    /// Import LAS/LAZ tiles or COPC files into a project file (created if
    /// missing), with the levels of detail the views stream by.
    Import {
        /// LAS / LAZ / COPC file or directory of tiles.
        tiles: PathBuf,
        /// Project file (.ohl).
        #[arg(long)]
        into: PathBuf,
        /// Name of the point cloud in the project.
        #[arg(long, default_value = "lidar")]
        name: String,
        /// Class scheme (.ohlc) stored with the cloud.
        #[arg(long)]
        classes: Option<PathBuf>,
        /// Coordinate system of a new cloud (a label), e.g. EPSG:2056:
        /// the files' are read from them and checked against the
        /// project's line (another refused, none given warned).
        #[arg(long, default_value = "")]
        crs: String,
        /// Chunk size, m.
        #[arg(long, default_value_t = ohl_pointcloud::DEFAULT_CHUNK)]
        chunk: f64,
        /// Kept for older scripts, no effect: files in another coordinate
        /// system are converted into the project's whenever a conversion
        /// is defined (decided 2026-12-08), the run saying from which to
        /// which and the largest shift. Heights in another height system
        /// are refused.
        #[arg(long, hide = true)]
        convert: bool,
        /// Where the files overlap points already in the cloud: add
        /// (every point, the overlap said), skip-duplicates (a point
        /// already stored exactly not added) or replace (the stored
        /// points in the files' footprints withheld first, restorable).
        #[arg(long, default_value = "add")]
        overlap: String,
    },
    /// Write a point cloud of a project file to LAS / LAZ / COPC (by
    /// extension; `.copc.laz`: COPC): LAS 1.4, point format 6, with its
    /// class scheme next to it.
    Export {
        /// Project file (.ohl).
        file: PathBuf,
        /// LAS / LAZ / COPC (`.copc.laz`) file to write.
        #[arg(long)]
        out: PathBuf,
        /// Point cloud (default: the only one).
        #[arg(long)]
        name: Option<String>,
        /// Only these classes, comma separated (e.g. 2,5,14).
        #[arg(long, value_delimiter = ',')]
        classes: Vec<u8>,
        /// Only this rectangle: xmin,ymin,xmax,ymax.
        #[arg(long, value_delimiter = ',', num_args = 4)]
        area: Vec<f64>,
    },
    /// Point clouds of a project file and their points per class; or a
    /// COPC file's octree (nodes and points per level).
    Info {
        /// Project file (.ohl) or COPC file.
        file: PathBuf,
    },
    /// Go on without the files of an import cut off that are lost for good:
    /// names them; only with --yes the checks go on, and every result on
    /// the points then says NOT ALL CHECKED and names the files, until they
    /// are imported. Possible three hours after the import began or its last
    /// file went in.
    Without {
        /// Project file (.ohl).
        file: PathBuf,
        /// Point cloud (default: the only one).
        #[arg(long)]
        name: Option<String>,
        /// Go on without the files named.
        #[arg(long)]
        yes: bool,
    },
    /// Find duplicate points of a project's point cloud (decided
    /// 2026-12-08): exact (same coordinates and class: the first imported
    /// kept, the copies withheld — kept in the project, restorable),
    /// same place with another class and near within 5 mm (reported
    /// only). Prints the points per kind and class and a few pairs to
    /// look at.
    Dedup {
        /// Project file (.ohl).
        file: PathBuf,
        /// Point cloud (default: the only one).
        #[arg(long)]
        name: Option<String>,
        /// Only report: withhold nothing.
        #[arg(long)]
        report_only: bool,
        /// The user the withholding is logged for (Edit › Undo in
        /// OHL-Design restores the points; default: the login name).
        #[arg(long)]
        user: Option<String>,
        /// Pairs printed per kind and class (0: none).
        #[arg(long, default_value_t = 3)]
        examples: usize,
    },
    /// Build the levels of detail of a project's point clouds where they
    /// are missing (files from before they were stored: the views then
    /// read less to draw far away).
    Octree {
        /// Project file (.ohl).
        file: PathBuf,
        /// Point cloud (default: all).
        #[arg(long)]
        name: Option<String>,
    },
    /// Make what a project's point clouds are opened with where it is
    /// missing (files written before 2026-12-19; an import makes it): the
    /// index of the blocks and each block's digest. Its first opening is
    /// then as quick as an opening after it.
    Index {
        /// Project file (.ohl).
        file: PathBuf,
        /// Point cloud (default: all).
        #[arg(long)]
        name: Option<String>,
    },
}

#[derive(Subcommand)]
enum PluginCommand {
    /// Load a WebAssembly plugin of any world (design code, check, file
    /// format, terrain, project or the minimal one, from its manifest's
    /// extension points) from its directory and print what it reports.
    Info {
        /// Directory containing `ohl-plugin.toml`.
        dir: PathBuf,
    },
    /// Check a plugin folder as the applications will use it, before
    /// sharing it: the manifest (interface version, permissions, extension
    /// points), the entry, every extension point it lists loaded and called
    /// once with invented input, the exports it has against those it lists.
    /// Exit status 1 when something is in error.
    Check {
        /// Directories containing `ohl-plugin.toml` (one or more).
        #[arg(required = true)]
        dirs: Vec<PathBuf>,
    },
    /// Write a new plugin's folder from a template: its manifest,
    /// Cargo.toml, the plugin interface's WIT files and a skeleton of
    /// `src/lib.rs` that builds (wasm32-wasip2) and passes `ohl plugin
    /// check`.
    New {
        /// The plugin's name: lower-case letters, digits and -.
        name: String,
        /// What it offers: minimal, design-code, check, io, terrain,
        /// project, sheet-templates, wire-colours, system-styles,
        /// member-capacity or field-presets.
        #[arg(long, default_value = "minimal")]
        kind: String,
        /// The folder to write (new or empty; default: the name).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Write the plugin interface's WIT files this program is built with
    /// (plugin.wit, code.wit) into a folder: what a plugin is built against.
    Wit {
        /// The folder (created).
        out: PathBuf,
    },
    /// List the extension points, the world a plugin of each is built for
    /// and what the applications ask it.
    Points,
    /// Print each plugin's name, version and content hash (SHA-256 of its
    /// files as installed): what a server's plugin set requires
    /// (`ohl network plugins --require`).
    Hash {
        /// Directories containing `ohl-plugin.toml` (one or more).
        #[arg(required = true)]
        dirs: Vec<PathBuf>,
    },
}

/// A plugin folder's name, version and content hash (2026-12-08: a
/// server's plugin set).
pub(crate) fn plugin_hash(dir: &std::path::Path) -> Result<(String, String, String), String> {
    let m = ohl_plugins::Manifest::load(dir).map_err(|e| e.to_string())?;
    let hash = ohl_plugins::content_hash(dir)?;
    Ok((m.plugin.name, m.plugin.version, hash))
}

/// The tenth of the work `done` of `all` once it passes the tenth
/// `last` printed (and at the end), else none: progress printed a line
/// every tenth where it is not rewritten on one line.
fn progress_tenth(done: usize, all: usize, last: usize) -> Option<usize> {
    let tenth = (done * 10).checked_div(all).unwrap_or(10);
    (tenth > last).then_some(tenth)
}

fn main() -> ExitCode {
    let code = output::run(command);
    ohl_io::cut_file::save();
    code
}

/// The command asked for; its exit code.
fn command() -> ExitCode {
    let cli = Cli::parse();
    ohl_line::jumper::set_cuts_most(
        cli.jumper_cuts_kept
            .map(|n| usize::try_from(n).unwrap_or(usize::MAX)),
    );
    ohl_io::cut_file::begin(cli.jumper_cuts_file.as_deref());
    // The plugins' extra time or memory allowed in the applications' plugin
    // manager holds here too.
    if let Err(e) = ohl_plugins::load_shared_consents() {
        eprintln!("warning: plugin settings not read ({e}): plugins run with the default limits");
    }
    match cli.command {
        Some(Command::Info) | None => {
            print_info();
            ExitCode::SUCCESS
        }
        Some(Command::Validate { path, report, list }) => validate(&path, report.as_deref(), list),
        Some(Command::Sagtension { job, units, csv }) => sagtension(&job, units, csv.as_deref()),
        Some(Command::Line(args)) => line(&args, &[], None),
        Some(Command::Zones(args)) => zones_run::command(&args),
        Some(Command::Tensions(args)) => verdict::exit(tensions_run::run(&args)),
        Some(Command::IceShedding(args)) => verdict::exit(ice_shedding_run::run(&args)),
        Some(Command::Lightning(args)) => verdict::exit(lightning_run::run(&args)),
        Some(Command::Strings(args)) => verdict::exit(strings_run::run(&args)),
        Some(Command::Internal(args)) => verdict::exit(internal_run::run(&args)),
        Some(Command::SafetyVolume(args)) => report(safety_run::run(*args)),
        Some(Command::Bom(args)) => report(cost_run::bom(&args)),
        Some(Command::Parts(args)) => report(parts_run::parts(&args)),
        Some(Command::Spot(args)) => report(cost_run::spot(&args)),
        Some(Command::Staking(args)) => report(staking_run::run(&args)),
        Some(Command::Stringing(args)) => verdict::exit(stringing_run::run(&args)),
        Some(Command::Report(args)) => report(report_run::run(&args)),
        Some(Command::Drawing(args)) => drawing_command(&args),
        Some(Command::SheetTemplates {
            project,
            plugin,
            out,
        }) => report(sheet_run::list(project.as_deref(), &plugin, out.as_deref())),
        Some(Command::Structures {
            command:
                StructuresCommand::Derive {
                    file,
                    out,
                    inline_strings,
                },
        }) => structures_derive(&file, &out, inline_strings),
        Some(Command::Structures {
            command: StructuresCommand::Fe(args),
        }) => verdict::exit(structure_fe::fe(&args)),
        Some(Command::Structures {
            command: StructuresCommand::Pole(args),
        }) => verdict::exit(structure_fe::pole(&args)),
        Some(Command::Structures {
            command: StructuresCommand::Points(args),
        }) => report(links_run::points(&args)),
        Some(Command::Structures {
            command: StructuresCommand::Link(args),
        }) => report(links_run::link(&args)),
        Some(Command::Structures {
            command: StructuresCommand::Feet(args),
        }) => report(feet_run::feet(&args)),
        Some(Command::Structures {
            command: StructuresCommand::Analyse(args),
        }) => structure_app_run::analyse(&args),
        Some(Command::Structures {
            command: StructuresCommand::Report(args),
        }) => structure_app_run::report(&args),
        Some(Command::Structures {
            command: StructuresCommand::MadeCases(args),
        }) => made_cases_run::made_cases(&args),
        Some(Command::Plugin { command }) => match command {
            PluginCommand::Info { dir } => plugin_info(&dir),
            PluginCommand::Check { dirs } => plugin_check(&dirs),
            PluginCommand::New { name, kind, out } => plugin_new(&name, &kind, out),
            PluginCommand::Wit { out } => plugin_wit(&out),
            PluginCommand::Points => plugin_points(),
            PluginCommand::Hash { dirs } => {
                let mut ok = true;
                for d in &dirs {
                    match plugin_hash(d) {
                        Ok((name, version, hash)) => println!("{name} {version} {hash}"),
                        Err(e) => {
                            eprintln!("{}: {e}", d.display());
                            ok = false;
                        }
                    }
                }
                if ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
        },
        Some(Command::Formats { plugin }) => report(io_run::formats(&plugin)),
        Some(Command::Code { command }) => report(code_run::run(command)),
        Some(Command::Surface { command }) => report(surface::run(command)),
        Some(Command::Thermal { command }) => thermal_run::run(command),
        Some(Command::Electrical { command }) => electrical_run::run(command),
        Some(Command::Serve {
            project,
            bind,
            advertise,
            code,
            keys,
            newcomers,
            seconds,
            invite,
            web,
            max_connections,
            max_per_address,
        }) => report(serve(
            &project,
            bind,
            advertise,
            code,
            keys,
            &newcomers,
            seconds,
            &invite,
            web,
            (max_connections, max_per_address),
        )),
        Some(Command::Import {
            file,
            format,
            into,
            out,
            options,
            plugin,
        }) => report(io_run::options(&options).and_then(|o| {
            io_run::import(&file, format.as_deref(), into.as_deref(), &out, &o, &plugin)
        })),
        Some(Command::Pointcloud { command }) => pointcloud(command),
        Some(Command::Crs { command }) => match crs(command) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Some(Command::Network { command }) => network_run::run(command),
        Some(Command::Synth { command }) => match synth_run::run(command) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Some(Command::Project { command }) => match project::run(command) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        },
        Some(Command::Lidar {
            command:
                LidarCommand::Info {
                    path,
                    classes,
                    scheme,
                },
        }) => lidar_info(&path, classes, scheme.as_deref()),
        Some(Command::Lidar {
            command: LidarCommand::Classify(args),
        }) => report(analysis_run::classify(args)),
        Some(Command::Lidar {
            command: LidarCommand::Vegetation(args),
        }) => verdict::exit(analysis_run::vegetation(*args)),
        Some(Command::Lidar {
            command: LidarCommand::FitWires(args),
        }) => report(analysis_run::fit_wires(*args)),
        Some(Command::Clearance { command }) => verdict::exit(analysis_run::clearance(command)),
    }
}

/// `ohl serve`: hosts the project, prints who joins and leaves.
#[allow(clippy::too_many_arguments)]
fn serve(
    project: &std::path::Path,
    bind: std::net::SocketAddr,
    advertise: Option<String>,
    code: Option<String>,
    keys: Option<std::path::PathBuf>,
    newcomers: &str,
    seconds: Option<u64>,
    invite: &[String],
    web: Option<u16>,
    (max_connections, max_per_address): (usize, usize),
) -> Result<(), String> {
    let newcomers = match newcomers {
        "none" => None,
        r => Some(ohl_session::Role::parse(r).map_err(|e| e.to_string())?),
    };
    // Personal invitations kept across restarts with --code: their key
    // beside the project.
    let keys = keys.or_else(|| {
        code.as_ref().map(|_| {
            let mut name = project.file_name().unwrap_or_default().to_os_string();
            name.push(".server-key");
            project.with_file_name(name)
        })
    });
    if let Some(k) = &keys {
        println!(
            "personal invitations from the key in {} (keep it private)",
            k.display()
        );
    }
    let admits = newcomers.is_some();
    let server = ohl_server::server::Server::start(
        project,
        ohl_server::server::Options {
            bind,
            advertise,
            code,
            keys,
            newcomers,
            web: web.map(|port| std::net::SocketAddr::new(bind.ip(), port)),
            max_connections,
            max_per_address,
        },
    )?;
    host(
        &project.display().to_string(),
        server,
        admits,
        invite,
        seconds,
        |_| {},
    )
}

/// Prints how to join a server running (`what` it hosts), who joins and
/// leaves; stops after `seconds` (default: when stopped). `newcomers`:
/// whether somebody it does not know may join, so that the general
/// invitation is one. `tick` runs every half second.
pub(crate) fn host(
    what: &str,
    server: ohl_server::server::Server,
    newcomers: bool,
    invite: &[String],
    seconds: Option<u64>,
    mut tick: impl FnMut(&ohl_server::server::Server),
) -> Result<(), String> {
    println!("hosting {what} on {}", server.local_addr);
    if newcomers {
        println!("invitation (newcomers): {}", server.invitation);
    }
    for user in invite {
        println!("invitation for {user}: {}", server.invitation_for(user));
    }
    if let Some(addr) = server.web_addr {
        let fp: Vec<String> = server
            .invitation
            .fingerprint
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect();
        println!(
            "web client on {addr} (HTTPS, self-signed certificate, SHA-256 {})",
            fp.join(":")
        );
        if newcomers && let Some(link) = server.web_link(None) {
            println!("web link (newcomers): {link}");
        }
        for user in invite {
            if let Some(link) = server.web_link(Some(user)) {
                println!("web link for {user}: {link}");
            }
        }
    }
    let started = std::time::Instant::now();
    let mut shown: Vec<String> = Vec::new();
    loop {
        if seconds.is_some_and(|s| started.elapsed().as_secs() >= s) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        tick(&server);
        let now: Vec<String> = server
            .peers()
            .iter()
            .map(|p| format!("{} ({})", p.user, p.role.as_str()))
            .collect();
        if now != shown {
            println!(
                "connected: {}",
                if now.is_empty() {
                    "nobody".into()
                } else {
                    now.join(", ")
                }
            );
            shown = now;
        }
    }
    server.stop();
    Ok(())
}

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn class_scheme(path: Option<&std::path::Path>) -> Result<ohl_lidar::ClassScheme, String> {
    match path {
        Some(p) => ohl_lidar::ClassScheme::load(p),
        None => Ok(ohl_lidar::ClassScheme::asprs()),
    }
}

fn lidar_info(path: &std::path::Path, classes: bool, scheme: Option<&std::path::Path>) -> ExitCode {
    let run = || -> Result<(), String> {
        let scheme = class_scheme(scheme)?;
        let tiles = ohl_lidar::tiles_in(path).map_err(|e| e.to_string())?;
        let (mut total, mut lo, mut hi) = (0u64, [f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for tile in &tiles {
            let info = ohl_lidar::tile_info(tile).map_err(|e| e.to_string())?;
            total += info.points;
            for k in 0..3 {
                lo[k] = lo[k].min(info.bounds[0][k]);
                hi[k] = hi[k].max(info.bounds[1][k]);
            }
        }
        println!("{} tiles, {total} points", tiles.len());
        println!(
            "bounds x {:.2} – {:.2}, y {:.2} – {:.2}, z {:.2} – {:.2}",
            lo[0], hi[0], lo[1], hi[1], lo[2], hi[2]
        );
        if classes {
            let started = std::time::Instant::now();
            let filter = ohl_lidar::GroundFilter {
                classes: vec![],
                ..Default::default()
            };
            let budget =
                ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(1800));
            let (_, stats) =
                ohl_lidar::read_ground(&tiles, &filter, &budget).map_err(|e| e.to_string())?;
            println!(
                "read {} points in {:.1?}",
                stats.points_read,
                started.elapsed()
            );
            println!("classes ({}):", scheme.name);
            for (class, n) in stats.classes.iter().enumerate().filter(|(_, n)| **n > 0) {
                let (name, roles) = scheme
                    .class(class as u8)
                    .map_or(("(not in the scheme)".to_owned(), String::new()), |c| {
                        (c.name.clone(), c.roles.join(", "))
                    });
                println!("  {class:>3} {n:>12}  {name:<48} {roles}");
            }
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn pointcloud(command: PointcloudCommand) -> ExitCode {
    let run = || -> Result<(), String> {
        match command {
            PointcloudCommand::Import {
                tiles,
                into,
                name,
                classes,
                crs,
                chunk,
                convert,
                overlap,
            } => {
                let overlap = ohl_pointcloud::overlap::Overlap::parse(&overlap)?;
                // A class scheme that cannot be used never stops the import:
                // the standard classes then (the points keep theirs).
                let scheme = match &classes {
                    Some(p) => match ohl_lidar::ClassScheme::text_for_import(p) {
                        Ok(text) => Some(text),
                        Err(e) => {
                            eprintln!(
                                "warning: class scheme not used ({e}): imported with the standard \
                                 classes; choose a scheme later in the application"
                            );
                            None
                        }
                    },
                    None => None,
                };
                let tiles = ohl_lidar::tiles_in(&tiles).map_err(|e| e.to_string())?;
                let session = ohl_session::Session::open(&into)
                    .ok()
                    .filter(|s| s.has_line());
                // Tiles far from the line: said so, read anyway.
                if let Some(s) = &session {
                    for w in ohl_lidar::far_tile_warnings(&tiles, s.line()) {
                        eprintln!("warning: {w}");
                    }
                }
                let mut store = ohl_pointcloud::Store::open(&into).map_err(|e| e.to_string())?;
                // The files' coordinate systems against the project's
                // (help review 2026-12-06, Q13).
                let label = store
                    .cloud(Some(name.as_str()))
                    .map_or(crs.clone(), |c| c.crs);
                let project =
                    ohl_lidar::crs::ProjectCrs::of_line(session.as_ref().map(|s| s.line()), &label);
                let _ = convert;
                let checked = ohl_lidar::crs::check_tiles(&tiles, &project)?;
                for w in &checked.notes {
                    eprintln!("warning: {w}");
                }
                let conversion = checked.conversion(&project)?;
                if let Some(from) = &checked.convert_from {
                    let shift = ohl_lidar::crs::largest_shift(from, &project.horizontal, &tiles);
                    eprintln!(
                        "{}",
                        ohl_lidar::crs::conversion_words(
                            from,
                            &project.horizontal,
                            checked.convert_exact,
                            shift
                        )
                    );
                }
                let moved = conversion
                    .as_ref()
                    .map(|t| move |p: &mut [[f64; 3]]| t.points(p));
                let crs = checked.label(&project, &crs);
                let started = std::time::Instant::now();
                // Exit clause, of each file: ~1 min per 10⁸ points; 2 h is
                // far beyond.
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(7200));
                let total = tiles.len();
                // The files over points already stored: said before (O41 C5).
                if let Ok(existing) = store.cloud(Some(name.as_str())) {
                    let feet = ohl_pointcloud::overlap::footprints(
                        &tiles,
                        moved.as_ref().map(|m| m as ohl_pointcloud::Move<'_>),
                    )
                    .map_err(|e| e.to_string())?;
                    let counts = store.overlap(&existing, &feet).map_err(|e| e.to_string())?;
                    if counts.total() > 0 {
                        eprintln!(
                            "overlap: {} points of \"{}\" lie in the files' footprints ({}); {}",
                            counts.total(),
                            existing.name,
                            counts
                                .per_class
                                .iter()
                                .map(|(c, n)| format!("class {c}: {n}"))
                                .collect::<Vec<_>>()
                                .join(", "),
                            match overlap {
                                ohl_pointcloud::overlap::Overlap::AddAll =>
                                    "every point added (--overlap skip-duplicates or replace otherwise)",
                                ohl_pointcloud::overlap::Overlap::SkipDuplicates =>
                                    "points already stored exactly are not added",
                                ohl_pointcloud::overlap::Overlap::Replace =>
                                    "they are withheld first (restorable), then every point added (NOT ON THE SAFE SIDE where a file does not cover its rectangle: old points there go from every check)",
                            }
                        );
                    }
                }
                let (cloud, stats, done) = store
                    .import_tiles_with(
                        &name,
                        &tiles,
                        &crs,
                        scheme.as_deref(),
                        chunk,
                        ohl_pointcloud::DEFAULT_SCALE,
                        moved.as_ref().map(|m| m as ohl_pointcloud::Move<'_>),
                        overlap,
                        &budget,
                        |k, tile, n| {
                            eprintln!(
                                "  [{}/{total}] {} ({n} points, {:.0?})",
                                k + 1,
                                tile.file_name()
                                    .map_or(String::new(), |f| f.to_string_lossy().into_owned()),
                                started.elapsed()
                            );
                        },
                    )
                    .map_err(|e| e.to_string())?;
                store
                    .add_notes(&cloud, &checked.notes)
                    .map_err(|e| e.to_string())?;
                let size = std::fs::metadata(&into).map_or(0, |m| m.len());
                println!(
                    "imported {} points from {} tiles into \"{}\" in {} ({:.1?}); cloud now {} points, file {:.0} MB",
                    stats.points_read,
                    stats.read,
                    cloud.name,
                    into.display(),
                    started.elapsed(),
                    cloud.points,
                    size as f64 / 1e6
                );
                let words = |m: &std::collections::BTreeMap<u8, u64>| {
                    m.iter()
                        .map(|(c, n)| format!("class {c}: {n}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                if !done.skipped.is_empty() {
                    println!(
                        "  skipped {} points already stored exactly ({})",
                        done.skipped.values().sum::<u64>(),
                        words(&done.skipped)
                    );
                }
                if !done.withheld.is_empty() {
                    println!(
                        "  withheld {} stored points in the files' footprints ({}): kept in the \
                         project, restorable (Edit LiDAR points › restore withheld)",
                        done.withheld.values().sum::<u64>(),
                        words(&done.withheld)
                    );
                }
            }
            PointcloudCommand::Export {
                file,
                out,
                name,
                classes,
                area,
            } => {
                let started = std::time::Instant::now();
                let store =
                    ohl_pointcloud::Store::open_read_only(&file).map_err(|e| e.to_string())?;
                let cloud = store.cloud(name.as_deref()).map_err(|e| e.to_string())?;
                // (A part of the points would be written without a word.)
                let missing = store.unfinished(&cloud).map_err(|e| e.to_string())?;
                ohl_pointcloud::importing::words(&missing).map_or(Ok(()), Err)?;
                let area = (area.len() == 4).then(|| ([area[0], area[1]], [area[2], area[3]]));
                // Exit clause: ~1 µs per point for LAZ; 2 h is far beyond.
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(7200));
                let classes = (!classes.is_empty()).then_some(classes.as_slice());
                let is_copc = out
                    .file_name()
                    .is_some_and(|f| f.to_string_lossy().to_lowercase().ends_with(".copc.laz"));
                let written = if is_copc {
                    store
                        .export_copc(&cloud, &out, classes, area, &budget)
                        .map_err(|e| e.to_string())?
                        .points
                } else {
                    store
                        .export_las(&cloud, &out, classes, area, &budget, |_, _| {})
                        .map_err(|e| e.to_string())?
                        .points_visited
                };
                store.unchanged().map_err(|e| {
                    // (As a file that was not finished.)
                    std::fs::remove_file(&out).ok();
                    e.to_string()
                })?;
                if let Some(text) = &cloud.class_scheme {
                    let ohlc = out.with_extension(ohl_lidar::classes::CLASS_FILE_EXTENSION);
                    std::fs::write(&ohlc, text).map_err(|e| format!("{}: {e}", ohlc.display()))?;
                }
                println!(
                    "{} points of \"{}\" written to {} in {:.1?}",
                    written,
                    cloud.name,
                    out.display(),
                    started.elapsed()
                );
                let missing = store.without(&cloud).map_err(|e| e.to_string())?;
                if let Some(n) = ohl_pointcloud::importing::without_note(&missing) {
                    println!("  {n}");
                }
            }
            PointcloudCommand::Info { file } if ohl_pointcloud::copc::is_copc(&file) => {
                let f = ohl_pointcloud::copc::CopcFile::open(&file)?;
                let [lo, hi] = f.bounds;
                println!(
                    "COPC {}: {} points, point format {}, scale {} m",
                    file.display(),
                    f.points,
                    f.point_format,
                    f.scale[0]
                );
                println!(
                    "  bounds {:.3}, {:.3}, {:.3} – {:.3}, {:.3}, {:.3}",
                    lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
                );
                println!(
                    "  octree: cube of {:.1} m around {:.3}, {:.3}, {:.3}; {} nodes, depth {}; \
                     spacing {:.3} m at the root",
                    2.0 * f.info.halfsize,
                    f.info.center[0],
                    f.info.center[1],
                    f.info.center[2],
                    f.nodes.len(),
                    f.depth(),
                    f.info.spacing
                );
                println!("  level      nodes       points   spacing m");
                for (depth, nodes, points) in f.levels() {
                    println!(
                        "  {depth:>5} {nodes:>10} {points:>12}   {:>9.3}",
                        f.spacing(depth)
                    );
                }
            }
            PointcloudCommand::Info { file } => {
                let store =
                    ohl_pointcloud::Store::open_read_only(&file).map_err(|e| e.to_string())?;
                for cloud in store.clouds().map_err(|e| e.to_string())? {
                    let scheme = match &cloud.class_scheme {
                        Some(text) => ohl_lidar::ClassScheme::parse(text)?,
                        None => ohl_lidar::ClassScheme::asprs(),
                    };
                    println!(
                        "\"{}\": {} points, {} m chunks, scale {} m, {} — classes: {}",
                        cloud.name,
                        cloud.points,
                        cloud.chunk_size,
                        cloud.scale,
                        cloud.crs,
                        scheme.name
                    );
                    for n in store.notes(&cloud).map_err(|e| e.to_string())? {
                        println!("  note: {n}");
                    }
                    let missing = store.unfinished(&cloud).map_err(|e| e.to_string())?;
                    if let Some(why) = ohl_pointcloud::importing::words(&missing) {
                        println!("  NOT WHOLE: {why}");
                        for f in &missing {
                            println!("    {f}");
                        }
                    }
                    let without = store.without(&cloud).map_err(|e| e.to_string())?;
                    if let Some(n) = ohl_pointcloud::importing::without_note(&without) {
                        println!("  {n}");
                        for f in &without {
                            println!("    {f}");
                        }
                    }
                    let lod = store.has_lod(&cloud).map_err(|e| e.to_string())?;
                    println!(
                        "  levels of detail: {}",
                        if lod {
                            "stored"
                        } else {
                            "missing (`ohl pointcloud octree` builds them)"
                        }
                    );
                    for (class, n) in store.class_counts(&cloud).map_err(|e| e.to_string())? {
                        let (cname, roles) = scheme
                            .class(class)
                            .map_or(("(not in the scheme)".to_owned(), String::new()), |c| {
                                (c.name.clone(), c.roles.join(", "))
                            });
                        println!("  {class:>3} {n:>12}  {cname:<48} {roles}");
                    }
                    // Withheld points (O41): kept, gone for every reader.
                    let withheld = store.withheld_counts(&cloud).map_err(|e| e.to_string())?;
                    if !withheld.is_empty() {
                        let n: u64 = withheld.iter().map(|c| c.1).sum();
                        println!(
                            "  withheld: {n} points (deleted as withheld, kept in the project; \
                             not read by any check, view or export; undo restores them)"
                        );
                        for (class, n) in withheld {
                            println!("  {class:>3} {n:>12}  withheld");
                        }
                    }
                }
                store.unchanged().map_err(|e| e.to_string())?;
            }
            PointcloudCommand::Dedup {
                file,
                name,
                report_only,
                user,
                examples,
            } => pointcloud_dedup::run(&file, name.as_deref(), report_only, user, examples)?,
            PointcloudCommand::Without { file, name, yes } => {
                without_files(&file, name.as_deref(), yes)?;
            }
            PointcloudCommand::Octree { file, name } => {
                let mut store = ohl_pointcloud::Store::open(&file).map_err(|e| e.to_string())?;
                let clouds: Vec<_> = store
                    .clouds()
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .filter(|c| name.as_ref().is_none_or(|n| &c.name == n))
                    .collect();
                if clouds.is_empty() {
                    return Err(format!("{}: no such point cloud", file.display()));
                }
                // Exit clause: ~30 ns per point; 2 h is far beyond.
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(7200));
                for cloud in clouds {
                    let started = std::time::Instant::now();
                    let n = store
                        .build_lod(&cloud, &budget, |done, all| {
                            eprint!("\r  \"{}\": {done}/{all} blocks", cloud.name);
                        })
                        .map_err(|e| e.to_string())?;
                    if n > 0 {
                        eprintln!();
                    }
                    println!(
                        "\"{}\": levels of detail of {n} blocks built in {:.1?}{}",
                        cloud.name,
                        started.elapsed(),
                        if n == 0 { " (all there already)" } else { "" }
                    );
                }
            }
            PointcloudCommand::Index { file, name } => {
                let mut store = ohl_pointcloud::Store::open(&file).map_err(|e| e.to_string())?;
                let clouds: Vec<_> = store
                    .clouds()
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .filter(|c| name.as_ref().is_none_or(|n| &c.name == n))
                    .collect();
                if clouds.is_empty() {
                    return Err(format!("{}: no such point cloud", file.display()));
                }
                let started = std::time::Instant::now();
                let made = store.index_blocks().map_err(|e| e.to_string())?;
                println!(
                    "index of the blocks {} in {:.1?}",
                    if made { "made" } else { "there already" },
                    started.elapsed()
                );
                // Exit clause: ~0.3 ns per byte of points; 2 h is far beyond.
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(7200));
                // Progress on one line rewritten at a terminal; else a line
                // every tenth (not hundreds of rewrites on one line).
                let terminal = std::io::IsTerminal::is_terminal(&std::io::stderr());
                for cloud in clouds {
                    let started = std::time::Instant::now();
                    let mut tenth = 0;
                    let n = store
                        .digest_blocks(&cloud, &budget, |done, all| {
                            if terminal {
                                eprint!("\r  \"{}\": {done}/{all} blocks", cloud.name);
                            } else if let Some(t) = progress_tenth(done, all, tenth) {
                                tenth = t;
                                eprintln!("  \"{}\": {done}/{all} blocks", cloud.name);
                            }
                        })
                        .map_err(|e| e.to_string())?;
                    if n > 0 && terminal {
                        eprintln!();
                    }
                    println!(
                        "\"{}\": digests of {n} blocks kept in {:.1?}{}",
                        cloud.name,
                        started.elapsed(),
                        if n == 0 { " (all there already)" } else { "" }
                    );
                }
            }
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `ohl pointcloud without`: names the files of an import cut off that are
/// not in the cloud and, with `yes`, goes on without them.
fn without_files(file: &Path, name: Option<&str>, yes: bool) -> Result<(), String> {
    if !file.is_file() {
        return Err(format!("{} is not there", file.display()));
    }
    let mut store = ohl_pointcloud::Store::open(file).map_err(|e| e.to_string())?;
    let cloud = store.cloud(name).map_err(|e| e.to_string())?;
    let files = store.unfinished(&cloud).map_err(|e| e.to_string())?;
    if files.is_empty() {
        println!("\"{}\": no file of an import is waited for", cloud.name);
        return Ok(());
    }
    println!("\"{}\": of an import, not in the project:", cloud.name);
    for f in &files {
        println!("  {f}");
    }
    if !yes {
        println!(
            "nothing changed. If you still have them, import them again. If they are lost for \
             good, --yes goes on without them: every result on the points then says NOT ALL \
             CHECKED and names them, until they are imported"
        );
        return Ok(());
    }
    store
        .go_on_without(&cloud, &files)
        .map_err(|e| e.to_string())?;
    println!(
        "gone on without them. Every result on the points says NOT ALL CHECKED and names them, \
         until they are imported"
    );
    Ok(())
}

fn crs(command: CrsCommand) -> Result<(), String> {
    use ohl_crs::{Crs, Heights, Transformation};
    match command {
        CrsCommand::Info { spec } => {
            let c = Crs::parse(&spec)?;
            println!("{}", c.name());
            println!("  {}", c.definition());
            println!(
                "  {}",
                if c.is_geographic() {
                    "geographic: longitude, latitude in degrees"
                } else {
                    "projected"
                }
            );
        }
        CrsCommand::Transform {
            from,
            to,
            ellipsoidal,
            values,
            points,
        } => {
            if !(points == 2 || points == 3) || values.len() % points != 0 {
                return Err(format!("give the coordinates as groups of {points} values"));
            }
            let t = Transformation::new(
                &Crs::parse(&from)?,
                &Crs::parse(&to)?,
                if ellipsoidal {
                    Heights::Ellipsoidal
                } else {
                    Heights::Keep
                },
            );
            let mut pts: Vec<[f64; 3]> = values
                .chunks(points)
                .map(|c| [c[0], c[1], c.get(2).copied().unwrap_or(0.0)])
                .collect();
            t.points(&mut pts)?;
            for p in pts {
                if points == 3 {
                    println!("{:.9} {:.9} {:.4}", p[0], p[1], p[2]);
                } else {
                    println!("{:.9} {:.9}", p[0], p[1]);
                }
            }
        }
        CrsCommand::Line {
            file,
            from,
            to,
            out,
        } => {
            let mut line = ohl_line::Line::load(&file).map_err(|e| e.to_string())?;
            let from = Crs::parse(from.as_deref().unwrap_or(&line.crs))
                .map_err(|e| format!("{e} (the line's crs is \"{}\"; give --from)", line.crs))?;
            let to = Crs::parse(&to)?;
            if from.is_geographic() || to.is_geographic() {
                return Err(
                    "lines are designed in a projected coordinate system in metres; choose projected systems"
                        .into(),
                );
            }
            let t = Transformation::new(&from, &to, Heights::Keep);
            line.transform_coordinates(|pts| t.points(pts))?;
            line.crs = to.name().to_owned();
            line.validate().map_err(|e| e.to_string())?;
            std::fs::write(&out, line.to_json()).map_err(|e| format!("{}: {e}", out.display()))?;
            println!(
                "{} → {}: {} structures moved; wrote {} (grid distances change with the projection's scale: check spans and stringing)",
                from.name(),
                to.name(),
                line.structures.len(),
                out.display()
            );
        }
    }
    Ok(())
}

fn print_info() {
    println!("OpenOHL {} (ohl)", env!("CARGO_PKG_VERSION"));
    println!("core    {}", ohl_core::VERSION);
    println!("license AGPL-3.0-or-later (plugin interface: MPL-2.0)");
}

fn sagtension(job: &std::path::Path, units: Units, csv: Option<&std::path::Path>) -> ExitCode {
    let units = match units {
        Units::Metric => UnitSystem::Metric,
        Units::Us => UnitSystem::UsCustomary,
    };
    match sagtension_job::run(job, units) {
        Ok(output) => {
            print!("{}", output.report);
            if let Some(path) = csv {
                let Some(chart) = output.chart_csv else {
                    eprintln!("error: --csv given but the job has no [chart] section");
                    return ExitCode::FAILURE;
                };
                if let Err(error) = std::fs::write(path, chart) {
                    eprintln!("error: cannot write {}: {error}", path.display());
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `--blocks`: `sheaves` or `equal_h`.
fn parse_blocks(text: &str) -> Result<ohl_line::InTheBlocks, String> {
    ohl_line::InTheBlocks::parse(text)
        .ok_or_else(|| format!("\"{text}\": write sheaves or equal_h"))
}

/// `--loads-per`: `stretched` or `unstretched`.
fn parse_loads_per(text: &str) -> Result<ohl_line::LoadsPer, String> {
    ohl_line::LoadsPer::parse(text)
        .ok_or_else(|| format!("\"{text}\": write stretched or unstretched"))
}

/// `ohl line`, and with `drawing_specs` `ohl drawing`: the line solved
/// once, then each spec's drawings written in order; with `one_pdf` (a
/// plan set's name) every sheet of them also in one PDF `<name>.pdf` in
/// the first spec's folder.
fn line(args: &LineArgs, drawing_specs: &[DrawingSpec], one_pdf: Option<&str>) -> ExitCode {
    // A project's own libraries (unless given), and its own weather case,
    // load case and rule files by name; the working copies are removed
    // when `libs` is dropped, at the end.
    let given = project::GivenLibraries {
        cables: args.library.as_deref(),
        structures: args.structures.as_deref(),
        insulators: args.insulators.as_deref(),
        sections: args.sections.as_deref(),
    };
    let libs = match project::Libraries::resolve(&args.file, given) {
        Ok(l) => l,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let own = |kind: &str, p: &Option<PathBuf>| p.as_deref().map(|p| libs.named(kind, p).0);
    let resolved = LineArgs {
        library: Some(libs.cables.clone()),
        structures: Some(libs.structures.clone()),
        insulators: Some(libs.insulators.clone()),
        sections: libs.sections.clone(),
        weather: own("weather", &args.weather),
        load_cases: own("loadcases", &args.load_cases),
        rules: own("rules", &args.rules),
        ..args.clone()
    };
    let args = &resolved;
    libs.print(&["cables", "structures", "insulators", "sections"]);
    let LineArgs {
        file,
        library,
        structures: structure_dir_arg,
        sections: sections_arg,
        insulators: insulator_dir,
        temperature: _,
        wind_pressure: _,
        wind_from: _,
        ice_thickness: _,
        ice_load: _,
        loads_per,
        blocks,
        ice_density: _,
        weather,
        case: _,
        tag: _,
        html,
        csv,
        spans_csv,
        load_cases: _,
        loads_csv: _,
        usage_csv: _,
        stations,
        terrain,
        lidar,
        pointcloud,
        lidar_classes,
        ground_role,
        corridor,
        max_edge,
        thin,
        held_points,
        held_ground,
        time_limit,
        clearance,
        rules,
        other_line,
        routes,
        alignments,
        clearance_csv,
        drawings,
        hscale,
        vscale,
        side_offset,
        plan_width,
        plan_scale,
        page,
        break_clearance,
        logo,
        sheet_template,
        field,
        fields,
        revision,
        orientation: _,
        paper_sizes: _,
        mixed_sizes: _,
        same_paper,
        corridor_width,
        profile_lines,
        profile_distance,
        profile_circuits,
        sheet_lidar_classes,
        versions: _,
        role,
        conductor_clearance,
        no_bands,
        plan_drawings,
        plan_orthophoto,
        no_plan_backgrounds,
        plan_background_dpi,
        key_map_drawings,
        key_map_orthophoto,
        backgrounds,
        export,
        export_options,
        plugin,
        structures_as,
        calculation_level,
        structure_reference,
        solve_reference,
        save_reference,
        keep_reference,
        local_rules,
    } = args;
    use ohl_core::files::shipped_library;

    let library = &library.clone().unwrap_or_else(|| shipped_library("cables"));
    let insulator_dir = &insulator_dir
        .clone()
        .unwrap_or_else(|| shipped_library("insulators"));
    use ohl_weather::WeatherCase;
    // Pylon files: given, else the project's Structures/ folder, else the
    // shared library.
    let structure_dir: &std::path::Path =
        &project::structures_dir(file, structure_dir_arg.as_deref());

    let run = || -> Result<Verdict, String> {
        let (mut line, types) = project::load_resolved(file, structure_dir, insulator_dir)?;
        // The ice and wind per stretched or unstretched metre (2026-10-21):
        // the command line's choice over the file's, said in the header.
        if let Some(per) = loads_per {
            line.solver.loads_per = *per;
        }
        if let Some(b) = blocks {
            line.solver.blocks = *b;
        }
        println!(
            "calculation: {}; {}",
            line.solver.loads_per.describe(),
            line.solver.blocks.describe()
        );
        // The structures in the wire solve (the calculation level): the
        // command line's over the file's.
        if let Some(s) = structures_as {
            line.solver.structures = *s;
        }
        if let Some(level) = calculation_level {
            line.solver.structures = ohl_line::StructuresInSolve::of_level(*level);
        }
        let level = line.solver.structures.level();
        if level != ohl_line::solve::flexible::CalculationLevel::Rigid {
            println!(
                "calculation level {}: {}",
                level.number(),
                line.solver.structures.describe()
            );
        }
        let library = ohl_cables::Library::load(library).map_err(|e| e.to_string())?;
        for w in ohl_cables::mechanics::library_warnings(&library) {
            eprintln!("warning: wire library: {w}");
        }
        // Formats first: a wrong format or plugin fails before solving.
        let export_options = io_run::options(export_options)?;
        let mut formats = if export.is_empty() {
            None
        } else {
            Some(io_run::registry(plugin)?)
        };
        let cases = weather_cases(args, &mut line)?;
        // The reference state of the structures (plan of 2026-11-15,
        // phase 5b): solved for the run when asked, else checked against
        // the libraries and every weather case of the file.
        if line.reference.is_some() || line.has_foot_movements() || solve_reference.is_some() {
            let all = match weather {
                Some(p) => ohl_weather::WeatherCases::load(p)?.cases,
                None => cases.clone(),
            };
            let sections = match sections_arg
                .clone()
                .or_else(|| Some(file.parent()?.join("Sections")).filter(|d| d.is_dir()))
            {
                Some(p) => ohl_sections::SectionLibrary::load(&p)?,
                None => ohl_sections::SectionLibrary::default(),
            };
            match solve_reference {
                Some(case) => reference_run::solve(
                    &mut line,
                    &library,
                    &types,
                    &sections,
                    &all,
                    case,
                    *structure_reference,
                    save_reference.as_deref(),
                    keep_reference.as_deref().map(|u| (file.as_path(), u)),
                )?,
                None => reference_run::check(
                    &mut line,
                    &library,
                    &types,
                    &sections,
                    &all,
                    *structure_reference,
                ),
            }
        }
        // Report tables for the table formats (XLSX).
        let mut extra_tables = Vec::new();
        structure_loads_report(args, &line, &library, &types, &mut extra_tables)?;
        if *stations {
            print_stations(&line)?;
        }
        let on = ohl_clearance::CheckScope {
            routes: routes.clone(),
            alignments: alignments.clone(),
            ..Default::default()
        };
        // The routes and alignments chosen only (decided 2026-10-27).
        let scope = if routes.is_empty() && alignments.is_empty() {
            None
        } else {
            zones_run::known_routes(
                &line,
                routes,
                alignments,
                ["--clearance-route", "--clearance-alignment"],
            )?;
            Some(line.wires_on(routes, alignments))
        };
        let mut prepared = clearance_run::prepare(
            &line,
            &clearance_run::Options {
                terrain: terrain.as_deref(),
                lidar: lidar.as_deref(),
                pointcloud: pointcloud.as_deref(),
                lidar_classes: lidar_classes.as_deref(),
                ground_role,
                corridor: *corridor,
                corridor_option: Some("--corridor"),
                max_edge: *max_edge,
                thin: *thin,
                rules: rules.as_deref(),
                clearance: *clearance,
                cases: &cases,
                wires: &ohl_clearance::WiresChecked::of(&line, &on, None),
                other_lines: other_line,
                structures: structure_dir,
                insulators: insulator_dir,
                given,
                project: (file.extension().and_then(|e| e.to_str()) == Some("ohl"))
                    .then_some(file.as_path()),
                scope,
                // (The viewer and the drawings show the ground.)
                whole_ground: html.is_some() || drawings.is_some() || !drawing_specs.is_empty(),
                held_ground: clearance_run::in_pieces(*held_ground),
                held: *held_points,
                time_limit: time_limit.map(std::time::Duration::from_secs),
            },
        )?;
        if let Some(p) = weather {
            prepared.see_cases(&ohl_weather::WeatherCases::load(p)?.cases);
        }
        // The structures' local conditions, which it leaves out: the wind
        // for strength of its tensions, for clearances of its rules.
        let mut local = local::ignored(
            &line,
            ohl_line::local::Purpose::Strength,
            &cases,
            "The tensions, sags and drawings of this command never take them (--local: its \
             clearance rules do); `ohl tensions --local` does",
        );
        let (rules_line, _, said) = prepared.take_local(&line, &library, &cases, *local_rules);
        // Its rules on wires of their own: solved again for them.
        let own_wires = rules_line != line;
        if !prepared.rules().is_empty() {
            for n in said {
                if !local.contains(&n) {
                    local.push(n);
                }
            }
        }
        for n in &local {
            println!("note: {n}");
        }
        // With routes or alignments chosen for the rules only their sections
        // are solved, unless something asked for shows every section, or the
        // structures' own give joins them all.
        let every = prepared.rules().is_empty()
            || html.is_some()
            || csv.is_some()
            || spans_csv.is_some()
            || drawings.is_some()
            || !drawing_specs.is_empty()
            || !export.is_empty()
            || level.flexible();
        prepared.look_beside(&rules_line, &cases);
        if let Some(words) = (!every).then(|| prepared.solve_chosen(&line)).flatten() {
            println!("note: {words}");
        }
        // More points than are held: checked before the cases are gone
        // through, a stretch at a time.
        rule_stretches::check_ahead(&mut prepared, &rules_line, &library, &cases)?;
        let mut clearance_rows = String::from(clearance_run::CSV_HEADER);
        // Outputs (viewer, CSV, drawings) show the first case.
        let mut first: Option<(WeatherCase, Vec<ohl_line::solve::SectionShape>)> = None;
        // Every case's solution, for the drawings (one trace per case).
        let mut solved_cases: Vec<(
            WeatherCase,
            Vec<ohl_line::solve::SectionShape>,
            Vec<ohl_line::jumper::JumperShape>,
        )> = Vec::new();
        // The calculations the clearance rules ask, each once (2026-11-01).
        let all_rules = prepared.rules().to_vec();
        let groups = ohl_clearance::calculation::of_rules(&all_rules);
        let mut case_wires: Vec<Vec<clearance_run::CaseWires>> =
            groups.iter().map(|_| Vec::new()).collect();
        let mut envelope = ohl_clearance::Envelope::default();
        // Sections not solved, by the line's calculation or a rule's own.
        let mut rules_not_solved: Vec<String> = Vec::new();
        let mut extras = ohl_line::export::ViewerExtras::default();
        let mut failed: solved::Failed = Vec::new();
        // What of the line is not drawn for it, case by case.
        let mut own_not_drawn = NotDrawn::new();
        // What the wires' solve leaves out, said once (the sections' own
        // flags with each case): of what is solved, where that is not the
        // whole line.
        let chosen = prepared.chosen.as_ref();
        let on = chosen.map(chosen::Chosen::sections);
        let part = chosen.map(|c| c.part(&line));
        let mut out = ohl_clearance::solve_notes::of(
            part.as_ref().map_or(&line, |p| &p.line),
            Some(&library),
            [],
            ohl_clearance::solve_notes::Check {
                sections: on,
                ..ohl_clearance::solve_notes::Check::FORCES
            },
        );
        out.extend(ohl_clearance::solve_notes::wire_note(
            &line,
            ohl_clearance::solve_notes::Computed::Wires,
            &|section, _| on.is_none_or(|on| on.contains(section)),
        ));
        out.extend(ohl_loads::jumper_notes::on_jumper_note(
            part.as_ref().map_or(&line, |p| &p.line),
        ));
        if !all_rules.is_empty() {
            let part = chosen.map(|c| c.part(&rules_line));
            ohl_clearance::solve_notes::add(
                &mut out,
                ohl_clearance::solve_notes::of(
                    part.as_ref().map_or(&rules_line, |p| &p.line),
                    Some(&library),
                    [],
                    ohl_clearance::solve_notes::Check {
                        every_set: true,
                        sections: chosen.map(chosen::Chosen::sections_read),
                        ..ohl_clearance::solve_notes::Check::below(&groups)
                    },
                ),
            );
        }
        for n in out.iter().filter(|n| !local.contains(n)) {
            println!("note: {n}");
        }
        // The sections strung to a value after creep or after load, or by
        // catenary constant: the initial tension worked back, said beside
        // the value given (the structures' loads follow from it; roadmap
        // O22 item 3).
        for n in ohl_line::solve::final_stringing_notes(
            part.as_ref().map_or(&line, |p| &p.line),
            &library,
            &ohl_wirefe::default_fe_budget(),
        ) {
            // ("section S1: …", an id may hold ": " itself.)
            let id = |s: &&ohl_line::Section| n.starts_with(&format!("section {}: ", s.id));
            let other = (part.as_ref())
                .and_then(|p| p.line.sections.iter().find(id).map(|s| !p.section(&s.id)));
            if other != Some(true) {
                println!("stringing: {n}");
            }
        }
        for case in &cases {
            let ahead = (!own_wires).then(|| prepared.solved_ahead(case)).flatten();
            let solved::Raw {
                part,
                sections: results,
                jumpers: jumper_results,
                took: elapsed,
            } = ahead.unwrap_or_else(|| prepared.raw(&line, &library, case));
            let part = part.as_ref();
            println!(
                "{}: {} structures, {} sections — case \"{}\": {}",
                line.name,
                line.structures.len(),
                line.sections.len(),
                case.name,
                case.summary()
            );
            if case.wind_pressure.si() > 0.0 {
                let listed = |s: &&ohl_line::Section| {
                    s.has_local_wind() && part.is_none_or(|p| p.section(&s.id))
                };
                for s in line.sections.iter().filter(listed) {
                    println!(
                        "  local winds of {} (factor by span): {}",
                        s.id,
                        s.wind_factors_text()
                    );
                }
            }
            println!(
                "  {:<12} {:<22} {:>5} {:>12} {:>10} {:>6}",
                "section", "circuit / phase", "spans", "max T (kN)", "max sag", "iter"
            );
            let before = failed.len();
            // (With some chosen: what does not solve of those compared with
            // them.)
            let mut beside: solved::Failed = Vec::new();
            let shapes = print_sections(
                &line,
                part,
                &library,
                case,
                results,
                (&mut failed, &mut beside),
            );
            let sections_failed = failed.len() - before;
            let listed =
                |s: &&ohl_line::solve::SectionShape| part.is_none_or(|p| p.section(&s.section));
            println!(
                "solved {} of {} sections{} in {elapsed:.1?}",
                shapes.iter().filter(listed).count(),
                part.map_or(line.sections.len(), |p| p.sections()),
                if part.is_some() { " chosen" } else { "" }
            );
            let jumpers = print_jumpers(&line, part, jumper_results, (&mut failed, &mut beside));
            // What the clearances below miss for it (2027-01-01: the sections
            // and jumpers checked too, before only those beside them).
            let written = !all_rules.is_empty() || clearance_csv.is_some();
            if written && !own_wires && groups.contains(&None) {
                let (sections, jumpers) = failed[before..].split_at(sections_failed);
                let of = |what: &'static str, key: &'static str, list: &[(String, String)]| {
                    (list.iter())
                        .map(|(id, e)| (format!("{key}{id}"), format!("{what} {id}"), e.clone()))
                        .collect::<Vec<_>>()
                };
                let all = [
                    of("section", "", sections),
                    of("jumper", "jumper:", jumpers),
                ]
                .concat();
                let (own, others): (Vec<_>, Vec<_>) =
                    all.into_iter().partition(|(key, ..)| prepared.takes(key));
                for (_, name, e) in own {
                    rules_not_solved.push(format!("\"{}\": {name} not solved: {e}", case.name));
                }
                let others = (others.into_iter())
                    .filter(|(key, ..)| prepared.reads(key))
                    .map(|(_, name, e)| (name, e));
                for (name, e) in others.chain(beside) {
                    rules_not_solved.push(format!(
                        "\"{}\": {name}, to compare the wires chosen with: not solved: {e}",
                        case.name
                    ));
                }
            }
            own_not_drawn.extend(ohl_drawing::not_drawn(
                &line.name,
                &case.name,
                &failed[before..],
            ));
            // The rules by calculation (decided 2026-11-01): each group on
            // the wires solved by its own (none: the sections' own, as
            // printed above).
            for (g, calc) in groups.iter().copied().enumerate() {
                prepared.turn_to(&all_rules, calc);
                let (own_shapes, own_jumpers);
                let l = ohl_clearance::calculation::line_for(&rules_line, calc);
                let (gs, gj) = match calc {
                    None if !own_wires => (&shapes, &jumpers),
                    _ => {
                        let ((ss, mut failed), (js, jumpers)) = prepared.solved(&l, &library, case);
                        failed.extend(jumpers);
                        for (id, e) in failed {
                            let by = calc.map_or("the rules' own solve".into(), |c| c.label());
                            println!("  {id} by {by}: not solved: {e}");
                            rules_not_solved
                                .push(format!("\"{}\": {id} by {by}: not solved: {e}", case.name));
                        }
                        (own_shapes, own_jumpers) = (ss, js);
                        (&own_shapes, &own_jumpers)
                    }
                };
                case_wires[g].push(clearance_run::check(
                    &l,
                    &library,
                    case,
                    gs,
                    gj,
                    &mut prepared,
                    &mut clearance_rows,
                    &mut extras,
                    &mut envelope,
                )?);
            }
            prepared.set_rules(all_rules.clone());
            solved_cases.push((case.clone(), shapes.clone(), jumpers.clone()));
            if first.is_none() {
                extras.jumpers = jumpers;
                first = Some((case.clone(), shapes));
            }
        }
        // The cases again at the line's calculation level (plan of
        // 2026-11-15, phases 3 and 5): printed after the rigid tables.
        if level != ohl_line::solve::flexible::CalculationLevel::Rigid {
            let sections = match sections_arg
                .clone()
                .or_else(|| Some(file.parent()?.join("Sections")).filter(|d| d.is_dir()))
            {
                Some(p) => ohl_sections::SectionLibrary::load(&p)?,
                None => ohl_sections::SectionLibrary::default(),
            };
            flexible_run::report(&line, &library, &types, &sections, &cases, level);
        }
        for (g, calc) in groups.iter().copied().enumerate() {
            prepared.turn_to(&all_rules, calc);
            clearance_run::cross_cases(
                &rules_line,
                &prepared,
                &case_wires[g],
                &mut clearance_rows,
                &mut extras,
                &mut envelope,
            );
            // Under each other set of the sections on routes of different
            // parameters: the worst governs.
            let again = clearance_run::check_again(
                &rules_line,
                &library,
                &cases,
                calc,
                &mut prepared,
                &case_wires[g],
                &mut clearance_rows,
                &mut extras,
                &mut envelope,
                &mut rules_not_solved,
            )?;
            case_wires[g].extend(again);
        }
        prepared.set_rules(all_rules.clone());
        clearance_run::envelope_report(
            &prepared,
            &envelope,
            &mut clearance_rows,
            &line,
            case_wires.iter().flatten().flat_map(|c| &c.wires.all),
        );
        for n in clearance_run::still_shape_notes(case_wires.iter().flatten()) {
            println!("note: {n}");
        }
        // What the rules did not check (2026-12-24).
        let mut not_checked = clearance_run::not_checked(&prepared, case_wires.iter().flatten());
        for text in rules_not_solved {
            not_checked.other(text);
        }
        clearance_run::report_not_checked(&line, &not_checked, &mut clearance_rows);
        // A drawing is no check; nor is a rule that asks for no distance
        // (the lowest ground clearance, said without rules).
        let checks = drawing_specs.is_empty()
            && prepared
                .rules()
                .iter()
                .any(|r| r.vertical.is_some() || r.radial.is_some());
        let verdict = if checks {
            let below: usize = (0..prepared.rules().len())
                .map(|k| envelope.violations(k).len())
                .sum();
            let said = [&local[..], &out[..], prepared.said()].concat();
            let open = ohl_clearance::not_checked::left_out(&said);
            if open > 0 && not_checked.is_empty() {
                println!("{}", crate::verdict::see_the_notes(open));
            }
            Verdict::with_notes(below, not_checked.entries().len(), &said)
        } else {
            Verdict::Kept
        };
        let (first_case, shapes) = first.expect("at least one case");
        if cases.len() > 1 && (html.is_some() || csv.is_some() || spans_csv.is_some()) {
            println!(
                "viewer and wire CSVs show the first case, \"{}\" (violation markers of all cases); drawings show every case",
                first_case.name
            );
        }
        if let Some(path) = clearance_csv {
            std::fs::write(path, &clearance_rows)
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        if let Some(g) = prepared
            .whole_ground()
            .filter(|g| g.num_triangles() <= ohl_line::export::MAX_VIEWER_TRIANGLES)
        {
            extras.ground = Some(g.mesh());
        }
        let ground = prepared.whole_ground();
        // --drawings: SVG and profile CSV of every route, as before;
        // `ohl drawing`: what it asks for.
        let legacy = drawings.as_ref().map(|dir| DrawingSpec {
            routes: Vec::new(),
            export: ohl_drawing::export::Export {
                formats: vec![
                    ohl_drawing::export::Format::Svg,
                    ohl_drawing::export::Format::Csv,
                ],
                ..Default::default()
            },
            from: Vec::new(),
            to: Vec::new(),
            profile_only: false,
            plan_view: None,
            sheets: true,
            template: None,
            page: None,
            scales: (None, None),
            plans: Vec::new(),
            map_scales: (10_000.0, 1000.0),
            elevations: Default::default(),
            isoclearance: None,
            out: dir.clone(),
        });
        // Structures at levels 2 and 3: their members on their own layer
        // (profiles from the cross-section library the checks read).
        let bodies = if legacy.is_some() || !drawing_specs.is_empty() {
            let sections = match sections_arg
                .clone()
                .or_else(|| Some(file.parent()?.join("Sections")).filter(|d| d.is_dir()))
            {
                // Drawn only: a library that does not read leaves models
                // naming its sections unread (their members not drawn).
                Some(p) => ohl_sections::SectionLibrary::load(&p).unwrap_or_else(|e| {
                    eprintln!("warning: cross-section library not read for the drawings: {e}");
                    ohl_sections::SectionLibrary::default()
                }),
                None => ohl_sections::SectionLibrary::default(),
            };
            crate::project::bodies_with_legs(
                ohl_structures_fe::drawn::Bodies::load(&types, &sections),
                &line,
                &types,
                &sections,
            )
        } else {
            ohl_structures_fe::drawn::Bodies::default()
        };
        let versions = ohl_loads::route_types::TypeVersions::of(&line);
        let members = |line: &ohl_line::Line, id: &str| {
            let st = line.structure(id)?;
            let b = bodies.get_placed(versions.type_of(st)?, st.extension.as_deref(), &st.legs)?;
            let at = ohl_line::links::feet(st);
            Some(b.placed_lines(at, st.orientation_deg)).filter(|l| !l.is_empty())
        };
        // Poles at levels 2 and 3: their outline on the same layer.
        let poles = |line: &ohl_line::Line, id: &str| {
            let st = line.structure(id)?;
            let b = bodies.get_placed(versions.type_of(st)?, st.extension.as_deref(), &st.legs)?;
            let at = ohl_line::links::feet(st);
            Some(b.placed_pole_rings(at, st.orientation_deg)).filter(|r| !r.is_empty())
        };
        let equipment = ohl_bom::equipment::OfLine::read(&line, &types, |s| versions.type_of(s));
        let tops = ohl_reports::heights::Tops::of_line(&line, &types);
        // A plan set's one PDF: the sheets of every drawing, in order.
        let mut set_pages: Vec<ohl_drawing::model::Drawing> = Vec::new();
        for spec in legacy.iter().chain(drawing_specs) {
            let sheet_template = spec.template.as_ref().or(sheet_template.as_ref());
            let page = spec.page.as_deref().or(page.as_deref());
            let (hscale, vscale) = (
                &spec.scales.0.unwrap_or(*hscale),
                &spec.scales.1.unwrap_or(*vscale),
            );
            let logos = logo
                .iter()
                .map(|spec| {
                    let (file, width) = match spec.rsplit_once(':') {
                        Some((f, w)) if w.parse::<f64>().is_ok() => (f, w.parse().unwrap_or(30.0)),
                        _ => (spec.as_str(), 30.0),
                    };
                    ohl_drawing::Logo::from_file(std::path::Path::new(file), width)
                })
                .collect::<Result<Vec<_>, _>>()?;
            // The sheet template (its page unless --page), the fields.
            let template = std::sync::Arc::new(match sheet_template {
                Some(t) => sheet_run::resolve(t, Some(file), plugin)?,
                None => ohl_drawing::SheetTemplate::builtin(),
            });
            let (optimise, page) = sheet_page(args, page, sheet_template, &template)?;
            let sheet_fields = sheet_run::fields(fields.as_deref(), field, revision)?;
            // The parts library (the project's, else next to the line) for
            // the bill of parts and the parts form of the material lists
            // (O31 part 2), or why there is none.
            let parts = parts_run::library(file, None, &libs).map(|(l, _)| l);
            let (annotations, tables) = sheet_run::sheet_annotations(
                file,
                &line,
                ground,
                (
                    &sheet_fields.pages.appendix,
                    &library,
                    parts.as_ref().map_err(String::as_str),
                    &equipment,
                    &tops,
                ),
            )?;
            let options = ohl_drawing::Options {
                horizontal_scale: *hscale,
                vertical_scale: *vscale,
                side_offsets: side_offset.clone(),
                clearance: *clearance,
                plan_half_width: *plan_width,
                title: {
                    let mut t = vec![line.name.clone()];
                    let names: Vec<String> = solved_cases
                        .iter()
                        .enumerate()
                        .map(|(k, (c, _, _))| {
                            format!(
                                "{}{}",
                                c.name,
                                if k == 0 {
                                    " (solid)".to_owned()
                                } else {
                                    format!(" ({})", ohl_drawing::case_dash_name(k))
                                }
                            )
                        })
                        .collect();
                    t.push(if names.len() > 1 {
                        format!("Weather cases: {}", names.join(", "))
                    } else {
                        format!("{}: {}", first_case.name, first_case.summary())
                    });
                    t
                },
                plan_offset_scale: *plan_scale,
                logos,
                stations: None,
                plan: !spec.profile_only,
                plan_view: spec.plan_view,
                break_clearance: *break_clearance,
                fields: sheet_fields,
                info: ohl_drawing::SheetInfo {
                    project: if project::is_project(file) {
                        file.file_stem()
                            .map_or(String::new(), |s| s.to_string_lossy().into_owned())
                    } else {
                        String::new()
                    },
                    line: line.name.clone(),
                    crs: line.crs.clone(),
                    date: ohl_drawing::today(),
                    cases: solved_cases
                        .iter()
                        .map(|(c, _, _)| c.name.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                    height_datum: line.height_datum_label(),
                },
                role: role.clone(),
                corridor: *corridor_width,
                profile_lines: sheet_run::profile_lines(
                    profile_lines.as_deref(),
                    *profile_distance,
                    &template,
                )?,
                profile_circuits: sheet_run::profile_circuits(&line, profile_circuits.as_deref())?,
                conductor_clearance: if *conductor_clearance || template.conductor_clearance.show {
                    let (specs, notes) =
                        ohl_drawing::curves::conductor_clearances(&line, prepared.rules());
                    for n in notes {
                        println!("  warning: {n}");
                    }
                    if specs.is_empty() && *conductor_clearance {
                        println!(
                            "  warning: no line below the lowest conductor: no ground rule with a \
                             vertical distance (--rules, --clearance)"
                        );
                    }
                    specs
                } else {
                    Vec::new()
                },
                bands: !*no_bands,
                lidar_classes: sheet_lidar_classes.clone(),
                annotations,
                tables,
                // The structures' material lists in their text blocks,
                // when the template shows them (roadmap O26 item 4); the
                // parts form from the parts library (O31 part 2).
                materials: template.structure_materials.show.then(|| {
                    std::sync::Arc::new(
                        if template.structure_materials.form == ohl_drawing::materials::Form::Parts
                        {
                            ohl_reports::sheet_tables::materials_with_parts(
                                &line,
                                parts.as_ref().map_err(String::as_str),
                            )
                        } else {
                            ohl_reports::sheet_tables::materials(&line)
                        },
                    )
                }),
                ..Default::default()
            }
            .with_template(template.clone());
            // LiDAR points on the sheets: read once, within the corridor
            // (else the line width) of every route drawn.
            let (options, sheet_lidar) = sheet_run::sheet_lidar(
                &line,
                options,
                lidar.as_deref(),
                pointcloud.as_deref(),
                lidar_classes.as_deref(),
                &spec.routes,
            )?;
            // The command line's elevations over the template's.
            let options = ohl_drawing::Options {
                elevations: spec.elevations.over(options.elevations)?,
                ..options
            };
            // The project's drawings and orthophotos under the plan.
            let (options, plan_backgrounds) = sheet_run::plan_backgrounds(
                options,
                &sheet_run::BackgroundArgs {
                    drawings: plan_drawings.as_deref(),
                    photos: plan_orthophoto.as_deref(),
                    off: *no_plan_backgrounds,
                    dpi: *plan_background_dpi,
                    key_drawings: *key_map_drawings,
                    key_photo: *key_map_orthophoto,
                    plans: spec.plans.iter().any(|p| p == "route" || p == "situation"),
                },
                backgrounds
                    .as_deref()
                    .or_else(|| project::is_project(file).then_some(file.as_path())),
            )?;
            let (other_versions, not_drawn) =
                other_versions(args, structure_dir, insulator_dir, &library, &solved_cases)?;
            // (Said on the sheets too, and the line's own.)
            let not_drawn = [own_not_drawn.clone(), not_drawn].concat();
            let mut options = options;
            options.title.extend(not_drawn.iter().map(|n| n.0.clone()));
            // Files of an import gone on without: on the sheets themselves,
            // which are what is passed on.
            let lidar_drawn = options.draws_lidar();
            if let Some(spec) = (pointcloud.as_deref()).filter(|_| terrain.is_none() || lidar_drawn)
            {
                use ohl_pointcloud::importing::{short_note, short_words, without_note};
                let files = ohl_pointcloud::of_spec::missing_of(spec)?;
                options.not_all_checked = short_note(&Vec::from_iter(short_words(&files)));
                // (Said with the points drawn already.)
                if let Some(n) = without_note(&files).filter(|_| !lidar_drawn) {
                    println!("  warning: {n}");
                }
            }
            if options.writes_heights() {
                let all = std::iter::once(&tops).chain(other_versions.iter().map(|v| &v.5));
                options.also_not_all_checked(all.filter_map(|t| t.on_sheets()).next());
            }
            let mut target = ohl_drawing::export::Export {
                page: page.clone(),
                optimise: optimise.clone(),
                keep_pages: one_pdf.is_some(),
                ..spec.export.clone()
            };
            if one_pdf.is_some() && spec.sheets && !target.paged() {
                println!(
                    "  warning: the plan-and-profile drawing has no paper (--page or the \
                     set's page): one continuous drawing, not in the one PDF"
                );
            }
            let isolines = isoclearance_lines(spec, args, &line, &library, ground, &solved_cases)?;
            // The template's weather cases (`[cases]`): each kind of
            // wire drawn in its own, and the stringing band's, among the
            // cases solved (--case).
            let listed: Vec<(String, f64, bool)> = solved_cases
                .iter()
                .map(|(c, _, _)| {
                    (
                        c.name.clone(),
                        c.temperature.celsius(),
                        c.wind_pressure.si() == 0.0
                            && c.ice_thickness.si() == 0.0
                            && c.ice_load.is_none(),
                    )
                })
                .collect();
            let pick = |choice: &Option<String>, what: &str| -> Result<Option<usize>, String> {
                match choice {
                    None => Ok(None),
                    Some(c) => ohl_drawing::template::CasesSpec::pick(c, &listed)
                        .map(Some)
                        .ok_or_else(|| {
                            format!(
                                "the sheet template's {what} case \"{c}\" is not among the \
                                 cases solved: add it with --case"
                            )
                        }),
                }
            };
            let tc = &template.cases;
            let (k_cond, k_earth, k_string) = (
                pick(&tc.conductors, "conductors'")?,
                pick(&tc.earth_wires, "earth wires'")?,
                pick(&tc.stringing, "stringing")?,
            );
            let mut shapes = shapes.clone();
            if k_cond.is_some() || k_earth.is_some() {
                for s in &mut shapes {
                    let earth = line
                        .sections
                        .iter()
                        .find(|x| x.id == s.section)
                        .is_some_and(|x| x.system.is_none());
                    let k = if earth { k_earth } else { k_cond };
                    if let Some(k) = k
                        && let Some(other) =
                            solved_cases[k].1.iter().find(|x| x.section == s.section)
                    {
                        *s = other.clone();
                    }
                }
            }
            let jumpers = match k_cond {
                Some(k) => solved_cases[k].2.clone(),
                None => extras.jumpers.clone(),
            };
            let routes = line.alignment_views();
            for id in &spec.routes {
                if !routes.iter().any(|r| &r.id == id) {
                    let ids: Vec<&str> = routes.iter().map(|r| r.id.as_str()).collect();
                    return Err(format!("no route \"{id}\" (routes: {})", ids.join(", ")));
                }
            }
            // Every route built first: one paper for all of them may
            // depend on each.
            let mut built = Vec::new();
            for route in routes
                .iter()
                .filter(|r| spec.routes.is_empty() || spec.routes.contains(&r.id))
            {
                let mut d = ohl_drawing::build(
                    &line,
                    route,
                    &shapes,
                    &jumpers,
                    ground,
                    &extras.markers,
                    &options,
                )?;
                if let Some(k) = k_string {
                    d.set_stringing(&line, &solved_cases[k].1, &solved_cases[k].0.name);
                }
                // The sags of the wires as drawn (each in its case).
                d.set_sags(&line, &shapes);
                // The profile's side lines under the lowest arm: the
                // wires in still air.
                d.set_lowest_arm_lines(
                    &line,
                    route,
                    sheet_run::still_shapes(&solved_cases, k_cond.unwrap_or(0)),
                    ground,
                    &options,
                );
                d.set_members(|id| members(&line, id));
                d.set_poles(|id| poles(&line, id));
                d.set_case(&first_case.name);
                if !sheet_lidar.is_empty() {
                    d.set_lidar(
                        sheet_lidar.iter().copied(),
                        &options.lidar_class_list(),
                        options.lidar_half_width(),
                    );
                }
                plan_backgrounds.apply(&mut d, &options);
                d.not_drawn = not_drawn.iter().map(|n| n.1.clone()).collect();
                for (name, role, label, vline, solved, tops) in &other_versions {
                    for (k, (case, shapes, jumpers)) in solved.iter().enumerate() {
                        d.add_version(
                            vline,
                            shapes,
                            jumpers,
                            name,
                            role,
                            label,
                            options.plan_half_width,
                            (case, (k > 0).then(|| ohl_drawing::case_dash(k))),
                        );
                    }
                    tops.give(&mut d, Some(name));
                }
                tops.give(&mut d, None);
                if let Some((iso, _)) = &spec.isoclearance {
                    d.set_isoclearance(&isolines, iso.max_level);
                }
                // The other cases' wires, dashed (the envelope of positions).
                for (k, (case, case_shapes, case_jumpers)) in
                    solved_cases.iter().enumerate().skip(1)
                {
                    let other = ohl_drawing::build(
                        &line,
                        route,
                        case_shapes,
                        case_jumpers,
                        None,
                        &[],
                        &options,
                    )?;
                    for mut w in other.wires {
                        w.label = format!("{} — {}", w.label, case.name);
                        w.dash = Some(ohl_drawing::case_dash(k));
                        w.case = case.name.clone();
                        d.wires.push(w);
                    }
                }
                // What the project removes of an existing line, in its
                // own role (the template's `removed`).
                let own: Vec<_> = solved_cases
                    .iter()
                    .map(|(c, shapes, jumpers)| {
                        (
                            c.name.as_str(),
                            &line,
                            shapes.as_slice(),
                            jumpers.as_slice(),
                        )
                    })
                    .collect();
                d.split_removed(&options, &own);
                // Stations as shown (the alignment's start station and
                // equations): the n-th --from with the n-th --to.
                let ranges: Vec<[f64; 2]> = (0..spec.from.len().max(spec.to.len()))
                    .map(|k| {
                        [
                            spec.from
                                .get(k)
                                .copied()
                                .unwrap_or_else(|| d.station_at(0.0)),
                            spec.to
                                .get(k)
                                .copied()
                                .unwrap_or_else(|| d.station_at(d.length)),
                        ]
                    })
                    .collect();
                if ranges.len() > 1 {
                    ohl_drawing::check_station_ranges(&ranges)
                        .map_err(|e| format!("route {}: {e}", route.id))?;
                }
                let options = ohl_drawing::Options {
                    stations: ranges.first().copied(),
                    more_stations: ranges.iter().skip(1).copied().collect(),
                    ..options.clone()
                };
                built.push((route, d, options));
            }
            if *same_paper && let Some(opt) = &optimise {
                let all: Vec<_> = built.iter().map(|(_, d, o)| (d, o)).collect();
                let common = ohl_drawing::paper::common_choice(&all, opt);
                target.optimise = Some(common);
            }
            for (route, d, options) in &built {
                // Exit clause: an hour per route (minutes are expected for
                // hundreds of PNG sheets).
                let budget = ohl_core::budget::Budget::new()
                    .time_limit(std::time::Duration::from_secs(3600));
                let mut written = ohl_drawing::export::Written::default();
                if spec.sheets {
                    written =
                        ohl_drawing::export::write_route(d, options, &target, &spec.out, &budget)?;
                    set_pages.append(&mut written.pages);
                }
                for w in &written.warnings {
                    println!("  warning: {w}");
                }
                if let Some(paper) = &written.paper {
                    println!("  route {}: optimised layout {paper}", route.id);
                }
                for kind in &spec.plans {
                    let plan_page = match &page {
                        Some(p) => p.clone(),
                        None => ohl_drawing::page_format("A3").ok_or("no A3 page")?,
                    };
                    let (sheets, what) = match kind.as_str() {
                        "phase" => (
                            ohl_drawing::plans::phase_plan(d, options, &plan_page),
                            "phase-plan",
                        ),
                        "route" | "situation" => {
                            use ohl_drawing::plans::{MapKind, MapPlan, map_plan};
                            let (kind, scale) = if kind == "route" {
                                (MapKind::Route, spec.map_scales.0)
                            } else {
                                (MapKind::Situation, spec.map_scales.1)
                            };
                            if !kind.scales().contains(&scale) {
                                return Err(format!(
                                    "the {} at 1:{scale}: give 1:{} to 1:{}",
                                    kind.file_name(),
                                    kind.scales().start(),
                                    kind.scales().end()
                                ));
                            }
                            let plan = MapPlan {
                                scale,
                                ..MapPlan::new(kind, Some(options.plan_half_width))
                            };
                            (map_plan(d, options, &plan_page, &plan), kind.file_name())
                        }
                        other => {
                            return Err(format!("--plans {other}: use phase, route, situation"));
                        }
                    };
                    // The plans' DXF in the version the sheets take.
                    let plan_target = ohl_drawing::export::Export {
                        dxf: Some(target.dxf_version(&options.template)),
                        ..target.clone()
                    };
                    let mut w = ohl_drawing::export::write_plan(
                        sheets,
                        &plan_target,
                        &format!("{}-{what}", route.id),
                        &format!("Route {} {} — {what}", route.id, d.name),
                        &spec.out,
                        &budget,
                    )?;
                    println!(
                        "  route {}: {what}, {} sheet(s) {}",
                        route.id, w.sheets, plan_page.name
                    );
                    set_pages.append(&mut w.pages);
                }
                if !spec.sheets {
                    continue;
                }
                if let Some(page) = &page {
                    println!(
                        "  route {}: {} sheet(s) {} at 1:{} / 1:{}",
                        route.id,
                        written.sheets,
                        page.name,
                        options.horizontal_scale,
                        options.vertical_scale
                    );
                }
                println!(
                    "drawing: route {} ({:.0} m, {} structures, {} wires) → {} file(s) in {}",
                    route.id,
                    d.length,
                    d.structures.len(),
                    d.wires.len(),
                    written.files.len(),
                    spec.out.display()
                );
            }
            plan_backgrounds.unchanged()?;
        }
        if let (Some(name), Some(spec)) = (one_pdf, drawing_specs.first()) {
            if set_pages.is_empty() {
                println!("  warning: one PDF: no sheets to put into it");
            } else {
                let path = ohl_drawing::export::write_one_pdf(&set_pages, name, &spec.out)?;
                println!(
                    "plan set {name}: {} pages in one PDF → {}",
                    set_pages.len(),
                    path.display()
                );
            }
        }
        if let Some(path) = html {
            std::fs::write(
                path,
                ohl_line::export::viewer_html_with(&line, &shapes, &line.name, &extras),
            )
            .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        if let Some(path) = csv {
            std::fs::write(path, ohl_line::export::wires_csv(&shapes))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        if let Some(path) = spans_csv {
            std::fs::write(path, ohl_line::export::spans_csv(&shapes))
                .map_err(|e| format!("{}: {e}", path.display()))?;
        }
        if let Some(registry) = &mut formats {
            let solved: Vec<_> = solved_cases
                .iter()
                .map(|(c, s, j)| (c.name.clone(), c.summary(), s.clone(), j.clone()))
                .collect();
            let mut model = ohl_io::ExportModel::new(&line, &solved);
            model.tables = extra_tables;
            io_run::export(&model, export, &export_options, registry)?;
        }
        if !failed.is_empty() {
            return Err(format!("{} sections or jumpers failed", failed.len()));
        }
        Ok(verdict)
    };
    verdict::exit(run())
}

/// A weather case solved: the case, its sections' shapes, its jumpers'.
type SolvedCase = (
    ohl_weather::WeatherCase,
    Vec<ohl_line::solve::SectionShape>,
    Vec<ohl_line::jumper::JumperShape>,
);

/// Another version of the line drawn on the sheets: its name, role and
/// label, the line, and its solution in each weather case (the case's
/// name, the sections' shapes, the jumpers'); what its types add to its
/// structures' tops.
type OtherVersion = (
    String,
    String,
    String,
    ohl_line::Line,
    Vec<(
        String,
        Vec<ohl_line::solve::SectionShape>,
        Vec<ohl_line::jumper::JumperShape>,
    )>,
    ohl_reports::heights::Tops,
);

/// An isoclearance line: its clearance, m, and its points.
type IsoLine = (f64, Vec<[f64; 3]>);

/// `ohl line`: the weather cases to run — those chosen of the --weather
/// file (the line is given the whole file's), else the command line's one.
fn weather_cases(
    args: &LineArgs,
    line: &mut ohl_line::Line,
) -> Result<Vec<ohl_weather::WeatherCase>, String> {
    use ohl_core::units::{Density, ForcePerLength, Length, Stress, Temperature};
    use ohl_weather::{WeatherCase, WeatherCases};
    let LineArgs {
        temperature,
        wind_pressure,
        wind_from,
        ice_thickness,
        ice_load,
        ice_density,
        weather,
        case,
        tag,
        ..
    } = args;
    let cases: Vec<WeatherCase> = match weather {
        Some(path) => {
            let set = WeatherCases::load(path)?;
            // The creep-stretch cases from the whole file.
            crate::reference_run::give_weather(line, &set.cases);
            let chosen = set.select(case, tag)?;
            println!(
                "weather: {} — {} of {} cases",
                if set.name.is_empty() {
                    path.display().to_string()
                } else {
                    set.name.clone()
                },
                chosen.len(),
                set.cases.len()
            );
            chosen
        }
        None => {
            if !case.is_empty() || !tag.is_empty() {
                return Err("--case and --tag choose cases of a --weather file".into());
            }
            let c = WeatherCase {
                wind_pressure: Stress::from_pascals(*wind_pressure),
                wind_from: match wind_from.as_str() {
                    "right" => ohl_weather::WindSide::Right,
                    "left" => ohl_weather::WindSide::Left,
                    other => {
                        return Err(format!("--wind-from {other}: write left or right"));
                    }
                },
                ice_thickness: Length::from_millimeters(*ice_thickness),
                ice_load: ice_load.map(ForcePerLength::from_newtons_per_meter),
                ice_density: ice_density.map(Density::from_kilograms_per_cubic_meter),
                ..WeatherCase::still("command line", Temperature::from_celsius(*temperature))
            };
            c.validate()?;
            vec![c]
        }
    };
    if cases.is_empty() {
        return Err("no weather case to run".into());
    }
    Ok(cases)
}

/// Per structure of a level-3 or level-4 case its largest move and its
/// largest change of a factored load against rigid (structure axes).
fn level_changes(l: &ohl_loads::FlexibleLoads) {
    const AXES: [&str; 3] = ["transverse", "longitudinal", "vertical"];
    let mut structures: Vec<&str> = l.moves.iter().map(|m| m.structure.as_str()).collect();
    structures.dedup();
    if structures.is_empty() {
        return;
    }
    println!(
        "    level {n}, per structure: largest move right/ahead/up (mm); largest change of a \
         factored load, rigid → level {n} (the larger kept)",
        n = l.level
    );
    for s in structures {
        let m = l.largest_move(s).map_or([0.0; 3], |m| m.local);
        let change = l.largest_change(s).map_or(String::new(), |(p, k, a, b)| {
            format!(
                "{p} {}: {:.2} → {:.2} kN ({:+.1} %)",
                AXES[k],
                a / 1e3,
                b / 1e3,
                if a.abs() > 0.0 {
                    (b - a) / a.abs() * 100.0
                } else {
                    0.0
                }
            )
        });
        println!(
            "      {s:<10} {:>8.1} {:>8.1} {:>8.1}   {change}",
            m[0] * 1e3,
            m[1] * 1e3,
            m[2] * 1e3
        );
    }
}

/// The structure loads per load case, and the structures' usage in each.
pub(crate) type LoadsUsage = (
    Vec<ohl_loads::CaseLoads>,
    Vec<ohl_loads::capacity::CaseUsage>,
);

/// The loads of `line` in the load cases `cases` with the structures'
/// usage, at the line's calculation level, the worst over the parameters of
/// its routes kept.
pub(crate) fn loads_with_usage(
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    sections: &ohl_sections::SectionLibrary,
    all: &[ohl_weather::WeatherCase],
    cases: &[ohl_loads::LoadCase],
) -> Result<LoadsUsage, String> {
    let budget = ohl_wirefe::default_fe_budget();
    let known: Vec<String> = cases.iter().map(|c| c.name.clone()).collect();
    let usage_of = |line: &ohl_line::Line, loads: &[ohl_loads::CaseLoads]| {
        ohl_loads::capacity::usage_with_sections(line, types, sections, library, all, loads)
    };
    // On a line: this one, and the line under each other set of its routes'
    // parameters.
    let compute = |line: &ohl_line::Line| -> Result<LoadsUsage, String> {
        // Calculation level 3 or 4 (in active development): the
        // structures set up once for every case (their stiffness at the
        // stringing state, their own wind and ice per case; level 4 their
        // full models too).
        let chosen = line.solver.structures.level();
        let level = chosen.flexible().then(|| {
            let setup = ohl_loads::prepare_structure_loads_at(
                line, library, types, sections, all, cases, chosen, &budget, None, None,
            );
            println!(
                "structure loads at calculation level {} (in active development): {} structures \
             flexible, {} rigid; set up in {:.1?} ({} condensations{})",
                chosen.number(),
                setup.setup.structures.flexible.len(),
                setup.setup.structures.rigid.len(),
                setup.setup.elapsed,
                setup.setup.condensed,
                setup.full.as_ref().map_or(String::new(), |f| format!(
                    "; the full models in {:.1?}",
                    f.0.elapsed
                ))
            );
            for r in &setup.setup.structures.rigid {
                println!("  {} rigid: {}", r.structure, r.reason);
            }
            if let Some(f) = &setup.full {
                for (id, why) in f.linear_only() {
                    println!("  {id} linear (no full model): {why}");
                }
            }
            setup
        });
        let mut results = ohl_loads::structure_loads_at(
            line,
            library,
            all,
            cases,
            &known,
            &budget,
            level.as_ref(),
        )
        .into_iter()
        .collect::<Result<Vec<_>, String>>()?;
        // The wind on the structures' bands, and the ice and snow on
        // them (load case file version 4).
        ohl_loads::add_structure_loads(&mut results, line, types, sections, all);
        let usage = usage_of(line, &results);
        Ok((results, usage))
    };
    let (mut results, mut usage) = compute(line)?;
    let mut others = Vec::new();
    for (words, variant, at) in ohl_loads::parameter_sets::load_variants(line) {
        let other = compute(&variant).map_err(|e| format!("under {words}: {e}"))?;
        others.push((other, at, words));
    }
    // Each section under a set of its own.
    let states = {
        let runs: Vec<ohl_loads::each_set::Run> = (others.iter())
            .map(|((loads, _), at, words)| ohl_loads::each_set::Run {
                words,
                at,
                loads: loads.iter().collect(),
            })
            .collect();
        ohl_loads::each_set::states(line, &results.iter().collect::<Vec<_>>(), &runs)
    };
    let of_states = if states.loads.is_empty() {
        Vec::new()
    } else {
        usage_of(line, &states.loads)
    };
    for ((other, other_usage), at, words) in others {
        ohl_loads::parameter_sets::keep_worst(
            &mut results,
            &mut usage,
            &other,
            other_usage,
            &at,
            &words,
        );
    }
    ohl_loads::each_set::keep_worst(&mut results, &mut usage, &states, of_states);
    Ok((results, usage))
}

/// `ohl line` with load cases and a weather file: the structure loads
/// printed and written, then the structures' usage; both as tables for
/// the table formats.
fn structure_loads_report(
    args: &LineArgs,
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    types: &ohl_structures::StructureLibrary,
    extra_tables: &mut Vec<ohl_io::tables::Table>,
) -> Result<(), String> {
    use ohl_weather::WeatherCases;
    let LineArgs {
        file,
        sections: sections_arg,
        weather,
        load_cases,
        loads_csv,
        usage_csv,
        ..
    } = args;
    if let (Some(lc), Some(w)) = (load_cases, weather) {
        let set = ohl_loads::LoadCases::load(lc)?;
        let all = WeatherCases::load(w)?.cases;
        let started = std::time::Instant::now();
        // The structures' sections (the models' members and the wind
        // and ice on them).
        let sections = match sections_arg
            .clone()
            .or_else(|| Some(file.parent()?.join("Sections")).filter(|d| d.is_dir()))
        {
            Some(p) => ohl_sections::SectionLibrary::load(&p)?,
            None => ohl_sections::SectionLibrary::default(),
        };
        let (results, usage) = loads_with_usage(line, library, types, &sections, &all, &set.cases)?;
        let flexible = line.solver.structures.level().flexible();
        if let Some(n) = ohl_loads::parameter_sets::loads_note(line, flexible) {
            println!("note: {n}");
        }
        println!(
            "structure loads: {} load cases in {:.1?}",
            results.len(),
            started.elapsed()
        );
        for r in &results {
            let max = |k: usize| {
                r.loads
                    .iter()
                    .map(|l| l.factored[k].abs())
                    .fold(0.0, f64::max)
                    / 1000.0
            };
            println!(
                "  {:<24} {:>4} supports  largest factored kN: transverse {:>8.2}  \
                     longitudinal {:>8.2}  vertical {:>8.2}{}",
                r.case.name,
                r.loads.len(),
                max(0),
                max(1),
                max(2),
                if r.failed.is_empty() {
                    String::new()
                } else {
                    format!(
                        "  ({} sections failed: {})",
                        r.failed.len(),
                        r.failed.join("; ")
                    )
                }
            );
            for b in r.case.broken_wires() {
                println!("    broken wire: {}", b.describe());
            }
            for n in &r.notes {
                println!("    note: {n}");
            }
            if let Some(l) = &r.level {
                level_changes(l);
            }
        }
        extra_tables.push(ohl_io::tables::Table::from_csv(
            "Structure loads",
            &ohl_loads::to_csv(&results),
        ));
        if let Some(out) = loads_csv {
            std::fs::write(out, ohl_loads::to_csv(&results))
                .map_err(|e| format!("{}: {e}", out.display()))?;
            println!("  written to {}", out.display());
        }
        structure_usage_report(&usage);
        extra_tables.push(ohl_io::tables::Table::from_csv(
            "Structure usage",
            &ohl_loads::capacity::usage_csv(&usage),
        ));
        if let Some(out) = usage_csv {
            std::fs::write(out, ohl_loads::capacity::usage_csv(&usage))
                .map_err(|e| format!("{}: {e}", out.display()))?;
            println!("  written to {}", out.display());
        }
    }
    Ok(())
}

/// The structure checks of [`structure_loads_report`], the types' allowable
/// spans and loads: the governing ones printed, the incomplete and
/// approximate ones listed.
fn structure_usage_report(usage: &[ohl_loads::capacity::CaseUsage]) {
    let governing = ohl_loads::capacity::governing(usage);
    if !governing.is_empty() {
        let over = governing
            .iter()
            .filter(|(_, s)| s.governing().is_some_and(|g| g.usage > 1.0))
            .count();
        // Within their capacity, but with something not checked in a case
        // (2026-12-21: before, not said here).
        let overall = ohl_loads::capacity::over_the_cases(usage);
        let not_safe = |id: &str| {
            overall
                .get(id)
                .is_some_and(|o| o.status == ohl_loads::capacity::UsageStatus::NotSafe)
        };
        let marked = governing
            .iter()
            .filter(|(_, s)| not_safe(&s.structure))
            .count();
        println!(
            "structure usage: {} structures checked, {over} over 100 %{}",
            governing.len(),
            if marked > 0 {
                format!(
                    ", {marked} not all checked (NOT ON THE SAFE SIDE: the usage table's last \
                     column says why)"
                )
            } else {
                String::new()
            }
        );
        for (case, s) in governing.iter().take(10) {
            let g = s.governing().expect("checked");
            println!(
                "  {:<12} {:>12}  {:<20} {}{}",
                s.structure,
                if g.usage.is_finite() {
                    format!("{} %", ohl_document::limit::percent(g.usage, 1))
                } else {
                    "not allowed".into()
                },
                case,
                g.governs,
                if s.is_incomplete() {
                    "  (incomplete)"
                } else if s.is_approximate() {
                    "  (approximate)"
                } else if not_safe(&s.structure) {
                    "  (not all checked)"
                } else {
                    ""
                }
            );
        }
    }
    // Structures whose loads miss a wire not solved: not checked
    // in that case, whatever their usage.
    let incomplete: Vec<String> = usage
        .iter()
        .flat_map(|c| {
            c.structures
                .iter()
                .filter(|s| s.is_incomplete())
                .map(|s| format!("{} in {} ({})", s.structure, c.case, s.not_checked_text()))
        })
        .collect();
    if !incomplete.is_empty() {
        println!(
            "structure usage incomplete (a section or jumper not solved), {}:",
            incomplete.len()
        );
        for line in incomplete.iter().take(20) {
            println!("  {line}");
        }
    }
    // Structures whose finite-element check kept tension-only
    // members active (their set did not settle): approximate.
    let approximate: Vec<String> = usage
        .iter()
        .flat_map(|c| {
            c.structures
                .iter()
                .filter(|s| s.is_approximate())
                .map(|s| format!("{} in {}", s.structure, c.case))
        })
        .collect();
    if !approximate.is_empty() {
        println!(
            "structure usage approximate (tension-only members kept active, their \
                     set did not settle; to be treated later), {}:",
            approximate.len()
        );
        for line in approximate.iter().take(20) {
            println!("  {line}");
        }
    }
}

/// `ohl line --stations`: every alignment's structures with their
/// stations.
fn print_stations(line: &ohl_line::Line) -> Result<(), String> {
    for alignment in line.alignment_views() {
        println!(
            "Alignment {} {} (route {})",
            alignment.id, alignment.name, alignment.route
        );
        if !alignment.stationing.is_plain() {
            let equations = alignment.stationing.equations_text();
            println!(
                "  start station {} m{}",
                alignment.stationing.start,
                if equations.is_empty() {
                    String::new()
                } else {
                    format!("; station equations (back = ahead) {equations}")
                }
            );
        }
        println!(
            "  {:<12} {:>11} {:>9} {:>10} {:>10}  also on routes",
            "structure", "station m", "offset m", "angle °", "ahead m"
        );
        // Print tiny rounding values as 0.00, not -0.00.
        let clean = |x: f64| if x.abs() < 0.005 { 0.0 } else { x };
        for st in alignment.stations(line).map_err(|e| e.to_string())? {
            // The structure's routes other than this alignment's.
            let others: Vec<String> = line
                .routes_of(&st.structure)
                .into_iter()
                .filter(|r| *r != alignment.route)
                .collect();
            println!(
                "  {:<12} {:>11.2} {:>9.2} {:>10.2} {:>10.2}  {}",
                st.structure,
                clean(alignment.stationing.shown(clean(st.station))),
                clean(st.offset),
                clean(st.line_angle_deg),
                clean(st.ahead_span),
                others.join(", ")
            );
        }
    }
    Ok(())
}

/// A weather case's sections as solved, printed (a row each, the slack
/// strings and the flags); the shapes of those solved, the others with why
/// in `failed`. `part`: only the sections chosen of it, of which the results
/// are; those they are compared with are given too, not printed, and what of
/// them does not solve goes to `beside`.
fn print_sections(
    line: &ohl_line::Line,
    part: Option<&chosen::Part>,
    library: &ohl_cables::Library,
    case: &ohl_weather::WeatherCase,
    results: Vec<Result<ohl_line::solve::SectionShape, ohl_line::LineError>>,
    (failed, beside): (&mut solved::Failed, &mut solved::Failed),
) -> Vec<ohl_line::solve::SectionShape> {
    let line = part.map_or(line, |p| &p.line);
    let mut shapes = Vec::new();
    for (section, result) in line.sections.iter().zip(results) {
        if part.is_some_and(|p| !p.section(&section.id)) {
            if part.is_some_and(|p| p.reads_section(&section.id)) {
                let real = result.map_err(|e| e.to_string()).and_then(|shape| {
                    let why =
                        ohl_clearance::implausible::section(line, section, library, case, &shape);
                    why.map_or(Ok(shape), Err)
                });
                match real {
                    Ok(shape) => shapes.push(shape),
                    Err(e) => beside.push((format!("section {}", section.id), e)),
                }
            }
            continue;
        }
        match result {
            Ok(shape) => {
                let max_t = shape
                    .spans
                    .iter()
                    .map(|s| s.max_tension)
                    .fold(0.0, f64::max);
                let max_sag = shape.spans.iter().map(|s| s.sag).fold(0.0, f64::max);
                println!(
                    "  {:<12} {:<22} {:>5} {:>12.2} {:>8.2} m {:>6}",
                    section.id,
                    format!("{} {}", section.circuit_name, section.phase_label),
                    shape.spans.len(),
                    max_t / 1e3,
                    max_sag,
                    shape.iterations
                );
                // Slack strings of a V (or more): the clamp hangs on
                // the others.
                for (point, strings) in section.points.iter().zip(&shape.strings) {
                    if strings.len() >= 2 {
                        for x in strings.iter().filter(|x| x.slack) {
                            println!(
                                "  {:<12}   slack string {} at {} set {}",
                                "", x.label, point.structure, point.set
                            );
                        }
                    }
                }
                for flag in &shape.flags {
                    println!("  {:<12}   {flag}", "");
                }
                // (Beyond its limit: in the flags.)
                for s in shape.spacers.iter().filter(|s| !s.over) {
                    println!("  {:<12}   {}", "", spacer_text(s));
                }
                let why = ohl_clearance::implausible::section(line, section, library, case, &shape);
                if let Some(why) = why {
                    println!("  {:<12} error: {why}", section.id);
                    failed.push((section.id.clone(), why));
                    continue;
                }
                shapes.push(shape);
            }
            Err(error) => {
                println!("  {:<12} error: {error}", section.id);
                failed.push((section.id.clone(), error.to_string()));
            }
        }
    }
    shapes
}

/// The force in a phase spacer as solved, in words.
fn spacer_text(s: &ohl_line::solve::SpacerState) -> String {
    let force = s.force.abs();
    match () {
        () if s.slack => format!("spacer {}: slack", s.id),
        () if force < 0.5 => format!("spacer {}: 0 N", s.id),
        () if s.force > 0.0 => format!("spacer {}: {force:.0} N of tension", s.id),
        () => format!("spacer {}: {force:.0} N of compression", s.id),
    }
}

/// Why a jumper as solved is no result: no real shape, or more pull than
/// its wire holds.
fn no_jumper(shape: &ohl_line::jumper::JumperShape) -> Option<String> {
    ohl_clearance::implausible::jumper(shape)
        .or_else(|| ohl_loads::implausible::beyond_strength(shape))
}

/// Prints a weather case's jumpers; the shapes of those solved, the others
/// with why in `failed`. `part`: as [`print_sections`].
fn print_jumpers(
    line: &ohl_line::Line,
    part: Option<&chosen::Part>,
    results: Vec<Result<ohl_line::jumper::JumperShape, ohl_line::LineError>>,
    (failed, beside): (&mut solved::Failed, &mut solved::Failed),
) -> Vec<ohl_line::jumper::JumperShape> {
    let line = part.map_or(line, |p| &p.line);
    let listed = |j: &ohl_line::Jumper| part.is_none_or(|p| p.jumper(&j.id));
    let mut jumpers = Vec::new();
    if line.jumpers.iter().any(listed) {
        println!(
            "  {:<16} {:>10} {:>9} {:>11}",
            "jumper", "length m", "sag m", "max T (N)"
        );
    }
    for (jumper, result) in line.jumpers.iter().zip(results) {
        if !listed(jumper) {
            if part.is_some_and(|p| p.reads_jumper(&jumper.id)) {
                let real = result.map_err(|e| e.to_string()).and_then(|shape| {
                    let why = no_jumper(&shape);
                    why.map_or(Ok(shape), Err)
                });
                match real {
                    Ok(shape) => jumpers.push(shape),
                    Err(e) => beside.push((format!("jumper {}", jumper.id), e)),
                }
            }
            continue;
        }
        match result {
            Ok(shape) => {
                println!(
                    "  {:<16} {:>10.3} {:>9.3} {:>11.0}{}",
                    jumper.id,
                    shape.unstressed_length,
                    shape.sag,
                    shape.max_tension,
                    shape
                        .supports
                        .iter()
                        .flat_map(|s| s.strings.iter().map(|x| (s.clamp, x)))
                        .map(|(clamp, s)| {
                            let name = if s.label.is_empty() {
                                "support string"
                            } else {
                                s.label.as_str()
                            };
                            // A post's force along it and across it.
                            match s.post_text(clamp) {
                                Some(on) => format!("   post {name} {on}"),
                                None => format!("   {name} {:.0} N", s.force),
                            }
                        })
                        .collect::<String>()
                );
                for note in &shape.notes {
                    println!("  {:<16}   {note}", "");
                }
                if let Some(why) = no_jumper(&shape) {
                    println!("  {:<16} error: {why}", jumper.id);
                    failed.push((jumper.id.clone(), why));
                    continue;
                }
                jumpers.push(shape);
            }
            Err(error) => {
                println!("  {:<16} error: {error}", jumper.id);
                failed.push((jumper.id.clone(), error.to_string()));
            }
        }
    }
    jumpers
}

/// A drawing's paper: the optimised layout (--page optimised, or the
/// template's) and the page (--page, or the template's), turned as
/// --orientation says.
fn sheet_page(
    args: &LineArgs,
    page: Option<&str>,
    sheet_template: Option<&String>,
    template: &ohl_drawing::SheetTemplate,
) -> Result<
    (
        Option<ohl_drawing::paper::Optimise>,
        Option<ohl_drawing::Page>,
    ),
    String,
> {
    let LineArgs {
        orientation,
        paper_sizes,
        mixed_sizes,
        ..
    } = args;
    // The optimised layout (--page optimised, or the template's).
    let mut optimise = match page {
        Some("optimised") => {
            let names = if paper_sizes.is_empty() {
                ohl_drawing::paper::default_sizes()
            } else {
                paper_sizes.clone()
            };
            Some(ohl_drawing::paper::Optimise::from_names(
                &names,
                *mixed_sizes,
            )?)
        }
        None if sheet_template.is_some() => template.optimise(),
        _ => None,
    };
    if let Some(o) = &mut optimise {
        match orientation.as_deref() {
            Some("landscape") => o.portrait = false,
            Some("portrait") => o.landscape = false,
            _ => {}
        }
    }
    let page = match page {
        Some("optimised") => None,
        Some(name) => Some(ohl_drawing::page_format(name).ok_or_else(|| {
            format!(
                "unknown page format \"{name}\" (a standard paper size such as A1, \
                         A3x3, B2, \"ANSI D\", WIDTHxHEIGHT in mm, or optimised)"
            )
        })?),
        None if sheet_template.is_some() => template.page(),
        None => None,
    };
    let page = match (page, orientation.as_deref()) {
        (Some(p), Some("portrait")) => Some(p.portrait()),
        (Some(p), Some("landscape")) if p.height > p.width => Some(ohl_drawing::Page {
            name: p.name.trim_end_matches(" portrait").to_owned(),
            width: p.height,
            height: p.width,
        }),
        (p, _) => p,
    };
    Ok((optimise, page))
}

/// What is not drawn because it did not solve
/// ([`ohl_drawing::not_drawn`]): for the sheet and for the messages.
type NotDrawn = Vec<(String, String)>;

/// The other versions of the line (--version), each solved in the
/// weather cases solved; and what of them did not solve and is not drawn, in
/// words for the sheet and for the messages.
fn other_versions(
    args: &LineArgs,
    structure_dir: &std::path::Path,
    insulator_dir: &std::path::Path,
    library: &ohl_cables::Library,
    solved_cases: &[SolvedCase],
) -> Result<(Vec<OtherVersion>, NotDrawn), String> {
    use ohl_weather::WeatherCase;
    let LineArgs { file, versions, .. } = args;
    // Other versions of the line: solved in the same weather cases.
    let mut other_versions = Vec::new();
    let mut not_drawn = Vec::new();
    for v in versions {
        let (given, role, label) = sheet_run::parse_version(v)?;
        let (mut vline, own, tops) =
            sheet_run::version_line(file, &given, structure_dir, insulator_dir)?;
        let library = own.as_ref().unwrap_or(library);
        // A line file is called by its line's name.
        let name = if std::path::Path::new(&given).is_file() && !vline.name.is_empty() {
            vline.name.clone()
        } else {
            given
        };
        let weather: Vec<WeatherCase> = solved_cases.iter().map(|(c, _, _)| c.clone()).collect();
        crate::reference_run::give_weather(&mut vline, &weather);
        let solved: Vec<_> = solved_cases
            .iter()
            .map(|(case, _, _)| {
                let (shapes, mut failed) = solved::sections(&vline, library, case);
                let (jumpers, more) = solved::jumpers(&vline, library, case, &shapes);
                failed.extend(more);
                not_drawn.extend(ohl_drawing::not_drawn(&name, &case.name, &failed));
                (case.name.clone(), shapes, jumpers)
            })
            .collect();
        println!(
            "version {name} ({role}): {} structures, {} sections, solved in {} case(s)",
            vline.structures.len(),
            vline.sections.len(),
            solved.len()
        );
        other_versions.push((name, role, label, vline, solved, tops));
    }
    Ok((other_versions, not_drawn))
}

/// A drawing's isoclearance lines (none asked for: none): each one's
/// clearance and its points.
fn isoclearance_lines(
    spec: &DrawingSpec,
    args: &LineArgs,
    line: &ohl_line::Line,
    library: &ohl_cables::Library,
    ground: Option<&ohl_terrain::Terrain>,
    solved_cases: &[SolvedCase],
) -> Result<Vec<IsoLine>, String> {
    use ohl_weather::WeatherCase;
    let plan_width = &args.plan_width;
    // Isoclearance lines: once for every route of the drawing.
    let isolines = match &spec.isoclearance {
        None => Vec::new(),
        Some((iso, swing_arc)) => {
            let ground = ground.ok_or("isoclearance lines need the ground (--terrain)")?;
            let cases: Vec<WeatherCase> = solved_cases.iter().map(|(c, _, _)| c.clone()).collect();
            // Exit clause: an hour for the solves and the lines.
            let budget =
                ohl_core::budget::Budget::new().time_limit(std::time::Duration::from_secs(3600));
            let positions = ohl_clearance::positions::solve_positions(
                line,
                library,
                &cases,
                ohl_clearance::positions::PositionOptions {
                    swing_arc: *swing_arc,
                    ..Default::default()
                },
                &budget,
            )?;
            let corridor = ohl_lidar::Corridor::along_spans(line, *plan_width);
            let bounds = corridor
                .bounds()
                .ok_or("isoclearance lines: no span to draw them along")?;
            let t = std::time::Instant::now();
            let found = ohl_clearance::isoclearance::isoclearance(
                &positions,
                ground,
                bounds,
                &|x, y| corridor.contains(x, y),
                iso,
                &budget,
            )?;
            println!(
                "isoclearance: {} lines every {} m up to {} m over the line width ({:.1?})",
                found.contours.len(),
                iso.interval,
                iso.max_level,
                t.elapsed()
            );
            // (A wire not solved has no lines: what the solves left out.)
            for n in &positions.notes {
                println!("  {n}");
            }
            found
                .contours
                .into_iter()
                .map(|c| (c.level, c.points))
                .collect::<Vec<_>>()
        }
    };
    Ok(isolines)
}
fn structures_derive(file: &std::path::Path, out: &std::path::Path, inline: bool) -> ExitCode {
    use ohl_structures::{
        InsulatorAssembly, InsulatorLibrary, LibraryItem, StructureLibrary, StructureType,
    };

    let run = || -> Result<(), String> {
        let line = ohl_line::Line::load(file).map_err(|e| e.to_string())?;
        let (derived, typed) = line.derive_libraries(inline);
        // Simple pylon files: one per type in the project's Structures/.
        let (sdir, idir) = if inline {
            (out.join("Structures"), out.join("insulators"))
        } else {
            (out.join("structures"), out.join("insulators"))
        };
        std::fs::create_dir_all(&sdir).map_err(|e| format!("{}: {e}", sdir.display()))?;
        if !inline {
            std::fs::create_dir_all(&idir).map_err(|e| format!("{}: {e}", idir.display()))?;
        }
        let mut structures = StructureLibrary::default();
        let mut insulators = InsulatorLibrary::default();
        for (id, text) in &derived.structure_types {
            let path = sdir.join(format!("{id}.ohls"));
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            structures
                .insert(
                    &path,
                    StructureType::parse(&path, text).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
        }
        for (id, text) in &derived.insulators {
            let path = idir.join(format!("{id}.ohli"));
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            insulators
                .insert(
                    &path,
                    InsulatorAssembly::parse(&path, text).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
        }
        let stem = file
            .file_name()
            .and_then(|n| n.to_str())
            .map_or("line", |n| ohl_core::files::line_file_stem(n).unwrap_or(n));
        let typed_path = out.join(format!("{stem}-typed.ohl.json"));
        std::fs::write(&typed_path, typed.to_json())
            .map_err(|e| format!("{}: {e}", typed_path.display()))?;
        // Self-check: resolve the typed line and compare with the original.
        let resolved = typed
            .resolve(&structures, &insulators)
            .map_err(|e| e.to_string())?;
        let check = ohl_line::library::compare_attachments(&line, &resolved);
        let worst = (check.worst, check.at);
        println!(
            "{} structures -> {} structure types, {} insulator assemblies",
            line.structures.len(),
            derived.structure_types.len(),
            derived.insulators.len()
        );
        println!(
            "written to {} (typed line: {})",
            out.display(),
            typed_path.display()
        );
        println!(
            "self-check: attachment points and insulator lengths reproduced within {:.3} m (largest at {})",
            worst.0, worst.1
        );
        if inline {
            println!(
                "Note: one simple structure file per type in {}; string weights come from the line when given; labels A<set>-<phase> (top) and W<set>-<phase> (bottom) can be renamed.",
                sdir.display()
            );
        } else {
            println!(
                "Note: insulator weights come from the line when given; check them, and fill in stiffness and wind areas."
            );
        }
        Ok(())
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// `ohl plugin check`: each folder's report; failure when one is in error.
fn plugin_check(dirs: &[PathBuf]) -> ExitCode {
    use ohl_plugins::sdk::Level;
    let host = match ohl_plugins::WasmHost::new() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = 0;
    for dir in dirs {
        if dirs.len() > 1 {
            println!("{}", dir.display());
        }
        let report = host.check_plugin(dir);
        for (level, text) in &report.lines {
            let mark = match level {
                Level::Ok => "ok   ",
                Level::Note => "     ",
                Level::Warning => "warn ",
                Level::Error => "ERROR",
            };
            println!("{mark} {text}");
        }
        println!(
            "{}: {} error(s), {} warning(s)",
            if report.passed() { "passed" } else { "FAILED" },
            report.count(Level::Error),
            report.count(Level::Warning)
        );
        if !report.passed() {
            failed += 1;
        }
    }
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `ohl plugin new`: a new plugin's folder from a template.
fn plugin_new(name: &str, kind: &str, out: Option<PathBuf>) -> ExitCode {
    let dir = out.unwrap_or_else(|| PathBuf::from(name));
    match ohl_plugins::sdk::new_plugin(&dir, name, kind) {
        Ok(files) => {
            for f in files {
                println!("wrote {}", f.display());
            }
            println!(
                "next: cd {} && cargo build --release --target wasm32-wasip2 && ohl plugin check .",
                dir.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `ohl plugin wit`: the interface's WIT files into a folder.
fn plugin_wit(out: &std::path::Path) -> ExitCode {
    match ohl_plugins::sdk::write_wit(out) {
        Ok(files) => {
            for f in files {
                println!("wrote {}", f.display());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}: {e}", out.display());
            ExitCode::FAILURE
        }
    }
}

/// `ohl plugin points`: the extension points and their worlds.
fn plugin_points() -> ExitCode {
    let (major, minor) = ohl_plugins::SDK_VERSION;
    println!("plugin interface {major}.{minor}");
    println!("{:<16} {:<24} what the applications ask", "point", "world");
    for p in ohl_plugins::sdk::EXTENSION_POINTS {
        println!("{:<16} {:<24} {}", p.name, p.world, p.what);
    }
    println!(
        "{:<16} {:<24} the minimal world, to start from",
        "(none)", "plugin"
    );
    ExitCode::SUCCESS
}

fn plugin_info(dir: &std::path::Path) -> ExitCode {
    // The world from the manifest's extension points.
    let result = ohl_plugins::WasmHost::new().and_then(|host| {
        let d = host.describe_any(dir)?;
        Ok((ohl_plugins::Manifest::load(dir)?, d))
    });
    match result {
        Ok((manifest, d)) => {
            println!("name         {}", d.info.name);
            println!("version      {}", d.info.version);
            println!("description  {}", d.info.description);
            println!("world        {}", d.worlds.join(", "));
            println!(
                "extensions   {}",
                if manifest.plugin.extension_points.is_empty() {
                    "none".to_owned()
                } else {
                    manifest.plugin.extension_points.join(", ")
                }
            );
            println!("tier         {}", manifest.plugin.tier);
            println!("sdk          {}", manifest.plugin.sdk);
            println!("entry        {}", manifest.entry_path().display());
            for line in &d.details {
                println!("  {line}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn validate(path: &std::path::Path, report_path: Option<&std::path::Path>, list: bool) -> ExitCode {
    use ohl_validation::{Outcome, Registry, Report, load_cases};

    let registry = Registry::with_builtin();
    if list {
        for calculation in registry.iter() {
            println!("{:<24} {}", calculation.id(), calculation.description());
        }
        return ExitCode::SUCCESS;
    }

    let cases = match load_cases(path) {
        Ok(cases) => cases,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    let report = Report::run(&registry, cases);

    for result in &report.results {
        let case = &result.case.case;
        let mark = if result.passed() { "ok  " } else { "FAIL" };
        println!(
            "{mark} {:<16} {:>9.1?}  {}",
            case.id, result.elapsed, case.title
        );
        if !result.passed() {
            match &result.outcome {
                Outcome::Error(message) => println!("       error: {message}"),
                Outcome::TimedOut(limit) => println!("       exceeded time limit of {limit:?}"),
                Outcome::Ran(checks) => {
                    for check in checks.iter().filter(|c| !c.passed()) {
                        let actual = check.actual.map_or("missing".into(), |a| a.to_string());
                        println!(
                            "       {}: expected {}, got {actual}",
                            check.name, check.expected.value
                        );
                    }
                }
            }
        }
    }
    println!(
        "\n{} cases: {} passed, {} failed",
        report.results.len(),
        report.passed(),
        report.failed()
    );

    if let Some(report_path) = report_path
        && let Err(error) = std::fs::write(report_path, report.to_markdown())
    {
        eprintln!("error: cannot write {}: {error}", report_path.display());
        return ExitCode::from(2);
    }

    if report.all_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Every command and flag of the command line is well formed (clap's
/// own checks: no flag given twice, e.g. a scope's part of a route and
/// the subject of an assignment, which once both were `--to`).
#[cfg(test)]
#[test]
fn the_command_line_is_well_formed() {
    use clap::CommandFactory;
    Cli::command().debug_assert();
}

#[cfg(test)]
#[test]
fn progress_away_from_a_terminal_is_a_line_every_tenth() {
    let mut last = 0;
    let mut lines = 0;
    for done in 0..=601_755 {
        if let Some(t) = progress_tenth(done, 601_755, last) {
            last = t;
            lines += 1;
        }
    }
    assert_eq!((lines, last), (10, 10));
    assert_eq!(progress_tenth(0, 0, 0), Some(10));
}
