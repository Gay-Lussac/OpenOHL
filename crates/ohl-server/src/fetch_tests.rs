// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::tests::WAIT;

/// A shelf of invented pieces: `size` bytes each, column 13 not there,
/// column 14 only for who sees the lines near the origin, column 15 not
/// readable, column 16 failing hard.
#[derive(Clone)]
struct Invented {
    size: usize,
    open: Arc<AtomicBool>,
    reads: Arc<AtomicUsize>,
    /// Read one after the other: (row, column).
    order: Arc<Mutex<Vec<(i32, i32)>>>,
    problem: Arc<Mutex<Option<String>>>,
    /// The file there now, and the one this reader has open.
    file: Arc<AtomicUsize>,
    open_file: usize,
}

impl Invented {
    fn new(size: usize) -> Self {
        Self {
            size,
            open: Arc::new(AtomicBool::new(true)),
            reads: Arc::default(),
            order: Arc::default(),
            problem: Arc::default(),
            file: Arc::default(),
            open_file: 0,
        }
    }

    fn bytes(&self, i: &FetchItem) -> Vec<u8> {
        let mark = (i.x * 31 + i.y) as u8 ^ self.open_file as u8;
        vec![mark; self.size]
    }
}

impl Shelf for Invented {
    fn look(&mut self) -> Result<Vec<BackgroundKind>, String> {
        self.open_file = self.file.load(Ordering::SeqCst);
        if let Some(p) = self.problem.lock().unwrap().clone() {
            return Err(p);
        }
        Ok(vec![BackgroundKind {
            kind: PHOTO.into(),
            of: "one".into(),
            crs: String::new(),
            x0: 0.0,
            y0: 0.0,
            cell: 1.0,
            side: 256,
            finest: 0,
            coarsest: 9,
            everywhere: 5,
            credit: "Invented Survey".into(),
        }])
    }

    fn which(&self) -> u64 {
        self.open_file as u64
    }

    fn read(&mut self, i: &FetchItem, area: &Area) -> Result<Got, String> {
        while !self.open.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.order.lock().unwrap().push((i.y, i.x));
        if i.kind != PHOTO {
            return Ok(Got::Unknown);
        }
        Ok(match i.x {
            13 => Got::Nothing,
            14 if !area.reaches(([0.0, 0.0], [10.0, 10.0]), 100.0) => Got::Nothing,
            15 => return Err("the page is damaged".into()),
            16 => panic!("a page nobody foresaw"),
            _ => Got::Blocks(vec![self.bytes(i)]),
        })
    }
}

/// A hub of `shelf` whose clients see every line.
fn hub(shelf: &Invented, readers: usize) -> Arc<Hub> {
    let shelves = vec![shelf.clone(); readers];
    Hub::start(shelves, Box::new(|_| {}), Box::new(|_| {})).unwrap()
}

fn join(hub: &Arc<Hub>, id: u64) -> Lane {
    let lane = hub.join(id);
    hub.lines_seen(id, None);
    lane
}

fn item(id: u64, x: i32) -> FetchItem {
    FetchItem {
        id,
        kind: PHOTO.into(),
        of: "one".into(),
        level: 3,
        x,
        ..FetchItem::default()
    }
}

/// The next answer of a queue.
fn next(answers: &mut mpsc::UnboundedReceiver<Answer>) -> Fetched {
    let until = Instant::now() + WAIT;
    loop {
        match answers.try_recv() {
            Ok(a) => return read(&a.frame),
            Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(1)),
            Err(e) => panic!("no answer: {e}"),
        }
    }
}

fn read(frame: &[u8]) -> Fetched {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut bytes = frame;
    rt.block_on(read_frame(&mut bytes)).unwrap().unwrap()
}

fn wait(what: &str, mut until: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while !until() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn reason(refused: Option<crate::ServerMsg>) -> String {
    match refused {
        Some(crate::ServerMsg::FetchRefused { reason, .. }) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_piece_comes_as_stored_or_the_client_has_it() {
    let shelf = Invented::new(1000);
    let hub = hub(&shelf, 2);
    let mut lane = join(&hub, 1);
    assert!(
        lane.ask
            .fetch(Queue::View, vec![item(1, 7)], true)
            .is_none()
    );
    let a = next(&mut lane.view);
    let whole = shelf.bytes(&item(1, 7));
    assert_eq!((a.header.id, a.header.state), (1, State::Sent));
    assert_eq!(a.header.lengths, [1000]);
    assert_eq!(a.header.digest, Some(digest(&whole)));
    assert_eq!(a.bytes, whole);
    // Held already (its letters large or small); another digest: sent.
    for (id, have, state) in [
        (2, digest(&whole), State::Have),
        (3, digest(&whole).to_uppercase(), State::Have),
        (4, digest(b"older"), State::Sent),
    ] {
        let i = FetchItem {
            have: Some(have),
            ..item(id, 7)
        };
        assert!(lane.ask.fetch(Queue::View, vec![i], true).is_none());
        let a = next(&mut lane.view);
        assert_eq!((a.header.id, a.header.state), (id, state));
        assert_eq!(a.bytes.is_empty(), state == State::Have);
        assert_eq!(a.header.digest, Some(digest(&whole)));
    }
    // Not there, a kind of a later program, one not readable, one that
    // fails hard: each answered, the next one comes.
    let later = FetchItem {
        kind: "points".into(),
        classes: vec![2, 6],
        ..item(6, 1)
    };
    let list = vec![item(5, 13), later, item(7, 15), item(8, 16), item(9, 1)];
    assert!(lane.ask.fetch(Queue::View, list, true).is_none());
    let got: Vec<_> = (0..5).map(|_| next(&mut lane.view).header).collect();
    let of = |id: u64| got.iter().find(|h| h.id == id).unwrap();
    assert_eq!(of(5).state, State::None);
    assert_eq!(of(6).state, State::Unknown);
    assert_eq!((of(7).state, of(8).state), (State::None, State::None));
    assert_eq!(of(9).state, State::Sent);
    assert!(
        hub.status().contains("2 tiles could not be read"),
        "{}",
        hub.status()
    );
    hub.stop();
}

#[test]
fn not_there_and_not_allowed_are_one_answer() {
    let shelf = Invented::new(100);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let hub = Hub::start(
        vec![shelf.clone()],
        Box::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        }),
        Box::new(|_| {}),
    )
    .unwrap();
    let mut lane = hub.join(1);
    let held = digest(&shelf.bytes(&item(0, 14)));
    let secret = FetchItem {
        have: Some(held.clone()),
        ..item(1, 14)
    };
    assert!(
        lane.ask
            .fetch(Queue::View, vec![secret, item(2, 13)], true)
            .is_none()
    );
    // Nothing is read before the lines the user sees are known.
    wait("the lines asked for", || asked.load(Ordering::SeqCst) == 1);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(shelf.reads.load(Ordering::SeqCst), 0);
    let far = Lines {
        alignments: vec![vec![[5000.0, 0.0], [6000.0, 0.0]]],
        ..Lines::default()
    };
    hub.lines_seen(1, Some(Box::new(|| far)));
    // The digest of a tile one may not see opens nothing: the answers
    // differ in their id alone.
    let (mut a, b) = (next(&mut lane.view), next(&mut lane.view));
    assert_eq!(
        (a.header.state, a.header.digest.clone()),
        (State::None, None)
    );
    a.header.id = b.header.id;
    assert_eq!(a, b);
    // Who sees the line there gets it.
    let mut other = hub.join(2);
    let near = Lines {
        structures: vec![[50.0, 50.0]],
        ..Lines::default()
    };
    hub.lines_seen(2, Some(Box::new(|| near)));
    let i = FetchItem {
        have: Some(held),
        ..item(1, 14)
    };
    assert!(other.ask.fetch(Queue::View, vec![i], true).is_none());
    assert_eq!(next(&mut other.view).header.state, State::Have);
    // Their lines are not asked for again at each list.
    assert!(
        lane.ask
            .fetch(Queue::View, vec![item(3, 1)], true)
            .is_none()
    );
    next(&mut lane.view);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    hub.stop();
}

#[test]
fn what_left_the_view_is_not_sent() {
    let shelf = Invented::new(100);
    shelf.open.store(false, Ordering::SeqCst);
    let hub = hub(&shelf, 1);
    let mut lane = join(&hub, 1);
    let list = |ids: std::ops::Range<u64>| ids.map(|i| item(i, 100 + i as i32)).collect::<Vec<_>>();
    assert!(lane.ask.fetch(Queue::View, list(0..50), true).is_none());
    // The first is being read when the view moves on; item 40 is still
    // wanted, and the first one listed again, as it has not come yet.
    wait("a piece being read", || {
        hub.lock().clients.get(&1).is_some_and(|c| c.reading)
    });
    let mut moved = list(40..41);
    moved.extend(list(0..1));
    moved.extend(list(60..62));
    assert!(lane.ask.fetch(Queue::View, moved, true).is_none());
    shelf.open.store(true, Ordering::SeqCst);
    let ids: Vec<u64> = (0..4).map(|_| next(&mut lane.view).header.id).collect();
    assert_eq!(ids, [0, 40, 60, 61]);
    std::thread::sleep(Duration::from_millis(50));
    assert!(lane.view.try_recv().is_err(), "sent once, and nothing else");
    assert_eq!(shelf.reads.load(Ordering::SeqCst), 4);
    hub.stop();
}

#[test]
fn a_long_fetch_keeps_its_place() {
    let shelf = Invented::new(100);
    shelf.open.store(false, Ordering::SeqCst);
    let hub = hub(&shelf, 1);
    let mut lane = join(&hub, 1);
    assert!(
        lane.ask
            .fetch(Queue::Long, vec![item(1, 1)], true)
            .is_none()
    );
    let two = vec![item(2, 2), item(3, 3)];
    assert!(reason(lane.ask.fetch(Queue::Long, two, true)).contains("one long fetch"));
    let more = lane.ask.fetch(Queue::Long, vec![item(4, 4)], true);
    assert!(reason(more).contains("the last one is not done"));
    // The view's lists do not touch it.
    assert!(
        lane.ask
            .fetch(Queue::View, vec![item(5, 5)], true)
            .is_none()
    );
    assert!(lane.ask.fetch(Queue::View, vec![], true).is_none());
    shelf.open.store(true, Ordering::SeqCst);
    assert_eq!(next(&mut lane.long).header.queue, Queue::Long);
    // Sent: the next one may come.
    assert!(
        lane.ask
            .fetch(Queue::Long, vec![item(6, 6)], true)
            .is_none()
    );
    assert_eq!(next(&mut lane.long).header.id, 6);
    hub.stop();
}

#[test]
fn wrong_lists_are_refused_in_words() {
    let hub = hub(&Invented::new(10), 1);
    let mut lane = join(&hub, 1);
    let many = (0..=MAX_ITEMS as u64).map(|i| item(i, 1)).collect();
    assert!(reason(lane.ask.fetch(Queue::View, many, true)).contains("256 pieces"));
    let long = "x".repeat(MAX_TEXT + 1);
    let wrong = [
        FetchItem {
            kind: long.clone(),
            ..item(1, 1)
        },
        FetchItem {
            of: long.clone(),
            ..item(1, 1)
        },
        FetchItem {
            have: Some(long),
            ..item(1, 1)
        },
    ];
    for i in wrong {
        assert!(reason(lane.ask.fetch(Queue::View, vec![i], true)).contains("80 characters"));
    }
    let classes = FetchItem {
        classes: vec![2; MAX_CLASSES + 1],
        ..item(1, 1)
    };
    assert!(reason(lane.ask.fetch(Queue::View, vec![classes], true)).contains("classes"));
    assert!(reason(lane.ask.fetch(Queue::View, vec![], false)).contains("slow down"));
    // Any place is answered.
    let mut odd = Vec::new();
    for (k, (level, x, y)) in [(i8::MIN, i32::MIN, i32::MIN), (i8::MAX, i32::MAX, i32::MAX)]
        .into_iter()
        .enumerate()
    {
        odd.push(FetchItem {
            level,
            x,
            y,
            kind: "nothing".into(),
            ..item(k as u64, 0)
        });
    }
    assert!(lane.ask.fetch(Queue::View, odd, true).is_none());
    assert_eq!(next(&mut lane.view).header.state, State::Unknown);
    assert_eq!(next(&mut lane.view).header.state, State::Unknown);
    hub.stop();
}

/// A list of any length is read without keeping it.
#[test]
fn a_list_too_long_is_not_kept() {
    let one = serde_json::to_string(&item(1, 1)).unwrap();
    let text = |n: usize| {
        let all = vec![one.as_str(); n].join(",");
        format!(r#"{{"type":"fetch","queue":"view","items":[{all}]}}"#)
    };
    for (n, kept) in [(3, 3), (MAX_ITEMS, MAX_ITEMS), (50_000, MAX_ITEMS + 1)] {
        match serde_json::from_str::<crate::ClientMsg>(&text(n)).unwrap() {
            crate::ClientMsg::Fetch { queue, items } => {
                assert_eq!((queue, items.len()), (Queue::View, kept));
            }
            other => panic!("{other:?}"),
        }
    }
    // Numbers no place has: an error in words, no panic.
    let far = text(1).replace(r#""x":1"#, r#""x":99999999999"#);
    assert!(serde_json::from_str::<crate::ClientMsg>(&far).is_err());
}

#[test]
fn a_client_that_does_not_read_holds_no_more_than_the_limit() {
    let size = 100_000;
    let shelf = Invented::new(size);
    let hub = hub(&shelf, 2);
    let mut slow = join(&hub, 1);
    let mut quick = join(&hub, 2);
    let list = |from: u64| (from..from + 60).map(|i| item(i, 100)).collect::<Vec<_>>();
    assert!(slow.ask.fetch(Queue::View, list(0), true).is_none());
    let full = MAX_WAITING.div_ceil(size + 200)..=MAX_WAITING / size + 1;
    wait("as many as it may hold", || {
        full.contains(&shelf.reads.load(Ordering::SeqCst))
            && !hub.lock().clients.get(&1).is_some_and(|c| c.reading)
    });
    std::thread::sleep(Duration::from_millis(50));
    let held = hub.lock().clients.get(&1).unwrap().waiting;
    assert!(
        held >= MAX_WAITING && held <= MAX_WAITING + size + 500,
        "{held}"
    );
    // The others go on; and it does once it reads.
    assert!(quick.ask.fetch(Queue::View, list(0), true).is_none());
    for _ in 0..60 {
        next(&mut quick.view);
    }
    for _ in 0..60 {
        next(&mut slow.view);
    }
    assert_eq!(hub.lock().clients.get(&1).unwrap().waiting, 0);
    // One gone with a full queue leaves nothing behind.
    assert!(slow.ask.fetch(Queue::View, list(100), true).is_none());
    drop(slow);
    wait("gone", || !hub.lock().clients.contains_key(&1));
    hub.stop();
}

/// Everybody has a turn: a client with a long list does not keep one with a
/// short one waiting.
#[test]
fn each_client_has_its_turn() {
    let shelf = Invented::new(10);
    shelf.open.store(false, Ordering::SeqCst);
    let hub = hub(&shelf, 1);
    let mut lanes: Vec<Lane> = (1..=3).map(|c| join(&hub, c)).collect();
    for (c, lane) in lanes.iter().enumerate() {
        let list = (0..20).map(|k| FetchItem {
            y: c as i32,
            ..item(k, 100)
        });
        assert!(lane.ask.fetch(Queue::View, list.collect(), true).is_none());
    }
    shelf.open.store(true, Ordering::SeqCst);
    for lane in &mut lanes {
        for _ in 0..20 {
            next(&mut lane.view);
        }
    }
    // (The first may have been read alone, before the others asked.)
    let order: Vec<i32> = shelf.order.lock().unwrap().iter().map(|o| o.0).collect();
    for w in order[1..].windows(3).take(50) {
        let all: HashSet<i32> = w.iter().copied().collect();
        assert_eq!(all.len(), 3, "{order:?}");
    }
    hub.stop();
}

/// More than a share a second waits.
#[test]
fn a_share_of_bytes_a_second() {
    let shelf = Invented::new(1_000_000);
    let hub = hub(&shelf, 2);
    let mut lane = join(&hub, 1);
    let list: Vec<_> = (0..15).map(|i| item(i, 100)).collect();
    let started = Instant::now();
    assert!(lane.ask.fetch(Queue::View, list, true).is_none());
    for _ in 0..15 {
        next(&mut lane.view);
    }
    // 15 MB: 6 at once, the last read once the share is there again.
    let least = (14e6 - BYTES_PER_SECOND / 4.0) / BYTES_PER_SECOND;
    let took = started.elapsed().as_secs_f64();
    assert!(took > 0.9 * least, "{took} s, at least {least}");
    hub.stop();
}

/// A file that cannot be read: no background, said why; it is there as soon
/// as it can be read, and everybody is told.
#[test]
fn a_damaged_shelf_holds_nothing_until_it_can_be_read() {
    let shelf = Invented::new(10);
    *shelf.problem.lock().unwrap() = Some("a file of another kind".into());
    let told = Arc::new(AtomicUsize::new(0));
    let tell = told.clone();
    let hub = Hub::start(
        vec![shelf.clone()],
        Box::new(|_| {}),
        Box::new(move |k| {
            tell.fetch_add(k.len(), Ordering::SeqCst);
        }),
    )
    .unwrap();
    assert!(hub.kinds().is_empty());
    assert_eq!(hub.status(), "not shown: a file of another kind");
    *shelf.problem.lock().unwrap() = None;
    hub.found(shelf.clone().look(), 0, true);
    assert_eq!(told.load(Ordering::SeqCst), 1);
    assert_eq!(hub.kinds().len(), 1);
    assert_eq!(hub.status(), "aerial photos");
    // Looked at again and the same: not told again.
    hub.found(shelf.clone().look(), 0, true);
    assert_eq!(told.load(Ordering::SeqCst), 1);
    hub.stop();
}

/// Another file put in its place, the same grid: everybody is told, and no
/// reader answers from the one before.
#[test]
fn another_file_of_the_same_grid_is_read_by_every_reader() {
    let shelf = Invented::new(10);
    let told = Arc::new(AtomicUsize::new(0));
    let tell = told.clone();
    let hub = Hub::start(
        vec![shelf.clone(); 3],
        Box::new(|_| {}),
        Box::new(move |_| {
            tell.fetch_add(1, Ordering::SeqCst);
        }),
    )
    .unwrap();
    let mut lane = join(&hub, 1);
    let mut id = 0;
    let mut marks = |lane: &mut Lane| {
        let list: Vec<_> = (0..60).map(|k| item(id + k, 1)).collect();
        id += 60;
        assert!(lane.ask.fetch(Queue::View, list, true).is_none());
        let got = (0..60).map(|_| next(&mut lane.view).bytes[0]);
        got.collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(marks(&mut lane), [31].into());
    shelf.file.store(4, Ordering::SeqCst);
    wait("told", || told.load(Ordering::SeqCst) == 1);
    assert_eq!(marks(&mut lane), [31 ^ 4].into());
    hub.stop();
}

/// The pace of lists on a real connection: more than twenty at once are
/// refused in words, the connection goes on, and lists are taken again.
#[test]
fn too_many_lists_are_refused_and_the_connection_goes_on() {
    let dir = crate::tests::temp("fetch-pace");
    let path = crate::tests::project(&dir);
    let server = crate::server::Server::start(&path, crate::tests::local("abcd2345")).unwrap();
    let mut bob = crate::tests::Client::join(&server.invitation_for("bob"), "bob", &dir).unwrap();
    let refusal = |m: &crate::ServerMsg| match m {
        crate::ServerMsg::FetchRefused { reason, .. } => Some(reason.clone()),
        _ => None,
    };
    let classes = FetchItem {
        classes: vec![2; MAX_CLASSES + 1],
        ..item(1000, 1)
    };
    bob.joined.link.fetch(Queue::View, vec![classes]).unwrap();
    let got = bob.pump(|m| refusal(m).is_some());
    assert!(refusal(got.last().unwrap()).unwrap().contains("32 classes"));
    for k in 0..60 {
        bob.joined
            .link
            .fetch(Queue::View, vec![item(k, 1)])
            .unwrap();
    }
    let got = bob.pump(|m| refusal(m).is_some());
    let why = refusal(got.last().unwrap()).unwrap();
    assert!(why.contains("slow down"), "{why}");
    let mut id = 100;
    wait("a list taken again", || {
        id += 1;
        std::thread::sleep(Duration::from_millis(150));
        bob.joined
            .link
            .fetch(Queue::View, vec![item(id, 1)])
            .unwrap();
        std::iter::from_fn(|| bob.joined.link.fetched())
            .any(|f| f.header.id > 100 && f.header.state == State::Unknown)
    });
    server.stop();
}

/// A project file's server knows no kind and says so.
#[test]
fn a_server_without_a_background_answers_unknown() {
    let hub = Hub::empty();
    let mut lane = hub.join(1);
    let list = vec![item(1, 1), item(2, 2)];
    assert!(lane.ask.fetch(Queue::View, list, true).is_none());
    for id in [1, 2] {
        let a = next(&mut lane.view);
        assert_eq!((a.header.id, a.header.state), (id, State::Unknown));
    }
    assert!(
        lane.ask
            .fetch(Queue::Long, vec![item(3, 1)], true)
            .is_none()
    );
    assert_eq!(next(&mut lane.long).header.state, State::Unknown);
    assert_eq!(hub.lock().clients.get(&1).unwrap().waiting, 0);
}

/// Bytes that are no answer: refused in words, never more read than said.
#[test]
fn a_damaged_answer_is_an_error() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let read = |b: &[u8]| {
        let mut b = b;
        rt.block_on(read_frame(&mut b))
    };
    assert_eq!(read(&[]), Ok(None));
    assert!(
        read(&u32::MAX.to_le_bytes())
            .unwrap_err()
            .contains("too large")
    );
    assert!(
        read(&[2, 0, 0, 0, b'x', b'x'])
            .unwrap_err()
            .contains("bad answer")
    );
    let head = |lengths: Vec<u64>| Header {
        id: 1,
        queue: Queue::View,
        state: State::Sent,
        digest: None,
        lengths,
        digests: None,
    };
    for lengths in [vec![u64::MAX, 1], vec![u64::MAX - 1], vec![1 << 40]] {
        let e = read(&frame(&head(lengths), &[])).unwrap_err();
        assert!(e.contains("too large"), "{e}");
    }
    assert!(read(&frame(&head(vec![5]), &[1, 2])).is_err());
    let two = read(&frame(&head(vec![1, 2]), &[1, 2, 3]))
        .unwrap()
        .unwrap();
    assert_eq!(two.bytes, [1, 2, 3]);
}
