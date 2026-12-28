// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The client: joins a server with an invitation, receives the project
//! file, then exchanges messages through a [`Link`] (a thread runs the
//! connection; the application polls).
//!
//! A network's server ([`crate::network`]) is joined with [`join_network`]:
//! with a model, its copy comes as a project file does and its changes are
//! replayed with [`replay_change`] (the replica takes the network's log
//! numbers); without one, nothing comes but what the client asks for
//! (tiles, routes).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use ohl_session::shared::Stale;
use ohl_session::{Applied, Role, Session, SessionError};
use tokio::sync::mpsc;

use crate::{
    ALPN, Change, ClientMsg, HeldTile, Invitation, Op, PROTOCOL, Peer, Position, RowsMsg,
    ServerMsg, execute, fingerprint, read_msg, write_msg,
};
use ohl_session::working_set::WorkingSetSpec;

/// What the connection gives the application.
#[derive(Debug, Clone, PartialEq)]
// Moved once through the inbox; nearly every one is a message.
#[allow(clippy::large_enum_variant)]
pub enum Incoming {
    /// A message of the server.
    Msg(ServerMsg),
    /// The connection ended, with why.
    Closed(String),
}

/// Joined: the replica's file, the server's welcome, the link.
pub struct Joined {
    /// Project (line) name.
    pub project: String,
    /// The user's role.
    pub role: Role,
    /// Log entry the copy is at.
    pub seq: i64,
    /// Users connected.
    pub peers: Vec<Peer>,
    /// Soft locks: target → user.
    pub locks: BTreeMap<String, String>,
    /// The messages since.
    pub link: Link,
}

/// The connection, from the application's side.
pub struct Link {
    out: mpsc::UnboundedSender<ClientMsg>,
    inbox: std_mpsc::Receiver<Incoming>,
    fetched: std_mpsc::Receiver<crate::fetch::Fetched>,
    next: u64,
    /// The user.
    pub user: String,
    /// The server's address.
    pub address: String,
    /// The project line the user works on: requests act on it.
    pub line: String,
}

impl Link {
    /// Sends a request; returns its id (the [`ServerMsg::Response`] has it).
    pub fn request(&mut self, op: Op) -> Result<u64, String> {
        self.next += 1;
        self.send(ClientMsg::Request {
            id: self.next,
            op,
            line: self.line.clone(),
        })?;
        Ok(self.next)
    }

    /// Sends a request on model `model` of a network (phase 6: a partial
    /// replica's edits); returns its id.
    pub fn request_on(&mut self, model: &str, op: Op) -> Result<u64, String> {
        self.next += 1;
        self.send(ClientMsg::RequestOn {
            id: self.next,
            model: model.to_owned(),
            op,
            line: self.line.clone(),
        })?;
        Ok(self.next)
    }

    /// A new id for a question to the server (a pick shown, a route's
    /// structures).
    pub fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Sends an admin message (2026-11-28, OHL-Server); returns its id
    /// (the [`ServerMsg::Admin`] answering it has it).
    pub fn admin(&mut self, ask: crate::admin::AdminAsk) -> Result<u64, String> {
        self.next += 1;
        self.send(ClientMsg::Admin { id: self.next, ask })?;
        Ok(self.next)
    }

    /// Sends a message.
    pub fn send(&self, msg: ClientMsg) -> Result<(), String> {
        self.out
            .send(msg)
            .map_err(|_| "not connected to the server".to_owned())
    }

    /// Asks for pieces of large data (protocol 5); the view's list takes the
    /// place of the one before. They come in [`Link::fetched`].
    pub fn fetch(
        &self,
        queue: crate::fetch::Queue,
        items: Vec<crate::fetch::FetchItem>,
    ) -> Result<(), String> {
        self.send(ClientMsg::Fetch { queue, items })
    }

    /// The next piece fetched, if one came.
    pub fn fetched(&self) -> Option<crate::fetch::Fetched> {
        self.fetched.try_recv().ok()
    }

    /// The next message, if one came.
    pub fn try_recv(&self) -> Option<Incoming> {
        match self.inbox.try_recv() {
            Ok(m) => Some(m),
            Err(std_mpsc::TryRecvError::Empty) => None,
            Err(std_mpsc::TryRecvError::Disconnected) => {
                Some(Incoming::Closed("connection closed".into()))
            }
        }
    }

    /// The next message, waiting at most `timeout`.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<Incoming> {
        match self.inbox.recv_timeout(timeout) {
            Ok(m) => Some(m),
            Err(std_mpsc::RecvTimeoutError::Timeout) => None,
            Err(std_mpsc::RecvTimeoutError::Disconnected) => {
                Some(Incoming::Closed("connection closed".into()))
            }
        }
    }
}

/// Carries out on a copy what its server did. A route marked up to date:
/// the server decided it on its own marks, the copy only follows (its
/// marks may be fewer: a network's copy makes none of its own).
fn follow(
    session: &mut Session,
    user: &str,
    line: &str,
    op: &Op,
) -> Result<Option<Applied>, SessionError> {
    match op {
        Op::MarkUpToDate { route, .. } => session.take_mark_off(route).map(|()| None),
        _ => execute(session, user, line, op),
    }
}

/// Where a copy of a working set keeps the marks its server told it
/// ([`crate::ServerMsg::OutOfDate`]): apart from its own (a check on the
/// network gone stale: [`take_check_stale`]).
const OUT_OF_DATE: &str = "network.out_of_date";

/// Takes the routes out of date as the server holds them.
pub fn take_out_of_date(session: &Session, routes: &BTreeMap<String, Stale>) -> Result<(), String> {
    let text = serde_json::to_string(routes).map_err(|e| e.to_string())?;
    session
        .set_file_meta(OUT_OF_DATE, &text)
        .map_err(|e| e.to_string())
}

/// The routes out of date as the server of a working set's copy told them
/// last (empty: none, or not such a copy).
pub fn out_of_date(session: &Session) -> BTreeMap<String, Stale> {
    session
        .file_meta(OUT_OF_DATE)
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Applies a broadcast edit to the replica; its log entry must be the
/// server's (else the replica is out of sync: join again).
pub fn replay(
    session: &mut Session,
    user: &str,
    line: &str,
    op: &Op,
    seq: Option<i64>,
) -> Result<Option<Applied>, String> {
    let applied = follow(session, user, line, op).map_err(|e| format!("replica: {e}"))?;
    let mine = applied.as_ref().map(|a| a.seq);
    if mine != seq {
        return Err(format!(
            "replica out of sync (log entry {mine:?}, server {seq:?}): join again"
        ));
    }
    Ok(applied)
}

/// Applies a network's change to the replica of its model: its log
/// entries take the server's numbers ([`Session::set_next_seq`]), and the
/// replica's last entry must then be the server's (else it is out of
/// sync: join again).
pub fn replay_change(session: &mut Session, change: &Change) -> Result<Option<Applied>, String> {
    session.set_next_seq(change.first);
    let applied = follow(session, &change.user, &change.line, &change.op);
    session.set_next_seq(None);
    let applied = applied.map_err(|e| format!("replica: {e}"))?;
    let mine = applied.as_ref().map(|a| a.seq);
    if mine != change.seq {
        return Err(format!(
            "replica out of sync (log entry {mine:?}, server {:?}): join again",
            change.seq
        ));
    }
    if change.first.is_some() {
        let last = session.last_seq().map_err(|e| e.to_string())?;
        if last != change.at.seq {
            return Err(format!(
                "replica out of sync (last log entry {last}, server {}): join again",
                change.at.seq
            ));
        }
    }
    Ok(applied)
}

/// Takes rows of the server into a partial replica (phase 6): its objects
/// as the server holds them ([`Session::take_rows`], as `user`), its
/// working set when it changed, the stream's position it holds now
/// (`network.position`). Out of step (a row the replica cannot take):
/// join again.
pub fn take_rows(
    session: &mut Session,
    user: &str,
    msg: &RowsMsg,
) -> Result<Option<Applied>, String> {
    let applied = session
        .take_rows(user, msg.rows.clone())
        .map_err(|e| format!("replica out of step ({e}): join again"))?;
    if let Some(spec) = &msg.spec {
        session
            .set_working_set_spec(spec)
            .map_err(|e| e.to_string())?;
    }
    session
        .set_file_meta(
            "network.position",
            &serde_json::to_string(&msg.at).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    Ok(applied)
}

/// A check's result gone stale on the network (phase 10,
/// [`crate::ServerMsg::CheckStale`]): the working set's routes in the
/// replica marked out of date with the reason, as phase 8 marks a shared
/// tower's move (the replica's users mark them up to date when they have
/// checked again).
pub fn take_check_stale(
    session: &Session,
    user: &str,
    check: &str,
    reason: &str,
) -> Result<(), String> {
    let routes: Vec<String> = match session.working_set_spec().map_err(|e| e.to_string())? {
        Some(spec) => {
            let mut r: Vec<String> = spec
                .picks
                .iter()
                .filter_map(|p| match p {
                    ohl_session::working_set::Pick::Route { route }
                    | ohl_session::working_set::Pick::Stations { route, .. }
                    | ohl_session::working_set::Pick::Structures { route, .. } => {
                        Some(route.clone())
                    }
                    ohl_session::working_set::Pick::Area { .. } => None,
                })
                .collect();
            if r.is_empty() {
                r = session.line().routes.iter().map(|x| x.id.clone()).collect();
            }
            r
        }
        None => session.line().routes.iter().map(|x| x.id.clone()).collect(),
    };
    session
        .mark_stale(user, &routes, &format!("{check}: {reason}"))
        .map_err(|e| e.to_string())
}

/// What a partial replica joining again says it holds (phase 6).
pub fn hold(session: &Session) -> ClientMsg {
    ClientMsg::Hold {
        objects: session
            .held()
            .into_iter()
            .map(|((k, id), h)| (k, id, h))
            .collect(),
    }
}

/// The stream's position a partial replica holds (`network.position`).
pub fn replica_position(session: &Session) -> Option<Position> {
    session
        .file_meta("network.position")
        .ok()
        .flatten()
        .and_then(|t| serde_json::from_str(&t).ok())
}

/// Ends a join under way (2026-12-26: its window closed): the connection is
/// closed, the copy received so far removed, and the join answers with an
/// error. A join done is not touched.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<std::sync::atomic::AtomicBool>);

impl Stop {
    /// Ends the join.
    pub fn stop(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether [`Self::stop`] was called.
    pub fn is_stopped(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Returns once [`Self::stop`] was called.
    async fn stopped(&self) {
        while !self.is_stopped() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

/// How to join a network's server.
#[derive(Debug, Clone, Default)]
pub struct NetJoin {
    /// The model to follow whole: its copy is written to `file`.
    pub model: Option<String>,
    /// Where the model's copy goes (needed with a model).
    pub file: Option<std::path::PathBuf>,
    /// The changes after this position first (after a disconnect).
    pub since: Option<Position>,
    /// The routes of the working set.
    pub routes: Vec<String>,
    /// The tiles viewed.
    pub tiles: Vec<HeldTile>,
    /// The model's copy is held already (a replica catching up from
    /// `since`): none is sent.
    pub held: bool,
    /// Phase 6: the working set to follow as a partial replica (in place
    /// of `model`): its replica is written to `file` (unless `held`: then
    /// send [`hold`] of the replica and take the rows that come).
    pub working_set: Option<WorkingSetSpec>,
    /// Phase 7: an admin sees as this user (what both may see, read only).
    pub see_as: Option<String>,
    /// Phase 13: an ID token of the network's identity provider in place
    /// of the invitation's access code (OIDC sign-in).
    pub id_token: Option<String>,
    /// Protocol 4: the plugins this client has (installed and allowed:
    /// name, version, content hash), of which only those the server
    /// requires are reported ([`plugins_for`]); none: none reported (a
    /// server requiring plugins refuses then).
    pub plugins: Option<Vec<crate::PluginHave>>,
    /// Ends the join while it is under way.
    pub stop: Stop,
}

/// Protocol 4: of the plugins a client has, those the server requires
/// (by name) — the only ones it reports.
pub fn plugins_for(
    have: &[crate::PluginHave],
    required: &[crate::RequiredPlugin],
) -> Vec<crate::PluginHave> {
    have.iter()
        .filter(|h| required.iter().any(|r| r.name == h.name))
        .cloned()
        .collect()
}

/// The hello `hello` reporting `plugins`.
fn with_plugins(hello: &ClientMsg, plugins: Option<Vec<crate::PluginHave>>) -> ClientMsg {
    let mut hello = hello.clone();
    match &mut hello {
        ClientMsg::Hello { plugins: p, .. } | ClientMsg::Join { plugins: p, .. } => *p = plugins,
        _ => {}
    }
    hello
}

/// Joins the network's server of `invitation` as `user` (protocol 3's
/// join); blocks until joined (as [`join`]). With a model, its copy is
/// written to `how.file` first.
pub fn join_network(
    invitation: &Invitation,
    user: &str,
    how: &NetJoin,
    progress: &mut dyn FnMut(Progress),
) -> Result<Joined, String> {
    if (how.model.is_some() || how.working_set.is_some()) && !how.held && how.file.is_none() {
        return Err("a file for the model's copy".into());
    }
    let hello = ClientMsg::Join {
        protocol: PROTOCOL,
        user: user.to_owned(),
        // Signed in with a token: no access code beside it.
        code: if how.id_token.is_some() {
            String::new()
        } else {
            invitation.code.clone()
        },
        model: how.model.clone(),
        since: how.since,
        routes: how.routes.clone(),
        tiles: how.tiles.clone(),
        held: how.held,
        working_set: how.working_set.clone(),
        see_as: how.see_as.clone(),
        id_token: how.id_token.clone(),
        plugins: None,
    };
    join_with(
        invitation,
        user,
        hello,
        how.file.clone(),
        how.plugins.as_deref(),
        &how.stop,
        progress,
    )
}

/// Trusts the server whose certificate has the invitation's fingerprint.
#[derive(Debug)]
struct Pinned {
    fingerprint: [u8; 32],
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl rustls::client::danger::ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        if fingerprint(end_entity) == self.fingerprint {
            Ok(rustls::client::danger::ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(
                "the server is not the one of the invitation (certificate fingerprint)".into(),
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// TLS 1.3 trusting only the certificate with fingerprint `fp`.
pub(crate) fn pinned_tls(fp: [u8; 32], alpn: &[u8]) -> Result<rustls::ClientConfig, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier = Pinned {
        fingerprint: fp,
        algorithms: provider.signature_verification_algorithms,
    };
    let mut tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    tls.alpn_protocols = vec![alpn.to_vec()];
    Ok(tls)
}

pub(crate) fn tls_client(fp: [u8; 32]) -> Result<quinn::ClientConfig, String> {
    let tls = pinned_tls(fp, ALPN)?;
    let crypto =
        quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|e| e.to_string())?;
    let mut config = quinn::ClientConfig::new(Arc::new(crypto));
    config.transport_config(Arc::new(crate::server::transport()));
    Ok(config)
}

/// Progress of a join: bytes of the project file received, of `total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Received.
    pub received: u64,
    /// Total.
    pub total: u64,
}

enum Handshake {
    Progress(Progress),
    /// Protocol 4: the plugin set, before a refusal.
    Plugins(Box<crate::PluginStatus>),
    Done(Result<Box<Joined>, String>),
}

/// Joins the server of `invitation` as `user`; the project file is written
/// to `file` (replaced). Blocks until joined (or refused, or no answer in
/// 20 s, or the transfer stops for 60 s), calling `progress` meanwhile.
pub fn join(
    invitation: &Invitation,
    user: &str,
    file: &Path,
    progress: &mut dyn FnMut(Progress),
) -> Result<Joined, String> {
    join_reporting(invitation, user, file, None, &Stop::default(), progress)
}

/// [`join`], reporting the plugins of `plugins` (this client's: installed
/// and allowed) that the server requires (protocol 4): a first try reports
/// none; a server requiring plugins answers with its set
/// ([`crate::ServerMsg::Plugins`]) and refuses, and the join is tried once
/// more with the plugins it named. A refusal then is the server's word
/// (each plugin that does not match, what to do). `stop` ends it.
pub fn join_reporting(
    invitation: &Invitation,
    user: &str,
    file: &Path,
    plugins: Option<&[crate::PluginHave]>,
    stop: &Stop,
    progress: &mut dyn FnMut(Progress),
) -> Result<Joined, String> {
    let hello = ClientMsg::Hello {
        protocol: PROTOCOL,
        user: user.to_owned(),
        code: invitation.code.clone(),
        plugins: None,
    };
    join_with(
        invitation,
        user,
        hello,
        Some(file.to_owned()),
        plugins,
        stop,
        progress,
    )
}

pub(crate) fn join_with(
    invitation: &Invitation,
    user: &str,
    hello: ClientMsg,
    file: Option<std::path::PathBuf>,
    plugins: Option<&[crate::PluginHave]>,
    stop: &Stop,
    progress: &mut dyn FnMut(Progress),
) -> Result<Joined, String> {
    let first = join_once(
        invitation,
        user,
        hello.clone(),
        file.clone(),
        stop,
        progress,
    );
    match (first, plugins) {
        (Err((_, Some(status))), Some(have)) => {
            let report = plugins_for(have, &status.required);
            join_once(
                invitation,
                user,
                with_plugins(&hello, Some(report)),
                file,
                stop,
                progress,
            )
            .map_err(|(e, _)| e)
        }
        (r, _) => r.map_err(|(e, _)| e),
    }
}

/// One try of a join: the refusal with the plugin set sent before it, if
/// one was.
#[allow(clippy::type_complexity)]
fn join_once(
    invitation: &Invitation,
    user: &str,
    hello: ClientMsg,
    file: Option<std::path::PathBuf>,
    stop: &Stop,
    progress: &mut dyn FnMut(Progress),
) -> Result<Joined, (String, Option<Box<crate::PluginStatus>>)> {
    let (hs_tx, hs_rx) = std_mpsc::channel::<Handshake>();
    let (out, out_rx) = mpsc::unbounded_channel::<ClientMsg>();
    let (in_tx, inbox) = std_mpsc::channel::<Incoming>();
    let (piece_tx, fetched) = std_mpsc::channel();
    let invitation = invitation.clone();
    let address = invitation.address.clone();
    let stop = stop.clone();
    std::thread::Builder::new()
        .name("ohl-client".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = hs_tx.send(Handshake::Done(Err(e.to_string())));
                    return;
                }
            };
            rt.block_on(run(
                invitation, hello, file, stop, hs_tx, out_rx, in_tx, piece_tx,
            ));
        })
        .map_err(|e| (e.to_string(), None))?;
    let mut status = None;
    loop {
        match hs_rx.recv() {
            Ok(Handshake::Progress(p)) => progress(p),
            Ok(Handshake::Plugins(s)) => status = Some(s),
            Ok(Handshake::Done(Ok(mut j))) => {
                j.link = Link {
                    out,
                    inbox,
                    fetched,
                    next: 0,
                    user: user.to_owned(),
                    address,
                    line: ohl_session::versions::MAIN.to_owned(),
                };
                return Ok(*j);
            }
            Ok(Handshake::Done(Err(e))) => return Err((e, status)),
            Err(_) => return Err(("the connection thread stopped".into(), None)),
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run(
    invitation: Invitation,
    hello: ClientMsg,
    file: Option<std::path::PathBuf>,
    stop: Stop,
    hs: std_mpsc::Sender<Handshake>,
    mut out_rx: mpsc::UnboundedReceiver<ClientMsg>,
    inbox: std_mpsc::Sender<Incoming>,
    fetched: std_mpsc::Sender<crate::fetch::Fetched>,
) {
    let at = std::cell::OnceCell::new();
    let connected = tokio::select! {
        biased;
        () = stop.stopped() => Err("stopped before it was joined".to_owned()),
        c = connect(&invitation, &hello, file.as_deref(), &hs, &at) => c,
    };
    let (endpoint, conn, mut send, mut recv, joined) = match connected {
        Ok(c) => c,
        Err(e) => {
            let _ = hs.send(Handshake::Done(Err(e)));
            if let Some(endpoint) = at.get() {
                leave(endpoint).await;
            }
            return;
        }
    };
    let _ = hs.send(Handshake::Done(Ok(Box::new(joined))));
    let reading = async {
        loop {
            match read_msg::<ServerMsg>(&mut recv).await {
                Ok(Some(m)) => {
                    if inbox.send(Incoming::Msg(m)).is_err() {
                        return "closed".to_owned();
                    }
                }
                Ok(None) => return "the server ended the connection".to_owned(),
                Err(e) => return e,
            }
        }
    };
    let writing = async {
        while let Some(m) = out_rx.recv().await {
            if let Err(e) = write_msg(&mut send, &m).await {
                return e;
            }
        }
        // The application let go of the link.
        "left".to_owned()
    };
    // The pieces fetched: each queue's on a stream of its own, opened by the
    // server with the first one.
    let pieces = async {
        loop {
            let mut stream = match conn.accept_uni().await {
                Ok(s) => s,
                Err(e) => return e.to_string(),
            };
            let fetched = fetched.clone();
            tokio::spawn(async move {
                while let Ok(Some(piece)) = crate::fetch::read_frame(&mut stream).await {
                    if fetched.send(piece).is_err() {
                        break;
                    }
                }
            });
        }
    };
    let why = tokio::select! {
        w = reading => w,
        w = pieces => w,
        w = writing => w,
        e = conn.closed() => e.to_string(),
    };
    conn.close(0u32.into(), b"bye");
    leave(&endpoint).await;
    let _ = inbox.send(Incoming::Closed(why));
}

/// Closes what `endpoint` still holds and lets the close reach the server
/// (at most 2 s).
async fn leave(endpoint: &quinn::Endpoint) {
    endpoint.close(0u32.into(), b"bye");
    let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.wait_idle()).await;
}

type Connected = (
    quinn::Endpoint,
    quinn::Connection,
    quinn::SendStream,
    quinn::RecvStream,
    Joined,
);

/// Asks the server of `invitation` one question as its first message
/// (`ask`, e.g. [`ClientMsg::SignInOptions`]) and returns its one answer
/// (none: it closed the connection unanswered). Bounded: 20 s to
/// connect, 10 s for the answer.
pub(crate) fn ask_once(
    invitation: &Invitation,
    ask: &ClientMsg,
) -> Result<Option<ServerMsg>, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let addr = tokio::net::lookup_host(&invitation.address)
            .await
            .map_err(|e| format!("{}: {e}", invitation.address))?
            .next()
            .ok_or_else(|| format!("{}: no address", invitation.address))?;
        let bind: std::net::SocketAddr = if addr.is_ipv6() {
            "[::]:0".parse().expect("address")
        } else {
            "0.0.0.0:0".parse().expect("address")
        };
        let mut endpoint = quinn::Endpoint::client(bind).map_err(|e| e.to_string())?;
        endpoint.set_default_client_config(tls_client(invitation.fingerprint)?);
        let conn = tokio::time::timeout(
            Duration::from_secs(20),
            endpoint
                .connect(addr, "ohl-server")
                .map_err(|e| e.to_string())?,
        )
        .await
        .map_err(|_| format!("{}: no answer in 20 s", invitation.address))?
        .map_err(|e| format!("{}: {e}", invitation.address))?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
        write_msg(&mut send, ask).await?;
        let answer =
            tokio::time::timeout(Duration::from_secs(10), read_msg::<ServerMsg>(&mut recv))
                .await
                .map_err(|_| format!("{}: no answer in 10 s", invitation.address))?;
        conn.close(0u32.into(), b"done");
        endpoint.close(0u32.into(), b"done");
        // A server of before closes the stream unanswered: no answer.
        Ok(answer.unwrap_or(None))
    })
}

async fn connect(
    invitation: &Invitation,
    hello: &ClientMsg,
    file: Option<&Path>,
    hs: &std_mpsc::Sender<Handshake>,
    at: &std::cell::OnceCell<quinn::Endpoint>,
) -> Result<Connected, String> {
    let addr = tokio::net::lookup_host(&invitation.address)
        .await
        .map_err(|e| format!("{}: {e}", invitation.address))?
        .next()
        .ok_or_else(|| format!("{}: no address", invitation.address))?;
    let bind: std::net::SocketAddr = if addr.is_ipv6() {
        "[::]:0".parse().expect("address")
    } else {
        "0.0.0.0:0".parse().expect("address")
    };
    let mut endpoint = quinn::Endpoint::client(bind).map_err(|e| e.to_string())?;
    endpoint.set_default_client_config(tls_client(invitation.fingerprint)?);
    let _ = at.set(endpoint.clone());
    let conn = tokio::time::timeout(
        Duration::from_secs(20),
        endpoint
            .connect(addr, "ohl-server")
            .map_err(|e| e.to_string())?,
    )
    .await
    .map_err(|_| format!("{}: no answer in 20 s", invitation.address))?
    .map_err(|e| format!("{}: {e}", invitation.address))?;
    let (mut send, mut recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
    write_msg(&mut send, hello).await?;
    let mut welcome =
        tokio::time::timeout(Duration::from_secs(60), read_msg::<ServerMsg>(&mut recv))
            .await
            .map_err(|_| "no welcome in 60 s".to_owned())??;
    // Protocol 4: the plugin set before a refusal (kept for a second try).
    if let Some(ServerMsg::Plugins(status)) = welcome {
        let _ = hs.send(Handshake::Plugins(status));
        welcome = tokio::time::timeout(Duration::from_secs(10), read_msg::<ServerMsg>(&mut recv))
            .await
            .map_err(|_| "no answer in 10 s".to_owned())??;
    }
    let (project, role, seq, size, peers, locks) = match welcome {
        Some(ServerMsg::Welcome {
            project,
            role,
            seq,
            size,
            peers,
            locks,
        }) => (project, role, seq, size, peers, locks),
        Some(ServerMsg::Refused { reason }) => return Err(format!("refused: {reason}")),
        Some(other) => return Err(format!("unexpected {other:?}")),
        None => return Err("the server closed the connection".into()),
    };
    // A network's client following no model gets no file.
    match file {
        Some(file) if size > 0 || matches!(hello, ClientMsg::Hello { .. }) => {
            receive_file(&conn, file, size, hs).await?;
        }
        _ => {}
    }
    // The link is filled in by `join`.
    let (dummy_out, _) = mpsc::unbounded_channel();
    let (_, dummy_in) = std_mpsc::channel();
    let (_, dummy_pieces) = std_mpsc::channel();
    Ok((
        endpoint,
        conn,
        send,
        recv,
        Joined {
            project,
            role,
            seq,
            peers,
            locks,
            link: Link {
                out: dummy_out,
                inbox: dummy_in,
                fetched: dummy_pieces,
                next: 0,
                user: String::new(),
                address: String::new(),
                line: String::new(),
            },
        },
    ))
}

/// A copy being received, beside the file it is for: the copy of before
/// stays until this one is whole, and what is left of it when the join
/// fails or is stopped goes.
struct Part(std::path::PathBuf);

impl Part {
    /// Of `file` (a name of its own: two joins at once do not write into
    /// one another). What a program that ended meanwhile left a day ago or
    /// longer goes.
    fn of(file: &Path) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let name = file
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let stem = format!("{name}.part-");
        let left = file.parent().and_then(|d| std::fs::read_dir(d).ok());
        for e in left.into_iter().flatten().flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|t| t > Duration::from_secs(86_400));
            if old && e.file_name().to_string_lossy().starts_with(&stem) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self(file.with_file_name(format!("{stem}{}-{n}", std::process::id())))
    }

    /// Whole: it takes the place of `file`, whose logs go. A file that is
    /// there is written over, not exchanged (it may be open in this
    /// program until the new one is opened).
    fn take_place(&self, file: &Path) -> std::io::Result<()> {
        let ext = file
            .extension()
            .map_or(String::new(), |e| e.to_string_lossy().into_owned());
        for log in ["wal", "shm"] {
            let _ = std::fs::remove_file(file.with_extension(format!("{ext}-{log}")));
        }
        if file.exists() {
            std::fs::copy(&self.0, file).map(|_| ())
        } else {
            std::fs::rename(&self.0, file)
        }
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn receive_file(
    conn: &quinn::Connection,
    file: &Path,
    size: u64,
    hs: &std_mpsc::Sender<Handshake>,
) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;
    let mut stream = tokio::time::timeout(Duration::from_secs(60), conn.accept_uni())
        .await
        .map_err(|_| "no project file in 60 s".to_owned())?
        .map_err(|e| e.to_string())?;
    if let Some(dir) = file.parent() {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| e.to_string())?;
    }
    let part = Part::of(file);
    let mut out = tokio::fs::File::create(&part.0)
        .await
        .map_err(|e| format!("{}: {e}", part.0.display()))?;
    let mut received = 0u64;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = tokio::time::timeout(Duration::from_secs(60), stream.read(&mut buf))
            .await
            .map_err(|_| "the transfer stopped for 60 s".to_owned())?
            .map_err(|e| e.to_string())?;
        let Some(n) = n else { break };
        out.write_all(&buf[..n]).await.map_err(|e| e.to_string())?;
        received += n as u64;
        let _ = hs.send(Handshake::Progress(Progress {
            received,
            total: size,
        }));
    }
    out.flush().await.map_err(|e| e.to_string())?;
    if received != size {
        return Err(format!("project file: {received} of {size} bytes"));
    }
    drop(out);
    part.take_place(file)
        .map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-client-{name}-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut n: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    }

    /// The copy of before stays until the new one is whole; what is left
    /// of one that failed goes.
    #[test]
    fn a_copy_is_received_beside_the_one_of_before() {
        let dir = temp("part");
        let file = dir.join("a.ohl");
        std::fs::write(&file, "before").unwrap();
        std::fs::write(dir.join("a.ohl-wal"), "log").unwrap();
        let (one, two) = (Part::of(&file), Part::of(&file));
        assert_ne!(one.0, two.0, "two joins at once");
        std::fs::write(&one.0, "half").unwrap();
        std::fs::write(&two.0, "whole").unwrap();
        drop(one);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
        two.take_place(&file).unwrap();
        drop(two);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "whole");
        assert_eq!(names(&dir), ["a.ohl"]);
        // Nothing there yet.
        std::fs::remove_file(&file).unwrap();
        let p = Part::of(&file);
        std::fs::write(&p.0, "first").unwrap();
        p.take_place(&file).unwrap();
        drop(p);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "first");
        // What a program left behind long ago goes, not today's.
        let (old, new) = (dir.join("a.ohl.part-1-0"), dir.join("a.ohl.part-2-0"));
        for f in [&old, &new] {
            std::fs::write(f, "x").unwrap();
        }
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(100_000))
            .unwrap();
        let _p = Part::of(&file);
        assert_eq!(names(&dir), ["a.ohl", "a.ohl.part-2-0"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A join stopped while its server does not answer ends at once (not
    /// after the 20 s), the copy of before as it was.
    #[test]
    fn a_join_stopped_ends_at_once() {
        let dir = temp("stop");
        let file = dir.join("a.ohl");
        std::fs::write(&file, "before").unwrap();
        // A port that takes everything and answers nothing.
        let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let invitation = Invitation {
            address: silent.local_addr().unwrap().to_string(),
            code: "x".into(),
            fingerprint: [7; 32],
        };
        let stop = Stop::default();
        let ends = stop.clone();
        let t = std::time::Instant::now();
        let later = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            ends.stop();
        });
        let e = join_reporting(&invitation, "bob", &file, None, &stop, &mut |_| {})
            .err()
            .unwrap();
        later.join().unwrap();
        assert!(e.contains("stopped"), "{e}");
        assert!(t.elapsed() < Duration::from_secs(10), "{:?}", t.elapsed());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "before");
        assert_eq!(names(&dir), ["a.ohl"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
