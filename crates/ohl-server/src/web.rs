// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The web listener: browsers join a session without installing anything.
//!
//! One TCP port serves, over HTTPS with the server's self-signed
//! certificate (the browser warns once; the fingerprint is the
//! invitation's), the web client's files embedded in this program
//! ([`FILES`], nothing else) and a WebSocket at `/ws`. The WebSocket speaks
//! the QUIC protocol's messages, one JSON text message each: the same
//! hello, access codes, roles, authority and limits ([`crate::MAX_HELLO`]
//! before the code is checked, [`crate::MAX_MESSAGE`] after). A web client
//! keeps no replica: after the welcome (`size` 0, no file) it receives a
//! [`Scene`] — the line with its wires solved on the server — and a new one
//! whenever an edit changed the line or its libraries, besides the usual
//! broadcasts.
//!
//! Cost: a scene is one solve of the whole line in [`SCENE_CASE`] with the
//! default exit clauses of the finite-element solve (per section), made
//! once per change for every web client (cached by revision; one at a
//! time), at most every [`SCENE_DELAY`] while edits keep coming.
//!
//! On a network's server ([`crate::network`]) a web client gets no scene:
//! after the welcome it receives what the network holds
//! ([`crate::ServerMsg::Network`]) and asks for the tiles around its view
//! ([`crate::ClientMsg::Interest`]); it draws their packages and reads a
//! tile again when a change touched it — a viewer of any size.
//!
//! When the network's server takes its organisation's sign-in (OIDC), the
//! page offers it too (2026-11-21, `web/signin.js`): the code flow with
//! PKCE in the browser, the page's own address the redirect, the tokens in
//! the page's memory only; the page's `connect-src` names the provider's
//! origin, taken from the configured issuer ([`provider_origin`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, oneshot};
use tokio::time::Instant;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::{Role as WsRole, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes};

use crate::server::{Gate, Job, JoinOptions, Pace, Pending, SceneSource, deliver, dispatch, log};
use crate::stream::{Deliver, Feed, FeedEnd, Item};
use crate::{
    ClientMsg, MAX_HELLO, MAX_MESSAGE, Op, PROTOCOL, Scene, SceneSpan, SceneWire, ServerMsg,
};

/// The web client's files: path, media type, content.
pub const FILES: &[(&str, &str, &str)] = &[
    (
        "/index.html",
        "text/html; charset=utf-8",
        include_str!("../web/index.html"),
    ),
    (
        "/style.css",
        "text/css; charset=utf-8",
        include_str!("../web/style.css"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_str!("../web/app.js"),
    ),
    (
        "/gpu.js",
        "text/javascript; charset=utf-8",
        include_str!("../web/gpu.js"),
    ),
    (
        "/background.js",
        "text/javascript; charset=utf-8",
        include_str!("../web/background.js"),
    ),
    (
        "/signin.js",
        "text/javascript; charset=utf-8",
        include_str!("../web/signin.js"),
    ),
];

/// Library kinds a scene is made with.
pub const SCENE_LIBRARIES: [&str; 3] = ["cables", "structures", "insulators"];

/// Weather case of the web client's wires.
pub const SCENE_CASE: &str = "15 °C, no wind";

/// After an edit, how long a web client waits for more before it asks
/// for a new scene.
pub const SCENE_DELAY: Duration = Duration::from_millis(200);

/// Web connections (pages and WebSockets) at once.
const MAX_CONNECTIONS: usize = 64;

/// Largest HTTP request head, bytes.
const MAX_HEAD: usize = 8 << 10;

/// Pings every so often; a client silent for [`SILENT`] is gone.
const PING: Duration = Duration::from_secs(10);
const SILENT: Duration = Duration::from_secs(30);

/// Web client ids start here (QUIC ones count from 1).
const WEB_CLIENTS: u64 = 1 << 62;

/// Whether an edit on project line `line` can change what a scene shows
/// (the main line, the libraries it is solved with).
pub fn changes_scene(op: &Op, line: &str) -> bool {
    let main = line == ohl_session::versions::MAIN;
    match op {
        Op::Do { .. } | Op::Undo | Op::Redo | Op::Rollback { .. } | Op::RollbackAfter { .. } => {
            main
        }
        Op::PutLibrary { kind, .. } | Op::DeleteLibrary { kind, .. } => {
            SCENE_LIBRARIES.contains(&kind.as_str())
        }
        Op::LibraryPins { changes, .. } => changes
            .iter()
            .any(|(kind, _, _)| SCENE_LIBRARIES.contains(&kind.as_str())),
        Op::UpdateLibraryPins { .. } => main,
        // Version control: these replace the working state (line and
        // libraries).
        Op::BringIn { .. } | Op::Merge { .. } | Op::Revert { .. } => main,
        Op::RollBackLine { line, .. } => line == ohl_session::versions::MAIN,
        // Into its target, whichever line it was asked from; lines
        // deleted or renamed (the main one among them).
        Op::MergeReview { .. } | Op::DeleteLine { .. } | Op::RenameLine { .. } => true,
        // Into the mains, whichever line it was asked from.
        Op::MergeRouteBranch { .. } => true,
        Op::TagRoute { .. }
        | Op::TakeSnapshot { .. }
        | Op::CreateRouteBranch { .. }
        | Op::WidenRouteBranch { .. }
        | Op::NarrowRouteBranch { .. }
        | Op::SetRouteBranchState { .. }
        | Op::CloseStage { .. }
        | Op::BringInRouteBranch { .. }
        | Op::RevokeOnBranch { .. }
        | Op::ExtendBranchGrant { .. }
        | Op::SubmitRouteBranch { .. }
        | Op::DecideRouteApproval { .. } => false,
        Op::SetUser { .. }
        | Op::CreateLine { .. }
        | Op::CreateWorkingSetBranch { .. }
        | Op::SetLineDescription { .. }
        | Op::SetSetting { .. }
        | Op::MarkUpToDate { .. }
        | Op::Commit { .. }
        | Op::CreateBranch { .. }
        | Op::Tag { .. }
        | Op::ProtectBranch { .. }
        | Op::DeleteRef { .. }
        | Op::SubmitReview { .. }
        | Op::DecideReview { .. }
        | Op::Grant { .. }
        | Op::Revoke { .. } => false,
    }
}

/// Percent-escapes a value for a URL fragment (letters, digits and
/// `-._~` kept).
pub fn fragment_escape(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The origin (`scheme://host[:port]`) of a server's identity provider,
/// for the web page's `connect-src` (2026-11-21): from its configured
/// issuer only, HTTPS (plain HTTP only on this computer, as the server
/// fetches it), a plain host name or address; none otherwise (the page
/// then cannot reach the provider and says so).
pub fn provider_origin(offer: &crate::sign_in::OidcOffer) -> Option<String> {
    let (scheme, rest) = offer.issuer.split_once("://")?;
    let host = offer.host();
    let plain = !host.is_empty()
        && host.len() <= 255
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b));
    if !plain || !rest.starts_with(host) {
        return None;
    }
    let origin = format!("{scheme}://{host}");
    match scheme {
        "https" => Some(origin),
        "http" if crate::sign_in::loopback_url(&origin) => Some(origin),
        _ => None,
    }
}

/// TLS for the web listener, with the server's certificate.
pub(crate) fn acceptor(
    cert: &crate::server::ServerCert,
) -> Result<tokio_rustls::TlsAcceptor, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(vec![cert.cert.clone()], cert.key.clone_key())
        .map_err(|e| e.to_string())?;
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(tls)))
}

/// Accepts web connections until the task is aborted.
pub(crate) async fn listen(
    listener: TcpListener,
    acceptor: tokio_rustls::TlsAcceptor,
    jobs: std_mpsc::Sender<Job>,
    gate: Arc<Gate>,
    token_check: Option<crate::server::TokenCheck>,
    sign_in: crate::sign_in::SignInOptions,
    fetch: Arc<crate::fetch::Hub>,
) {
    let scenes = Arc::new(Scenes::new());
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut next = 0u64;
    loop {
        let (tcp, from) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(_) => {
                // Out of file descriptors, or the like: try again later.
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        // At most so many connections, and so many of one address not
        // joined yet (pages, handshakes, WebSockets before the hello).
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let Some(pending) = gate.enter(from.ip()) else {
            continue;
        };
        next += 1;
        let client = WEB_CLIENTS + next;
        let (acceptor, jobs, scenes, gate, token_check, sign_in) = (
            acceptor.clone(),
            jobs.clone(),
            scenes.clone(),
            gate.clone(),
            token_check.clone(),
            sign_in.clone(),
        );
        let fetch = fetch.clone();
        tokio::spawn(async move {
            let entry = Entry {
                gate,
                ip: from.ip(),
                pending,
                token_check,
                sign_in,
                fetch,
            };
            if let Err(e) = connection(tcp, acceptor, client, jobs, scenes, entry).await {
                log(&format!("web connection {next}: {e}"));
            }
            drop(slot);
        });
    }
}

/// Where a connection comes from, not joined yet.
struct Entry {
    gate: Arc<Gate>,
    ip: std::net::IpAddr,
    pending: Pending,
    /// Phase 13: a network's checker of sign-in tokens.
    token_check: Option<crate::server::TokenCheck>,
    /// What it tells before a join (the sign-in page, 2026-11-20).
    sign_in: crate::sign_in::SignInOptions,
    /// What hands out the pieces of large data.
    fetch: Arc<crate::fetch::Hub>,
}

/// An HTTP request's head.
struct Request {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
}

impl Request {
    fn parse(head: &[u8]) -> Option<Request> {
        let text = std::str::from_utf8(head).ok()?;
        let mut lines = text.split("\r\n");
        let mut first = lines.next()?.split(' ');
        let (method, target, version) = (first.next()?, first.next()?, first.next()?);
        if !version.starts_with("HTTP/1.") || first.next().is_some() {
            return None;
        }
        let path = target.split(['?', '#']).next()?.to_owned();
        let mut headers = BTreeMap::new();
        for line in lines.filter(|l| !l.is_empty()) {
            let (name, value) = line.split_once(':')?;
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
        Some(Request {
            method: method.to_owned(),
            path,
            headers,
        })
    }

    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map(String::as_str).unwrap_or("")
    }

    fn is_websocket(&self) -> bool {
        self.header("upgrade").eq_ignore_ascii_case("websocket")
            && self
                .header("connection")
                .split(',')
                .any(|t| t.trim().eq_ignore_ascii_case("upgrade"))
            && self.header("sec-websocket-version") == "13"
            && !self.header("sec-websocket-key").is_empty()
    }

    /// A page of another site may not open the WebSocket (it would still
    /// need an access code; this is defence in depth).
    fn same_origin(&self) -> bool {
        match self.headers.get("origin") {
            None => true,
            Some(o) => o.strip_prefix("https://") == Some(self.header("host")),
        }
    }

    /// The host, if it is a plain host name or address with a port.
    fn plain_host(&self) -> Option<&str> {
        let h = self.header("host");
        (!h.is_empty()
            && h.len() <= 255
            && h.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b)))
        .then_some(h)
    }
}

/// Reads up to the end of the request head; returns it and what came
/// after it.
async fn read_head<S: AsyncRead + Unpin>(stream: &mut S) -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut buf = Vec::with_capacity(1024);
    let mut piece = [0u8; 1024];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = buf.split_off(end + 4);
            buf.truncate(end);
            return Ok((buf, rest));
        }
        if buf.len() > MAX_HEAD {
            return Err("request head too large".into());
        }
        let n = stream.read(&mut piece).await.map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connection closed in the request".into());
        }
        buf.extend_from_slice(&piece[..n]);
    }
}

async fn respond<S: AsyncWrite + Unpin>(
    stream: &mut S,
    status: &str,
    headers: &[(&str, String)],
    body: &[u8],
    head_only: bool,
) -> Result<(), String> {
    let mut text = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\nX-Frame-Options: DENY\r\n",
        body.len()
    );
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str("\r\n");
    stream
        .write_all(text.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    if !head_only {
        stream.write_all(body).await.map_err(|e| e.to_string())?;
    }
    stream.flush().await.map_err(|e| e.to_string())?;
    let _ = stream.shutdown().await;
    Ok(())
}

/// One web connection: a file, or the WebSocket.
async fn connection(
    tcp: TcpStream,
    acceptor: tokio_rustls::TlsAcceptor,
    client: u64,
    jobs: std_mpsc::Sender<Job>,
    scenes: Arc<Scenes>,
    entry: Entry,
) -> Result<(), String> {
    let _ = tcp.set_nodelay(true);
    // A browser that does not trust the certificate yet hangs up here:
    // not worth a line in the log.
    let Ok(Ok(mut tls)) = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(tcp)).await
    else {
        return Ok(());
    };
    let (head, rest) = tokio::time::timeout(Duration::from_secs(10), read_head(&mut tls))
        .await
        .map_err(|_| "no request in 10 s".to_owned())??;
    let Some(req) = Request::parse(&head) else {
        return respond(&mut tls, "400 Bad Request", &[], b"bad request", false).await;
    };
    let head_only = req.method == "HEAD";
    if req.method != "GET" && !head_only {
        let allow = [("Allow", "GET, HEAD".to_owned())];
        return respond(&mut tls, "405 Method Not Allowed", &allow, b"", head_only).await;
    }
    if req.path == "/ws" {
        if !req.is_websocket() {
            return respond(&mut tls, "400 Bad Request", &[], b"a WebSocket", false).await;
        }
        if !req.same_origin() {
            return respond(&mut tls, "403 Forbidden", &[], b"another origin", false).await;
        }
        let accept = tokio_tungstenite::tungstenite::handshake::derive_accept_key(
            req.header("sec-websocket-key").as_bytes(),
        );
        let answer = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        tls.write_all(answer.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        return websocket(tls, rest, client, jobs, scenes, entry).await;
    }
    let path = if req.path == "/" {
        "/index.html"
    } else {
        req.path.as_str()
    };
    match FILES.iter().find(|(p, _, _)| *p == path) {
        Some((_, media, body)) => {
            let mut connect = match req.plain_host() {
                Some(h) => format!("'self' wss://{h}"),
                None => "'self'".into(),
            };
            // The organisation's sign-in (2026-11-21): the page reads its
            // provider's discovery document and exchanges the code at its
            // token endpoint, so the policy names the provider's origin —
            // taken from the server's configured issuer only, never from
            // the request.
            if let Some(origin) = entry.sign_in.oidc.as_ref().and_then(provider_origin) {
                connect.push(' ');
                connect.push_str(&origin);
            }
            let headers = [
                ("Content-Type", (*media).to_owned()),
                (
                    "Content-Security-Policy",
                    format!(
                        "default-src 'self'; connect-src {connect}; img-src 'self' data:; \
                         frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
                    ),
                ),
            ];
            respond(&mut tls, "200 OK", &headers, body.as_bytes(), head_only).await
        }
        None => respond(&mut tls, "404 Not Found", &[], b"not found", head_only).await,
    }
}

fn ws_config(max: usize) -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(max))
        .max_frame_size(Some(max))
}

async fn send<S: AsyncRead + AsyncWrite + Unpin>(
    ws: &mut WebSocketStream<S>,
    msg: &ServerMsg,
) -> Result<(), String> {
    let text = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    send_encoded(ws, Utf8Bytes::from(text)).await
}

/// Sends a message already encoded (a broadcast, encoded once for every
/// client).
async fn send_encoded<S: AsyncRead + AsyncWrite + Unpin>(
    ws: &mut WebSocketStream<S>,
    text: Utf8Bytes,
) -> Result<(), String> {
    if text.len() > MAX_MESSAGE {
        return Err(format!("message of {} bytes: too large", text.len()));
    }
    ws.send(Message::Text(text))
        .await
        .map_err(|e| e.to_string())
}

async fn refuse<S: AsyncRead + AsyncWrite + Unpin>(ws: &mut WebSocketStream<S>, reason: String) {
    let _ = send(ws, &ServerMsg::Refused { reason }).await;
    let _ = ws.close(None).await;
}

/// A WebSocket: the hello, then messages both ways.
async fn websocket<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    rest: Vec<u8>,
    client: u64,
    jobs: std_mpsc::Sender<Job>,
    scenes: Arc<Scenes>,
    entry: Entry,
) -> Result<(), String> {
    // Before the access code is checked, only a small message.
    let mut ws = WebSocketStream::from_partially_read(
        stream,
        rest,
        WsRole::Server,
        Some(ws_config(MAX_HELLO)),
    )
    .await;
    let first = tokio::time::timeout(Duration::from_secs(10), ws.next())
        .await
        .map_err(|_| "no hello in 10 s".to_owned())?;
    let hello: ClientMsg = match first {
        Some(Ok(Message::Text(t))) => {
            serde_json::from_str(t.as_str()).map_err(|e| format!("bad message: {e}"))?
        }
        Some(Ok(_)) => return Err("no hello".into()),
        Some(Err(e)) => return Err(e.to_string()),
        None => return Ok(()),
    };
    let (protocol, user, code, options, id_token) = match hello {
        // The join page's question: answered, then the WebSocket goes.
        ClientMsg::SignInOptions { protocol } => {
            let msg = if protocol == PROTOCOL {
                ServerMsg::SignIn(entry.sign_in)
            } else {
                ServerMsg::Refused {
                    reason: crate::protocol_refusal(protocol),
                }
            };
            let _ = send(&mut ws, &msg).await;
            let _ = ws.close(None).await;
            return Ok(());
        }
        ClientMsg::Hello {
            protocol,
            user,
            code,
            ..
        } => (protocol, user, code, JoinOptions::default(), None),
        // A viewer: no model's copy, its routes and tiles.
        ClientMsg::Join {
            protocol,
            user,
            code,
            since,
            routes,
            tiles,
            see_as,
            id_token,
            ..
        } => (
            protocol,
            user,
            code,
            JoinOptions {
                since,
                routes,
                tiles,
                see_as,
                ..JoinOptions::default()
            },
            id_token,
        ),
        _ => return Err("no hello".into()),
    };
    if protocol != PROTOCOL {
        refuse(&mut ws, crate::protocol_refusal(protocol)).await;
        return Ok(());
    }
    let options = JoinOptions {
        web: true,
        ..options
    };
    let joined = crate::server::join(
        &entry.gate,
        entry.ip,
        &jobs,
        client,
        user.clone(),
        code,
        options,
        id_token.map(|t| (t, entry.token_check.clone())),
    )
    .await?;
    drop(entry.pending);
    let joined = match joined {
        Ok(j) => j,
        Err(refusal) => {
            refuse(&mut ws, refusal.reason).await;
            return Ok(());
        }
    };
    log(&format!("{user} joined (web)"));
    // The client sends nothing more before the welcome: no frame is lost.
    // A viewer's messages are small (phase 13: at most
    // [`crate::MAX_WEB_MESSAGE`]).
    let ws = WebSocketStream::from_raw_socket(
        ws.into_inner(),
        WsRole::Server,
        Some(ws_config(crate::MAX_WEB_MESSAGE)),
    )
    .await;
    let lane = entry.fetch.join(client);
    let result = joined_session(ws, client, &user, joined, &jobs, &scenes, lane).await;
    let _ = jobs.send(Job::Leave {
        client,
        user: user.clone(),
    });
    log(&format!("{user} left (web)"));
    result
}

async fn joined_session<S: AsyncRead + AsyncWrite + Unpin>(
    mut ws: WebSocketStream<S>,
    client: u64,
    user: &str,
    joined: crate::server::Joined,
    jobs: &std_mpsc::Sender<Job>,
    scenes: &Scenes,
    lane: crate::fetch::Lane,
) -> Result<(), String> {
    let crate::fetch::Lane {
        ask,
        view: mut pieces,
        long: mut long_pieces,
    } = lane;
    send(&mut ws, &joined.welcome).await?;
    // A network's server sends no scene: the client reads tiles.
    let network = joined.own.is_some();
    let mut feed = Feed::new(joined.events, joined.own, joined.index);
    let mut view = joined.view;
    let mut sent: Option<u64> = None;
    // When to send a new scene (now: the first one).
    let mut refresh = (!network).then(Instant::now);
    let mut ping = tokio::time::interval(PING);
    let mut heard = Instant::now();
    let mut pace = Pace::new();
    loop {
        let due = refresh.unwrap_or_else(|| Instant::now() + PING);
        // One WebSocket carries both: a piece goes only while nothing else
        // waits, so a change comes after one piece at most.
        tokio::select! {
            biased;
            _ = ping.tick() => {
                if heard.elapsed() > SILENT {
                    return Err(format!("silent for {} s", SILENT.as_secs()));
                }
                ws.send(Message::Ping(Default::default()))
                    .await
                    .map_err(|e| e.to_string())?;
            }
            _ = tokio::time::sleep_until(due), if refresh.is_some() => {
                refresh = None;
                let (revision, text) = scenes.current(jobs).await?;
                if sent != Some(revision) {
                    ws.send(Message::Text(text)).await.map_err(|e| e.to_string())?;
                    sent = Some(revision);
                }
            }
            item = feed.next() => match item {
                Ok(item) => {
                    if let Item::Event(ev) = &item
                        && let ServerMsg::Applied { op, line, .. } = &*ev.msg
                        && !network
                        && changes_scene(op, line)
                        && refresh.is_none()
                    {
                        refresh = Some(Instant::now() + SCENE_DELAY);
                    }
                    let (d, answer) = deliver(&mut view, client, item);
                    match d {
                        Some(Deliver::Shared(text)) => send_encoded(&mut ws, text).await?,
                        Some(Deliver::Own(m)) => send(&mut ws, &m).await?,
                        None => {}
                    }
                    if let Some(a) = answer {
                        send(&mut ws, &a).await?;
                    }
                }
                Err(FeedEnd::Lagged) => {
                    let text = "too far behind the server: join again".to_owned();
                    let _ = send(&mut ws, &ServerMsg::Notice { text }).await;
                    let _ = ws.close(None).await;
                    return Err("client too far behind".into());
                }
                Err(FeedEnd::LetGo) => {
                    let text = "the server let this connection go: join again".to_owned();
                    let _ = send(&mut ws, &ServerMsg::Notice { text }).await;
                    let _ = ws.close(None).await;
                    return Err("client let go".into());
                }
                Err(FeedEnd::Closed) => return Ok(()),
            },
            incoming = ws.next() => {
                heard = Instant::now();
                match incoming {
                    None | Some(Ok(Message::Close(_))) => return Ok(()),
                    Some(Err(e)) => return Err(e.to_string()),
                    Some(Ok(Message::Text(t))) => {
                        let msg: ClientMsg = serde_json::from_str(t.as_str())
                            .map_err(|e| format!("bad message: {e}"))?;
                        // The web client only views: no edits, no locks.
                        let answer = match msg {
                            ClientMsg::Request { id, .. } | ClientMsg::RequestOn { id, .. } => {
                                Some(ServerMsg::Response {
                                    id,
                                    result: Err(VIEW_ONLY.into()),
                                })
                            }
                            ClientMsg::Lock { .. } => Some(ServerMsg::Notice {
                                text: VIEW_ONLY.into(),
                            }),
                            ClientMsg::Fetch { queue, items } => {
                                ask.fetch(queue, items, pace.fetch.take())
                            }
                            msg => dispatch(msg, client, user, jobs, &mut pace).await?,
                        };
                        if let Some(answer) = answer {
                            send(&mut ws, &answer).await?;
                        }
                    }
                    Some(Ok(Message::Binary(_))) => return Err("binary message".into()),
                    Some(Ok(_)) => {}
                }
            }
            Some(piece) = pieces.recv() => send_piece(&mut ws, &piece).await?,
            Some(piece) = long_pieces.recv() => send_piece(&mut ws, &piece).await?,
        }
    }
}

/// An answer to a fetch, whole in one binary message.
async fn send_piece<S: AsyncRead + AsyncWrite + Unpin>(
    ws: &mut WebSocketStream<S>,
    piece: &crate::fetch::Answer,
) -> Result<(), String> {
    ws.send(Message::Binary(piece.frame.clone().into()))
        .await
        .map_err(|e| e.to_string())
}

/// The last scene made (shared by the web clients), as its message's
/// text.
struct Scenes {
    last: tokio::sync::Mutex<Option<(u64, Utf8Bytes)>>,
    /// The wire types the last scene's library left out, in words: logged
    /// when they change, not with every scene.
    left_out: Arc<std::sync::Mutex<Vec<String>>>,
    /// Where project library files are written to be read.
    work: PathBuf,
}

impl Scenes {
    fn new() -> Self {
        Self {
            last: tokio::sync::Mutex::new(None),
            left_out: Arc::default(),
            work: std::env::temp_dir().join(format!("ohl-web-{}", crate::random_code(8))),
        }
    }

    /// The current scene: the one kept, or a new one when the line or its
    /// libraries changed since (one is made at a time).
    async fn current(&self, jobs: &std_mpsc::Sender<Job>) -> Result<(u64, Utf8Bytes), String> {
        let mut last = self.last.lock().await;
        let (tx, rx) = oneshot::channel();
        jobs.send(Job::Scene {
            have: last.as_ref().map(|(r, _)| *r),
            reply: tx,
        })
        .map_err(|_| "server stopped")?;
        let Some(source) = rx.await.map_err(|_| "server stopped")?? else {
            return last.clone().ok_or_else(|| "no scene".to_owned());
        };
        let revision = source.revision;
        let work = self.work.clone();
        let left_out = self.left_out.clone();
        let text = tokio::task::spawn_blocking(move || {
            let (scene, now) = scene(source, &work);
            let mut before = left_out.lock().unwrap_or_else(|e| e.into_inner());
            for n in now.iter().filter(|n| !before.contains(n)) {
                log(n);
            }
            *before = now;
            drop(before);
            serde_json::to_string(&ServerMsg::Scene(Box::new(scene)))
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
        if text.len() > MAX_MESSAGE {
            return Err(format!("scene of {} bytes: too large", text.len()));
        }
        let text = Utf8Bytes::from(text);
        *last = Some((revision, text.clone()));
        Ok((revision, text))
    }
}

impl Drop for Scenes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.work);
    }
}

/// Why a web client's edit is refused.
pub const VIEW_ONLY: &str = "the web client only views the project (a viewer): edit in OHL-Design";

/// Points of a span sent to web clients at most (its ends kept): a sag
/// curve drawn smooth, a light message for long lines.
pub const SCENE_SPAN_POINTS: usize = 24;

/// About `n` points of `points`, evenly, its ends kept.
pub(crate) fn thin(points: &[[f64; 3]], n: usize) -> Vec<[f64; 3]> {
    if points.len() <= n || n < 2 {
        return points.to_vec();
    }
    let step = (points.len() - 1) as f64 / (n - 1) as f64;
    (0..n)
        .map(|k| points[((k as f64 * step).round() as usize).min(points.len() - 1)])
        .collect()
}

pub(crate) fn mm(p: &[f64; 3]) -> [f64; 3] {
    p.map(|x| (x * 1000.0).round() / 1000.0)
}

/// The project's files of a library kind, written to a folder of `work`
/// to be loaded (`None`: the project has none).
pub(crate) fn library_dir(
    files: Option<&Vec<(String, String)>>,
    work: &Path,
    kind: &str,
) -> Result<Option<PathBuf>, String> {
    let Some(files) = files.filter(|f| !f.is_empty()) else {
        return Ok(None);
    };
    // The working folder only its owner enters (security review
    // 2026-10-26, L6); made again after each scene.
    crate::private_dir(work).map_err(|e| format!("{}: {e}", work.display()))?;
    let dir = work.join(format!("{kind}-{}", crate::random_code(8)));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    for (name, text) in files {
        if !ohl_session::safe_file_name(name) {
            return Err(format!("library file \"{name}\": not a plain file name"));
        }
        std::fs::write(dir.join(name), text).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(Some(dir))
}

/// What a scene says of a line with a reference state of its structures
/// or measured foot movements: the server does not check them (it reads
/// no structure model), so its scene takes the structures as drawn.
pub(crate) const STRUCTURES_AS_DRAWN: &str = "structures as drawn: the line's reference state \
    of the structures and their measured foot movements are not used in this view (OHL-Design \
    and the command line take them)";

/// What a wire library left out when it was read, as the server's notes
/// and its log say it: one text per wire type, in the words every program
/// uses ([`ohl_cables::Skipped`]).
pub(crate) fn wires_left_out(cables: &ohl_cables::Library) -> Vec<String> {
    cables
        .skipped()
        .iter()
        .map(|s| format!("wire library: {s}"))
        .collect()
}

/// Makes a scene: the line resolved with the project's libraries (else
/// the shipped ones) and solved in [`SCENE_CASE`]. What fails is noted,
/// the wire types left out of the wire library given again for the log.
pub(crate) fn scene(source: SceneSource, work: &Path) -> (Scene, Vec<String>) {
    use ohl_core::files::shipped_library;
    let mut notes = Vec::new();
    let project = |kind: &str| source.libraries.get(kind);
    // Wires: the project's library files, else the shipped library.
    let mut cables = ohl_cables::Library::default();
    match project("cables").filter(|f| !f.is_empty()) {
        Some(files) => {
            for (name, text) in files {
                if let Err(e) = cables.add_toml(Path::new(name), text) {
                    notes.push(format!("wire library {name}: {e}"));
                }
            }
        }
        None => match ohl_cables::Library::load(&shipped_library("cables")) {
            Ok(l) => cables = l,
            Err(e) => notes.push(format!("wire library: {e}")),
        },
    }
    let left_out = wires_left_out(&cables);
    notes.extend(left_out.iter().cloned());
    // Typed structures get their attachments from the structure types,
    // strings their weight and wind area from their insulator assemblies.
    let mut line = source.line;
    if ohl_session::libraries::needed(&line) {
        let resolved = (|| -> Result<ohl_line::Line, String> {
            let dir =
                |kind: &str| -> Result<PathBuf, String> {
                    Ok(library_dir(project(kind), work, kind)?
                        .unwrap_or_else(|| shipped_library(kind)))
                };
            let structures = ohl_structures::StructureLibrary::load_dir(&dir("structures")?)
                .map_err(|e| e.to_string())?;
            let insulators = ohl_structures::InsulatorLibrary::load_dir(&dir("insulators")?)
                .map_err(|e| e.to_string())?;
            line.resolve(&structures, &insulators)
                .map_err(|e| e.to_string())
        })();
        match resolved {
            Ok(l) => line = l,
            Err(e) => notes.push(format!("structure types: {e}")),
        }
        let _ = std::fs::remove_dir_all(work);
    }
    // The structures' reference state and foot movements (OHL-Design's)
    // are not checked here: the scene takes the structures as drawn, said.
    if line.reference.is_some() || line.has_foot_movements() {
        notes.push(STRUCTURES_AS_DRAWN.into());
    }
    let case = ohl_weather::WeatherCase::still(
        SCENE_CASE,
        ohl_core::units::Temperature::from_celsius(15.0),
    );
    let solved = ohl_line::solve::solve_line(&line, &cables, &case);
    // (One that is no real wire, or lost some of it, as not solved.)
    let wires = ohl_implausible::as_solved(&line, &cables, &case, solved)
        .into_iter()
        .zip(&line.sections)
        .map(|(result, section)| match result {
            Ok(shape) => SceneWire {
                section: section.id.clone(),
                spans: shape
                    .spans
                    .iter()
                    .map(|s| SceneSpan {
                        points: thin(&s.points, SCENE_SPAN_POINTS).iter().map(mm).collect(),
                        sag: s.sag,
                        max_tension: s.max_tension,
                    })
                    .collect(),
                error: None,
            },
            Err(e) => SceneWire {
                section: section.id.clone(),
                spans: Vec::new(),
                error: Some(e.to_string()),
            },
        })
        .collect();
    let scene = Scene {
        seq: source.seq,
        revision: source.revision,
        line,
        case: SCENE_CASE.into(),
        wires,
        notes,
    };
    (scene, left_out)
}

#[cfg(test)]
mod tests;
