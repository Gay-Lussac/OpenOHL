// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A country server's database (ADR-0013, phase 4): every model of the
//! network in one PostgreSQL database with PostGIS.
//!
//! - [`Network`]: a connection to the database — its schema made or
//!   brought forward ([`schema`], numbered migrations; a newer database
//!   refused), the models it holds (`line` table: a model is a design
//!   line, as a project is today), the **writer's lock** (one authority per
//!   database: [`Network::connect_writer`] takes a PostgreSQL advisory lock
//!   and a second writer is refused), the size, the audit.
//! - [`PgStore`]: one model as an [`ohl_session::store::Store`] — a
//!   session opened on it ([`ohl_session::Session::open_on`]) works as on
//!   a project file: commands, undo, redo, branches, versions. Every step
//!   of the session is a transaction (savepoints nested in it).
//! - [`import`]: a project file into the network (`ohl network import`):
//!   the current state of its main project line as one log entry, ids
//!   clashing with other models renamed with the model's code, twin towers
//!   (the same tower in two projects) listed for an admin, a report.
//! - [`export`]: one model as a standalone project file (`.ohl`, today's
//!   format) with a few `network.*` meta keys (`ohl network export`).
//!
//! Ids are unique in the network: a unique index refuses an element of a
//! model's main branch with the id of another model's
//! ([`schema`]). Rights (users, groups, roles, assignments) are kept and
//! changed by [`rights`] (phase 7), evaluated by the session's one
//! function ([`ohl_session::rights`]); point clouds and backgrounds stay in the project files
//! for now (said in the import report).
//!
//! Only the server (and the admin's command line) talks to the database;
//! the connection string comes from the command line or the environment
//! (`OHL_DATABASE_URL`) — never from a project file.

use std::sync::{Arc, Mutex, MutexGuard};

use postgres::types::ToSql;
use postgres::{Client, Row, Statement};

pub mod backup;
pub mod connect;
pub mod export;
pub mod import;
pub mod library;
pub mod offline;
pub mod places;
pub mod rights;
pub mod schema;
mod store;
pub mod stream;
#[cfg(test)]
#[path = "../../../tools/test_temp_dirs.rs"]
mod temp_dirs;
#[cfg(feature = "testing")]
pub mod testing;
pub mod working_sets;

pub use store::PgStore;

/// The advisory lock key of the network's one writer ("ohl-auth").
pub const WRITER_LOCK: i64 = 0x6f68_6c2d_6175_7468;

/// An error of the network's database.
#[derive(Debug, Clone, PartialEq)]
pub enum NetError {
    /// Refused (another writer, a newer schema, a project that cannot come
    /// in, …): the message says why.
    Refused(String),
    /// The database failed.
    Database(String),
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(m) => write!(f, "refused: {m}"),
            Self::Database(m) => write!(f, "network database: {m}"),
        }
    }
}

impl std::error::Error for NetError {}

impl From<postgres::Error> for NetError {
    fn from(e: postgres::Error) -> Self {
        let mut text = db_message(&e);
        // What to do, where it is always the same (2026-12-25).
        if text.contains("extension \"postgis\"") {
            text.push_str(if text.contains("permission denied") {
                " — the database's administrator makes it once, in the network's database: CREATE \
                 EXTENSION postgis;"
            } else {
                " — PostGIS 3 is to be installed beside PostgreSQL on the database's computer"
            });
        }
        Self::Database(text)
    }
}

impl From<ohl_session::SessionError> for NetError {
    fn from(e: ohl_session::SessionError) -> Self {
        match e {
            ohl_session::SessionError::Store(m) => Self::Database(m),
            other => Self::Refused(other.to_string()),
        }
    }
}

/// A database error in words (PostgreSQL's message and detail).
pub(crate) fn db_message(e: &postgres::Error) -> String {
    match e.as_db_error() {
        Some(d) => match d.detail() {
            Some(detail) => format!("{} ({detail})", d.message()),
            None => d.message().to_owned(),
        },
        // With its causes (a TLS handshake: why the certificate was
        // refused).
        None => {
            let mut text = e.to_string();
            let mut cause = std::error::Error::source(e);
            while let Some(c) = cause {
                text.push_str(": ");
                text.push_str(&c.to_string());
                cause = c.source();
            }
            text
        }
    }
}

/// The connection shared by a network and its models' stores, with the
/// steps (savepoints) open on it and the statements prepared.
pub(crate) struct Conn {
    pub(crate) client: Client,
    pub(crate) steps: Vec<String>,
    prepared: std::collections::HashMap<&'static str, Statement>,
    /// Holds the writer's advisory lock ([`WRITER_LOCK`]).
    writer: bool,
    /// Phase 14: the entry ids of the country library's files, by kind
    /// and file, with the SHA-256 of the text they were read from (a
    /// pure function of the text: kept while the text is the same).
    pub(crate) entry_ids: std::collections::HashMap<(String, String), (Vec<u8>, EntryIds)>,
}

/// A country library file's entry ids (phase 14, [`Conn::entry_ids`]).
pub(crate) type EntryIds = std::sync::Arc<std::collections::BTreeSet<String>>;

impl Drop for Conn {
    /// The writer's lock released explicitly when the connection's last
    /// user (the network or one of its models' stores) goes: PostgreSQL
    /// would let it go only once its process for the connection has
    /// ended, a moment after the client closed it, so a writer started
    /// again at once (a server restarted) could be refused. An open
    /// transaction is rolled back first (as closing would); errors are
    /// ignored (a connection already broken loses its lock anyway).
    fn drop(&mut self) {
        if !self.writer || self.client.is_closed() {
            return;
        }
        if !self.steps.is_empty() {
            let _ = self.client.batch_execute("ROLLBACK");
        }
        let _ = self
            .client
            .execute("SELECT pg_advisory_unlock($1)", &[&WRITER_LOCK]);
    }
}

impl Conn {
    /// The statement `sql`, prepared once per connection.
    pub(crate) fn statement(&mut self, sql: &'static str) -> Result<Statement, postgres::Error> {
        if let Some(s) = self.prepared.get(sql) {
            return Ok(s.clone());
        }
        let s = self.client.prepare(sql)?;
        self.prepared.insert(sql, s.clone());
        Ok(s)
    }

    pub(crate) fn query(
        &mut self,
        sql: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Vec<Row>, postgres::Error> {
        let s = self.statement(sql)?;
        self.client.query(&s, params)
    }

    pub(crate) fn query_opt(
        &mut self,
        sql: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Option<Row>, postgres::Error> {
        let s = self.statement(sql)?;
        self.client.query_opt(&s, params)
    }

    pub(crate) fn query_one(
        &mut self,
        sql: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Row, postgres::Error> {
        let s = self.statement(sql)?;
        self.client.query_one(&s, params)
    }

    pub(crate) fn execute(
        &mut self,
        sql: &'static str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<u64, postgres::Error> {
        let s = self.statement(sql)?;
        self.client.execute(&s, params)
    }
}

pub(crate) type Shared = Arc<Mutex<Conn>>;

pub(crate) fn lock(c: &Shared) -> MutexGuard<'_, Conn> {
    c.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A model of the network (a row of `line`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineRow {
    /// Its code (`A`, `L012`): the prefix of renamed ids.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The project file it came from (file name), if imported.
    pub source: String,
    /// Built (pinned to library versions, phase 9).
    pub built: bool,
}

/// A connection to a network's database.
pub struct Network {
    conn: Shared,
    writer: bool,
}

impl std::fmt::Debug for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Network")
            .field("writer", &self.writer)
            .finish_non_exhaustive()
    }
}

impl Network {
    /// Connects to the database at `url` (a PostgreSQL connection string,
    /// e.g. `host=127.0.0.1 port=5432 user=ohl dbname=network`; TLS and
    /// the password as [`connect`] reads them) to read (and to write the
    /// audit): the schema made (an empty database) or brought forward
    /// first — **refused without a recent backup** (phase 13: one newer
    /// than the network's `backup_max_age_hours`, default 24, recorded by
    /// `ohl network backup`; else `ohl network migrate
    /// --i-have-a-backup`) —, a newer one refused.
    pub fn connect(url: &str) -> Result<Self, NetError> {
        let mut net = Self::connect_as_is(url)?;
        net.migrate(Guard::Backup)?;
        Ok(net)
    }

    /// Connects without making or bringing the schema forward (a backup, a
    /// restore, `ohl network migrate`): a newer schema refused; a database
    /// of an older one, or an empty one, read as it is.
    pub fn connect_as_is(url: &str) -> Result<Self, NetError> {
        let client = connect::Target::parse(url)?.connect()?;
        let net = Self {
            conn: Arc::new(Mutex::new(Conn {
                client,
                steps: Vec::new(),
                prepared: std::collections::HashMap::new(),
                entry_ids: std::collections::HashMap::new(),
                writer: false,
            })),
            writer: false,
        };
        let have = net.schema_as_is()?;
        if have > schema::SCHEMA {
            return Err(NetError::Refused(format!(
                "network schema {have} newer than this program's ({})",
                schema::SCHEMA
            )));
        }
        Ok(net)
    }

    /// The schema of the database as it is (0: none yet).
    pub fn schema_as_is(&self) -> Result<i32, NetError> {
        let mut c = lock(&self.conn);
        let exists: bool = c
            .query_one("SELECT to_regclass('public.net_schema') IS NOT NULL", &[])?
            .get(0);
        if !exists {
            return Ok(0);
        }
        Ok(
            c.query_one("SELECT COALESCE(MAX(version), 0) FROM net_schema", &[])?
                .get(0),
        )
    }

    /// Brings the schema forward for `user` (`ohl network migrate`): with a
    /// recent backup recorded, or `i_have_a_backup` (in the audit, the
    /// backup not checked). Returns the schema before and after.
    pub fn migrate_now(
        &mut self,
        user: &str,
        i_have_a_backup: bool,
    ) -> Result<(i32, i32), NetError> {
        let before = self.schema_as_is()?;
        let guard = if i_have_a_backup {
            Guard::Override(user.to_owned())
        } else {
            Guard::BackupBy(user.to_owned())
        };
        self.migrate(guard)?;
        Ok((before, self.schema()?))
    }

    /// Connects as the network's one writer (the authority, an import):
    /// [`Network::connect`], then the writer's advisory lock — refused
    /// while another connection holds it. The lock is released when the
    /// connection's last user is dropped (explicitly, so that a writer
    /// connecting right after is not refused), or goes with the
    /// connection when it breaks.
    pub fn connect_writer(url: &str) -> Result<Self, NetError> {
        let mut net = Self::connect(url)?;
        let got: bool = lock(&net.conn)
            .query_one("SELECT pg_try_advisory_lock($1)", &[&WRITER_LOCK])?
            .get(0);
        if !got {
            return Err(NetError::Refused(
                "another program writes this network (its writer's lock is held): one \
                 authority per database"
                    .into(),
            ));
        }
        net.writer = true;
        lock(&net.conn).writer = true;
        Ok(net)
    }

    /// Whether this connection holds the writer's lock.
    pub fn is_writer(&self) -> bool {
        self.writer
    }

    pub(crate) fn shared(&self) -> Shared {
        self.conn.clone()
    }

    /// Makes or brings the schema forward ([`schema::MIGRATIONS`]), each
    /// migration in a transaction of its own, under a lock so that two
    /// programs starting together do not both migrate. A database of a
    /// newer schema is refused before anything changes; one of an older
    /// schema (not an empty one) is brought forward only as `guard` lets
    /// it (phase 13), in the audit.
    fn migrate(&mut self, guard: Guard) -> Result<(), NetError> {
        let mut c = lock(&self.conn);
        let client = &mut c.client;
        let mut tx = client.transaction()?;
        tx.execute("SELECT pg_advisory_xact_lock($1)", &[&(WRITER_LOCK + 1)])?;
        tx.batch_execute(
            "CREATE TABLE IF NOT EXISTS net_schema (version integer PRIMARY KEY,
                 time timestamptz NOT NULL DEFAULT clock_timestamp(), note text NOT NULL)",
        )?;
        let have: i32 = tx
            .query_one("SELECT COALESCE(MAX(version), 0) FROM net_schema", &[])?
            .get(0);
        if have > schema::SCHEMA {
            return Err(NetError::Refused(format!(
                "network schema {have} newer than this program's ({})",
                schema::SCHEMA
            )));
        }
        // Phase 13: a network holding data is migrated only after a backup.
        let mut audit = None;
        if have > 0 && have < schema::SCHEMA {
            let (user, why) = match &guard {
                Guard::Override(user) => (
                    user.clone(),
                    "--i-have-a-backup: the backup not checked".to_owned(),
                ),
                Guard::Backup | Guard::BackupBy(_) => {
                    let user = match &guard {
                        Guard::BackupBy(u) => u.clone(),
                        _ => "(a program connecting)".to_owned(),
                    };
                    match backup::recent_backup(&mut tx)? {
                        backup::Recent::Yes(text) => (user, format!("the backup of {text}")),
                        backup::Recent::No(why) => {
                            return Err(NetError::Refused(format!(
                                "network schema {have}, this program's {}: a migration needs a \
                                 backup first — {why}; make one (ohl network backup), or say you \
                                 have one (ohl network migrate --i-have-a-backup, in the audit)",
                                schema::SCHEMA
                            )));
                        }
                    }
                }
            };
            audit = Some((user, why));
        }
        for (version, note, sql) in schema::MIGRATIONS {
            if *version <= have {
                continue;
            }
            let mut step = tx.transaction()?;
            step.batch_execute(sql)?;
            step.execute(
                "INSERT INTO net_schema (version, note) VALUES ($1, $2)",
                &[version, note],
            )?;
            step.execute(
                "INSERT INTO net_meta (key, value) VALUES ('schema', $1)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                &[&version.to_string()],
            )?;
            step.commit()?;
        }
        if let Some((user, why)) = audit {
            tx.execute(
                "INSERT INTO audit (user_name, action, target, detail) VALUES ($1, $2, $3, $4)",
                &[
                    &user,
                    &"migrate",
                    &"schema",
                    &format!("network schema {have} brought to {}; {why}", schema::SCHEMA),
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The schema of the database (migrations done).
    pub fn schema(&self) -> Result<i32, NetError> {
        Ok(lock(&self.conn)
            .query_one("SELECT COALESCE(MAX(version), 0) FROM net_schema", &[])?
            .get(0))
    }

    /// Network meta value `key` (`crs`, `grid_size`, `name`, …).
    pub fn meta(&self, key: &str) -> Result<Option<String>, NetError> {
        Ok(lock(&self.conn)
            .query_opt("SELECT value FROM net_meta WHERE key = $1", &[&key])?
            .map(|r| r.get(0)))
    }

    /// Sets network meta value `key`.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), NetError> {
        self.require_writer()?;
        lock(&self.conn).execute(
            "INSERT INTO net_meta (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            &[&key, &value],
        )?;
        Ok(())
    }

    pub(crate) fn require_writer(&self) -> Result<(), NetError> {
        if self.writer {
            Ok(())
        } else {
            Err(NetError::Refused(
                "connected to read only: connect as the network's writer".into(),
            ))
        }
    }

    /// The models, by code.
    pub fn lines(&self) -> Result<Vec<LineRow>, NetError> {
        Ok(lock(&self.conn)
            .query("SELECT id, name, source, built FROM line ORDER BY id", &[])?
            .into_iter()
            .map(|r| LineRow {
                id: r.get(0),
                name: r.get(1),
                source: r.get(2),
                built: r.get(3),
            })
            .collect())
    }

    /// Adds an empty model `code` named `name` (refused when it exists or
    /// the code is not a short code of letters, digits, `_`, `.`, `-`).
    pub fn create_line(&self, code: &str, name: &str, source: &str) -> Result<(), NetError> {
        self.require_writer()?;
        check_code(code)?;
        let mut c = lock(&self.conn);
        if c.query_opt("SELECT 1 FROM line WHERE id = $1", &[&code])?
            .is_some()
        {
            return Err(NetError::Refused(format!(
                "the network has a line {code} already"
            )));
        }
        c.execute(
            "INSERT INTO line (id, name, source) VALUES ($1, $2, $3)",
            &[&code, &name, &source],
        )?;
        Ok(())
    }

    /// Model `code` as a store, to open a session on
    /// ([`ohl_session::Session::open_on`]); refused when the network has
    /// no such model. Writes through it need the writer's connection.
    pub fn store(&self, code: &str) -> Result<PgStore, NetError> {
        if lock(&self.conn)
            .query_opt("SELECT 1 FROM line WHERE id = $1", &[&code])?
            .is_none()
        {
            return Err(NetError::Refused(format!("the network has no line {code}")));
        }
        Ok(PgStore::new(self.shared(), code))
    }

    /// `ohl network init` (O17, C3's question 12, decided 2026-12-10): a
    /// new network made on an empty database — its schema, and the library
    /// kinds a computation reads locked
    /// ([`ohl_session::country::ENFORCED_KINDS`]: changed by requests
    /// granted and releases), in the audit. Refused on a database that
    /// holds a network already: an existing network's unlocked kinds are
    /// never locked silently ([`Network::unenforced_kinds`] lists them).
    /// Returns the kinds locked.
    pub fn init(url: &str, user: &str) -> Result<(Self, Vec<String>), NetError> {
        let mut net = Self::connect_as_is(url)?;
        let have = net.schema_as_is()?;
        if have > 0 {
            return Err(NetError::Refused(format!(
                "a network is there already (schema {have}): its library kinds are left as they \
                 are — lock them one by one (ohl network library lock KIND); ohl network library \
                 status lists those a computation reads and left unlocked"
            )));
        }
        net.migrate(Guard::Override(user.to_owned()))?;
        let mut locked = Vec::new();
        {
            let mut c = lock(&net.conn);
            let mut tx = c.client.transaction()?;
            for kind in ohl_session::country::ENFORCED_KINDS {
                let n = tx.execute(
                    "INSERT INTO lib_kind (kind, locked, by_user, note) VALUES ($1, true, $2, $3)
                     ON CONFLICT (kind) DO NOTHING",
                    &[
                        &kind,
                        &user,
                        &"locked on a new network: a computation reads it (question 12)",
                    ],
                )?;
                if n > 0 {
                    locked.push(kind.to_owned());
                }
            }
            tx.execute(
                "INSERT INTO audit (user_name, action, target, detail) VALUES ($1, $2, $3, $4)",
                &[
                    &user,
                    &"init",
                    &"network",
                    &format!(
                        "network made (schema {}); library kinds locked: {}",
                        schema::SCHEMA,
                        locked.join(", ")
                    ),
                ],
            )?;
            tx.execute(
                "INSERT INTO net_meta (key, value) VALUES ('library_rev', '1')
                 ON CONFLICT (key) DO UPDATE SET value = (net_meta.value::bigint + 1)::text",
                &[],
            )?;
            tx.commit()?;
        }
        Ok((net, locked))
    }

    /// The library kinds a computation reads
    /// ([`ohl_session::country::ENFORCED_KINDS`]) this network leaves
    /// unlocked (question 12: listed, never locked silently; C8's migration
    /// lists them too).
    pub fn unenforced_kinds(&self) -> Result<Vec<String>, NetError> {
        let locked: Vec<String> = lock(&self.conn)
            .query("SELECT kind FROM lib_kind WHERE locked", &[])?
            .into_iter()
            .map(|r| r.get(0))
            .collect();
        Ok(ohl_session::country::ENFORCED_KINDS
            .iter()
            .filter(|k| !locked.iter().any(|l| l == *k))
            .map(|k| (*k).to_owned())
            .collect())
    }

    /// Appends a row to the audit (who, what, on what, details).
    pub fn audit(
        &self,
        user: &str,
        action: &str,
        target: &str,
        detail: &str,
    ) -> Result<(), NetError> {
        lock(&self.conn).execute(
            "INSERT INTO audit (user_name, action, target, detail) VALUES ($1, $2, $3, $4)",
            &[&user, &action, &target, &detail],
        )?;
        Ok(())
    }

    /// The audit, oldest first: time, user, action, target, detail.
    pub fn audit_rows(&self) -> Result<Vec<[String; 5]>, NetError> {
        Ok(lock(&self.conn)
            .query(
                "SELECT ohl_time(time), user_name, action, target, detail FROM audit ORDER BY id",
                &[],
            )?
            .into_iter()
            .map(|r| [r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)])
            .collect())
    }

    /// The database's size on disk, bytes.
    pub fn size(&self) -> Result<i64, NetError> {
        Ok(lock(&self.conn)
            .query_one("SELECT pg_database_size(current_database())", &[])?
            .get(0))
    }

    /// Rows and bytes (with indexes and TOAST) of each of the network's
    /// tables, the largest first.
    pub fn table_sizes(&self) -> Result<Vec<(String, i64, i64)>, NetError> {
        Ok(lock(&self.conn)
            .query(
                "SELECT c.relname::text, c.reltuples::bigint, pg_total_relation_size(c.oid)
                 FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
                 WHERE n.nspname = 'public' AND c.relkind = 'r'
                 ORDER BY pg_total_relation_size(c.oid) DESC",
                &[],
            )?
            .into_iter()
            .map(|r| (r.get(0), r.get(1), r.get(2)))
            .collect())
    }

    /// Brings the planner's statistics up to date (after a large import).
    pub fn analyse(&self) -> Result<(), NetError> {
        lock(&self.conn).client.batch_execute("ANALYZE")?;
        Ok(())
    }
}

/// What lets a database of an older schema be brought forward (phase 13).
#[derive(Debug, Clone)]
enum Guard {
    /// A backup recorded recently enough (a program connecting).
    Backup,
    /// The same, `ohl network migrate` by this user.
    BackupBy(String),
    /// `--i-have-a-backup` by this user (audited).
    Override(String),
}

/// Refuses a model code that is not 1 to 32 letters, digits, `_`, `.` or
/// `-` (starting with a letter or digit): it becomes the prefix of
/// renamed ids.
pub fn check_code(code: &str) -> Result<(), NetError> {
    // The rule shared with the join's prefix (`ohl_session::join`).
    ohl_session::join::check_prefix(code).map_err(|_| {
        NetError::Refused(format!(
            "\"{code}\": a line code of 1 to 32 letters, digits, '_', '.' or '-'"
        ))
    })
}
