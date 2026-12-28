// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Library items let go and read again when asked for ([`Library::light`],
//! 2026-12-21).

use crate::{ItemText, Library, LibraryItem, StructureLibrary};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/synthetic-line/Structures")
}

/// A text held in memory, counting how often it is read.
struct Text(String, Arc<AtomicUsize>);

impl ItemText for Text {
    fn text(&self) -> Cow<'_, str> {
        self.1.fetch_add(1, Ordering::SeqCst);
        Cow::Borrowed(&self.0)
    }
}

/// The library of `dir`, every file's text held (`change`: the text held
/// of a file, from what is on the disk).
fn held(
    dir: &Path,
    reads: &Arc<AtomicUsize>,
    change: impl Fn(&Path, String) -> Option<String> + Sync,
) -> StructureLibrary {
    Library::load_dir_held(dir, &|p| {
        let text = change(p, std::fs::read_to_string(p).unwrap())?;
        Some(Arc::new(Text(text, reads.clone())) as Arc<dyn ItemText>)
    })
    .unwrap()
}

/// A light library reads no item until one is asked for, then that one
/// alone and once; every item is the whole library's, to the last bit
/// (their debug text), found by id and in the same order; the whole one
/// keeps its items.
#[test]
fn items_let_go_are_read_again_the_same() {
    let reads = Arc::new(AtomicUsize::new(0));
    let whole = held(&shipped(), &reads, |_, t| Some(t));
    let n = whole.len();
    assert!(n > 2);
    let after_load = reads.load(Ordering::SeqCst);
    let light = whole.light();
    assert_eq!((whole.there(), light.there()), ((n, n), (0, n)));
    let ids: Vec<&str> = light.ids().collect();
    assert_eq!(ids, whole.iter().map(|t| t.id.as_str()).collect::<Vec<_>>());
    assert!(light.contains(ids[0]) && !light.contains("no such type"));
    assert!(light.get("no such type").is_none());
    assert_eq!(light.path(ids[0]), whole.path(ids[0]));
    assert_eq!(light.there(), (0, n), "none read for its id or its file");
    let first: *const _ = light.get(ids[1]).unwrap();
    assert!(std::ptr::eq(first, light.get(ids[1]).unwrap()));
    assert_eq!(light.there(), (1, n));
    assert_eq!(reads.load(Ordering::SeqCst), after_load + 1);
    // (A copy shares the items: read for one, there for the other.)
    let copy = light.clone();
    assert!(std::ptr::eq(first, copy.get(ids[1]).unwrap()));
    for id in &ids {
        let (a, b) = (whole.get(id).unwrap(), copy.get(id).unwrap());
        assert_eq!(a, b);
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
    assert_eq!(light.there(), (n, n));
    assert_eq!(reads.load(Ordering::SeqCst), after_load + n);
    assert!(light.iter().zip(whole.iter()).all(|(a, b)| a == b));
    // Let go again: the ones before stay with who holds them.
    let again = light.light();
    assert_eq!((again.there(), light.there()), ((0, n), (n, n)));
}

/// Many threads asking for the same items at once: each read once, the
/// same item for all.
#[test]
fn many_threads_read_an_item_once() {
    let reads = Arc::new(AtomicUsize::new(0));
    let whole = held(&shipped(), &reads, |_, t| Some(t));
    let light = whole.light();
    let before = reads.load(Ordering::SeqCst);
    let start = std::sync::Barrier::new(16);
    let seen: Vec<Vec<usize>> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..16)
            .map(|_| {
                s.spawn(|| {
                    start.wait();
                    light
                        .iter()
                        .map(|t| std::ptr::from_ref(t) as usize)
                        .collect()
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert!(seen.iter().all(|x| *x == seen[0]));
    assert_eq!(reads.load(Ordering::SeqCst), before + whole.len());
}

/// An item is let go only where the very text of its file is held: with
/// another text (the file written by another program meanwhile) or none
/// it stays, as it was read. A file changed on the disk later changes
/// nothing: what is read again is the text held.
#[test]
fn only_an_item_whose_text_is_held_is_let_go() {
    let dir = crate::temp_dirs::removed_at_end(
        std::env::temp_dir().join(format!("ohl-light-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let files = ohl_core::files::files_with_extension(&shipped(), "ohls");
    for f in &files[..3] {
        std::fs::copy(f, dir.join(f.file_name().unwrap())).unwrap();
    }
    let name = |k: usize| files[k].file_name().unwrap().to_owned();
    let reads = Arc::new(AtomicUsize::new(0));
    let whole = held(&dir, &reads, |p, t| {
        if p.file_name() == Some(&name(0)) {
            None
        } else if p.file_name() == Some(&name(1)) {
            Some(format!("{t}\n# changed\n"))
        } else {
            Some(t)
        }
    });
    let light = whole.light();
    assert_eq!(light.there(), (0, 1));
    let of = |k: usize| {
        let text = std::fs::read_to_string(&files[k]).unwrap();
        crate::StructureType::parse(&files[k], &text).unwrap()
    };
    // The third file changed on the disk, then removed.
    std::fs::write(dir.join(name(2)), "not a structure type").unwrap();
    for k in 0..3 {
        assert_eq!(light.get(&of(k).id), Some(&of(k)));
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(light.light().get(&of(2).id), Some(&of(2)));
    // One added by hand stays too.
    let mut light = light.light();
    let mut own = of(2);
    own.id = "own".into();
    light.insert(Path::new("own.ohls"), own.clone()).unwrap();
    assert_eq!(light.light().get("own"), Some(&own));
    assert_eq!(light.there(), (0, 1));
}
