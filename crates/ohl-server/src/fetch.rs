// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! **Pieces of large data a client asks for** (protocol 5, roadmap O50):
//! now the tiles of a network's terrain background — aerial photos and
//! heights —, later the points of flights and pieces of ground.
//!
//! - **Asking.** A client lists what it wants ([`crate::ClientMsg::Fetch`]):
//!   for each piece a kind, the set it is of, its place and the digest of
//!   the bytes the client holds already. A new list for the view takes the
//!   place of the one before: what left the view is not sent any more. A
//!   long fetch ([`Queue::Long`]) keeps its place, one at a time.
//! - **Answering.** One [`Header`] and the bytes as they are stored, or "you
//!   have it" ([`State::Have`]). The answers travel beside the messages, on
//!   streams of their own that yield to them, and are read by threads of
//!   their own: never by the thread that keeps the edits (`Hub`).
//! - **Rights.** The server decides by the place first; a digest opens
//!   nothing. "Not there" and "not allowed" are one answer
//!   ([`State::None`]).
//! - **Unknown kinds** are answered so ([`State::Unknown`]): a newer client
//!   or server goes on working with an older one.
//!
//! A background only: nothing is computed from what comes this way.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ohl_background::corridor::{Corridor, Pieces};
use ohl_background::height::Segment;
use serde::{Deserialize, Deserializer, Serialize};
use tokio::sync::mpsc;

use crate::server::log;

/// Pieces in one list at most.
pub const MAX_ITEMS: usize = 256;

/// Characters of a piece's kind, set and digest at most, each.
pub const MAX_TEXT: usize = 80;

/// Classes one piece names at most.
pub const MAX_CLASSES: usize = 32;

/// Bytes read for one client and not sent yet at most (and the piece that
/// goes over it).
pub const MAX_WAITING: usize = 1 << 20;

/// Bytes sent to one client a second, over a while.
pub const BYTES_PER_SECOND: f64 = 24e6;

/// An answer's header at most, bytes.
pub const MAX_HEADER: usize = 64 << 10;

/// Threads reading pieces: so many are read at once.
pub(crate) const READERS: usize = 2;

/// Answered ids kept for each client: a list naming one again (it crossed
/// the answer on the way) does not bring it twice.
const ANSWERED: usize = 4 * MAX_ITEMS;

/// How old the lines a client sees may be before they are gathered again.
const LINES_AGE: Duration = Duration::from_secs(if cfg!(test) { 5 } else { 60 });

/// The background file is looked at this often for a change.
const LOOK: Duration = if cfg!(test) {
    Duration::from_millis(500)
} else {
    Duration::from_secs(10)
};

/// The kind of the aerial photos' tiles, as [`ohl_background::photo::encode`]
/// makes them.
pub const PHOTO: &str = "photo";

/// The kind of the heights' tiles, as [`ohl_background::height::encode`]
/// makes them.
pub const HEIGHT: &str = "height";

/// The kind of the heights' tiles for browsers, as
/// [`ohl_background::height::for_browsers`] makes them.
pub const HEIGHT_WEB: &str = "height.web";

/// The two queues of a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Queue {
    /// What the view shows: a new list replaces the one before.
    View,
    /// A long fetch: one piece at a time, not replaced.
    Long,
}

/// A piece asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchItem {
    /// Chosen by the client, a new one for every wish: a piece still wanted
    /// keeps its id from list to list and comes once.
    pub id: u64,
    /// Its kind ([`PHOTO`], [`HEIGHT`], [`HEIGHT_WEB`]).
    pub kind: String,
    /// The set it is of ([`BackgroundKind::of`]).
    #[serde(default)]
    pub of: String,
    /// Its level.
    #[serde(default)]
    pub level: i8,
    /// Its column.
    #[serde(default)]
    pub x: i32,
    /// Its row.
    #[serde(default)]
    pub y: i32,
    /// The classes wanted (none: all; tiles have none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<u8>,
    /// The digest of the bytes the client holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub have: Option<String>,
}

/// What became of a piece asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Its bytes follow.
    Sent,
    /// The client holds these bytes already.
    Have,
    /// There is none, or the user may not see it: not told apart.
    None,
    /// This server does not know the kind.
    Unknown,
}

/// The answer to a [`FetchItem`]: before its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// The item's.
    pub id: u64,
    /// The item's list.
    pub queue: Queue,
    /// What became of it.
    pub state: State,
    /// SHA-256 of all its bytes (hexadecimal), when there are any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    /// The bytes of each stored block that follows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lengths: Vec<u64>,
    /// A digest for each block, where a server tells them (none does yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub digests: Option<Vec<String>>,
}

/// An answer as it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// What it is.
    pub header: Header,
    /// Its bytes, all blocks one after the other.
    pub bytes: Vec<u8>,
}

/// A set of tiles a server keeps: its grid, never which tiles there are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackgroundKind {
    /// The kind to ask for ([`FetchItem::kind`]).
    pub kind: String,
    /// The set's name ([`FetchItem::of`]): another grid has another.
    pub of: String,
    /// Its coordinate system.
    pub crs: String,
    /// Easting of the grid's north-west corner, m.
    pub x0: f64,
    /// Northing of the grid's north-west corner, m.
    pub y0: f64,
    /// Level 0's pixel or sample distance, m; level `k`'s is `2^k` of it.
    pub cell: f64,
    /// Pixels, or distances between samples, across a tile.
    pub side: u32,
    /// The finest level.
    pub finest: i8,
    /// The coarsest level.
    pub coarsest: i8,
    /// From this level on for everybody and everywhere; finer ones near the
    /// lines the user sees.
    pub everywhere: i8,
    /// Whose pictures or heights they are: shown wherever they are drawn.
    pub credit: String,
}

/// Reads at most one item more than a list may have: the rest is passed
/// over, not kept.
pub(crate) fn items_in_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FetchItem>, D::Error> {
    struct List;
    impl<'de> serde::de::Visitor<'de> for List {
        type Value = Vec<FetchItem>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a list of pieces")
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut a: A,
        ) -> Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while out.len() <= MAX_ITEMS {
                match a.next_element()? {
                    Some(i) => out.push(i),
                    None => return Ok(out),
                }
            }
            while a.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(out)
        }
    }
    d.deserialize_seq(List)
}

/// Why a list is not taken, if it is not.
fn check(queue: Queue, items: &[FetchItem]) -> Result<(), String> {
    if items.len() > MAX_ITEMS {
        return Err(format!("more than {MAX_ITEMS} pieces in one list"));
    }
    if queue == Queue::Long && items.len() > 1 {
        return Err("one long fetch at a time".into());
    }
    for i in items {
        let long = |t: &str| t.len() > MAX_TEXT;
        if long(&i.kind) || long(&i.of) || i.have.as_deref().is_some_and(long) {
            return Err(format!("a text of more than {MAX_TEXT} characters"));
        }
        if i.classes.len() > MAX_CLASSES {
            return Err(format!("more than {MAX_CLASSES} classes"));
        }
    }
    Ok(())
}

/// An answer as sent: the header's length (u32, little endian), the header
/// (JSON), the bytes.
fn frame(header: &Header, bytes: &[u8]) -> Vec<u8> {
    let head = serde_json::to_vec(header).unwrap_or_default();
    let mut out = Vec::with_capacity(4 + head.len() + bytes.len());
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(bytes);
    out
}

/// Reads the next answer of a stream; none when it ended.
pub(crate) async fn read_frame<R: tokio::io::AsyncRead + Unpin>(
    stream: &mut R,
) -> Result<Option<Fetched>, String> {
    use tokio::io::AsyncReadExt;
    let mut len = [0u8; 4];
    match stream.read_exact(&mut len).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.to_string()),
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_HEADER {
        return Err(format!("an answer's header of {len} bytes: too large"));
    }
    let head = crate::read_body(stream, len, None).await?;
    let header: Header = serde_json::from_slice(&head).map_err(|e| format!("bad answer: {e}"))?;
    let all = header
        .lengths
        .iter()
        .try_fold(0u64, |a, b| a.checked_add(*b));
    let all = match all.map(usize::try_from) {
        Some(Ok(n)) if n <= crate::MAX_MESSAGE => n,
        _ => return Err("an answer's bytes: too large".into()),
    };
    let bytes = crate::read_body(stream, all, None).await?;
    Ok(Some(Fetched { header, bytes }))
}

/// The digest of an answer's bytes, as both sides reckon it.
pub fn digest(bytes: &[u8]) -> String {
    use sha2::Digest;
    ohl_core::text::hex(&sha2::Sha256::digest(bytes))
}

/// Whether `have` names `digest` (told whatever its letters' case).
fn holds(have: Option<&str>, digest: &str) -> bool {
    have.is_some_and(|h| h.eq_ignore_ascii_case(digest))
}

/// The lines a user sees, as the authority gathers them.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Lines {
    pub(crate) alignments: Vec<Vec<[f64; 2]>>,
    pub(crate) structures: Vec<[f64; 2]>,
    pub(crate) spans: Vec<Segment>,
}

/// Lays out the lines a user sees; run by a reading thread.
pub(crate) type Gather = Box<dyn FnOnce() -> Lines + Send>;

/// Where a user may see the finer levels.
pub(crate) enum Area {
    /// They see every line.
    All,
    /// Near these lines.
    Near(Pieces),
}

impl Area {
    fn of(lines: Lines) -> Self {
        let c = Corridor::of(lines.alignments, &lines.structures, &lines.spans);
        Self::Near(Pieces::along(&c.lines, 1000.0))
    }

    /// Whether a line they see comes within `reach` of the rectangle.
    pub(crate) fn reaches(&self, rect: ([f64; 2], [f64; 2]), reach: f64) -> bool {
        match self {
            Self::All => true,
            Self::Near(p) => p.reaches(rect, reach),
        }
    }
}

/// What a shelf has for an item.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Got {
    /// Its bytes, one stored block after the other.
    Blocks(Vec<Vec<u8>>),
    /// None, or none for this user.
    Nothing,
    /// The shelf keeps no such kind.
    Unknown,
}

/// Where the pieces are read from: each reading thread has its own.
pub(crate) trait Shelf: Send {
    /// What it holds now, looked at anew; an error in words when it cannot
    /// be read.
    fn look(&mut self) -> Result<Vec<BackgroundKind>, String>;

    /// Which file it looked at last: another one in the same place, another
    /// number.
    fn which(&self) -> u64;

    /// Piece `item` for who may see `area`.
    fn read(&mut self, item: &FetchItem, area: &Area) -> Result<Got, String>;
}

/// What is known of the lines a client sees.
enum Seen {
    /// The authority has not been asked.
    NotAsked,
    /// Asked.
    Asked,
    /// Gathered, to be laid out by a reader.
    Lines(Gather),
    /// Being laid out by one.
    Laying,
    /// Known, since then.
    Area(Arc<Area>, Instant),
}

/// A client's queues and shares.
struct Client {
    view: VecDeque<FetchItem>,
    long: Option<FetchItem>,
    /// A piece of its is being read: one at a time, so nobody has more of
    /// the readers than another.
    reading: bool,
    /// A long fetch is being read or waits to be sent.
    long_out: bool,
    /// Bytes read and not sent.
    waiting: usize,
    /// Bytes it may be sent now (below 0: later).
    credit: f64,
    credited: Instant,
    /// The ids answered last.
    answered: HashSet<u64>,
    order: VecDeque<u64>,
    seen: Seen,
    /// Lines being gathered again beside the area known.
    again: bool,
    out: [mpsc::UnboundedSender<Answer>; 2],
}

impl Client {
    fn done(&mut self, id: u64) {
        if self.answered.insert(id) {
            self.order.push_back(id);
            while self.order.len() > ANSWERED {
                if let Some(old) = self.order.pop_front() {
                    self.answered.remove(&old);
                }
            }
        }
    }

    /// When it may be read for again, if there is anything to read.
    fn ready_in(&mut self, now: Instant) -> Option<Duration> {
        if self.reading || (self.view.is_empty() && self.long.is_none()) {
            return None;
        }
        if matches!(self.seen, Seen::NotAsked | Seen::Asked | Seen::Laying)
            || self.waiting >= MAX_WAITING
        {
            // The answer of the authority or the sending wakes the readers.
            return None;
        }
        let dt = now.duration_since(self.credited).as_secs_f64();
        self.credit = (self.credit + dt * BYTES_PER_SECOND).min(BYTES_PER_SECOND / 4.0);
        self.credited = now;
        Some(if self.credit > 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(1e-3 - self.credit / BYTES_PER_SECOND)
        })
    }
}

/// An answer on its way to a client; its bytes count as waiting until it is
/// dropped.
pub(crate) struct Answer {
    pub(crate) frame: Vec<u8>,
    held: Option<(Arc<Hub>, u64, Queue)>,
}

impl Drop for Answer {
    fn drop(&mut self) {
        if let Some((hub, client, queue)) = self.held.take() {
            hub.sent(client, queue, self.frame.len());
        }
    }
}

#[derive(Default)]
struct Inner {
    clients: BTreeMap<u64, Client>,
    /// The client read for last: the next one's turn comes first.
    last: u64,
    kinds: Vec<BackgroundKind>,
    /// The file they are of ([`Shelf::which`]).
    which: u64,
    /// Why there are none, in words.
    problem: Option<String>,
    /// Changes of `kinds` or of the file: a reader that has seen fewer looks
    /// again.
    changes: u64,
    /// Pieces that could not be read.
    failed: u64,
    stop: bool,
}

/// What asks the authority for the lines a client sees.
type AskLines = Box<dyn Fn(u64) + Send + Sync>;

/// What tells everybody of other backgrounds.
type Tell = Box<dyn Fn(&[BackgroundKind]) + Send + Sync>;

/// The queues of every client and the threads that work them. A project
/// file's server has one without a shelf: it knows no kind.
pub(crate) struct Hub {
    inner: Mutex<Inner>,
    wake: Condvar,
    shelves: bool,
    ask_lines: AskLines,
    tell: Tell,
}

impl Hub {
    /// Without anything to hand out.
    pub(crate) fn empty() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::default(),
            wake: Condvar::new(),
            shelves: false,
            ask_lines: Box::new(|_| {}),
            tell: Box::new(|_| {}),
        })
    }

    /// Handing out what the shelves hold, one a reading thread. One that
    /// cannot be read holds nothing until it can.
    pub(crate) fn start<S: Shelf + 'static>(
        mut shelves: Vec<S>,
        ask_lines: AskLines,
        tell: Tell,
    ) -> Result<Arc<Self>, String> {
        let hub = Arc::new(Self {
            inner: Mutex::default(),
            wake: Condvar::new(),
            shelves: true,
            ask_lines,
            tell,
        });
        if let Some(s) = shelves.first_mut() {
            let now = s.look();
            hub.found(now, s.which(), false);
        }
        for (k, shelf) in shelves.into_iter().enumerate() {
            let hub = hub.clone();
            std::thread::Builder::new()
                .name(format!("ohl-fetch-{k}"))
                .spawn(move || hub.work(shelf, k == 0))
                .map_err(|e| e.to_string())?;
        }
        Ok(hub)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// What is held now.
    pub(crate) fn kinds(&self) -> Vec<BackgroundKind> {
        self.lock().kinds.clone()
    }

    /// What is held, or why not, in words.
    pub(crate) fn status(&self) -> String {
        let s = self.lock();
        let mut text = match (&s.problem, s.kinds.is_empty()) {
            (Some(p), _) => format!("not shown: {p}"),
            (None, true) => "nothing in it yet".into(),
            (None, false) => {
                let has = |k: &str| s.kinds.iter().any(|b| b.kind == k);
                match (has(PHOTO), has(HEIGHT)) {
                    (true, true) => "aerial photos and heights".into(),
                    (true, false) => "aerial photos".into(),
                    _ => "heights".into(),
                }
            }
        };
        if s.failed > 0 {
            text.push_str(&format!(
                "; {} tiles could not be read (see the log)",
                s.failed
            ));
        }
        text
    }

    /// A client's place; its answers come out of what is returned.
    pub(crate) fn join(self: &Arc<Self>, client: u64) -> Lane {
        let (view, view_out) = mpsc::unbounded_channel();
        let (long, long_out) = mpsc::unbounded_channel();
        let now = Instant::now();
        self.lock().clients.insert(
            client,
            Client {
                view: VecDeque::new(),
                long: None,
                reading: false,
                long_out: false,
                waiting: 0,
                credit: BYTES_PER_SECOND / 4.0,
                credited: now,
                answered: HashSet::new(),
                order: VecDeque::new(),
                seen: Seen::NotAsked,
                again: false,
                out: [view, long],
            },
        );
        Lane {
            ask: Asking {
                hub: self.clone(),
                client,
            },
            view: view_out,
            long: long_out,
        }
    }

    /// Takes a client's list, or says why not.
    fn fetch(self: &Arc<Self>, id: u64, queue: Queue, items: Vec<FetchItem>) -> Result<(), String> {
        check(queue, &items)?;
        let mut ask = false;
        {
            let mut s = self.lock();
            let known = self.shelves;
            let Some(c) = s.clients.get_mut(&id) else {
                return Err("not joined".into());
            };
            if queue == Queue::Long && (c.long.is_some() || c.long_out) && !items.is_empty() {
                return Err("one long fetch at a time: the last one is not done".into());
            }
            let mut new = items.into_iter().filter(|i| !c.answered.contains(&i.id));
            if known {
                match queue {
                    Queue::View => c.view = new.collect(),
                    Queue::Long => c.long = new.next(),
                }
                match &c.seen {
                    Seen::NotAsked => {
                        c.seen = Seen::Asked;
                        ask = true;
                    }
                    Seen::Area(area, at)
                        if matches!(**area, Area::Near(_))
                            && at.elapsed() > LINES_AGE
                            && !c.again =>
                    {
                        c.again = true;
                        ask = true;
                    }
                    _ => {}
                }
            } else {
                // Nothing is kept here: no kind is known.
                for i in new.collect::<Vec<_>>() {
                    let head = Header {
                        id: i.id,
                        queue,
                        state: State::Unknown,
                        digest: None,
                        lengths: Vec::new(),
                        digests: None,
                    };
                    let frame = frame(&head, &[]);
                    if c.waiting >= MAX_WAITING {
                        break;
                    }
                    c.done(i.id);
                    c.waiting += frame.len();
                    c.long_out |= queue == Queue::Long;
                    let held = Some((self.clone(), id, queue));
                    // A client gone meanwhile: its answer is dropped below.
                    if let Err(e) = c.out[queue as usize].send(Answer { frame, held }) {
                        let mut a = e.0;
                        a.held = None;
                        break;
                    }
                }
            }
        }
        if ask {
            (self.ask_lines)(id);
        }
        self.wake.notify_one();
        Ok(())
    }

    /// The authority's answer: the lines the client sees (none: all).
    pub(crate) fn lines_seen(&self, client: u64, lines: Option<Gather>) {
        if let Some(c) = self.lock().clients.get_mut(&client) {
            c.again = false;
            c.seen = match lines {
                Some(l) => Seen::Lines(l),
                None => Seen::Area(Arc::new(Area::All), Instant::now()),
            };
        }
        self.wake.notify_one();
    }

    /// An answer went out (or its client did).
    fn sent(&self, client: u64, queue: Queue, bytes: usize) {
        if let Some(c) = self.lock().clients.get_mut(&client) {
            c.waiting = c.waiting.saturating_sub(bytes);
            if queue == Queue::Long {
                c.long_out = false;
            }
        }
        self.wake.notify_one();
    }

    fn leave(&self, client: u64) {
        // Its answers waiting are dropped by its lane, not under the lock.
        let gone = self.lock().clients.remove(&client);
        drop(gone);
    }

    /// Lets the reading threads end.
    pub(crate) fn stop(&self) {
        self.lock().stop = true;
        self.wake.notify_all();
    }

    /// What a look at the shelf gave, and which file; `tell` everybody when
    /// either changed: tiles of the file before are not to stay.
    fn found(&self, now: Result<Vec<BackgroundKind>, String>, which: u64, tell: bool) -> u64 {
        let (kinds, problem) = match now {
            Ok(k) => (k, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let mut s = self.lock();
        let said = s.problem != problem;
        let changed = s.kinds != kinds || (s.which != which && !kinds.is_empty());
        s.which = which;
        s.problem.clone_from(&problem);
        if changed {
            s.kinds.clone_from(&kinds);
            s.changes += 1;
        }
        let changes = s.changes;
        drop(s);
        if said && let Some(p) = problem {
            log(&format!(
                "terrain background not shown: {p} (the server goes on without it)"
            ));
        }
        if changed {
            let names: Vec<&str> = kinds.iter().map(|k| k.kind.as_str()).collect();
            log(&format!("terrain background: {}", names.join(", ")));
            if tell {
                (self.tell)(&kinds);
            }
        }
        changes
    }

    /// The next piece to read, waiting for one; none: time to look at the
    /// shelf, or to stop.
    fn next(&self, look: Option<Instant>) -> Next {
        let mut s = self.lock();
        loop {
            if s.stop {
                return Next::Stop;
            }
            let now = Instant::now();
            if look.is_some_and(|l| now >= l) {
                return Next::Look;
            }
            let mut soonest: Option<Duration> = look.map(|l| l - now);
            // After the one read for last, round.
            let last = s.last;
            let turn: Vec<u64> = (s.clients.range(last + 1..))
                .chain(s.clients.range(..=last))
                .map(|(id, _)| *id)
                .collect();
            let mut pick = None;
            for id in turn {
                let Some(c) = s.clients.get_mut(&id) else {
                    continue;
                };
                if matches!(c.seen, Seen::Lines(_)) {
                    let Seen::Lines(l) = std::mem::replace(&mut c.seen, Seen::Laying) else {
                        unreachable!("looked at above")
                    };
                    return Next::Lay(id, l);
                }
                match c.ready_in(now) {
                    Some(Duration::ZERO) => {
                        pick = Some(id);
                        break;
                    }
                    Some(d) => soonest = Some(soonest.map_or(d, |s| s.min(d))),
                    None => {}
                }
            }
            if let Some(id) = pick
                && let Some(c) = s.clients.get_mut(&id)
                && let Seen::Area(area, _) = &c.seen
            {
                let area = area.clone();
                let (queue, item) = match c.view.pop_front() {
                    Some(i) => (Queue::View, Some(i)),
                    None => (Queue::Long, c.long.take()),
                };
                if let Some(item) = item {
                    c.reading = true;
                    c.long_out |= queue == Queue::Long;
                    c.done(item.id);
                    s.last = id;
                    let changes = s.changes;
                    return Next::Read(id, queue, item, area, changes);
                }
                continue;
            }
            s = match soonest {
                Some(d) => {
                    self.wake
                        .wait_timeout(s, d)
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .0
                }
                None => self
                    .wake
                    .wait(s)
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            };
        }
    }

    /// A reading thread. The one that `looks` sees to changes of the file.
    fn work<S: Shelf>(self: Arc<Self>, mut shelf: S, looks: bool) {
        let mut seen = 0;
        let mut look = looks.then(|| Instant::now() + LOOK);
        loop {
            match self.next(look) {
                Next::Stop => return,
                Next::Look => {
                    let now = guarded(|| shelf.look());
                    seen = self.found(now, shelf.which(), true);
                    look = Some(Instant::now() + LOOK);
                }
                Next::Lay(client, lines) => {
                    // (A fault in it: they see no finer tile, and the
                    // thread goes on.)
                    let area = guarded(|| Ok(Area::of(lines())));
                    let area = area.unwrap_or_else(|_| Area::of(Lines::default()));
                    let area = Arc::new(area);
                    if let Some(c) = self.lock().clients.get_mut(&client)
                        && matches!(c.seen, Seen::Laying)
                    {
                        c.seen = Seen::Area(area, Instant::now());
                    }
                    self.wake.notify_all();
                }
                Next::Read(client, queue, item, area, changes) => {
                    if changes != seen {
                        let _ = guarded(|| shelf.look());
                        seen = changes;
                    }
                    let got = guarded(|| shelf.read(&item, &area));
                    self.answer(client, queue, &item, got);
                }
            }
        }
    }

    fn answer(
        self: &Arc<Self>,
        client: u64,
        queue: Queue,
        item: &FetchItem,
        got: Result<Got, String>,
    ) {
        let mut head = Header {
            id: item.id,
            queue,
            state: State::None,
            digest: None,
            lengths: Vec::new(),
            digests: None,
        };
        let mut bytes = Vec::new();
        let mut failed = None;
        match got {
            Ok(Got::Blocks(blocks)) => {
                let lengths = blocks.iter().map(|b| b.len() as u64).collect();
                bytes = blocks.concat();
                let d = digest(&bytes);
                if holds(item.have.as_deref(), &d) {
                    head.state = State::Have;
                    bytes.clear();
                } else {
                    head.state = State::Sent;
                    head.lengths = lengths;
                }
                head.digest = Some(d);
            }
            Ok(Got::Nothing) => {}
            Ok(Got::Unknown) => head.state = State::Unknown,
            Err(e) => failed = Some(e),
        }
        let frame = frame(&head, &bytes);
        let mut s = self.lock();
        if let Some(e) = failed {
            s.failed += 1;
            // Said once in a while: a damaged file fails at every tile.
            if s.failed % 1000 == 1 {
                log(&format!(
                    "terrain background: {} {}/{}/{}: {e} ({} so far)",
                    item.kind, item.level, item.x, item.y, s.failed
                ));
            }
        }
        let Some(c) = s.clients.get_mut(&client) else {
            return;
        };
        c.reading = false;
        c.waiting += frame.len();
        c.credit -= frame.len() as f64;
        let answer = Answer {
            frame,
            held: Some((self.clone(), client, queue)),
        };
        // A client gone: the answer comes back and is dropped once the lock
        // is let go.
        let back = c.out[queue as usize].send(answer);
        drop(s);
        drop(back);
        self.wake.notify_one();
    }
}

/// What a reading thread does next.
enum Next {
    Stop,
    Look,
    Lay(u64, Gather),
    Read(u64, Queue, FetchItem, Arc<Area>, u64),
}

/// `f`, a panic in it told as an error: a damaged file ends no thread.
fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err("reading it failed".into()))
}

/// Asks for one client; it leaves when this goes.
pub(crate) struct Asking {
    hub: Arc<Hub>,
    client: u64,
}

impl Asking {
    /// Takes a list; the answer when it is refused.
    pub(crate) fn fetch(
        &self,
        queue: Queue,
        items: Vec<FetchItem>,
        in_time: bool,
    ) -> Option<crate::ServerMsg> {
        let done = if in_time {
            self.hub.fetch(self.client, queue, items)
        } else {
            Err("too many lists: slow down".into())
        };
        done.err()
            .map(|reason| crate::ServerMsg::FetchRefused { queue, reason })
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.hub.leave(self.client);
    }
}

/// A client's place at the hub.
pub(crate) struct Lane {
    pub(crate) ask: Asking,
    pub(crate) view: mpsc::UnboundedReceiver<Answer>,
    pub(crate) long: mpsc::UnboundedReceiver<Answer>,
}

/// Sends the answers of one queue on a stream of their own, opened with the
/// first one, that yields to the messages (and a long fetch to the view).
pub(crate) async fn send_answers(
    conn: &quinn::Connection,
    answers: &mut mpsc::UnboundedReceiver<Answer>,
    queue: Queue,
) -> Result<(), String> {
    let mut stream = None;
    while let Some(a) = answers.recv().await {
        let s = match &mut stream {
            Some(s) => s,
            None => {
                let s = conn.open_uni().await.map_err(|e| e.to_string())?;
                let below = match queue {
                    Queue::View => -1,
                    Queue::Long => -2,
                };
                s.set_priority(below).map_err(|e| e.to_string())?;
                stream.insert(s)
            }
        };
        s.write_all(&a.frame).await.map_err(|e| e.to_string())?;
    }
    // Nothing more to send: the connection goes on without.
    std::future::pending().await
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
