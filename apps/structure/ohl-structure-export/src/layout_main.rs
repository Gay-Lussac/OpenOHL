// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl-structure-layout` — the automatic joint layout of a structure file
//! (`.ohls`) from the command line (O44 L30), and the joints it leaves
//! for a person to check, sorted by why.
//!
//! ```bash
//! # Lay every joint out (with Solve the clashes after the run), write the file.
//! ohl-structure-layout run tower.ohls --sections libraries/sections \
//!     --bolts libraries/bolts --solve-left -o tower-laid.ohls
//! # The joints still not laid out whole, with their reason classes.
//! ohl-structure-layout left tower-laid.ohls
//! ohl-structure-layout left tower-laid.ohls --class leg-off-flange --words
//! ohl-structure-layout left tower-laid.ohls --csv tower-left.csv
//! ```
//!
//! A tool of its own, as `ohl-structure-export`: the command line
//! (`ohl-cli`) is a core crate and core crates never depend on the
//! structure application's crates. `left` reads the file's layout record
//! only (no run, no libraries); the classes are
//! [`ohl_structure_link::left_reasons::LeftReason`].

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use ohl_structure_link::left_reasons::{self, LeftReason};

/// The automatic joint layout from the command line, and the joints it
/// leaves for a person to check.
#[derive(Parser)]
#[command(name = "ohl-structure-layout", version)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Lays the joints of a structure file out and writes the file.
    Run(Box<RunArgs>),
    /// Lists the joints a laid-out file's layout record keeps as left for
    /// a hand detail, each with its reason classes, and counts them.
    Left(LeftArgs),
}

#[derive(clap::Args)]
struct RunArgs {
    /// Structure file (.ohls).
    file: PathBuf,
    /// Section library files (.ohlsec) or folders; the first one giving
    /// an id wins.
    #[arg(long, num_args = 1..)]
    sections: Vec<PathBuf>,
    /// Bolt library files (.ohlb) or folders (default: Bolts/ beside the
    /// file).
    #[arg(long, num_args = 1..)]
    bolts: Vec<PathBuf>,
    /// The bolt's diameter, mm, for the ends without bolts of their own.
    #[arg(long, default_value_t = 16.0)]
    bolt_diameter: f64,
    /// The longest pull-back, mm: how far a member's steel may stop from
    /// the work point before a shift is tried (Lay out joints' setting of
    /// the same name; not from a standard).
    #[arg(long, default_value_t = 300.0)]
    pull_back: f64,
    /// After the run, Solve the clashes at every joint left not whole,
    /// applied only where the joint gets better and every joint around is
    /// no worse (every turn and move said, marked).
    #[arg(long)]
    solve_left: bool,
    /// Replace the values given by hand too.
    #[arg(long)]
    replace_hand: bool,
    /// Only these joints (comma-separated; default: every joint).
    #[arg(long, value_delimiter = ',')]
    joints: Vec<String>,
    /// Print the run's notes.
    #[arg(long)]
    notes: bool,
    /// O44 L33: a load table (CSV, as the structure application writes
    /// it) for the forces of the two-plate step, instead of the file's own
    /// load cases.
    #[arg(long)]
    loads: Option<PathBuf>,
    /// O44 L33: no second plate on any end (one plate each, as before).
    #[arg(long)]
    no_two_plates: bool,
    /// O49 stage 3: a bigger member where a joint needs room — the member
    /// the ends left at a joint bolt onto made wider by the member sizer
    /// (passing the member checks at the load cases' forces: the file's own
    /// or --loads), kept only where its joints lay out better and none
    /// worse, said in the notes (off by default).
    #[arg(long)]
    bigger_members: bool,
    /// O44 L34 (decision 23): the checks do not choose the plates'
    /// thickness (by default, where the file has load cases or a table is
    /// given with --loads, a plate whose plate buckling or bend row fails
    /// takes the thinnest listed thickness whose rows pass and its joint is
    /// laid out again; a bent plate none makes pass is not planned).
    #[arg(long)]
    no_thickness_by_checks: bool,
    /// O44 L34 (decision 31): no holding bolts for a plate on the outer
    /// face of a built-up member's angle, as before (by default such a
    /// plate is bolted through that angle's flange, as many bolts as its
    /// members' bolts on the larger side; without them it is not planned
    /// and its ends are left for a hand detail).
    #[arg(long)]
    no_built_up_holds: bool,
    /// O44 L34 (decision 31): the plates on a built-up member's angle
    /// held by their own bolts weighed in the plan only, as on 2026-12-03
    /// before (by default a joint written with such a plate that lays out
    /// fewer ends after the checks after writing than its plan without
    /// the rule, or as many on more plates, is planned again without it).
    #[arg(long)]
    built_up_unweighed: bool,
    /// O44 L34 (open question 43's second half): the plates' hold rule as
    /// before — at a joint none of the tower's legs reaches, a bracing or
    /// redundant within 30° of vertical counts as the joint's leg, and the
    /// plate it lies on is planned without bolts of its own (found held by
    /// nothing as written, its ends taken back).
    #[arg(long)]
    hold_steep_as_legs: bool,
    /// O44 L34 (decision 30): a member left with an end whose outstanding
    /// leg points into the flange because neither turn left each of its
    /// joints no worse is weighed once more as a sum over its joints — a
    /// turn kept where they lay out more member ends in all and no joint
    /// that was whole is lost (whole layouts more: the run takes several
    /// times as long where members are weighed so).
    #[arg(long)]
    flange_sum: bool,
    /// O44 L34: count a joint written with no end left as whole whatever
    /// its plates and clashes, as before (by default a joint with a plate
    /// that nothing holds or with a clash left is not counted whole).
    #[arg(long)]
    whole_as_before: bool,
    /// O44 L34 step 3: the plates as before it — holding bolts two or as
    /// many as the one member with most (fewer where they do not fit, a
    /// plate without them still planned), no bound on an end's first bolt
    /// by the plate's thickness, no least plate thickness, plates welded
    /// in a member's own plane (by default: as many holding bolts as the
    /// members' bolts on the larger side and a plate without them not
    /// planned, the first bolt at most 28.9 plate thicknesses from the
    /// work point, plates at least 6 mm thick, no welded plates).
    #[arg(long)]
    plates_as_before: bool,
    /// O44 L34: the most a light end's leg (not a leg member, at most two
    /// bolts) may lie off its flange, degrees, and still be bolted flat on
    /// it, pulled in by its bolts, instead of going onto a plate bent by
    /// as much (the program's default, a practice value; said in the
    /// notes with NOT ON THE SAFE SIDE). 0: never — as before.
    #[arg(long, default_value_t = ohl_structure_link::PULL_FLAT_START)]
    pull_flat: f64,
    /// O44 L34 (decision 19): the most such an end's own line
    /// may run out of the flange's face, degrees, and the end still be
    /// bolted flat (only a twist is pulled in; above it the end goes onto
    /// a plate bent by as much or is left, said). The program's default
    /// is the flatness, 2 (a practice value: the detailing practice's
    /// limits.pull_in_line_deg). As large as --pull-flat: no limit of the
    /// line's own, as before 2026-11-29.
    #[arg(long, default_value_t = ohl_structure_link::PULL_FLAT_LINE)]
    pull_flat_line: f64,
    /// O44 L34: how near the line of the member it would bolt onto an end
    /// may run, degrees, and still be laid out as an end bolting onto it
    /// (nearer: in line with it, a splice or one part, not laid out). The
    /// program's default is 10, what it calls in line everywhere else; 20:
    /// as before 2026-12-03.
    #[arg(long, default_value_t = ohl_structure_link::END_IN_LINE)]
    end_in_line: f64,
    /// O44 L34 (open question 47): bent plates and plates' holding bolts
    /// as before 2026-12-03 — a bent plate tested against the holes in
    /// its leg and the ends on that leg's face only, a flat plate's
    /// holding bolts not kept clear of a member in line with the one they
    /// bolt the plate onto (a leg's other piece behind the flange); the
    /// check after writing then takes the ends of one that runs into
    /// something back.
    #[arg(long)]
    no_solids_clear: bool,
    /// O44 L34: a bent plate's flat held by two bolts as before, the plate
    /// refused where its members have more than two bolts together —
    /// instead of by as many bolts as its members have, in one row along
    /// the angle's other leg.
    #[arg(long)]
    no_bent_holds: bool,
    /// O44 L34: the pieces of a member given one part through a joint in
    /// the file may be turned alone by the run's own turns, as before —
    /// instead of kept as the pieces the run itself joins are.
    #[arg(long)]
    no_one_part_kept: bool,
    /// O44 L34 (question 51): the pieces of a member that are one part
    /// through a joint are turned together — the part as a whole, all
    /// its pieces by one angle, where that lays its ends flat and no
    /// joint of its pieces is laid out with fewer ends. Off by default
    /// (about a fifth more run time measured).
    #[arg(long)]
    one_part_together: bool,
    /// O44 L34 (question 62): with --one-part-together, each candidate
    /// part's turn found first (no plan for the one roll, the half turns
    /// weighed on plans, nothing written) and only the joints of the parts
    /// that would be turned laid out again in the last round. Off by
    /// default.
    #[arg(long)]
    parts_turn_first: bool,
    /// O44 L34 (question 54): a plate's outline is not kept clear of a
    /// member that laps the one the plate lies on (a leg's other piece
    /// nested in it or lapped onto it) in the plan, as before; the clash
    /// check after writing finds such a plate and its ends are taken
    /// back.
    #[arg(long)]
    no_lapped_clear: bool,
    /// O44 L34 (question 41 (a); measured, off by default): a plate's
    /// outline that still runs into a member of the joint standing in its
    /// thickness is notched round that member.
    #[arg(long)]
    notch_plates: bool,
    /// O44 L34 (the decision on open question 49): each plate holds
    /// itself by a row of bolts of its own, as before — instead of two
    /// plates on the two faces of one flange sharing one row through
    /// plate, flange and plate.
    #[arg(long)]
    no_hold_shared: bool,
    /// O44 L34 (the decision on open question 49, "as many as the larger
    /// of the two asks"): the first plate's row is not made longer where
    /// the plate on the flange's other face asks more bolts than it has —
    /// as before, that plate is left where it finds no row of its own.
    #[arg(long)]
    no_hold_shared_more: bool,
    /// O44 L34 (question 44, decided 2026-12-04): the gusset between a
    /// built-up member's angles is not taken at the practice's thickness
    /// — as before, a plate between two angles back to back is as thick
    /// as the section's gap (refused where that is thinner than the
    /// practice's least plate), and a built-up member ending at a joint
    /// is left for a hand detail.
    #[arg(long)]
    no_gusset_practice: bool,
    /// O44 L34 (question 50 (a), decided 2026-12-04): no plate bent round
    /// an angle of a built-up member — as before, an end on the inner face
    /// of such an angle's flange running towards its other leg is left for
    /// a hand detail.
    #[arg(long)]
    no_bent_built_up: bool,
    /// O44 L34 (question 44's second form, decided 2026-12-04): no
    /// built-up end astride a gusset on a flange's face — as before, a
    /// member of two angles back to back ending at the joint whose backs
    /// lie parallel to the flange it bolts onto is left for a hand detail.
    #[arg(long)]
    no_astride_face: bool,
    /// O44 L34 (question 60, on by default): no bolts of its own for a
    /// plate on an angle of a built-up member carrying only plates bent
    /// from it by an end's few degrees (or welded to it) — as before, such
    /// an end left for a hand detail.
    #[arg(long)]
    no_tilted_built_up_holds: bool,
    /// O44 L34 (questions 58 and 65; measured, on by default): an end
    /// whose bolted leg's back faces away from the flange's outer face, at
    /// most 20° off and leaving over the toe, is no longer tried on the
    /// flange's inner face (by default it is, said NOT ON THE SAFE SIDE in
    /// the notes for its framing eccentricity).
    #[arg(long)]
    no_back_to_inner_face: bool,
    /// O44 L34 (question 65): a joint written
    /// with an end seated on a flange's inner face is not weighed against
    /// its plan without the seat after writing (by default it is, and
    /// planned again without the seat where that lays out more).
    #[arg(long)]
    back_in_unweighed: bool,
    /// O44 L34 (questions 59 to 68; on by default since 2026-12-09, after
    /// the measurement): an end at most 10° off on a flange's inner face,
    /// leaving over the heel, its bolted leg holding the direction of what
    /// it bolts onto within 1°, is not put onto the plate bent round the
    /// other leg with the far flat turned into its own plane (by default it
    /// is, said NOT ON THE SAFE SIDE for the twist left and the move) — the
    /// run before.
    #[arg(long)]
    no_tilted_over_heel: bool,
    /// O44 L34 (question 67): with the turned flat (not --no-tilted-over-heel), a joint written
    /// with an end on a turned flat is not weighed against its plan without
    /// the turned flat after writing (by default it is, and planned again
    /// without the turned flat where that lays out more).
    #[arg(long)]
    turned_unweighed: bool,
    /// O44 L34 (question 67): with the turned flat (not --no-tilted-over-heel), an end on a turned
    /// flat read by the plan where it is drawn (by default where it is
    /// moved to, square onto the flat, and kept clear there).
    #[arg(long)]
    turned_read_drawn: bool,
    /// O44 L34 (question 67's bound): with the turned flat (not --no-tilted-over-heel), the most an
    /// end may be moved square onto a turned flat, mm (by default 10; an
    /// end needing more is left, said).
    #[arg(long, default_value_t = 10.0)]
    turned_move_max: f64,
    /// O44 L34 (question 67's bound): the move square onto a turned flat
    /// also at most the plate's thickness (by default --turned-move-max
    /// alone).
    #[arg(long)]
    turned_move_by_plate: bool,
    /// O44 L34 (question 68): with the turned flat (not --no-tilted-over-heel), a turn kept for a
    /// member one of whose joints counts an end on a turned flat weighed
    /// by the ends it lays out only (by default by whole joints first over
    /// its joints, and taken back where its joints are then whole more
    /// often without it).
    #[arg(long)]
    turned_turns_by_ends: bool,
    /// O44 L34 (question 69, off by default): with the turned flat (not
    /// --no-tilted-over-heel), an end a few degrees off whose leg's back
    /// faces away from the flange's outer face, leaving the joint over the
    /// heel, read on the inner face's side onto the turned flat.
    #[arg(long)]
    back_over_heel: bool,
    /// O44 L34 (question 70, on by default): with the turned flat (not
    /// --no-tilted-over-heel), its plate's outline round each bolt drawn
    /// as before: with the end's own edge and end distances (not the
    /// larger of those and the plate's), round the bolt read across the
    /// flange's plane from where the end was placed, touching its
    /// distances.
    #[arg(long)]
    no_turned_plate_distances: bool,
    /// O44 L34 (question 73, off by default): each plate's own holding
    /// bolts kept the larger of the member's and the plate's edge and end
    /// distances from its outline every way (plus 0.2 mm for writing), the
    /// outline written round them where the drawing comes nearer.
    #[arg(long)]
    hold_plate_distances: bool,
    /// O44 L34 (question 77, off by default): a crossing bolt where two
    /// members' runs cross at a joint with nothing else to lay out — one
    /// bolt through the legs facing each other, a packing where they do not
    /// touch (`[[crossing]]`, structure file version 39); not drawn nor
    /// checked yet, the joint counted apart.
    #[arg(long)]
    crossing_bolt: bool,
    /// O44 L34 (question 77): the thickest packing a crossing bolt takes,
    /// mm.
    #[arg(long, default_value_t = 16.0)]
    crossing_packing_max: f64,
    /// O44 L34 (measured, off by default): a plate grown along the member
    /// it lies on for its holding bolts may be wider than the plate as
    /// planned where the bolts are — past the flange's heel on an outer
    /// face and past its toe, by what the bolts' distances ask.
    #[arg(long)]
    hold_grown_wide: bool,
    /// O44 L34 (open question 41 (b); measured, off by default): a plate
    /// stopping short of the work point that cannot get its holding bolts
    /// is grown along the member it lies on for them too.
    #[arg(long)]
    short_grown: bool,
    /// O44 L34 (question 41 (b)'s second step): with --hold-grown-wide or
    /// --short-grown, the members' turns weighed on plans with the grown
    /// plates, as before (by default they are weighed on plans without the
    /// growth).
    #[arg(long)]
    turns_with_growth: bool,
    /// O44 L34 (question 64): with --hold-grown-wide or --short-grown, a
    /// joint written with a grown plate is not weighed against its plan
    /// without the growth after writing (by default it is, and planned
    /// again without the growth where that lays out more).
    #[arg(long)]
    grown_unweighed: bool,
    /// O44 L34 (question 41 (b), its first step; measured, off by
    /// default): a plate grown by the two settings above grows only as far
    /// as its outline stays clear of the joint's members and the plates
    /// laid out before it, towards the side that is clear; neither side:
    /// not grown by them.
    #[arg(long)]
    grown_clear: bool,
    /// O44 L34 (decision 29): a level end of a horizontal plan whose axis
    /// runs more than 20° out of the flanges of what it would bolt onto (a
    /// plan diagonal at a leg) is named onto a level member ending at the
    /// joint whose flange's plane its axis runs out of by at most this
    /// many degrees (the outstanding leg of a tapered face's horizontal):
    /// bolted flat there or on a plate bent by as much, weighed joint by
    /// joint. 2 or less: off, the default (measured with 10 and with 5:
    /// no joint whole gained, as many joints worse as better) — the
    /// files are then those of before 2026-12-03.
    #[arg(long, default_value_t = 0.0)]
    level_near: f64,
    /// O44 L34 (decisions 29 and 30): the names of `--level-near` weighed
    /// joint by joint only, as first built (by default they are weighed
    /// member-wide before the run: a member so named is kept only where
    /// the joints it reaches lay out more member ends in all and no joint
    /// that was whole is lost — two or more whole layouts more).
    #[arg(long)]
    level_near_unweighed: bool,
    /// O44 L34 (decision 29's plate): a level end is named by its plane
    /// only onto a level member ending at the joint on its own side of
    /// the work point (at most 110° from it) — a plate on a horizontal
    /// running off on the far side would have to cross the work point,
    /// where the leg stands. Off by default (measured: see the theory
    /// page).
    #[arg(long)]
    level_side: bool,
    /// O44 L34 (decision 29's plate): where a plate's outline stopping
    /// short of the work point still runs into a part (a face diagonal or
    /// the leg's flange in its thickness), the ends on it are pulled back
    /// along their own lines until it is clear, a thicker stock thickness
    /// taken where the plate's free length asks: `level` for a plate in a
    /// horizontal plan's plane, `all` for every flat plate, `off` (the
    /// default) as before.
    #[arg(long, default_value = "off", value_parser = ["off", "level", "all"])]
    plate_back: String,
    /// O44 L34 (decision 20): a member no one roll lays flat at
    /// all its ends that lies flat at an end which is not its first bottom
    /// up, then out, is turned to lie flat at that first end (said in the
    /// notes). Off by default: measured, it lays out fewer joints whole —
    /// such a member stays flat where it lies flat.
    #[arg(long)]
    first_end_flat: bool,
    /// O44 L34 (decision 16): at the joints this run leaves that an
    /// earlier layout laid out, take that earlier layout out — the plates
    /// it made there and the values it set at the member ends (values
    /// given by hand stay); said in the notes and on the result line with
    /// how many plates and ends went. Off by default: such a joint keeps
    /// the earlier layout, listed as left with why, and the result line
    /// says how much is kept.
    #[arg(long)]
    take_out_left: bool,
    /// O44 L34: a joint written with a lapped end is not weighed against
    /// its plan without the lap, as before 2026-11-29 (by default a joint
    /// that lays out fewer ends with its laps after the checks after
    /// writing, or as many on more plates, is planned again without
    /// them, and with them again should that lay out less).
    #[arg(long)]
    laps_unweighed: bool,
    /// O44 L34: two light one-bolt ends on the two faces of one flange are
    /// not given one bolt through both and the flange, as before
    /// 2026-11-29 (by default, where such an end cannot be lapped for the
    /// other on the flange's other face and their bolts are the same, the
    /// two share one bolt — each line moved sideways to it within the
    /// shift limit, said in the notes; structure file version 33).
    #[arg(long)]
    no_shared_bolt: bool,
    /// O44 L34 (question 24): a member's half turn is not weighed once
    /// more where the checks after writing refuse its lapped end, as
    /// before 2026-11-29 (by default it is — with its joints planned
    /// without the lap, by the half turns' own rule — and the member
    /// turned where that lays out more of its ends, said in the notes:
    /// measured on eight private towers, six joints more laid out whole,
    /// none worse).
    #[arg(long)]
    no_lap_turn_again: bool,
    /// How many threads plan joints side by side (0: one per core of the
    /// machine; 1: one after another). The result is the same on any
    /// number.
    #[arg(long, default_value_t = 0)]
    threads: usize,
    /// The file written.
    #[arg(short, long)]
    output: PathBuf,
}

#[derive(clap::Args)]
struct LeftArgs {
    /// A laid-out structure file (.ohls).
    file: PathBuf,
    /// Only the joints whose main class is this (its key: clash,
    /// leg-off-flange, …).
    #[arg(long)]
    class: Option<String>,
    /// Each end's words too.
    #[arg(long)]
    words: bool,
    /// Also write the list as CSV (joint, laid out, main class, class,
    /// member, words: one row per end).
    #[arg(long)]
    csv: Option<PathBuf>,
}

fn run(a: &RunArgs) -> Result<(), String> {
    ohl_structure_link::set_layout_threads(a.threads);
    let text =
        std::fs::read_to_string(&a.file).map_err(|e| format!("{}: {e}", a.file.display()))?;
    // Joints and members written inline (`member = [{…}]`) as one table
    // each: the form every step finds them in (the same data).
    let text = ohl_structure_edit::edits::in_tables_form(&text);
    let (library, left_out) = ohl_structure_export::load_sections(&a.sections)?;
    for id in left_out {
        eprintln!("note: section library: \"{id}\" given twice, the first one kept");
    }
    let (bolts, unread) = ohl_structure_export::load_bolts(&a.bolts, Some(&a.file));
    for e in unread {
        eprintln!("note: bolt library: {e}");
    }
    let settings = ohl_structure_link::LayoutSettings {
        bolt: Some(ohl_structure_link::BoltArea::picked(
            None,
            a.bolt_diameter / 1000.0,
            None,
        )),
        pull_back: a.pull_back / 1000.0,
        exact_plan: true,
        clash_tries: true,
        solve_left: a.solve_left,
        two_plates: !a.no_two_plates,
        bigger_members: a.bigger_members,
        thickness_by_checks: !a.no_thickness_by_checks,
        built_up_holds: !a.no_built_up_holds,
        built_up_weighed: !a.built_up_unweighed,
        hold_class_legs: !a.hold_steep_as_legs,
        flange_sum: a.flange_sum,
        whole_honest: !a.whole_as_before,
        pull_flat: a.pull_flat,
        pull_flat_line: a.pull_flat_line,
        end_in_line: a.end_in_line,
        solids_clear: !a.no_solids_clear,
        bent_holds: !a.no_bent_holds,
        one_part_kept: !a.no_one_part_kept,
        one_part_together: a.one_part_together,
        parts_turn_first: a.parts_turn_first,
        lapped_clear: !a.no_lapped_clear,
        notch_plates: a.notch_plates,
        hold_shared: !a.no_hold_shared,
        hold_shared_more: !a.no_hold_shared_more,
        gusset_practice: !a.no_gusset_practice,
        bent_built_up: !a.no_bent_built_up,
        astride_face: !a.no_astride_face,
        tilted_built_up_holds: !a.no_tilted_built_up_holds,
        back_to_inner_face: !a.no_back_to_inner_face,
        back_in_weighed: !a.back_in_unweighed,
        tilted_over_heel: !a.no_tilted_over_heel,
        turned_weighed: !a.turned_unweighed,
        turned_solids: !a.turned_read_drawn,
        turned_move_max: a.turned_move_max / 1000.0,
        turned_move_by_plate: a.turned_move_by_plate,
        turned_whole_first: !a.turned_turns_by_ends,
        back_over_heel: a.back_over_heel,
        turned_plate_distances: !a.no_turned_plate_distances,
        hold_plate_distances: a.hold_plate_distances,
        crossing_bolt: a.crossing_bolt,
        crossing_packing_max: a.crossing_packing_max / 1000.0,
        hold_grown_wide: a.hold_grown_wide,
        short_grown: a.short_grown,
        turns_without_growth: !a.turns_with_growth,
        grown_weighed: !a.grown_unweighed,
        grown_clear: a.grown_clear,
        level_near: a.level_near,
        level_near_weighed: !a.level_near_unweighed,
        level_side: a.level_side,
        plate_back: match a.plate_back.as_str() {
            "level" => ohl_structure_link::PlateBack::Level,
            "all" => ohl_structure_link::PlateBack::All,
            _ => ohl_structure_link::PlateBack::Off,
        },
        first_end_flat: a.first_end_flat,
        take_out_left: a.take_out_left,
        lap_weighed: !a.laps_unweighed,
        shared_bolt: !a.no_shared_bolt,
        lap_turn_again: !a.no_lap_turn_again,
        ..Default::default()
    };
    let settings = if a.plates_as_before {
        settings.plates_before_l34()
    } else {
        settings
    };
    let ask = ohl_structure_link::RunAsk {
        library: &library,
        bolts: &bolts,
        settings: &settings,
        preset_fields: Default::default(),
        joints: (!a.joints.is_empty()).then(|| a.joints.iter().cloned().collect()),
        replace_hand: a.replace_hand,
    };
    let table = match &a.loads {
        Some(p) => Some(
            std::fs::read_to_string(p)
                .map_err(|e| format!("{}: {e}", p.display()))
                .and_then(|t| {
                    ohl_structure_loads::LoadTable::from_csv(&t)
                        .map_err(|e| format!("{}: {e}", p.display()))
                })?,
        ),
        None => None,
    };
    let loads = table
        .as_ref()
        .map(|table| ohl_structure_link::two_plates::Loads {
            table,
            recipes: &[],
        });
    let r = ohl_structure_link::lay_out_loads(&text, &ask, loads.as_ref())
        .map_err(|e| format!("{}: {e}", a.file.display()))?;
    ohl_structure_edit::write_whole(&a.output, r.text.as_bytes())
        .map_err(|e| format!("{}: {e}", a.output.display()))?;
    if a.notes {
        for n in &r.notes {
            println!("note: {n}");
        }
    }
    // (L34, decision 28) The share of the joints the layout can lay out;
    // those with nothing to lay out counted apart.
    let share = left_reasons::WholeShare::of_run(&r);
    let solved = r.solved.len();
    println!(
        "{}: {} joints asked, {}{}; {:.0} s → {}",
        a.file.display(),
        r.joints.len(),
        share.words(),
        if a.solve_left {
            format!(" (Solve the clashes after the run solved {solved})")
        } else {
            String::new()
        },
        r.seconds,
        a.output.display()
    );
    // (L34, decision 16) The earlier layout at the joints the run leaves:
    // taken out where asked, else kept — said either way.
    if !r.earlier.is_empty() {
        let (plates, ends) = ohl_structure_link::earlier_layout::counts(&r.earlier);
        println!(
            "{} joint(s) this run leaves had an earlier layout: {plates} plate(s) and the \
             layout's values at {ends} member end(s) {}",
            r.earlier.len(),
            if r.earlier_out {
                "taken out (--take-out-left)"
            } else {
                "kept in the file (--take-out-left takes them out)"
            }
        );
        if a.notes {
            for e in &r.earlier {
                println!("    {}", e.words());
            }
        }
    }
    Ok(())
}

fn left(a: &LeftArgs) -> Result<(), String> {
    let text =
        std::fs::read_to_string(&a.file).map_err(|e| format!("{}: {e}", a.file.display()))?;
    let only = match &a.class {
        Some(k) => Some(LeftReason::of_key(k).ok_or_else(|| {
            format!(
                "--class {k}: one of {}",
                LeftReason::ALL.map(LeftReason::key).join(", ")
            )
        })?),
        None => None,
    };
    let left =
        left_reasons::joints_left(&text).map_err(|e| format!("{}: {e}", a.file.display()))?;
    let whole =
        left_reasons::joints_whole(&text).map_err(|e| format!("{}: {e}", a.file.display()))?;
    let t = <ohl_structures::StructureType as ohl_structures::LibraryItem>::parse(&a.file, &text)
        .map_err(|e| format!("{}: {}", a.file.display(), e.message))?;
    let listed: BTreeSet<&str> = left.iter().map(|j| j.joint.as_str()).collect();
    let others = t
        .nodes
        .iter()
        .filter(|n| !listed.contains(n.id.as_str()) && !whole.contains(&n.id))
        .count();
    let mut csv = String::from("joint,laid out,main class,class,member,words\n");
    for j in left.iter().filter(|j| only.is_none_or(|c| j.main() == c)) {
        let classes: Vec<&str> = j.classes().into_iter().map(LeftReason::key).collect();
        println!(
            "{}  {}  {}  [{}]  {} reason(s)",
            j.joint,
            if j.written {
                "laid out"
            } else {
                "not laid out"
            },
            j.main().key(),
            classes.join(", "),
            j.ends.len()
        );
        for e in &j.ends {
            if a.words {
                println!("    {}: {}", e.reason.key(), e.words);
            }
            let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            let _ = writeln!(
                csv,
                "{},{},{},{},{},{}",
                q(&j.joint),
                u8::from(j.written),
                j.main().key(),
                e.reason.key(),
                q(&e.member),
                q(&e.words)
            );
        }
    }
    // (L34, decision 28) The share of the joints the layout can lay out
    // (whole and left); the others counted apart.
    let share = left_reasons::WholeShare {
        whole: whole.len(),
        left: left.len(),
        nothing: others,
        kinds: None,
    };
    println!(
        "\n{} joints: {} (not in the layout record: nothing for the layout there, or never \
         laid out)",
        t.nodes.len(),
        share.words()
    );
    println!("\nclass                joints (main)  joints (any)  ends   what to look at");
    for (c, (main, any, ends)) in left_reasons::counts(&left) {
        println!(
            "{:<20} {main:>14}  {any:>12}  {ends:>5}   {}",
            c.key(),
            c.check()
        );
    }
    if let Some(p) = &a.csv {
        std::fs::write(p, csv).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = Args::parse();
    let r = match &args.command {
        Command::Run(a) => run(a),
        Command::Left(a) => left(a),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
