// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A server on a network: every model of a country server's database
//! (PostgreSQL, `ohl-store-pg`), served by interest (ADR-0013, phase 5;
//! plan §4, §5.4, §5.5).
//!
//! **The authority** takes the network's writer's lock (a second server
//! on the same database is refused) and opens a session on every model:
//! each model's line is read once at start and changed in place by each
//! command (phase 3). Each command is **one transaction**: the session's
//! rows, then what the clients' interest needs — each changed element's
//! routes and references (`object.routes`, `object_ref`), the models and
//! tiles its log entries touched (`oplog.lines`, `oplog.tiles`), and the
//! change itself at its [`Position`] (`stream`) — committed before it is
//! broadcast. A command that fails after the session applied it rolls the
//! transaction back and reads its model again.
//!
//! **What it keeps in memory**: every model's line and its indexes; the
//! tiles of the grid at the package level, each with its objects and its
//! revision (the position of the last change touching it); per client its
//! interest; bounded caches (settings): tile packages per (tile,
//! revision, rights class — phase 7), solved section shapes and
//! resolved structures (the packagers). **Not in memory**: the log,
//! revisions and blobs (read from the database when asked), and what
//! PostgreSQL does not hold yet — point clouds, backgrounds and tiled
//! terrain stay in the project files (phase 4's import lists them); a
//! model's surfaces are in the database whole and not served yet.
//!
//! **Readers**: a pool of read-only connections; a joining desktop's copy
//! of its model is written by a reader at a snapshot taken between two
//! commands (the authority goes on meanwhile), labelled with the model's
//! log entry; the client then receives the changes after it.
//!
//! **Clients** (protocol 3): a desktop follows one model whole (its copy,
//! then its changes, which it replays: [`crate::client::replay_change`]);
//! a viewer follows tiles (the web client: their packages, read again when
//! a change touched them); every client of a network gets heartbeats and
//! may catch up from its position (`stream`) after a disconnect.
//!
//! **Rights** (phase 7, `network_rights`): only the network's
//! users join, each with their personal invitation; every command is
//! decided by the rights' one function before it runs (its rule) and on
//! every object it changed (in the same unit of work, put back when
//! refused); everything sent is filtered by the same function — the
//! network's lines and routes, tile packages (kept per rights class),
//! changes (a client that may not see all of one reads its tiles again),
//! catch-ups, working sets and their rows, the users' presence and locks,
//! error messages. The rights are read again whenever an admin changed
//! them (their revision is looked at before each job and with each
//! heartbeat); a client whose rights changed is let go and joins again.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ohl_core::grid::{Bounds, Grid};
use ohl_session::rights::{HIDDEN_REFUSAL, Permission, RightsData, Target, UserRights};
use ohl_session::shared::{Notice, Stale, User};
use ohl_session::working_set::{
    Extent, Pick, RoutePart, RouteParts, WORKING_SET_KEY, WorkingSetSpec, side_by_side,
};
use ohl_session::{Kind, Role, Session};
use ohl_store_pg::Network;
use ohl_store_pg::stream::{StreamRow, interest_of, interest_of_line, tile_key, tiles_of};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::network_rights::{self as nr, Compiled, Guarded, ModelRoles, Places};

// Phase 10: scoped computations (a child module: it reads the
// authority's models and tile index).
#[path = "network_scoped.rs"]
mod scoped;
// Phase 12: offline working sets (a child module: it reads the
// authority's models and tile index).
#[path = "network_offline.rs"]
mod offline;
// O17's C4: an exported file brought back as branches over routes (a
// child module, as `offline`).
#[path = "network_back.rs"]
mod back;
// Phase 13 (decided 2026-11-20: phase 10's question 1): the checks'
// worker thread (a child module: it takes its snapshot of the
// authority's models and tile index).
#[path = "network_checks.rs"]
mod checks;
// Phase 14 (decided 2026-11-20: phase 12's question 6): the exports'
// thread (a child module: it takes what an export holds on the authority).
#[path = "network_exports.rs"]
mod exports;
// 2026-11-28 (OHL-Server, the admin app): the admin messages (a child
// module: it reads the authority's clients, models and rights).
#[path = "network_admin.rs"]
mod admin;
// 2026-11-28 (OHL-Server, stages C to F): shared towers, libraries, lines
// exported and imported, the audit (a child module, as `admin`).
#[path = "network_admin_cf.rs"]
mod admin_cf;
// 2026-12-24 (OHL-Server's Routes and Branches pages; a child module, as
// `admin`).
#[path = "network_admin_routes.rs"]
mod admin_routes;
// 2026-12-27 (OHL-Server's Libraries page): a route's own library pins.
#[path = "network_admin_pins.rs"]
mod admin_pins;
/// The rights following what they name.
#[path = "network_follow.rs"]
mod follow;
// 2026-12-24: the branches over routes as OHL-Design's Routes page works
// on them (a child module, as `admin`).
#[path = "network_branches.rs"]
mod branches;
// 2026-12-27 (O50): the terrain background handed out (a child module: it
// reads which lines a client sees).
#[path = "network_background.rs"]
mod background;
#[path = "network_lines.rs"]
pub(crate) mod lines;

/// The branches over a working set, listed and merged as they are.
#[path = "network_set_branches.rs"]
mod set_branches;
use crate::packager::{BuildJob, Built, Caches, LibFiles, Lru, Packager, Part};
use crate::server::{
    Common, CopyWait, Event, Host, Job, JoinOptions, Joined, Listening, MAX_COPIES, NetAsk,
    Options, Server, Snapshot, log, run,
};
use crate::stream::{OWN_QUEUE, Own, To, Touch, Update, View};
use crate::{
    Change, HeldTile, ModelInfo, NetworkInfo, ON_NO_OTHER_ROUTE, ON_OTHER_ROUTES, Op, Position,
    RouteInfo, RowsMsg, SavedSet, ServerMsg, TileKey, random_code,
};
pub(crate) use checks::CheckDone;
pub(crate) use exports::ExportBack;
#[cfg(test)]
pub(crate) use exports::ExportGate;

/// The longest text of what made a route's results out of date told to a
/// working set's copy.
const NOTICE_MAX: usize = 500;

/// A branch not worked on for so long is let go of: its line is made again
/// from the main line's when it is next worked on
/// ([`Session::rest_lines`]).
const BRANCH_UNUSED: Duration = Duration::from_secs(600);

/// The branches of a model kept in memory at most, the last worked on.
const BRANCHES_AWAKE: usize = 16;

/// Phase 14: the longest long work (a check, an export, a bundle) waits
/// behind jobs that keep coming before it starts anyway, and the least
/// time between two such starts: with forty users editing at once the
/// authority's queue was never empty, and a check or an export waited
/// for as long as they edited. A check's or an export's start holds the
/// jobs only for its snapshot or its decision; a bundle for its length.
pub(crate) const HEAVY_MAX_WAIT: Duration = Duration::from_secs(2);

/// The days a personal invitation printed by `ohl network serve` is valid
/// by default (phase 13's question 4, the recommendation: once
/// OHL-Design shows an expired invitation — its sign-in window does since
/// 2026-11-20). `NetOptions::invite_days` none: until reissued.
pub const DEFAULT_INVITE_DAYS: u32 = 90;

/// Broadcasts kept for slow readers (a client further behind is dropped
/// and catches up when it joins again).
const EVENTS: usize = 8192;

/// Phase 13: routes one client follows at most.
pub const MAX_ROUTES: usize = 4096;

/// Phase 13: picks of one working set at most.
pub const MAX_PICKS: usize = 256;

/// Phase 13: working sets one user saves at most.
pub const MAX_SAVED_SETS: usize = 200;

/// How a server on a network is started (beyond [`Options`]).
#[derive(Clone)]
pub struct NetOptions {
    /// The database: a PostgreSQL connection string (from the command
    /// line or the environment, never from a project file).
    pub database: String,
    /// Reader connections at most (copies for joining desktops).
    pub readers: usize,
    /// Threads making tile packages.
    pub packagers: usize,
    /// Threads solving one package's sections side by side.
    pub solve_threads: usize,
    /// Tile packages kept, MB.
    pub packages_mb: usize,
    /// Solved section shapes kept, MB.
    pub shapes_mb: usize,
    /// Models whose resolved line and libraries are kept.
    pub resolved_models: usize,
    /// A heartbeat this often.
    pub heartbeat: Duration,
    /// Tiles one client may view at once.
    pub max_tiles: usize,
    /// Changes one catch-up carries at most (more: read again).
    pub catch_up_max: usize,
    /// A change touching more tiles goes to the clients viewing only tiles
    /// as "read again".
    pub large_tiles: usize,
    /// Phase 6: the context case solved ahead while the server is idle
    /// (every tile once after a start, then the tiles changes touched),
    /// one tile at a time, its shapes kept within their bound.
    pub idle_solve: bool,
    /// Idle: no client's job for this long.
    pub idle_after: Duration,
    /// Phase 13: new tiles (not kept already) made for one client a
    /// second, and at once; more are not made then (a notice says to ask
    /// again).
    pub tiles_per_second: f64,
    /// See `tiles_per_second`.
    pub tiles_burst: f64,
    /// Phase 13: tiles being made at once for all clients at most.
    pub max_building: usize,
    /// Phase 13: checks, exports and bundles waiting at most (one per
    /// user), done one at a time when no other job waits.
    pub max_heavy_queue: usize,
    /// Phase 13: the personal invitations the server gives are valid this
    /// many days (none: until reissued).
    pub invite_days: Option<u32>,
    /// Phase 13: OIDC sign-in (none: personal invitations only).
    pub oidc: Option<Arc<crate::oidc::Oidc>>,
    /// Phase 13 (decided 2026-11-20): scoped checks computed on a worker
    /// thread of their own, from a snapshot (false: on the authority, as
    /// before — measurements, tests of the same result).
    pub check_worker: bool,
    /// Phase 14 (decided 2026-11-20): offline working sets written on a
    /// thread of their own, decided on the authority (false: written on
    /// the authority, as before — measurements, tests of the same file).
    pub export_worker: bool,
    /// 2026-11-28 (the admin app's Operations page): the folder the
    /// backups an admin asks for are written into (a new folder each;
    /// none: backups only with `ohl network backup`).
    pub backup_dir: Option<PathBuf>,
    /// 2026-11-28: an empty database a restore drill asked from the admin
    /// app restores a backup into (none: the drill checks the dump against
    /// its manifest only). Never the network's own database.
    pub drill_database: Option<String>,
    /// 2026-12-27 (O50): the terrain background's file (`.ohlbg`), read
    /// only (none: no background). One missing or damaged: the server runs
    /// on without it.
    pub background: Option<PathBuf>,
    /// Tests: the exports' thread waits at this gate before each work
    /// while a test holds it (a change landing while an export is written
    /// or a bundle made ready, made certain however busy the machine).
    #[cfg(test)]
    pub(crate) export_gate: Option<Arc<ExportGate>>,
}

impl std::fmt::Debug for NetOptions {
    /// Without the database's connection string (it may hold a
    /// password).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetOptions")
            .field("database", &"(not shown)")
            .field("readers", &self.readers)
            .field("packagers", &self.packagers)
            .field("max_tiles", &self.max_tiles)
            .field("tiles_per_second", &self.tiles_per_second)
            .field("max_heavy_queue", &self.max_heavy_queue)
            .field("invite_days", &self.invite_days)
            .field("oidc", &self.oidc)
            .field("check_worker", &self.check_worker)
            .field("export_worker", &self.export_worker)
            .field("backup_dir", &self.backup_dir)
            .field("background", &self.background)
            .field(
                "drill_database",
                &self.drill_database.as_ref().map(|_| "(not shown)"),
            )
            .finish_non_exhaustive()
    }
}

impl Default for NetOptions {
    fn default() -> Self {
        Self {
            database: String::new(),
            readers: 4,
            packagers: 2,
            solve_threads: 4,
            packages_mb: 128,
            shapes_mb: 256,
            resolved_models: 256,
            heartbeat: Duration::from_secs(2),
            max_tiles: 256,
            catch_up_max: 10_000,
            large_tiles: 256,
            idle_solve: true,
            idle_after: Duration::from_millis(500),
            tiles_per_second: 64.0,
            tiles_burst: 256.0,
            max_building: 1024,
            max_heavy_queue: 4,
            invite_days: None,
            oidc: None,
            check_worker: true,
            export_worker: true,
            backup_dir: None,
            drill_database: None,
            background: None,
            #[cfg(test)]
            export_gate: None,
        }
    }
}

/// What the bench asks the authority (measured inside it).
#[derive(Debug, Clone)]
pub enum Probe {
    /// Counts, caches, timings (JSON).
    Stats,
    /// The tiles and objects of an area from the authority's tile index
    /// (x0, y0, x1, y1), timed.
    Area([f64; 4]),
    /// Every cache emptied (to time packages made from scratch).
    ClearCaches,
    /// C1 (2026-12-09): model `code` read again from the database, as after
    /// a command not kept (the authority held meanwhile), timed; then the
    /// plugins it names worked out (its plugin set's proposal, as at the
    /// start), timed. Changes nothing the clients see but the tiles' revisions.
    Reload(String),
    /// O17, C3's question 17: the next command's commit made to fail (its
    /// unit rolled back, the command put back in memory or the model read
    /// again, as after a real failure); the stats then give the time held
    /// (`not_kept_ms`) and whether it was put back.
    FailNextCommit,
    /// O17, C3's question 17: model `code` as the server keeps it compared
    /// with the model read again from the database — the objects, the line,
    /// what the session keeps made again ([`Session::check_kept`]), the
    /// uses and the places; an error says the first that differs (tests and
    /// measures).
    Compare(String),
    /// The next change made to fail after the step, or (true) the server
    /// to crash there.
    #[cfg(test)]
    FailAt(Step, bool),
    /// Every merge followed at large (true), none (false), or as decided.
    #[cfg(test)]
    MergesWhole(Option<bool>),
    /// The folder of the copies for joining clients.
    #[cfg(test)]
    Copies,
}

/// What a change writes in the database one after the other, in one
/// transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The session's rows and the index of library entries in use.
    Uses,
    /// Each object's routes and references.
    Interest,
    /// The log of changes.
    Stream,
    /// All of it, before the commit.
    Commit,
}

/// A merge is followed at large only when it changes more objects than
/// this, ...
const AT_LARGE_FROM: usize = 500;
/// ... and more than one in so many of the model's: about there both ways
/// take as long (measured 2026-12-30, docs/development/performance.md).
const AT_LARGE_PART: usize = 6;

/// Whether `op` changes a line from its versions: it may name a branch.
fn replaces(op: &Op) -> bool {
    matches!(
        op,
        Op::BringIn { .. }
            | Op::Merge { .. }
            | Op::Revert { .. }
            | Op::MergeReview { .. }
            | Op::RollBackLine { .. }
            | Op::RenameLine { .. }
            | Op::DeleteLine { .. }
    )
}

impl Server {
    /// Hosts the network in the database of `net.database` as its one
    /// writer (refused while another holds the writer's lock). Returns once
    /// it listens: every model read, the tile index made.
    pub fn start_network(options: Options, net: NetOptions) -> Result<Server, String> {
        if options.newcomers.is_some() {
            return Err(
                "a network admits only its users, each with their personal invitation (no \
                 newcomers): add users with ohl network rights add-user"
                    .into(),
            );
        }
        let crate::server::Identity {
            config,
            acceptor,
            keys,
            code,
            host,
            fingerprint,
        } = Server::identity(&options)?;
        let (events, _) = broadcast::channel(EVENTS);
        let (jobs, job_rx) = std_mpsc::channel();
        let common = Common::new(keys.clone(), options.newcomers, events);
        let token_check: Option<crate::server::TokenCheck> = net.oidc.clone().map(|o| {
            let check: crate::server::TokenCheck =
                Arc::new(move |token: &str| o.verify(token).map(|i| (i.issuer, i.subject)));
            check
        });
        let fetch = background::hub(net.background.as_deref(), &jobs)?;
        let authority = match NetHost::open(&net, common, jobs.clone(), fetch.clone()) {
            Ok(a) => a,
            Err(e) => {
                fetch.stop();
                return Err(e);
            }
        };
        let authority_thread = std::thread::Builder::new()
            .name("ohl-authority".into())
            .spawn(move || run(authority, job_rx))
            .map_err(|e| e.to_string())?;
        Server::listen(
            options,
            Listening {
                config,
                acceptor,
                keys,
                code,
                host,
                fingerprint,
                jobs,
                authority_thread,
                token_check,
                sign_in: crate::sign_in::SignInOptions {
                    oidc: net.oidc.as_ref().map(|o| crate::sign_in::OidcOffer {
                        issuer: o.issuer().to_owned(),
                        client_id: o.audience().to_owned(),
                    }),
                    kind: Some(crate::sign_in::ServerKind::Network),
                },
                network: true,
                fetch,
            },
        )
    }

    /// Phase 12: an offline working set exported or brought back for
    /// `user`, a user of the network (the command line hosting it); its
    /// report as JSON ([`crate::OfflineExported`], [`crate::BroughtBack`]).
    pub fn offline(
        &self,
        user: &str,
        what: crate::server::OfflineJob,
    ) -> Result<serde_json::Value, String> {
        let (tx, rx) = std_mpsc::channel();
        self.jobs
            .send(Job::Offline {
                user: user.to_owned(),
                what,
                reply: tx,
            })
            .map_err(|_| "server stopped")?;
        rx.recv_timeout(Duration::from_secs(3600))
            .map_err(|_| "no answer in an hour".to_owned())?
    }

    /// A measurement of the authority's own work (a network's server).
    pub fn probe(&self, what: Probe) -> Result<String, String> {
        let (tx, rx) = std_mpsc::channel();
        self.jobs
            .send(Job::Probe { what, reply: tx })
            .map_err(|_| "server stopped")?;
        rx.recv_timeout(Duration::from_secs(60))
            .map_err(|_| "no answer in 60 s".to_owned())?
    }
}

/// Read-only connections to the network.
struct Readers {
    url: String,
    idle: Mutex<Vec<Network>>,
    open: AtomicUsize,
    max: usize,
}

impl Readers {
    fn take(&self) -> Result<Network, String> {
        if let Some(n) = self.idle.lock().unwrap_or_else(|e| e.into_inner()).pop() {
            return Ok(n);
        }
        if self.open.fetch_add(1, Ordering::SeqCst) >= self.max {
            self.open.fetch_sub(1, Ordering::SeqCst);
            return Err(format!(
                "the server's {} readers are busy: join again in a minute",
                self.max
            ));
        }
        Network::connect(&self.url).map_err(|e| {
            self.open.fetch_sub(1, Ordering::SeqCst);
            e.to_string()
        })
    }

    fn give(&self, n: Network) {
        self.idle.lock().unwrap_or_else(|e| e.into_inner()).push(n);
    }
}

/// A model held by the authority.
struct Model {
    code: Arc<str>,
    name: String,
    session: Session,
    /// Changes of its main branch (and libraries) in this run.
    rev: u64,
    /// Changes of its library files in this run.
    libs_rev: u64,
    libs: Option<(u64, Arc<LibFiles>)>,
    /// Phase 7: where each object is as of the last command (the state
    /// before the next).
    places: Places,
    /// What each route brings to a working set, as far as one needed it
    /// and no change since may have reached it.
    parts: RouteParts,
    /// The objects placed otherwise since the working sets were last fed:
    /// what a user may see may have changed with them.
    moved: nr::Moved,
    /// Phase 9: what each element of its main branch uses of the
    /// libraries, as of the last command (the use index's rows written
    /// only when they change; a new use of a withdrawn entry told apart).
    uses: nr::UsesCache,
    /// 2026-12-08 (protocol 4): the plugin set the line requires (kept in
    /// its `line_meta`), and the joins refused for it (the newest first).
    plugins: crate::PluginSet,
    plugins_refused: Vec<crate::plugin_gate::RefusedRow>,
    /// Protocol 5: its routes out of date, as read last (`None`: to be
    /// read again).
    stale: Option<Marks>,
    /// Which pinned routes lack their release's entries, and what that was
    /// read of: kept over the edits that touch none of it.
    lost: Option<ohl_store_pg::library::LostKept>,
}

impl Model {
    /// The files a check of its structures reads
    /// ([`crate::packager::CHECK_LIBRARIES`]), the routes' own entries among
    /// them.
    fn check_files(&self) -> Result<BTreeMap<String, Vec<(String, String)>>, String> {
        (crate::packager::CHECK_LIBRARIES.iter())
            .map(|(kind, _)| {
                let files = self.session.engine_library_files(kind);
                Ok(((*kind).to_owned(), files.map_err(|e| e.to_string())?))
            })
            .collect()
    }

    /// Its library files a package needs, at its library revision.
    fn libs(&mut self) -> Arc<LibFiles> {
        match &self.libs {
            Some((rev, l)) if *rev == self.libs_rev => l.clone(),
            _ => {
                let mut files = BTreeMap::new();
                for kind in crate::web::SCENE_LIBRARIES {
                    files.insert(
                        kind.to_owned(),
                        self.session.engine_library_files(kind).unwrap_or_default(),
                    );
                }
                let l = Arc::new(LibFiles { files });
                self.libs = Some((self.libs_rev, l.clone()));
                l
            }
        }
    }
}

/// An object of a model, as the tile index keeps it.
type Placed = (Arc<str>, Kind, String);

/// A tile of the grid at the package level.
#[derive(Default)]
struct TileState {
    rev: Position,
    objects: BTreeSet<Placed>,
}

/// A client of the network.
struct NetClient {
    user: String,
    own: mpsc::Sender<Own>,
    model: Option<String>,
    routes: BTreeSet<String>,
    tiles: BTreeSet<TileKey>,
    /// Tiles asked for, their packages being made.
    waiting: BTreeSet<TileKey>,
    /// Phase 6: the working set it holds as a partial replica.
    ws: Option<Ws>,
    /// Phase 7: an admin seeing as this user.
    see_as: Option<String>,
    /// Phase 13: the new tiles it may have made now.
    tile_budget: crate::Bucket,
    /// 2026-11-28 (the admin app's sessions): connected since (Unix time,
    /// s).
    since: u64,
    /// 2026-12-08 (protocol 4): the required plugins it reported.
    plugins: Vec<crate::PluginHave>,
}

/// Phase 13: a check, an export or a bundle waiting for its turn.
struct Heavy {
    client: u64,
    user: String,
    ask: NetAsk,
    queued: Instant,
}

/// A client's working set as its replica holds it (phase 6): the extent
/// last sent, worked out again after each change that may touch it.
struct Ws {
    spec: WorkingSetSpec,
    extent: Extent,
    users: BTreeMap<String, Vec<User>>,
    /// The routes picked and those of its extent: a change touching none
    /// of them (nor an object it holds) cannot change it — unless it
    /// picked an area.
    routes: BTreeSet<String>,
    area: bool,
    /// What its replica holds (each object's hash): for the changes that
    /// do not say which objects they changed (a library file, a merge),
    /// the rows that differ.
    sent: BTreeMap<(Kind, String), u64>,
    /// Its perimeter, m (O17's C4: the network's, or 0 when its user may
    /// not see all that it takes in — left out whole, counted).
    perimeter: f64,
    /// Its user's rights as its rows were last filtered by.
    rights: Arc<UserRights>,
    /// How many of its objects are read without the parameters or releases of
    /// one of their routes, as last told ([`Session::read_without`]).
    without: usize,
    /// Protocol 5: its routes out of date as last told
    /// ([`ServerMsg::OutOfDate`]; `None`: not told yet).
    out_of_date: Option<BTreeMap<String, Stale>>,
    /// What that was worked out from: the model's marks and its routes
    /// (nothing to work out again while both are the same).
    told_from: Option<(Marks, BTreeSet<String>)>,
}

/// Objects, and whether a user may see each.
type Asked<'a> = (&'a [(Kind, String)], Vec<bool>);

/// The objects of a working set its user may see now and could not
/// before, or the other way round, after a change: each is asked about
/// again, whether the change names it or not.
#[derive(Clone)]
enum Again {
    /// None (the user sees the whole line).
    Nothing,
    /// These, as far as the set holds them.
    These(Arc<Shown>),
    /// Every one.
    All,
}

/// Objects to be asked about again, and the structures whose users
/// (`part_users`) they may be.
struct Shown {
    objects: BTreeSet<(Kind, String)>,
    structures: Vec<(Kind, String)>,
}

impl Again {
    /// Whether one of them is in `extent`, or uses a structure of it.
    fn meets(&self, extent: &Extent) -> bool {
        match self {
            Again::Nothing => false,
            Again::These(s) => {
                s.objects.iter().any(|k| extent.keep.contains(k))
                    || s.structures.iter().any(|k| extent.wanted.contains(k))
            }
            Again::All => true,
        }
    }
}

/// What the rights left out of a working set's rows.
#[derive(Debug, Default, Clone, Copy)]
struct Hidden {
    /// Rows not sent.
    left_out: usize,
    /// Objects its replica held, taken back.
    taken: usize,
    /// Objects sent again that its user may see again (or for the first
    /// time), though the change did not name them.
    given: usize,
    /// Objects the perimeter alone takes in.
    near: usize,
}

/// Said to a user whose set lost objects to a change that put them where
/// the user has no access: `n` of them (a short line, then what it means).
fn taken_note(n: usize) -> String {
    format!(
        "NOT ON THE SAFE SIDE: {n} object(s) taken from your working set (no access any more)\n\
         A change put them where you have no access: another route, a part or a region that is \
         not yours. The checks here no longer hold them, so a load, a pull or a clearance near \
         them may be missing. Have the checks run on the network's server, on the whole line."
    )
}

/// What is left out where a perimeter is, `n` of its objects hidden.
fn near_text(n: usize) -> String {
    format!(
        "The perimeter's sections of other routes are left out: {n} object(s) you have no access \
         to. A clearance to them is not checked here; where a jumper joins your wires to theirs, \
         its load and their pull are missing, so a clamp may hang elsewhere and a clearance come \
         out too large. Have the checks run on the network's server, on the whole line."
    )
}

/// Said where a perimeter is left out whole: `n` of its objects hidden.
fn near_note(n: usize) -> String {
    format!(
        "NOT ON THE SAFE SIDE: {n} object(s) near your working set, not shown to you\n{}",
        near_text(n)
    )
}

/// Said where `n` objects of a set are read without the parameters or the
/// library releases of one of their routes ([`Session::read_without`]).
fn routes_note(n: usize) -> String {
    format!(
        "NOT ON THE SAFE SIDE: {n} {ON_OTHER_ROUTES}\n\
         These sections, jumpers and structures stand on another route as well, which has \
         parameters or library releases of its own. They are read here with those of the routes \
         of your working set alone: a heavier wire, a longer string or a lower cross-arm of the \
         other route's releases can bring a wire lower or closer, or pull more. Add the other \
         route to your working set if you may see it; else have the checks run on the \
         network's server, which reads them under every route."
    )
}

/// A working set being fed after a change.
struct Fed {
    client: u64,
    ws: Ws,
    rights: Option<Arc<UserRights>>,
    /// What its user may see or not because of the change.
    again: Again,
    /// What its user may see depends on where things lie.
    by_place: bool,
    /// Its rows, and its extent where it was worked out again whole.
    rows: Option<(Option<Extent>, ohl_session::working_set::Rows)>,
    /// The users of all its structures are worked out again with them.
    users_whole: bool,
}

/// What a change gives a working set, worked out whole (debug builds).
#[cfg(debug_assertions)]
struct FedWhole {
    extent: Extent,
    perimeter: f64,
    users: BTreeMap<String, Vec<User>>,
    rows: ohl_session::working_set::Rows,
}

/// A model's routes out of date, as read last, and those pinned to a
/// library release whose entries it lacks.
type Marks = Arc<(
    BTreeMap<String, Stale>,
    Arc<ohl_store_pg::library::PinsLost>,
)>;

impl Ws {
    fn new(
        spec: WorkingSetSpec,
        extent: Extent,
        users: BTreeMap<String, Vec<User>>,
        (perimeter, without): (f64, usize),
        rights: Arc<UserRights>,
    ) -> Self {
        let mut ws = Ws {
            spec,
            extent,
            users,
            routes: BTreeSet::new(),
            area: false,
            sent: BTreeMap::new(),
            perimeter,
            rights,
            without,
            out_of_date: None,
            told_from: None,
        };
        ws.note_routes();
        ws
    }

    /// `rows` sent: what its replica holds now.
    fn note_sent(&mut self, rows: &ohl_session::working_set::Rows) {
        for p in &rows.puts {
            self.sent.insert(
                (p.kind, p.id.clone()),
                ohl_session::working_set::object_hash(&p.value),
            );
        }
        for d in &rows.deletes {
            self.sent.remove(d);
        }
    }

    fn note_routes(&mut self) {
        self.routes = self
            .extent
            .summary
            .routes
            .iter()
            .map(|r| r.route.clone())
            .collect();
        // The routes its perimeter meets are read-only neighbours, not its
        // own (the rule on shared structures treats them as outside);
        // their changes reach it through its perimeter's bounds.
        self.area = false;
        for p in &self.spec.picks {
            match p {
                Pick::Route { route }
                | Pick::Stations { route, .. }
                | Pick::Structures { route, .. } => {
                    self.routes.insert(route.clone());
                }
                Pick::Area { .. } => self.area = true,
            }
        }
    }

    /// Its bounds grown by its perimeter (none: no perimeter, or no
    /// structure): a change of what lies within may bring a section into
    /// it.
    fn near_bounds(&self) -> Option<[f64; 4]> {
        let b = self.extent.summary.bounds?;
        let g = self.perimeter;
        (g > 0.0).then_some([b[0] - g, b[1] - g, b[2] + g, b[3] + g])
    }
}

/// A tile being made, and who waits for it.
struct Building {
    rev: Position,
    waiting: BTreeSet<u64>,
    tries: u32,
}

/// Timings kept for the bench (the last ones).
#[derive(Default)]
struct Stats {
    /// O17, C3's question 17: the next commit made to fail
    /// ([`Probe::FailNextCommit`]), and each command not kept: the time
    /// the authority held for putting it back (or reading the model
    /// again), ms, and whether it was put back from its journal.
    fail_next: Option<(Step, bool)>,
    /// How often a change of the versions was followed at large, by why
    /// ([`NetHost::at_large`]).
    at_large: BTreeMap<&'static str, usize>,
    /// Tests and measures: every merge followed at large, or none.
    #[cfg(test)]
    merges_whole: Option<bool>,
    not_kept: Vec<(f64, bool)>,
    /// O17, C3's question 20: each Update library pins planned, the time
    /// its plan held the authority (ms), and each carried out, whether in
    /// place.
    pins_plan_ms: Vec<f64>,
    pins_in_place: Vec<bool>,
    /// The tiles the last command applied made stale.
    last_change_tiles: usize,
    applied_ms: Vec<f64>,
    built_ms: Vec<f64>,
    served_from_cache_us: Vec<f64>,
    /// Phase 6: a replica's extent and rows taken on the authority, ms.
    replica_ms: Vec<f64>,
    /// Phase 6: the working sets fed after a change, ms (per change).
    rows_ms: Vec<f64>,
    /// The working sets each of these may have touched, and of them those
    /// worked out again whole (the others: only what the change reached).
    rows_sets: Vec<f64>,
    rows_whole: Vec<f64>,
    /// The routes worked out for these (the others' parts were kept).
    rows_routes: Vec<f64>,
    /// Why they were, with how many so far.
    rows_why: BTreeMap<&'static str, usize>,
    /// Of each set fed: the objects taken back (its user may not see them
    /// any more) and given (seen again), named by the change or not.
    rows_taken: Vec<f64>,
    rows_given: Vec<f64>,
    /// Protocol 5: the working sets told which of their routes are out of
    /// date, after a change or at a join, µs.
    told_us: Vec<f64>,
    /// Phase 6: tiles made by the idle solve, their seconds, when the
    /// first pass started and ended (seconds after the start).
    idle_built: usize,
    idle_s: f64,
    idle_from: Option<f64>,
    idle_done: Option<f64>,
    /// The idle solve stopped: its shapes reached their bound.
    idle_full: bool,
    solved: usize,
    shapes_cached: usize,
    start_s: f64,
    /// Phase 7: a command's rights decided (its rule and its objects), µs.
    rights_check_us: Vec<f64>,
    /// What each edit renamed looked up, for the rights that name it, µs.
    follow_us: Vec<f64>,
    /// O17, R5: a branch over routes' overlay made, ms.
    overlay_ms: Vec<f64>,
    /// Phase 7: a tile's rights class worked out for a client, µs.
    rights_class_us: Vec<f64>,
    /// Phase 7: a package filtered for a rights class, µs.
    rights_filter_us: Vec<f64>,
    /// Phase 7: the clients that may not see a change worked out, µs.
    rights_change_us: Vec<f64>,
    /// Phase 7: the rights compiled for a user, µs.
    rights_compile_us: Vec<f64>,
    /// Phase 13: a check's, export's or bundle's wait for its turn, ms.
    heavy_wait_ms: Vec<f64>,
    /// Phase 13: refused: the queue full or one of the user's waiting;
    /// tiles not made (the budgets).
    heavy_refused: usize,
    tiles_not_made: usize,
    /// Phase 13: a check's snapshot taken on the authority, ms.
    check_snapshot_ms: Vec<f64>,
    /// Phase 14: an export decided on the authority (before its thread
    /// writes it), ms.
    export_plan_ms: Vec<f64>,
    /// A bundle decided on the authority (before its thread makes its
    /// branch's line ready), ms.
    bundle_plan_ms: Vec<f64>,
}

fn keep(v: &mut Vec<f64>, x: f64) {
    if v.len() >= 10_000 {
        v.remove(0);
    }
    v.push(x);
}

/// The kinds the tile index keeps: what a package draws, and the
/// alignment points (a point moved changes the segments beside it only).
const TILED: [Kind; 4] = [
    Kind::Structure,
    Kind::Section,
    Kind::Alignment,
    Kind::AlignmentPoint,
];

/// The authority of a network.
pub(crate) struct NetHost {
    common: Common,
    net: Network,
    /// The models could not be read again after a job failed inside (the
    /// log says why): nothing is taken until they are.
    unread: bool,
    readers: Arc<Readers>,
    name: String,
    crs: String,
    grid: Grid,
    level: i8,
    case: Arc<ohl_weather::WeatherCase>,
    models: BTreeMap<String, Model>,
    position: Position,
    tiles: HashMap<TileKey, TileState>,
    placed: HashMap<Placed, Vec<TileKey>>,
    clients: HashMap<u64, NetClient>,
    /// Packages by (tile, revision, rights class).
    packages: Lru<(TileKey, Position, Class), Arc<Utf8Bytes>>,
    building: HashMap<TileKey, Building>,
    packager: Packager,
    copies: PathBuf,
    live: Arc<AtomicUsize>,
    options: NetOptions,
    heartbeat_due: Instant,
    stats: Stats,
    /// The idle solve (phase 6): when a client's job came last, the tiles
    /// still to make, the one being made.
    last_busy: Instant,
    born: Instant,
    idle_todo: std::collections::VecDeque<TileKey>,
    idle_inflight: Option<TileKey>,
    /// Phase 7: the rights as read (at their revision), the users' rights
    /// compiled (shared with the models' sessions for their roles), the
    /// route parts resolved (per model revision), the lines of regions.
    rights: RightsData,
    compiled: Compiled,
    /// O17, R5: each model's built or protected routes (its sessions').
    guarded: Guarded,
    /// What the edit carried out renamed, for the rights.
    follow: follow::Following,
    /// (None: a part that cannot be worked out.)
    parts: HashMap<nr::PartKey, (u64, Option<nr::Members>)>,
    regions: BTreeMap<String, BTreeSet<String>>,
    /// Phase 9: the libraries' locks, requests and withdrawn entries as
    /// read (at their revision).
    lib: Arc<ohl_store_pg::library::LibraryState>,
    /// Phase 10: the scoped checks' state (results watched, bounds kept).
    scoped: scoped::ScopedState,
    /// Phase 13: checks, exports and bundles waiting (done when no other
    /// job waits, one at a time).
    heavy: std::collections::VecDeque<Heavy>,
    /// Phase 13: each user's personal invitation's generation (read with
    /// the rights).
    generations: BTreeMap<String, i32>,
    /// Phase 13: the checks' worker (none: checks on the authority), and
    /// whether a check runs on it.
    worker: Option<checks::Worker>,
    check_running: bool,
    /// Phase 14: the exports' thread (none: exports on the authority) and
    /// the exports being written.
    exports: exports::Exports,
    /// Phase 14: when long work last started (see [`HEAVY_MAX_WAIT`]).
    heavy_started: Instant,
    /// 2026-11-28: the admins' long work (a backup, a restore drill) runs
    /// on a thread of its own, one at a time, and answers through the jobs.
    admin_jobs: std_mpsc::Sender<Job>,
    admin_busy: Arc<std::sync::atomic::AtomicBool>,
    /// 2026-11-28 (stage E): the files held for admin connections (a line
    /// exported, to fetch; a project file uploaded, to import), by token.
    transfers: BTreeMap<String, admin_cf::Transfer>,
    /// 2026-12-24 (OHL-Server's Branches page): the models whose branches
    /// are being read, and the questions waiting for it.
    reading: HashSet<String>,
    /// 2026-12-25: the models whose branches are read since the server's
    /// start, one model after the other, still to come.
    first_reads: std::collections::VecDeque<String>,
    held: Vec<admin_routes::HeldAsk>,
    /// Refusals audited so far (whether an act's own path audited one).
    refusals: std::cell::Cell<u64>,
    /// 2026-12-27: what hands out the terrain background.
    fetch: Arc<crate::fetch::Hub>,
    /// 2026-12-27: the lines in plan, for who may see its finer tiles.
    gathering: lines::Gathering,
    /// 2026-12-08: the plugin status of the last join refused for its
    /// plugins (sent before the refusal).
    refused_status: Option<Box<crate::PluginStatus>>,
}

/// A tile package's rights class: the objects of the tile its client may
/// not see, exactly (none: the whole package, shared by most).
type Class = Arc<[Placed]>;

/// Threads hashing a model's objects when it is opened
/// ([`Session::index_trees`]): the machine's, at most eight.
fn index_threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
}

/// The class of those who see everything of a tile.
fn whole() -> Class {
    Arc::from(Vec::new())
}

impl NetHost {
    fn open(
        o: &NetOptions,
        common: Common,
        jobs: std_mpsc::Sender<Job>,
        fetch: Arc<crate::fetch::Hub>,
    ) -> Result<NetHost, String> {
        let started = Instant::now();
        let net = Network::connect_writer(&o.database).map_err(|e| e.to_string())?;
        let grid = net.grid().map_err(|e| e.to_string())?;
        let level = net.tile_level().map_err(|e| e.to_string())?;
        if net.meta("tile_level").map_err(|e| e.to_string())?.is_none() {
            net.set_meta("tile_level", &level.to_string())
                .map_err(|e| e.to_string())?;
        }
        let celsius = net
            .meta("context_temperature")
            .map_err(|e| e.to_string())?
            .and_then(|t| t.parse::<f64>().ok())
            .filter(|t| t.is_finite())
            .unwrap_or(15.0);
        let case = Arc::new(ohl_weather::WeatherCase::still(
            &format!("{celsius} °C, no wind"),
            ohl_core::units::Temperature::from_celsius(celsius),
        ));
        let rights = net.rights().map_err(|e| e.to_string())?;
        let generations = net.invitation_generations().map_err(|e| e.to_string())?;
        let lib = Arc::new(net.library_state().map_err(|e| e.to_string())?);
        let copies = crate::private_temp_dir("ohl-network")?;
        let caches = Arc::new(Caches::new(o.shapes_mb, o.resolved_models));
        let worker = if o.check_worker {
            Some(checks::Worker::start(jobs.clone())?)
        } else {
            None
        };
        let exports = if o.export_worker {
            #[cfg(test)]
            let gate = o.export_gate.clone();
            #[cfg(not(test))]
            let gate = None;
            exports::Exports::start(jobs.clone(), gate)?
        } else {
            exports::Exports::default()
        };
        let admin_jobs = jobs.clone();
        let packager = Packager::start(o.packagers, caches, jobs, copies.join("work"))?;
        let mut host = NetHost {
            common,
            name: net
                .meta("name")
                .map_err(|e| e.to_string())?
                .unwrap_or_default(),
            crs: net
                .meta("crs")
                .map_err(|e| e.to_string())?
                .unwrap_or_default(),
            net,
            unread: false,
            readers: Arc::new(Readers {
                url: o.database.clone(),
                idle: Mutex::new(Vec::new()),
                open: AtomicUsize::new(0),
                max: o.readers.max(1),
            }),
            grid,
            level,
            case,
            models: BTreeMap::new(),
            position: Position::default(),
            tiles: HashMap::new(),
            placed: HashMap::new(),
            clients: HashMap::new(),
            packages: Lru::new(o.packages_mb << 20, usize::MAX),
            building: HashMap::new(),
            packager,
            copies,
            live: Arc::new(AtomicUsize::new(0)),
            options: o.clone(),
            heartbeat_due: Instant::now() + o.heartbeat,
            stats: Stats::default(),
            last_busy: Instant::now(),
            born: started,
            idle_todo: std::collections::VecDeque::new(),
            idle_inflight: None,
            guarded: Arc::new(std::sync::RwLock::new(nr::guarded_of(&rights))),
            rights,
            follow: follow::Following::default(),
            compiled: Compiled::default(),
            parts: HashMap::new(),
            regions: BTreeMap::new(),
            lib,
            scoped: scoped::ScopedState::default(),
            heavy: std::collections::VecDeque::new(),
            generations,
            worker,
            check_running: false,
            exports,
            fetch,
            gathering: lines::Gathering::default(),
            heavy_started: Instant::now(),
            admin_jobs,
            admin_busy: Arc::default(),
            transfers: BTreeMap::new(),
            reading: HashSet::new(),
            first_reads: std::collections::VecDeque::new(),
            held: Vec::new(),
            refusals: std::cell::Cell::new(0),
            refused_status: None,
        };
        host.load()?;
        host.stats.start_s = started.elapsed().as_secs_f64();
        host.read_every_branch();
        if o.idle_solve {
            let mut all: Vec<TileKey> = host
                .tiles
                .iter()
                .filter(|(_, t)| !t.objects.is_empty())
                .map(|(k, _)| *k)
                .collect();
            all.sort();
            host.idle_todo = all.into();
        }
        log(&format!(
            "network \"{}\": {} lines, {} tiles of level {} read in {:.1} s; {} users, {} \
             assignments (rights revision {})",
            host.name,
            host.models.len(),
            host.tiles.len(),
            host.level,
            host.stats.start_s,
            host.rights.users.len(),
            host.rights.assignments.len(),
            host.rights.rev
        ));
        Ok(host)
    }

    /// Reads every model, keeps what is missing of their interest, makes
    /// the tile index and the tiles' revisions.
    fn load(&mut self) -> Result<(), String> {
        let e = |e: ohl_store_pg::NetError| e.to_string();
        self.models.clear();
        self.tiles.clear();
        self.placed.clear();
        let mut last: BTreeMap<String, i64> = BTreeMap::new();
        for row in self.net.lines().map_err(e)? {
            let (model, seq) = self.open_model(&row.id, row.name)?;
            last.insert(row.id.clone(), seq);
            self.models.insert(row.id.clone(), model);
        }
        let codes: Vec<String> = self.models.keys().cloned().collect();
        for code in &codes {
            self.place_model(code);
        }
        self.tile_revisions(&last)?;
        Ok(())
    }

    /// 2026-11-28 (OHL-Server's Lines page): model `code`, just imported,
    /// read and served as the others (its tiles placed, their revisions
    /// moved on: cached packages of them are not taken again).
    fn add_model(&mut self, code: &str) -> Result<(), String> {
        let name = self
            .net
            .lines()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|l| l.id == code)
            .map(|l| l.name)
            .ok_or_else(|| format!("line {code} is not in the network"))?;
        let (model, seq) = self.open_model(code, name)?;
        self.models.insert(code.to_owned(), model);
        self.place_model(code);
        let mut last = BTreeMap::new();
        last.insert(code.to_owned(), seq);
        for t in self.model_tiles(code) {
            self.tiles.entry(t).or_default().rev.step += 1;
        }
        self.tile_revisions(&last)
    }

    /// Opens model `id` (`name`) from the database, keeping what is
    /// missing of its interest and use index: the model and its last log
    /// entry.
    fn open_model(&mut self, id: &str, name: String) -> Result<(Model, i64), String> {
        let e = |e: ohl_store_pg::NetError| e.to_string();
        let row_id = id.to_owned();
        {
            let store = self.net.store(&row_id).map_err(e)?;
            let mut session = Session::open_on(Box::new(store), &row_id)
                .map_err(|x| format!("line {row_id}: {x}"))?;
            // C1's question 6 (2026-12-10): the split tree's index made
            // now, on the start's own threads, not on the authority's
            // first export or commit; R1's question 20 (2026-12-11): the
            // route tries too.
            session.index_trees(index_threads());
            session
                .index_route_trees()
                .map_err(|x| format!("line {row_id}: {x}"))?;
            // What the database keeps of each object's routes and
            // references is that of its line (none yet where it was
            // imported before the server kept them, schema 2). Only what
            // differs is written.
            {
                let interest = interest_of_line(&mut session);
                self.net.begin_unit().map_err(e)?;
                let main = ohl_session::versions::MAIN;
                match ohl_store_pg::stream::renew_interest(&self.net, &row_id, main, &interest) {
                    Ok(_) => self.net.commit_unit().map_err(e)?,
                    Err(x) => {
                        let _ = self.net.roll_back_unit();
                        return Err(x.to_string());
                    }
                }
            }
            // Imported before the use index (schema 5): made once.
            if self.net.uses_missing(&row_id).map_err(e)? {
                self.net.begin_unit().map_err(e)?;
                match self.net.reindex_uses(&row_id, &session) {
                    Ok(_) => self.net.commit_unit().map_err(e)?,
                    Err(x) => {
                        let _ = self.net.roll_back_unit();
                        return Err(x.to_string());
                    }
                }
            }
            let seq = session.last_seq().map_err(|x| x.to_string())?;
            // Phase 7: its users' roles from the network's rights.
            session.set_role_source(Some(Arc::new(ModelRoles {
                line: row_id.clone(),
                rights: self.compiled.clone(),
                guarded: self.guarded.clone(),
            })));
            let places = Places::of_session(&mut session);
            let uses = nr::uses_cache(&session);
            // 2026-12-08: its plugin set, what it names added.
            let plugins = crate::server::proposed_set(&session)
                .map_err(|x| format!("line {row_id}: the plugin set: {x}"))?;
            Ok((
                Model {
                    code: Arc::from(row_id.as_str()),
                    name,
                    session,
                    rev: 0,
                    libs_rev: 0,
                    libs: None,
                    places,
                    parts: RouteParts::default(),
                    moved: nr::Moved::default(),
                    uses,
                    plugins,
                    plugins_refused: Vec::new(),
                    stale: None,
                    lost: None,
                },
                seq,
            ))
        }
    }

    /// The tiles' revisions of the models of `last` (their last log
    /// entries) and the stream's position.
    fn tile_revisions(&mut self, last: &BTreeMap<String, i64>) -> Result<(), String> {
        let e = |e: ohl_store_pg::NetError| e.to_string();
        // Revisions: the last change of the stream touching a tile, and
        // never older than its models' last log entries (a change made
        // without the server, an import).
        for (p, tiles) in &self.placed {
            let Some(seq) = last.get(&*p.0) else {
                continue;
            };
            let rev = Position { seq: *seq, step: 0 };
            for t in tiles {
                if let Some(s) = self.tiles.get_mut(t) {
                    s.rev = s.rev.max(rev);
                }
            }
        }
        for (key, seq, step) in self.net.tile_positions().map_err(e)? {
            let t = TileKey::of(&ohl_store_pg::stream::tile_of_key(key));
            if let Some(s) = self.tiles.get_mut(&t) {
                s.rev = s.rev.max(Position {
                    seq,
                    step: step.max(0) as u32,
                });
            }
        }
        let (seq, step) = self.net.position().map_err(e)?;
        self.position = Position {
            seq,
            step: step.max(0) as u32,
        };
        Ok(())
    }

    /// The package tiles of an object's bounds.
    fn tiles_of(&self, bounds: &Bounds) -> Vec<TileKey> {
        tiles_of(&self.grid, bounds, self.level)
            .iter()
            .map(TileKey::of)
            .collect()
    }

    /// Places every tiled object of model `code` in the tile index.
    fn place_model(&mut self, code: &str) {
        let Some(m) = self.models.get(code) else {
            return;
        };
        let line = m.session.line();
        let mut objects: Vec<(Kind, String)> = Vec::new();
        objects.extend(
            line.structures
                .iter()
                .map(|x| (Kind::Structure, x.id.clone())),
        );
        objects.extend(line.sections.iter().map(|x| (Kind::Section, x.id.clone())));
        objects.extend(
            line.alignments
                .iter()
                .map(|x| (Kind::Alignment, x.id.clone())),
        );
        objects.extend(
            line.alignment_points
                .iter()
                .map(|x| (Kind::AlignmentPoint, x.id.clone())),
        );
        for (kind, id) in objects {
            self.place(code, kind, &id);
        }
    }

    /// The tiles whose drawing of the alignments through point `p` of
    /// model `code` changes when `p` moves from its tiles `old`: those of
    /// the segments beside it, before (bounded by `p`'s old tiles) and
    /// after (a package draws an alignment's segments in a tile, not the
    /// whole alignment). The alignments are placed again.
    fn moved_point(&mut self, code: &str, p: &str, old: &[TileKey]) -> BTreeSet<TileKey> {
        let mut out = BTreeSet::new();
        let Some(m) = self.models.get_mut(code) else {
            return out;
        };
        let alignments: Vec<String> = m
            .session
            .object_referrers(Kind::AlignmentPoint, p)
            .into_iter()
            .filter(|(k, _)| *k == Kind::Alignment)
            .map(|(_, id)| id)
            .collect();
        let line = m.session.line();
        let at = |id: &str| -> Option<[f64; 2]> {
            line.alignment_points
                .iter()
                .find(|x| x.id == id)
                .map(|x| [x.position[0], x.position[1]])
        };
        let now = at(p);
        let mut boxes: Vec<Bounds> = Vec::new();
        for a in &alignments {
            let Some(al) = line.alignments.iter().find(|x| &x.id == a) else {
                continue;
            };
            for (k, q) in al.points.iter().enumerate() {
                if q != p {
                    continue;
                }
                let beside = [k.checked_sub(1), Some(k + 1)];
                for n in beside.into_iter().flatten() {
                    let Some(q) = al.points.get(n).and_then(|q| at(q)) else {
                        continue;
                    };
                    if let Some(now) = now {
                        boxes.push(Bounds::new(q, now));
                    }
                    for t in old {
                        boxes.push(self.grid.bounds(&t.tile()).union(&Bounds::new(q, q)));
                    }
                }
            }
        }
        for b in boxes {
            out.extend(self.tiles_of(&b));
        }
        for a in alignments {
            self.place(code, Kind::Alignment, &a);
        }
        out
    }

    /// Places object `kind`/`id` of model `code` where it is now (removed
    /// from where it was); returns the tiles of both.
    fn place(&mut self, code: &str, kind: Kind, id: &str) -> Vec<TileKey> {
        let model: Arc<str> = self
            .models
            .get(code)
            .map(|m| m.code.clone())
            .unwrap_or_else(|| Arc::from(code));
        let key: Placed = (model, kind, id.to_owned());
        let old = self.placed.remove(&key).unwrap_or_default();
        for t in &old {
            if let Some(s) = self.tiles.get_mut(t) {
                s.objects.remove(&key);
            }
        }
        let new = self
            .models
            .get(code)
            .and_then(|m| m.session.spatial_entry(kind, id))
            .map(|e| self.tiles_of(&e.bounds))
            .unwrap_or_default();
        for t in &new {
            self.tiles
                .entry(*t)
                .or_default()
                .objects
                .insert(key.clone());
        }
        let mut touched = old;
        touched.extend(new.iter().copied());
        if !new.is_empty() {
            self.placed.insert(key, new);
        }
        touched.sort();
        touched.dedup();
        touched
    }

    /// The tiles of model `code` a change draws otherwise that lie where no
    /// object it named does: those of a route with other parameters or
    /// another name, of what is on other routes since, all of them after a
    /// change of the line's settings or systems.
    fn tiles_beyond(
        &mut self,
        code: &str,
        applied: Option<&ohl_session::Applied>,
    ) -> BTreeSet<TileKey> {
        let (Some(a), Some(m)) = (applied, self.models.get_mut(code)) else {
            return BTreeSet::new();
        };
        // (Library files have their own way: only some are drawn.)
        let settings = |k: Kind| k != Kind::Library && ohl_session::working_set::kept_whole(k);
        if a.whole || a.objects.iter().any(|(k, _)| settings(*k)) {
            return self.model_tiles(code);
        }
        let named: BTreeSet<&str> = (a.objects.iter())
            .filter(|(k, _)| *k == Kind::Route)
            .map(|(_, id)| id.as_str())
            .collect();
        let mut of: Vec<(Kind, String)> = Vec::new();
        if !named.is_empty() {
            of.extend(
                (m.places.iter())
                    .filter(|(k, p)| {
                        TILED.contains(&k.0) && p.routes.iter().any(|r| named.contains(r.as_str()))
                    })
                    .map(|(k, _)| k.clone()),
            );
        }
        let kept = &m.places;
        let rerouted = m.session.rerouted(|id, routes| {
            kept.get(Kind::Structure, id)
                .is_some_and(|p| p.routes.iter().eq(routes.iter()))
        });
        for id in rerouted.into_iter().flatten() {
            of.extend(m.session.object_referrers(Kind::Structure, &id));
            of.push((Kind::Structure, id));
        }
        let code = m.code.clone();
        (of.into_iter())
            .filter_map(|(k, id)| self.placed.get(&(code.clone(), k, id)))
            .flatten()
            .copied()
            .collect()
    }

    /// The tiles holding objects of model `code`.
    fn model_tiles(&self, code: &str) -> BTreeSet<TileKey> {
        self.placed
            .iter()
            .filter(|(p, _)| &*p.0 == code)
            .flat_map(|(_, t)| t.iter().copied())
            .collect()
    }

    fn tile_rev(&self, t: &TileKey) -> Position {
        self.tiles.get(t).map(|s| s.rev).unwrap_or_default()
    }

    /// What the network holds, for a client with `rights`: the lines it
    /// may see something of, the routes it may see, their bounds.
    fn info(&mut self, rights: &UserRights) -> NetworkInfo {
        let all = rights.sees_everything();
        let mut bounds: Option<Bounds> = None;
        let mut routes = Vec::new();
        let mut models = Vec::new();
        for (code, m) in self.models.iter_mut() {
            if !all && !rights.sees_some_of_line(code) {
                continue;
            }
            let Model {
                session,
                places,
                name,
                ..
            } = m;
            // What it may see, as drawn (an alignment with its points and
            // the structures they are tied to: its bounds show them).
            let alignments: Vec<(String, String)> = session
                .line()
                .alignments
                .iter()
                .map(|a| (a.id.clone(), a.route.clone()))
                .collect();
            let mut of_route: BTreeMap<String, Bounds> = BTreeMap::new();
            for (id, route) in alignments {
                if !all && !nr::visible(rights, code, session, places, Kind::Alignment, &id) {
                    continue;
                }
                if let Some(e) = session.spatial_entry(Kind::Alignment, &id) {
                    let b = of_route.entry(route).or_insert(e.bounds);
                    *b = b.union(&e.bounds);
                }
            }
            for r in &session.line().routes {
                if !all
                    && !nr::sees(
                        rights,
                        code,
                        Kind::Route,
                        &r.id,
                        places.get(Kind::Route, &r.id),
                    )
                {
                    continue;
                }
                let b = of_route.get(r.id.as_str()).copied();
                if let Some(b) = b {
                    bounds = Some(bounds.map_or(b, |x| x.union(&b)));
                }
                routes.push(RouteInfo {
                    id: r.id.clone(),
                    model: code.clone(),
                    name: r.name.clone(),
                    bounds: b.map(|b| [b.min[0], b.min[1], b.max[0], b.max[1]]),
                });
            }
            let mut structures = 0;
            for s in &session.line().structures {
                let place = places.get(Kind::Structure, &s.id);
                if !all && !nr::sees(rights, code, Kind::Structure, &s.id, place) {
                    continue;
                }
                structures += 1;
                if let Some(e) = session.spatial_entry(Kind::Structure, &s.id) {
                    bounds = Some(bounds.map_or(e.bounds, |x| x.union(&e.bounds)));
                }
            }
            models.push(ModelInfo {
                code: code.clone(),
                name: name.clone(),
                structures,
            });
        }
        NetworkInfo {
            name: self.name.clone(),
            crs: self.crs.clone(),
            grid_size: self.grid.size,
            tile_level: self.level,
            context_case: self.case.name.clone(),
            at: self.position,
            heartbeat_ms: self.options.heartbeat.as_millis() as u64,
            bounds: bounds.map(|b| [b.min[0], b.min[1], b.max[0], b.max[1]]),
            models,
            routes,
            admin: crate::admin::ADMIN,
            background: self.fetch.kinds(),
        }
    }

    /// The rights moved on (an admin changed them; looked at before each
    /// job and with each heartbeat): read again, every user's compiled
    /// again when needed; a client whose rights changed is let go (it
    /// holds what it may no longer see, or follows what it may now).
    /// Phase 9: the libraries' locks, requests and withdrawn entries read
    /// again when a library change moved their revision.
    fn refresh_library(&mut self, rev: i64) {
        if rev == self.lib.rev {
            return;
        }
        match self.net.library_state() {
            Ok(l) => {
                log(&format!(
                    "libraries read again (revision {rev}): {} kinds locked, {} requests, {} \
                     withdrawn entries",
                    l.locked_kinds.len(),
                    l.requests.len(),
                    l.withdrawn.len()
                ));
                self.lib = Arc::new(l);
            }
            Err(e) => log(&format!("reading the libraries again: {e}")),
        }
    }

    fn refresh_rights(&mut self) {
        // Both revisions in one round trip (before each job).
        let (rev, lib_rev) = match self.net.revisions() {
            Ok(r) => r,
            Err(e) => {
                log(&format!("the rights' and libraries' revisions: {e}"));
                return;
            }
        };
        self.refresh_library(lib_rev);
        if rev == self.rights.rev {
            return;
        }
        let data = match self.net.rights() {
            Ok(d) => d,
            Err(e) => {
                log(&format!("reading the rights again: {e}"));
                return;
            }
        };
        let old: HashMap<String, Arc<UserRights>> = std::mem::take(&mut *self.compiled_mut());
        self.rights = data;
        *self
            .guarded
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = nr::guarded_of(&self.rights);
        // Phase 13: an invitation reissued lets its user's connection go.
        let generations = match self.net.invitation_generations() {
            Ok(g) => g,
            Err(e) => {
                log(&format!("reading the invitations' generations: {e}"));
                self.generations.clone()
            }
        };
        let reissued: BTreeSet<String> = generations
            .iter()
            .filter(|(u, g)| self.generations.get(*u).is_some_and(|o| o != *g))
            .map(|(u, _)| u.clone())
            .collect();
        self.generations = generations;
        self.regions.clear();
        let clients: Vec<(u64, String, Option<String>)> = self
            .clients
            .iter()
            .map(|(id, c)| (*id, c.user.clone(), c.see_as.clone()))
            .collect();
        let mut let_go = 0;
        for (id, user, see_as) in clients {
            let changed = reissued.contains(&user)
                || [Some(user), see_as].into_iter().flatten().any(|u| {
                    let new = self.rights_of(&u);
                    old.get(&u).is_none_or(|o| !o.same_as(&new))
                });
            if changed {
                self.let_go(id, "your rights on this network changed: join again");
                let_go += 1;
            }
        }
        log(&format!(
            "rights read again (revision {rev}): {} users, {} assignments; {let_go} clients let go",
            self.rights.users.len(),
            self.rights.assignments.len()
        ));
    }

    fn compiled_mut(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Arc<UserRights>>> {
        self.compiled
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The rights of `user`, compiled (cached until the rights change, or
    /// a model their route parts are on changes).
    fn rights_of(&mut self, user: &str) -> Arc<UserRights> {
        if let Some(r) = self
            .compiled
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(user)
        {
            return r.clone();
        }
        let started = Instant::now();
        let resolved = self.resolve_for(user);
        let r = Arc::new(self.rights.compile(user, &resolved));
        self.compiled_mut().insert(user.to_owned(), r.clone());
        keep(
            &mut self.stats.rights_compile_us,
            started.elapsed().as_secs_f64() * 1e6,
        );
        r
    }

    /// The rights client `client` acts and sees with: its user's, or, an
    /// admin seeing as another, what both may.
    fn client_rights(&mut self, client: u64) -> Option<Arc<UserRights>> {
        let (user, see_as) = self
            .clients
            .get(&client)
            .map(|c| (c.user.clone(), c.see_as.clone()))?;
        let mine = self.rights_of(&user);
        Some(match see_as {
            Some(other) => {
                let theirs = self.rights_of(&other);
                Arc::new((*mine).clone().and((*theirs).clone()))
            }
            None => mine,
        })
    }

    /// The route parts and regions of `user`'s assignments, resolved on
    /// the models as they are.
    fn resolve_for(&mut self, user: &str) -> nr::Resolved {
        let mut out = nr::Resolved {
            parts: BTreeMap::new(),
            regions: BTreeMap::new(),
        };
        let scopes: Vec<ohl_session::rights::Scope> = self
            .rights
            .assignments_of(user)
            .into_iter()
            .map(|a| a.scope.clone())
            .collect();
        for sc in scopes {
            if let (Some(l), Some(r), Some(f), Some(t)) =
                (&sc.line, &sc.route, &sc.from_structure, &sc.to_structure)
            {
                let key = (l.clone(), r.clone(), f.clone(), t.clone());
                let rev = self.models.get(l).map_or(0, |m| m.rev);
                let members = match self.parts.get(&key) {
                    Some((at, m)) if *at == rev => m.clone(),
                    _ => {
                        let m: Option<nr::Members> = self
                            .models
                            .get_mut(l)
                            .and_then(|m| {
                                m.session
                                    .pick_extent(&[Pick::Structures {
                                        route: r.clone(),
                                        from: f.clone(),
                                        to: t.clone(),
                                    }])
                                    .ok()
                            })
                            .map(|e| Arc::new(e.wanted.into_iter().collect()));
                        self.parts.insert(key.clone(), (rev, m.clone()));
                        m
                    }
                };
                if let Some(members) = members {
                    out.parts.insert(key, members);
                }
            }
            if let (Some(region), None) = (&sc.region, &sc.line) {
                let k = serde_json::to_string(region).unwrap_or_default();
                if !self.regions.contains_key(&k) {
                    let lines = self.region_lines(region);
                    self.regions.insert(k.clone(), lines);
                }
                out.regions.insert(k.clone(), self.regions[&k].clone());
            }
        }
        out
    }

    /// The models with an object whose place touches `region`.
    fn region_lines(&self, region: &[[f64; 2]]) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (code, m) in &self.models {
            if m.places.iter().any(|(_, p)| {
                p.bounds
                    .is_some_and(|b| ohl_session::rights::region_touches(region, &b))
            }) {
                out.insert(code.clone());
            }
        }
        out
    }

    /// Lets client `client` go (it joins again): told why first.
    fn let_go(&mut self, client: u64, why: &str) {
        self.push(
            client,
            None,
            None,
            Some(ServerMsg::Notice { text: why.into() }),
        );
        if let Some(c) = self.clients.remove(&client) {
            for t in c.waiting {
                if let Some(b) = self.building.get_mut(&t) {
                    b.waiting.remove(&client);
                }
            }
        }
    }

    /// A refusal in the audit (with what was asked, in full: the audit is
    /// the network admins').
    fn audit_refused(&self, user: &str, what: &str, why: &str) {
        self.refusals.set(self.refusals.get() + 1);
        if let Err(e) = self.net.audit(user, "refused", what, why) {
            log(&format!("the audit: {e}"));
        }
    }

    /// Line `code` as `rights` may know of it: refused in the same words
    /// whether the network has no such line or the user sees nothing of it.
    pub(super) fn line_seen(&self, rights: &UserRights, code: &str) -> Result<(), String> {
        if self.models.contains_key(code) && rights.sees_some_of_line(code) {
            Ok(())
        } else {
            Err(no_line())
        }
    }

    /// Line `code`, if `rights` see something of it ([`Self::line_seen`]).
    fn seen_line(&mut self, rights: &UserRights, code: &str) -> Result<&mut Model, String> {
        self.line_seen(rights, code)?;
        self.models.get_mut(code).ok_or_else(no_line)
    }

    /// What a change did (`what`), as `rights` may read it: without its
    /// words when they name an object or a branch the user may not see.
    /// `names`: `Some("")` for a change of the whole model (its words may
    /// name any branch), else the branch over routes it names.
    fn change_words(
        &self,
        rights: &UserRights,
        code: &str,
        what: &str,
        names: Option<&str>,
    ) -> String {
        let seen = |branch: &str| {
            (self.models.get(code))
                .is_some_and(|m| nr::branch_seen(rights, code, &m.session, branch))
        };
        let further = names.is_some_and(|b| !rights.sees_whole_line(code) && !seen(b));
        if further || self.sanitise(rights, what) != what {
            "a change that reaches further than what you see".into()
        } else {
            what.to_owned()
        }
    }

    /// A message for `rights`: [`HIDDEN_REFUSAL`] when it names an object
    /// the user may not see.
    fn sanitise(&self, rights: &UserRights, text: &str) -> String {
        nr::sanitise(
            rights,
            text,
            self.models.iter().map(|(c, m)| (c.as_str(), &m.places)),
        )
    }

    /// What of tile `t` `rights` may not see (its rights class).
    fn class_of(&mut self, rights: &UserRights, t: TileKey) -> Class {
        if rights.sees_everything() {
            return whole();
        }
        let started = Instant::now();
        let objects: Vec<Placed> = self
            .tiles
            .get(&t)
            .map(|s| s.objects.iter().cloned().collect())
            .unwrap_or_default();
        let mut hidden = Vec::new();
        for p in objects {
            let Some(m) = self.models.get_mut(&*p.0) else {
                continue;
            };
            let Model {
                session, places, ..
            } = m;
            if !nr::visible(rights, &p.0, session, places, p.1, &p.2) {
                hidden.push(p);
            }
        }
        keep(
            &mut self.stats.rights_class_us,
            started.elapsed().as_secs_f64() * 1e6,
        );
        Arc::from(hidden)
    }

    /// Package `full` without what class `hidden` may not see.
    fn filtered(&mut self, full: &Utf8Bytes, hidden: &[Placed]) -> Arc<Utf8Bytes> {
        let started = Instant::now();
        let gone: HashSet<(&str, Kind, &str)> = hidden
            .iter()
            .map(|(m, k, id)| (&**m, *k, id.as_str()))
            .collect();
        let text = match serde_json::from_str::<ServerMsg>(full.as_str()) {
            Ok(ServerMsg::Tile(mut p)) => {
                p.structures.retain(|x| {
                    !gone.contains(&(x.model.as_str(), Kind::Structure, x.id.as_str()))
                });
                p.wires.retain(|x| {
                    !gone.contains(&(x.model.as_str(), Kind::Section, x.section.as_str()))
                });
                p.routes.retain(|x| {
                    !gone.contains(&(x.model.as_str(), Kind::Alignment, x.alignment.as_str()))
                });
                // Names of the routes still drawn only.
                let mut names: HashSet<String> = HashSet::new();
                for r in &p.routes {
                    names.insert(r.route.clone());
                    if let Some(route) = self
                        .models
                        .get(&r.model)
                        .and_then(|m| m.session.line().routes.iter().find(|x| x.id == r.route))
                    {
                        names.insert(route.name.clone());
                    }
                }
                p.labels.retain(|l| names.contains(&l.text));
                crate::packager::seen_notes(&mut p, hidden);
                serde_json::to_string(&ServerMsg::Tile(p)).unwrap_or_default()
            }
            // Unreadable (never: the server wrote it): a notice, nothing of
            // the tile.
            _ => serde_json::to_string(&ServerMsg::Notice {
                text: "a tile could not be filtered: not sent".into(),
            })
            .unwrap_or_default(),
        };
        keep(
            &mut self.stats.rights_filter_us,
            started.elapsed().as_secs_f64() * 1e6,
        );
        Arc::new(Utf8Bytes::from(text))
    }

    /// The package of tile `t` at `rev` for class `class`, from what is
    /// kept (made from the whole package when that is kept).
    fn package_for(&mut self, t: TileKey, rev: Position, class: &Class) -> Option<Arc<Utf8Bytes>> {
        if let Some(p) = self.packages.get(&(t, rev, class.clone())) {
            return Some(p);
        }
        if class.is_empty() {
            return None;
        }
        let full = self.packages.get(&(t, rev, whole()))?;
        let text = self.filtered(&full, class);
        let bytes = text.len();
        self.packages
            .put((t, rev, class.clone()), text.clone(), bytes);
        Some(text)
    }

    /// Whether `rights` may see object `kind`/`id` of model `code` as it
    /// is now (its place `place`, or the model's own).
    fn visible(&mut self, rights: &UserRights, code: &str, kind: Kind, id: &str) -> bool {
        match self.models.get_mut(code) {
            Some(m) => {
                let Model {
                    session, places, ..
                } = m;
                nr::visible(rights, code, session, places, kind, id)
            }
            None => false,
        }
    }

    /// The rows `rights` may hold of model `code` (a working set's of
    /// `extent`), its replica holding `sent`: what it may not see left out
    /// — puts, the working set, the users of its structures; deletes only
    /// of what it was sent. The objects of `again` are asked about too,
    /// named by the change or not: one it holds and may not see any more
    /// is taken back, one it may see and does not hold is sent.
    fn filter_rows(
        &mut self,
        rights: &UserRights,
        code: &str,
        rows: &mut ohl_session::working_set::Rows,
        sent: &BTreeMap<(Kind, String), u64>,
        extent: &Extent,
        again: &Again,
    ) -> Hidden {
        let mut hidden = Hidden::default();
        if rights.sees_everything() {
            return hidden;
        }
        let Some(Model {
            session, places, ..
        }) = self.models.get_mut(code)
        else {
            *rows = Default::default();
            return hidden;
        };
        // Each object asked about by the rights' one function, many side
        // by side (a set worked out whole has tens of thousands).
        let look = session.look();
        let puts = rows.puts.len();
        let mut asked: Vec<(Kind, String)> =
            (rows.puts.iter().map(|p| (p.kind, p.id.clone()))).collect();
        let named: BTreeSet<&(Kind, String)> = asked.iter().collect();
        let more: Vec<(Kind, String)> = match again {
            Again::Nothing => Vec::new(),
            Again::These(s) => (s.objects.iter())
                .filter(|k| extent.keep.contains(k) && !named.contains(k))
                .cloned()
                .collect(),
            Again::All => (extent.keep.iter())
                .filter(|k| !named.contains(k))
                .cloned()
                .collect(),
        };
        asked.extend(more);
        let mut parts: Vec<Asked<'_>> = asked.chunks(500).map(|c| (c, Vec::new())).collect();
        side_by_side(&mut parts, |(of, seen)| {
            *seen = (of.iter())
                .map(|(k, id)| nr::visible_in(rights, code, &look, places, *k, id))
                .collect();
        });
        let seen: Vec<bool> = parts.into_iter().flat_map(|(_, s)| s).collect();
        rows.deletes.retain(|k| sent.contains_key(k));
        let mut given: Vec<&(Kind, String)> = Vec::new();
        let mut taken: Vec<&(Kind, String)> = Vec::new();
        // Whether one of the working set's own came or went so.
        let mut own = false;
        for (n, (k, seen)) in asked.iter().zip(&seen).enumerate() {
            let held = sent.contains_key(k);
            if *seen {
                if n >= puts && !held {
                    given.push(k);
                }
            } else {
                hidden.left_out += usize::from(n < puts);
                hidden.near += usize::from(extent.near.contains(k));
                if held {
                    taken.push(k);
                }
            }
            own |= *seen != held && extent.wanted.contains(k);
        }
        hidden.given = given.len();
        hidden.taken = taken.len();
        let mut n = 0;
        rows.puts.retain(|_| {
            n += 1;
            seen[n - 1]
        });
        if !given.is_empty() {
            rows.puts.extend(look.rows_of(given));
            rows.puts
                .sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
        }
        if !taken.is_empty() {
            rows.deletes.extend(taken.into_iter().cloned());
            rows.deletes.sort();
        }
        nr::rows_seen(rights, code, (&look, places), extent, sent, rows);
        // The working set: what the replica holds of it with these rows.
        if own && rows.wanted.is_none() {
            rows.wanted = Some(extent.wanted.iter().cloned().collect());
        }
        if let Some(w) = &mut rows.wanted {
            let gone: BTreeSet<&(Kind, String)> = rows.deletes.iter().collect();
            let came: BTreeSet<(Kind, &str)> =
                rows.puts.iter().map(|p| (p.kind, p.id.as_str())).collect();
            w.retain(|k| {
                came.contains(&(k.0, k.1.as_str())) || (sent.contains_key(k) && !gone.contains(k))
            });
        }
        if let Some(u) = rows.users.take() {
            rows.users = Some(self.filter_users(rights, code, u));
        }
        hidden
    }

    /// The users of a working set's structures `rights` may see (each
    /// with the routes it may see).
    fn filter_users(
        &mut self,
        rights: &UserRights,
        code: &str,
        users: BTreeMap<String, Vec<User>>,
    ) -> BTreeMap<String, Vec<User>> {
        if rights.sees_everything() {
            return users;
        }
        let mut out = BTreeMap::new();
        for (structure, list) in users {
            let mut kept = Vec::new();
            for mut u in list {
                if !self.visible(rights, code, u.kind, &u.id) {
                    continue;
                }
                let routes = std::mem::take(&mut u.routes);
                u.routes = routes
                    .into_iter()
                    .filter(|r| self.visible(rights, code, Kind::Route, r))
                    .collect();
                kept.push(u);
            }
            if !kept.is_empty() {
                out.insert(structure, kept);
            }
        }
        out
    }

    /// Queues something for client `client` alone (after the broadcasts
    /// sent so far); a client whose queue is full is let go (it catches
    /// up when it joins again).
    fn push(
        &mut self,
        client: u64,
        update: Option<Update>,
        text: Option<Arc<Utf8Bytes>>,
        msg: Option<ServerMsg>,
    ) {
        let after = self.common.sent;
        let full = match self.clients.get(&client) {
            Some(c) => c
                .own
                .try_send(Own {
                    after,
                    update,
                    text,
                    msg,
                })
                .is_err(),
            None => false,
        };
        if full {
            log(&format!("client {client} too far behind: let go"));
            self.clients.remove(&client);
        }
    }

    fn join(
        &mut self,
        client: u64,
        user: &str,
        code: &str,
        o: JoinOptions,
    ) -> Result<Joined, String> {
        let personal = self.check_join(user, code, o.identity.as_ref())?;
        if o.routes.len() > MAX_ROUTES {
            return Err(format!(
                "{} routes: a client follows at most {MAX_ROUTES}",
                o.routes.len()
            ));
        }
        if let Some(spec) = &o.working_set {
            check_picks(spec)?;
        }
        if o.copy && !o.web && o.model.is_none() && o.working_set.is_none() {
            return Err(format!(
                "this server holds a network of {} lines: join it with a working set (File › \
                 Connect to… in OHL-Design), or follow one line whole (the command line)",
                self.models.len()
            ));
        }
        if o.model.is_some() && o.working_set.is_some() {
            return Err("follow one line whole or a working set, not both".into());
        }
        // Phase 7: the network's users only, each with their personal
        // invitation (default deny: the general one admits nobody).
        self.refresh_rights();
        if !personal || !self.rights.active(user) {
            let why = if personal {
                format!(
                    "{user} {} (or is disabled): ask a network admin",
                    crate::NOT_A_USER
                )
            } else {
                format!(
                    "{user}: a network admits its users only, each with their personal \
                     invitation (ask a network admin)"
                )
            };
            self.audit_refused(user, "join", &why);
            return Err(why);
        }
        // "See as user": who manages rights, as another user (read only).
        if let Some(other) = &o.see_as {
            let mine = self.rights_of(user);
            let why = if !mine.manages_anything() {
                Some(format!(
                    "{user} manages no rights: may not see as another user"
                ))
            } else if !self.rights.users.contains_key(other) {
                Some(format!("no user {other}"))
            } else {
                None
            };
            if let Some(why) = why {
                self.audit_refused(user, &format!("see as {other}"), &why);
                return Err(why);
            }
            if let Err(e) =
                self.net
                    .audit(user, "see_as", &format!("user:{other}"), "joined seeing as")
            {
                log(&format!("the audit: {e}"));
            }
        }
        let mine = self.rights_of(user);
        let rights: Arc<UserRights> = match &o.see_as {
            Some(other) => {
                let theirs = self.rights_of(other);
                Arc::new((*mine).clone().and((*theirs).clone()))
            }
            None => mine,
        };
        let ws_model = o.working_set.as_ref().map(|w| w.model.clone());
        let followed = o.model.as_ref().or(ws_model.as_ref());
        // The line whose soft locks it is told: one it sees whole (they name
        // its objects).
        let on_line: Option<Arc<str>> = followed
            .filter(|m| rights.sees_whole_line(m))
            .map(|m| m.as_str().into());
        if let Some(m) = followed
            && let Err(why) = self.line_seen(&rights, m)
        {
            self.audit_refused(user, &format!("follow line {m}"), &why);
            return Err(why);
        }
        // A model followed whole: seen whole.
        if let Some(m) = &o.model
            && !rights.sees_whole_line(m)
        {
            let why = format!(
                "{user} may not see all of line {m}: follow a working set of what you may see"
            );
            self.audit_refused(user, &format!("follow line {m}"), &why);
            return Err(why);
        }
        let role = followed
            .and_then(|m| rights.model_role(m))
            .or_else(|| {
                self.models
                    .keys()
                    .filter_map(|m| rights.model_role(m))
                    .max()
            })
            .unwrap_or(Role::Viewer);
        // 2026-12-08 (protocol 4): the line's plugin set; a line's admin
        // and a web client join read-only instead of being refused.
        let have = o.plugins.clone().unwrap_or_default();
        if let Some(m) = followed {
            let model = &self.models[m];
            let mismatches = model.plugins.check(&have);
            let admin = rights.allows(Permission::ManageRights, &Target::Line(m));
            if !mismatches.is_empty() && !admin && !o.web {
                let why = ohl_session::plugin_set::refusal(user, &mismatches);
                self.refused_status = Some(Box::new(crate::plugin_gate::status(
                    Some(m),
                    &model.plugins,
                    &have,
                )));
                // A first try (not told the set yet) is not kept.
                if o.plugins.is_some() {
                    let m = m.clone();
                    let model = self.models.get_mut(&m).expect("checked");
                    crate::plugin_gate::keep_refused(
                        &mut model.plugins_refused,
                        crate::plugin_gate::refused_row(user, mismatches),
                    );
                    self.audit_refused(user, &format!("join line {m}"), "plugins do not match");
                }
                return Err(why);
            }
        }
        let status = followed
            .filter(|m| !self.models[*m].plugins.is_empty())
            .map(|m| crate::plugin_gate::status(Some(m), &self.models[m].plugins, &have));
        // A working set: worked out (refused when its picks do not hold, or
        // it reaches what the user may not see).
        let ws = match &o.working_set {
            Some(spec) => {
                let started = Instant::now();
                let first = !(self.clients.values())
                    .any(|c| c.ws.as_ref().is_some_and(|w| w.spec.model == spec.model));
                if first {
                    // What changed before the first set is worked out from
                    // the line as it is now reached none.
                    let m = self.models.get_mut(&spec.model).expect("checked");
                    m.session.reach_taken();
                    m.parts.follow(None);
                    m.moved = nr::Moved::default();
                }
                let (extent, read) = match self.extent_for(&rights, spec) {
                    Ok(e) => e,
                    Err((why, hidden)) => {
                        if hidden {
                            let on = format!("working set on line {}", spec.model);
                            self.audit_refused(user, &on, &why);
                        }
                        return Err(why);
                    }
                };
                let m = self.models.get_mut(&spec.model).expect("checked");
                let users = m.session.extent_users(&extent);
                let mut sent = m.session.hashes_of(&extent.keep);
                let look = m.session.look();
                nr::sent_seen(&rights, &spec.model, (&look, &m.places), &extent, &mut sent);
                let users = self.filter_users(&rights, &spec.model, users);
                keep(
                    &mut self.stats.replica_ms,
                    started.elapsed().as_secs_f64() * 1e3,
                );
                let mut ws = Ws::new(spec.clone(), extent, users, read, rights.clone());
                ws.sent = sent;
                Some(ws)
            }
            None => None,
        };
        let restricted = !rights.sees_everything();
        let events = self.common.events.subscribe();
        let index = self.common.sent;
        let (own_tx, own_rx) = mpsc::channel(OWN_QUEUE);
        self.clients.insert(
            client,
            NetClient {
                user: user.to_owned(),
                own: own_tx,
                model: o.model.clone(),
                routes: BTreeSet::new(),
                tiles: BTreeSet::new(),
                waiting: BTreeSet::new(),
                ws: None,
                see_as: o.see_as.clone(),
                tile_budget: crate::Bucket::new(
                    self.options.tiles_per_second,
                    self.options.tiles_burst,
                ),
                since: crate::admin::unix_now(),
                plugins: have,
            },
        );
        // In the stream's order: what it follows, what the network holds,
        // what it missed, the tiles it views.
        if let Some(m) = &o.model {
            self.push(client, Some(Update::Models([m.clone()].into())), None, None);
        }
        let info = self.info(&rights);
        self.push(client, None, None, Some(ServerMsg::Network(Box::new(info))));
        if let Some(status) = status {
            self.push(
                client,
                None,
                None,
                Some(ServerMsg::Plugins(Box::new(status))),
            );
        }
        let (copy, seq) = match (&o.model, &ws) {
            (Some(m), _) if o.copy && !o.web => {
                let seq = self.models[m]
                    .session
                    .last_seq()
                    .map_err(|e| e.to_string())?;
                (Some(self.copy_of(m)?), seq)
            }
            (None, Some(ws)) if o.copy && !o.web => (
                Some(self.replica_copy(user, &rights, ws)?),
                self.position.seq,
            ),
            _ => (None, self.position.seq),
        };
        let holds = ws.as_ref().map(|w| w.spec.model.clone());
        if let Some(c) = self.clients.get_mut(&client) {
            c.ws = ws;
            // (A copy made now holds no mark: told only if there is one.)
            if let Some(w) = c.ws.as_mut().filter(|_| copy.is_some()) {
                w.out_of_date = Some(BTreeMap::new());
            }
        }
        if let Some(code) = holds {
            self.tell_out_of_date(&code, Some(client));
            self.tell_left_out(client);
        }
        if let Some(since) = o.since {
            self.catch_up(client, since, false)?;
        }
        if !o.routes.is_empty() || !o.tiles.is_empty() {
            self.interest(client, o.routes, o.tiles)?;
        }
        self.common.joined(user, role);
        let mut welcome = ServerMsg::Welcome {
            project: if self.name.is_empty() {
                "network".into()
            } else {
                self.name.clone()
            },
            role,
            seq,
            size: 0,
            peers: self.common.peers.values().cloned().collect(),
            locks: on_line
                .as_deref()
                .map(|m| self.common.locks_on(m))
                .unwrap_or_default(),
        };
        if restricted
            && let ServerMsg::Welcome { peers, .. } = &mut welcome
            && let Some(ServerMsg::Peers { peers: p }) = crate::server::redact(&ServerMsg::Peers {
                peers: std::mem::take(peers),
            })
        {
            *peers = p;
        }
        Ok(Joined {
            events,
            own: Some(own_rx),
            index,
            copy,
            welcome,
            view: View {
                restricted,
                line: on_line,
                ..View::default()
            },
        })
    }

    /// The working set of `spec` as `rights` may have it, and the perimeter
    /// it is taken with: the network's (O17's C4), or none where its user
    /// may not see all that the perimeter alone takes in — left out whole
    /// (as an export's neighbours are), counted in the notes. With it how
    /// many of its objects are read without a route ([`Ws::without`]), in the
    /// notes too. Refused when
    /// its picks do not hold, or (`true`) when it reaches what the user may
    /// not see.
    fn extent_for(
        &mut self,
        rights: &UserRights,
        spec: &WorkingSetSpec,
    ) -> Result<(Extent, (f64, usize)), (String, bool)> {
        let perimeter = self.net.perimeter().map_err(|e| (e.to_string(), false))?;
        let extent = match self.models.get_mut(&spec.model) {
            Some(m) => (m.session)
                .pick_extent_within(&spec.picks, perimeter)
                .map_err(|e| e.to_string()),
            None => Err(format!("the network has no line {}", spec.model)),
        };
        let extent = extent.map_err(|e| (self.sanitise(rights, &e), false))?;
        self.check_extent(rights, &spec.model, &extent)
            .map_err(|e| (e, true))?;
        let hidden = self.hidden_near(rights, &spec.model, &extent);
        let (mut extent, perimeter) = if hidden == 0 {
            (extent, perimeter)
        } else {
            let m = self.models.get_mut(&spec.model).expect("checked");
            let mut extent = m.session.extent_within(&spec.picks, 0.0);
            extent.summary.notes.push(near_note(hidden));
            (extent, 0.0)
        };
        let others = self.read_without(&spec.model, &extent);
        if others > 0 {
            extent.summary.notes.push(routes_note(others));
        }
        Ok((extent, (perimeter, others)))
    }

    /// How many objects a replica of `extent` (of model `code`) reads without
    /// the parameters or releases of one of their routes
    /// ([`Session::read_without`]).
    fn read_without(&mut self, code: &str, extent: &Extent) -> usize {
        (self.models.get_mut(code)).map_or(0, |m| m.session.read_without(&extent.keep).len())
    }

    /// Tells client `client` what its working set leaves out that makes its
    /// checks unsafe.
    fn tell_left_out(&mut self, client: u64) {
        let ws = self.clients.get(&client).and_then(|c| c.ws.as_ref());
        let notes: Vec<String> = (ws.iter().flat_map(|w| &w.extent.summary.notes))
            .filter(|n| ohl_document::is_warning(n))
            .cloned()
            .collect();
        for text in notes {
            self.push(client, None, None, Some(ServerMsg::Notice { text }));
        }
    }

    /// Counts again, after a change of model `code`, what the working sets on
    /// it are read without ([`Ws::without`]), and tells each client whose
    /// number differs: every set's where the change may have changed a route's
    /// parameters or releases (`parameters`), else those in `sets` and those
    /// holding an object of `routes` (on other routes than before).
    ///
    /// Expected cost: for an ordinary edit a look-up per object of `routes`
    /// and client; else [`Session::read_without`] for each set counted.
    fn renew_left_out(
        &mut self,
        code: &str,
        parameters: bool,
        sets: &BTreeSet<u64>,
        routes: &BTreeSet<(Kind, String)>,
    ) {
        let Some(m) = self.models.get_mut(code) else {
            return;
        };
        let mut told = Vec::new();
        for (id, c) in &mut self.clients {
            let Some(ws) = c.ws.as_mut().filter(|w| w.spec.model == code) else {
                continue;
            };
            let asked = parameters
                || sets.contains(id)
                || routes.iter().any(|k| ws.extent.keep.contains(k));
            if !asked {
                continue;
            }
            let n = m.session.read_without(&ws.extent.keep).len();
            if n != std::mem::replace(&mut ws.without, n) {
                told.push((*id, n));
            }
        }
        for (id, n) in told {
            let text = match n {
                0 => ON_NO_OTHER_ROUTE.to_owned(),
                n => routes_note(n),
            };
            self.push(id, None, None, Some(ServerMsg::Notice { text }));
        }
    }

    /// How many objects the perimeter alone takes into `extent` (of model
    /// `code`) that `rights` may not see.
    fn hidden_near(&mut self, rights: &UserRights, code: &str, extent: &Extent) -> usize {
        if rights.sees_everything() {
            return 0;
        }
        extent
            .near
            .iter()
            .filter(|(k, id)| !self.visible(rights, code, *k, id))
            .count()
    }

    /// Whether `rights` sees every object of `extent` of model `code` and
    /// what its replica holds beside them (refused otherwise, naming none); what the perimeter alone takes
    /// in is not asked here ([`Self::hidden_near`]).
    fn check_extent(
        &mut self,
        rights: &UserRights,
        code: &str,
        extent: &Extent,
    ) -> Result<(), String> {
        if rights.sees_everything() {
            return Ok(());
        }
        let mut hidden = 0usize;
        for (k, id) in extent.keep.iter().chain(&extent.wanted) {
            if extent.near.contains(&(*k, id.clone())) {
                continue;
            }
            if !self.visible(rights, code, *k, id) {
                hidden += 1;
            }
        }
        if hidden > 0 {
            return Err(format!(
                "{}: this working set reaches objects you have no access to — pick less (whole \
                 tension sections of what you may see) or ask a network admin",
                rights.user()
            ));
        }
        Ok(())
    }

    /// A copy of model `code` for a joining client, written by a reader at
    /// a snapshot taken now (between two commands).
    fn copy_of(&mut self, code: &str) -> Result<CopyWait, String> {
        if self.live.load(Ordering::SeqCst) >= MAX_COPIES {
            return Err(format!(
                "the server is sending lines to {MAX_COPIES} others: join again in a minute"
            ));
        }
        crate::keep_private_dir(&self.copies)?;
        let reader = self.readers.take()?;
        if let Err(e) = reader.begin_snapshot() {
            self.readers.give(reader);
            return Err(e.to_string());
        }
        self.live.fetch_add(1, Ordering::SeqCst);
        // Phase 13: no name in a path (the model's code is checked, but a
        // path is made of the server's own words only).
        let path = self
            .copies
            .join(format!("copy-{}-{}.ohl", self.position, random_code(16)));
        let (tx, rx) = oneshot::channel();
        let (readers, live, code) = (self.readers.clone(), self.live.clone(), code.to_owned());
        std::thread::Builder::new()
            .name("ohl-copy".into())
            .spawn(move || {
                let made = (|| -> Result<u64, String> {
                    use ohl_session::store::Store;
                    let store = reader.store(&code).map_err(|e| e.to_string())?;
                    store.copy_for_others(&path).map_err(|e| e.to_string())?;
                    std::fs::metadata(&path)
                        .map(|m| m.len())
                        .map_err(|e| e.to_string())
                })();
                let ended = reader.end_snapshot();
                if ended.is_ok() {
                    readers.give(reader);
                } else {
                    readers.open.fetch_sub(1, Ordering::SeqCst);
                }
                let snapshot = made.map(|size| {
                    Arc::new(Snapshot {
                        path: path.clone(),
                        size,
                        live: live.clone(),
                    })
                });
                if snapshot.is_err() {
                    let _ = std::fs::remove_file(&path);
                    live.fetch_sub(1, Ordering::SeqCst);
                }
                let _ = tx.send(snapshot);
            })
            .map_err(|e| {
                self.live.fetch_sub(1, Ordering::SeqCst);
                e.to_string()
            })?;
        Ok(CopyWait::Making(rx))
    }

    /// A partial replica of working set `ws` for joining user `user`: its
    /// rows taken now (between two commands; the extent's objects only),
    /// written into a project file by a thread of its own.
    fn replica_copy(
        &mut self,
        user: &str,
        rights: &UserRights,
        ws: &Ws,
    ) -> Result<CopyWait, String> {
        if self.live.load(Ordering::SeqCst) >= MAX_COPIES {
            return Err(format!(
                "the server is sending lines to {MAX_COPIES} others: join again in a minute"
            ));
        }
        crate::keep_private_dir(&self.copies)?;
        let started = Instant::now();
        let code = ws.spec.model.clone();
        let m = self
            .models
            .get_mut(&code)
            .ok_or_else(|| format!("the network has no line {code}"))?;
        let mut replica = m.session.replica_of(&ws.extent);
        nr::keep_seen_rows(rights, &code, &m.places, &mut replica.rows);
        replica.users = self.filter_users(rights, &code, std::mem::take(&mut replica.users));
        keep(
            &mut self.stats.replica_ms,
            started.elapsed().as_secs_f64() * 1e3,
        );
        let meta = vec![
            ("network.name".to_owned(), self.name.clone()),
            ("network.line".to_owned(), code.clone()),
            (
                "network.position".to_owned(),
                serde_json::to_string(&self.position).map_err(|e| e.to_string())?,
            ),
            (
                WORKING_SET_KEY.to_owned(),
                serde_json::to_string(&ws.spec).map_err(|e| e.to_string())?,
            ),
        ];
        self.live.fetch_add(1, Ordering::SeqCst);
        let path = self
            .copies
            .join(format!("ws-{}-{}.ohl", self.position, random_code(16)));
        let (tx, rx) = oneshot::channel();
        let (live, user) = (self.live.clone(), user.to_owned());
        std::thread::Builder::new()
            .name("ohl-replica".into())
            .spawn(move || {
                let made = Session::write_replica(replica, &path, &user, &meta)
                    .map_err(|e| e.to_string())
                    .and_then(|_| {
                        std::fs::metadata(&path)
                            .map(|m| m.len())
                            .map_err(|e| e.to_string())
                    });
                let snapshot = made.map(|size| {
                    Arc::new(Snapshot {
                        path: path.clone(),
                        size,
                        live: live.clone(),
                    })
                });
                if snapshot.is_err() {
                    let _ = std::fs::remove_file(&path);
                    live.fetch_sub(1, Ordering::SeqCst);
                }
                let _ = tx.send(snapshot);
            })
            .map_err(|e| {
                self.live.fetch_sub(1, Ordering::SeqCst);
                e.to_string()
            })?;
        Ok(CopyWait::Making(rx))
    }

    /// The working sets on model `code` after a change of `user` (`what`)
    /// at `at` that changed `changed` (`all`: anything of the model may
    /// have changed) and touched `routes`: each worked out again where the
    /// change may touch it, and its client given the rows that change —
    /// on its own queue before the change's broadcast, so a client waiting
    /// for its answer has them first.
    #[allow(clippy::too_many_arguments)]
    fn feed_working_sets(
        &mut self,
        code: &str,
        user: &str,
        what: &str,
        at: Position,
        changed: &BTreeSet<(Kind, String)>,
        all: bool,
        names: Option<&str>,
        routes: &[String],
    ) {
        // `all`: the change does not say which objects it changed (a
        // merge, a library file): the rows that differ from what the
        // replica holds.
        let started = Instant::now();
        let Some(m) = self.models.get_mut(code) else {
            return;
        };
        // What the change reached of what they are worked out from.
        let reach = m.session.reach_taken();
        let moved = std::mem::take(&mut m.moved);
        let ids: Vec<u64> = self
            .clients
            .iter()
            .filter(|(_, c)| c.ws.as_ref().is_some_and(|w| w.spec.model == code))
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            m.parts.follow(None);
            self.open_sets_follow(code);
            return;
        }
        let followed = self.open_sets_follow(code);
        #[cfg(debug_assertions)]
        let whole_way = self.fed_whole(code, changed, all);
        // Every replica holds the settings and the library files.
        let settings = (changed.iter()).any(|(k, _)| ohl_session::working_set::kept_whole(*k));
        // Taken out while their rows are worked out (put back below), in
        // the clients' order.
        let mut sets: Vec<Fed> = Vec::new();
        let (shown, seeds) = self.shown_again(code, &ids, &moved, &reach, changed);
        // The structures whose users may show otherwise.
        let touched: BTreeSet<String> =
            (self.models.get_mut(code).expect("checked").session.look())
                .users_touched(&reach, &seeds);
        let used: Vec<(Kind, String)> = (touched.iter())
            .map(|id| (Kind::Structure, id.clone()))
            .collect();
        // (A user that went, or stands elsewhere now, is one last told.)
        let told = |ws: &Ws| {
            (ws.users.values().flatten()).any(|u| seeds.contains(&(u.kind, u.id.clone())))
        };
        for (id, (rights, again)) in ids.into_iter().zip(shown) {
            let Some(ws) = self.clients.get_mut(&id).and_then(|c| c.ws.take()) else {
                continue;
            };
            let touches = all
                || followed.contains(&id)
                || again.meets(&ws.extent)
                // (A second guard no test needs: such a set meets the change
                // by another of these too.)
                || used.iter().any(|k| ws.extent.wanted.contains(k))
                || told(&ws)
                || settings
                || ws.area
                || reach.on_any(&ws.routes)
                || routes.iter().any(|r| ws.routes.contains(r))
                || changed.iter().any(|k| ws.extent.keep.contains(k))
                || ws.near_bounds().is_some_and(|b| {
                    self.models
                        .get_mut(code)
                        .is_some_and(|m| m.session.changes_near(changed, b))
                });
            if touches {
                sets.push(Fed {
                    client: id,
                    ws,
                    by_place: rights.as_ref().is_some_and(|r| r.by_place(code)),
                    rights,
                    again,
                    rows: None,
                    users_whole: false,
                });
            } else if let Some(c) = self.clients.get_mut(&id) {
                c.ws = Some(ws);
            }
        }
        // Each kept, and only what the change reached renewed, where that
        // is sure to be all; else worked out again whole — side by side,
        // this thread waiting: what each client is sent stays in order.
        let Model { session, parts, .. } = self.models.get_mut(code).expect("checked");
        let look = session.look();
        let mut crossed: BTreeMap<u64, bool> = BTreeMap::new();
        // The routes' parts the change may reach are forgotten.
        let reached = look.touched(&reach, changed);
        parts.follow(reached.as_ref());
        for f in &mut sets {
            let perimeter = f.ws.perimeter;
            let crossed = *crossed
                .entry(perimeter.to_bits())
                .or_insert_with(|| look.crossed(&reach, perimeter));
            let kept = look.kept(
                &f.ws.spec.picks,
                &reach,
                crossed,
                reached.as_ref(),
                &mut f.ws.extent,
                &f.ws.users,
                changed,
            );
            match kept {
                // (Its picks are not those its rows were worked out for.)
                _ if followed.contains(&f.client) => f.users_whole = true,
                Ok(rows) if !all => f.rows = Some((None, rows)),
                Ok(_) if !f.by_place => {
                    let rows = look.renewed(&f.ws.sent, &mut f.ws.extent, &reach, changed);
                    f.rows = Some((None, rows));
                }
                Ok(_) => f.users_whole = true,
                Err(why) => {
                    f.users_whole = true;
                    *self.stats.rows_why.entry(why).or_default() += 1;
                }
            }
        }
        let whole = sets.iter().filter(|f| f.rows.is_none()).count();
        if whole > 0 {
            // Sets of whole routes are put together by route, each route
            // worked out once however many hold it, and again only after a
            // change that may reach it.
            let mut routes: BTreeSet<String> = BTreeSet::new();
            let mut perimeters: Vec<f64> = Vec::new();
            for f in sets.iter().filter(|f| f.rows.is_none()) {
                let of: Option<Vec<String>> = (f.ws.spec.picks.iter())
                    .map(|p| match p {
                        Pick::Route { route } => Some(route.clone()),
                        _ => None,
                    })
                    .collect();
                routes.extend(of.into_iter().flatten());
                if !perimeters.contains(&f.ws.perimeter) {
                    perimeters.push(f.ws.perimeter);
                }
            }
            let (missing, perimeters) = parts.missing(&routes, &perimeters);
            keep(&mut self.stats.rows_routes, missing.len() as f64);
            let mut made: Vec<(String, Option<RoutePart>)> =
                missing.into_iter().map(|r| (r, None)).collect();
            let few = made.len() < 4;
            side_by_side(&mut made, |(r, part)| {
                *part = look.route_part(r, &perimeters, few);
            });
            for (r, p) in made {
                if let Some(p) = p {
                    parts.keep(r, p);
                }
            }
            let whole: Vec<(&[Pick], f64)> = (sets.iter())
                .filter(|f| f.rows.is_none())
                .map(|f| (f.ws.spec.picks.as_slice(), f.ws.perimeter))
                .collect();
            look.near_reads(parts, &whole);
            let parts = &*parts;
            let hashes = if all { look.hashes() } else { HashMap::new() };
            side_by_side(&mut sets, |f| {
                if f.rows.is_some() {
                    return;
                }
                let (picks, perimeter) = (&f.ws.spec.picks, f.ws.perimeter);
                let (new, users) = look.of_parts(picks, perimeter, parts).unwrap_or_else(|| {
                    let e = look.extent_within(picks, perimeter);
                    let users = look.extent_users(&e);
                    (e, users)
                });
                let rows = if all {
                    look.rows_held(&f.ws.sent, &new, users, &|k| hashes.get(k).copied())
                } else {
                    look.rows_between(&f.ws.extent, &f.ws.users, &new, users, changed)
                };
                f.rows = Some((Some(new), rows));
            });
        }
        keep(&mut self.stats.rows_sets, sets.len() as f64);
        keep(&mut self.stats.rows_whole, whole as f64);
        let mut out = Vec::new();
        let mut said: Vec<(u64, String)> = Vec::new();
        // The sets that hold other objects than before.
        let mut others: BTreeSet<u64> = BTreeSet::new();
        for f in sets {
            let Fed {
                client: id,
                mut ws,
                rows,
                users_whole,
                by_place,
                rights,
                again,
            } = f;
            let (mut new, mut rows) = rows.expect("worked out above");
            // (Given always by `rows_held`: sent only when it changed.)
            if (rows.wanted.as_ref()).is_some_and(|w| w.iter().eq(ws.extent.wanted.iter())) {
                rows.wanted = None;
            }
            // Phase 7: only what its user may see (what came into its
            // extent that the user may not see is left out of the replica).
            let mut notes: Vec<String> = Vec::new();
            if !users_whole {
                // The users of its structures the change may show
                // otherwise; every structure's where the user's rights are
                // on a part of a route or a region.
                let look = self.models.get_mut(code).expect("checked").session.look();
                let now = if by_place {
                    look.extent_users(&ws.extent)
                } else {
                    look.users_at(&ws.extent, &touched)
                };
                let now = match &rights {
                    Some(r) => self.filter_users(r, code, now),
                    None => now,
                };
                if by_place {
                    rows.users = Some(now);
                } else if touched.iter().any(|s| now.get(s) != ws.users.get(s)) {
                    let mut users = ws.users.clone();
                    users.retain(|s, _| !touched.contains(s));
                    users.extend(now);
                    rows.users = Some(users);
                }
            }
            if let Some(rights) = &rights {
                // (Its users filtered above already.)
                let filtered = if users_whole { None } else { rows.users.take() };
                let extent = new.as_ref().unwrap_or(&ws.extent);
                let mut hidden =
                    self.filter_rows(rights, code, &mut rows, &ws.sent, extent, &again);
                if !users_whole {
                    rows.users = filtered;
                }
                if hidden.near > 0 && ws.perimeter > 0.0 {
                    // Its user no longer sees all that the perimeter takes
                    // in: left out whole, as for one joining now.
                    notes.push(format!(
                        "NOT ON THE SAFE SIDE: your working set has no perimeter any more\n{}",
                        near_text(hidden.near)
                    ));
                    ws.perimeter = 0.0;
                    let session = &mut self.models.get_mut(code).expect("checked").session;
                    let extent = session.extent_within(&ws.spec.picks, 0.0);
                    rows = session.rows_against(&ws.sent, &extent);
                    if (rows.wanted.iter().flatten()).eq(ws.extent.wanted.iter()) {
                        rows.wanted = None;
                    }
                    hidden =
                        self.filter_rows(rights, code, &mut rows, &ws.sent, &extent, &Again::All);
                    new = Some(extent);
                }
                if hidden.taken > 0 {
                    notes.push(taken_note(hidden.taken));
                }
                keep(&mut self.stats.rows_taken, hidden.taken as f64);
                keep(&mut self.stats.rows_given, hidden.given as f64);
                if hidden.left_out + hidden.taken + hidden.given > 0 {
                    log(&format!(
                        "client {id}: {} objects left out of its working set's rows, {} taken \
                         back (no access), {} given (access now)",
                        hidden.left_out, hidden.taken, hidden.given
                    ));
                }
                ws.rights = rights.clone();
            }
            if rows.users.as_ref() == Some(&ws.users) {
                rows.users = None;
            }
            if let Some(u) = &rows.users {
                ws.users = u.clone();
            }
            if !rows.deletes.is_empty()
                || (rows.puts.iter()).any(|p| !ws.sent.contains_key(&(p.kind, p.id.clone())))
                || (new.as_ref()).is_some_and(|e| e.keep != ws.extent.keep)
            {
                others.insert(id);
            }
            ws.note_sent(&rows);
            if let Some(new) = new {
                ws.extent = new;
                ws.note_routes();
            }
            if let Some(c) = self.clients.get_mut(&id) {
                c.ws = Some(ws);
            }
            if !rows.is_empty() || followed.contains(&id) {
                out.push((id, rows));
            }
            said.extend(notes.into_iter().map(|text| (id, text)));
        }
        #[cfg(debug_assertions)]
        self.check_fed(code, what, whole_way, &out);
        // (Its rows, then what is to be said of them.)
        for (id, rows) in out {
            let what = self
                .client_rights(id)
                .map(|r| self.change_words(&r, code, what, names))
                .unwrap_or_default();
            self.push(
                id,
                Some(Update::Seen(at)),
                None,
                Some(ServerMsg::Rows(Box::new(RowsMsg {
                    model: code.to_owned(),
                    at,
                    user: Some(user.to_owned()),
                    what: Some(what.to_owned()),
                    rows,
                    spec: (followed.contains(&id))
                        .then(|| self.clients.get(&id)?.ws.as_ref().map(|w| w.spec.clone()))
                        .flatten(),
                }))),
            );
        }
        for (id, text) in said {
            self.push(id, None, None, Some(ServerMsg::Notice { text }));
        }
        let parameters = all
            || (changed.iter()).any(|(k, _)| matches!(k, Kind::Route | Kind::Meta | Kind::Library));
        self.renew_left_out(code, parameters, &others, &moved.routes);
        keep(
            &mut self.stats.rows_ms,
            started.elapsed().as_secs_f64() * 1e3,
        );
    }

    /// The rights of each of `ids` (clients with a working set on model
    /// `code`), and which objects they are to be asked about again after a
    /// change that placed `moved` otherwise, by `reach` and `changed`: the
    /// objects changed, those placed otherwise (elsewhere only for rights
    /// that go by place), those that came to or left a part of a route the
    /// user has rights on — with all that is drawn by them. Then the
    /// objects whose users may show otherwise to the others.
    #[allow(clippy::type_complexity)]
    fn shown_again(
        &mut self,
        code: &str,
        ids: &[u64],
        moved: &nr::Moved,
        reach: &ohl_session::places::Reach,
        changed: &BTreeSet<(Kind, String)>,
    ) -> (
        Vec<(Option<Arc<UserRights>>, Again)>,
        BTreeSet<(Kind, String)>,
    ) {
        let rights: Vec<Option<Arc<UserRights>>> =
            ids.iter().map(|id| self.client_rights(*id)).collect();
        let mut seeds: BTreeSet<(Kind, String)> = changed.clone();
        seeds.extend(reach.changed().iter().chain(&moved.routes).cloned());
        let look = self.models.get_mut(code).expect("checked").session.look();
        let shown = |objects: BTreeSet<(Kind, String)>| {
            let objects = look.drawn_by(objects);
            let structures = (look.users_touched(reach, &objects).into_iter())
                .map(|id| (Kind::Structure, id))
                .collect();
            Again::These(Arc::new(Shown {
                objects,
                structures,
            }))
        };
        let mut by_routes: Option<Again> = None;
        let mut by_bounds: Option<Again> = None;
        // (With those within other bounds only: a second guard no test needs,
        // what the change named draws them already.)
        let placed =
            || -> BTreeSet<(Kind, String)> { seeds.iter().chain(&moved.bounds).cloned().collect() };
        let all = (ids.iter().zip(rights))
            .map(|(id, rights)| {
                let Some(r) = &rights else {
                    return (rights, Again::Nothing);
                };
                if r.sees_everything() || r.sees_whole_line(code) {
                    return (rights, Again::Nothing);
                }
                if !reach.names_all() {
                    return (rights, Again::All);
                }
                let ws = self.clients.get(id).and_then(|c| c.ws.as_ref());
                let again = match ws.and_then(|w| r.parts_moved(&w.rights)) {
                    Some(parts) if !parts.is_empty() => {
                        let mut objects = placed();
                        objects.extend(parts);
                        shown(objects)
                    }
                    Some(_) if r.by_place(code) => {
                        by_bounds.get_or_insert_with(|| shown(placed())).clone()
                    }
                    Some(_) => (by_routes.get_or_insert_with(|| shown(seeds.clone()))).clone(),
                    None => Again::All,
                };
                (rights, again)
            })
            .collect();
        (all, seeds)
    }

    /// Debug builds and tests: what a change gives every working set on
    /// model `code`, touched by it or not, worked out whole with every
    /// object looked at (no index by place): its extent, the users of its
    /// structures its user may see, and the rows it is to be sent. Asked
    /// before the sets are fed ([`Self::check_fed`] after).
    #[cfg(debug_assertions)]
    fn fed_whole(
        &mut self,
        code: &str,
        changed: &BTreeSet<(Kind, String)>,
        all: bool,
    ) -> BTreeMap<u64, FedWhole> {
        let ids: Vec<u64> = self
            .clients
            .iter()
            .filter(|(_, c)| c.ws.as_ref().is_some_and(|w| w.spec.model == code))
            .map(|(id, _)| *id)
            .collect();
        let mut out = BTreeMap::new();
        for id in ids {
            let Some(ws) = self.clients.get_mut(&id).and_then(|c| c.ws.take()) else {
                continue;
            };
            let session = &mut self.models.get_mut(code).expect("checked").session;
            session.set_whole_scan(true);
            let mut extent = session.extent_within(&ws.spec.picks, ws.perimeter);
            session.set_whole_scan(false);
            let rights = self.client_rights(id);
            let sees = |host: &mut Self, k: &(Kind, String)| {
                (rights.as_ref()).is_none_or(|r| host.visible(r, code, k.0, &k.1))
            };
            // A perimeter not all seen: none.
            let mut perimeter = ws.perimeter;
            if perimeter > 0.0 && !extent.near.iter().all(|k| sees(self, k)) {
                perimeter = 0.0;
                let session = &mut self.models.get_mut(code).expect("checked").session;
                session.set_whole_scan(true);
                extent = session.extent_within(&ws.spec.picks, 0.0);
                session.set_whole_scan(false);
            }
            // Each object asked about, whatever the change named.
            let seen: BTreeSet<(Kind, String)> = (extent.keep.iter())
                .filter(|k| sees(self, k))
                .cloned()
                .collect();
            let session = &mut self.models.get_mut(code).expect("checked").session;
            session.set_whole_scan(true);
            let users = session.extent_users(&extent);
            session.set_whole_scan(false);
            let named = !all && perimeter == ws.perimeter;
            let hashes = session.hashes_of(&seen);
            let puts: Vec<&(Kind, String)> = (seen.iter())
                .filter(|k| match ws.sent.get(*k) {
                    None => true,
                    Some(_) if named => changed.contains(k),
                    Some(had) => hashes.get(*k) != Some(had),
                })
                .collect();
            let flips = |k: &&(Kind, String)| seen.contains(*k) != ws.sent.contains_key(*k);
            let rows = ohl_session::working_set::Rows {
                puts: session.look().rows_of(puts),
                deletes: (ws.sent.keys())
                    .filter(|k| !seen.contains(*k))
                    .cloned()
                    .collect(),
                wanted: (extent.wanted != ws.extent.wanted
                    || extent.wanted.iter().any(|k| flips(&k)))
                .then(|| extent.wanted.intersection(&seen).cloned().collect()),
                users: None,
            };
            let users = match &rights {
                Some(r) => self.filter_users(r, code, users),
                None => users,
            };
            let mut rows = ohl_session::working_set::Rows {
                users: (users != ws.users).then(|| users.clone()),
                ..rows
            };
            if let (Some(r), Some(m)) = (&rights, self.models.get_mut(code)) {
                let look = m.session.look();
                nr::rows_seen(r, code, (&look, &m.places), &extent, &ws.sent, &mut rows);
            }
            out.insert(
                id,
                FedWhole {
                    extent,
                    perimeter,
                    users,
                    rows,
                },
            );
            if let Some(c) = self.clients.get_mut(&id) {
                c.ws = Some(ws);
            }
        }
        out
    }

    /// Debug builds and tests: every working set on model `code` after
    /// `what`, and the rows it is sent (`out`), are those of
    /// [`Self::fed_whole`].
    #[cfg(debug_assertions)]
    fn check_fed(
        &mut self,
        code: &str,
        what: &str,
        whole: BTreeMap<u64, FedWhole>,
        out: &[(u64, ohl_session::working_set::Rows)],
    ) {
        // The places the rights are decided on, too.
        let m = self.models.get_mut(code).expect("checked");
        let places = Places::of_session(&mut m.session);
        let old = m.places.differences(&places);
        assert!(
            old.is_empty(),
            "after {what}: the places kept for the rights are not those of the model: {old:#?}"
        );
        // And the routes' parts kept.
        let Model { session, parts, .. } = self.models.get_mut(code).expect("checked");
        let (_, perimeters) = parts.missing(&BTreeSet::new(), &[]);
        let look = session.look();
        for (r, p) in parts.iter() {
            assert_eq!(
                Some(p),
                look.route_part(r, &perimeters, false).as_ref(),
                "after {what}: what route {r} brings to a working set, as kept, is old"
            );
        }
        for (id, mut whole) in whole {
            let Some(ws) = self.clients.get(&id).and_then(|c| c.ws.as_ref()) else {
                continue;
            };
            // (The notes: what was said when it joined, not the set.)
            whole.extent.summary.notes = ws.extent.summary.notes.clone();
            let said = format!(
                "client {id}'s working set {:?} within {} m after {what}",
                ws.spec.picks, ws.perimeter
            );
            assert!(
                ws.extent == whole.extent,
                "{said}: not the one worked out whole ({:?} too many, {:?} too few):\n{:?}\n{:?}",
                (ws.extent.keep)
                    .difference(&whole.extent.keep)
                    .collect::<Vec<_>>(),
                (whole.extent.keep)
                    .difference(&ws.extent.keep)
                    .collect::<Vec<_>>(),
                ws.extent.summary,
                whole.extent.summary,
            );
            assert!(
                ws.users == whole.users,
                "{said}: the users of its structures are not those worked out whole"
            );
            assert_eq!(ws.perimeter, whole.perimeter, "{said}: the perimeter");
            let none = ohl_session::working_set::Rows::default();
            let rows = (out.iter())
                .find(|(c, _)| *c == id)
                .map_or(&none, |(_, r)| r);
            assert!(
                *rows == whole.rows,
                "{said}: the rows sent are not those worked out whole:\n{rows:?}\n{:?}",
                whole.rows
            );
        }
    }

    /// A question of client `client` about working sets (phase 6); its
    /// answer on the client's own queue.
    fn net_ask(&mut self, client: u64, user: &str, ask: NetAsk) -> Result<(), String> {
        // A client let go (its rights changed) asks no more.
        let rights = self
            .client_rights(client)
            .ok_or("not joined (let go): join again")?;
        let msg = match ask {
            NetAsk::Pick { id, model, picks } => {
                if picks.len() > MAX_PICKS {
                    return Err(format!(
                        "{} picks: a working set has at most {MAX_PICKS}",
                        picks.len()
                    ));
                }
                let spec = WorkingSetSpec {
                    name: String::new(),
                    model: model.clone(),
                    picks,
                };
                let result = match self.seen_line(&rights, &model) {
                    Ok(_) => (self.extent_for(&rights, &spec))
                        .map(|(e, _)| e.summary)
                        .map_err(|(why, _)| why),
                    Err(e) => Err(self.sanitise(&rights, &e)),
                };
                ServerMsg::Extent { id, model, result }
            }
            NetAsk::RouteDetail { model, route } => {
                let result = if self.visible(&rights, &model, Kind::Route, &route) {
                    match self.seen_line(&rights, &model) {
                        Ok(m) => m.session.route_detail(&route).map_err(|e| e.to_string()),
                        Err(e) => Err(e),
                    }
                } else {
                    Err(format!("no route {route} you may see on line {model}"))
                };
                // A route's structures and alignments: those it may see.
                let result = result.map(|mut d| {
                    d.structures
                        .retain(|x| self.visible(&rights, &model, Kind::Structure, &x.id));
                    d.alignments
                        .retain(|x| self.visible(&rights, &model, Kind::Alignment, &x.id));
                    d
                });
                let result = result.map_err(|e| self.sanitise(&rights, &e));
                ServerMsg::RouteDetail { model, result }
            }
            NetAsk::RouteBranches { model } => {
                let result = match self.seen_line(&rights, &model) {
                    Ok(m) => nr::route_branch_rows(&rights, &model, &m.session, &m.places),
                    Err(e) => Err(e),
                };
                let result = result.and_then(|mut rows| {
                    rows.extend(self.set_branch_rows(&rights, &model)?);
                    Ok(rows)
                });
                let result = result.map_err(|e| self.sanitise(&rights, &e));
                ServerMsg::RouteBranches {
                    model,
                    result,
                    working_sets: true,
                }
            }
            NetAsk::BranchOverlay { model, branch } => {
                return self.overlay_asked(client, user, &rights, model, branch);
            }
            NetAsk::OnBranch { id, model, ask } => {
                return self.on_branch(client, user, id, &model, ask);
            }
            NetAsk::Set { spec } => {
                let started = Instant::now();
                {
                    let c = self.clients.get(&client).ok_or("not joined")?;
                    let ws =
                        c.ws.as_ref()
                            .ok_or("join with a working set first: this connection holds none")?;
                    if spec.model != ws.spec.model {
                        return Err(format!(
                            "a working set is on one line: this one is on {}; open {} on its own",
                            ws.spec.model, spec.model
                        ));
                    }
                }
                let (new, (perimeter, without)) = match self.extent_for(&rights, &spec) {
                    Ok(e) => e,
                    Err((why, hidden)) => {
                        if hidden {
                            let on = format!("working set on line {}", spec.model);
                            self.audit_refused(user, &on, &why);
                        }
                        return Err(why);
                    }
                };
                let (old_extent, old_users, sent) = {
                    let ws = self.clients[&client].ws.as_ref().expect("checked");
                    (ws.extent.clone(), ws.users.clone(), ws.sent.clone())
                };
                let mut rows = self
                    .models
                    .get_mut(&spec.model)
                    .expect("checked")
                    .session
                    .rows_for(&old_extent, &old_users, &new, &BTreeSet::new());
                let model = &spec.model;
                self.filter_rows(&rights, model, &mut rows, &sent, &new, &Again::Nothing);
                if rows.users.as_ref() == Some(&old_users) {
                    rows.users = None;
                }
                let ws = self
                    .clients
                    .get_mut(&client)
                    .and_then(|c| c.ws.as_mut())
                    .ok_or("not joined")?;
                if let Some(u) = &rows.users {
                    ws.users = u.clone();
                }
                ws.note_sent(&rows);
                ws.extent = new;
                ws.perimeter = perimeter;
                let none_now = without == 0 && ws.without > 0;
                ws.without = without;
                ws.rights = rights.clone();
                ws.spec = spec.clone();
                ws.note_routes();
                self.tell_left_out(client);
                if none_now {
                    let text = ON_NO_OTHER_ROUTE.to_owned();
                    self.push(client, None, None, Some(ServerMsg::Notice { text }));
                }
                keep(
                    &mut self.stats.replica_ms,
                    started.elapsed().as_secs_f64() * 1e3,
                );
                ServerMsg::Rows(Box::new(RowsMsg {
                    model: spec.model.clone(),
                    at: self.position,
                    user: None,
                    what: Some(format!(
                        "the working set: {}",
                        spec.picks
                            .iter()
                            .map(|p| p.describe())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                    rows,
                    spec: Some(spec),
                }))
            }
            NetAsk::Hold { objects } => {
                let started = Instant::now();
                let (model, extent) = {
                    let c = self.clients.get(&client).ok_or("not joined")?;
                    let ws =
                        c.ws.as_ref()
                            .ok_or("join with a working set first: this connection holds none")?;
                    (ws.spec.model.clone(), ws.extent.clone())
                };
                let held: BTreeMap<(Kind, String), u64> =
                    objects.into_iter().map(|(k, id, h)| ((k, id), h)).collect();
                let mut rows = self
                    .models
                    .get_mut(&model)
                    .ok_or_else(|| format!("the network has no line {model}"))?
                    .session
                    .rows_against(&held, &extent);
                // What it holds, as it says: deletes only of those, and of
                // what its user may not see any more.
                self.filter_rows(&rights, &model, &mut rows, &held, &extent, &Again::All);
                let ws = self
                    .clients
                    .get_mut(&client)
                    .and_then(|c| c.ws.as_mut())
                    .ok_or("not joined")?;
                ws.sent = held;
                ws.note_sent(&rows);
                ws.rights = rights.clone();
                keep(
                    &mut self.stats.replica_ms,
                    started.elapsed().as_secs_f64() * 1e3,
                );
                ServerMsg::Rows(Box::new(RowsMsg {
                    model: ws.spec.model.clone(),
                    at: self.position,
                    user: None,
                    what: None,
                    rows,
                    spec: Some(ws.spec.clone()),
                }))
            }
            NetAsk::Save { spec } => {
                check_picks(&spec)?;
                let saved = self.net.working_sets(user).map_err(|e| e.to_string())?;
                if saved.len() >= MAX_SAVED_SETS
                    && !saved.iter().any(|w| w.spec.name.trim() == spec.name.trim())
                {
                    return Err(format!(
                        "{user} keeps {MAX_SAVED_SETS} working sets already: delete one first"
                    ));
                }
                let extent = {
                    let m = self.seen_line(&rights, &spec.model)?;
                    m.session
                        .pick_extent(&spec.picks)
                        .map_err(|e| e.to_string())
                };
                let extent = extent.map_err(|e| self.sanitise(&rights, &e))?;
                self.check_extent(&rights, &spec.model, &extent)?;
                let routes: Vec<String> = extent
                    .summary
                    .routes
                    .iter()
                    .map(|r| r.route.clone())
                    .collect();
                self.net
                    .save_working_set(user, &spec, &routes)
                    .map_err(|e| e.to_string())?;
                self.saved_sets(user)?
            }
            NetAsk::Delete { name } => {
                self.net
                    .delete_working_set(user, &name)
                    .map_err(|e| e.to_string())?;
                self.saved_sets(user)?
            }
            NetAsk::List => self.saved_sets(user)?,
            NetAsk::MyRights => self.my_rights(user, &rights),
            NetAsk::Check {
                id,
                working_set,
                check,
            } => {
                let r = self.scoped_check(client, &rights, id, working_set, check);
                match r {
                    Ok(m) => m,
                    Err(e) => ServerMsg::CheckResult {
                        id,
                        result: Err(self.sanitise(&rights, &e)),
                    },
                }
            }
            NetAsk::Export {
                id,
                working_set,
                reach,
            } => {
                if self
                    .clients
                    .get(&client)
                    .is_some_and(|c| c.see_as.is_some())
                {
                    return Err("seeing as another user: nothing is exported so".into());
                }
                // Phase 13: no name a client gave in a path.
                crate::keep_private_dir(&self.copies)?;
                let path = self.copies.join(format!("offline-{}.ohl", random_code(16)));
                let result = self.client_export_here(user, &rights, working_set, reach, &path);
                ServerMsg::WorkingSetExported {
                    id,
                    result: result.map_err(|e| self.sanitise(&rights, &e)),
                }
            }
            NetAsk::Import { id, bundle, branch } => {
                if self
                    .clients
                    .get(&client)
                    .is_some_and(|c| c.see_as.is_some())
                {
                    return Err("seeing as another user: nothing is changed so".into());
                }
                let result = self
                    .offline_import(user, &rights, *bundle, branch)
                    .map(Box::new);
                ServerMsg::BundleImported {
                    id,
                    result: result.map_err(|e| self.sanitise(&rights, &e)),
                }
            }
            NetAsk::Branches { id, name, file } => {
                if self
                    .clients
                    .get(&client)
                    .is_some_and(|c| c.see_as.is_some())
                {
                    return Err("seeing as another user: nothing is changed so".into());
                }
                // Phase 13: no name a client gave in a path.
                crate::keep_private_dir(&self.copies)?;
                let path = self.copies.join(format!("back-{}.ohl", random_code(16)));
                let result = crate::base64::decode(&file)
                    .map_err(|e| format!("the file: {e}"))
                    .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                    .and_then(|()| self.import_branches(user, &rights, &path, &name))
                    .map(Box::new);
                offline::remove_project(&path);
                ServerMsg::BranchesImported {
                    id,
                    result: result.map_err(|e| self.sanitise(&rights, &e)),
                }
            }
        };
        let at = self.position;
        let seen = matches!(msg, ServerMsg::Rows(_)).then_some(Update::Seen(at));
        let rows = seen.is_some();
        self.push(client, seen, None, Some(msg));
        // Its working set another one, or taken up again.
        if rows
            && let Some(code) = (self.clients.get(&client))
                .and_then(|c| c.ws.as_ref())
                .map(|w| w.spec.model.clone())
        {
            self.tell_out_of_date(&code, Some(client));
        }
        Ok(())
    }

    /// The user's own rights (OHL-Design's Roles page on a network): their
    /// assignments and groups. A deny of a role that holds *see* (or of
    /// everything) is on something they may not see: counted, not
    /// described (its scope would name it).
    fn my_rights(&self, user: &str, rights: &UserRights) -> ServerMsg {
        let d = &self.rights;
        let mut assignments = Vec::new();
        let mut hidden_denies = 0;
        for a in d.assignments_of(user) {
            let hides = a.deny
                && a.role.as_ref().is_none_or(|r| {
                    d.roles
                        .get(r)
                        .is_none_or(|(p, _)| p.contains(Permission::See))
                });
            if hides {
                hidden_denies += 1;
            } else {
                let reviews = a.role.as_ref().is_none_or(|r| {
                    d.roles
                        .get(r)
                        .is_some_and(|(p, _)| p.contains(Permission::Review))
                });
                let mut text = a.describe();
                if let Some(w) = ohl_session::rights::approves_on_branches(a, reviews) {
                    text.push_str(&format!(" ({w})"));
                }
                assignments.push(text);
            }
        }
        ServerMsg::MyRights(Box::new(crate::MyRights {
            user: user.to_owned(),
            groups: d.groups_of(user).into_iter().map(str::to_owned).collect(),
            network_admin: rights.allows(Permission::ManageRights, &Target::Network),
            active: d.users.get(user).copied().unwrap_or(false),
            assignments,
            hidden_denies,
        }))
    }

    fn saved_sets(&self, user: &str) -> Result<ServerMsg, String> {
        Ok(ServerMsg::WorkingSets {
            sets: self
                .net
                .working_sets(user)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|w| SavedSet {
                    spec: w.spec,
                    routes: w.routes,
                    time: w.time,
                })
                .collect(),
        })
    }

    /// An edit a client asks for. An approval of a branch over routes says
    /// which state of it was looked at: it comes with
    /// [`crate::ClientMsg::OnBranch`] only.
    fn request(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        op: Op,
        line: String,
        model: Option<String>,
    ) -> Result<(), String> {
        if matches!(op, Op::DecideRouteApproval { .. }) {
            let why = "an approval names the state of the branch looked at: approve it on the \
                       Routes page of OHL-Design (this program is older than the server)";
            self.audit_refused(user, &op.describe(), why);
            return Err(format!("refused: {why}"));
        }
        self.request_op(client, user, id, op, line, model)
    }

    /// [`NetHost::request`], its form accepted.
    fn request_op(
        &mut self,
        client: u64,
        user: &str,
        id: u64,
        op: Op,
        line: String,
        model: Option<String>,
    ) -> Result<(), String> {
        // A client let go (its rights changed) asks no more.
        let Some(c) = self.clients.get(&client) else {
            return Err("not joined (let go): join again".into());
        };
        if c.see_as.is_some() {
            return Err(
                "seeing as another user: nothing is changed so (join as yourself to edit)".into(),
            );
        }
        let model = model
            .or_else(|| c.model.clone())
            .ok_or("name the line (model) of the network the edit is on")?;
        // What is told of a line, only to who sees something of it.
        let rights = self.rights_of(user);
        if let Err(why) = self.line_seen(&rights, &model) {
            self.audit_refused(user, &format!("{model}/{line}: {}", op.describe()), &why);
            return Err(why);
        }
        let c = self.clients.get(&client).ok_or("not joined")?;
        // 2026-12-08: read-only while the user's plugins do not match the
        // line's set; an edit naming a plugin outside it waits for an
        // admin.
        if let Some(m) = self.models.get(&model) {
            let mismatches = m.plugins.check(&c.plugins);
            if !mismatches.is_empty() {
                return Err(crate::plugin_gate::read_only_text(&mismatches));
            }
            if let Some(why) = crate::plugin_gate::outside_set(&op, &m.plugins) {
                return Err(why);
            }
        }
        // Phase 9: Update library pins planned here and carried out as the
        // server plans it; its carried-out form is never a client's.
        let op = match op {
            Op::LibraryPins { .. } => {
                return Err(
                    "refused: library pins move by Update library pins (the server plans it)"
                        .into(),
                );
            }
            Op::UpdateLibraryPins {
                kinds,
                release,
                route,
            } => self
                .plan_library_pins(
                    &rights,
                    &model,
                    &line,
                    &kinds,
                    release.as_deref(),
                    route.as_deref(),
                )
                .map_err(|e| self.sanitise(&rights, &e))?,
            op => op,
        };
        // The session asks the reviewers' roles: worked out for those who
        // have not joined since the rights were read.
        if let Op::SubmitReview { reviewers, .. } | Op::SubmitRouteBranch { reviewers, .. } = &op {
            for r in reviewers {
                if self.rights.active(r) {
                    self.rights_of(r);
                }
            }
        }
        self.apply(Some((client, id)), user, &model, &line, op)
            .map_err(|e| self.sanitise(&rights, &e))
    }

    /// Phase 9: Update library pins of model `code`, planned on its main
    /// branch and checked by the rights (each file's edit, a built line's
    /// review): the operation the server then carries out.
    fn plan_library_pins(
        &mut self,
        rights: &UserRights,
        code: &str,
        line: &str,
        kinds: &[String],
        release: Option<&str>,
        route: Option<&str>,
    ) -> Result<Op, String> {
        if line != ohl_session::versions::MAIN {
            return Err("refused: library pins are of the main branch".into());
        }
        // A route they may not see: as one that is not there.
        if let Some(r) = route
            && !rights.sees_everything()
            && !self.route_seen(rights, code, r)
        {
            let on = admin_routes::brief(&format!("{code}/{r}: library pins"));
            self.audit_refused(rights.user(), &on, HIDDEN_REFUSAL);
            return Err(format!("refused: {HIDDEN_REFUSAL}"));
        }
        let planning = Instant::now();
        let m = self
            .models
            .get_mut(code)
            .ok_or_else(|| format!("the network has no line {code}"))?;
        let kinds = (!kinds.is_empty()).then_some(kinds);
        let plan = match route {
            Some(r) => ohl_store_pg::library::plan_route_pins(
                &self.net,
                &mut m.session,
                code,
                r,
                kinds,
                release,
            ),
            None => {
                ohl_store_pg::library::plan_pins(&self.net, &mut m.session, code, kinds, release)
            }
        }
        .map_err(|e| e.to_string())?;
        self.library_pins_op(rights, &plan, planning)
    }

    /// Why `rights` may not carry out `plan` (`None`: they may): the
    /// library files and entries it changes; C2: a built route's pins move
    /// only by whoever may review it whole (C3's question 16: a route's own
    /// pins, that route's).
    fn pins_refusal(
        &self,
        rights: &UserRights,
        plan: &ohl_store_pg::library::PinPlan,
    ) -> Option<String> {
        let code = plan.line.as_str();
        let route = plan.route.as_deref();
        if let Err(why) = ohl_store_pg::library::check_pin_rights(rights, plan) {
            return Some(why);
        }
        self.rights
            .guarded_routes(code)
            .into_iter()
            .filter(|(r, _)| route.is_none_or(|x| x == &r[..]))
            .find(|(r, st)| {
                st.built
                    && !rights.allows(
                        Permission::Review,
                        &Target::Route {
                            line: code,
                            route: r,
                        },
                    )
            })
            .map(|(r, _)| {
                format!(
                    "route {r} is built: its pins move only by whoever may review the route whole"
                )
            })
    }

    /// `plan` (since `planning`) as the operation the server carries out,
    /// checked by the rights; a refusal in the audit.
    fn library_pins_op(
        &mut self,
        rights: &UserRights,
        plan: &ohl_store_pg::library::PinPlan,
        planning: Instant,
    ) -> Result<Op, String> {
        if let Some(why) = self.pins_refusal(rights, plan) {
            let on = match &plan.route {
                Some(r) => format!("{}/{r}: library pins", plan.line),
                None => format!("{}: library pins", plan.line),
            };
            self.audit_refused(rights.user(), &on, &why);
            return Err(format!(
                "refused: {}",
                self.known_refusal(rights, plan, why)
            ));
        }
        keep(
            &mut self.stats.pins_plan_ms,
            planning.elapsed().as_secs_f64() * 1e3,
        );
        if !plan.moves() {
            let known =
                (self.known(rights, plan.clone())).map_err(|e| self.admin_failed(rights, e))?;
            return Err(format!("nothing to update: {}", known.describe()));
        }
        Ok(Op::LibraryPins {
            pins: plan.pins(),
            changes: plan.changes(),
            stale: plan.stale(),
            note: plan.note(),
            route: plan.route.clone(),
            entries: plan.entries.clone(),
        })
    }

    /// Applies `op` of `user` on project line `line` of model `code` as one
    /// transaction with what the stream needs, then broadcasts it. Phase
    /// 7: decided by the rights — the operation's rule before it runs,
    /// every object it changed after (in the same unit: refused, nothing
    /// stays).
    fn apply(
        &mut self,
        answers: Option<(u64, u64)>,
        user: &str,
        code: &str,
        line: &str,
        op: Op,
    ) -> Result<(), String> {
        let started = Instant::now();
        let before = self.position;
        if !self.models.contains_key(code) {
            return Err(format!("the network has no line {code}"));
        }
        // O17, R5: a branch over routes merged on main, brought in on
        // itself, whichever line it is asked from.
        // A review is merged into its target, whichever line it is asked
        // from: decided and followed as a change of that.
        let target = match &op {
            Op::MergeReview { id, .. } => {
                let session = &self.models[code].session;
                (session.review(*id).ok())
                    .map(|r| r.target)
                    .filter(|t| session.is_line(t))
            }
            _ => None,
        };
        let line_owned = target.unwrap_or_else(|| nr::line_of(&op, line).to_owned());
        let line = line_owned.as_str();
        let rights = self.rights_of(user);
        let checking = Instant::now();
        // Phase 11: the rule considering branches over a working set.
        let (need, member) = nr::need_on(&op, line, &self.models[code].session);
        let early = member
            .as_ref()
            .map_or(Ok(()), |m| match m {
                // O17, R5: by the rights on the branch over routes.
                nr::Member::RouteBranch(name) => nr::check_route_branch(
                    &rights,
                    code,
                    &self.models[code].session,
                    &self.models[code].places,
                    name,
                    &nr::BranchAct::Work,
                ),
                m => nr::check_member(&self.rights, &self.models[code].session, m, user),
            })
            .and_then(|()| {
                let m = &self.models[code];
                nr::check_need_with(&rights, code, &op, &m.session, &m.places, need.clone())
            })
            .and_then(|()| match (&need, &op) {
                (nr::Need::WorkingSet, Op::CreateWorkingSetBranch { routes, .. }) => {
                    nr::check_working_set(&rights, code, routes, &self.models[code].places)
                }
                _ => Ok(()),
            })
            .and_then(|()| {
                nr::check_library_need(&self.lib, user, code, line, &op, &self.models[code].session)
            });
        if let Err(why) = early {
            self.audit_refused(user, &format!("{code}/{line}: {}", op.describe()), &why);
            return Err(format!("refused: {why}"));
        }
        // Soft locks, once the rights let the command be asked: others'
        // objects are refused (admins pass; the server's own steps too).
        if answers.is_some() && self.common.others_hold(user, code) {
            let session = &self.models[code].session;
            if session.role(user).map_err(|e| e.to_string())? != Some(Role::Admin) {
                let targets = crate::server::targets(session, user, &op, line)?;
                self.common.locked(user, code, line, targets)?;
            }
        }
        // O17, R5: a merge of a branch over routes changes a built or
        // protected route on main without its route admin only where the
        // route's part was approved by somebody else who may approve it now.
        // Nobody merges a part rejected as it is now.
        let approved: BTreeSet<String> = match &op {
            Op::MergeRouteBranch { name, routes, .. } => {
                let group = routes.as_ref().map(|r| r.iter().cloned().collect());
                let may = match self.rejected_there(&rights, code, name, group.as_ref()) {
                    Ok(None) => self.approved_now(code, name, user),
                    Ok(Some(why)) | Err(why) => Err(why),
                };
                match may {
                    Ok(a) => a,
                    Err(why) => {
                        self.audit_refused(
                            user,
                            &format!("{code}/{line}: {}", op.describe()),
                            &why,
                        );
                        return Err(format!("refused: {why}"));
                    }
                }
            }
            _ => BTreeSet::new(),
        };
        // O17, R5: the objects of a branch over routes decided on it (its
        // merge's on main).
        let on_record = if line != ohl_session::versions::MAIN {
            nr::branch_record(&self.models[code].session, line)
        } else {
            None
        };
        let on_branch = on_record
            .as_ref()
            .map(|(maker, routes)| ohl_session::rights::BranchRef {
                line: code,
                name: line,
                maker,
                routes,
            });
        // Phase 11, decision on question 1 of phase 7: a designer of a
        // part of a route makes new objects inside the part as it is after
        // the command — their parts worked out again then.
        let parts: Vec<(String, String, String)> = if rights.has_route_parts(code) {
            self.rights
                .assignments_of(user)
                .into_iter()
                .filter(|a| !a.deny && a.scope.line.as_deref() == Some(code))
                .filter_map(|a| {
                    let sc = &a.scope;
                    match (&sc.route, &sc.from_structure, &sc.to_structure) {
                        (Some(r), Some(f), Some(t)) => Some((r.clone(), f.clone(), t.clone())),
                        _ => None,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        let resolved = (!parts.is_empty()).then(|| self.resolve_for(user));
        let cmd_routes = if line == ohl_session::versions::MAIN
            && matches!(
                op,
                Op::Do { .. }
                    | Op::Undo
                    | Op::Redo
                    | Op::Rollback { .. }
                    | Op::RollbackAfter { .. }
            ) {
            self.command_routes(answers.map(|a| a.0), user, &rights, code)
        } else {
            None
        };
        let mut check_us = checking.elapsed().as_secs_f64() * 1e6;
        // O17, C3's question 20 (decided 2026-12-11): Update library pins
        // that changes no library entry in use goes in place — the model's
        // tiles, its results, the exports being written and the restricted
        // clients' views kept (decided on the files as they are before).
        let pins_in_place = match &op {
            Op::LibraryPins {
                changes, entries, ..
            } if line == ohl_session::versions::MAIN => {
                let m = &self.models[code];
                if entries.is_empty() {
                    nr::pins_change_nothing_in_use(&m.session, &m.uses, changes)
                } else {
                    (changes.is_empty()
                        || nr::pins_change_nothing_in_use(&m.session, &m.uses, changes))
                        && nr::route_entries_change_nothing_in_use(&m.session, &m.uses, entries)
                }
            }
            _ => false,
        };
        self.net.begin_unit().map_err(|e| e.to_string())?;
        let lib = self.lib.clone();
        let pins = matches!(op, Op::LibraryPins { .. });
        let data = &self.rights;
        let m = self.models.get_mut(code).expect("checked");
        let Model {
            session,
            places,
            uses,
            ..
        } = m;
        // Phase 11: a commit records what it touches — decided first (in
        // the unit: what a refusal wrote goes).
        // A branch made from a line with uncommitted changes records them
        // first: the same rule.
        let recorded_line = match (&need, &op) {
            (nr::Need::Recorded, _) => Some(line.to_owned()),
            (nr::Need::WorkingSet, Op::CreateWorkingSetBranch { from, .. })
                if session.is_line(from.trim()) =>
            {
                Some(from.trim().to_owned())
            }
            _ => None,
        };
        if let Some(recorded_line) = recorded_line {
            let recorded = session.atomically(|s| {
                nr::check_recorded(&rights, code, s, &recorded_line, places, on_branch.as_ref())
                    .map_err(ohl_session::SessionError::Refused)
            });
            if let Err(e) = recorded {
                let _ = self.net.roll_back_unit();
                let why = match e {
                    ohl_session::SessionError::Refused(w) => w,
                    other => other.to_string(),
                };
                self.audit_refused(user, &format!("{code}/{line}: {}", op.describe()), &why);
                return Err(format!("refused: {why}"));
            }
        }
        let again = |s: &mut Session| -> ohl_session::rights::UserRights {
            let mut r = nr::Resolved {
                parts: resolved
                    .as_ref()
                    .map(|x| x.parts.clone())
                    .unwrap_or_default(),
                regions: resolved
                    .as_ref()
                    .map(|x| x.regions.clone())
                    .unwrap_or_default(),
            };
            for (route, from, to) in &parts {
                let members: std::collections::HashSet<(Kind, String)> = s
                    .pick_extent(&[Pick::Structures {
                        route: route.clone(),
                        from: from.clone(),
                        to: to.clone(),
                    }])
                    .map(|e| e.wanted.into_iter().collect())
                    .unwrap_or_default();
                r.parts.insert(
                    (code.to_owned(), route.clone(), from.clone(), to.clone()),
                    Arc::new(members),
                );
            }
            data.compile(user, &r)
        };
        let into_branch = need == nr::Need::IntoBranch;
        // C2: a built or protected route's objects change on main only by
        // its route admin or through an approved review (its merge), and
        // Update library pins is decided by its own rule.
        // A setting is the model's: main's results change with it,
        // whichever branch the request names.
        let mut guarded = if (line == ohl_session::versions::MAIN
            || matches!(op, Op::SetSetting { .. }))
            && !matches!(op, Op::MergeReview { .. } | Op::LibraryPins { .. })
        {
            data.guarded_routes(code)
        } else {
            BTreeMap::new()
        };
        guarded.retain(|r, _| !approved.contains(*r));
        let whole_line = match &op {
            Op::SetSetting { .. } => nr::check_guarded_settings(&rights, code, places, &guarded),
            Op::MarkUpToDate { route, .. } => {
                nr::check_guarded_mark(&rights, code, route, places, &guarded)
            }
            _ => Ok(()),
        };
        if let Err(why) = whole_line {
            let _ = self.net.roll_back_unit();
            self.audit_refused(user, &format!("{code}/{line}: {}", op.describe()), &why);
            return Err(format!("refused: {why}"));
        }
        let mut refusal: Option<String> = None;
        let mut objects_us = 0.0;
        // Phase 12's first item: a command made directly on the main line
        // is checked by the rules of shared towers (phase 8) against the
        // routes that are its user's, as a branch over a working set is
        // against its routes — the same code path.
        let routes = cmd_routes;
        // O17, C3's question 13 (decided 2026-12-10): a network admin's
        // change of a parameter locked for the network updates, in the same
        // command, the routes whose own set carries it.
        let followed;
        let op = match &op {
            Op::Do { command }
                if !data.locked_parameters.is_empty()
                    && rights.allows(Permission::ManageRights, &Target::Network) =>
            {
                let c = session
                    .with_line(line, |s| {
                        Ok(s.with_locked_followed(command.clone(), &data.locked_parameters))
                    })
                    .unwrap_or_else(|_| command.clone());
                followed = Op::Do { command: c };
                &followed
            }
            other => other,
        };
        session.nothing_told();
        // A revision keeps the names of the releases its routes are pinned to.
        if !matches!(op, Op::Do { .. } | Op::Undo | Op::Redo) {
            match self.net.route_pins(code) {
                Ok(names) => session.set_release_names(names),
                Err(e) => log(&format!("line {code}: its library pins: {e}")),
            }
        }
        let executed = session.with_command_routes(routes, |session| {
            crate::execute_checked_held(session, user, line, op, |s, a| {
                let t = Instant::now();
                let check = nr::LibCheck {
                    state: &lib,
                    branch: line,
                    pins,
                    before: uses,
                };
                // Changes brought into a branch over a working set: those now
                // as on main are main's (decided there).
                let objects: Vec<(Kind, String)> = if into_branch {
                    let main = ohl_session::versions::MAIN;
                    a.objects
                        .iter()
                        .filter(|(k, id)| {
                            s.object_value(*k, id) != s.line_object_value(main, *k, id)
                        })
                        .cloned()
                        .collect()
                } else {
                    a.objects.clone()
                };
                // A structure's own files go with it, as in the session: it
                // is what is decided.
                let followed = s.files_that_followed(a.seq);
                let objects: Vec<(Kind, String)> = objects
                    .into_iter()
                    .filter(|k| !followed.contains(k))
                    .collect();
                let decided = nr::check_objects(
                    &rights,
                    code,
                    s,
                    places,
                    &objects,
                    Some(&check),
                    (!parts.is_empty()).then_some(&again as &dyn Fn(&mut Session) -> _),
                    on_branch.as_ref(),
                )
                .and_then(|()| {
                    nr::check_guarded_routes(&rights, code, s, places, &objects, &guarded)
                })
                .and_then(|()| {
                    nr::check_locked_parameters(&rights, s, &objects, &data.locked_parameters)
                });
                objects_us = t.elapsed().as_secs_f64() * 1e6;
                decided.map_err(|why| {
                    refusal = Some(why.clone());
                    ohl_session::SessionError::Refused(why)
                })
            })
        });
        let (applied, held) = match executed {
            Ok(a) => a,
            Err(e) => {
                let _ = self.net.roll_back_unit();
                if let Some(why) = refusal {
                    self.audit_refused(user, &format!("{code}/{line}: {}", op.describe()), &why);
                }
                return Err(e.to_string());
            }
        };
        check_us += objects_us;
        keep(&mut self.stats.rights_check_us, check_us);
        let large = self.at_large(code, line, op, applied.as_ref(), before);
        if let Some(why) = large {
            *self.stats.at_large.entry(why).or_default() += 1;
        }
        let whole = large.is_some();
        let written = self
            .note_renamed((code, line), op, applied.as_ref(), &held)
            .and_then(|()| {
                self.written(
                    user,
                    code,
                    line,
                    op,
                    applied.as_ref(),
                    before,
                    pins_in_place,
                    whole,
                )
            })
            .and_then(|w| {
                // Protocol 5: a mark taken off is written with its line of
                // the audit, or not at all.
                if let Op::MarkUpToDate { route, seen } = op {
                    self.net
                        .audit(
                            user,
                            "mark_up_to_date",
                            &format!("{code}/{route}"),
                            &format!(
                                "results marked up to date: {} change(s) since log entry {}",
                                seen.count, seen.since
                            ),
                        )
                        .map_err(|e| e.to_string())?;
                }
                Ok(w)
            });
        let (change, touch) = match written.and_then(|w| {
            self.made_to_fail(Step::Commit)?;
            self.net.commit_unit().map_err(|e| e.to_string())?;
            Ok(w)
        }) {
            Ok(w) => w,
            Err(e) => {
                let _ = self.net.roll_back_unit();
                self.follow_put_back();
                // O17, C3's question 17 (decided 2026-12-10): put back
                // from the session's journal of the unit; the model read
                // again only after a command the whole way.
                let t = Instant::now();
                let put = self.put_back(code, line, op, applied.as_ref(), held, pins_in_place);
                log(&format!(
                    "{} on line {code}: not kept ({e}); {}",
                    op.describe(),
                    if put {
                        "put back as it was"
                    } else {
                        "the line is read again"
                    }
                ));
                if !put {
                    self.reload(code);
                }
                self.stats
                    .not_kept
                    .push((t.elapsed().as_secs_f64() * 1e3, put));
                return Err(format!("{}: not kept ({e})", op.describe()));
            }
        };
        self.position = change.at;
        self.stats.last_change_tiles = change.tiles.len();
        // O17, R5: every act on a branch over routes in the network's audit.
        if let Some(name) = route_branch_named(op)
            && let Err(e) = self.net.audit(
                user,
                "route_branch",
                &format!("{code}/{name}"),
                &op.describe(),
            )
        {
            log(&format!("the audit: {e}"));
        }
        if matches!(op, Op::LibraryPins { .. }) {
            self.stats.pins_in_place.push(pins_in_place);
        }
        // The partial replicas of this model: their rows first.
        // A library file (applied, not given back), a merge or a line
        // rolled back (main changed whatever the line acted on) say not
        // which objects they changed: the rows that differ go.
        let main = ohl_session::versions::MAIN;
        let versions_op = replaces(op);
        // (A library file given back by an undo, brought in by a merge…:
        // its command names the objects.)
        let library_op = line == main
            && !pins_in_place
            && (matches!(
                op,
                Op::PutLibrary { .. } | Op::DeleteLibrary { .. } | Op::LibraryPins { .. }
            ) || applied
                .as_ref()
                .is_some_and(|a| a.objects.iter().any(|(k, _)| *k == Kind::Library)));
        let on_main = applied.as_ref().filter(|_| line == main);
        #[cfg(debug_assertions)]
        if line == main || whole {
            let checked = self.check_indexes(code);
            assert!(checked.is_ok(), "{}: {checked:?}", op.describe());
        }
        if on_main.is_some() || whole || library_op {
            let changed: BTreeSet<(Kind, String)> = on_main
                .map(|a| a.objects.iter().cloned().collect())
                .unwrap_or_default();
            let all = whole || library_op || on_main.is_some_and(|a| a.whole);
            let what = op.describe();
            let names = if versions_op {
                Some("")
            } else {
                route_branch_named(op)
            };
            self.feed_working_sets(
                code,
                user,
                &what,
                change.at,
                &changed,
                all,
                names,
                &change.routes,
            );
        }
        if let Op::SetSetting { key, value } = &op {
            log(&format!(
                "{user} {} setting {key} on {code}/{line}",
                if value.is_some() {
                    "changed"
                } else {
                    "removed"
                }
            ));
        }
        // Phase 8's rules on a network (phase 11): the other routes made
        // out of date by what reached main — their owners told.
        if line == ohl_session::versions::MAIN
            && let Some(a) = applied.as_ref().filter(|a| a.notice.is_some())
        {
            self.notify_stale(code, user, a.seq);
        }
        if let Some((client, _)) = answers {
            self.tell_brought_back(client, code, &rights, op, applied.as_ref());
        }
        // Protocol 5: the routes out of date, to who works on them (read
        // again but after an edit that marked none).
        // (A library's entry or a route changed: whether the pinned ones
        // are all there, too.)
        if (applied.as_ref()).is_none_or(|a| {
            a.notice.is_some()
                || (a.objects.iter()).any(|(k, _)| matches!(k, Kind::Library | Kind::Route))
        }) || !matches!(op, Op::Do { .. } | Op::Undo | Op::Redo)
        {
            self.models.get_mut(code).expect("checked").stale = None;
        }
        self.tell_out_of_date(code, None);
        let role_changed = matches!(&op, Op::SetUser { .. });
        self.common.send(Event::to(
            answers,
            ServerMsg::Change(Box::new(change)),
            To::Touching(Arc::new(touch)),
        ));
        if let (true, Op::SetUser { name, role }) = (role_changed, &op)
            && let Some(p) = self.common.peers.get_mut(name)
        {
            p.role = *role;
            self.common.broadcast_peers();
        }
        keep(
            &mut self.stats.applied_ms,
            started.elapsed().as_secs_f64() * 1e3,
        );
        Ok(())
    }

    /// Everything on main after a log entry rolled back, library files or
    /// routes' library entries among it (`applied`): the pins did not move
    /// with them, and the next update of the pins brings the releases'
    /// back. In words of the kinds and routes `rights` see; none: no pin of
    /// a kind it changed.
    fn pins_stay_words(
        &self,
        code: &str,
        rights: &UserRights,
        applied: &ohl_session::Applied,
    ) -> Result<Option<String>, String> {
        /// Routes named; the others are counted.
        const NAMED: usize = 12;
        let e = |e: ohl_store_pg::NetError| e.to_string();
        let kinds: BTreeSet<&str> = (applied.objects.iter())
            .filter(|(k, _)| *k == Kind::Library)
            .filter_map(|(_, id)| {
                (ohl_session::country::route_entry_parts(id).map(|(k, _, _)| k))
                    .or_else(|| id.split_once('/').map(|(k, _)| k))
            })
            .collect();
        if kinds.is_empty() {
            return Ok(None);
        }
        let told = |pins: BTreeMap<String, String>| -> Option<String> {
            let pins: BTreeMap<String, String> = (pins.into_iter())
                .filter(|(k, _)| kinds.contains(k.as_str()))
                .filter(|(k, _)| admin_pins::sees_kind(rights, code, k))
                .collect();
            (!pins.is_empty()).then(|| crate::lost_entries::in_words(&pins))
        };
        let mut at: Vec<String> = (told(self.net.line_pins(code).map_err(e)?).into_iter())
            .map(|pins| format!("the line to {pins}"))
            .collect();
        let routes: Vec<String> = (self.net.route_pins(code).map_err(e)?.into_iter())
            .filter(|(r, _)| self.route_seen_at(rights, code, r))
            .filter_map(|(r, pins)| Some(format!("route {r} to {}", told(pins)?)))
            .collect();
        let more = routes.len().saturating_sub(NAMED);
        at.extend(routes.into_iter().take(NAMED));
        if more > 0 {
            at.push(format!("{more} more routes"));
        }
        Ok((!at.is_empty()).then(|| {
            format!(
                "The library files and the routes' own entries are those of that log entry again, \
                 but the library pins stay as they are now: {}. The next Update library pins puts \
                 the files of the releases in again, and the routes' entries with them",
                at.join("; ")
            )
        }))
    }

    /// Tells `client`, who brought a state of model `code` back with `op`,
    /// what the session said of it: the library releases the routes hold
    /// stay as they are, or a route came back without its own.
    fn tell_brought_back(
        &mut self,
        client: u64,
        code: &str,
        rights: &UserRights,
        op: &Op,
        applied: Option<&ohl_session::Applied>,
    ) {
        if let (Op::RollbackAfter { .. }, Some(a)) = (op, applied) {
            // (Its words are the asker's own.)
            match self.pins_stay_words(code, rights, a) {
                Ok(Some(text)) => self.push(client, None, None, Some(ServerMsg::Notice { text })),
                Ok(None) => {}
                Err(e) => log(&format!("line {code}: its library pins: {e}")),
            }
            return;
        }
        if let Some(text) = self.aside_words(code, rights) {
            self.push(client, None, None, Some(ServerMsg::Notice { text }));
        }
        // (Of whichever branch.)
        let Some(m) = self.models.get(code) else {
            return;
        };
        let Some(told) = m.session.told() else {
            return;
        };
        let text = if rights.sees_whole_line(code) {
            told.whole()
        } else {
            let sees = ohl_session::held_releases::Sees {
                route: &|r| nr::sees(rights, code, Kind::Route, r, m.places.get(Kind::Route, r)),
                kind: &|k| admin_pins::sees_kind(rights, code, k),
                entry: &|kind, file, entry| {
                    let entry = Target::Library {
                        line: code,
                        kind,
                        file,
                        entry: Some(entry),
                    };
                    rights.allows(Permission::See, &entry)
                },
            };
            let rest = told.rest().map(|r| match self.sanitise(rights, r) == r {
                true => r,
                false => "it reaches routes you may not see: what it says of them is in the log",
            });
            let all: Vec<String> = (told.for_who(&sees).into_iter())
                .chain(rest.map(str::to_owned))
                .collect();
            (!all.is_empty()).then(|| all.join("\n"))
        };
        if let Some(text) = text {
            self.push(client, None, None, Some(ServerMsg::Notice { text }));
        }
    }

    /// Tells the owners of the routes log entry `seq` of model `code` made
    /// out of date (phase 8's stale marks, phase 11): each connected
    /// client who may edit such a route, in words it may see (a route or
    /// object it may not see: the fixed refusal's words instead).
    fn notify_stale(&mut self, code: &str, user: &str, seq: i64) {
        let Some(m) = self.models.get(code) else {
            return;
        };
        let Ok(stale) = m.session.stale_routes() else {
            return;
        };
        let marked: Vec<(String, String)> = stale
            .into_iter()
            .filter_map(|(r, st)| {
                st.notices
                    .iter()
                    .rev()
                    .find(|n| n.seq == seq)
                    .map(|n| (r, n.what.clone()))
            })
            .collect();
        if marked.is_empty() {
            return;
        }
        let clients: Vec<u64> = self
            .clients
            .iter()
            .filter(|(_, c)| c.user != user)
            .map(|(k, _)| *k)
            .collect();
        for client in clients {
            let Some(rights) = self.client_rights(client) else {
                continue;
            };
            for (route, what) in &marked {
                // C2: a member of the route's owner group who sees it is
                // an owner too.
                let in_group = self
                    .rights
                    .routes
                    .get(route)
                    .and_then(|r| r.owner_group.as_ref())
                    .and_then(|g| self.rights.groups.get(g))
                    .is_some_and(|m| m.contains(rights.user()));
                let owner = self.models.get(code).is_some_and(|m| {
                    let t = nr::target(code, Kind::Route, route, m.places.get(Kind::Route, route));
                    rights.allows(Permission::Edit, &t)
                        || (in_group && rights.allows(Permission::See, &t))
                });
                if !owner {
                    continue;
                }
                let text = self.sanitise(
                    &rights,
                    &format!(
                        "line {code}: route {route}'s results are out of date ({what}, by {user})"
                    ),
                );
                self.push(client, None, None, Some(ServerMsg::Notice { text }));
            }
        }
    }

    /// Protocol 5: the routes of model `code` whose results are out of
    /// date, to each client with a working set on it (`only`: this one)
    /// whose own of them changed since it was told: those of its set it
    /// may see, each with its last notice in words it may see.
    fn tell_out_of_date(&mut self, code: &str, only: Option<u64>) {
        let started = Instant::now();
        self.tell_who_changed(code, only);
        keep(
            &mut self.stats.told_us,
            started.elapsed().as_secs_f64() * 1e6,
        );
    }

    /// What there is to tell of model `code`'s routes, read again when
    /// something changed it (none: no such model).
    fn marks(&mut self, code: &str) -> Result<Option<Marks>, String> {
        let Some(m) = self.models.get_mut(code) else {
            return Ok(None);
        };
        if m.stale.is_none() {
            let stale = m.session.stale_routes().map_err(|e| e.to_string())?;
            let lost = (self.net.pins_lost_kept(code, &m.session, &mut m.lost))
                .map_err(|e| e.to_string())?;
            m.stale = Some(Arc::new((stale, lost)));
        }
        Ok(m.stale.clone())
    }

    /// [`NetHost::tell_out_of_date`].
    fn tell_who_changed(&mut self, code: &str, only: Option<u64>) {
        let ids: Vec<u64> = self
            .clients
            .iter()
            .filter(|(id, c)| {
                only.is_none_or(|o| o == **id)
                    && c.ws.as_ref().is_some_and(|w| w.spec.model == code)
            })
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            return;
        }
        let stale = match self.marks(code) {
            Ok(Some(s)) => s,
            Ok(None) => return,
            Err(e) => {
                log(&format!("line {code}: its routes out of date: {e}"));
                return;
            }
        };
        for id in ids {
            let Some(ws) = self.clients.get_mut(&id).and_then(|c| c.ws.as_mut()) else {
                continue;
            };
            if (ws.told_from.as_ref())
                .is_some_and(|(s, r)| Arc::ptr_eq(s, &stale) && *r == ws.routes)
            {
                continue;
            }
            let followed = ws.routes.clone();
            ws.told_from = Some((stale.clone(), followed.clone()));
            let Some(rights) = self.client_rights(id) else {
                continue;
            };
            let told = |r: &String| {
                followed.contains(r)
                    && self.models.get(code).is_some_and(|m| {
                        nr::sees(&rights, code, Kind::Route, r, m.places.get(Kind::Route, r))
                    })
            };
            let mut routes: BTreeMap<String, Stale> = (stale.0.iter())
                .filter(|(r, _)| told(r))
                .map(|(r, s)| {
                    let last = s.notices.last().map(|n| Notice {
                        seq: n.seq,
                        user: n.user.clone(),
                        what: if self.sanitise(&rights, &n.what) == n.what {
                            n.what.chars().take(NOTICE_MAX).collect()
                        } else {
                            "a change of something you may not see".into()
                        },
                    });
                    (
                        r.clone(),
                        Stale {
                            count: s.count,
                            since: s.since,
                            notices: last.into_iter().collect(),
                        },
                    )
                })
                .collect();
            // The routes read without the entries they are pinned to.
            for (r, lost) in stale.1.iter().filter(|(r, _)| told(r)) {
                let lost = admin_pins::lost_seen(&rights, code, lost);
                if !lost.is_empty() {
                    let mark = routes.entry(r.clone()).or_insert_with(|| Stale {
                        count: 0,
                        since: 0,
                        notices: Vec::new(),
                    });
                    mark.notices.push(crate::lost_entries::notice(&lost));
                }
            }
            let Some(ws) = self.clients.get_mut(&id).and_then(|c| c.ws.as_mut()) else {
                continue;
            };
            if ws.out_of_date.as_ref() == Some(&routes) {
                continue;
            }
            ws.out_of_date = Some(routes.clone());
            self.push(
                id,
                None,
                None,
                Some(ServerMsg::OutOfDate {
                    model: code.to_owned(),
                    routes,
                }),
            );
        }
    }

    /// Phase 12's first item: the routes of model `code` that are
    /// `user`'s for the rules of shared towers on a command made directly
    /// on its main line — the routes on which the rights let it edit
    /// something (phase 11's rule for a branch over a working set), and of
    /// those only the ones of the working set its connection (`client`)
    /// follows on this model, if any. `None`: no rule — a user who may
    /// edit every route and follows no working set (a project without
    /// working sets, as before).
    ///
    /// From the assignments when they name routes, a part of one, or the
    /// line or network whole (a route list's cost); from every object's
    /// place when a grant is on a region or an object, or a deny touches
    /// the line (the safe way).
    fn command_routes(
        &mut self,
        client: Option<u64>,
        user: &str,
        rights: &UserRights,
        code: &str,
    ) -> Option<BTreeSet<String>> {
        let m = self.models.get(code)?;
        let all: BTreeSet<String> = m
            .session
            .line()
            .routes
            .iter()
            .map(|r| r.id.clone())
            .collect();
        let ws: Option<BTreeSet<String>> = client
            .and_then(|c| self.clients.get(&c))
            .and_then(|c| c.ws.as_ref())
            .filter(|w| w.spec.model == code)
            .map(|w| w.routes.clone());
        let mut mine: BTreeSet<String> = BTreeSet::new();
        if rights.allows(Permission::Edit, &Target::Line(code)) {
            mine = all.clone();
        } else {
            let mut scan = false;
            let mut whole = false;
            for a in self.rights.assignments_of(user) {
                let sc = &a.scope;
                if sc.line.as_deref().is_some_and(|l| l != code)
                    || sc.library_kind.is_some()
                    || sc.library_file.is_some()
                    || sc.library_entry.is_some()
                {
                    continue;
                }
                if a.deny {
                    scan = true;
                    continue;
                }
                let edits = match &a.role {
                    Some(r) => self
                        .rights
                        .roles
                        .get(r)
                        .is_some_and(|(p, _)| p.contains(Permission::Edit)),
                    None => true,
                };
                if !edits {
                    continue;
                }
                if sc.region.is_some() || sc.object.is_some() {
                    scan = true;
                } else if let Some(r) = &sc.route {
                    mine.insert(r.clone());
                } else {
                    whole = true;
                }
            }
            if scan {
                // Every object's place: the routes it may edit something on.
                mine.clear();
                for ((k, id), p) in m.places.iter() {
                    if p.routes.iter().all(|r| mine.contains(r)) {
                        continue;
                    }
                    if rights.allows(Permission::Edit, &nr::target(code, *k, id, Some(p))) {
                        mine.extend(p.routes.iter().cloned());
                    }
                }
            } else if whole {
                mine = all.clone();
            }
        }
        mine.retain(|r| all.contains(r));
        match ws {
            Some(w) => Some(mine.intersection(&w).cloned().collect()),
            None if mine == all => None,
            None => Some(mine),
        }
    }

    /// What an applied command touched, written with it (inside its
    /// transaction): the routes and references of what changed in the
    /// main branch, the tile index and revisions, the log's interest, the
    /// stream row. Returns the change and its touch. `pins_in_place`:
    /// Update library pins changing no library entry in use (O17, C3's
    /// question 20), not a change of the libraries at large.
    #[allow(clippy::too_many_arguments)]
    fn written(
        &mut self,
        user: &str,
        code: &str,
        line: &str,
        op: &Op,
        applied: Option<&ohl_session::Applied>,
        before: Position,
        pins_in_place: bool,
        whole: bool,
    ) -> Result<(Change, Touch), String> {
        let e = |e: ohl_store_pg::NetError| e.to_string();
        let main = ohl_session::versions::MAIN;
        let m = self.models.get_mut(code).expect("checked");
        let last = m.session.last_seq().map_err(|x| x.to_string())?;
        let logged = last > before.seq;
        let at = if logged {
            Position { seq: last, step: 0 }
        } else {
            Position {
                seq: before.seq,
                step: before.step + 1,
            }
        };
        let first = logged.then_some(before.seq + 1);
        // What changed of the main branch: the libraries a package reads
        // (their revision moves on: read again when next needed), at large
        // but for Update library pins changing no entry in use (C3's
        // question 20: no section, jumper or structure reads otherwise).
        // A command that gives a library file back or brings one in (an
        // undo, a redo, a roll-back, a merge) names it among its objects;
        // one that says not what it changed may have changed any.
        let of_scene = |(k, id): &(Kind, String)| {
            *k == Kind::Library
                && (id.strip_prefix(ohl_session::country::ROUTE_ENTRY_PREFIX))
                    .unwrap_or(id)
                    .split_once('/')
                    .is_some_and(|(kind, _)| crate::web::SCENE_LIBRARIES.contains(&kind))
        };
        let given = line == main && applied.is_some_and(|a| a.objects.iter().any(of_scene));
        let scene_files = given
            || matches!(op,
            Op::PutLibrary { kind, .. } | Op::DeleteLibrary { kind, .. }
                if crate::web::SCENE_LIBRARIES.contains(&kind.as_str()))
            || matches!(op, Op::LibraryPins { changes, entries, .. }
                if changes.iter().any(|(k, _, _)| crate::web::SCENE_LIBRARIES.contains(&k.as_str()))
                    || !entries.is_empty());
        let library = scene_files && !pins_in_place;
        // Phase 9: the pins moved with the files, in the same unit.
        if let Op::LibraryPins { pins, route, .. } = op {
            match route {
                Some(r) => self.net.set_route_pins(code, r, pins).map_err(e)?,
                None => self.net.set_pins(code, pins).map_err(e)?,
            }
        }
        let mut objects: BTreeSet<(Kind, String)> = BTreeSet::new();
        if line == main
            && let Some(a) = applied
        {
            objects.extend(a.objects.iter().cloned());
            objects.extend(a.sections.iter().map(|s| (Kind::Section, s.clone())));
        }
        let main_changed = whole || library || !objects.is_empty();
        // Phase 9: the use index of what changed in main.
        if line == main {
            let files_changed = matches!(
                op,
                Op::PutLibrary { .. } | Op::DeleteLibrary { .. } | Op::LibraryPins { .. }
            ) || objects.iter().any(|(k, _)| *k == Kind::Library);
            if whole {
                self.net.reindex_uses(code, &m.session).map_err(e)?;
                m.uses = nr::uses_cache(&m.session);
            } else {
                // Only the elements whose uses changed (a move: none).
                // (What a file names goes with all files, below.)
                let changed: Vec<(Kind, String)> = applied
                    .map(|a| nr::uses_changed(&m.session, &mut m.uses, &a.objects))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(k, _)| *k != Kind::Library)
                    .collect();
                if !changed.is_empty() {
                    let rows = ohl_store_pg::library::uses_of_session(&m.session, Some(&changed));
                    let from: Vec<(String, String)> = changed
                        .iter()
                        .map(|(k, id)| (k.as_str().to_owned(), id.clone()))
                        .collect();
                    self.net.write_uses(code, &from, &rows).map_err(e)?;
                }
                if files_changed {
                    // (Those that name entries of others: a command that
                    // writes a file names no object.)
                    let named: BTreeSet<(Kind, String)> = (m.uses.keys().cloned())
                        .chain(m.session.object_keys().cloned())
                        .filter(|k| k.0 == Kind::Library)
                        .collect();
                    let named: Vec<(Kind, String)> = named.into_iter().collect();
                    nr::uses_changed(&m.session, &mut m.uses, &named);
                    let files = m
                        .session
                        .line_library_all(main)
                        .map_err(|x| x.to_string())?;
                    self.net.write_file_uses(code, &files).map_err(e)?;
                }
            }
        }
        // Phase 11: a branch's use index — the objects it changed, as it
        // holds them (only its changes).
        if line != main
            && let Some(a) = applied
            && !a.objects.is_empty()
        {
            let changed: Vec<(Kind, String)> = a.objects.clone();
            let rows = m
                .session
                .with_line(line, |s| {
                    Ok(ohl_store_pg::library::uses_of_session(s, Some(&changed)))
                })
                .map_err(|x| x.to_string())?;
            let from: Vec<(String, String)> = changed
                .iter()
                .map(|(k, id)| (k.as_str().to_owned(), id.clone()))
                .collect();
            self.net
                .write_branch_uses(code, line, &from, &rows)
                .map_err(e)?;
        }
        match op {
            Op::DeleteLine { name }
            | Op::DeleteRef {
                name,
                confirm: true,
            } => self.net.forget_branch_uses(code, name).map_err(e)?,
            Op::RenameLine { from, to } => {
                self.net.rename_branch_uses(code, from, to).map_err(e)?;
            }
            _ => {}
        }
        self.made_to_fail(Step::Uses)?;
        let m = self.models.get_mut(code).expect("checked");
        let mut touched: BTreeSet<TileKey> = BTreeSet::new();
        let mut routes: BTreeSet<String> = BTreeSet::new();
        if let Op::MarkUpToDate { route, .. } = op {
            routes.insert(route.clone());
        }
        if whole {
            let interest = interest_of_line(&mut m.session);
            for (_, _, r) in &interest.routes {
                routes.extend(r.iter().cloned());
            }
            ohl_store_pg::stream::renew_interest(&self.net, code, main, &interest).map_err(e)?;
            touched.extend(self.model_tiles(code));
            let stale: Vec<Placed> = self
                .placed
                .keys()
                .filter(|p| &*p.0 == code)
                .cloned()
                .collect();
            for p in stale {
                if let Some(old) = self.placed.remove(&p) {
                    for t in old {
                        if let Some(s) = self.tiles.get_mut(&t) {
                            s.objects.remove(&p);
                        }
                    }
                }
            }
            self.place_model(code);
            touched.extend(self.model_tiles(code));
        } else if !objects.is_empty() {
            let list: Vec<(Kind, String)> = objects.iter().cloned().collect();
            let interest = interest_of(&mut m.session, &list);
            for (_, _, r) in &interest.routes {
                routes.extend(r.iter().cloned());
            }
            ohl_store_pg::stream::write_interest(&self.net, code, main, &interest).map_err(e)?;
            for (kind, id) in &list {
                if *kind == Kind::AlignmentPoint {
                    // Its alignments are drawn otherwise beside it.
                    let old = self
                        .models
                        .get(code)
                        .and_then(|m| self.placed.get(&(m.code.clone(), *kind, id.clone())))
                        .cloned()
                        .unwrap_or_default();
                    touched.extend(self.place(code, *kind, id));
                    touched.extend(self.moved_point(code, id, &old));
                } else if TILED.contains(kind) {
                    touched.extend(self.place(code, *kind, id));
                }
            }
        }
        if main_changed && !whole {
            touched.extend(self.tiles_beyond(code, applied));
        }
        self.made_to_fail(Step::Interest)?;
        if line != main
            && let Some(a) = applied
        {
            // A branch's change: the routes its objects are on in main.
            let m = self.models.get_mut(code).expect("checked");
            for r in m.session.object_routes(&a.objects) {
                routes.extend(r);
            }
        }
        if library {
            touched.extend(self.model_tiles(code));
        }
        let m = self.models.get_mut(code).expect("checked");
        if main_changed {
            m.rev += 1;
        }
        if scene_files || whole {
            m.libs_rev += 1;
        }
        for t in &touched {
            self.tiles.entry(*t).or_default().rev = at;
        }
        if self.options.idle_solve {
            self.idle_todo.extend(touched.iter().copied());
        }
        let keys: Vec<i64> = touched.iter().filter_map(|t| tile_key(&t.tile())).collect();
        // Phase 7: what it touched, for the outgoing filter.
        let mut touched_objects: Vec<(Kind, String)> = applied
            .map(|a| {
                let mut v = a.objects.clone();
                v.extend(a.sections.iter().map(|s| (Kind::Section, s.clone())));
                v
            })
            .unwrap_or_default();
        touched_objects.extend(op.targets().unwrap_or_default());
        touched_objects.sort();
        touched_objects.dedup();
        if logged {
            self.net
                .set_entry_interest(code, before.seq + 1, last, &[code.to_owned()], &keys)
                .map_err(e)?;
        }
        let routes: Vec<String> = routes.into_iter().collect();
        self.net
            .append_stream(&StreamRow {
                seq: at.seq,
                step: at.step as i32,
                line: code.to_owned(),
                branch: line.to_owned(),
                user: user.to_owned(),
                op: serde_json::to_string(op).map_err(|x| x.to_string())?,
                first_seq: first,
                log_seq: applied.map(|a| a.seq),
                tiles: keys,
                routes: routes.clone(),
                objects: Some(nr::object_keys(&touched_objects)),
                whole: whole || library,
            })
            .map_err(e)?;
        self.made_to_fail(Step::Stream)?;
        // What the rights name goes on being named, whatever its id: before
        // anything is told by them.
        self.rights_follow(user, code)?;
        // Who may not see it (on what it touched as it is now, and as it
        // was for what went), then the places moved on.
        let mut kept = nr::KeptRefs::new();
        let mut restricted = HashSet::new();
        self.restrict_clients(
            (code, line, op),
            &touched_objects,
            &routes,
            whole || library,
            &mut kept,
            &mut restricted,
        );
        // Phase 10: the results using what it touched are stale: every one
        // of the model after a change of what no result names among what it
        // used (a library file, a setting, a route's parameters).
        let settings = matches!(op, Op::SetSetting { .. });
        let unnamed =
            |(k, _): &(Kind, String)| *k == Kind::Route || ohl_session::working_set::kept_whole(*k);
        let at_large = whole
            || settings
            || !pins_in_place
                && (matches!(
                    op,
                    Op::PutLibrary { .. } | Op::DeleteLibrary { .. } | Op::LibraryPins { .. }
                ) || applied.is_some_and(|a| a.whole || a.objects.iter().any(unnamed)));
        if line == main || settings {
            self.stale_checks(code, user, &touched_objects, &touched, at_large);
            // Phase 14: and the exports being written are told.
            self.export_landed(code, &touched_objects, &touched, at_large);
        }
        self.update_places(code, line, op, whole, &objects);
        // The routes kept of what lies on others since without being named:
        // the jumpers of a structure put on another route, what an
        // alignment moved off.
        if !whole {
            let m = self.models.get_mut(code).expect("checked");
            let list: Vec<(Kind, String)> = (m.moved.routes.iter())
                .filter(|k| !objects.contains(k))
                .cloned()
                .collect();
            if !list.is_empty() {
                let interest = interest_of(&mut m.session, &list);
                ohl_store_pg::stream::write_interest(&self.net, code, main, &interest)
                    .map_err(e)?;
            }
        }
        // Nor who sees it no more where it lies now.
        if line == main && !whole && !library {
            let session = &self.models.get(code).expect("checked").session;
            touched_objects.retain(|(k, id)| session.has_object(*k, id));
            self.restrict_clients(
                (code, line, op),
                &touched_objects,
                &routes,
                false,
                &mut kept,
                &mut restricted,
            );
        }
        // (Who may see a route's new id: by where it lies now.)
        self.lists_follow((user, code, line), op, applied)?;
        let tiles: Vec<TileKey> = touched.into_iter().collect();
        let large = whole || tiles.len() > self.options.large_tiles;
        Ok((
            Change {
                model: code.to_owned(),
                user: user.to_owned(),
                op: op.clone(),
                line: line.to_owned(),
                seq: applied.map(|a| a.seq),
                first,
                at,
                tiles: tiles.clone(),
                routes: routes.clone(),
            },
            Touch {
                model: code.to_owned(),
                tiles,
                routes,
                at,
                large,
                restricted: Arc::new(restricted),
            },
        ))
    }

    /// Adds to `out` the connected clients that may not see the change `op`
    /// of model `code` (project line `line`) touching `objects` and `routes`
    /// (`at_large`: a merge, a library file, …): they read the tiles it
    /// touched again, through the filter. Worked out once per user, what the
    /// objects refer to once for all (`kept`).
    fn restrict_clients(
        &mut self,
        (code, line, op): (&str, &str, &Op),
        objects: &[(Kind, String)],
        routes: &[String],
        at_large: bool,
        kept: &mut nr::KeptRefs,
        out: &mut HashSet<u64>,
    ) {
        let started = Instant::now();
        let ids: Vec<(u64, String, Option<String>)> = self
            .clients
            .iter()
            .filter(|(id, _)| !out.contains(id))
            .map(|(id, c)| (*id, c.user.clone(), c.see_as.clone()))
            .collect();
        let mut by_user: HashMap<(String, Option<String>), bool> = HashMap::new();
        for (id, user, see_as) in ids {
            let key = (user, see_as);
            let hidden = match by_user.get(&key) {
                Some(h) => *h,
                None => {
                    let h = match self.client_rights(id) {
                        Some(r) => {
                            let what = (code, line, op);
                            !self.may_see_change(&r, what, objects, routes, at_large, kept)
                        }
                        None => true,
                    };
                    by_user.insert(key, h);
                    h
                }
            };
            if hidden {
                out.insert(id);
            }
        }
        keep(
            &mut self.stats.rights_change_us,
            started.elapsed().as_secs_f64() * 1e6,
        );
    }

    /// Whether `rights` may see a change (see [`NetHost::restrict_clients`]).
    fn may_see_change(
        &mut self,
        rights: &UserRights,
        (code, line, op): (&str, &str, &Op),
        objects: &[(Kind, String)],
        routes: &[String],
        at_large: bool,
        kept: &mut nr::KeptRefs,
    ) -> bool {
        if rights.sees_everything() {
            return true;
        }
        if at_large || line != ohl_session::versions::MAIN {
            return rights.sees_whole_line(code);
        }
        match op {
            Op::Do { .. } | Op::Undo | Op::Redo => {
                let Some(m) = self.models.get_mut(code) else {
                    return false;
                };
                let places = &m.places;
                let there: Vec<bool> = (objects.iter())
                    .map(|(k, id)| m.session.has_object(*k, id))
                    .collect();
                let mut sees = |k: Kind, id: &str| {
                    nr::visible_kept(rights, code, (&mut m.session, kept), places, k, id)
                };
                (routes.iter()).all(|r| sees(Kind::Route, r))
                    && (objects.iter().zip(there)).all(|((k, id), there)| match there {
                        true => sees(*k, id),
                        // Gone: as it was.
                        false => nr::sees(rights, code, *k, id, places.get(*k, id)),
                    })
            }
            Op::SetSetting { .. } => {
                rights.allows(Permission::See, &nr::target(code, Kind::Meta, "line", None))
            }
            Op::PutLibrary { kind, name, .. } | Op::DeleteLibrary { kind, name } => rights.allows(
                Permission::See,
                &Target::Library {
                    line: code,
                    kind,
                    file: name,
                    entry: None,
                },
            ),
            Op::MarkUpToDate { route, .. } => self.models.get(code).is_some_and(|m| {
                nr::sees(
                    rights,
                    code,
                    Kind::Route,
                    route,
                    m.places.get(Kind::Route, route),
                )
            }),
            _ => rights.sees_whole_line(code),
        }
    }

    /// Why change `op` on line `line` of model `code` (`applied`: as it was
    /// carried out and logged, the network's log at `before` then) is
    /// followed **at large**, every index of the model made again; none: by
    /// the objects it changed, as an edit is. A merge, an approved review's
    /// and a revert are one command that names each object it puts or
    /// deletes. What they were planned to change decides nothing; in doubt
    /// at large.
    fn at_large(
        &mut self,
        code: &str,
        line: &str,
        op: &Op,
        applied: Option<&ohl_session::Applied>,
        before: Position,
    ) -> Option<&'static str> {
        let main = line == ohl_session::versions::MAIN;
        match op {
            Op::RollBackLine { .. } | Op::RenameLine { .. } | Op::DeleteLine { .. } => {
                return Some("a branch rolled back, renamed or deleted");
            }
            Op::BringIn { .. } if main => return Some("a branch brought in"),
            Op::Merge { .. } | Op::MergeReview { .. } | Op::Revert { .. } if main => {}
            _ => return None,
        }
        #[cfg(test)]
        if let Some(whole) = self.stats.merges_whole {
            return whole.then_some("asked for by a test");
        }
        let session = &mut self.models.get_mut(code)?.session;
        let Ok(last) = session.last_seq() else {
            return Some("the log not read");
        };
        let Some(a) = applied else {
            // (Nothing put or deleted: the histories joined only.)
            return (last > before.seq).then_some("logged, its objects not named");
        };
        // (These two are second guards no test needs: what a command the
        // whole way reached is not followed either, and a merge is one entry.)
        if a.whole {
            return Some("carried out the whole way");
        }
        if last != before.seq + 1 || a.seq != last {
            return Some("more than one entry of the log");
        }
        if !session.reach_known() {
            return Some("what it reached not followed");
        }
        let n = a.objects.len() + a.sections.len();
        (n > AT_LARGE_FROM.max(session.object_keys().count() / AT_LARGE_PART))
            .then_some("more changed than is worth following")
    }

    /// Whether what the server keeps of model `code` for its main branch is
    /// what made again from its session would be: the uses, the places and
    /// the map tiles in memory, and in the database the routes, the
    /// references and the uses. An error says the first that differs.
    fn check_indexes(&mut self, code: &str) -> Result<(), String> {
        let e = |e: ohl_store_pg::NetError| e.to_string();
        let m = (self.models.get_mut(code)).ok_or_else(|| format!("no model {code}"))?;
        let main = ohl_session::versions::MAIN;
        if m.session.current_line() != main {
            return Ok(());
        }
        if m.uses != nr::uses_cache(&m.session) {
            return Err("the uses kept are not those of the line".into());
        }
        if !m.places.same(&Places::of_session(&mut m.session)) {
            return Err("the places kept are not those of the line".into());
        }
        let interest = interest_of_line(&mut m.session);
        let differs =
            ohl_store_pg::stream::interest_differs(&self.net, code, main, &interest).map_err(e)?;
        if !differs.is_empty() {
            return Err(format!(
                "the routes or references in the database are not those of the line: {differs:?}"
            ));
        }
        let uses: BTreeSet<_> = ohl_store_pg::library::uses_of_session(&m.session, None)
            .into_iter()
            .collect();
        let kept = self.net.uses_kept(code).map_err(e)?;
        if let Some(u) = uses.symmetric_difference(&kept).next() {
            return Err(format!(
                "the uses in the database are not those of the line: {u:?}"
            ));
        }
        let m = self.models.get(code).expect("found above");
        let mut placed = 0;
        for (kind, id) in m.session.object_keys().filter(|k| TILED.contains(&k.0)) {
            let mut now = (m.session.spatial_entry(*kind, id))
                .map(|e| self.tiles_of(&e.bounds))
                .unwrap_or_default();
            now.sort();
            let key: Placed = (m.code.clone(), *kind, id.clone());
            let mut was = self.placed.get(&key).cloned().unwrap_or_default();
            was.sort();
            placed += usize::from(!now.is_empty());
            let there = |t: &TileKey| self.tiles.get(t).is_some_and(|s| s.objects.contains(&key));
            if now != was || !now.iter().all(there) {
                return Err(format!("{} {id}: its map tiles are old", kind.as_str()));
            }
        }
        let kept = self.placed.keys().filter(|p| &*p.0 == code).count();
        if kept != placed {
            return Err(format!(
                "{kept} objects in the map tiles, {placed} in the line"
            ));
        }
        Ok(())
    }

    /// Tests and measures: the change made to fail at `step`
    /// ([`Probe::FailNextCommit`], [`Probe::FailAt`]).
    fn made_to_fail(&mut self, step: Step) -> Result<(), String> {
        match self.stats.fail_next {
            Some((at, crash)) if at == step => {
                self.stats.fail_next = None;
                assert!(!crash, "made to crash (a test)");
                Err("a commit made to fail (a measure or a test)".into())
            }
            _ => Ok(()),
        }
    }

    /// The places of model `code` after a command: of what it changed in
    /// the main branch (and what moved with a structure), of everything
    /// after a change at large.
    fn update_places(
        &mut self,
        code: &str,
        line: &str,
        op: &Op,
        whole: bool,
        objects: &BTreeSet<(Kind, String)>,
    ) {
        let Some(m) = self.models.get_mut(code) else {
            return;
        };
        if whole {
            let places = Places::of_session(&mut m.session);
            let was = std::mem::replace(&mut m.places, places);
            m.moved.add(m.places.moved_from(&was));
            self.parts_again(code);
            return;
        }
        if line != ohl_session::versions::MAIN {
            return;
        }
        let mut list: Vec<(Kind, String)> = objects.iter().cloned().collect();
        for (k, id) in objects {
            if *k == Kind::Structure || *k == Kind::AlignmentPoint {
                list.extend(m.session.object_referrers(*k, id));
            }
        }
        // The structures an alignment moved off, or to (no command names
        // them), with what is on their routes by them.
        let kept = &m.places;
        let rerouted = m.session.rerouted(|id, routes| {
            kept.get(Kind::Structure, id)
                .is_some_and(|p| p.routes.iter().eq(routes.iter()))
        });
        if let Some(rerouted) = rerouted {
            for id in rerouted {
                list.extend(m.session.object_referrers(Kind::Structure, &id));
                list.push((Kind::Structure, id));
            }
            // A section on other routes takes its spacers and the jumpers
            // at its structures along (on its routes by it, naming the
            // structure only), a jumper those tapping it.
            let mut looked: BTreeSet<(Kind, String)> = BTreeSet::new();
            loop {
                let next: Vec<(Kind, String)> = (list.iter())
                    .filter(|k| matches!(k.0, Kind::Section | Kind::Jumper))
                    .filter(|k| looked.insert((*k).clone()))
                    .cloned()
                    .collect();
                if next.is_empty() {
                    break;
                }
                let now = m.session.object_routes(&next);
                for ((k, id), now) in next.iter().zip(now) {
                    let same =
                        (m.places.get(*k, id)).is_some_and(|p| p.routes.iter().eq(now.iter()));
                    if same {
                        continue;
                    }
                    list.extend(m.session.object_referrers(*k, id));
                    if *k == Kind::Section {
                        for (_, at, _) in (m.session.object_refs(*k, id).into_iter())
                            .filter(|(k, _, _)| *k == Kind::Structure)
                        {
                            let there = m.session.object_referrers(Kind::Structure, &at);
                            list.extend(there.into_iter().filter(|(k, _)| *k == Kind::Jumper));
                        }
                    }
                }
            }
        }
        // The points of an alignment put on another route, led through
        // others, new or gone (no command need name them).
        let points = m.session.points_rerouted().into_iter();
        list.extend(points.map(|id| (Kind::AlignmentPoint, id)));
        // A route lies where its alignments do.
        let ways: Vec<(Kind, String)> = (list.iter())
            .filter(|(k, _)| *k == Kind::Alignment)
            .cloned()
            .collect();
        let now = m.session.object_routes(&ways);
        for ((k, id), now) in ways.iter().zip(now) {
            let was = m.places.get(*k, id).map(|p| p.routes.clone());
            let was = was.iter().flat_map(|r| r.iter().cloned());
            list.extend(now.into_iter().chain(was).map(|r| (Kind::Route, r)));
        }
        if let Op::PutLibrary { kind, name, .. } | Op::DeleteLibrary { kind, name } = op {
            list.push((Kind::Library, format!("{kind}/{name}")));
        }
        list.sort();
        list.dedup();
        let Model {
            session,
            places,
            moved,
            ..
        } = m;
        moved.add(places.update(session, &list));
        self.parts_again(code);
    }

    /// The rights on parts of routes of model `code`, which changed: worked
    /// out again when next asked.
    fn parts_again(&self, code: &str) {
        self.compiled_mut().retain(|_, r| !r.has_route_parts(code));
    }

    /// O17, C3's question 17: what command `op` on project line `line` of
    /// model `code` changed in memory put back after its unit was not kept
    /// (the database rolled back): the session from its journal of the unit
    /// ([`Session::put_back`]), then what the server keeps of the model
    /// made again for the objects it changed — their uses, places, tiles
    /// (made stale) and route places — as reading the model again would.
    /// False: not possible (a command the whole way, a change at large):
    /// the model is to be read again. `pins_in_place`: as for
    /// [`NetHost::written`].
    fn put_back(
        &mut self,
        code: &str,
        line: &str,
        op: &Op,
        applied: Option<&ohl_session::Applied>,
        held: ohl_session::Held,
        pins_in_place: bool,
    ) -> bool {
        let main = ohl_session::versions::MAIN;
        let plain = matches!(
            op,
            Op::Do { .. }
                | Op::Undo
                | Op::Redo
                | Op::Rollback { .. }
                | Op::RollbackAfter { .. }
                | Op::LibraryPins { .. }
        );
        if !plain || applied.is_some_and(|a| a.whole) || !held.in_place() {
            return false;
        }
        let Some(m) = self.models.get_mut(code) else {
            return false;
        };
        if m.session.put_back(held).is_err() {
            return false;
        }
        if line != main {
            return true;
        }
        let objects: BTreeSet<(Kind, String)> = applied
            .map(|a| {
                let mut v: BTreeSet<(Kind, String)> = a.objects.iter().cloned().collect();
                v.extend(a.sections.iter().map(|s| (Kind::Section, s.clone())));
                v
            })
            .unwrap_or_default();
        let list: Vec<(Kind, String)> = objects.iter().cloned().collect();
        // The uses as the session has them again.
        nr::uses_changed(&m.session, &mut m.uses, &list);
        m.rev += 1;
        let library =
            matches!(op, Op::LibraryPins { .. }) || list.iter().any(|(k, _)| *k == Kind::Library);
        if library {
            m.libs_rev += 1;
        }
        // Their tiles placed again, those they were and are on made stale.
        let mut touched: BTreeSet<TileKey> = BTreeSet::new();
        for (kind, id) in &list {
            let p: Placed = (Arc::from(code), *kind, id.clone());
            let old = self.placed.get(&p).cloned().unwrap_or_default();
            touched.extend(old.iter().copied());
            if *kind == Kind::AlignmentPoint {
                touched.extend(self.place(code, *kind, id));
                touched.extend(self.moved_point(code, id, &old));
            } else if TILED.contains(kind) {
                touched.extend(self.place(code, *kind, id));
            }
        }
        if library && !pins_in_place {
            touched.extend(self.model_tiles(code));
        }
        for t in touched {
            self.tiles.entry(t).or_default().rev.step += 1;
        }
        self.update_places(code, line, op, false, &objects);
        true
    }

    /// Model `code` read again from the database (after a command not
    /// kept), its tiles placed again and made stale.
    fn reload(&mut self, code: &str) {
        let read = self
            .net
            .store(code)
            .map_err(|e| e.to_string())
            .and_then(|s| Session::open_on(Box::new(s), code).map_err(|e| e.to_string()));
        match read {
            Ok(session) => {
                session.index_trees(index_threads());
                if let Err(e) = session.index_route_trees() {
                    eprintln!("model {code}: route tries not made when read again: {e}");
                }
                let before = self.model_tiles(code);
                if let Some(m) = self.models.get_mut(code) {
                    m.session = session;
                    m.session.set_role_source(Some(Arc::new(ModelRoles {
                        line: code.to_owned(),
                        rights: self.compiled.clone(),
                        guarded: self.guarded.clone(),
                    })));
                    m.places = Places::of_session(&mut m.session);
                    m.uses = nr::uses_cache(&m.session);
                    m.rev += 1;
                    m.libs_rev += 1;
                }
                self.parts_again(code);
                let stale: Vec<Placed> = self
                    .placed
                    .keys()
                    .filter(|p| &*p.0 == code)
                    .cloned()
                    .collect();
                for p in stale {
                    if let Some(old) = self.placed.remove(&p) {
                        for t in old {
                            if let Some(s) = self.tiles.get_mut(&t) {
                                s.objects.remove(&p);
                            }
                        }
                    }
                }
                self.place_model(code);
                // Cached packages of its tiles are not taken again.
                for t in before.union(&self.model_tiles(code)) {
                    self.tiles.entry(*t).or_default().rev.step += 1;
                }
            }
            Err(e) => log(&format!("reading line {code} again: {e}")),
        }
    }

    /// The routes and tiles client `client` follows from now on.
    fn interest(
        &mut self,
        client: u64,
        routes: Vec<String>,
        tiles: Vec<HeldTile>,
    ) -> Result<(), String> {
        if tiles.len() > self.options.max_tiles {
            return Err(format!(
                "{} tiles asked: a client views at most {} at once",
                tiles.len(),
                self.options.max_tiles
            ));
        }
        if routes.len() > MAX_ROUTES {
            return Err(format!(
                "{} routes: a client follows at most {MAX_ROUTES}",
                routes.len()
            ));
        }
        if let Some(t) = tiles.iter().find(|t| t.tile.0 != self.level) {
            return Err(format!(
                "tile {}: the packages are tiles of level {}",
                t.tile, self.level
            ));
        }
        let Some(c) = self.clients.get_mut(&client) else {
            return Err("not joined".into());
        };
        let routes: BTreeSet<String> = routes.into_iter().collect();
        let mut updates = Vec::new();
        if routes != c.routes {
            c.routes = routes.clone();
            updates.push(Update::Routes(routes));
        }
        let want: BTreeMap<TileKey, Option<Position>> =
            tiles.into_iter().map(|t| (t.tile, t.rev)).collect();
        let removed: Vec<TileKey> = c
            .tiles
            .iter()
            .filter(|t| !want.contains_key(t))
            .copied()
            .collect();
        for t in &removed {
            c.tiles.remove(t);
        }
        c.waiting.retain(|t| want.contains_key(t));
        if !removed.is_empty() {
            updates.push(Update::RemoveTiles(removed));
        }
        // A tile it holds at another revision than the tile's comes again
        // (it keeps following it meanwhile); one being made, when made.
        let new: Vec<(TileKey, Option<Position>, bool)> = want
            .into_iter()
            .filter(|(t, _)| !c.waiting.contains(t))
            .map(|(t, have)| (t, have, c.tiles.contains(&t)))
            .collect();
        for u in updates {
            self.push(client, Some(u), None, None);
        }
        // Phase 7: each tile in the client's rights class.
        let rights = self
            .client_rights(client)
            .ok_or("not joined (let go): join again")?;
        let mut held = Vec::new();
        let mut not_made = 0usize;
        for (t, have, holding) in new {
            let rev = self.tile_rev(&t);
            if have == Some(rev) {
                if !holding {
                    held.push(t);
                }
                continue;
            }
            let started = Instant::now();
            let class = self.class_of(&rights, t);
            if let Some(text) = self.package_for(t, rev, &class) {
                if let Some(c) = self.clients.get_mut(&client) {
                    c.tiles.insert(t);
                }
                self.push(client, Some(Update::AddTiles(vec![t])), Some(text), None);
                keep(
                    &mut self.stats.served_from_cache_us,
                    started.elapsed().as_secs_f64() * 1e6,
                );
                continue;
            }
            // Phase 13: a tile to make takes from the client's budget and
            // the server's; over either, not made now (asked again later).
            let busy =
                self.building.len() >= self.options.max_building && !self.building.contains_key(&t);
            let allowed = !busy
                && self
                    .clients
                    .get_mut(&client)
                    .is_some_and(|c| c.tile_budget.take());
            if !allowed {
                not_made += 1;
                continue;
            }
            if let Some(c) = self.clients.get_mut(&client) {
                c.waiting.insert(t);
            }
            self.make(t, client)?;
        }
        if not_made > 0 {
            self.stats.tiles_not_made += not_made;
            self.push(
                client,
                None,
                None,
                Some(ServerMsg::Notice {
                    text: format!(
                        "{not_made} tile(s) not made now (more than {} new tiles a second, or \
                         the server is making {} already): ask for them again in a moment",
                        self.options.tiles_per_second, self.options.max_building
                    ),
                }),
            );
        }
        if !held.is_empty() {
            if let Some(c) = self.clients.get_mut(&client) {
                c.tiles.extend(held.iter().copied());
            }
            self.push(client, Some(Update::AddTiles(held)), None, None);
        }
        Ok(())
    }

    /// Has tile `t`'s package made for `client` (and whoever asks
    /// meanwhile).
    fn make(&mut self, t: TileKey, client: u64) -> Result<(), String> {
        let rev = self.tile_rev(&t);
        if let Some(b) = self.building.get_mut(&t)
            && b.rev == rev
        {
            b.waiting.insert(client);
            return Ok(());
        }
        let waiting: BTreeSet<u64> = self
            .building
            .remove(&t)
            .map(|b| b.waiting)
            .unwrap_or_default()
            .into_iter()
            .chain([client])
            .collect();
        self.dispatch(t, waiting, 0)
    }

    /// Sends tile `t` to the packagers (an empty tile made here).
    fn dispatch(&mut self, t: TileKey, waiting: BTreeSet<u64>, tries: u32) -> Result<(), String> {
        let rev = self.tile_rev(&t);
        let bounds = self.grid.bounds(&t.tile());
        // By model: its structures, sections and alignments in the tile.
        type Ids = (Vec<String>, Vec<String>, Vec<String>);
        let mut by_model: BTreeMap<Arc<str>, Ids> = BTreeMap::new();
        if let Some(s) = self.tiles.get(&t) {
            for (model, kind, id) in &s.objects {
                let e = by_model.entry(model.clone()).or_default();
                match kind {
                    Kind::Structure => e.0.push(id.clone()),
                    Kind::Section => e.1.push(id.clone()),
                    Kind::Alignment => e.2.push(id.clone()),
                    _ => {}
                }
            }
        }
        if by_model.is_empty() {
            let text = Arc::new(crate::packager::empty(t, rev, &bounds, &self.case.name));
            self.deliver_built(t, rev, rev, text, waiting);
            return Ok(());
        }
        let mut parts = Vec::new();
        for (model, (structures, sections, alignments)) in by_model {
            let Some(m) = self.models.get_mut(&*model) else {
                continue;
            };
            // The part of its line the tile reads (never a copy of the whole
            // line).
            let line = Arc::new(m.session.drawing_part(
                &structures,
                &sections,
                &alignments,
                crate::packager::NEAR_ALIGNMENTS,
            ));
            parts.push(Part {
                model: model.to_string(),
                line,
                typed: m.session.any_typed(),
                libs_rev: m.libs_rev,
                libs: m.libs(),
                structures,
                sections,
                alignments,
            });
        }
        self.building.insert(
            t,
            Building {
                rev,
                waiting,
                tries,
            },
        );
        self.packager.send(BuildJob {
            tile: t,
            rev,
            bounds,
            parts,
            case: self.case.clone(),
            threads: self.options.solve_threads,
        })
    }

    /// A package made: kept, and given to whoever waits for it.
    fn built(&mut self, b: Built) {
        if self.idle_inflight == Some(b.tile) {
            self.idle_inflight = None;
            self.stats.idle_built += 1;
            self.stats.idle_s += b.seconds;
        }
        let Some(building) = self.building.remove(&b.tile) else {
            return;
        };
        let rev = self.tile_rev(&b.tile);
        keep(&mut self.stats.built_ms, b.seconds * 1e3);
        self.stats.solved += b.solved;
        self.stats.shapes_cached += b.cached;
        if b.rev != rev && building.tries < 5 {
            // Changed while it was made: made again.
            if let Err(e) = self.dispatch(b.tile, building.waiting, building.tries + 1) {
                log(&format!("tile {}: {e}", b.tile));
            }
            return;
        }
        self.deliver_built(b.tile, b.rev, rev, Arc::new(b.text), building.waiting);
    }

    fn deliver_built(
        &mut self,
        t: TileKey,
        made_at: Position,
        rev: Position,
        text: Arc<Utf8Bytes>,
        waiting: BTreeSet<u64>,
    ) {
        // A package nobody waits for (the idle solve) is kept while the
        // packages take less than half their bound: it never pushes out
        // what clients asked for.
        let kept =
            !waiting.is_empty() || self.packages.bytes() < (self.options.packages_mb << 20) / 2;
        if made_at == rev && kept {
            let bytes = text.len();
            self.packages.put((t, rev, whole()), text.clone(), bytes);
        }
        for client in waiting {
            let wanted = self
                .clients
                .get_mut(&client)
                .is_some_and(|c| c.waiting.remove(&t));
            if !wanted {
                continue;
            }
            // Phase 7: in the client's rights class.
            let Some(rights) = self.client_rights(client) else {
                continue;
            };
            let class = self.class_of(&rights, t);
            let text = if class.is_empty() {
                text.clone()
            } else {
                match self.package_for(t, rev, &class) {
                    Some(p) if made_at == rev => p,
                    _ => self.filtered(&text, &class),
                }
            };
            if let Some(c) = self.clients.get_mut(&client) {
                c.tiles.insert(t);
            }
            self.push(client, Some(Update::AddTiles(vec![t])), Some(text), None);
            if made_at != rev {
                self.push(
                    client,
                    None,
                    None,
                    Some(ServerMsg::TilesChanged {
                        tiles: vec![t],
                        at: rev,
                        reason: "it kept changing while it was made: read it again".into(),
                    }),
                );
            }
        }
    }

    /// The changes after `since` touching client `client`'s interest (its
    /// models and routes; its tiles too unless `models_only`), in order.
    fn catch_up(&mut self, client: u64, since: Position, models_only: bool) -> Result<(), String> {
        if since > self.position {
            return Err(format!(
                "position {since} is ahead of the server's ({}): join again",
                self.position
            ));
        }
        let Some(c) = self.clients.get(&client) else {
            return Err("not joined".into());
        };
        let models: Vec<String> = c.model.iter().cloned().collect();
        let routes: Vec<String> = c.routes.iter().cloned().collect();
        let tiles: Vec<i64> = if models_only {
            Vec::new()
        } else {
            c.tiles.iter().filter_map(|t| tile_key(&t.tile())).collect()
        };
        let limit = self.options.catch_up_max;
        let rows = self
            .net
            .stream_after(
                since.seq,
                since.step as i32,
                &models,
                &routes,
                &tiles,
                limit as i64 + 1,
            )
            .map_err(|e| e.to_string())?;
        let incomplete = rows.len() > limit;
        let mut changes = Vec::new();
        // Phase 7: a change is caught up as it is only by a client seeing
        // its whole line (its operation may name, or have moved, what the
        // client may not see — then or now); the others read their tiles
        // it touched again (through the filter).
        let rights = self.client_rights(client).ok_or("not joined")?;
        let held: BTreeSet<TileKey> = self
            .clients
            .get(&client)
            .map(|c| c.tiles.clone())
            .unwrap_or_default();
        let mut again: BTreeSet<TileKey> = BTreeSet::new();
        for r in rows.into_iter().take(limit) {
            if !rights.sees_everything() && !rights.sees_whole_line(&r.line) {
                for k in &r.tiles {
                    let t = TileKey::of(&ohl_store_pg::stream::tile_of_key(*k));
                    if held.contains(&t) {
                        again.insert(t);
                    }
                }
                continue;
            }
            changes.push(Change {
                model: r.line,
                user: r.user,
                op: serde_json::from_str(&r.op).map_err(|e| format!("stream {}: {e}", r.seq))?,
                line: r.branch,
                seq: r.log_seq,
                first: r.first_seq,
                at: Position {
                    seq: r.seq,
                    step: r.step.max(0) as u32,
                },
                tiles: r
                    .tiles
                    .iter()
                    .map(|k| TileKey::of(&ohl_store_pg::stream::tile_of_key(*k)))
                    .collect(),
                routes: r.routes,
            });
        }
        let seen = changes.iter().map(|c| c.at).max();
        self.push(
            client,
            seen.map(Update::Seen),
            None,
            Some(ServerMsg::CatchUp {
                from: since,
                to: self.position,
                changes,
                incomplete,
            }),
        );
        if !again.is_empty() {
            self.push(
                client,
                Some(Update::Seen(self.position)),
                None,
                Some(ServerMsg::TilesChanged {
                    tiles: again.into_iter().collect(),
                    at: self.position,
                    reason: "changed while you were away: read these tiles again".into(),
                }),
            );
        }
        Ok(())
    }

    fn leave(&mut self, client: u64, user: &str) {
        self.forget_checks(client);
        self.drop_transfers(client);
        self.forget_held(client);
        if let Some(c) = self.clients.remove(&client) {
            for t in c.waiting {
                if let Some(b) = self.building.get_mut(&t) {
                    b.waiting.remove(&client);
                }
            }
            let _ = c.user;
        }
        self.common.leave(user);
    }

    /// When the idle solve may make its next tile (none: nothing to make,
    /// one being made, or switched off).
    fn idle_due(&self) -> Option<Instant> {
        (self.options.idle_solve
            && !self.stats.idle_full
            && self.idle_inflight.is_none()
            && !self.idle_todo.is_empty())
        .then(|| (self.last_busy + self.options.idle_after).max(Instant::now()))
    }

    /// The idle solve (phase 6; decided 2026-11-19: the context case solved
    /// ahead when the server is idle, low priority, its memory bounded):
    /// while no client's job came for [`NetOptions::idle_after`] and no
    /// tile a client asked for is being made, the next tile not kept at
    /// its revision is made — one at a time, so a client's tile waits for
    /// one at most. Its sections' shapes are kept (their own bound); it
    /// stops when they reach nine tenths of it.
    fn idle_step(&mut self) {
        if !self.options.idle_solve
            || self.stats.idle_full
            || self.idle_inflight.is_some()
            || !self.building.is_empty()
            || self.last_busy.elapsed() < self.options.idle_after
        {
            return;
        }
        let (_, shape_bytes, _, _) = self.packager.caches.shapes_size();
        if shape_bytes > (self.options.shapes_mb << 20) / 10 * 9 {
            self.stats.idle_full = true;
            log("the idle solve stopped: its shapes reached their bound");
            return;
        }
        while let Some(t) = self.idle_todo.pop_front() {
            let rev = self.tile_rev(&t);
            if self.packages.contains(&(t, rev, whole()))
                || self.tiles.get(&t).is_none_or(|s| s.objects.is_empty())
            {
                continue;
            }
            if self.stats.idle_from.is_none() {
                self.stats.idle_from = Some(self.born.elapsed().as_secs_f64());
            }
            self.idle_inflight = Some(t);
            if let Err(e) = self.dispatch(t, BTreeSet::new(), 0) {
                self.idle_inflight = None;
                log(&format!("the idle solve, tile {t}: {e}"));
            }
            return;
        }
        if self.stats.idle_done.is_none() && self.stats.idle_from.is_some() {
            let at = self.born.elapsed().as_secs_f64();
            self.stats.idle_done = Some(at);
            log(&format!(
                "the idle solve: {} tiles made in {:.1} s of the packagers' time",
                self.stats.idle_built, self.stats.idle_s
            ));
        }
    }

    fn probe(&mut self, what: Probe) -> Result<String, String> {
        match what {
            Probe::Stats => {
                let (shapes, shape_bytes, hits, asked) = self.packager.caches.shapes_size();
                let objects: usize = self.placed.len();
                let mut stats = serde_json::json!({
                    "start_s": self.stats.start_s,
                    "models": self.models.len(),
                    "tiles": self.tiles.len(),
                    "tiled_objects": objects,
                    "position": self.position.to_string(),
                    "clients": self.clients.len(),
                    "packages": self.packages.len(),
                    "packages_bytes": self.packages.bytes(),
                    "shapes": shapes,
                    "shapes_bytes": shape_bytes,
                    "shapes_hits": hits,
                    "shapes_asked": asked,
                    "solved": self.stats.solved,
                    "shapes_cached": self.stats.shapes_cached,
                    "applied_ms": self.stats.applied_ms,
                    "built_ms": self.stats.built_ms,
                    "served_from_cache_us": self.stats.served_from_cache_us,
                    "replica_ms": self.stats.replica_ms,
                    "rows_ms": self.stats.rows_ms,
                    "idle_built": self.stats.idle_built,
                    "idle_s": self.stats.idle_s,
                    "idle_from_s": self.stats.idle_from,
                    "idle_done_s": self.stats.idle_done,
                    "idle_full": self.stats.idle_full,
                    "idle_left": self.idle_todo.len(),
                    "rights_rev": self.rights.rev,
                    "rights_users": self.rights.users.len(),
                    "rights_assignments": self.rights.assignments.len(),
                    "rights_check_us": self.stats.rights_check_us,
                    "rights_class_us": self.stats.rights_class_us,
                    "rights_filter_us": self.stats.rights_filter_us,
                    "rights_change_us": self.stats.rights_change_us,
                    "rights_compile_us": self.stats.rights_compile_us,
                    "places": self.models.values().map(|m| m.places.len()).sum::<usize>(),
                    "scoped_ms": self.scoped.ms,
                    "heavy_wait_ms": self.stats.heavy_wait_ms,
                    "heavy_refused": self.stats.heavy_refused,
                    "tiles_not_made": self.stats.tiles_not_made,
                    "check_snapshot_ms": self.stats.check_snapshot_ms,
                    "export_plan_ms": self.stats.export_plan_ms,
                    "bundle_plan_ms": self.stats.bundle_plan_ms,
                });
                stats["follow_us"] = serde_json::json!(self.stats.follow_us);
                stats["rows_sets"] = serde_json::json!(self.stats.rows_sets);
                stats["rows_whole"] = serde_json::json!(self.stats.rows_whole);
                stats["rows_routes"] = serde_json::json!(self.stats.rows_routes);
                stats["rows_why"] = serde_json::json!(self.stats.rows_why);
                stats["at_large"] = serde_json::json!(self.stats.at_large);
                stats["rows_taken"] = serde_json::json!(self.stats.rows_taken);
                stats["rows_given"] = serde_json::json!(self.stats.rows_given);
                stats["told_us"] = serde_json::json!(self.stats.told_us);
                stats["lines_awake"] = (self.models.values())
                    .map(|m| m.session.lines_awake())
                    .sum::<usize>()
                    .into();
                stats["branches_read"] = (self.models.values())
                    .map(|m| m.session.branches_read())
                    .sum::<usize>()
                    .into();
                stats["branches_reading"] = (self.reading.len() + self.first_reads.len()).into();
                // (Apart: the macro's recursion limit.)
                stats["not_kept_ms"] = self.stats.not_kept.iter().map(|x| x.0).collect();
                stats["not_kept_put_back"] = self.stats.not_kept.iter().map(|x| x.1).collect();
                stats["pins_plan_ms"] = serde_json::json!(self.stats.pins_plan_ms);
                stats["pins_in_place"] = serde_json::json!(self.stats.pins_in_place);
                stats["last_change_tiles"] = serde_json::json!(self.stats.last_change_tiles);
                stats["libs_rev"] = self
                    .models
                    .iter()
                    .map(|(c, m)| (c.clone(), serde_json::json!(m.libs_rev)))
                    .collect::<serde_json::Map<String, serde_json::Value>>()
                    .into();
                Ok(stats.to_string())
            }
            Probe::Area(b) => {
                let started = Instant::now();
                let area = Bounds::new([b[0], b[1]], [b[2], b[3]]);
                let tiles = self.tiles_of(&area);
                let mut objects = 0usize;
                let mut held = 0usize;
                for t in &tiles {
                    if let Some(s) = self.tiles.get(t) {
                        held += 1;
                        objects += s.objects.len();
                    }
                }
                Ok(serde_json::json!({
                    "tiles": tiles.len(),
                    "tiles_with_objects": held,
                    "objects": objects,
                    "us": started.elapsed().as_secs_f64() * 1e6,
                })
                .to_string())
            }
            Probe::Compare(code) => {
                let store = self.net.store(&code).map_err(|e| e.to_string())?;
                let mut fresh =
                    Session::open_on(Box::new(store), &code).map_err(|e| e.to_string())?;
                let m = self
                    .models
                    .get_mut(&code)
                    .ok_or_else(|| format!("no model {code}"))?;
                m.session.check_kept()?;
                let keys: Vec<(Kind, String)> = m.session.object_keys().cloned().collect();
                let theirs: Vec<(Kind, String)> = fresh.object_keys().cloned().collect();
                if keys != theirs {
                    return Err("the objects kept differ from those read again".into());
                }
                for (k, id) in &keys {
                    if m.session.object_value(*k, id) != fresh.object_value(*k, id) {
                        return Err(format!(
                            "{} {id} differs from the one read again",
                            k.as_str()
                        ));
                    }
                }
                if m.session.stale_routes().ok() != fresh.stale_routes().ok() {
                    return Err("the routes out of date differ from those read again".into());
                }
                if m.session.line() != fresh.line() {
                    return Err("the line kept differs from the one read again".into());
                }
                if m.uses != nr::uses_cache(&fresh) {
                    return Err("the uses kept differ from those read again".into());
                }
                if !m.places.same(&Places::of_session(&mut fresh)) {
                    return Err("the places kept differ from those read again".into());
                }
                self.check_indexes(&code)?;
                Ok("{}".into())
            }
            Probe::FailNextCommit => {
                self.stats.fail_next = Some((Step::Commit, false));
                Ok("{}".into())
            }
            #[cfg(test)]
            Probe::FailAt(step, crash) => {
                self.stats.fail_next = Some((step, crash));
                Ok("{}".into())
            }
            #[cfg(test)]
            Probe::MergesWhole(whole) => {
                self.stats.merges_whole = whole;
                Ok("{}".into())
            }
            #[cfg(test)]
            Probe::Copies => Ok(self.copies.display().to_string()),
            Probe::ClearCaches => {
                self.packages.clear();
                self.packager.caches.clear();
                Ok("{}".into())
            }
            Probe::Reload(code) => {
                if !self.models.contains_key(&code) {
                    return Err(format!("no model {code}"));
                }
                let started = Instant::now();
                self.reload(&code);
                let reload_s = started.elapsed().as_secs_f64();
                let m = &self.models[&code];
                let objects = m.session.object_keys().count();
                let started = Instant::now();
                let plugins = crate::server::proposed_set(&m.session)?;
                let plugins_s = started.elapsed().as_secs_f64();
                Ok(serde_json::json!({
                    "reload_s": reload_s,
                    "objects": objects,
                    "plugins_s": plugins_s,
                    "plugins": plugins.plugins.len(),
                })
                .to_string())
            }
        }
    }

    /// Runs `f`; a panic inside it (a bug) is refused instead of stopping
    /// the server, and every model read again from the database. While they
    /// could not be read again, `f` is refused.
    fn guarded<T>(
        &mut self,
        what: &str,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.unread {
            self.recover();
        }
        if self.unread {
            return Err(crate::server::not_read_again(what));
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut *self))) {
            Ok(r) => r,
            Err(_) => {
                log(&format!(
                    "{what} failed inside the server (a bug): refused; the network is read again"
                ));
                let _ = self.net.roll_back_unit();
                self.recover();
                Err(format!(
                    "{what}: refused, an internal error of the server (it keeps running)"
                ))
            }
        }
    }

    /// After a job failed inside: the models as the database holds them.
    fn recover(&mut self) {
        let read = self.load();
        self.unread = read.is_err();
        if let Err(e) = read {
            log(&format!("reading the network again: {e}"));
        }
    }
}

/// Phase 13: why a check, export or bundle of `user` does not join the
/// queue of the users `waiting` (at most `max`): one of theirs waits, or
/// the queue is full.
pub(crate) fn heavy_refusal(waiting: &[&str], max: usize, user: &str) -> Option<String> {
    if waiting.contains(&user) {
        Some(format!(
            "{user}: a check or export of yours waits already — one at a time"
        ))
    } else if waiting.len() >= max {
        Some(format!(
            "the server is busy with {} checks or exports: try again in a minute",
            waiting.len()
        ))
    } else {
        None
    }
}

/// Phase 13: a working set's picks within [`MAX_PICKS`].
fn check_picks(spec: &WorkingSetSpec) -> Result<(), String> {
    if spec.picks.len() > MAX_PICKS {
        return Err(format!(
            "{} picks: a working set has at most {MAX_PICKS}",
            spec.picks.len()
        ));
    }
    Ok(())
}

impl NetHost {
    /// Phase 13: who joins — a sign-in already checked (its subject mapped
    /// to `user` by a network admin), or `user`'s personal access code of
    /// the current generation, not expired (`Ok(true)`), or the general
    /// invitation's (`Ok(false)`: admits nobody on a network) — and not
    /// connected already.
    fn check_join(
        &mut self,
        user: &str,
        code: &str,
        identity: Option<&(String, String)>,
    ) -> Result<bool, String> {
        crate::check_name(user)?;
        let personal = match identity {
            Some((issuer, subject)) => {
                let mapped = self
                    .net
                    .identity_user(issuer, subject)
                    .map_err(|e| e.to_string())?;
                if mapped.as_deref() != Some(user) {
                    let why = match mapped {
                        Some(_) => "this sign-in is another user's: join under your own name",
                        None => {
                            "this sign-in is not mapped to a user of this network: ask a \
                             network admin (ohl network rights map-identity)"
                        }
                    };
                    self.audit_refused(user, &format!("sign-in {subject} of {issuer}"), why);
                    return Err(why.into());
                }
                true
            }
            None => {
                let generation = self.generations.get(user).copied().unwrap_or(0);
                match self
                    .common
                    .keys
                    .check_personal(user, code, generation, crate::utc_day(0))
                {
                    Ok(()) => true,
                    Err(crate::CodeRefusal::Wrong) => {
                        if crate::same_code(code, &self.common.keys.code(None)) {
                            false
                        } else {
                            return Err(crate::server::WRONG_CODE.into());
                        }
                    }
                    Err(crate::CodeRefusal::Withdrawn) => {
                        let why = "this invitation was reissued since (the older ones are \
                                   refused): ask a network admin for your new one";
                        self.audit_refused(user, "join", why);
                        return Err(why.into());
                    }
                    Err(crate::CodeRefusal::Expired(day)) => {
                        let why = format!(
                            "this invitation expired on {}-{:02}-{:02}: ask a network admin for a \
                             new one",
                            day / 10_000,
                            day / 100 % 100,
                            day % 100
                        );
                        self.audit_refused(user, "join", &why);
                        return Err(why);
                    }
                }
            }
        };
        if self.common.peers.contains_key(user) {
            return Err(format!("{user} is connected already"));
        }
        Ok(personal)
    }

    /// Phase 13: `user`'s personal access code (their generation; valid
    /// `days` days, or the server's `invite_days`); refused for who is not
    /// a user of the network.
    fn personal_code(&mut self, user: &str, days: Option<u32>) -> Result<String, String> {
        self.refresh_rights();
        if !self.rights.users.contains_key(user) {
            return Err(format!("no user {user} on this network"));
        }
        let generation = self.generations.get(user).copied().unwrap_or(0);
        let until = days
            .or(self.options.invite_days)
            .map(|d| crate::utc_day(i64::from(d)));
        Ok(self.common.keys.personal_code(user, generation, until))
    }

    /// Whether long work `ask` may start now: a check waits while the
    /// checks' worker runs one, a client's export or bundle while the
    /// exports' thread works on one (the jobs go on meanwhile).
    fn may_start(&self, ask: &NetAsk) -> bool {
        match ask {
            NetAsk::Check { .. } => !(self.check_running && self.worker.is_some()),
            NetAsk::Export { .. } | NetAsk::Import { .. } => !self.exports.client_running(),
            _ => true,
        }
    }

    /// Phase 13: a check, export or bundle put in the queue (answered
    /// when done, on the client's own queue): one per user waiting, at
    /// most `max_heavy_queue` in all; its parameters refused at once.
    fn enqueue_heavy(&mut self, client: u64, user: &str, ask: NetAsk) -> Result<(), String> {
        if !self.clients.contains_key(&client) {
            return Err("not joined (let go): join again".into());
        }
        match &ask {
            NetAsk::Check {
                check, working_set, ..
            } => {
                scoped::check_parameters(check)?;
                if let Some(w) = working_set {
                    check_picks(w)?;
                }
            }
            NetAsk::Export {
                working_set, reach, ..
            } => {
                check_picks(working_set)?;
                if let Some(r) = reach
                    && !(r.is_finite() && *r > 0.0 && *r <= offline::MAX_REACH)
                {
                    return Err(format!(
                        "the checks' reach of an export: more than 0 m and at most {} m",
                        offline::MAX_REACH
                    ));
                }
            }
            _ => {}
        }
        let waiting: Vec<&str> = self.heavy.iter().map(|h| h.user.as_str()).collect();
        if let Some(why) = heavy_refusal(&waiting, self.options.max_heavy_queue, user) {
            self.stats.heavy_refused += 1;
            return Err(why);
        }
        self.heavy.push_back(Heavy {
            client,
            user: user.to_owned(),
            ask,
            queued: Instant::now(),
        });
        Ok(())
    }
}

impl NetHost {
    /// The line client `client` follows (whole, or its working set's).
    fn followed(&self, client: u64) -> Option<String> {
        let c = self.clients.get(&client)?;
        c.model
            .clone()
            .or_else(|| c.ws.as_ref().map(|w| w.spec.model.clone()))
    }

    /// 2026-12-08: a client's plugins reported again: its status on line
    /// `model` (default: the one it follows) sent.
    fn plugins_reported(
        &mut self,
        client: u64,
        model: Option<String>,
        have: Vec<crate::PluginHave>,
    ) -> Result<(), String> {
        let model = model.or_else(|| self.followed(client));
        let Some(c) = self.clients.get_mut(&client) else {
            return Err("not joined (let go): join again".into());
        };
        c.plugins = have.clone();
        // The set of a line, to who sees something of it.
        let rights = self
            .client_rights(client)
            .ok_or("not joined (let go): join again")?;
        let model = model.filter(|m| self.line_seen(&rights, m).is_ok());
        if let Some(m) = model.and_then(|m| self.models.get(&m)) {
            let status = crate::plugin_gate::status(Some(&m.code), &m.plugins, &have);
            self.push(
                client,
                None,
                None,
                Some(ServerMsg::Plugins(Box::new(status))),
            );
        }
        Ok(())
    }

    /// 2026-12-08: line `model`'s plugin set looked at or changed by `by`
    /// (who manages rights on the line, or the network); the clients on
    /// the line checked again and told (read-only while not matching).
    pub(super) fn plugin_set_job(
        &mut self,
        by: Option<&str>,
        model: Option<&str>,
        change: &crate::PluginChange,
    ) -> Result<crate::PluginSetView, String> {
        let by = by.ok_or("a network's plugin set is changed by its admins")?;
        let model = model.ok_or("name the line whose plugin set it is")?;
        let rights = self.rights_of(by);
        self.line_seen(&rights, model)?;
        if !rights.allows(Permission::ManageRights, &Target::Line(model)) {
            let why = format!(
                "{by} may not see or change line {model}'s plugin set: the route admins of the \
                 whole line and network admins only"
            );
            self.audit_refused(by, &format!("plugin set of line {model}"), &why);
            return Err(why);
        }
        let m = self.models.get_mut(model).expect("checked");
        let named = m.session.named_plugins().map_err(|e| e.to_string())?;
        let mut done = String::new();
        if !change.is_view() {
            let mut set = m.plugins.clone();
            done =
                crate::plugin_gate::apply_change(&mut set, change, by, &m.plugins_refused, &named)?;
            if set != m.plugins {
                m.session.set_plugin_set(&set).map_err(|e| e.to_string())?;
                m.plugins = set;
                if let Err(e) = self
                    .net
                    .audit(by, "plugin_set", &format!("line:{model}"), &done)
                {
                    log(&format!("the audit: {e}"));
                }
                log(&format!("{by} changed line {model}'s plugin set: {done}"));
                let on: Vec<u64> = self
                    .clients
                    .keys()
                    .copied()
                    .filter(|c| self.followed(*c).as_deref() == Some(model))
                    .collect();
                for c in on {
                    let have = self.clients[&c].plugins.clone();
                    let m = &self.models[model];
                    let status = crate::plugin_gate::status(Some(model), &m.plugins, &have);
                    self.push(c, None, None, Some(ServerMsg::Plugins(Box::new(status))));
                }
            }
        }
        let m = &self.models[model];
        let connected = self
            .clients
            .iter()
            .filter(|(c, _)| self.followed(**c).as_deref() == Some(model))
            .map(|(_, c)| (c.user.clone(), m.plugins.check(&c.plugins).is_empty()))
            .collect();
        Ok(crate::plugin_gate::view(
            Some(model),
            &m.plugins,
            &named,
            connected,
            &m.plugins_refused,
            done,
        ))
    }
}

impl NetHost {
    /// The line client `client` may hold a soft lock on: the one it
    /// follows, its `user` editing `target` there.
    fn may_lock(&mut self, client: u64, user: &str, target: &str) -> Result<String, String> {
        self.refresh_rights();
        let c = self
            .clients
            .get(&client)
            .ok_or("not joined (let go): join again")?;
        if c.see_as.is_some() {
            return Err("seeing as another user: nothing is held so".into());
        }
        let code = self
            .followed(client)
            .ok_or("follow a line first: a lock is on an object of it")?;
        let mut parts = target.splitn(3, ':');
        let (Some(branch), Some(kind), Some(id)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err("a lock names a branch, a kind and an id".into());
        };
        let kind = Kind::parse(kind).map_err(|e| e.to_string())?;
        let rights = self.rights_of(user);
        self.line_seen(&rights, &code)?;
        let Model {
            session, places, ..
        } = self.models.get_mut(&code).expect("seen");
        nr::check_lock(&rights, &code, session, places, branch, kind, id)?;
        Ok(code)
    }
}

impl Host for NetHost {
    fn common(&mut self) -> &mut Common {
        &mut self.common
    }

    fn lock_on(&mut self, client: u64, user: &str, target: &str) -> Result<String, String> {
        self.guarded("a soft lock", |h| h.may_lock(client, user, target))
    }

    fn handle(&mut self, job: Job) {
        if !matches!(
            job,
            Job::Built(_)
                | Job::Probe { .. }
                | Job::Checked(_)
                | Job::Exported(_)
                | Job::AdminDone { .. }
                | Job::Branches { .. }
                | Job::LinesStep
                | Job::Backgrounds
        ) {
            self.last_busy = Instant::now();
            // Phase 7: rights an admin changed hold from the next job on.
            if !matches!(job, Job::Leave { .. }) {
                self.refresh_rights();
            }
        }
        match job {
            Job::Join {
                client,
                user,
                code,
                options,
                reply,
            } => {
                self.refused_status = None;
                let joined = self
                    .guarded("joining", |h| h.join(client, &user, &code, options))
                    .map_err(|reason| crate::server::Refusal {
                        reason,
                        plugins: self.refused_status.take(),
                    });
                if joined.is_err() {
                    self.clients.remove(&client);
                }
                let _ = reply.send(joined);
            }
            Job::Plugins {
                client,
                model,
                have,
                reply,
                ..
            } => {
                let _ = reply.send(self.plugins_reported(client, model, have));
            }
            Job::PluginSet {
                by,
                model,
                change,
                reply,
            } => {
                let _ = reply.send(self.guarded("the plugin set", |h| {
                    h.plugin_set_job(by.as_deref(), model.as_deref(), &change)
                }));
            }
            Job::Request {
                client,
                user,
                id,
                op,
                line,
                model,
                reply,
            } => {
                let what = op.describe();
                let _ = reply
                    .send(self.guarded(&what, |h| h.request(client, &user, id, op, line, model)));
            }
            Job::Leave { client, user } => self.leave(client, &user),
            Job::Scene { reply, .. } => {
                let _ = reply.send(Err(
                    "a network's server sends tiles, not a scene: ask for tiles".into(),
                ));
            }
            Job::Interest {
                client,
                routes,
                tiles,
                reply,
            } => {
                let _ =
                    reply.send(self.guarded("the interest", |h| h.interest(client, routes, tiles)));
            }
            Job::Catch {
                client,
                since,
                reply,
            } => {
                let _ =
                    reply.send(self.guarded("the catch-up", |h| h.catch_up(client, since, false)));
            }
            Job::Net {
                client,
                user,
                ask,
                reply,
            } => {
                let done = if ask.is_heavy() {
                    self.guarded("the working set", |h| h.enqueue_heavy(client, &user, ask))
                } else {
                    self.guarded("the working set", |h| h.net_ask(client, &user, ask))
                };
                let _ = reply.send(done);
            }
            Job::Invitation { user, days, reply } => {
                let _ = reply.send(self.personal_code(&user, days));
            }
            Job::Admin {
                client,
                user,
                id,
                ask,
                reply,
            } => {
                let what = ask.describe();
                let done = self.guarded(&format!("the admin's {what}"), |h| {
                    h.admin(client, &user, id, ask)
                });
                let _ = reply.send(done);
            }
            Job::AdminDone { client, id, result } => {
                self.push(client, None, None, Some(ServerMsg::Admin { id, result }));
            }
            Job::Branches { model } => self.read_branches_step(&model),
            Job::LinesSeen { client } => {
                let _ = self.guarded("the lines a background is shown along", |h| {
                    #[cfg(test)]
                    let started = Instant::now();
                    h.lines_asked(client);
                    #[cfg(test)]
                    lines::watched::HELD.lock().unwrap().push(started.elapsed());
                    Ok(())
                });
            }
            Job::LinesStep => {
                let _ = self.guarded("the lines a background is shown along", |h| {
                    #[cfg(test)]
                    let started = Instant::now();
                    h.lines_step();
                    #[cfg(test)]
                    lines::watched::HELD.lock().unwrap().push(started.elapsed());
                    Ok(())
                });
            }
            Job::Backgrounds => {
                let backgrounds = self.fetch.kinds();
                self.common
                    .broadcast(ServerMsg::Backgrounds { backgrounds });
            }
            Job::Built(b) => self.built(*b),
            Job::Checked(done) => {
                let _ = self.guarded("the check", |s| {
                    s.finish_check(*done);
                    Ok(())
                });
            }
            Job::Exported(back) => {
                let _ = self.guarded("the offline working set", |s| {
                    s.exported(*back);
                    Ok(())
                });
            }
            Job::Offline {
                user,
                what:
                    crate::server::OfflineJob::Export {
                        working_set,
                        reach,
                        out,
                    },
                reply,
            } if self.exports.on_thread() => {
                // Phase 14: written on the exports' thread, answered when
                // it comes back.
                if !self.rights.active(&user) {
                    let _ = reply.send(Err(format!("{user} is not a user of this network")));
                } else {
                    let rights = self.rights_of(&user);
                    self.start_command_export(&user, rights, working_set, reach, out, reply);
                }
            }
            Job::Offline {
                user,
                what: crate::server::OfflineJob::Import { bundle, branch },
                reply,
            } if self.exports.on_thread() => {
                // Its branch's line made ready on the exports' thread,
                // answered when applied.
                if !self.rights.active(&user) {
                    let _ = reply.send(Err(format!("{user} is not a user of this network")));
                } else {
                    let rights = self.rights_of(&user);
                    self.start_command_bundle(&user, rights, *bundle, branch, reply);
                }
            }
            Job::Offline { user, what, reply } => {
                let done = self.guarded("the offline working set", |h| {
                    let rights = h.rights_of(&user);
                    if !h.rights.active(&user) {
                        return Err(format!("{user} is not a user of this network"));
                    }
                    match what {
                        crate::server::OfflineJob::Export {
                            working_set,
                            reach,
                            out,
                        } => h
                            .offline_export(&user, &rights, working_set, reach, &out)
                            .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string())),
                        crate::server::OfflineJob::Import { bundle, branch } => h
                            .offline_import(&user, &rights, *bundle, branch)
                            .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string())),
                        crate::server::OfflineJob::ImportBranches { file } => {
                            let name = file
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            h.import_branches(&user, &rights, &file, &name)
                                .and_then(|r| serde_json::to_value(r).map_err(|e| e.to_string()))
                        }
                    }
                    .map_err(|e| h.sanitise(&rights, &e))
                });
                let _ = reply.send(done);
            }
            Job::Probe { what, reply } => {
                let _ = reply.send(self.probe(what));
            }
            #[cfg(test)]
            Job::Panic { reply } => {
                let _ = reply.send(self.guarded("a test", |_| -> Result<(), String> {
                    panic!("a job failing inside the authority")
                }));
            }
            Job::Presence { .. }
            | Job::Lock { .. }
            | Job::Unlock { .. }
            | Job::Peers { .. }
            | Job::Stop => {}
        }
    }

    fn let_go(&mut self) {
        for m in self.models.values_mut() {
            if let Err(e) = m.session.rest_lines(BRANCH_UNUSED, BRANCHES_AWAKE) {
                log(&format!(
                    "{}: letting go of the branches not used: {e}",
                    m.code
                ));
            }
        }
    }

    fn deferred(&self) -> bool {
        self.heavy.iter().any(|h| self.may_start(&h.ask))
    }

    fn deferred_overdue(&self) -> bool {
        self.heavy_started.elapsed() >= HEAVY_MAX_WAIT
            && self
                .heavy
                .iter()
                .find(|h| self.may_start(&h.ask))
                .is_some_and(|h| h.queued.elapsed() >= HEAVY_MAX_WAIT)
    }

    fn run_deferred(&mut self) {
        self.heavy_started = Instant::now();
        // The first in the queue that may start (phase 14: a check behind
        // an export being written goes on, and the other way round).
        let Some(k) = self.heavy.iter().position(|h| self.may_start(&h.ask)) else {
            return;
        };
        let Some(h) = self.heavy.remove(k) else {
            return;
        };
        if !self.clients.contains_key(&h.client) {
            return;
        }
        self.last_busy = Instant::now();
        self.refresh_rights();
        keep(
            &mut self.stats.heavy_wait_ms,
            h.queued.elapsed().as_secs_f64() * 1e3,
        );
        let (client, user) = (h.client, h.user.clone());
        // Phase 13: a check on the worker (its snapshot taken here).
        if self.worker.is_some()
            && let NetAsk::Check {
                id,
                working_set,
                check,
            } = h.ask
        {
            let started = self.guarded("the check", |s| {
                s.start_check(client, id, working_set, check)
            });
            if let Err(e) = started {
                let result = Err(match self.client_rights(client) {
                    Some(r) => self.sanitise(&r, &e),
                    None => e,
                });
                self.push(
                    client,
                    None,
                    None,
                    Some(ServerMsg::CheckResult { id, result }),
                );
            }
            return;
        }
        // Phase 14: an export on the exports' thread (decided here).
        if self.exports.on_thread()
            && let NetAsk::Export {
                id,
                working_set,
                reach,
            } = h.ask
        {
            let started = self.guarded("the offline working set", |s| {
                s.start_client_export(client, &user, id, working_set, reach)
            });
            if let Err(e) = started {
                let result = Err(match self.client_rights(client) {
                    Some(r) => self.sanitise(&r, &e),
                    None => e,
                });
                self.push(
                    client,
                    None,
                    None,
                    Some(ServerMsg::WorkingSetExported { id, result }),
                );
            }
            return;
        }
        // A bundle: decided here, its branch's line made ready on the
        // exports' thread, applied here when it comes back.
        if self.exports.on_thread()
            && let NetAsk::Import { id, bundle, branch } = h.ask
        {
            let started = self.guarded("the bundle", |s| {
                s.start_client_bundle(client, &user, id, *bundle, branch)
            });
            if let Err(e) = started {
                let result = Err(match self.client_rights(client) {
                    Some(r) => self.sanitise(&r, &e),
                    None => e,
                });
                self.push(
                    client,
                    None,
                    None,
                    Some(ServerMsg::BundleImported { id, result }),
                );
            }
            return;
        }
        if let Err(text) = self.guarded("the working set", |s| s.net_ask(client, &user, h.ask)) {
            self.push(client, None, None, Some(ServerMsg::Notice { text }));
        }
    }

    fn due(&self) -> Option<Instant> {
        Some(match self.idle_due() {
            Some(idle) => idle.min(self.heartbeat_due),
            None => self.heartbeat_due,
        })
    }

    fn tick(&mut self) {
        if Instant::now() >= self.heartbeat_due {
            // Phase 7: rights changed while nobody asked anything (clients
            // let go within a heartbeat).
            self.refresh_rights();
            let at = self.position;
            self.common.send(Event::to(
                None,
                ServerMsg::Heartbeat { at, last: None },
                To::Heartbeat(at),
            ));
            self.heartbeat_due = Instant::now() + self.options.heartbeat;
        }
        self.idle_step();
    }

    fn stop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.copies);
    }
}

/// What is said of a line of the network the asker sees nothing of, or that
/// there is not.
pub(super) fn no_line() -> String {
    "there is no such line you have access to in this network".into()
}

/// O17, R5: the branch over routes an operation acts on (audited).
fn route_branch_named(op: &Op) -> Option<&str> {
    match op {
        Op::CreateRouteBranch { name, .. }
        | Op::WidenRouteBranch { name, .. }
        | Op::NarrowRouteBranch { name, .. }
        | Op::SetRouteBranchState { name, .. }
        | Op::CloseStage { name, .. }
        | Op::MergeRouteBranch { name, .. }
        | Op::BringInRouteBranch { name, .. }
        | Op::SubmitRouteBranch { name, .. }
        | Op::DecideRouteApproval { name, .. } => Some(name),
        Op::TagRoute { route, .. } => Some(route),
        Op::TakeSnapshot { name, .. } => Some(name),
        _ => None,
    }
}
