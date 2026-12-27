// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The connection to the network's server: the app's one boundary with
//! the rest of OpenOHL (ROADMAP O17: the admin app talks to the server's
//! protocol only, never to the database). A join on a thread of its own
//! (it blocks), then admin messages asked and their answers kept in
//! [`Data`], read by the pages each frame. Nothing is written to disk: an
//! invitation's access code and a sign-in's token stay in memory.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use ohl_server::admin::{
    AdminAsk, AdminMap, AdminReply, AuditFilter, AuditPage, BackupList, BranchPageView,
    BranchesView, ExplainView, HistoryView, IdentityRow, ImportView, InvitationText, LastChange,
    LibraryAction, LibraryKindRow, LibraryPage, LineRow, LogLine, MapDot, MembersView, Overview,
    PinsView, RightsView, RoutePinsView, RoutesView, SeeAsView, SessionRow, SettingRow,
    SharedDetail, SharedList, TwinRow, UseRow, WhatChanges,
};
use ohl_server::client::{Incoming, Joined, Link, NetJoin};
use ohl_server::{Invitation, NetworkInfo, ServerMsg};
use ohl_session::rights::Permission;
use ohl_session::rights::RightsCommand;

/// Log lines the app keeps (the newest).
pub const LOG_KEPT: usize = 5000;

/// What an answer is for.
#[derive(Debug, Clone, PartialEq)]
// A few waiting at a time: the change kept in place.
#[allow(clippy::large_enum_variant)]
enum Want {
    Overview,
    Sessions,
    Log,
    Backups,
    Settings,
    Rights,
    Map,
    Dots([f64; 4]),
    Route(String, String),
    Libraries,
    SeeAs,
    Preview(RightsCommand),
    /// A change or an action: its answer is said.
    Act(String),
    Invitation,
    // Stages C to F.
    Shared,
    SharedTower,
    Twins(String),
    LibraryPage,
    Uses(String, String),
    /// Update library pins of a line, proposed.
    Pins(String),
    /// A route's own pins: its line, its id, the releases chosen.
    RoutePins(String, String, BTreeMap<String, String>),
    Lines,
    /// A line's export being written (then fetched).
    Export,
    /// A piece of it.
    Piece,
    /// An upload's start, a piece of it.
    UploadStart,
    UploadPiece,
    /// The upload imported.
    Import,
    /// A page of the audit (for the CSV export: true).
    Audit(bool),
    Identities,
    Explain,
    /// A line's plugin set (2026-12-08).
    Plugins(String),
    // The Routes and Branches pages (2026-12-24).
    Routes,
    /// A page of a route's history: its model, id, the revisions skipped.
    History(String, String, usize),
    Branches,
    /// A branch's page (its model, its name, the checks too).
    BranchPage(String, String, bool),
    /// A branch's members.
    Members(String, String),
    /// A branch's overlay.
    Overlay(String, String),
    /// Its answer said nothing (a transfer ended).
    Quiet,
}

/// A line's file being fetched into a file of this computer.
#[derive(Debug)]
pub struct Download {
    /// The server's token.
    pub token: String,
    /// What it is ("line L001", "route R12").
    pub what: String,
    /// The file chosen (written as `….part` until whole).
    pub path: PathBuf,
    part: PathBuf,
    file: Option<std::fs::File>,
    /// Its size, bytes (0: being written on the server).
    pub bytes: u64,
    /// Bytes received.
    pub got: u64,
    /// What it holds, in words.
    pub note: String,
}

/// A project file of this computer being sent to be imported.
#[derive(Debug)]
pub struct Upload {
    /// The server's token (none: not started yet).
    pub token: Option<String>,
    /// The file.
    pub path: PathBuf,
    file: std::fs::File,
    /// Its size, bytes.
    pub bytes: u64,
    /// Bytes sent and received by the server.
    pub sent: u64,
    /// The new line's code, its name, the twin distance.
    pub code: String,
    /// See `code`.
    pub name: Option<String>,
    /// See `code`.
    pub tolerance: Option<f64>,
    /// Being imported (the whole file received).
    pub importing: bool,
}

/// The audit's CSV export under way (every page of the filter, oldest
/// last, written as they come).
#[derive(Debug)]
pub struct AuditExport {
    /// The file.
    pub path: PathBuf,
    file: std::fs::File,
    filter: AuditFilter,
    /// Rows written.
    pub rows: u64,
    /// Rows in all.
    pub total: u64,
}

/// A question about a branch: its model, its name, its last change then,
/// the checks too.
type BranchAsked = (String, String, Option<LastChange>, bool);

/// What the server answered, as the pages show it.
#[derive(Debug, Default)]
pub struct Data {
    /// The network, as the welcome said.
    pub info: Option<NetworkInfo>,
    /// The Overview.
    pub overview: Option<Overview>,
    /// Who is connected.
    pub sessions: Vec<SessionRow>,
    /// The server's log (kept here, the newest [`LOG_KEPT`] lines).
    pub log: Vec<LogLine>,
    /// The last log line asked for.
    pub log_last: u64,
    /// The log's filter the lines were asked with.
    pub log_filter: String,
    /// The backups.
    pub backups: Option<BackupList>,
    /// The settings.
    pub settings: Vec<SettingRow>,
    /// The rights the user manages.
    pub rights: Option<RightsView>,
    /// The map.
    pub map: Option<AdminMap>,
    /// The structures of the area last asked for.
    pub dots: Vec<MapDot>,
    /// That area.
    pub dots_area: Option<[f64; 4]>,
    /// The structures of routes (the assignments' tree), by (line, route).
    pub route_structures: BTreeMap<(String, String), Vec<MapDot>>,
    /// The country libraries.
    pub libraries: Option<Vec<LibraryKindRow>>,
    /// "See as user".
    pub see_as: Option<SeeAsView>,
    /// "What changes" of a change shown before saving.
    pub preview: Option<(RightsCommand, WhatChanges)>,
    /// An invitation made (shown once).
    pub invitation: Option<InvitationText>,
    /// What changes and actions said (text, an error?), newest last.
    pub said: Vec<(String, bool)>,
    /// Long work or changes waiting for their answer (in words).
    pub busy: Vec<String>,
    /// Stage C: the shared towers, the one picked, a line's twins.
    pub shared: Option<SharedList>,
    /// See `shared`.
    pub shared_tower: Option<SharedDetail>,
    /// See `shared`: the line and its twins.
    pub twins: Option<(String, Vec<TwinRow>)>,
    /// Stage D: the Libraries page.
    pub library: Option<Arc<LibraryPage>>,
    /// Where an entry is used: (kind, entry), the uses.
    pub uses: Option<((String, String), Vec<UseRow>)>,
    /// Update library pins proposed, and why the last question was
    /// refused (its line, the reason).
    pub pins: Option<PinsView>,
    pins_failed: Option<(String, String)>,
    /// The line it was last asked of.
    pins_asked: Option<String>,
    /// A route's own pins, the last answer and why the last question was
    /// refused.
    pub route_pins: Option<RoutePinsView>,
    route_pins_failed: Option<String>,
    /// The question asked last (its line, route and releases chosen).
    route_pins_asked: Option<(String, String, BTreeMap<String, String>)>,
    /// Stage E: the lines.
    pub lines: Option<Vec<LineRow>>,
    /// A line being fetched.
    pub download: Option<Download>,
    /// A file being sent and imported.
    pub upload: Option<Upload>,
    /// The last import's report.
    pub imported: Option<ImportView>,
    /// Stage F: the audit page shown, and the rows it was asked before.
    pub audit: Option<AuditPage>,
    /// See `audit`.
    pub audit_before: Option<i64>,
    /// The audit's CSV export under way.
    pub audit_export: Option<AuditExport>,
    /// The identities mapped.
    pub identities: Option<Vec<IdentityRow>>,
    /// "Explain".
    pub explain: Option<ExplainView>,
    /// The Plugins page: the line's plugin set (2026-12-08).
    pub plugins: Option<ohl_server::PluginSetView>,
    /// The Routes page (shared with the page drawn: thousands of rows).
    pub routes: Option<Arc<RoutesView>>,
    /// Its answer's number (the rows shown are worked out once each).
    pub routes_number: u64,
    /// A page of the history of the route picked.
    pub history: Option<Arc<HistoryView>>,
    /// The route's last revision when its history was asked.
    history_at: Option<String>,
    /// The route it was asked for last.
    history_asked: Option<(String, String)>,
    /// The Branches page.
    pub branches: Option<Arc<BranchesView>>,
    /// Its answer's number.
    pub branches_number: u64,
    /// Answers in a row that had not counted every branch.
    branches_again: u32,
    /// What the branch picked changes.
    pub branch_page: Option<Arc<BranchPageView>>,
    /// Its answer's number.
    pub branch_page_number: u64,
    /// The branch picked's last change when its page was asked.
    page_at: Option<LastChange>,
    /// What it was asked for last: a refused question is not asked again
    /// each frame.
    page_asked: Option<BranchAsked>,
    /// The branch picked's members.
    pub members: Option<Arc<MembersView>>,
    /// Its last change when they were asked.
    members_at: Option<LastChange>,
    /// See `page_asked`.
    members_asked: Option<BranchAsked>,
    /// The branch whose changes the map shows (its model, its name).
    pub overlay_of: Option<(String, String)>,
    /// They, once they came.
    pub overlay: Option<Arc<ohl_server::BranchOverlay>>,
    /// The branch's last change when they were asked.
    overlay_at: Option<LastChange>,
}

impl Data {
    /// The server speaks the admin messages of stages C to F.
    pub fn stages_cf(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.admin >= 2)
            || self.overview.as_ref().is_some_and(|o| o.admin >= 2)
    }

    /// The server speaks the plugin set's admin messages (admin messages
    /// 4, 2026-12-08).
    pub fn plugin_set(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.admin >= 4)
            || self.overview.as_ref().is_some_and(|o| o.admin >= 4)
    }

    /// The server speaks the Routes and Branches pages' messages (admin
    /// messages 5, 2026-12-24).
    pub fn routes_branches(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.admin >= 5)
            || self.overview.as_ref().is_some_and(|o| o.admin >= 5)
    }

    /// The server shows and moves a route's own library pins (admin
    /// messages 8, 2026-12-27).
    pub fn pins_per_route(&self) -> bool {
        let from = ohl_server::admin::ROUTE_PINS_FROM;
        self.info.as_ref().is_some_and(|i| i.admin >= from)
            || self.overview.as_ref().is_some_and(|o| o.admin >= from)
    }

    /// What Update library pins would do to `line`, or why it is not told.
    pub fn pins_of(&self, line: &str) -> Option<Result<&PinsView, &str>> {
        let failed = self.pins_failed.as_ref().filter(|(l, _)| l == line);
        match failed {
            Some((_, why)) => Some(Err(why)),
            None => self.pins.as_ref().filter(|p| p.line == line).map(Ok),
        }
    }

    /// The last answer on route `route` of line `line`'s own pins, and why
    /// the question asked last was refused.
    pub(crate) fn route_pins_of(
        &self,
        line: &str,
        route: &str,
    ) -> (Option<&RoutePinsView>, Option<&str>) {
        (
            (self.route_pins.as_ref()).filter(|v| v.line == line && v.route == route),
            self.route_pins_failed.as_deref(),
        )
    }

    /// The server still reads the branches: asked again soon (after a
    /// minute only with the usual refresh).
    pub(crate) fn branches_more(&self) -> bool {
        (1..60).contains(&self.branches_again)
    }

    /// Branch `key`'s last change, as the list says it (none: not listed).
    fn branch_last(&self, key: &(String, String)) -> Option<Option<LastChange>> {
        self.branches
            .as_ref()?
            .rows
            .iter()
            .find(|b| b.model == key.0 && b.branch.name == key.1)
            .map(|b| b.last.clone())
    }

    /// The user is a network admin (the Overview says so).
    pub fn network_admin(&self) -> bool {
        self.overview.as_ref().is_some_and(|o| o.full)
            || self.rights.as_ref().is_some_and(|r| r.network_admin)
    }

    /// The last thing said, if any.
    pub fn last_said(&self) -> Option<&(String, bool)> {
        self.said.last()
    }
}

/// How to join (connect mode, or the app's own server in host mode).
#[derive(Clone)]
pub struct JoinHow {
    /// The invitation (address, the certificate's fingerprint, the access
    /// code — empty with a token).
    pub invitation: Invitation,
    /// The user.
    pub user: String,
    /// An ID token of the network's identity provider (OIDC), in place of
    /// the access code.
    pub id_token: Option<String>,
}

impl std::fmt::Debug for JoinHow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JoinHow")
            .field("address", &self.invitation.address)
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// A join being made (on its thread).
pub struct Joining {
    rx: mpsc::Receiver<Result<Joined, String>>,
    how: JoinHow,
}

impl Joining {
    /// Starts joining (following nothing: an admin app).
    pub fn start(how: JoinHow) -> Joining {
        let (tx, rx) = mpsc::channel();
        let h = how.clone();
        std::thread::Builder::new()
            .name("ohl-server-app-join".into())
            .spawn(move || {
                let join = NetJoin {
                    id_token: h.id_token.clone(),
                    ..NetJoin::default()
                };
                let r =
                    ohl_server::client::join_network(&h.invitation, &h.user, &join, &mut |_| {});
                let _ = tx.send(r);
            })
            .expect("a thread");
        Joining { rx, how }
    }

    /// The connection once joined; `Some(Err)` when refused.
    pub fn poll(&self) -> Option<Result<Conn, String>> {
        match self.rx.try_recv() {
            Ok(Ok(j)) => Some(Ok(Conn::new(j.link, self.how.clone()))),
            Ok(Err(e)) => Some(Err(e)),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("the join stopped".into())),
        }
    }
}

/// The questions sent at once and a second, somewhat less than the server
/// takes (32 and 8): what is asked faster waits here, never lost.
const ASKED_AT_ONCE: f64 = 24.0;
const ASKED_A_SECOND: f64 = 6.0;

/// How many questions may be sent now.
struct Pace {
    left: f64,
    at: std::time::Instant,
}

impl Pace {
    fn new() -> Self {
        Self {
            left: ASKED_AT_ONCE,
            at: std::time::Instant::now(),
        }
    }

    /// One more at `now`?
    fn take(&mut self, now: std::time::Instant) -> bool {
        let since = now.saturating_duration_since(self.at).as_secs_f64();
        self.left = (self.left + since * ASKED_A_SECOND).min(ASKED_AT_ONCE);
        self.at = now;
        let one = self.left >= 1.0;
        if one {
            self.left -= 1.0;
        }
        one
    }
}

/// The connection: asks admin messages and keeps their answers.
pub struct Conn {
    link: Link,
    how: JoinHow,
    pace: Pace,
    /// Questions waiting for the pace, in order.
    held: VecDeque<(AdminAsk, Want)>,
    waiting: HashMap<u64, Want>,
    /// What the server answered.
    pub data: Data,
    /// The connection ended: why.
    pub closed: Option<String>,
    /// The server said its user's rights changed (it lets the connection
    /// go: the app joins again).
    pub rights_changed: bool,
}

impl Conn {
    fn new(link: Link, how: JoinHow) -> Conn {
        Conn {
            link,
            how,
            pace: Pace::new(),
            held: VecDeque::new(),
            waiting: HashMap::new(),
            data: Data::default(),
            closed: None,
            rights_changed: false,
        }
    }

    /// The user signed in.
    pub fn user(&self) -> &str {
        &self.how.user
    }

    /// The server's address.
    pub fn address(&self) -> &str {
        &self.how.invitation.address
    }

    /// The invitation of `code` for this server (its address and
    /// certificate): what an admin passes on to a user.
    pub fn invitation_of(&self, code: &str) -> Invitation {
        Invitation {
            code: code.to_owned(),
            ..self.how.invitation.clone()
        }
    }

    fn send(&mut self, ask: AdminAsk, want: Want) {
        if self.closed.is_some() {
            return;
        }
        if let Want::Act(what) = &want {
            self.data.busy.push(what.clone());
        }
        // (A file's pieces have a pace of their own on the server: each is
        // asked once the one before came.)
        if matches!(ask, AdminAsk::Download { .. } | AdminAsk::Upload { .. }) {
            self.send_now(ask, want);
        } else {
            self.held.push_back((ask, want));
            self.send_held();
        }
    }

    /// Sends the questions held, as far as the pace goes.
    fn send_held(&mut self) {
        while self.closed.is_none()
            && !self.held.is_empty()
            && self.pace.take(std::time::Instant::now())
        {
            if let Some((ask, want)) = self.held.pop_front() {
                self.send_now(ask, want);
            }
        }
    }

    fn send_now(&mut self, ask: AdminAsk, want: Want) {
        match self.link.admin(ask) {
            Ok(id) => {
                self.waiting.insert(id, want);
            }
            Err(e) => self.closed = Some(e),
        }
    }

    /// Whether an answer of this kind is awaited.
    fn awaits(&self, want: &Want) -> bool {
        self.waiting.values().any(|w| w == want) || self.held.iter().any(|(_, w)| w == want)
    }

    /// Asks for the Overview (unless asked already).
    pub fn ask_overview(&mut self) {
        if !self.awaits(&Want::Overview) {
            self.send(AdminAsk::Overview, Want::Overview);
        }
    }

    /// Asks for the sessions.
    pub fn ask_sessions(&mut self) {
        if !self.awaits(&Want::Sessions) {
            self.send(AdminAsk::Sessions, Want::Sessions);
        }
    }

    /// Asks for the log after what is held, with `filter` (a new filter
    /// starts again).
    pub fn ask_log(&mut self, filter: &str) {
        if filter != self.data.log_filter {
            self.data.log.clear();
            self.data.log_last = 0;
            self.data.log_filter = filter.to_owned();
        }
        if !self.awaits(&Want::Log) {
            self.send(
                AdminAsk::Log {
                    after: self.data.log_last,
                    filter: filter.to_owned(),
                },
                Want::Log,
            );
        }
    }

    /// Asks for the backups.
    pub fn ask_backups(&mut self) {
        if !self.awaits(&Want::Backups) {
            self.send(AdminAsk::Backups, Want::Backups);
        }
    }

    /// Asks for the settings.
    pub fn ask_settings(&mut self) {
        if !self.awaits(&Want::Settings) {
            self.send(AdminAsk::Settings, Want::Settings);
        }
    }

    /// Asks for the rights.
    pub fn ask_rights(&mut self) {
        if !self.awaits(&Want::Rights) {
            self.send(AdminAsk::Rights, Want::Rights);
        }
    }

    /// Asks for the map.
    pub fn ask_map(&mut self) {
        if !self.awaits(&Want::Map) {
            self.send(AdminAsk::Map, Want::Map);
        }
    }

    /// Asks for the structures of area `b` (unless that area is held or
    /// asked).
    pub fn ask_dots(&mut self, b: [f64; 4]) {
        if self.data.dots_area == Some(b) || self.awaits(&Want::Dots(b)) {
            return;
        }
        self.send(AdminAsk::Structures { bounds: b }, Want::Dots(b));
    }

    /// Asks for a route's structures (the tree).
    pub fn ask_route(&mut self, model: &str, route: &str) {
        let key = (model.to_owned(), route.to_owned());
        if self.data.route_structures.contains_key(&key)
            || self.awaits(&Want::Route(key.0.clone(), key.1.clone()))
        {
            return;
        }
        self.send(
            AdminAsk::RouteStructures {
                model: key.0.clone(),
                route: key.1.clone(),
            },
            Want::Route(key.0, key.1),
        );
    }

    /// Asks for the country libraries.
    pub fn ask_libraries(&mut self) {
        if !self.awaits(&Want::Libraries) {
            self.send(AdminAsk::Libraries, Want::Libraries);
        }
    }

    /// Asks what `user` sees.
    pub fn ask_see_as(&mut self, user: &str) {
        self.send(
            AdminAsk::SeeAs {
                user: user.to_owned(),
            },
            Want::SeeAs,
        );
    }

    /// Asks what a change would change (shown before it is saved).
    pub fn ask_preview(&mut self, command: RightsCommand) {
        self.data.preview = None;
        self.send(
            AdminAsk::Preview {
                command: command.clone(),
            },
            Want::Preview(command),
        );
    }

    /// Saves a rights change (the server's one function decides).
    pub fn change(&mut self, command: RightsCommand) {
        let what = format!("the change ({})", command.action());
        self.send(AdminAsk::Change { command }, Want::Act(what));
    }

    /// Invites a user (added if new), or reissues their invitation.
    pub fn invite(&mut self, name: &str, display: Option<String>, days: Option<u32>, again: bool) {
        self.data.invitation = None;
        let ask = if again {
            AdminAsk::Reissue {
                name: name.to_owned(),
                days,
            }
        } else {
            AdminAsk::Invite {
                name: name.to_owned(),
                display,
                days,
            }
        };
        self.send(ask, Want::Invitation);
    }

    /// Lets a connection go, with a reason.
    pub fn disconnect(&mut self, client: u64, reason: &str) {
        self.send(
            AdminAsk::Disconnect {
                client,
                reason: reason.to_owned(),
            },
            Want::Act("letting the connection go".into()),
        );
    }

    /// A backup made now (in the server's backup folder).
    pub fn backup_now(&mut self) {
        self.send(AdminAsk::BackupNow, Want::Act("the backup".into()));
    }

    /// The restore drill of backup `name`.
    pub fn restore_drill(&mut self, name: &str) {
        self.send(
            AdminAsk::RestoreDrill {
                backup: name.to_owned(),
            },
            Want::Act(format!("the restore drill of {name}")),
        );
    }

    /// Takes what came; true when anything did (the pages are drawn
    /// again).
    pub fn poll(&mut self) -> bool {
        self.send_held();
        let mut any = false;
        while let Some(m) = self.link.try_recv() {
            any = true;
            match m {
                Incoming::Closed(why) => {
                    self.closed = Some(why);
                    break;
                }
                Incoming::Msg(msg) => self.take(msg),
            }
        }
        any
    }

    fn take(&mut self, msg: ServerMsg) {
        match msg {
            ServerMsg::Network(info) => {
                if info.admin < ohl_server::admin::ADMIN_MIN {
                    self.closed = Some(
                        "this server is older than OHL-Server's admin messages: update the \
                         server (ohl network serve) to the program of this app"
                            .into(),
                    );
                }
                self.data.info = Some(*info);
            }
            ServerMsg::Notice { text } => {
                if text.contains("rights on this network changed") {
                    self.rights_changed = true;
                }
                self.data.said.push((text, true));
            }
            ServerMsg::Refused { reason } => self.closed = Some(reason),
            ServerMsg::Admin { id, result } => {
                let Some(want) = self.waiting.remove(&id) else {
                    return;
                };
                if let Want::Act(what) = &want {
                    self.data.busy.retain(|b| b != what);
                }
                match result {
                    Ok(r) => self.answer(want, r),
                    Err(e) => {
                        match want {
                            Want::Preview(_) => self.data.preview = None,
                            Want::Export | Want::Piece => self.end_download(),
                            Want::UploadStart | Want::UploadPiece | Want::Import => {
                                self.data.upload = None;
                            }
                            Want::Audit(true) => self.data.audit_export = None,
                            Want::Plugins(_) => self.data.plugins = None,
                            // (Said in its window.)
                            Want::Pins(line) => {
                                if self.data.pins_asked.as_ref() == Some(&line) {
                                    self.data.pins_failed = Some((line, e));
                                }
                                return;
                            }
                            Want::RoutePins(l, r, p) => {
                                if self.data.route_pins_asked == Some((l, r, p)) {
                                    self.data.route_pins_failed = Some(e);
                                }
                                return;
                            }
                            // (Merged, dropped or no longer theirs.)
                            Want::Overlay(m, b)
                                if self
                                    .data
                                    .overlay_of
                                    .as_ref()
                                    .is_some_and(|o| o.0 == m && o.1 == b) =>
                            {
                                self.data.overlay_of = None;
                                self.data.overlay = None;
                            }
                            _ => {}
                        }
                        self.data.said.push((e, true));
                    }
                }
            }
            _ => {}
        }
    }

    fn answer(&mut self, want: Want, reply: AdminReply) {
        let d = &mut self.data;
        match (want, reply) {
            (_, AdminReply::SharedTowers(s)) => d.shared = Some(s),
            (_, AdminReply::SharedTower(s)) => d.shared_tower = Some(*s),
            (Want::Twins(line), AdminReply::Twins(t)) => d.twins = Some((line, t)),
            (_, AdminReply::Twins(_)) => {}
            (_, AdminReply::LibraryPage(p)) => d.library = Some(Arc::new(*p)),
            (Want::Uses(k, e), AdminReply::Uses(u)) => d.uses = Some(((k, e), u)),
            (_, AdminReply::Uses(_)) => {}
            (Want::Pins(line), AdminReply::Pins(p)) => {
                // (An older question's answer, another line asked since.)
                if d.pins_asked.as_ref() == Some(&line) {
                    d.pins = Some(*p);
                }
            }
            (_, AdminReply::Pins(_)) => {}
            (Want::RoutePins(l, r, p), AdminReply::RoutePins(v)) => {
                // (An older question's answer, another chosen since.)
                if d.route_pins_asked == Some((l, r, p)) {
                    d.route_pins = Some(*v);
                }
            }
            (_, AdminReply::RoutePins(_)) => {}
            (_, AdminReply::Lines(l)) => d.lines = Some(l),
            (Want::Export, AdminReply::Transfer(t)) => self.export_ready(t),
            (Want::UploadStart, AdminReply::Transfer(t)) => {
                if let Some(u) = &mut self.data.upload {
                    u.token = Some(t.token);
                }
                self.send_piece();
            }
            (_, AdminReply::Transfer(_)) => {}
            (_, AdminReply::Chunk(c)) => self.take_chunk(c),
            (_, AdminReply::Received(n)) => {
                if let Some(u) = &mut self.data.upload {
                    u.sent = n;
                }
                self.send_piece();
            }
            (_, AdminReply::Imported(v)) => {
                let line = v.line.clone();
                d.upload = None;
                d.said.push((format!("line {line} imported"), false));
                d.imported = Some(*v);
                self.waiting
                    .retain(|_, w| *w != Want::Lines && *w != Want::Map);
                self.ask_lines();
                self.ask_map();
            }
            (Want::Audit(true), AdminReply::Audit(page)) => self.take_audit_export(page),
            (_, AdminReply::Audit(page)) => d.audit = Some(page),
            (_, AdminReply::Identities(i)) => d.identities = Some(i),
            (_, AdminReply::Explain(e)) => d.explain = Some(e),
            (_, AdminReply::Plugins(v)) => {
                if !v.done.is_empty() {
                    d.said.push((v.done.clone(), false));
                }
                d.plugins = Some(*v);
            }
            (_, AdminReply::Routes(v)) => {
                d.routes = Some(Arc::new(*v));
                d.routes_number += 1;
            }
            (_, AdminReply::RouteHistory(v)) => d.history = Some(Arc::new(*v)),
            (_, AdminReply::Branches(v)) => {
                d.branches_again = if v.uncounted == 0 {
                    0
                } else {
                    d.branches_again.saturating_add(1)
                };
                d.branches = Some(Arc::new(*v));
                d.branches_number += 1;
                self.refresh_overlay();
            }
            (_, AdminReply::BranchPage(v)) => {
                d.branch_page = Some(Arc::new(*v));
                d.branch_page_number += 1;
            }
            (_, AdminReply::BranchMembers(v)) => d.members = Some(Arc::new(*v)),
            (Want::Overlay(m, b), AdminReply::BranchOverlay(o)) => {
                if d.overlay_of.as_ref().is_some_and(|x| x.0 == m && x.1 == b) {
                    d.overlay = Some(Arc::new(*o));
                }
            }
            (_, AdminReply::BranchOverlay(_)) => {}
            (_, AdminReply::Overview(o)) => d.overview = Some(*o),
            (_, AdminReply::Sessions(s)) => d.sessions = s,
            (_, AdminReply::Log(page)) => {
                d.log_last = page.last;
                d.log.extend(page.lines);
                if d.log.len() > LOG_KEPT {
                    let cut = d.log.len() - LOG_KEPT;
                    d.log.drain(..cut);
                }
            }
            (_, AdminReply::Backups(b)) => d.backups = Some(b),
            (_, AdminReply::Settings(s)) => d.settings = s,
            (_, AdminReply::Rights(r)) => d.rights = Some(*r),
            (_, AdminReply::Map(m)) => d.map = Some(*m),
            (Want::Dots(b), AdminReply::Structures(s)) => {
                d.dots = s;
                d.dots_area = Some(b);
            }
            (Want::Route(m, r), AdminReply::Structures(s)) => {
                d.route_structures.insert((m, r), s);
            }
            (_, AdminReply::Structures(_)) => {}
            (_, AdminReply::Libraries(l)) => d.libraries = Some(l),
            (_, AdminReply::SeeAs(s)) => d.see_as = Some(*s),
            (Want::Preview(c), AdminReply::Preview(w)) => d.preview = Some((c, *w)),
            (_, AdminReply::Preview(_)) => {}
            (_, AdminReply::Invitation(i)) => {
                d.invitation = Some(i);
                // The user invited is listed.
                self.waiting.retain(|_, w| *w != Want::Rights);
                self.ask_rights();
            }
            (Want::Quiet, AdminReply::Done(_)) => {}
            (want, AdminReply::Done(text)) => {
                d.said.push((text, false));
                // What a change changes is shown again.
                if let Want::Act(what) = &want {
                    let setting = what.starts_with("setting ");
                    let admin = self.data.network_admin();
                    let cf = self.data.stages_cf();
                    self.waiting.retain(|_, w| {
                        !matches!(
                            w,
                            Want::Rights
                                | Want::Map
                                | Want::LibraryPage
                                | Want::Lines
                                | Want::Routes
                                | Want::Branches
                                | Want::Members(..)
                        )
                    });
                    self.ask_rights();
                    self.ask_map();
                    if admin {
                        self.ask_backups();
                        if setting {
                            self.waiting.retain(|_, w| *w != Want::Settings);
                            self.ask_settings();
                        }
                        if cf {
                            self.ask_identities();
                        }
                    }
                    if cf {
                        self.ask_library_page();
                        self.ask_lines();
                        self.forget_pins();
                    }
                    if self.data.routes_branches() {
                        self.ask_routes();
                        self.ask_branches();
                        if let Some(m) = self.data.members.clone() {
                            self.ask_members(&m.model, &m.branch);
                        }
                    }
                }
            }
        }
    }
}

/// Stages C to F.
impl Conn {
    /// Asks for the shared towers.
    pub fn ask_shared(&mut self) {
        if !self.awaits(&Want::Shared) {
            self.send(AdminAsk::SharedTowers, Want::Shared);
        }
    }

    /// Asks for one shared tower (who may edit it).
    pub fn ask_shared_tower(&mut self, model: &str, id: &str) {
        self.data.shared_tower = None;
        self.send(
            AdminAsk::SharedTower {
                model: model.to_owned(),
                id: id.to_owned(),
            },
            Want::SharedTower,
        );
    }

    /// Asks for a line's twin towers.
    pub fn ask_twins(&mut self, model: &str, tolerance: Option<f64>) {
        self.data.twins = None;
        self.send(
            AdminAsk::Twins {
                model: model.to_owned(),
                tolerance,
            },
            Want::Twins(model.to_owned()),
        );
    }

    /// Asks for the Libraries page.
    pub fn ask_library_page(&mut self) {
        if !self.awaits(&Want::LibraryPage) {
            self.send(AdminAsk::LibraryPage, Want::LibraryPage);
        }
    }

    /// Asks where an entry is used.
    pub fn ask_uses(&mut self, kind: &str, entry: &str) {
        self.data.uses = None;
        self.send(
            AdminAsk::Uses {
                kind: kind.to_owned(),
                entry: entry.to_owned(),
            },
            Want::Uses(kind.to_owned(), entry.to_owned()),
        );
    }

    /// A maintainer's library change.
    pub fn library(&mut self, action: LibraryAction) {
        let what = format!("the library change ({})", action.describe());
        self.send(AdminAsk::Library { action }, Want::Act(what));
    }

    /// Asks what Update library pins would do to `line`, once.
    pub fn want_pins(&mut self, line: &str) {
        if self.data.pins_asked.as_deref() == Some(line) {
            return;
        }
        self.forget_pins();
        self.data.pins_asked = Some(line.to_owned());
        self.send(
            AdminAsk::PinsPlan {
                line: line.to_owned(),
                kinds: Vec::new(),
            },
            Want::Pins(line.to_owned()),
        );
    }

    /// What Update library pins would do is asked again when it is wanted.
    pub fn forget_pins(&mut self) {
        self.data.pins = None;
        self.data.pins_asked = None;
        self.data.pins_failed = None;
    }

    /// Update library pins of `line`.
    pub fn update_pins(&mut self, line: &str) {
        self.send(
            AdminAsk::UpdatePins {
                line: line.to_owned(),
                kinds: Vec::new(),
            },
            Want::Act(format!("updating the library pins of line {line}")),
        );
    }

    /// Asks what route `route` of `line` taking the releases `picks` would
    /// do, once per choice.
    pub fn want_route_pins(&mut self, line: &str, route: &str, picks: &BTreeMap<String, String>) {
        let asked = (line.to_owned(), route.to_owned(), picks.clone());
        if self.data.route_pins_asked.as_ref() == Some(&asked) || !self.data.pins_per_route() {
            return;
        }
        let (line, route, pins) = asked.clone();
        self.data.route_pins_asked = Some(asked);
        self.data.route_pins_failed = None;
        self.send(
            AdminAsk::RoutePinsPlan {
                line: line.clone(),
                route: route.clone(),
                pins: pins.clone(),
            },
            Want::RoutePins(line, route, pins),
        );
    }

    /// The window of a route's pins closed: asked again when opened.
    pub fn forget_route_pins(&mut self) {
        self.data.route_pins = None;
        self.data.route_pins_asked = None;
        self.data.route_pins_failed = None;
    }

    /// Route `route` of `line` takes the releases `picks`.
    pub fn update_route_pins(&mut self, line: &str, route: &str, picks: &BTreeMap<String, String>) {
        self.send(
            AdminAsk::UpdateRoutePins {
                line: line.to_owned(),
                route: route.to_owned(),
                pins: picks.clone(),
            },
            Want::Act(format!("updating the library pins of route {route}")),
        );
    }

    /// Asks for line `line`'s plugin set (2026-12-08).
    pub fn ask_plugins(&mut self, line: &str) {
        let want = Want::Plugins(line.to_owned());
        if !self.awaits(&want) {
            self.send(
                AdminAsk::Plugins {
                    model: line.to_owned(),
                },
                want,
            );
        }
    }

    /// Changes line `line`'s plugin set (the server rechecks everyone
    /// connected to it: a user who stops matching is made read-only).
    pub fn change_plugins(&mut self, line: &str, change: ohl_server::PluginChange) {
        self.send(
            AdminAsk::ChangePlugins {
                model: line.to_owned(),
                change,
            },
            Want::Plugins(line.to_owned()),
        );
    }

    /// Asks for the lines.
    pub fn ask_lines(&mut self) {
        if !self.awaits(&Want::Lines) {
            self.send(AdminAsk::Lines, Want::Lines);
        }
    }

    /// Exports line `line` into file `path` of this computer (written on
    /// the server, then fetched in pieces).
    pub fn export_line(&mut self, line: &str, path: PathBuf) {
        self.fetch(
            format!("line {line}"),
            AdminAsk::ExportLine {
                model: line.to_owned(),
            },
            path,
        );
    }

    /// Exports `routes` of model `model` into project file `path` of this
    /// computer (`reach`: what is around them taken along, m; none: the
    /// checks' own).
    pub fn export_routes(
        &mut self,
        model: &str,
        routes: Vec<String>,
        reach: Option<f64>,
        path: PathBuf,
    ) {
        let what = match routes.as_slice() {
            [one] => format!("route {one}"),
            more => format!("{} routes", more.len()),
        };
        self.fetch(
            what,
            AdminAsk::ExportRoutes {
                model: model.to_owned(),
                routes,
                reach,
            },
            path,
        );
    }

    /// Asks for an export and fetches it into `path` (one at a time).
    fn fetch(&mut self, what: String, ask: AdminAsk, path: PathBuf) {
        if self.data.download.is_some() {
            self.data
                .said
                .push(("a file is being fetched already".into(), true));
            return;
        }
        let mut part = path.clone().into_os_string();
        part.push(".part");
        self.data.download = Some(Download {
            token: String::new(),
            what,
            path,
            part: part.into(),
            file: None,
            bytes: 0,
            got: 0,
            note: String::new(),
        });
        self.send(ask, Want::Export);
    }

    fn export_ready(&mut self, t: ohl_server::admin::TransferInfo) {
        let Some(d) = &mut self.data.download else {
            return;
        };
        let file = std::fs::File::create(&d.part);
        match file {
            Ok(f) => {
                d.file = Some(f);
                d.token = t.token;
                d.bytes = t.bytes;
                d.note = t.note;
                let token = d.token.clone();
                self.send(AdminAsk::Download { token, offset: 0 }, Want::Piece);
            }
            Err(e) => {
                let what = format!("{}: {e}", d.part.display());
                self.send(AdminAsk::TransferDone { token: t.token }, Want::Quiet);
                self.end_download();
                self.data.said.push((what, true));
            }
        }
    }

    fn take_chunk(&mut self, c: ohl_server::admin::ChunkData) {
        let Some(d) = &mut self.data.download else {
            return;
        };
        let written = ohl_server::base64::decode(&c.data).and_then(|b| {
            if c.offset != d.got {
                return Err("a piece out of order".into());
            }
            d.file
                .as_mut()
                .ok_or_else(|| "the file is closed".to_owned())?
                .write_all(&b)
                .map_err(|e| format!("{}: {e}", d.part.display()))?;
            d.got += b.len() as u64;
            Ok(())
        });
        if let Err(e) = written {
            self.end_download();
            self.data.said.push((e, true));
            return;
        }
        let (token, got) = (d.token.clone(), d.got);
        if !c.last {
            self.send(AdminAsk::Download { token, offset: got }, Want::Piece);
            return;
        }
        let finished = d
            .file
            .take()
            .map_or(Ok(()), |f| f.sync_all())
            .and_then(|()| std::fs::rename(&d.part, &d.path));
        let said = match finished {
            Ok(()) => (
                format!("{} written to {}: {}", d.what, d.path.display(), d.note),
                false,
            ),
            Err(e) => (format!("{}: {e}", d.path.display()), true),
        };
        self.data.download = None;
        self.data.said.push(said);
        self.send(AdminAsk::TransferDone { token }, Want::Quiet);
    }

    /// The line being fetched stopped (its part file removed).
    pub fn end_download(&mut self) {
        if let Some(mut d) = self.data.download.take() {
            d.file = None;
            let _ = std::fs::remove_file(&d.part);
            if !d.token.is_empty() {
                self.send(AdminAsk::TransferDone { token: d.token }, Want::Quiet);
            }
        }
    }

    /// Sends project file `path` and imports it as line `code`.
    pub fn import_line(
        &mut self,
        path: PathBuf,
        code: &str,
        name: Option<String>,
        tolerance: Option<f64>,
    ) {
        if self.data.upload.is_some() {
            self.data
                .said
                .push(("a file is being sent already".into(), true));
            return;
        }
        let opened = std::fs::File::open(&path).and_then(|f| Ok((f.metadata()?.len(), f)));
        let (bytes, file) = match opened {
            Ok(x) => x,
            Err(e) => {
                self.data
                    .said
                    .push((format!("{}: {e}", path.display()), true));
                return;
            }
        };
        let name_of = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.data.imported = None;
        self.data.upload = Some(Upload {
            token: None,
            path,
            file,
            bytes,
            sent: 0,
            code: code.to_owned(),
            name,
            tolerance,
            importing: false,
        });
        self.send(
            AdminAsk::UploadStart {
                name: name_of,
                bytes,
            },
            Want::UploadStart,
        );
    }

    /// The upload's next piece, or, all sent, the import.
    fn send_piece(&mut self) {
        let Some(u) = &mut self.data.upload else {
            return;
        };
        let Some(token) = u.token.clone() else {
            return;
        };
        if u.sent >= u.bytes {
            u.importing = true;
            let ask = AdminAsk::ImportLine {
                token,
                code: u.code.clone(),
                name: u.name.clone(),
                tolerance: u.tolerance,
            };
            self.send(ask, Want::Import);
            return;
        }
        let want = ohl_server::admin::CHUNK.min((u.bytes - u.sent) as usize);
        let mut buf = vec![0u8; want];
        if let Err(e) = u.file.read_exact(&mut buf) {
            let what = format!("{}: {e}", u.path.display());
            self.data.upload = None;
            self.send(AdminAsk::TransferDone { token }, Want::Quiet);
            self.data.said.push((what, true));
            return;
        }
        let offset = u.sent;
        self.send(
            AdminAsk::Upload {
                token,
                offset,
                data: ohl_server::base64::encode(&buf),
            },
            Want::UploadPiece,
        );
    }

    /// Asks for a page of the audit (rows older than `before`).
    pub fn ask_audit(&mut self, filter: &AuditFilter, before: Option<i64>, limit: usize) {
        self.data.audit_before = before;
        self.send(
            AdminAsk::Audit {
                filter: filter.clone(),
                before,
                limit,
            },
            Want::Audit(false),
        );
    }

    /// Writes every row of `filter` to CSV file `path` (paged).
    pub fn export_audit(&mut self, filter: &AuditFilter, path: PathBuf) {
        let file = match std::fs::File::create(&path) {
            Ok(f) => f,
            Err(e) => {
                self.data
                    .said
                    .push((format!("{}: {e}", path.display()), true));
                return;
            }
        };
        self.data.audit_export = Some(AuditExport {
            path,
            file,
            filter: filter.clone(),
            rows: 0,
            total: 0,
        });
        self.send(
            AdminAsk::Audit {
                filter: filter.clone(),
                before: None,
                limit: ohl_server::admin::AUDIT_PAGE_MAX,
            },
            Want::Audit(true),
        );
    }

    fn take_audit_export(&mut self, page: AuditPage) {
        let Some(x) = &mut self.data.audit_export else {
            return;
        };
        let csv = ohl_server::admin::audit_csv(&page.rows, x.rows == 0);
        if let Err(e) = x.file.write_all(csv.as_bytes()) {
            let what = format!("{}: {e}", x.path.display());
            self.data.audit_export = None;
            self.data.said.push((what, true));
            return;
        }
        x.rows += page.rows.len() as u64;
        x.total = page.total;
        match page.rows.last() {
            Some(last) if page.more => {
                let ask = AdminAsk::Audit {
                    filter: x.filter.clone(),
                    before: Some(last.id),
                    limit: ohl_server::admin::AUDIT_PAGE_MAX,
                };
                self.send(ask, Want::Audit(true));
            }
            _ => {
                let said = format!("{} audit row(s) written to {}", x.rows, x.path.display());
                self.data.audit_export = None;
                self.data.said.push((said, false));
            }
        }
    }

    /// Asks for the identities mapped.
    pub fn ask_identities(&mut self) {
        if !self.awaits(&Want::Identities) {
            self.send(AdminAsk::Identities, Want::Identities);
        }
    }

    /// Asks why `user` may or may not.
    pub fn ask_explain(
        &mut self,
        user: &str,
        permission: Permission,
        line: Option<String>,
        kind: Option<String>,
        id: Option<String>,
    ) {
        self.data.explain = None;
        self.send(
            AdminAsk::Explain {
                user: user.to_owned(),
                permission,
                line,
                kind,
                id,
            },
            Want::Explain,
        );
    }

    /// A network setting changed.
    pub fn set_setting(&mut self, key: &str, value: &str) {
        self.send(
            AdminAsk::SetSetting {
                key: key.to_owned(),
                value: value.to_owned(),
            },
            Want::Act(format!("setting {key}")),
        );
    }
}

/// The Routes and Branches pages (2026-12-24).
impl Conn {
    /// Asks for the routes.
    pub fn ask_routes(&mut self) {
        if !self.awaits(&Want::Routes) {
            self.send(AdminAsk::Routes, Want::Routes);
        }
    }

    /// Asks for the branches.
    pub fn ask_branches(&mut self) {
        if !self.awaits(&Want::Branches) {
            self.send(AdminAsk::Branches, Want::Branches);
        }
    }

    /// Asks for a page of a route's history (`skip` revisions left out).
    pub fn ask_history(&mut self, model: &str, route: &str, skip: usize) {
        let want = Want::History(model.to_owned(), route.to_owned(), skip);
        if !self.awaits(&want) {
            self.send(
                AdminAsk::RouteHistory {
                    model: model.to_owned(),
                    route: route.to_owned(),
                    skip,
                    limit: crate::pages_routes::HISTORY_ROWS,
                },
                want,
            );
        }
    }

    /// The history of the route shown: asked when it is another route's,
    /// or the route has a newer revision than when it was asked.
    pub(crate) fn want_history(&mut self, model: &str, route: &str, last: Option<&str>) {
        let held = self
            .data
            .history
            .as_ref()
            .is_some_and(|h| h.model == model && h.route == route);
        let first = Want::History(model.to_owned(), route.to_owned(), 0);
        if self.awaits(&first) || (held && self.data.history_at.as_deref() == last) {
            return;
        }
        if !held {
            self.data.history = None;
        }
        // (Said once: a refused question is not asked each frame.)
        if !held && self.data.history_asked == Some((model.to_owned(), route.to_owned())) {
            return;
        }
        self.data.history_asked = Some((model.to_owned(), route.to_owned()));
        self.data.history_at = last.map(str::to_owned);
        self.ask_history(model, route, 0);
    }

    /// Asks for branch `branch`'s members.
    pub fn ask_members(&mut self, model: &str, branch: &str) {
        let want = Want::Members(model.to_owned(), branch.to_owned());
        if !self.awaits(&want) {
            self.send(
                AdminAsk::BranchMembers {
                    model: model.to_owned(),
                    branch: branch.to_owned(),
                },
                want,
            );
        }
    }

    /// What the branch shown changes (`members`: its members instead),
    /// asked when it is another branch's or the branch changed since.
    pub(crate) fn want_branch(
        &mut self,
        model: &str,
        branch: &str,
        last: Option<LastChange>,
        members: bool,
        checks: bool,
    ) {
        let key = (model.to_owned(), branch.to_owned(), last.clone(), checks);
        if members {
            let held = self
                .data
                .members
                .as_ref()
                .is_some_and(|m| m.model == model && m.branch == branch);
            if (held && self.data.members_at == last)
                || (!held && self.data.members_asked.as_ref() == Some(&key))
            {
                return;
            }
            self.data.members_asked = Some(key);
            self.data.members_at = last;
            self.ask_members(model, branch);
            return;
        }
        let held = self.data.branch_page.as_ref().is_some_and(|p| {
            p.model == model && p.page.branch == branch && (!checks || p.checks.is_some())
        });
        if (held && self.data.page_at == last)
            || (!held && self.data.page_asked.as_ref() == Some(&key))
        {
            return;
        }
        self.data.page_asked = Some(key);
        self.data.page_at = last;
        self.ask_branch_page(model, branch, checks);
    }

    /// Asks for branch `branch`'s page, its checks too when asked.
    pub fn ask_branch_page(&mut self, model: &str, branch: &str, checks: bool) {
        self.send(
            AdminAsk::BranchPage {
                model: model.to_owned(),
                branch: branch.to_owned(),
                checks,
            },
            Want::BranchPage(model.to_owned(), branch.to_owned(), checks),
        );
    }

    /// Shows what a branch changes on the map (none: nothing).
    pub fn show_overlay(&mut self, of: Option<(String, String)>) {
        self.data.overlay = None;
        self.data.overlay_of = of;
        self.ask_overlay();
    }

    fn ask_overlay(&mut self) {
        let Some((model, branch)) = self.data.overlay_of.clone() else {
            return;
        };
        let want = Want::Overlay(model.clone(), branch.clone());
        if self.awaits(&want) {
            return;
        }
        self.data.overlay_at = self
            .data
            .branch_last(&(model.clone(), branch.clone()))
            .flatten();
        self.send(AdminAsk::BranchOverlay { model, branch }, want);
    }

    /// The branches came again: the overlay shown asked again when its
    /// branch changed since, taken away when the branch is gone.
    fn refresh_overlay(&mut self) {
        let Some(of) = self.data.overlay_of.clone() else {
            return;
        };
        match self.data.branch_last(&of) {
            None => {
                self.data.overlay_of = None;
                self.data.overlay = None;
            }
            Some(last) if last != self.data.overlay_at => self.ask_overlay(),
            Some(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ASKED_A_SECOND, ASKED_AT_ONCE, Pace};
    use std::time::{Duration, Instant};

    /// Never more than the server takes (32 at once, 8 a second), and the
    /// pace comes back.
    #[test]
    fn questions_are_asked_at_the_servers_pace() {
        let mut p = Pace::new();
        let start = Instant::now();
        let mut sent = 0;
        for ms in 0..10_000u64 {
            if p.take(start + Duration::from_millis(ms)) {
                sent += 1;
            }
            assert!(f64::from(sent) <= 32.0 + 8.0 * ms as f64 / 1000.0);
        }
        let all = ASKED_AT_ONCE + ASKED_A_SECOND * 10.0;
        assert!((f64::from(sent) - all).abs() <= 1.0, "{sent}");
    }
}
