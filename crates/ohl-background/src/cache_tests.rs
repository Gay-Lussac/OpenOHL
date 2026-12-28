// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The tiles kept on this computer.

use super::*;

const ROOM: u64 = 1 << 40;

fn folder(name: &str) -> PathBuf {
    crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-tile-cache-{name}-{}", std::process::id())),
    )
}

fn owner(user: &str) -> Owner {
    Owner {
        server: "ab".repeat(32),
        user: user.into(),
    }
}

/// `n` bytes that differ with `seed`.
fn bytes(seed: u32, n: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    let next = |_| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as u8
    };
    (0..n).map(next).collect()
}

fn keep(c: &mut TileCache, set: SetId, place: Place, data: &[u8]) {
    c.keep(set, place, &digest(data), data);
}

#[test]
fn a_tile_is_kept_for_its_user_and_forgotten_with_them() {
    let dir = folder("kept");
    let mut c = TileCache::open(&dir, ROOM);
    assert_eq!(c.state(), (true, None));
    let ann = c.set(&owner("ann"), "photo", "s1", "grid").unwrap();
    let ben = c.set(&owner("ben"), "photo", "s1", "grid").unwrap();
    let (at, a) = ((-1, 3, -4), bytes(1, 9000));
    keep(&mut c, ann, at, &a);
    assert_eq!(c.digest_at(ann, at), Some(digest(&a)));
    // Another user of the same server has nothing of it.
    assert_eq!(c.digest_at(ben, at), None);
    assert_eq!(c.read(ben, at), None);
    keep(&mut c, ben, at, &a);
    // A newer one takes its place.
    let b = bytes(2, 7000);
    keep(&mut c, ann, at, &b);
    drop(c);
    let mut c = TileCache::open(&dir, ROOM);
    assert_eq!(c.set(&owner("ann"), "photo", "s1", "grid"), Some(ann));
    assert_eq!(c.read(ann, at), Some((digest(&b), b.clone())));
    assert!(c.delete(ann, &[at]));
    assert_eq!(c.read(ann, at), None);
    keep(&mut c, ann, at, &b);
    c.exported("r1", &owner("ann"), ([0.0; 2], [1.0; 2]));
    c.forget(&owner("ann"));
    assert_eq!(c.digest_at(ann, at), None);
    assert_eq!(c.of_export("r1"), None);
    // A tile still on its way for who was forgotten is not kept.
    keep(&mut c, ann, at, &b);
    assert_eq!(c.digest_at(ann, at), None);
    assert_eq!(c.read(ben, at), Some((digest(&a), a)));
}

#[test]
fn bytes_that_are_not_those_of_their_digest_are_not_handed_out() {
    let dir = folder("digest");
    let mut c = TileCache::open(&dir, ROOM);
    let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    keep(&mut c, set, (0, 0, 0), &bytes(1, 5000));
    let db = Connection::open(c.file()).unwrap();
    db.execute("UPDATE tile SET data = ?1", [bytes(2, 5000)])
        .unwrap();
    assert!(c.digest_at(set, (0, 0, 0)).is_some());
    assert_eq!(c.read(set, (0, 0, 0)), None);
    assert_eq!(c.digest_at(set, (0, 0, 0)), None, "deleted");
}

#[test]
fn over_the_limit_the_least_used_go_a_few_at_a_time() {
    let dir = folder("limit");
    let mut c = TileCache::open(&dir, 6_000_000);
    let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    for k in 0..600 {
        keep(&mut c, set, (0, k, 0), &bytes(k as u32 + 1, 20_000));
    }
    // The first hundred were looked at last.
    let db = Connection::open(c.file()).unwrap();
    db.execute("UPDATE tile SET used = used - 7200", [])
        .unwrap();
    for k in 0..100 {
        assert!(c.read(set, (0, k, 0)).is_some());
    }
    let mut steps = 0;
    while c.make_room() {
        steps += 1;
        assert!(steps < 1000);
    }
    assert!(steps > 4, "{steps}");
    let left: Vec<i32> = (0..600)
        .filter(|k| c.digest_at(set, (0, *k, 0)).is_some())
        .collect();
    assert!((200..300).contains(&left.len()), "{}", left.len());
    assert!((0..100).all(|k| left.contains(&k)), "used last, kept");
    let size = |c: &TileCache| std::fs::metadata(c.file()).unwrap().len();
    drop(c);
    drop(db);
    let mut c = TileCache::open(&dir, 1_000_000);
    assert!(size(&c) <= 6_100_000, "{}", size(&c));
    while c.make_room() {}
    drop(c);
    let mut c = TileCache::open(&dir, 1_000_000);
    assert!(size(&c) <= 1_100_000, "given back: {}", size(&c));
    c.empty();
    assert_eq!(c.digest_at(set, (0, 0, 0)), None);
    assert!(c.on_disk() < 200_000, "{}", c.on_disk());
}

#[test]
fn a_damaged_or_foreign_file_is_put_aside_and_a_new_one_made() {
    // Not SQLite; SQLite of another program.
    for sqlite in [false, true] {
        let dir = folder(if sqlite { "foreign" } else { "not-sqlite" });
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        if sqlite {
            let db = Connection::open(&file).unwrap();
            db.execute_batch("CREATE TABLE mine (x); INSERT INTO mine VALUES (1);")
                .unwrap();
        } else {
            std::fs::write(&file, "a letter").unwrap();
        }
        let was = std::fs::read(&file).unwrap();
        let mut c = TileCache::open(&dir, ROOM);
        assert!(c.state().0 && c.state().1.unwrap().contains("put aside"));
        let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
        keep(&mut c, set, (0, 0, 0), b"tile");
        drop(c);
        // Not ours: it stays there, at the next start too.
        let mut c = TileCache::open(&dir, ROOM);
        assert_eq!(c.state(), (true, None));
        assert!(c.read(set, (0, 0, 0)).is_some());
        assert_eq!(std::fs::read(dir.join(ASIDE)).unwrap(), was);
        c.empty();
        assert!(!dir.join(ASIDE).exists());
    }
    // Ours, damaged inside: found while it is used.
    let dir = folder("damaged");
    let mut c = TileCache::open(&dir, ROOM);
    let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    for k in 0..200 {
        keep(&mut c, set, (0, k, 0), &bytes(k as u32 + 1, 3000));
    }
    drop(c);
    let file = dir.join(FILE);
    let mut all = std::fs::read(&file).unwrap();
    let n = all.len();
    all[4096..n].fill(0xA5);
    std::fs::write(&file, all).unwrap();
    let mut c = TileCache::open(&dir, ROOM);
    for k in 0..200 {
        assert_eq!(c.read(set, (0, k, 0)), None);
    }
    let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    keep(&mut c, set, (0, 0, 0), b"tile");
    assert!(c.read(set, (0, 0, 0)).is_some());
    assert!(c.state().0 && c.state().1.unwrap().contains("put aside"));
    assert!(dir.join(ASIDE).exists());
    drop(c);
    // Its own damaged file does not stay for ever.
    let mut c = TileCache::open(&dir, ROOM);
    assert!(c.read(set, (0, 0, 0)).is_some());
    assert!(!dir.join(ASIDE).exists());
}

#[test]
fn without_a_folder_nothing_is_kept_and_nothing_fails() {
    let dir = folder("no-folder");
    std::fs::write(&dir, "a file where the folder should be").unwrap();
    for mut c in [TileCache::open(&dir, ROOM), TileCache::none("no folder")] {
        assert!(!c.state().0 && c.state().1.is_some());
        assert_eq!(c.set(&owner("ann"), "photo", "s1", ""), None);
        c.forget(&owner("ann"));
        c.empty();
        assert!(!c.make_room());
        assert_eq!(c.of_export("r1"), None);
    }
    std::fs::remove_file(&dir).unwrap();
}

#[test]
fn two_programs_share_the_file() {
    let dir = folder("shared");
    let mut a = TileCache::open(&dir, ROOM);
    let mut b = TileCache::open(&dir, ROOM);
    let set = a.set(&owner("ann"), "photo", "s1", "").unwrap();
    assert_eq!(b.set(&owner("ann"), "photo", "s1", ""), Some(set));
    std::thread::scope(|s| {
        for (c, from) in [(&mut a, 0), (&mut b, 200)] {
            s.spawn(move || {
                for k in from..from + 200 {
                    keep(c, set, (0, k, 0), &bytes(k as u32 + 1, 4000));
                }
            });
        }
    });
    for c in [&mut a, &mut b] {
        assert_eq!(c.state(), (true, None));
        for k in 0..400 {
            assert!(c.read(set, (0, k, 0)).is_some(), "{k}");
        }
    }
}

#[cfg(unix)]
#[test]
fn the_folder_and_its_files_are_the_users_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("own");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::set_permissions(&dir, PermissionsExt::from_mode(0o755)).unwrap();
    let mut c = TileCache::open(&dir, ROOM);
    let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    keep(&mut c, set, (0, 0, 0), b"tile");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&dir), 0o700);
    let mut files = 0;
    for f in std::fs::read_dir(&dir).unwrap() {
        assert_eq!(mode(&f.unwrap().path()), 0o600);
        files += 1;
    }
    assert!(files >= 2, "the file and its log");
}

#[test]
fn an_export_names_its_area_and_the_sets_last_told() {
    let dir = folder("export");
    let mut c = TileCache::open(&dir, ROOM);
    let area = ([1.0, 2.0], [3.0, 4.0]);
    assert_eq!(c.areas(&owner("ann")), []);
    // Exported before anything was looked at: what is looked at after
    // counts too.
    c.exported("r1", &owner("ann"), area);
    assert_eq!(c.of_export("r1"), Some((area, vec![])));
    c.set(&owner("ann"), "photo", "older", "old").unwrap();
    let new = c.set(&owner("ann"), "photo", "newer", "new").unwrap();
    c.set(&owner("ben"), "photo", "newest", "of ben").unwrap();
    assert_eq!(c.of_export("r1"), Some((area, vec![(new, "new".into())])));
    assert_eq!(c.of_export("r2"), None);
    assert_eq!(c.areas(&owner("ann")), [area]);
    assert_eq!(c.areas(&owner("ben")), []);
    // The server has none now: nothing without it, until it has again.
    keep(&mut c, new, (0, 0, 0), b"tile");
    c.untold(&owner("ann"), "photo");
    assert_eq!(c.of_export("r1"), Some((area, vec![])));
    assert_eq!(c.set(&owner("ann"), "photo", "newer", "new"), Some(new));
    assert_eq!(c.of_export("r1"), Some((area, vec![(new, "new".into())])));
    assert!(c.read(new, (0, 0, 0)).is_some());
}

/// "None" at a place: the finer ones below it go too, on both sides of the
/// grid's corner, and no other.
#[test]
fn what_lies_below_a_place_is_deleted_with_it() {
    let dir = folder("below");
    let mut c = TileCache::open(&dir, ROOM);
    let set = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    let ben = c.set(&owner("ben"), "photo", "s1", "").unwrap();
    let at = (1, -1, 2);
    let below = [
        (1, -1, 2),
        (0, -2, 4),
        (0, -1, 5),
        (-2, -8, 16),
        (-2, -1, 23),
    ];
    let others = [
        (2, -1, 1),
        (1, 0, 2),
        (0, -3, 4),
        (0, 0, 4),
        (0, -1, 6),
        (-2, -9, 16),
        (-2, 0, 23),
        (-2, -1, 24),
    ];
    for p in below.iter().chain(&others) {
        keep(&mut c, set, *p, b"tile");
        keep(&mut c, ben, *p, b"tile");
    }
    assert!(c.delete(set, &[at]));
    assert!(below.iter().all(|p| c.digest_at(set, *p).is_none()));
    assert!(others.iter().all(|p| c.digest_at(set, *p).is_some()));
    assert!(below.iter().all(|p| c.digest_at(ben, *p).is_some()));
    let mut finer = c.finer_than(set, 0);
    finer.sort_unstable();
    assert_eq!(finer, [(-2, -9, 16), (-2, -1, 24), (-2, 0, 23)]);
    // (A place at the end of the numbers: no harm.)
    assert!(c.delete(set, &[(30, i32::MAX, i32::MIN)]));
}

/// Another file on the server, another grid: the tiles of the set before
/// are not handed out any more and go, a few at a time.
#[test]
fn another_set_takes_the_place_of_the_one_before() {
    let dir = folder("replaced");
    let mut c = TileCache::open(&dir, ROOM);
    let old = c.set(&owner("ann"), "photo", "s1", "").unwrap();
    let heights = c.set(&owner("ann"), "height", "h1", "").unwrap();
    let ben = c.set(&owner("ben"), "photo", "s1", "").unwrap();
    for k in 0..600 {
        keep(&mut c, old, (0, k, 0), b"tile");
    }
    keep(&mut c, heights, (0, 0, 0), b"tile");
    keep(&mut c, ben, (0, 0, 0), b"tile");
    let new = c.set(&owner("ann"), "photo", "s2", "").unwrap();
    assert_ne!(old, new);
    // One on its way for the old set is not kept.
    keep(&mut c, old, (0, 700, 0), b"tile");
    assert_eq!(c.digest_at(old, (0, 700, 0)), None);
    let mut steps = 0;
    while c.make_room() {
        steps += 1;
    }
    assert!((3..10).contains(&steps), "{steps}");
    assert_eq!(c.finer_than(old, 9), []);
    assert_eq!(c.finer_than(heights, 9), [(0, 0, 0)]);
    assert_eq!(c.finer_than(ben, 9), [(0, 0, 0)]);
}

/// Another program holds the file: what deletes says that it is not done,
/// leaves nothing half done or open, and goes the next time.
#[test]
fn a_change_that_cannot_be_written_is_said_and_goes_later() {
    let dir = folder("busy");
    let mut c = TileCache::open(&dir, ROOM);
    let ann = owner("ann");
    let set = c.set(&ann, "photo", "s1", "").unwrap();
    for p in [(0, 1, 1), (0, 9, 9)] {
        keep(&mut c, set, p, b"tile");
    }
    assert!(c.exported("r1", &ann, ([0.0; 2], [1.0; 2])));
    let other = Connection::open(c.file()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    // (Not two seconds each.)
    c.db.as_ref().unwrap().busy_timeout(Duration::ZERO).unwrap();
    assert!(!c.delete(set, &[(0, 1, 1)]));
    assert!(!c.untold(&ann, "photo"));
    assert!(!c.forget(&ann));
    assert!(!c.empty());
    assert_eq!(c.set(&ann, "photo", "s2", ""), None);
    assert!(c.state().1.is_some(), "said");
    assert!(c.digest_at(set, (0, 1, 1)).is_some());
    other.execute_batch("ROLLBACK").unwrap();

    // One that fails on the way: all as before, and the next goes.
    assert!(!c.change(|db| {
        db.execute("DELETE FROM tile", [])?;
        db.execute("DELETE FROM no_such_table", []).map(|_| ())
    }));
    assert_eq!(c.finer_than(set, 9).len(), 2);
    assert!(c.delete(set, &[(0, 1, 1)]));
    assert_eq!(c.state(), (true, None), "over");
    assert_eq!(c.finer_than(set, 9), [(0, 9, 9)]);
    assert!(c.forget(&ann));
    assert!(c.of_export("r1").is_none());
    assert_eq!(c.finer_than(set, 9), []);

    // Not even opened, as the other program held it: opened when needed.
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let mut late = TileCache::open(&dir, ROOM);
    let opened = late.state().0;
    other.execute_batch("ROLLBACK").unwrap();
    assert!(!opened);
    assert!(late.set(&ann, "photo", "s1", "").is_some());
    assert_eq!(late.state(), (true, None));
}

/// Emptied where the disk has no room for a change: the file goes and a new
/// one takes its place, which keeps tiles again.
#[test]
fn a_full_disk_is_emptied_by_a_new_file() {
    let dir = folder("full");
    let mut c = TileCache::open(&dir, ROOM);
    let ann = owner("ann");
    let set = c.set(&ann, "photo", "s1", "").unwrap();
    keep(&mut c, set, (0, 1, 1), &bytes(1, 200_000));
    let before = on_disk(&dir);
    assert_eq!(before, c.on_disk());
    // (No page more than there are: as SQLite says it of a full disk.)
    let db = c.db.as_ref().unwrap();
    let pages: i64 = db.query_row("PRAGMA page_count", [], |r| r.get(0)).unwrap();
    db.query_row(&format!("PRAGMA max_page_count = {pages}"), [], |_| Ok(()))
        .unwrap();
    keep(&mut c, set, (0, 2, 2), &bytes(2, 200_000));
    assert_eq!(c.state(), (true, Some("the disk is full")));
    assert!(c.full);
    assert!(c.anew() && c.renewed());
    assert_eq!(c.state(), (true, None));
    assert!(c.on_disk() < before / 2);
    let set = c.set(&ann, "photo", "s1", "").unwrap();
    keep(&mut c, set, (0, 1, 1), b"tile");
    assert!(c.read(set, (0, 1, 1)).is_some());
}
