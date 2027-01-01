// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! `ohl project commit|history|status|branch|checkout|tag|diff|merge|revert|
//! review|grant|route-history|route-tag|snapshot|check-routes|bundle`: version control and collaboration of a project
//! file (`ohl_session::versions`, `ohl_session::collab`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::Subcommand;
use ohl_session::collab::Grant;
use ohl_session::revision_releases::{HeldAt, Releases, release_changes};
use ohl_session::versions::{
    Change, Choices, Diff, Head, MergeKind, MergeOutcome, RefKind, Side, State, diff, short,
};
use ohl_session::{Session, SessionError};

#[derive(Subcommand)]
pub enum VersionCommand {
    /// Record the working state (line and libraries) as a revision on the
    /// current branch.
    Commit {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Why: "Raised T12 by 3 m for the road crossing".
        #[arg(long, short)]
        message: String,
    },
    /// The revisions, newest first, with their branches and tags (the
    /// operation log is `ohl project log`).
    History {
        /// Project file.
        project: PathBuf,
        /// At most this many.
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// The current branch and the uncommitted changes.
    Status {
        /// Project file.
        project: PathBuf,
    },
    /// List branches and tags; with NAME make a branch (or protect,
    /// unprotect or delete one).
    Branch {
        /// Project file.
        project: PathBuf,
        /// Branch name.
        name: Option<String>,
        /// User name.
        #[arg(long)]
        user: Option<String>,
        /// Make it at this branch, tag or revision (default: the head).
        #[arg(long)]
        at: Option<String>,
        /// Admin: protect it (changed only by admins or approved reviews).
        #[arg(long, conflicts_with_all = ["unprotect", "delete"])]
        protect: bool,
        /// Admin: lift the protection.
        #[arg(long, conflicts_with = "delete")]
        unprotect: bool,
        /// Delete it (lists what goes with it; applied with --confirm).
        #[arg(long)]
        delete: bool,
        /// Confirms the deletion.
        #[arg(long)]
        confirm: bool,
    },
    /// Work on project line (branch) TARGET: the commands act on it from
    /// now on. Nothing changes; uncommitted work stays on its line. A tag
    /// or revision is worked on as a new line: branch NAME --at TAG.
    Checkout {
        /// Project file.
        project: PathBuf,
        /// Branch, tag or revision.
        target: String,
        /// User name.
        #[arg(long)]
        user: String,
    },
    /// Name a revision for good, e.g. "IFC rev B" (or delete a tag).
    Tag {
        /// Project file.
        project: PathBuf,
        /// Tag name.
        name: String,
        /// User name.
        #[arg(long)]
        user: String,
        /// The revision (default: the head).
        #[arg(long)]
        at: Option<String>,
        /// Note.
        #[arg(long, default_value = "")]
        note: String,
        /// Admin: delete it (with --confirm).
        #[arg(long)]
        delete: bool,
        /// Confirms the deletion.
        #[arg(long)]
        confirm: bool,
    },
    /// Differences between two revisions (default: the head and the
    /// working state), field by field; --impact solves the touched
    /// sections on both sides.
    Diff {
        /// Project file.
        project: PathBuf,
        /// From: branch, tag or revision (default: HEAD).
        from: Option<String>,
        /// To (default: the working state).
        to: Option<String>,
        /// Only the objects, without their fields.
        #[arg(long)]
        brief: bool,
        /// Solve the touched sections on both sides: largest sag and
        /// tension, smallest ground clearance.
        #[arg(long)]
        impact: bool,
        /// Weather case file for --impact (default: still air at
        /// --temperature).
        #[arg(long)]
        weather: Option<PathBuf>,
        /// Case of the weather file (default: its first).
        #[arg(long)]
        case: Option<String>,
        /// Wire temperature without a weather file, °C.
        #[arg(long, default_value_t = 15.0)]
        temperature: f64,
        /// Wires for states without a wire library (default: the shipped
        /// libraries/cables).
        #[arg(long)]
        library: Option<PathBuf>,
        /// Terrain surface of the project for clearances (default: the
        /// surface of the checks, else the only one it keeps).
        #[arg(long)]
        surface: Option<String>,
        /// Sections solved at most.
        #[arg(long, default_value_t = 500)]
        max_sections: usize,
        /// Time limit, s.
        #[arg(long, default_value_t = 60.0)]
        time_limit: f64,
    },
    /// Merge a branch (tag, revision) into the current branch; conflicts
    /// are listed and settled with --choose KEY=ours|theirs.
    Merge {
        /// Project file.
        project: PathBuf,
        /// Branch, tag or revision.
        other: String,
        /// User name.
        #[arg(long)]
        user: String,
        /// Message of the merge revision.
        #[arg(long, short)]
        message: Option<String>,
        /// KEY=ours|theirs (repeatable); KEY as listed (`structure:T6`,
        /// `structure:T6/position`, `library:cables/x.ohlw`).
        #[arg(long = "choose")]
        choose: Vec<String>,
        /// Only show what the merge would do.
        #[arg(long)]
        preview: bool,
    },
    /// A new revision undoing another's changes.
    Revert {
        /// Project file.
        project: PathBuf,
        /// The revision.
        revision: String,
        /// User name.
        #[arg(long)]
        user: String,
        /// Message.
        #[arg(long, short)]
        message: Option<String>,
        /// KEY=ours|theirs (repeatable), for changes made since.
        #[arg(long = "choose")]
        choose: Vec<String>,
    },
    /// Reviews: list; --submit BRANCH; --approve/--reject/--merge ID.
    Review {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: Option<String>,
        /// Submit this branch for review.
        #[arg(long, conflicts_with_all = ["approve", "reject", "merge"])]
        submit: Option<String>,
        /// Branch to merge it into.
        #[arg(long, default_value = "main")]
        into: String,
        /// Reviewer (repeatable).
        #[arg(long = "reviewer")]
        reviewers: Vec<String>,
        /// Approve review ID.
        #[arg(long, conflicts_with_all = ["reject", "merge"])]
        approve: Option<i64>,
        /// Reject review ID.
        #[arg(long, conflicts_with = "merge")]
        reject: Option<i64>,
        /// Merge approved review ID into its target project line.
        #[arg(long)]
        merge: Option<i64>,
        /// Note or comment.
        #[arg(long, default_value = "")]
        note: String,
        /// KEY=ours|theirs for the merge (repeatable).
        #[arg(long = "choose")]
        choose: Vec<String>,
    },
    /// Admin: limit what a user (or role:NAME) may edit; without
    /// --subject lists the grants.
    Grant {
        /// Project file.
        project: PathBuf,
        /// Admin doing it.
        #[arg(long)]
        by: Option<String>,
        /// User, or role:designer.
        #[arg(long)]
        subject: Option<String>,
        /// Kind (repeatable): structure, section, jumper, route, meta,
        /// library.
        #[arg(long = "kind")]
        kinds: Vec<String>,
        /// Object (repeatable): T12 or structure:T12.
        #[arg(long = "object")]
        objects: Vec<String>,
        /// Plan area "X,Y;X,Y;X,Y…" (m, project coordinates).
        #[arg(long, allow_hyphen_values = true)]
        area: Option<String>,
        /// Note.
        #[arg(long, default_value = "")]
        note: String,
        /// Remove grant ID.
        #[arg(long, conflicts_with = "subject")]
        revoke: Option<i64>,
        /// A grant on this branch over routes only (O17, R4; by its maker
        /// or an admin): with `--revoke`, a grant of that branch.
        #[arg(long)]
        branch: Option<String>,
        /// With `--branch`: a route it is given on (repeatable; none: the
        /// routes the branch covers).
        #[arg(long = "route")]
        routes: Vec<String>,
    },
    /// The routes' histories (session schema 8): without ROUTE each
    /// route's main and tags; with ROUTE its revisions, newest first, and
    /// what each changed on the route ("" or `model`: the model's own
    /// history — the line settings, the reports and the library files).
    RouteHistory {
        /// Project file.
        project: PathBuf,
        /// Route.
        route: Option<String>,
        /// At most this many.
        #[arg(long, default_value_t = 50)]
        limit: usize,
        /// List each revision's objects (added, joined, changed, left,
        /// deleted).
        #[arg(long)]
        objects: bool,
        /// List each revision's operation log entries (the edits on the
        /// route since its revision before).
        #[arg(long)]
        log: bool,
    },
    /// Name a route's revision for good, e.g. "issued for construction"
    /// (made by who edits the route; default: the route's main).
    RouteTag {
        /// Project file.
        project: PathBuf,
        /// Route ("model": the model's own history).
        route: String,
        /// Tag name.
        name: String,
        /// User name.
        #[arg(long)]
        user: String,
        /// The route revision (an id, or ROUTE:TAG).
        #[arg(long)]
        at: Option<String>,
        /// Note.
        #[arg(long, default_value = "")]
        note: String,
    },
    /// List the network snapshots, or (admin) take one: every route's
    /// main now.
    Snapshot {
        /// Project file.
        project: PathBuf,
        /// Snapshot name (none: list them).
        name: Option<String>,
        /// User name.
        #[arg(long)]
        user: Option<String>,
        /// Note.
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Branches over routes (O17, R2): `list`; `new NAME --route A
    /// [--route B] [--from main|TAG|BRANCH]` (from another branch: a
    /// stage); `status NAME` (routes covered and reached, what changed per
    /// route, merge groups, overlaps); `widen`/`narrow NAME --route R`;
    /// `merge NAME [--route R…]` (into the mains, all at once or a merge
    /// group); `bring-in NAME`; `compare NAME --other NAME2`; `stage`,
    /// `open`, `drop NAME`; `close NAME --tag TAG` (a stage built). Rights
    /// on it (R4): `members NAME` (its maker, the grants on it, who is
    /// asked about a route after a widening); `extend NAME --grant ID
    /// --route R` (a grant ticked after a widening); `submit NAME
    /// --reviewer U…` (with `--route R`: its part there again, alone);
    /// `approve`/`reject NAME --route R` (without: approved on every route
    /// still waiting, the whole review rejected); `approvals NAME`; `audit
    /// [NAME]`.
    RouteBranch {
        /// Project file.
        project: PathBuf,
        /// What to do.
        #[arg(value_parser = ["list", "new", "status", "widen", "narrow", "merge", "bring-in", "compare", "stage", "open", "drop", "close", "members", "extend", "submit", "approve", "reject", "approvals", "audit"])]
        action: String,
        /// The branch.
        name: Option<String>,
        /// Route (repeat for several).
        #[arg(long = "route")]
        routes: Vec<String>,
        /// Made from (`main`, a tag or revision, or another branch).
        #[arg(long, default_value = "main")]
        from: String,
        /// User name.
        #[arg(long)]
        user: Option<String>,
        /// What the work is (new) or the merge's message (merge).
        #[arg(long, default_value = "")]
        message: String,
        /// The other branch (compare).
        #[arg(long)]
        other: Option<String>,
        /// The tag closing a stage (close).
        #[arg(long)]
        tag: Option<String>,
        /// A reviewer (submit; repeatable).
        #[arg(long = "reviewer")]
        reviewers: Vec<String>,
        /// A grant on the branch (extend).
        #[arg(long)]
        grant: Option<i64>,
    },
    /// Measure R2 (O17): a branch over ROUTES routes with CHANGES
    /// structures moved, merged into the mains (edits the project).
    BenchRouteMerge {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Structures moved on the branch.
        #[arg(long, default_value_t = 100)]
        changes: usize,
        /// Routes the branch covers.
        #[arg(long, default_value_t = 3)]
        routes: usize,
        /// Rounds.
        #[arg(long, default_value_t = 5)]
        rounds: usize,
        /// Flat trees, as a project file keeps them (default: split, as a
        /// network's model).
        #[arg(long)]
        flat: bool,
    },
    /// What a branch over routes changes (O17, R3): routes covered,
    /// reached and read live, objects added, changed, deleted and replaced
    /// by kind, sections and structures whose results change, library
    /// files, shared towers, circuits, overlaps; the checks and the
    /// engineering impact on demand. As text, JSON or HTML.
    BranchSummary {
        /// Project file.
        project: PathBuf,
        /// The branch over routes.
        name: String,
        /// The page as JSON on standard output.
        #[arg(long)]
        json: bool,
        /// The page as HTML into this file.
        #[arg(long)]
        html: Option<PathBuf>,
        /// The performed checks of the main line against the branch's.
        #[arg(long)]
        checks: bool,
        /// Solve the touched sections before and after.
        #[arg(long)]
        impact: bool,
        /// Weather case file for --impact (default: still air at
        /// --temperature).
        #[arg(long)]
        weather: Option<PathBuf>,
        /// Case of the weather file (default: its first).
        #[arg(long)]
        case: Option<String>,
        /// Wire temperature without a weather file, °C.
        #[arg(long, default_value_t = 15.0)]
        temperature: f64,
        /// Wires for states without a wire library (default: the shipped
        /// libraries/cables).
        #[arg(long)]
        library: Option<PathBuf>,
        /// Terrain surface of the project for clearances (default: the
        /// surface of the checks, else the only one it keeps).
        #[arg(long)]
        surface: Option<String>,
        /// Sections solved at most.
        #[arg(long, default_value_t = 500)]
        max_sections: usize,
        /// Time limit, s.
        #[arg(long, default_value_t = 60.0)]
        time_limit: f64,
    },
    /// Measure the page of a branch over routes (R3) on a project file:
    /// made whole, read again, brought up to date after one command, the
    /// overlap index, the routes read live. Edits the project.
    BenchBranchPage {
        /// Project file.
        project: PathBuf,
        /// User name.
        #[arg(long)]
        user: String,
        /// Structures moved on the branch.
        #[arg(long, default_value_t = 1000)]
        changes: usize,
        /// Routes the branch covers.
        #[arg(long, default_value_t = 3)]
        routes: usize,
        /// Rounds.
        #[arg(long, default_value_t = 5)]
        rounds: usize,
        /// Flat trees, as a project file keeps them (default: split, as a
        /// network's model).
        #[arg(long)]
        flat: bool,
        /// Structures replaced in place on both branches (renamed copies
        /// where they stand, their sections taking them, the old ones
        /// deleted): the page's replacements and the overlaps of objects
        /// added under one id measured too.
        #[arg(long, default_value_t = 0)]
        replace: usize,
    },
    /// Measure R4 (O17): a member's command on a branch over routes
    /// against its maker's, and the network's one function asked on a
    /// branch against on main (edits the project: users, a branch, a
    /// grant).
    BenchBranchRights {
        /// Project file.
        project: PathBuf,
        /// User name (an admin of the project).
        #[arg(long)]
        user: String,
        /// Rounds.
        #[arg(long, default_value_t = 20)]
        rounds: usize,
    },
    /// Check the route histories: every revision rebuilt from its route
    /// revisions equals it, to the bit.
    CheckRoutes {
        /// Project file.
        project: PathBuf,
    },
    /// Offline work: write a branch with its history to a file, or read
    /// one back as a branch (then merge it).
    Bundle {
        /// Project file.
        project: PathBuf,
        /// Branch to write.
        #[arg(long, requires = "out", conflicts_with = "import")]
        export: Option<String>,
        /// Bundle file written.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Bundle file read.
        #[arg(long, requires = "user")]
        import: Option<PathBuf>,
        /// Branch name for the import (default: the bundle's).
        #[arg(long = "as")]
        as_branch: Option<String>,
        /// User name.
        #[arg(long)]
        user: Option<String>,
    },
}

fn open(path: &Path) -> Result<Session, String> {
    Session::open(path).map_err(|e| e.to_string())
}

/// A route as the output names it.
/// `ohl project route-branch`.
#[allow(clippy::too_many_arguments)]
fn route_branch(
    project: &Path,
    action: &str,
    name: Option<&str>,
    routes: &[String],
    from: &str,
    user: Option<&str>,
    message: &str,
    other: Option<&str>,
    tag: Option<&str>,
) -> Result<(), String> {
    use ohl_session::route_branches::BranchState;
    let routes: std::collections::BTreeSet<String> = routes
        .iter()
        .map(|r| {
            if r == "model" {
                String::new()
            } else {
                r.clone()
            }
        })
        .collect();
    let user_of = |what: &str| user.ok_or(format!("--user is needed for {what}"));
    let name_of = || name.ok_or(format!("{action}: name the branch"));
    let one_route = || -> Result<String, String> {
        match routes.iter().collect::<Vec<_>>()[..] {
            [r] => Ok(r.clone()),
            _ => Err(format!("{action}: give one --route")),
        }
    };
    if action == "list" || action == "status" || action == "compare" {
        let s = crate::project::open_read_only(project)?;
        let all = s.route_branches().map_err(err)?;
        if action == "list" {
            if all.is_empty() {
                println!("no branch over routes: ohl project route-branch FILE new NAME --route R");
            }
            for (n, b) in &all {
                let work = s.route_branch_work(n).map_err(err)?;
                println!(
                    "{n}  {}  covers {}{}  by {}{}",
                    b.state.as_str(),
                    list(&b.covered),
                    if work.reached.is_empty() {
                        String::new()
                    } else {
                        format!(", reaches {}", list(&work.reached))
                    },
                    b.by,
                    b.parent
                        .as_ref()
                        .map(|p| format!(", a stage of {p}"))
                        .unwrap_or_default()
                );
            }
            return Ok(());
        }
        let n = name_of()?;
        if action == "compare" {
            let o = other.ok_or("compare: --other NAME")?;
            let c = s.compare_route_branches(n, o).map_err(err)?;
            println!("{n} against {o}: {}", c.diff.summary());
            for (r, k) in &c.routes {
                println!("  {}: {k} object(s) differ", route_name(r));
            }
            return Ok(());
        }
        let b = s.route_branch(n).map_err(err)?;
        let work = s.route_branch_work(n).map_err(err)?;
        println!(
            "{n}: {} (by {}{})",
            b.state.as_str(),
            b.by,
            if b.description.is_empty() {
                String::new()
            } else {
                format!(": {}", b.description)
            }
        );
        println!("  covers {}", list(&b.covered));
        if !work.reached.is_empty() {
            println!("  reaches {}", list(&work.reached));
        }
        if !b.merged.is_empty() {
            println!("  merged already: {}", list(&b.merged));
        }
        for (r, w) in &work.routes {
            println!(
                "  {}: {} added, {} changed, {} deleted{}{}",
                route_name(r),
                w.added.len(),
                w.changed.len(),
                w.deleted.len(),
                if w.libraries > 0 {
                    format!(", {} library file(s)", w.libraries)
                } else {
                    String::new()
                },
                if w.behind {
                    " (its main moved on: bring in)"
                } else {
                    ""
                }
            );
        }
        for g in &work.groups {
            println!("  merge group: {}", list(g));
        }
        if work.uncommitted {
            println!("  changes not committed (not counted)");
        }
        for o in s.route_branch_overlaps(n).map_err(err)? {
            println!(
                "  overlaps with {}: {} object(s)",
                o.branch,
                o.overlaps.len()
            );
            for x in &o.overlaps {
                println!("    {x:?}");
            }
        }
        return Ok(());
    }
    let mut s = open(project)?;
    let n = name_of()?;
    match action {
        "new" => {
            let b = s
                .create_route_branch(user_of("new")?, n, &routes, from, message)
                .map_err(err)?;
            println!(
                "branch \"{n}\" over {} from {}{}",
                list(&b.covered),
                short(&b.from),
                b.parent
                    .map(|p| format!(" (a stage of {p})"))
                    .unwrap_or_default()
            );
        }
        "widen" => {
            let r = one_route()?;
            s.widen_route_branch(user_of("widen")?, n, &r)
                .map_err(err)?;
            println!("branch \"{n}\" widened to {}", route_name(&r));
        }
        "narrow" => {
            let r = one_route()?;
            s.narrow_route_branch(user_of("narrow")?, n, &r)
                .map_err(err)?;
            println!("branch \"{n}\" narrowed: {} taken off", route_name(&r));
        }
        "merge" => {
            s.select_line(ohl_session::versions::MAIN).map_err(err)?;
            let group = (!routes.is_empty()).then_some(&routes);
            let m = (!message.trim().is_empty()).then_some(message);
            let out = s
                .merge_route_branch(user_of("merge")?, n, group, m, &Choices::new())
                .map_err(err)?;
            println!(
                "merged {} into the mains of {}: revision {}{}",
                n,
                list(&out.routes),
                out.revision.short(),
                if out.all {
                    " (the branch merged whole)"
                } else {
                    ""
                }
            );
        }
        "refresh" => {
            let l = s
                .refresh_route_branch(user_of("refresh")?, n)
                .map_err(err)?;
            if l.live.is_empty() {
                println!("\"{n}\": no route to read live now");
            } else {
                println!(
                    "\"{n}\": {} read live from their mains ({} objects)",
                    list(&l.live),
                    l.objects
                );
            }
            for (r, why) in &l.held {
                println!("  {} held at its base: {why}", route_name(r));
            }
        }
        "bring-in" => {
            s.select_line(n).map_err(err)?;
            s.bring_in_route_branch(user_of("bring-in")?, n, &Choices::new())
                .map_err(err)?;
            println!("brought the mains' changes into \"{n}\"");
        }
        "stage" | "open" | "drop" => {
            let state = match action {
                "stage" => BranchState::Stage,
                "open" => BranchState::Open,
                _ => BranchState::Dropped,
            };
            s.set_route_branch_state(user_of(action)?, n, state)
                .map_err(err)?;
            println!("branch \"{n}\": {}", state.as_str());
        }
        "close" => {
            let t = tag.ok_or("close: --tag TAG")?;
            s.close_stage(user_of("close")?, n, t).map_err(err)?;
            println!("stage \"{n}\" closed with tag \"{t}\"");
        }
        _ => return Err(format!("unknown action {action}")),
    }
    Ok(())
}

/// `ohl project route-branch` — rights on a branch over routes (O17, R4).
#[allow(clippy::too_many_arguments)]
fn route_branch_rights(
    project: &Path,
    action: &str,
    name: Option<&str>,
    routes: &[String],
    user: Option<&str>,
    message: &str,
    reviewers: &[String],
    grant: Option<i64>,
) -> Result<(), String> {
    use ohl_session::branch_rights::route_words;
    // `model`: the model's own history.
    let routes: Vec<String> = routes
        .iter()
        .map(|r| {
            if r == "model" {
                String::new()
            } else {
                r.clone()
            }
        })
        .collect();
    let user_of = |what: &str| user.ok_or(format!("--user is needed for {what}"));
    if action == "audit" {
        let s = crate::project::open_read_only(project)?;
        let all = s.route_branch_audit(name).map_err(err)?;
        if all.is_empty() {
            println!("nothing done on a branch over routes yet");
        }
        for a in all {
            println!(
                "{}  {:<10} {:<10} {}{}",
                a.time.get(..16).unwrap_or(&a.time),
                a.user,
                a.branch,
                a.act,
                if a.detail.is_empty() {
                    String::new()
                } else {
                    format!(": {}", a.detail)
                }
            );
        }
        return Ok(());
    }
    let n = name.ok_or(format!("{action}: name the branch"))?;
    let one_route = || -> Result<Option<String>, String> {
        match routes.iter().collect::<Vec<_>>()[..] {
            [] => Ok(None),
            [r] => Ok(Some(r.clone())),
            _ => Err(format!("{action}: give one --route")),
        }
    };
    if action == "members" || action == "approvals" {
        let s = crate::project::open_read_only(project)?;
        let b = s.route_branch(n).map_err(err)?;
        if action == "members" {
            println!("\"{n}\": made by {}; admins work on it too", b.by);
            let grants = s.branch_grants(Some(n)).map_err(err)?;
            if grants.is_empty() {
                println!(
                    "  no member: ohl project grant FILE --by {} --subject USER --branch {n}",
                    b.by
                );
            }
            for g in &grants {
                println!(
                    "  #{} {} may edit {} (given by {})",
                    g.id,
                    g.grant.subject,
                    g.grant.describe(),
                    g.by
                );
            }
            for r in &b.covered {
                let asked = s.branch_grants_without(n, r).map_err(err)?;
                if !asked.is_empty() {
                    let who: Vec<String> = asked
                        .iter()
                        .map(|g| format!("#{} {}", g.id, g.grant.subject))
                        .collect();
                    println!(
                        "  not given on {} (extend after the widening?): {}",
                        route_words(r),
                        who.join(", ")
                    );
                }
            }
        } else {
            let states = s.route_approvals(n).map_err(err)?;
            if states.is_empty() {
                println!("\"{n}\" changed no route yet");
            }
            for a in states {
                let a = ohl_server::admin::ApprovalRow::from(a);
                let done = a.words();
                println!(
                    "  {:<28} {}{}",
                    route_words(&a.route),
                    match a.state() {
                        "no approval needed" => "no approval needed (main not protected)",
                        "waiting" => "waiting for an approval",
                        state => state,
                    },
                    if done.is_empty() {
                        String::new()
                    } else {
                        format!("; {done}")
                    }
                );
            }
        }
        return Ok(());
    }
    let mut s = open(project)?;
    match action {
        "extend" => {
            let r = one_route()?.ok_or("extend: give the --route")?;
            let id = grant.ok_or("extend: give the --grant ID")?;
            s.extend_branch_grant(user_of("extend")?, n, id, &r)
                .map_err(err)?;
            println!("grant #{id} on \"{n}\" extended to {}", route_words(&r));
        }
        "submit" if !routes.is_empty() => {
            let r = one_route()?.expect("one is given");
            if !reviewers.is_empty() {
                return Err("submit --route: the review keeps its reviewers".into());
            }
            s.submit_route_again(user_of("submit")?, n, &r, message)
                .map_err(err)?;
            println!("\"{n}\" submitted again on {}", route_words(&r));
        }
        "submit" => {
            let (id, needed) = s
                .submit_route_branch(user_of("submit")?, n, reviewers, message)
                .map_err(err)?;
            let list: Vec<String> = needed.iter().map(|r| route_words(r)).collect();
            println!(
                "\"{n}\" submitted for review #{id}{}",
                if list.is_empty() {
                    String::new()
                } else {
                    format!("; approvals needed on {}", list.join(", "))
                }
            );
        }
        "approve" | "reject" => {
            let r = one_route()?;
            let decided = s
                .decide_route_approval(
                    user_of(action)?,
                    n,
                    r.as_deref(),
                    action == "approve",
                    message,
                    None,
                )
                .map_err(err)?;
            let list: Vec<String> = decided.iter().map(|r| route_words(r)).collect();
            let whole = r.is_none() && action == "reject";
            println!(
                "\"{n}\": {}{} {}",
                if whole { "the whole review " } else { "" },
                if action == "approve" {
                    "approved"
                } else {
                    "rejected"
                },
                list.join(", ")
            );
        }
        _ => return Err(format!("unknown action {action}")),
    }
    Ok(())
}

/// `ohl project branch-summary`.
fn branch_summary(
    project: &Path,
    name: &str,
    json: bool,
    html: Option<&Path>,
    checks: bool,
    impact: Option<ImpactArgs>,
) -> Result<(), String> {
    use ohl_session::branch_page::{read_words, route_words};
    let s = crate::project::open_read_only(project)?;
    let started = std::time::Instant::now();
    let page = s.branch_page(name).map_err(err)?;
    let page_ms = started.elapsed().as_secs_f64() * 1e3;
    let checks = if checks {
        Some(s.branch_checks(name).map_err(err)?)
    } else {
        None
    };
    let impact = match impact {
        Some(args) => {
            let (a, b, d) = s.branch_before_after(name).map_err(err)?;
            let held = s.branch_releases(name).map_err(err)?;
            Some(impact_text(&s, [&a, &b], &held, &d, args)?)
        }
        None => None,
    };
    if let Some(path) = html {
        std::fs::write(path, page.to_html(checks.as_deref(), impact.as_deref()))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if json {
        let mut v = serde_json::to_value(&page).map_err(|e| e.to_string())?;
        if let Some(c) = &checks {
            v["checks"] = serde_json::to_value(c).map_err(|e| e.to_string())?;
        }
        if let Some(i) = &impact {
            v["impact"] = serde_json::Value::String(i.clone());
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let routes = |v: &[String]| -> String {
        if v.is_empty() {
            "none".to_owned()
        } else {
            v.iter()
                .map(|r| route_words(r))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    println!(
        "What branch {name} changes ({}, by {}; made in {page_ms:.1} ms)",
        page.state, page.by
    );
    println!("  covers {}", routes(&page.covered));
    println!("  reaches {}", routes(&page.reached));
    for r in &page.reads {
        println!("  {}: {}", route_words(&r.route), read_words(&r.read));
    }
    for g in &page.groups {
        println!("  merge group: {}", routes(g));
    }
    if page.uncommitted {
        println!("  work not committed counted");
    }
    for c in &page.counts {
        println!(
            "  {}: {} added, {} changed, {} deleted, {} replaced",
            c.kind, c.added, c.changed, c.deleted, c.replaced
        );
    }
    if page.hidden > 0 {
        println!("  {} object(s) you have no access to", page.hidden);
    }
    for r in &page.replaced {
        println!("  {}", r.words());
    }
    println!(
        "  {} section(s) whose wire changes, {} structure(s) whose loads change",
        page.sections.len(),
        page.structures.len()
    );
    for l in &page.libraries {
        println!(
            "  library {}/{}: {}{}",
            l.kind,
            l.name,
            l.how,
            l.was
                .as_ref()
                .map(|w| format!(" (was {w})"))
                .unwrap_or_default()
        );
    }
    for x in &page.shared {
        println!(
            "  shared tower {} on {}{}",
            x.structure,
            routes(&x.routes),
            if x.review {
                format!(": reaches {}, their review needed", routes(&x.reached))
            } else {
                String::new()
            }
        );
    }
    for c in &page.circuits {
        println!(
            "  circuit {} on {}: {} section(s) changed",
            c.circuit,
            routes(&c.routes),
            c.sections.len()
        );
    }
    for o in &page.overlaps {
        println!("  overlaps with {}: {}", o.branch, o.objects.join("; "));
    }
    if let Some(c) = &checks {
        for x in c {
            println!(
                "  check {} ({}): main {}, branch {} — {}",
                x.report,
                x.title,
                x.main.as_deref().unwrap_or("—"),
                x.branch.as_deref().unwrap_or("—"),
                x.state
            );
        }
    }
    if let Some(i) = &impact {
        print!("{i}");
    }
    Ok(())
}

/// Routes listed by name.
fn list(routes: &std::collections::BTreeSet<String>) -> String {
    if routes.is_empty() {
        return "no route".to_owned();
    }
    routes
        .iter()
        .map(|r| route_name(r))
        .collect::<Vec<_>>()
        .join(", ")
}

fn route_name(route: &str) -> String {
    if route.is_empty() {
        "the model's own history".to_owned()
    } else {
        format!("route {route}")
    }
}

fn err(e: SessionError) -> String {
    e.to_string()
}

fn need<'a>(user: &'a Option<String>, what: &str) -> Result<&'a str, String> {
    user.as_deref()
        .ok_or_else(|| format!("{what}: give --user (or --by)"))
}

fn choices(list: &[String]) -> Result<Choices, String> {
    list.iter()
        .map(|c| {
            let (k, side) = c
                .rsplit_once('=')
                .ok_or_else(|| format!("--choose \"{c}\": KEY=ours, KEY=theirs or KEY=both"))?;
            Ok((k.trim().to_owned(), Side::parse(side.trim()).map_err(err)?))
        })
        .collect()
}

fn value(v: &Option<serde_json::Value>) -> String {
    match v {
        None => "(none)".into(),
        Some(v) => {
            let t = v.to_string();
            if t.chars().count() > 70 {
                format!("{}…", t.chars().take(70).collect::<String>())
            } else {
                t
            }
        }
    }
}

fn print_diff(d: &Diff, brief: bool) {
    println!("{}", d.summary());
    for o in &d.objects {
        let sign = match o.change {
            Change::Added => '+',
            Change::Removed => '-',
            Change::Changed => '~',
        };
        println!("  {sign} {} {}", o.kind.as_str(), o.id);
        if !brief {
            for f in &o.fields {
                println!(
                    "      {}: {} → {}",
                    f.path,
                    value(&f.before),
                    value(&f.after)
                );
            }
        }
    }
    for l in &d.libraries {
        println!(
            "  {} library {}/{} ({} lines out, {} in)",
            match l.change {
                Change::Added => '+',
                Change::Removed => '-',
                Change::Changed => '~',
            },
            l.kind,
            l.name,
            l.lines.0,
            l.lines.1
        );
    }
}

fn outcome(what: &str, o: &MergeOutcome) {
    match (&o.kind, &o.revision) {
        (MergeKind::FastForward, _) => println!("{what}: fast-forward (no merge revision)"),
        (_, Some(r)) => println!("{what}: revision {} \"{}\"", r.short(), r.message),
        _ => println!("{what}"),
    }
    if let Some(a) = &o.applied {
        println!(
            "  working state: log entry {}, {} object(s), {} section(s) to recalculate",
            a.seq,
            a.objects.len(),
            a.sections.len()
        );
        for l in a.notice.iter().flat_map(|n| n.lines()) {
            println!("  {l}");
        }
    }
    if o.libraries_changed {
        println!("  library files changed");
    }
}

fn state_of(s: &Session, name: Option<&str>) -> Result<(String, State), String> {
    match name {
        None => Ok(("working state".into(), s.working_state().map_err(err)?)),
        Some(n) => {
            let id = s.resolve_revision(n).map_err(err)?;
            Ok((
                format!("{n} ({})", short(&id)),
                s.revision_state(&id).map_err(err)?,
            ))
        }
    }
}

/// What the point clouds of `project` are without, of files of an import gone
/// on without, or that it could not be read.
fn points_missing(project: &std::path::Path) -> Vec<String> {
    let of = || {
        let store = ohl_pointcloud::Store::open_read_only(project)?;
        let clouds = store.clouds()?;
        let several = clouds.len() > 1;
        let mut out = Vec::new();
        for c in &clouds {
            let files = store.without(c)?;
            out.extend(
                ohl_pointcloud::importing::without_note(&files).map(|n| match several {
                    true => format!("point cloud \"{}\": {n}", c.name),
                    false => n,
                }),
            );
        }
        Ok::<_, ohl_pointcloud::StoreError>(out)
    };
    of().unwrap_or_else(|e| {
        vec![format!(
            "NOT CHECKED: whether points of files are missing from the point clouds: {e}"
        )]
    })
}

pub fn run(command: VersionCommand) -> Result<(), String> {
    match command {
        VersionCommand::Commit {
            project,
            user,
            message,
        } => {
            let mut s = open(&project)?;
            let r = s.commit(&user, &message).map_err(err)?;
            let branch = match s.head().map_err(err)? {
                Head::Branch(b) => b,
                Head::Detached(_) => String::new(),
            };
            println!("[{branch} {}] {}", r.short(), r.message);
        }
        VersionCommand::History { project, limit } => {
            let s = crate::project::open_read_only(&project)?;
            let refs = s.refs().map_err(err)?;
            let head = s.head_revision().map_err(err)?;
            let revs = s.revisions().map_err(err)?;
            if revs.is_empty() {
                println!("no revision yet: ohl project commit");
            }
            for r in revs.iter().take(limit) {
                let mut labels: Vec<String> = refs
                    .iter()
                    .filter(|x| x.revision.as_deref() == Some(r.id.as_str()))
                    .map(|x| match x.kind {
                        RefKind::Branch => x.name.clone(),
                        RefKind::Tag => format!("tag: {}", x.name),
                    })
                    .collect();
                if head.as_deref() == Some(r.id.as_str()) {
                    labels.insert(0, "HEAD".into());
                }
                println!(
                    "{} {}{}",
                    if r.parents.len() > 1 { "M" } else { "*" },
                    r.short(),
                    if labels.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", labels.join(", "))
                    }
                );
                println!(
                    "    {}  {}  after log entry {}{}",
                    r.time.get(..19).unwrap_or(&r.time),
                    r.author,
                    r.seq,
                    if r.parents.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "  parents {}",
                            r.parents
                                .iter()
                                .map(|p| short(p))
                                .collect::<Vec<_>>()
                                .join(" ")
                        )
                    }
                );
                println!("    {}", r.message);
            }
            if revs.len() > limit {
                println!("… {} older", revs.len() - limit);
            }
        }
        VersionCommand::Status { project } => {
            let s = crate::project::open_read_only(&project)?;
            let st = s.status().map_err(err)?;
            match &st.head {
                Head::Branch(b) => println!(
                    "on branch {b}{}",
                    st.revision
                        .as_deref()
                        .map(|r| format!(" at {}", short(r)))
                        .unwrap_or_else(|| " (no revision yet)".into())
                ),
                Head::Detached(r) => println!("revision {} checked out (detached)", short(r)),
            }
            if st.is_clean() {
                println!("nothing to commit");
            } else {
                print!("uncommitted: ");
                if !st.changes.is_empty() {
                    print_diff(&st.changes, true);
                }
                if st.releases {
                    println!("library releases of routes changed");
                }
            }
        }
        VersionCommand::Branch {
            project,
            name,
            user,
            at,
            protect,
            unprotect,
            delete,
            confirm,
        } => {
            let mut s = open(&project)?;
            if let Some(name) = name {
                let user = need(&user, "branch")?;
                if delete {
                    match s.delete_ref(user, &name, confirm) {
                        Ok(d) => println!("{d}: done"),
                        Err(e) => {
                            if !confirm {
                                println!("{e}");
                                println!("Nothing was changed. Repeat with --confirm.");
                                return Err("confirmation needed".into());
                            }
                            return Err(e.to_string());
                        }
                    }
                } else if protect || unprotect {
                    s.protect_branch(user, &name, protect).map_err(err)?;
                    println!(
                        "branch {name} {}",
                        if protect { "protected" } else { "unprotected" }
                    );
                } else {
                    let r = s.create_branch(user, &name, at.as_deref()).map_err(err)?;
                    println!(
                        "branch {name} made at {} (ohl project checkout to work on it)",
                        r.as_deref().map_or("its source's working state", short)
                    );
                }
                return Ok(());
            }
            let head = s.head().map_err(err)?;
            for r in s.refs().map_err(err)? {
                let current = head == Head::Branch(r.name.clone());
                println!(
                    "{} {:<6} {:<24} {}{}{}",
                    if current { "*" } else { " " },
                    match r.kind {
                        RefKind::Branch => "branch",
                        RefKind::Tag => "tag",
                    },
                    r.name,
                    r.revision.as_deref().map(short).unwrap_or("(no revision)"),
                    if r.protected { "  protected" } else { "" },
                    if r.note.is_empty() {
                        String::new()
                    } else {
                        format!("  {}", r.note)
                    }
                );
            }
        }
        VersionCommand::Checkout {
            project,
            target,
            user,
        } => {
            let mut s = open(&project)?;
            s.checkout(&user, &target).map_err(err)?;
            println!("working on branch {target} (the commands act on it; nothing changed)");
        }
        VersionCommand::Tag {
            project,
            name,
            user,
            at,
            note,
            delete,
            confirm,
        } => {
            let mut s = open(&project)?;
            if delete {
                match s.delete_ref(&user, &name, confirm) {
                    Ok(d) => println!("{d}: done"),
                    Err(e) if !confirm => {
                        println!("{e}");
                        println!("Nothing was changed. Repeat with --confirm.");
                        return Err("confirmation needed".into());
                    }
                    Err(e) => return Err(e.to_string()),
                }
            } else {
                let r = s.tag(&user, &name, at.as_deref(), &note).map_err(err)?;
                println!("tag \"{name}\" at {}", short(&r));
            }
        }
        VersionCommand::Diff {
            project,
            from,
            to,
            brief,
            impact,
            weather,
            case,
            temperature,
            library,
            surface,
            max_sections,
            time_limit,
        } => {
            let s = crate::project::open_read_only(&project)?;
            let from = from.unwrap_or_else(|| "HEAD".into());
            let (na, a) = state_of(&s, Some(&from))?;
            let (nb, b) = state_of(&s, to.as_deref())?;
            println!("{na} → {nb}");
            let d = diff(&a, &b);
            print_diff(&d, brief);
            let to_side = to.as_deref().map_or(HeldAt::Working, HeldAt::Revision);
            let held = [
                s.releases_held(HeldAt::Revision(&from)).map_err(err)?,
                s.releases_held(to_side).map_err(err)?,
            ];
            let releases = release_changes([&a, &b], [&held[0], &held[1]]);
            for x in &releases {
                println!("  {x}");
            }
            for (name, h) in [&na, &nb].into_iter().zip(&held) {
                if h.now && !h.entries.is_empty() {
                    println!("  {name} {}", ohl_session::libraries::RELEASES_NOW);
                }
            }
            // (Of the points as they are now, the same for both sides.)
            for n in points_missing(&project) {
                println!("  {n}");
            }
            if impact && !(d.is_empty() && releases.is_empty()) {
                let args = ImpactArgs {
                    weather,
                    case,
                    temperature,
                    library,
                    surface,
                    max_sections,
                    time_limit,
                };
                print!("{}", impact_text(&s, [&a, &b], &held, &d, args)?);
            }
        }
        VersionCommand::Merge {
            project,
            other,
            user,
            message,
            choose,
            preview,
        } => {
            let mut s = open(&project)?;
            let choices = choices(&choose)?;
            let plan = s.merge_plan(&other, &choices).map_err(err)?;
            let kind = match plan.kind {
                MergeKind::UpToDate => "already contained",
                MergeKind::FastForward => "fast-forward",
                MergeKind::ThreeWay => "three-way merge",
            };
            println!(
                "{other} ({}): {kind}{}",
                short(&plan.theirs),
                plan.base
                    .as_deref()
                    .map(|b| format!(", common ancestor {}", short(b)))
                    .unwrap_or_default()
            );
            if !plan.changes.is_empty() {
                print!("changes to the working state: ");
                print_diff(&plan.changes, true);
            }
            for c in &plan.conflicts {
                println!(
                    "  conflict {}: base {}, ours {}, theirs {}{}",
                    c.key,
                    value(&c.base),
                    value(&c.ours),
                    value(&c.theirs),
                    match c.chosen {
                        Some(Side::Ours) => " — ours chosen",
                        Some(Side::Theirs) => " — theirs chosen",
                        Some(Side::Both) => " — both kept",
                        None => "",
                    }
                );
                if let Some(id) = &c.keep_both {
                    println!(
                        "    made on both sides under one id: --choose {}=both keeps both, theirs as \"{id}\"",
                        c.key
                    );
                }
            }
            if let Some(p) = &plan.problem {
                println!("the merged line is not valid: {p}");
            }
            if preview || plan.kind == MergeKind::UpToDate {
                return Ok(());
            }
            let o = s
                .merge(&user, &other, message.as_deref(), &choices)
                .map_err(err)?;
            outcome("merged", &o);
        }
        VersionCommand::Revert {
            project,
            revision,
            user,
            message,
            choose,
        } => {
            let mut s = open(&project)?;
            let o = s
                .revert(&user, &revision, message.as_deref(), &choices(&choose)?)
                .map_err(err)?;
            outcome("reverted", &o);
        }
        VersionCommand::Review {
            project,
            user,
            submit,
            into,
            reviewers,
            approve,
            reject,
            merge,
            note,
            choose,
        } => {
            let mut s = open(&project)?;
            if let Some(branch) = submit {
                let id = s
                    .submit_review(need(&user, "review")?, &branch, &into, &reviewers, &note)
                    .map_err(err)?;
                println!("review #{id}: {branch} into {into}");
                return Ok(());
            }
            if let Some(id) = approve.or(reject) {
                let state = s
                    .decide_review(need(&user, "review")?, id, approve.is_some(), &note)
                    .map_err(err)?;
                println!("review #{id} {}", state.as_str());
                return Ok(());
            }
            if let Some(id) = merge {
                let o = s
                    .merge_review(need(&user, "review")?, id, None, &choices(&choose)?)
                    .map_err(err)?;
                outcome(&format!("review #{id} merged"), &o);
                return Ok(());
            }
            let reviews = s.reviews().map_err(err)?;
            if reviews.is_empty() {
                println!("no review yet");
            }
            for r in reviews {
                println!(
                    "#{} {:<9} {} → {} at {} by {} ({}){}",
                    r.id,
                    r.state.as_str(),
                    r.branch,
                    r.target,
                    short(&r.revision),
                    r.author,
                    r.time.get(..16).unwrap_or(&r.time),
                    if r.reviewers.is_empty() {
                        String::new()
                    } else {
                        format!(" reviewers: {}", r.reviewers.join(", "))
                    }
                );
                if !r.note.is_empty() {
                    println!("    {}", r.note);
                }
                for n in &r.notes {
                    println!("    {} {}: {}", n.user, n.verdict, n.comment);
                }
            }
        }
        VersionCommand::Grant {
            project,
            by,
            subject,
            kinds,
            objects,
            area,
            note,
            revoke,
            branch,
            routes,
        } => {
            let s = open(&project)?;
            if let Some(id) = revoke {
                let g = match &branch {
                    Some(b) => s.revoke_on_branch(need(&by, "grant")?, b, id),
                    None => s.revoke(need(&by, "grant")?, id),
                }
                .map_err(err)?;
                println!("grant {id} of {} revoked", g.subject);
                return Ok(());
            }
            if let Some(subject) = subject {
                let area = area.as_deref().map(parse_area).transpose()?;
                let g = Grant {
                    subject,
                    kinds,
                    objects,
                    area,
                    note,
                    branch,
                    routes,
                };
                let id = s.grant(need(&by, "grant")?, &g).map_err(err)?;
                println!("grant {id}: {} may edit {}", g.subject, g.describe());
                return Ok(());
            }
            let grants = s.grants().map_err(err)?;
            let on_branches = s.branch_grants(branch.as_deref()).map_err(err)?;
            if grants.is_empty() && on_branches.is_empty() {
                println!("no grants: every user edits what their role allows");
            }
            for g in &on_branches {
                println!(
                    "{:>4}  {:<20} {}  (by {}, {})",
                    g.id,
                    g.grant.subject,
                    g.grant.describe(),
                    g.by,
                    g.time.get(..16).unwrap_or(&g.time)
                );
            }
            for g in grants {
                println!(
                    "{:>4}  {:<20} {}  (by {}, {})",
                    g.id,
                    g.grant.subject,
                    g.grant.describe(),
                    g.by,
                    g.time.get(..16).unwrap_or(&g.time)
                );
            }
        }
        VersionCommand::RouteHistory {
            project,
            route,
            limit,
            objects,
            log,
        } => {
            let s = crate::project::open_read_only(&project)?;
            let refs = s.route_refs().map_err(err)?;
            let Some(route) = route else {
                if refs.is_empty() {
                    println!("no route revision yet: ohl project commit");
                }
                let mut last = None;
                for r in &refs {
                    if last != Some(&r.route) {
                        println!("{}", route_name(&r.route));
                        last = Some(&r.route);
                    }
                    let what = if r.kind == "tag" { "tag " } else { "" };
                    println!("  {what}{} {}", r.name, short(&r.revision));
                }
                return Ok(());
            };
            let route = if route == "model" {
                String::new()
            } else {
                route
            };
            let history = s.route_history(&route).map_err(err)?;
            if history.is_empty() {
                return Err(format!("route \"{route}\" has no revision"));
            }
            for r in history.iter().take(limit) {
                let labels: Vec<String> = refs
                    .iter()
                    .filter(|x| x.route == route && x.revision == r.id)
                    .map(|x| {
                        if x.kind == "tag" {
                            format!("tag: {}", x.name)
                        } else {
                            x.name.clone()
                        }
                    })
                    .collect();
                println!(
                    "{} {} (revision {}){}",
                    if r.parents.len() > 1 { "M" } else { "*" },
                    r.short(),
                    short(&r.revision),
                    if labels.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", labels.join(", "))
                    }
                );
                println!("  {} {}  {}", r.time, r.author, r.message);
                let changes = s.route_changes(&r.id).map_err(err)?;
                if objects {
                    for c in &changes {
                        println!("    {} {} {}", c.what, c.kind.as_str(), c.id);
                    }
                } else if !log {
                    let mut counts = std::collections::BTreeMap::new();
                    for c in &changes {
                        *counts.entry(c.what).or_insert(0usize) += 1;
                    }
                    let list: Vec<String> =
                        counts.iter().map(|(w, n)| format!("{n} {w}")).collect();
                    println!("    {}", list.join(", "));
                }
                if log {
                    for e in s.route_log(&r.id).map_err(err)? {
                        println!(
                            "    #{} {} {} {}{}",
                            e.seq,
                            e.time,
                            e.user,
                            e.kind,
                            e.note.map(|n| format!(": {n}")).unwrap_or_default()
                        );
                    }
                }
            }
        }
        VersionCommand::RouteTag {
            project,
            route,
            name,
            user,
            at,
            note,
        } => {
            let s = open(&project)?;
            let route = if route == "model" {
                String::new()
            } else {
                route
            };
            let r = s
                .tag_route(&user, &route, &name, at.as_deref(), &note)
                .map_err(err)?;
            println!("tag \"{name}\" of {} at {}", route_name(&route), short(&r));
        }
        VersionCommand::Snapshot {
            project,
            name,
            user,
            note,
        } => match name {
            None => {
                let s = crate::project::open_read_only(&project)?;
                let list = s.snapshots().map_err(err)?;
                if list.is_empty() {
                    println!("no snapshot yet");
                }
                for x in list {
                    println!(
                        "{} {} ({} routes; {} {}){}",
                        x.name,
                        short(&x.id),
                        x.routes.len(),
                        x.time,
                        x.user,
                        if x.note.is_empty() {
                            String::new()
                        } else {
                            format!(": {}", x.note)
                        }
                    );
                }
            }
            Some(name) => {
                let s = open(&project)?;
                let x = s
                    .take_snapshot(need(&user, "taking a snapshot")?, &name, &note)
                    .map_err(err)?;
                println!(
                    "snapshot \"{}\" {}: {} routes",
                    x.name,
                    short(&x.id),
                    x.routes.len()
                );
            }
        },
        VersionCommand::RouteBranch {
            project,
            action,
            name,
            routes,
            from,
            user,
            message,
            other,
            tag,
            reviewers,
            grant,
        } => {
            if matches!(
                action.as_str(),
                "members" | "extend" | "submit" | "approve" | "reject" | "approvals" | "audit"
            ) {
                route_branch_rights(
                    &project,
                    &action,
                    name.as_deref(),
                    &routes,
                    user.as_deref(),
                    &message,
                    &reviewers,
                    grant,
                )?
            } else {
                route_branch(
                    &project,
                    &action,
                    name.as_deref(),
                    &routes,
                    &from,
                    user.as_deref(),
                    &message,
                    other.as_deref(),
                    tag.as_deref(),
                )?
            }
        }
        VersionCommand::BenchRouteMerge {
            project,
            user,
            changes,
            routes,
            rounds,
            flat,
        } => {
            let v = crate::bench_route_merge::run(&project, &user, changes, routes, rounds, flat)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
            );
        }
        VersionCommand::BranchSummary {
            project,
            name,
            json,
            html,
            checks,
            impact,
            weather,
            case,
            temperature,
            library,
            surface,
            max_sections,
            time_limit,
        } => branch_summary(
            &project,
            &name,
            json,
            html.as_deref(),
            checks,
            impact.then_some(ImpactArgs {
                weather,
                case,
                temperature,
                library,
                surface,
                max_sections,
                time_limit,
            }),
        )?,
        VersionCommand::BenchBranchPage {
            project,
            user,
            changes,
            routes,
            rounds,
            flat,
            replace,
        } => {
            let v = crate::bench_branch_page::run(
                &project, &user, changes, routes, rounds, flat, replace,
            )?;
            println!(
                "{}",
                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
            );
        }
        VersionCommand::BenchBranchRights {
            project,
            user,
            rounds,
        } => {
            let v = crate::bench_branch_rights::run(&project, &user, rounds)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
            );
        }
        VersionCommand::CheckRoutes { project } => {
            let s = crate::project::open_read_only(&project)?;
            let c = s.check_route_histories().map_err(err)?;
            println!(
                "{} revisions rebuilt from {} route revisions ({} extra tree entries of objects on several routes)",
                c.revisions, c.route_revisions, c.extra_entries
            );
            if !c.problems.is_empty() {
                for p in &c.problems {
                    println!("  {p}");
                }
                return Err(format!("{} problem(s) found", c.problems.len()));
            }
            println!(
                "every revision equal to its route revisions, to the bit; every route revision's id its content's"
            );
            println!(
                "{} revisions keep the library releases their routes held, each read",
                c.releases_kept
            );
        }
        VersionCommand::Bundle {
            project,
            export,
            out,
            import,
            as_branch,
            user,
        } => {
            let mut s = open(&project)?;
            match (export, out, import) {
                (Some(branch), Some(out), None) => {
                    let b = s.export_bundle(&branch).map_err(err)?;
                    let text = serde_json::to_string(&b).map_err(|e| e.to_string())?;
                    ohl_files::write_whole(&out, text.as_bytes())
                        .map_err(|e| format!("{}: {e}", out.display()))?;
                    println!(
                        "wrote {}: branch {branch}, {} revisions, {} blobs",
                        out.display(),
                        b.revisions.len(),
                        b.blobs.len()
                    );
                }
                (None, _, Some(file)) => {
                    let text = std::fs::read_to_string(&file)
                        .map_err(|e| format!("{}: {e}", file.display()))?;
                    let b: ohl_session::versions::Bundle = serde_json::from_str(&text)
                        .map_err(|e| format!("{}: {e}", file.display()))?;
                    let n = s
                        .import_bundle(need(&user, "bundle")?, &b, as_branch.as_deref())
                        .map_err(err)?;
                    println!(
                        "branch {} at {}: {n} new revision(s); merge it with ohl project merge",
                        as_branch.as_deref().unwrap_or(&b.branch),
                        short(&b.head)
                    );
                }
                _ => return Err("give --export BRANCH --out FILE, or --import FILE".into()),
            }
        }
    }
    Ok(())
}

fn parse_area(text: &str) -> Result<Vec<[f64; 2]>, String> {
    text.split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let v: Vec<f64> = p
                .split(',')
                .map(ohl_core::units::parse_finite)
                .collect::<Result<_, _>>()
                .map_err(|_| format!("--area: \"{p}\" is not X,Y"))?;
            match v[..] {
                [x, y] => Ok([x, y]),
                _ => Err(format!("--area: \"{p}\" is not X,Y")),
            }
        })
        .collect()
}

struct ImpactArgs {
    weather: Option<PathBuf>,
    case: Option<String>,
    temperature: f64,
    library: Option<PathBuf>,
    surface: Option<String>,
    max_sections: usize,
    time_limit: f64,
}

/// `of`: the branch, tag or revision each state is (none: the line worked on),
/// whose routes' library releases it is read with.
fn impact_text(
    s: &Session,
    [a, b]: [&State; 2],
    held: &[Releases; 2],
    d: &Diff,
    args: ImpactArgs,
) -> Result<String, String> {
    use std::fmt::Write as _;
    let mut out = String::new();
    let cases = match &args.weather {
        Some(p) => {
            let set = ohl_weather::WeatherCases::load(p)?;
            let names: Vec<String> = args.case.iter().cloned().collect();
            let chosen = set.select(&names, &[])?;
            (set.cases.clone(), chosen[0].clone())
        }
        None => {
            let c = ohl_weather::WeatherCase::still(
                &format!("{} °C", args.temperature),
                ohl_core::units::Temperature::from_celsius(args.temperature),
            );
            (vec![c.clone()], c)
        }
    };
    let library = args
        .library
        .unwrap_or_else(|| ohl_core::files::shipped_library("cables"));
    let library = ohl_cables::Library::load(&library).map_err(|e| e.to_string())?;
    for state in [a, b] {
        crate::wires::say_left_out(&ohl_session::impact::wire_library(state, Some(&library)));
    }
    let surface = crate::ground::stored(s, args.surface.as_deref())?;
    let terrain = (surface.as_ref())
        .map(|g| crate::ground::mesh(s, &g.name))
        .transpose()?;
    let ground = |x: f64, y: f64| terrain.as_ref().and_then(|t| t.height(x, y));
    let ground_ref: Option<ohl_session::impact::Ground<'_>> = match &terrain {
        Some(_) => Some(&ground),
        None => None,
    };
    let started = std::time::Instant::now();
    let impact = ohl_session::impact::engineering_impact(
        a,
        b,
        d,
        &ohl_session::impact::ImpactOptions {
            case: &cases.1,
            cases: &cases.0,
            fallback_cables: Some(&library),
            route_entries: [&held[0].entries, &held[1].entries],
            ground: ground_ref,
            max_sections: args.max_sections,
            time_limit: Duration::from_secs_f64(args.time_limit.max(0.0)),
        },
    );
    let _ = writeln!(
        out,
        "engineering impact in \"{}\" ({} sections in {:.1?}{}):",
        cases.1.name,
        impact.sections.len(),
        started.elapsed(),
        surface
            .as_ref()
            .map(|g| format!(", ground: surface {}", g.name))
            .unwrap_or_else(|| ", no terrain surface".into())
    );
    if let Some(g) = surface.as_ref().filter(|g| g.by_itself()) {
        let _ = writeln!(out, "  ground: {}", g.words());
    }
    if surface.is_none()
        && let Some(n) = crate::ground::none_chosen(s, false)
    {
        let _ = writeln!(out, "  WARNING {n}");
    }
    let _ = writeln!(
        out,
        "  {:<12} {:>22} {:>26} {:>22}",
        "section", "max sag, m", "max tension, kN", "min clearance, m"
    );
    let pair = |x: Option<f64>, y: Option<f64>, scale: f64| -> String {
        let f = |v: Option<f64>| v.map_or("—".to_owned(), |v| format!("{:.2}", v * scale));
        let delta = match (x, y) {
            (Some(x), Some(y)) => format!(" ({:+.2})", (y - x) * scale),
            _ => String::new(),
        };
        format!("{} → {}{delta}", f(x), f(y))
    };
    for si in &impact.sections {
        let (x, y) = (si.before, si.after);
        let _ = writeln!(
            out,
            "  {:<12} {:>22} {:>26} {:>22}",
            si.section,
            pair(x.map(|f| f.max_sag), y.map(|f| f.max_sag), 1.0),
            pair(x.map(|f| f.max_tension), y.map(|f| f.max_tension), 1e-3),
            pair(
                x.and_then(|f| f.min_clearance),
                y.and_then(|f| f.min_clearance),
                1.0
            ),
        );
        for e in &si.errors {
            let _ = writeln!(out, "      {e}");
        }
    }
    if let Some(why) = &impact.stopped {
        let _ = writeln!(
            out,
            "  stopped: {why}; {} sections not solved",
            impact.skipped
        );
    }
    Ok(out)
}
