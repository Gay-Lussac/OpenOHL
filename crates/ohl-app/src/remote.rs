// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Server mode in the application (ADR-0005, alpha): host the open
//! project, join a server, work together.
//!
//! A joined project is a **replica**: the project file received from the
//! server, opened like any project, kept up to date by applying the edits
//! the server broadcasts, in its order ([`ohl_server::client::replay`]).
//! Edits are requests to the server ([`Model::remote_request`]): the
//! application waits for the answer (a few ms on a network, at most 15 s;
//! longer for an action on many LiDAR points: [`answer_timeout`]), applying
//! what others did meanwhile, then re-solves what changed — like
//! a local edit. Others' edits arrive between frames ([`Model::poll_remote`]).
//!
//! Hosting starts a server on the project file in this process and joins
//! it like any client. People (a page) lists who is connected — their
//! role, selection, where they look — and the invitation to give others;
//! admins change roles there. A structure in someone's Move window is
//! theirs (a soft lock) until they close it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use ohl_server::client::{Incoming, Joined, Progress, Stop};
use ohl_server::{ClientMsg, Invitation, Op, Peer, Presence, ServerMsg};
use ohl_session::{Applied, Role};

use crate::edit::EditError;
use crate::model::{Editing, Model};

/// The manual's section of File › Host this project (the help pages'
/// guidelines § 1: every window opens its own section).
pub const HOST_GUIDE: (&str, &str) = ("user-guide/server", "the-host-this-project-window");
/// The manual's section of the People page.
pub const PEOPLE_GUIDE: (&str, &str) = ("user-guide/server", "the-people-page");
/// The manual's section of the Roles page.
pub const ROLES_GUIDE: (&str, &str) = ("user-guide/server", "the-roles-page");
/// The manual's section of the People page's plugin set (2026-12-08).
pub const PLUGINS_GUIDE: (&str, &str) = ("user-guide/server", "the-plugin-set");

/// The connection of a joined project.
pub struct Remote {
    /// The link to the server.
    pub link: ohl_server::client::Link,
    /// The invitation (to give others).
    pub invitation: Invitation,
    /// This user's role.
    pub role: Role,
    /// Who is connected.
    pub peers: Vec<Peer>,
    /// Soft locks: target → user.
    pub locks: BTreeMap<String, String>,
    /// The locks this user asked for.
    held: BTreeSet<String>,
    /// The connection ended (with why): read-only from then on.
    pub closed: Option<String>,
    /// The presence last sent, and when.
    sent: (Presence, Option<Instant>),
    /// This application hosts the server.
    pub hosting: bool,
    /// Hosting: the server's keys (the invitations are made from
    /// it).
    pub secret: Option<ohl_server::Keys>,
    /// The name typed for a personal invitation (People).
    pub invite_name: String,
    /// Hosting with the web client: its address, `https://HOST:PORT/`.
    pub web: Option<String>,
    /// Joined to a network with a working set (phase 6): its replica is
    /// a part of the model, fed by rows ([`crate::network_window`]).
    pub network: Option<Box<crate::network_window::NetState>>,
    /// The copy of the last join this one replaced, kept beside it
    /// because it may hold work the server lacks (V1-3), said on the
    /// People page and in the status line.
    pub kept: Option<crate::joined_copy::Kept>,
    /// 2026-12-08 (protocol 4): the plugin set of the project joined and
    /// this user's match, as the server last sent it.
    pub plugins: Option<ohl_server::PluginStatus>,
    /// Hosting: the plugin set as its admins see it (what names each
    /// plugin, who was refused), and a change (or a look) the People page
    /// asks of the server (carried out by the application, which holds
    /// the server).
    pub plugin_view: Option<ohl_server::PluginSetView>,
    /// See `plugin_view`.
    pub plugin_change: Option<ohl_server::PluginChange>,
}

impl std::fmt::Debug for Remote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Remote")
            .field("address", &self.link.address)
            .field("user", &self.link.user)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl Remote {
    /// From a join.
    pub fn new(joined: Joined, invitation: Invitation, hosting: bool) -> Self {
        Self {
            role: joined.role,
            peers: joined.peers,
            locks: joined.locks,
            link: joined.link,
            invitation,
            held: BTreeSet::new(),
            closed: None,
            sent: (Presence::default(), None),
            hosting,
            secret: None,
            invite_name: String::new(),
            web: None,
            network: None,
            kept: None,
            plugins: None,
            plugin_view: None,
            plugin_change: None,
        }
    }
}

/// In a window whose work stays in the project file at hand (background
/// images, drawings, a height model), when that file is a joined copy.
pub const COPY_ONLY: &str = "Joined on a server: this goes into this computer's copy only. The next \
                             join replaces that copy; it is kept beside it under a dated name. For \
                             everyone: on the hosting computer, into the project itself.";

/// Says [`COPY_ONLY`] in a window when the project is joined.
pub fn copy_only(ui: &mut egui::Ui, model: &Model) {
    if model.remote.is_some() {
        ui.colored_label(ui.visuals().warn_fg_color, COPY_ONLY);
    }
}

/// Longest wait for the server's answer to an edit (an exit clause).
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15);

/// Longest wait for the server's answer to `op`: [`ANSWER_TIMEOUT`],
/// grown for an action on LiDAR points by three times the time it is
/// estimated to take (O41 question 10, taken as recommended: an action on
/// 5 × 10⁶ points is estimated at 7.5 s to apply, and its message of some
/// 37 MB is sent and answered meanwhile). An undo or redo waits as an
/// edit does (its size is the server's to know).
pub fn answer_timeout(op: &Op) -> Duration {
    let points = match op {
        Op::Do { command } => ohl_session::points::points_in(command),
        _ => 0,
    };
    let estimate = points as f64 / 1e6 * crate::lidar_edit::SECONDS_PER_MILLION;
    ANSWER_TIMEOUT + Duration::from_secs_f64(3.0 * estimate)
}

/// One `Applied` for several (the sections of all, the last log entry).
fn merge(applied: Vec<Applied>) -> Option<Applied> {
    let mut it = applied.into_iter();
    let mut first = it.next()?;
    for a in it {
        first.seq = a.seq;
        first.whole |= a.whole;
        first.objects.extend(a.objects);
        first.points.extend(a.points);
        for s in a.sections {
            if !first.sections.contains(&s) {
                first.sections.push(s);
            }
        }
    }
    Some(first)
}

/// An edit refused because others took `gone` out of the working set while
/// it was on its way.
fn edit_of_gone(gone: &[(ohl_session::Kind, String)]) -> String {
    let names: Vec<String> = (gone.iter())
        .map(|(k, id)| format!("{} {id}", k.as_str().replace('_', " ")))
        .collect();
    format!(
        "{}: not in your working set any more — someone else's change deleted it or took it where \
         you have no access; your change to it was not made (your other changes stand)",
        names.join(", ")
    )
}

impl Model {
    /// Joined: edits go to the server from now on, made on the branch shown
    /// (2026-12-31: the first one on the main line, where a branch was the
    /// last one worked on; the answer to it set the branch right).
    pub fn attach(&mut self, mut remote: Remote) {
        remote.link.line = self.project_line();
        if remote.role == Role::Viewer {
            self.editing = Err(format!("{} is a viewer of this project", remote.link.user));
        }
        self.remote = Some(remote);
    }

    /// Whether the project is a network's working set (its partial
    /// replica, phase 6): a check run here alone pulls no neighbours in
    /// (phase 10: said with its results, never passing on that account).
    pub fn network_replica(&self) -> bool {
        let session = match &self.editing {
            Ok(e) => Some(&e.session),
            Err(_) => self.viewer_session.as_ref(),
        };
        session.is_some_and(|s| s.working_set_spec().ok().flatten().is_some())
    }

    /// The project's session: the editing one, else the one kept for a
    /// read-only replica.
    fn replica(&mut self) -> Option<&mut ohl_session::Session> {
        match &mut self.editing {
            Ok(e) => Some(&mut e.session),
            Err(_) => self.viewer_session.as_mut(),
        }
    }

    /// The user's role here (`None`: a line file, or no role).
    pub fn my_role(&self) -> Option<Role> {
        if let Some(r) = &self.remote {
            return Some(r.role);
        }
        let e = self.editing.as_ref().ok()?;
        e.session.role(&e.user).ok().flatten()
    }

    /// The user's role changed (by an admin): editing or not.
    fn role_changed(&mut self, role: Role) {
        let Some(r) = &mut self.remote else {
            return;
        };
        r.role = role;
        let user = r.link.user.clone();
        match (role, self.editing.is_ok()) {
            (Role::Viewer, true) => {
                if let Ok(e) = std::mem::replace(
                    &mut self.editing,
                    Err(format!("{user} is a viewer of this project")),
                ) {
                    self.viewer_session = Some(e.session);
                }
            }
            (Role::Designer | Role::Admin, false) if self.plugin_read_only().is_none() => {
                if let Some(session) = self.viewer_session.take() {
                    self.editing = Ok(Editing { session, user });
                }
            }
            _ => {}
        }
    }

    /// 2026-12-08: why this user is read-only for the plugin set, if
    /// they are.
    pub fn plugin_read_only(&self) -> Option<String> {
        self.remote.as_ref()?.plugins.as_ref()?.read_only.clone()
    }

    /// 2026-12-08: the server's plugin status taken — read-only while not
    /// matching (the copy kept, edits refused), editing again once
    /// matching; this program's plugins reported again when the server
    /// holds others for it than it has now. Returns what to say, if the
    /// state changed.
    fn take_plugins(&mut self, status: ohl_server::PluginStatus) -> Option<String> {
        let r = self.remote.as_mut()?;
        let was = r.plugins.as_ref().and_then(|p| p.read_only.clone());
        // Reported again when what the server holds of ours differs from
        // what is installed and allowed now (no loop: once reported, the
        // two agree).
        if let Some(local) = crate::plugins::local_plugins() {
            let mine = ohl_server::client::plugins_for(&local, &status.required);
            let stale = status
                .mismatches
                .iter()
                .any(|m| m.yours.as_ref() != mine.iter().find(|h| h.name == m.required.name));
            if stale {
                let _ = r.link.send(ClientMsg::Plugins {
                    model: r.network.as_ref().map(|n| n.model.clone()),
                    have: mine,
                });
            }
        }
        let now = status.read_only.clone();
        r.plugins = Some(status);
        let role = r.role;
        let user = r.link.user.clone();
        match (&now, self.editing.is_ok()) {
            (Some(why), true) => {
                // The status bar says "read-only: " itself.
                let why = why.trim_start_matches("read-only: ").to_owned();
                if let Ok(e) = std::mem::replace(&mut self.editing, Err(why)) {
                    self.viewer_session = Some(e.session);
                }
            }
            (None, false) if role != Role::Viewer => {
                if let Some(session) = self.viewer_session.take() {
                    self.editing = Ok(Editing { session, user });
                }
            }
            _ => {}
        }
        match (was, now) {
            (None, Some(why)) => Some(why),
            (Some(_), None) => Some("your plugins match the plugin set: you may edit again".into()),
            _ => None,
        }
    }

    /// 2026-12-08: this program's plugins (those the project joined
    /// requires) reported to its server again — after a plugin was
    /// installed, turned on or allowed.
    pub fn report_plugins(&mut self) {
        let Some(r) = &self.remote else {
            return;
        };
        let (Some(status), Some(local)) = (&r.plugins, crate::plugins::local_plugins()) else {
            return;
        };
        if r.closed.is_some() || status.required.is_empty() {
            return;
        }
        let _ = r.link.send(ClientMsg::Plugins {
            model: r.network.as_ref().map(|n| n.model.clone()),
            have: ohl_server::client::plugins_for(&local, &status.required),
        });
    }

    /// Takes one message of the server: an edit is applied to the replica
    /// (its line changes into `applied`; what others did into `others`);
    /// returns the answer to request `id` when it is one.
    fn take(
        &mut self,
        msg: ServerMsg,
        id: Option<u64>,
        applied: &mut Vec<Applied>,
        others: &mut Vec<String>,
    ) -> Option<Result<String, String>> {
        match msg {
            ServerMsg::Applied {
                user,
                op,
                line,
                seq,
            } => {
                let me = self.remote.as_ref().map(|r| r.link.user.clone());
                self.project_version += 1;
                let session = self.replica()?;
                let result = ohl_server::client::replay(session, &user, &line, &op, seq);
                let on_mine = line == session.current_line();
                match result {
                    // The line worked on changed; another line shown is
                    // read again.
                    Ok(a) if on_mine => applied.extend(a),
                    Ok(_) => self.lines_changed.push(line.clone()),
                    Err(e) => {
                        if let Some(r) = &mut self.remote {
                            r.closed = Some(e);
                        }
                    }
                }
                // The line worked on renamed or deleted by someone else:
                // follow it (renamed) or work on the one the replica is on.
                let now = self.session().map(|s| s.current_line().to_owned());
                if let (Some(r), Some(now)) = (&mut self.remote, now)
                    && r.link.line != now
                {
                    others.push(format!(
                        "{user}: {} — you work on branch {now} now",
                        op.describe()
                    ));
                    r.link.line = now;
                    self.lines_changed.push(String::new());
                }
                if let Op::SetUser { name, role } = &op
                    && me.as_deref() == Some(name.as_str())
                {
                    self.role_changed(*role);
                }
                // The surface of the checks (read when a check needs it).
                if let Op::SetSetting { key, value } = &op
                    && key == crate::surfaces::CHECK_SETTING
                    && *value != self.check_surface
                {
                    self.check_surface = value.clone();
                    self.check_ground = None;
                    self.revisions.ground = crate::revision::fresh();
                }
                // The drawing settings of a project line, changed by
                // someone else (read again: those of the line worked on).
                if let Op::SetSetting { key, .. } = &op
                    && key.starts_with(crate::drawings::SETTING)
                    && me.as_deref() != Some(user.as_str())
                {
                    self.drawings_setting_changed = true;
                }
                if me.as_deref() != Some(user.as_str()) {
                    others.push(format!("{user}: {}", op.describe()));
                }
                None
            }
            ServerMsg::Response { id: i, result } if Some(i) == id => Some(result),
            // (An act on a branch, not waited for: the Routes page's.)
            ServerMsg::Response { id, result } => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut())
                    && let Some(said) = n.branches.acted(id, result)
                {
                    others.push(said);
                }
                None
            }
            ServerMsg::OnBranch { id, result } => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut())
                    && let Some(said) = n.branches.answered(id, result)
                {
                    others.push(said);
                }
                None
            }
            ServerMsg::RouteBranches {
                result,
                working_sets,
                ..
            } => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.branches.listed(result, working_sets);
                }
                None
            }
            ServerMsg::Peers { peers } => {
                if let Some(r) = &mut self.remote {
                    r.peers = peers;
                }
                None
            }
            ServerMsg::Locks { locks } => {
                if let Some(r) = &mut self.remote {
                    r.locks = locks;
                }
                None
            }
            ServerMsg::Notice { text } => {
                // (Its first line in the status bar; whole in the window.)
                others.push(text.lines().next().unwrap_or_default().to_owned());
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.tell(text);
                }
                None
            }
            // 2026-12-08: the plugin set and this user's match.
            ServerMsg::Plugins(status) => {
                if let Some(text) = self.take_plugins(*status) {
                    others.push(text);
                }
                None
            }
            // A network (phase 6): the rows of the working set's replica.
            ServerMsg::Rows(rows) => {
                let me = self.remote.as_ref().map(|r| r.link.user.clone())?;
                if let Err(e) = self.take_network_rows(&me, &rows, applied, others)
                    && let Some(r) = &mut self.remote
                {
                    r.closed = Some(e);
                }
                None
            }
            ServerMsg::Network(info) => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.info = Some(*info);
                }
                None
            }
            ServerMsg::Tile(p) => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.context.put(*p);
                }
                None
            }
            // A change of the network touching tiles in view (the
            // working set's own come as rows): those tiles read again.
            ServerMsg::Change(c) => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.context.changed(&c.tiles);
                }
                None
            }
            ServerMsg::TilesChanged { tiles, .. } => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.context.changed(&tiles);
                }
                None
            }
            ServerMsg::WorkingSets { sets } => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.note = Some((format!("{} working sets saved", sets.len()), false));
                    n.saved = sets;
                }
                None
            }
            // The Roles page's answer: the user's own rights.
            ServerMsg::MyRights(m) => {
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.my_rights = Some(*m);
                }
                None
            }
            // Phase 10: a check computed on the network with its
            // neighbours (its result in the status line), and a result
            // gone stale: the working set's routes marked out of date in
            // the replica, as a shared tower's move marks them.
            ServerMsg::CheckResult { result, .. } => {
                let text = match &result {
                    Ok(r) => format!(
                        "{} on the network: {} — {} result(s), {} below what is required; \
                         pulled in {} object(s) of {} line(s){}{}",
                        r.check,
                        r.status,
                        r.results,
                        r.violations,
                        r.pulled.objects.len() + r.pulled.hidden,
                        r.pulled.lines.len(),
                        if r.pulled.hidden > 0 {
                            format!(", {} you may not see", r.pulled.hidden)
                        } else {
                            String::new()
                        },
                        r.left_out().map_or(String::new(), |n| format!("; {n}"))
                    ),
                    Err(e) => format!("check refused: {e}"),
                };
                if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    n.note = Some((text.clone(), result.is_err()));
                }
                others.push(text);
                None
            }
            ServerMsg::CheckStale { reason, .. } => {
                let me = self.remote.as_ref().map(|r| r.link.user.clone());
                if let (Some(me), Some(session)) = (me, self.replica())
                    && let Err(e) =
                        ohl_server::client::take_check_stale(session, &me, "network check", &reason)
                {
                    others.push(format!("the stale mark not written: {e}"));
                }
                others.push(reason);
                None
            }
            // The scene is the web client's; a working set's replica
            // follows by rows, not by changes caught up; the Pick
            // a working set window asks for picks and routes on its own
            // connection.
            ServerMsg::Welcome { .. }
            | ServerMsg::Refused { .. }
            | ServerMsg::SignIn(_)
            | ServerMsg::Scene(_)
            | ServerMsg::Heartbeat { .. }
            | ServerMsg::CatchUp { .. }
            | ServerMsg::Extent { .. }
            | ServerMsg::RouteDetail { .. }
            // (A branch drawn over the map: asked by the map's own
            // client.)
            | ServerMsg::BranchOverlay { .. }
            // OHL-Design asks no admin messages (OHL-Server does).
            | ServerMsg::Admin { .. }
            => None,
            // The server's terrain background ([`crate::server_tiles`]).
            ServerMsg::FetchRefused { .. } => {
                self.server_tiles.refused();
                None
            }
            // Protocol 5: the routes of the working set out of date, as the
            // server holds them (shown by the routes' table and Working
            // on…).
            ServerMsg::OutOfDate { model, routes } => {
                let mine = (self.remote.as_ref())
                    .and_then(|r| r.network.as_ref())
                    .is_some_and(|n| n.model == model);
                if mine
                    && let Some(session) = self.replica()
                    && let Err(e) = ohl_server::client::take_out_of_date(session, &routes)
                {
                    others.push(format!("the routes out of date not noted: {e}"));
                }
                if mine {
                    others.extend(self.read_lost_entries());
                }
                self.project_version += 1;
                None
            }
            ServerMsg::Backgrounds { backgrounds } => {
                let n = self.remote.as_mut().and_then(|r| r.network.as_mut());
                if let Some(i) = n.and_then(|n| n.info.as_mut()) {
                    i.background = backgrounds;
                }
                self.server_tiles.again();
                None
            }
            // Phase 12: offline working sets exported and brought back —
            // the Offline working set window's answers (2026-11-21), kept
            // for it; said if one comes without a working set.
            msg @ (ServerMsg::WorkingSetExported { .. }
            | ServerMsg::BundleImported { .. }
            | ServerMsg::BranchesImported { .. })
                if self.remote.as_ref().is_some_and(|r| r.network.is_some()) =>
            {
                if let Some(net) = self.remote.as_mut().and_then(|r| r.network.as_mut()) {
                    net.offline_answers.push(msg);
                }
                None
            }
            ServerMsg::WorkingSetExported { result, .. } => {
                others.push(match result {
                    Ok(f) => format!(
                        "an offline working set of line {} was exported (export {})",
                        f.report.model, f.report.number
                    ),
                    Err(e) => format!("the offline working set refused: {e}"),
                });
                None
            }
            ServerMsg::BundleImported { result, .. } => {
                others.push(match result {
                    Ok(b) => format!(
                        "offline work brought back onto branch {} of line {}",
                        b.branch, b.model
                    ),
                    Err(e) => format!("the bundle refused: {e}"),
                });
                None
            }
            // O17's C4: a file brought back as branches (asked by the
            // Offline working set window, 2026-12-25).
            ServerMsg::BranchesImported { result, .. } => {
                others.push(match result {
                    Ok(b) => format!(
                        "a file brought back as {} branch(es) of line {}",
                        b.lines.iter().filter(|l| l.branch.is_some()).count(),
                        b.model
                    ),
                    Err(e) => format!("the file brought back refused: {e}"),
                });
                None
            }
        }
    }

    /// Rows of a network's server taken into the working set's replica
    /// (phase 6), as `me`: its objects as the server holds them, in place
    /// ([`ohl_server::client::take_rows`]; the line kept beside the session
    /// follows `applied`), the working set when it changed, who made the
    /// change into `others`. Out of step: the error (join again).
    pub fn take_network_rows(
        &mut self,
        me: &str,
        rows: &ohl_server::RowsMsg,
        applied: &mut Vec<Applied>,
        others: &mut Vec<String>,
    ) -> Result<(), String> {
        self.project_version += 1;
        let library = |k: &ohl_session::Kind| *k == ohl_session::Kind::Library;
        if rows.rows.puts.iter().any(|p| library(&p.kind))
            || rows.rows.deletes.iter().any(|(k, _)| library(k))
        {
            self.revisions.libraries += 1;
        }
        let session = self.replica().ok_or("no project open")?;
        applied.extend(ohl_server::client::take_rows(session, me, rows)?);
        if let Some(n) = self.remote.as_mut().and_then(|r| r.network.as_mut())
            && let Some(spec) = &rows.spec
        {
            n.spec = spec.clone();
            n.note = Some((
                format!(
                    "the working set: {} objects came, {} went",
                    rows.rows.puts.len(),
                    rows.rows.deletes.len()
                ),
                false,
            ));
        }
        if let (Some(user), Some(what)) = (&rows.user, &rows.what)
            && user != me
        {
            others.push(format!("{user}: {what}"));
        }
        Ok(())
    }

    /// Rows taken as [`Model::take_network_rows`], then the line kept
    /// beside the session brought up to date as after any edit (tests:
    /// a replica fed without a connection).
    #[cfg(test)]
    pub fn take_rows_now(
        &mut self,
        me: &str,
        rows: &ohl_server::RowsMsg,
    ) -> Result<String, String> {
        let started = Instant::now();
        let mut applied = Vec::new();
        let mut others = Vec::new();
        self.take_network_rows(me, rows, &mut applied, &mut others)?;
        match merge(applied) {
            Some(a) => self.sync("rows", a, started).map_err(|e| e.to_string()),
            None => Ok(String::new()),
        }
    }

    /// An edit of the project: to the server when joined, else applied
    /// here (the same code). Libraries, users, project lines and settings
    /// too.
    pub fn project_op(&mut self, what: &str, op: Op) -> Result<String, EditError> {
        // What is cached of the version state is read again.
        self.project_version += 1;
        // A library file written: what reads the libraries reads again.
        if matches!(op, Op::PutLibrary { .. } | Op::DeleteLibrary { .. }) {
            self.revisions.libraries += 1;
        }
        if self.remote.is_some() {
            return self.remote_request(what, op);
        }
        let started = Instant::now();
        let e = self
            .editing
            .as_mut()
            .map_err(|why| EditError::ReadOnly(why.clone()))?;
        let user = e.user.clone();
        let line = e.session.current_line().to_owned();
        match ohl_server::execute(&mut e.session, &user, &line, &op)? {
            Some(applied) => {
                let notice = applied.notice.clone();
                self.sync(what, applied, started)
                    .map(|m| crate::edit::with_notice(m, notice))
            }
            // (A branch not worked on rolled back: what it says.)
            None => {
                let said = matches!(op, Op::RollBackLine { .. })
                    .then(|| e.session.said_of_roll_back().map(str::to_owned));
                Ok(crate::edit::with_notice(what.to_owned(), said.flatten()))
            }
        }
    }

    /// Sends an edit to the server and waits for its answer (what others
    /// did meanwhile is applied first); then re-solves what changed.
    pub fn remote_request(&mut self, what: &str, op: Op) -> Result<String, EditError> {
        let started = Instant::now();
        let timeout = answer_timeout(&op);
        let r = self
            .remote
            .as_mut()
            .ok_or_else(|| EditError::ReadOnly("not joined".into()))?;
        if let Some(why) = &r.closed {
            return Err(EditError::ReadOnly(format!("disconnected: {why}")));
        }
        // What it edits of the working set, to name what someone else takes
        // out of it before the answer.
        let network = r.network.is_some();
        // A state brought back: what it says is told with the result.
        let rolls_back = matches!(op, Op::RollBackLine { .. });
        let brings_back = rolls_back
            || matches!(
                op,
                Op::Merge { .. }
                    | Op::MergeReview { .. }
                    | Op::MergeRouteBranch { .. }
                    | Op::Revert { .. }
                    | Op::BringIn { .. }
            );
        let mut told = Vec::new();
        let edited: Vec<(ohl_session::Kind, String)> = (op.targets().filter(|_| network))
            .into_iter()
            .flatten()
            .filter(|(k, id)| self.session().is_some_and(|s| s.has_object(*k, id)))
            .collect();
        let r = (self.remote.as_mut()).ok_or_else(|| EditError::ReadOnly("not joined".into()))?;
        let id = match &r.network {
            Some(n) => {
                let model = n.model.clone();
                r.link.request_on(&model, op)
            }
            None => r.link.request(op),
        }
        .map_err(EditError::Refused)?;
        let mut applied = Vec::new();
        let mut others = Vec::new();
        let answer = loop {
            if started.elapsed() > timeout {
                break Err(format!(
                    "no answer from the server in {} s",
                    timeout.as_secs()
                ));
            }
            let Some(r) = &self.remote else {
                break Err("not joined".into());
            };
            match r.link.recv_timeout(Duration::from_millis(50)) {
                Some(Incoming::Msg(m)) => {
                    if let (true, ServerMsg::Notice { text }) = (brings_back, &m) {
                        told.push(text.clone());
                    }
                    if let Some(a) = self.take(m, Some(id), &mut applied, &mut others) {
                        break a;
                    }
                }
                Some(Incoming::Closed(why)) => {
                    if let Some(r) = &mut self.remote {
                        r.closed = Some(why.clone());
                    }
                    break Err(format!("disconnected: {why}"));
                }
                None => {}
            }
        };
        // (A project's server: its copy here carried it out, last.)
        if brings_back && !network {
            let own = applied.last().and_then(|a| a.notice.clone());
            let of_branch = (self.session().filter(|_| rolls_back))
                .and_then(|s| s.said_of_roll_back().map(str::to_owned));
            told.extend(of_branch.or(own));
        }
        let told = (!told.is_empty()).then(|| told.join("\n"));
        let synced = match merge(applied) {
            Some(a) => Some(self.sync(what, a, started)?),
            None => None,
        };
        match answer {
            Ok(done) => Ok(crate::edit::with_notice(synced.unwrap_or(done), told)),
            Err(e) => {
                let gone: Vec<(ohl_session::Kind, String)> = (edited.into_iter())
                    .filter(|(k, id)| self.session().is_some_and(|s| !s.has_object(*k, id)))
                    .collect();
                Err(EditError::Refused(if gone.is_empty() {
                    e
                } else {
                    edit_of_gone(&gone)
                }))
            }
        }
    }

    /// Applies what others did since the last frame; a report of it
    /// (error: disconnected or out of sync) when anything came.
    pub fn poll_remote(&mut self) -> Option<(String, bool)> {
        let r = self.remote.as_ref()?;
        let was_closed = r.closed.is_some();
        let mut msgs = Vec::new();
        while let Some(m) = r.link.try_recv() {
            let end = matches!(m, Incoming::Closed(_));
            msgs.push(m);
            if end || msgs.len() >= 1000 {
                break;
            }
        }
        if msgs.is_empty() {
            return None;
        }
        let started = Instant::now();
        let mut applied = Vec::new();
        let mut others = Vec::new();
        for m in msgs {
            match m {
                Incoming::Msg(m) => {
                    self.take(m, None, &mut applied, &mut others);
                }
                Incoming::Closed(why) => {
                    if let Some(r) = &mut self.remote
                        && r.closed.is_none()
                    {
                        r.closed = Some(why);
                    }
                }
            }
        }
        let what = others.join("; ");
        let synced = merge(applied).map(|a| self.sync(&what, a, started));
        let r = self.remote.as_ref()?;
        if let (false, Some(why)) = (was_closed, &r.closed) {
            return Some((format!("disconnected from the server: {why}"), true));
        }
        match synced {
            Some(Ok(report)) => Some((report, false)),
            Some(Err(e)) => Some((e.to_string(), true)),
            None if !what.is_empty() => Some((what, false)),
            None => None,
        }
    }

    /// Who holds `target` if not this user.
    pub fn locked_by_other(&self, target: &str) -> Option<String> {
        let r = self.remote.as_ref()?;
        r.locks.get(target).filter(|u| **u != r.link.user).cloned()
    }

    /// Holds the soft locks `wanted` (what this user edits now), releasing
    /// the others.
    pub fn hold(&mut self, wanted: BTreeSet<String>) {
        let Some(r) = &mut self.remote else {
            return;
        };
        if r.held == wanted || r.closed.is_some() {
            return;
        }
        for t in r.held.difference(&wanted) {
            let _ = r.link.send(ClientMsg::Unlock { target: t.clone() });
        }
        for t in wanted.difference(&r.held) {
            let _ = r.link.send(ClientMsg::Lock { target: t.clone() });
        }
        r.held = wanted;
    }

    /// Shows the others what this user selects and where they look (at
    /// most twice a second).
    pub fn show_presence(&mut self, presence: Presence) {
        let Some(r) = &mut self.remote else {
            return;
        };
        if r.closed.is_some()
            || r.sent.0 == presence
            || r.sent
                .1
                .is_some_and(|t| t.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        if r.link.send(ClientMsg::Presence(presence.clone())).is_ok() {
            r.sent = (presence, Some(Instant::now()));
        }
    }
}

/// Where joined projects are kept (one file per server address and
/// user, replaced at every join).
pub fn joined_file(dir: &Path, invitation: &Invitation, user: &str) -> PathBuf {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    };
    dir.join(format!(
        "{}-{}.ohl",
        clean(&invitation.address),
        clean(user)
    ))
}

/// The default folder of joined projects (on a computer without a folder
/// for the program's own files: one of this run, which nobody else may
/// enter).
pub fn default_joined_dir() -> PathBuf {
    static OF_THIS_RUN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    match eframe::storage_dir(crate::STORAGE_ID) {
        Some(d) => d.join("joined"),
        None => OF_THIS_RUN
            .get_or_init(|| {
                ohl_io::own_folder("ohl-design-joined-")
                    .map(tempfile::TempDir::keep)
                    // (No folder can be made: joining will say so.)
                    .unwrap_or_default()
            })
            .clone(),
    }
}

/// A join running in the background.
pub enum JoinEvent {
    /// Bytes of the project received.
    Progress(Progress),
    /// Joined (the project file, the connection), or why not.
    Done(Result<(PathBuf, Box<Remote>), String>),
}

/// A join running on its thread. Let go of (its window closed, hosting
/// stopped) it ends: nothing opens later, the server sees the user leave.
pub struct Joining<T> {
    /// What it says.
    pub rx: Receiver<T>,
    /// Ends it.
    pub stop: Stop,
}

impl<T> Drop for Joining<T> {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

/// What a join running on its thread said since the last frame: its
/// progress (into `progress`) and its answer, if it gave one. A thread
/// that ended without an answer (it failed) answers with an error, so a
/// join never waits in silence.
pub(crate) fn join_events(
    rx: &Receiver<JoinEvent>,
    progress: &mut Option<Progress>,
) -> Option<Result<(PathBuf, Box<Remote>), String>> {
    let mut done = None;
    loop {
        match rx.try_recv() {
            Ok(JoinEvent::Progress(p)) => *progress = Some(p),
            Ok(JoinEvent::Done(r)) => done = Some(r),
            Err(std::sync::mpsc::TryRecvError::Empty) => return done,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Some(done.unwrap_or_else(|| Err(JOIN_STOPPED.into())));
            }
        }
    }
}

/// A join's thread that ended without an answer.
pub(crate) const JOIN_STOPPED: &str = "the join stopped without an answer (see the log)";

/// Joins in the background; events on the returned channel.
pub fn start_join(
    invitation: Invitation,
    user: String,
    dir: PathBuf,
    hosting: bool,
    ctx: egui::Context,
) -> Joining<JoinEvent> {
    let (tx, rx) = channel();
    let stop = Stop::default();
    let ends = stop.clone();
    std::thread::spawn(move || {
        let file = joined_file(&dir, &invitation, &user);
        // The copy this join replaces: kept beside it when it may hold
        // work the server lacks (V1-3); never replaced unkept.
        let kept = match crate::joined_copy::keep_before_join(&file) {
            Ok(k) => k,
            Err(e) => {
                let _ = tx.send(JoinEvent::Done(Err(format!(
                    "{e}: the copy of the last join is left as it is, nothing joined"
                ))));
                ctx.request_repaint();
                return;
            }
        };
        let p = tx.clone();
        let c = ctx.clone();
        // 2026-12-08: the plugins a server requires, reported.
        let plugins = crate::plugins::local_plugins();
        let result = ohl_server::client::join_reporting(
            &invitation,
            &user,
            &file,
            plugins.as_deref(),
            &ends,
            &mut |g| {
                let _ = p.send(JoinEvent::Progress(g));
                c.request_repaint();
            },
        );
        let done = result.map(|j| {
            crate::joined_copy::note_file(&file);
            let mut remote = Remote::new(j, invitation, hosting);
            remote.kept = kept;
            (file, Box::new(remote))
        });
        let _ = tx.send(JoinEvent::Done(done));
        ctx.request_repaint();
    });
    Joining { rx, stop }
}

/// File › Host this project: the port and who may join.
pub struct HostWindow {
    /// Address to listen on (default: every network of this computer).
    pub bind: std::net::IpAddr,
    /// UDP port.
    pub port: u16,
    /// Role of users the project does not know (`None`: refused).
    pub newcomers: Option<Role>,
    /// Also serve the web client (browsers join with a link).
    pub web: bool,
    /// TCP port of the web client.
    pub web_port: u16,
    /// Connections at once.
    pub max_connections: usize,
    /// Connections of one address not joined yet (this computer's too).
    pub max_per_address: usize,
    /// What to know of the ground of those who join
    /// ([`crate::surfaces::for_who_joins`]).
    pub ground: Option<(String, bool)>,
    /// Why the last attempt failed.
    pub error: Option<String>,
}

impl Default for HostWindow {
    fn default() -> Self {
        Self {
            bind: std::net::IpAddr::from([0, 0, 0, 0]),
            port: 4433,
            newcomers: Some(Role::Viewer),
            web: false,
            web_port: 8443,
            max_connections: ohl_server::server::MAX_QUIC,
            max_per_address: ohl_server::server::MAX_PENDING,
            ground: None,
            error: None,
        }
    }
}

impl HostWindow {
    /// The window; true when Start was clicked.
    pub fn ui(&mut self, ctx: &egui::Context, open: &mut bool) -> bool {
        let mut start = false;
        crate::menu::window("Host this project")
            .open(open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .show(ctx, |ui| {
                crate::help::guide_button(ui, "Host this project", HOST_GUIDE);
                ui.label(
                    egui::RichText::new(
                        "Others join with the invitation shown in People once the server runs. \
                         The project file stays here: every edit, from anyone, is written to it. \
                         The port must be reachable (UDP) from the others' computers.",
                    )
                    .small()
                    .weak(),
                );
                egui::Grid::new("host").show(ui, |ui| {
                    ui.label("Port (UDP)");
                    crate::style::field(ui, egui::DragValue::new(&mut self.port).range(0..=65535))
                        .on_hover_text("0: any free port (shown in the invitation)");
                    ui.end_row();
                    ui.label("Users the project does not know");
                    egui::ComboBox::from_id_salt("newcomers")
                        .selected_text(match self.newcomers {
                            Some(Role::Viewer) => "join as viewers",
                            Some(Role::Designer) => "join as designers",
                            Some(Role::Admin) => "join as admins",
                            None => "are refused",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.newcomers,
                                Some(Role::Viewer),
                                "join as viewers",
                            );
                            ui.selectable_value(
                                &mut self.newcomers,
                                Some(Role::Designer),
                                "join as designers",
                            );
                            ui.selectable_value(&mut self.newcomers, None, "are refused");
                        });
                    ui.end_row();
                    ui.checkbox(&mut self.web, "Web client").on_hover_text(
                        "Browsers join with a link (People): HTTPS with this server's \
                             self-signed certificate, so browsers warn once",
                    );
                    ui.add_enabled(
                        self.web,
                        egui::DragValue::new(&mut self.web_port).range(0..=65535),
                    )
                    .on_hover_text("TCP port of the web client (0: any free port)");
                    ui.end_row();
                    ui.label("Connections at most");
                    ui.add(egui::DragValue::new(&mut self.max_connections).range(1..=4096))
                        .on_hover_text("Connections at once; more wait for a free one");
                    ui.end_row();
                    ui.label("Per address at most");
                    ui.add(egui::DragValue::new(&mut self.max_per_address).range(1..=1024))
                        .on_hover_text(
                            "Connections of one address not joined yet, this computer's own \
                             too (behind a reverse proxy every user comes from it: raise this)",
                        );
                    ui.end_row();
                });
                if let Some((g, to_do)) = &self.ground {
                    let text = egui::RichText::new(g).small();
                    ui.label(match to_do {
                        true => text.color(ui.visuals().warn_fg_color),
                        false => text.weak(),
                    });
                }
                if let Some(e) = &self.error {
                    crate::menu::error_label(ui, e);
                }
                start = ui.button("Start hosting").clicked();
            });
        start
    }
}

/// What the People page asks for.
pub enum PeopleAction {
    /// Look where a peer looks.
    GoTo([f64; 3]),
    /// An edit (an admin changing a role).
    Op(String, Op),
}

/// The Roles page: what a viewer, a designer and an admin may do
/// ([`ohl_session::ROLE_ABILITIES`]), the user's own role marked. Joined
/// to a network's working set: the network's rights decide — the user's
/// assignments as its server tells them ([`network_roles_ui`]).
pub fn roles_ui(ui: &mut egui::Ui, model: &mut Model) {
    if let Some(r) = &mut model.remote
        && r.network.is_some()
    {
        egui::ScrollArea::vertical().show(ui, |ui| {
            crate::help::guide_button(ui, "Roles", ROLES_GUIDE);
            network_roles_ui(ui, r);
        });
        return;
    }
    let own = model
        .editing
        .as_ref()
        .ok()
        .and_then(|e| e.session.role(&e.user).ok().flatten());
    egui::ScrollArea::vertical().show(ui, |ui| {
        crate::help::guide_button(ui, "Roles", ROLES_GUIDE);
        ui.label(
            "Each user of a project has one role. Admins give the roles (People); a \
             designer's edits may be narrowed further by edit grants.",
        );
        ui.add_space(6.0);
        for role in Role::ALL {
            let name = format!(
                "{}{}",
                capitalised(role.as_str()),
                if own == Some(role) { " (you)" } else { "" }
            );
            ui.horizontal(|ui| {
                ui.strong(name);
                ui.label(role.summary());
            });
        }
        ui.add_space(8.0);
        egui::Grid::new("role-abilities")
            .striped(true)
            .num_columns(4)
            .show(ui, |ui| {
                ui.strong("May");
                for role in Role::ALL {
                    ui.strong(capitalised(role.as_str()));
                }
                ui.end_row();
                for (what, least) in ohl_session::ROLE_ABILITIES {
                    ui.label(*what);
                    for role in Role::ALL {
                        if role >= *least {
                            ui.label("✔")
                                .on_hover_text(format!("{}: yes", role.as_str()));
                        } else {
                            ui.weak("—").on_hover_text(format!("{}: no", role.as_str()));
                        }
                    }
                    ui.end_row();
                }
            });
    });
}

/// The admin messages' version from which a network's server tells a
/// user their own rights ([`ClientMsg::MyRights`]).
const MY_RIGHTS_FROM: u32 = 3;

/// The Roles page on a network: the network's rights decide (not the
/// project file's three roles); the user's assignments and groups, asked
/// of the server once a connection (and again with **Ask again**).
fn network_roles_ui(ui: &mut egui::Ui, r: &mut Remote) {
    let connected = r.closed.is_none();
    let Some(n) = r.network.as_mut() else {
        return;
    };
    ui.label(
        "On a network, the network's rights decide what you may see and change: the \
         assignments its admins give (a role on the whole network, a line, a route, a part of \
         a route, a region or a kind of object; a deny takes away), checked by its server on \
         every edit. The project file's three roles (viewer, designer, admin) do not apply here.",
    );
    ui.add_space(6.0);
    let speaks = n.info.as_ref().map(|i| i.admin);
    match speaks {
        Some(v) if v < MY_RIGHTS_FROM => {
            ui.label(
                "This server is of an older program: it does not tell its users their \
                 assignments. A network admin sees them in OHL-Server (Users and groups, \
                 Explain).",
            );
            return;
        }
        None => {
            ui.weak("Waiting for the network's description…");
            return;
        }
        Some(_) => {}
    }
    if connected && !n.my_rights_asked && r.link.send(ClientMsg::MyRights).is_ok() {
        n.my_rights_asked = true;
    }
    match &n.my_rights {
        None if connected => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("asking the server for your assignments…");
            });
        }
        None => {
            ui.label("Disconnected: join again to see your assignments.");
        }
        Some(m) => {
            let mut who = format!("You: {}", m.user);
            if m.network_admin {
                who.push_str(" — a network admin (you manage every right of the network)");
            }
            if !m.active {
                who.push_str(" — disabled (you may do nothing)");
            }
            ui.strong(who);
            ui.label(if m.groups.is_empty() {
                "Groups: none".to_owned()
            } else {
                format!("Groups: {}", m.groups.join(", "))
            });
            ui.add_space(4.0);
            if m.assignments.is_empty() && m.hidden_denies == 0 {
                ui.label("No assignment: you see nothing of the network and change nothing.");
            } else {
                ui.label("Your assignments (your own and your groups'), in order:");
                for a in &m.assignments {
                    ui.label(format!("• {a}"));
                }
                if m.hidden_denies > 0 {
                    ui.label(format!(
                        "• {} deny(s) on what you may not see (not named, so as not to show it)",
                        m.hidden_denies
                    ));
                }
            }
            ui.label(
                egui::RichText::new(
                    "A role's permissions are the network's (OHL-Server's Users and groups page \
                     lists them); a deny wins over a grant on the same place.",
                )
                .small()
                .weak(),
            );
            if !connected {
                ui.label("Disconnected: as the server last told them.");
            }
        }
    }
    if ui
        .add_enabled(connected, egui::Button::new("Ask again"))
        .on_hover_text("Asks the server for your assignments now (an admin may have changed them)")
        .on_disabled_hover_text("Disconnected: join again first")
        .clicked()
        && r.link.send(ClientMsg::MyRights).is_ok()
    {
        n.my_rights = None;
    }
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The People page: who is connected, the invitation, roles (admins).
pub fn people_ui(ui: &mut egui::Ui, model: &mut Model) -> Option<PeopleAction> {
    let mut go = None;
    crate::help::guide_button(ui, "People", PEOPLE_GUIDE);
    let Some(r) = &mut model.remote else {
        ui.label("Not connected to a server. File › Host this project, or File › Connect to….");
        return None;
    };
    let admin = r.role == Role::Admin && r.closed.is_none();
    let me = r.link.user.clone();
    ui.horizontal(|ui| {
        match &r.closed {
            Some(why) => ui.colored_label(
                ui.visuals().error_fg_color,
                format!("disconnected: {why} (read-only)"),
            ),
            None => ui.label(format!(
                "{} {} as {} ({})",
                if r.hosting { "hosting on" } else { "joined" },
                r.link.address,
                me,
                r.role.as_str()
            )),
        };
    });
    // The copy of the last join this one replaced, kept (V1-3).
    if let Some(k) = &r.kept {
        ui.label(egui::RichText::new(k.message()).small());
    }
    let invitation = r.invitation.to_string();
    ui.horizontal(|ui| {
        ui.label("Invitation")
            .on_hover_text("For people the project does not know: they join as newcomers");
        // (Before the text: it stays in sight on a narrow page.)
        if ui.button("Copy").clicked() {
            ui.ctx().copy_text(invitation.clone());
        }
        ui.add(
            egui::TextEdit::singleline(&mut invitation.as_str())
                .desired_width(420.0)
                .font(egui::TextStyle::Monospace),
        );
    });
    let (web, secret) = (r.web.clone(), r.secret.clone());
    let web_link = |user: Option<&str>| {
        let (web, secret) = (web.as_ref()?, secret.as_ref()?);
        let who = user
            .map(|u| format!("user={}&", ohl_server::web::fragment_escape(u)))
            .unwrap_or_default();
        Some(format!("{web}#{who}code={}", secret.code(user)))
    };
    if let Some(link) = web_link(None) {
        ui.horizontal(|ui| {
            ui.label("Web client").on_hover_text(
                "The link for browsers (people the project does not know). Their browser \
                 warns about the certificate once: its fingerprint is the invitation's",
            );
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(link.clone());
            }
            ui.add(
                egui::TextEdit::singleline(&mut link.as_str())
                    .desired_width(420.0)
                    .font(egui::TextStyle::Monospace),
            );
        });
    }
    if let Some(secret) = r.secret.clone() {
        ui.horizontal(|ui| {
            ui.label("Personal invitation for").on_hover_text(
                "A user of the project joins only with theirs (nobody else can use the name)",
            );
            ui.add(egui::TextEdit::singleline(&mut r.invite_name).desired_width(120.0));
            let name = r.invite_name.trim().to_owned();
            if ui
                .add_enabled(!name.is_empty(), egui::Button::new("Copy it"))
                .clicked()
            {
                let personal = Invitation {
                    code: secret.code(Some(&name)),
                    ..r.invitation.clone()
                };
                ui.ctx().copy_text(personal.to_string());
            }
            if let Some(link) = web_link(Some(&name))
                && ui
                    .add_enabled(!name.is_empty(), egui::Button::new("Copy web link"))
                    .clicked()
            {
                ui.ctx().copy_text(link);
            }
        });
    }
    let r = &*r;
    ui.separator();
    let mut role_change: Option<(String, Role)> = None;
    egui::Grid::new("people")
        .striped(true)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            for h in ["user", "role", "selection", "editing", ""] {
                ui.strong(h);
            }
            ui.end_row();
            for p in &r.peers {
                let name = if p.user == me {
                    format!("{} (you)", p.user)
                } else {
                    p.user.clone()
                };
                ui.label(name);
                if admin && p.user != me {
                    let mut role = p.role;
                    egui::ComboBox::from_id_salt(("role", &p.user))
                        .selected_text(role.as_str())
                        .show_ui(ui, |ui| {
                            for r in [Role::Viewer, Role::Designer, Role::Admin] {
                                ui.selectable_value(&mut role, r, r.as_str());
                            }
                        });
                    if role != p.role {
                        role_change = Some((p.user.clone(), role));
                    }
                } else {
                    ui.label(p.role.as_str());
                }
                ui.label(&p.presence.selection);
                let editing: Vec<&str> = r
                    .locks
                    .iter()
                    .filter(|(_, u)| **u == p.user)
                    .map(|(t, _)| t.as_str())
                    .collect();
                ui.label(editing.join(", "));
                if let Some(c) = p.presence.camera
                    && p.user != me
                {
                    if ui
                        .small_button("Go to")
                        .on_hover_text("Look where they look")
                        .clicked()
                    {
                        go = Some(PeopleAction::GoTo(c));
                    }
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
    if let Some((name, role)) = role_change {
        let what = format!("{name} made {}", role.as_str());
        return Some(PeopleAction::Op(what, Op::SetUser { name, role }));
    }
    plugins_ui(ui, model);
    go
}

/// The People page's Plugin set (2026-12-08): the plugins the project
/// requires and this user's match; hosting, the admin's changes.
fn plugins_ui(ui: &mut egui::Ui, model: &mut Model) {
    let Some(r) = &mut model.remote else {
        return;
    };
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Plugin set");
        crate::help::guide_button(ui, "Plugin set", PLUGINS_GUIDE);
    });
    if r.hosting && r.plugin_view.is_none() && r.plugin_change.is_none() {
        r.plugin_change = Some(ohl_server::PluginChange::View);
    }
    let required = r
        .plugin_view
        .as_ref()
        .map(|v| v.plugins.iter().map(|p| p.plugin.clone()).collect())
        .or_else(|| r.plugins.as_ref().map(|s| s.required.clone()))
        .unwrap_or_default();
    if required.is_empty() {
        ui.label("The project requires no plugin: nothing it holds names one.");
    }
    if let Some(status) = &r.plugins {
        if let Some(why) = &status.read_only {
            // Wrapped at the page's visible width (the tables may be
            // wider).
            let w = (ui.clip_rect().right() - ui.cursor().left()).max(200.0);
            ui.scope(|ui| {
                ui.set_max_width(w);
                crate::menu::error_label(ui, why);
            });
        } else if !status.required.is_empty() {
            ui.label("Your plugins match the plugin set.");
        }
    }
    let named_by = |name: &str| -> String {
        r.plugin_view
            .as_ref()
            .and_then(|v| v.plugins.iter().find(|p| p.plugin.name == name))
            .map(|p| p.named_by.join(", "))
            .unwrap_or_default()
    };
    let mismatch = |name: &str| {
        r.plugins
            .as_ref()
            .and_then(|s| s.mismatches.iter().find(|m| m.required.name == name))
            .map(|m| m.describe())
    };
    let local = crate::plugins::local_plugins().unwrap_or_default();
    let mut change = None;
    if !required.is_empty() {
        egui::Grid::new("plugin-set")
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for h in ["plugin", "version", "yours", "content hash", "named by", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                for p in &required {
                    ui.label(&p.name);
                    ui.label(if p.is_set() {
                        p.version.as_str()
                    } else {
                        "not set yet"
                    });
                    match mismatch(&p.name) {
                        Some(_) => crate::menu::error_label(ui, "does not match"),
                        None if r.plugins.is_some() => ui.label("matches"),
                        None => ui.label(""),
                    }
                    .on_hover_text(mismatch(&p.name).unwrap_or_default());
                    ui.monospace(&p.hash[..p.hash.len().min(12)])
                        .on_hover_text(&p.hash);
                    ui.label(named_by(&p.name));
                    if r.hosting {
                        ui.horizontal(|ui| {
                            if let Some(h) = local.iter().find(|h| h.name == p.name)
                                && (h.version != p.version || h.hash != p.hash)
                                && ui
                                    .small_button("Require mine")
                                    .on_hover_text(format!(
                                        "Require {} {} as installed here: everyone not having \
                                         it works read-only until they do",
                                        h.name, h.version
                                    ))
                                    .clicked()
                            {
                                change = Some(ohl_server::PluginChange::Require {
                                    name: h.name.clone(),
                                    version: h.version.clone(),
                                    hash: h.hash.clone(),
                                });
                            }
                            if ui
                                .small_button("Remove")
                                .on_hover_text("No longer require it")
                                .clicked()
                            {
                                change = Some(ohl_server::PluginChange::Remove {
                                    name: p.name.clone(),
                                });
                            }
                        });
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
    }
    if let Some(v) = &r.plugin_view {
        if !v.named_outside.is_empty() {
            crate::menu::error_label(
                ui,
                format!(
                    "Named by the project but not required (edits naming them are refused): {}",
                    v.named_outside.join(", ")
                ),
            );
        }
        if !v.refused.is_empty() {
            ui.label(format!("Refused for their plugins ({}):", v.refused.len()));
            for row in v.refused.iter().take(10) {
                let what: Vec<String> = row.mismatches.iter().map(|m| m.describe()).collect();
                ui.label(
                    egui::RichText::new(format!("{} {}: {}", row.time, row.user, what.join("; ")))
                        .small(),
                );
            }
        }
        if !v.done.is_empty() {
            ui.label(egui::RichText::new(&v.done).small());
        }
    }
    if r.hosting {
        ui.horizontal(|ui| {
            if ui
                .button("Propose from the project")
                .on_hover_text(
                    "Add every plugin the project names that the set lacks, at the version \
                     installed here (one not installed here: version not set yet)",
                )
                .clicked()
            {
                change = Some(ohl_server::PluginChange::Propose {
                    have: local.clone(),
                });
            }
            if ui.button("Refresh").clicked() {
                change = Some(ohl_server::PluginChange::View);
            }
        });
    } else if r.plugins.as_ref().is_some_and(|s| !s.matches())
        && ui
            .button("Report my plugins again")
            .on_hover_text(
                "After installing or allowing the version required (File › Plugins › Plugin \
                 manager): the server checks again",
            )
            .clicked()
    {
        let have = ohl_server::client::plugins_for(&local, &required);
        let _ = r.link.send(ClientMsg::Plugins {
            model: r.network.as_ref().map(|n| n.model.clone()),
            have,
        });
    }
    if change.is_some() {
        r.plugin_change = change;
    }
}

/// The hover of **Reverse** greyed out on an entry of project line `line`
/// (not the one worked on): why, and what to do.
pub fn reverse_other_line_hover(line: &str) -> String {
    format!(
        "An entry of branch \"{line}\": Reverse undoes an entry of the branch you work on \
         only (Versions › Working on…: work on \"{line}\" to reverse it)"
    )
}

/// How wide the operation log writes what an entry changed, points.
const LOG_NOTE_WIDTH: f32 = 340.0;
/// How wide it writes an entry's branch, points (a longer name whole on
/// hover).
const LOG_BRANCH_WIDTH: f32 = 120.0;

/// Versions › History: the operation log, newest first, each entry's
/// branch in its own column; admins roll back (Reverse greyed out
/// on another line's entries, saying why: help review 2026-12-06, D7-2).
/// Returns an edit to make (rollback of one entry, or back to one).
pub fn history_ui(ui: &mut egui::Ui, model: &Model) -> Option<(String, Op)> {
    let session = match (&model.editing, &model.viewer_session) {
        (Ok(e), _) => &e.session,
        (Err(_), Some(s)) => s,
        (Err(why), None) => {
            ui.label(format!("No log: {why}"));
            return None;
        }
    };
    let admin = model.my_role() == Some(Role::Admin) && model.can_edit().is_ok();
    let log = match session.log() {
        Ok(l) => l,
        Err(e) => {
            crate::menu::error_label(ui, e.to_string());
            return None;
        }
    };
    let mut out = None;
    ui.label(
        egui::RichText::new(format!(
            "{} entries. Admins: \"Reverse\" undoes one entry (anyone's); \"Back to here\" \
             returns the branch to its state just after an entry (one entry, undoable).",
            log.len()
        ))
        .small()
        .weak(),
    );
    crate::check_help::list(ui, "history", 480.0, egui::ScrollArea::both(), |ui| {
        egui::Grid::new("history")
            .striped(true)
            .spacing(crate::check_help::GRID_SPACING)
            .show(ui, |ui| {
                for h in ["#", "time (UTC)", "user", "branch", "", "what", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                let current = session.current_line();
                for e in log.iter().rev().take(1000) {
                    ui.label(e.seq.to_string());
                    ui.label(e.time.get(..19).unwrap_or(&e.time));
                    ui.label(&e.user);
                    ui.scope(|ui| {
                        ui.set_max_width(LOG_BRANCH_WIDTH);
                        ui.add(egui::Label::new(&e.line).truncate());
                    });
                    ui.label(&e.kind);
                    let what = e.note.clone().unwrap_or_else(|| {
                        format!(
                            "{} object(s): {}",
                            e.objects.len(),
                            e.objects
                                .iter()
                                .take(4)
                                .map(|(k, id)| format!("{} {id}", k.as_str()))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    });
                    let undone = e.undone_by.map(|b| format!(" (reversed by #{b})"));
                    // (Broken into lines: one long note pushed the buttons
                    // out of the screen, 2026-12-31.)
                    ui.scope(|ui| {
                        ui.set_max_width(LOG_NOTE_WIDTH);
                        let text = format!("{what}{}", undone.unwrap_or_default());
                        ui.add(egui::Label::new(text).wrap());
                    });
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(admin, |ui| {
                            // (Another line's entry: greyed out, saying
                            // why; the session refuses it too.)
                            let other = e.line != current;
                            if e.undone_by.is_none() && {
                                let b = ui
                                    .add_enabled(!other, egui::Button::new("Reverse").small())
                                    .on_hover_text("Undo this entry");
                                let b = if other {
                                    b.on_disabled_hover_text(reverse_other_line_hover(&e.line))
                                } else {
                                    b
                                };
                                b.clicked()
                            } {
                                out = Some((
                                    format!("entry {} reversed", e.seq),
                                    Op::Rollback { seq: e.seq },
                                ));
                            }
                            if ui
                                .small_button("Back to here")
                                .on_hover_text("The branch as it was just after this entry")
                                .clicked()
                            {
                                out = Some((
                                    format!("back to entry {}", e.seq),
                                    Op::RollbackAfter { seq: e.seq },
                                ));
                            }
                        });
                    });
                    ui.end_row();
                }
            });
    });
    out
}
