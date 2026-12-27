// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Host mode: the network's server started inside the app (a small office,
//! a test) against a PostgreSQL the admin names, with the settings of `ohl
//! network serve` (the connection string, its password file, TLS). The
//! app then joins its own server like any admin app, through the protocol.
//! The database is touched here only as the server program touches it at
//! its start: its schema looked at (a migration is the server's, refused
//! without a recent backup; a new network made on an empty database as
//! `ohl network init` makes it), and, when asked, the first network admin
//! (only while the network has none, as `ohl network rights bootstrap`).
//! The terrain background's window ([`crate::tiles`]) reads the lines from
//! it, as `ohl network background import` does.
//!
//! What a server needs to be the same one after a restart — the
//! invitations' key and its certificate — and its backups are kept in a
//! folder of the app's own per database unless others are named
//! ([`HostForm::keep_in`], 2026-12-25).

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use ohl_server::network::NetOptions;
use ohl_server::server::{Options, Server};
use serde::{Deserialize, Serialize};

use crate::conn::JoinHow;

/// Where the host form is kept with the app's settings.
const FORM_KEY: &str = "host-form";

/// The host mode's settings. Kept with the app's settings on this computer
/// ([`HostForm::save`]), but never a password: a connection string that
/// holds one is not kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HostForm {
    /// The database's connection string (`host=… dbname=…` or
    /// `postgresql://…`).
    pub database: String,
    /// A file holding the database's password (empty: none, or in the
    /// string).
    pub password_file: String,
    /// TLS to the database: empty (the string's, else PostgreSQL's
    /// default), `disable`, `require`, `verify-ca`, `verify-full`.
    pub tls: String,
    /// The database's CA (PEM; empty: the system's).
    pub ca_file: String,
    /// Address and port to listen on.
    pub bind: String,
    /// Host name or address in the invitations (empty: this computer's on
    /// the local network).
    pub advertise: String,
    /// The file keeping the personal invitations' key, the server's
    /// certificate beside it (empty: in [`HostForm::keep_in`], else new
    /// ones for this run — invitations change at the next start).
    pub keys: String,
    /// The folder of the backups made from the app (empty: in
    /// [`HostForm::keep_in`], else none).
    pub backup_dir: String,
    /// The terrain background's file (`.ohlbg`; empty: no background).
    pub background: String,
    /// The admin who signs in (a network admin of the database).
    pub user: String,
    /// Make `user` the first network admin (only while the network has
    /// none).
    #[serde(skip)]
    pub bootstrap: bool,
    /// The app's folder on this computer: a folder per database in it for
    /// the keys file and the backups not named (none: nothing kept).
    #[serde(skip)]
    pub keep_in: Option<PathBuf>,
}

impl Default for HostForm {
    fn default() -> Self {
        Self {
            database: String::new(),
            password_file: String::new(),
            tls: String::new(),
            ca_file: String::new(),
            bind: "0.0.0.0:4433".into(),
            advertise: String::new(),
            keys: String::new(),
            backup_dir: String::new(),
            background: String::new(),
            user: String::new(),
            bootstrap: false,
            keep_in: None,
        }
    }
}

fn some(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty()).then_some(s)
}

impl HostForm {
    /// The form as kept with the app's settings.
    pub fn load(&mut self, storage: Option<&dyn eframe::Storage>) {
        if let Some(form) = storage
            .and_then(|s| s.get_string(FORM_KEY))
            .and_then(|t| serde_json::from_str::<HostForm>(&t).ok())
        {
            *self = HostForm {
                bootstrap: self.bootstrap,
                keep_in: self.keep_in.take(),
                ..form
            };
        }
    }

    /// Keeps the form with the app's settings, without a connection string
    /// that holds a password.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        let mut kept = self.clone();
        if ohl_store_pg::connect::holds_a_secret(&kept.database) {
            kept.database = String::new();
        }
        if let Ok(t) = serde_json::to_string(&kept) {
            storage.set_string(FORM_KEY, t);
        }
    }

    /// The folder of this database in [`HostForm::keep_in`] (none: no such
    /// folder, or no database named yet): its name from the database's and
    /// where it is, so that two networks never share a key.
    fn own_folder(&self) -> Option<PathBuf> {
        let base = self.keep_in.as_ref()?;
        let t = ohl_store_pg::connect::Target::parse(some(&self.database)?).ok()?;
        let word = |s: &str| -> String {
            s.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                        c
                    } else {
                        '-'
                    }
                })
                .take(60)
                .collect()
        };
        let host = t.hosts().join("-");
        let host = if t.is_local() { "" } else { host.as_str() };
        let port = t.config.get_ports().first().copied().unwrap_or(5432);
        let mut name = word(t.database().unwrap_or("network"));
        for part in [
            word(host),
            if port == 5432 {
                String::new()
            } else {
                port.to_string()
            },
        ] {
            if !part.is_empty() {
                name = format!("{name}-{part}");
            }
        }
        Some(base.join(name))
    }

    /// The keys file used: the one named, else this database's own.
    pub fn keys_file(&self) -> Option<PathBuf> {
        some(&self.keys)
            .map(PathBuf::from)
            .or_else(|| Some(self.own_folder()?.join("server-key")))
    }

    /// The folder the backups are written in: the one named, else this
    /// database's own.
    pub fn backup_folder(&self) -> Option<PathBuf> {
        some(&self.backup_dir)
            .map(PathBuf::from)
            .or_else(|| Some(self.own_folder()?.join("backups")))
    }

    /// The connection string with its TLS and password (never shown).
    pub fn url(&self) -> Result<String, String> {
        let db = some(&self.database).ok_or("the database's connection string")?;
        let url = ohl_store_pg::connect::with_tls(
            db,
            some(&self.tls),
            some(&self.ca_file).map(std::path::Path::new),
        );
        match some(&self.password_file) {
            Some(f) => ohl_store_pg::connect::with_password_file(&url, std::path::Path::new(f))
                .map_err(|e| e.to_string()),
            None => Ok(url),
        }
    }
}

/// What the database holds, looked at before the server starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The network's schema (0: an empty database).
    pub schema: i32,
    /// This program's.
    pub program: i32,
    /// The network admins (none on a new network).
    pub admins: Vec<String>,
}

impl Look {
    /// Whether the network is known to have no admin (one of an older
    /// schema is not read before its migration).
    pub fn no_admin(&self) -> bool {
        self.admins.is_empty() && (self.schema == 0 || self.schema >= self.program)
    }

    /// In words.
    pub fn describe(&self) -> String {
        let schema = if self.schema == 0 {
            "an empty database: a new network is made in it at the start".to_owned()
        } else if self.schema < self.program {
            format!(
                "network schema {}, this program's {}: migrations pending — the server migrates \
                 at its start, refused without a backup younger than the network's \
                 backup_max_age_hours (default 24 h)",
                self.schema, self.program
            )
        } else {
            format!("network schema {} (this program's)", self.schema)
        };
        let admins = if self.no_admin() {
            "no network admin yet: Admin becomes the first (ticked above)".to_owned()
        } else if self.admins.is_empty() {
            "its admins are read once it is migrated".to_owned()
        } else {
            format!("network admins: {}", self.admins.join(", "))
        };
        format!("{schema}; {admins}")
    }
}

/// Something done on a thread of its own: its answer once.
pub struct Doing<T> {
    rx: mpsc::Receiver<Result<T, String>>,
}

impl<T: Send + 'static> Doing<T> {
    /// Starts `work`.
    fn start(name: &str, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let _ = tx.send(work());
            })
            .expect("a thread");
        Self { rx }
    }

    /// Its answer once there, or why not.
    pub fn poll(&self) -> Option<Result<T, String>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("it stopped".into())),
        }
    }
}

/// Looks at the database of `form` on a thread of its own (a database on
/// another host may not answer for a while).
pub fn looking(form: HostForm) -> Doing<Look> {
    Doing::start("ohl-server-app-look", move || look(&form))
}

/// Looks at the database (its schema, its network admins).
pub fn look(form: &HostForm) -> Result<Look, String> {
    let url = form.url()?;
    let net = ohl_store_pg::Network::connect_as_is(&url).map_err(|e| e.to_string())?;
    let schema = net.schema_as_is().map_err(|e| e.to_string())?;
    let admins = if schema >= ohl_store_pg::schema::SCHEMA {
        net.rights()
            .map(|d| d.network_admins())
            .map_err(|e| e.to_string())?
    } else {
        Vec::new()
    };
    Ok(Look {
        schema,
        program: ohl_store_pg::schema::SCHEMA,
        admins,
    })
}

/// The server hosted by the app.
pub struct Hosted {
    /// The server (stopped when dropped).
    pub server: Server,
    /// Its address for the others, as its invitations name it (the app
    /// itself joins on this computer).
    pub address: String,
    /// The background file it was started with (empty: none).
    pub background: String,
}

/// A server starting (every line is read first).
pub type Starting = Doing<(Hosted, JoinHow)>;

/// Starts the server of `form` on a thread of its own.
pub fn starting(form: HostForm) -> Starting {
    Doing::start("ohl-server-app-host", move || start(&form))
}

/// The start of what [`start`] says when the network has no admin and none
/// is to be made.
pub const NO_ADMIN: &str = "the network has no admin yet";

/// A folder of the server's own files, readable by its owner only.
fn private_folder(dir: &Path) -> Result<(), String> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
        .map_err(|e| format!("the folder {}: {e}", dir.display()))
}

/// Starts the server of `form` and makes the admin's invitation to it. On
/// an empty database a new network is made first, as `ohl network init`
/// makes it.
pub fn start(form: &HostForm) -> Result<(Hosted, JoinHow), String> {
    let user = some(&form.user)
        .ok_or("Admin: your user name on the network (new or not)")?
        .to_owned();
    let url = form.url()?;
    let found = look(form)?;
    if found.no_admin() && !form.bootstrap {
        return Err(format!(
            "{NO_ADMIN}: with \"First network admin\" ticked, {user} becomes the first"
        ));
    }
    let bind = form
        .bind
        .trim()
        .parse()
        .map_err(|_| format!("\"{}\": an address and port to listen on", form.bind))?;
    // (Everything the form can get wrong is said before the database is
    // changed.)
    if found.schema == 0 {
        ohl_store_pg::Network::init(&url, &user).map_err(|e| e.to_string())?;
    }
    if form.bootstrap {
        // As `ohl network rights bootstrap` (the rights' own function:
        // refused once the network has an admin; in the audit).
        let net = ohl_store_pg::Network::connect(&url).map_err(|e| e.to_string())?;
        net.rights_command(
            &user,
            &ohl_session::rights::RightsCommand::Bootstrap { user: user.clone() },
        )
        .map_err(|e| e.to_string())?;
    }
    let keys = form.keys_file();
    if some(&form.keys).is_none()
        && let Some(folder) = keys.as_ref().and_then(|f| f.parent())
    {
        private_folder(folder)?;
    }
    let backups = form.backup_folder();
    if some(&form.backup_dir).is_none()
        && let Some(folder) = &backups
    {
        private_folder(folder)?;
    }
    let server = Server::start_network(
        Options {
            bind,
            advertise: some(&form.advertise).map(str::to_owned),
            code: None,
            keys,
            newcomers: None,
            web: None,
            ..Options::default()
        },
        NetOptions {
            database: url,
            backup_dir: backups,
            background: some(&form.background).map(PathBuf::from),
            invite_days: Some(ohl_server::network::DEFAULT_INVITE_DAYS),
            ..NetOptions::default()
        },
    )?;
    let mut invitation = server.invitation_valid(&user, None).map_err(|e| {
        if found.admins.is_empty() {
            e
        } else {
            format!("{e}; network admins: {}", found.admins.join(", "))
        }
    })?;
    let address = invitation.address.clone();
    // The app joins its own server on this computer.
    invitation.address = format!("127.0.0.1:{}", server.local_addr.port());
    Ok((
        Hosted {
            server,
            address,
            background: form.background.trim().to_owned(),
        },
        JoinHow {
            invitation,
            user,
            id_token: None,
        },
    ))
}
