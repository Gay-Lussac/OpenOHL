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
    c.delete(ann, at);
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
    // Exported before anything was looked at: what is looked at after
    // counts too.
    c.exported("r1", &owner("ann"), area);
    assert_eq!(c.of_export("r1"), Some((area, vec![])));
    c.set(&owner("ann"), "photo", "older", "old").unwrap();
    let new = c.set(&owner("ann"), "photo", "newer", "new").unwrap();
    c.set(&owner("ben"), "photo", "newest", "of ben").unwrap();
    assert_eq!(c.of_export("r1"), Some((area, vec![(new, "new".into())])));
    assert_eq!(c.of_export("r2"), None);
}
