// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The memory a large network's structures take: the structure library
//! parsed, the line read, its structures placed by their types (kept in
//! the resolve cache as the application keeps them), counted by the
//! allocator (docs/development/performance.md, "Memory of a country's
//! structures"); and a digest of the placed line, to compare two builds.
//!
//! ```bash
//! OHL_BENCH_LINE=line.ohl.json OHL_BENCH_LIBRARY=lib cargo test --profile bench-fast -p ohl-line --test country_memory -- --ignored --nocapture
//! # OHL_BENCH_LIBRARY: a folder with structures/ (.ohls) and insulators/ (.ohli)
//! ```

// The allocator counting what it holds: the system's, called unchanged.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::hash::Hasher;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use ohl_line::Line;
use ohl_line::library::ResolveCache;
use ohl_structures::{InsulatorLibrary, StructureLibrary};

/// The system's allocator, counting the bytes held.
struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static BLOCKS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system's allocator unchanged; only the
// counts are added.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        HELD.fetch_add(layout.size(), Ordering::Relaxed);
        BLOCKS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: as the caller's.
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Ordering::Relaxed);
        BLOCKS.fetch_sub(1, Ordering::Relaxed);
        // SAFETY: as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        HELD.fetch_add(new_size, Ordering::Relaxed);
        HELD.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Bytes and blocks held now.
fn held() -> (f64, usize) {
    (
        HELD.load(Ordering::Relaxed) as f64 / 1e6,
        BLOCKS.load(Ordering::Relaxed),
    )
}

/// The resident memory of the process, MB.
fn resident() -> f64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .unwrap_or(0.0)
        / 1024.0
}

/// A digest of everything written to it.
#[derive(Default)]
struct Digest(std::collections::hash_map::DefaultHasher);

impl std::io::Write for Digest {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.write(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
#[ignore = "benchmark: run optimised with --ignored --nocapture, OHL_BENCH_LINE and OHL_BENCH_LIBRARY"]
fn country_structures_memory() {
    let (Some(file), Some(lib)) = (
        ohl_core::env::var_os("OHL_BENCH_LINE"),
        ohl_core::env::var_os("OHL_BENCH_LIBRARY"),
    ) else {
        eprintln!("OHL_BENCH_LINE or OHL_BENCH_LIBRARY not set");
        return;
    };
    let lib = std::path::PathBuf::from(lib);
    println!(
        "sizes: a type's member {} B, joint {} B, a TOML value {} B, a placed structure {} B",
        size_of::<ohl_structures::structures::TypeMember>(),
        size_of::<ohl_structures::structures::TypeNode>(),
        size_of::<toml::Value>(),
        size_of::<ohl_line::Structure>()
    );
    let step = |what: &str, t: Instant, before: (f64, usize)| {
        let now = held();
        println!(
            "{what:<40} {:>7.2} s  +{:>8.1} MB in +{:>9} blocks (held {:>8.1} MB, resident {:>6.0} MB)",
            t.elapsed().as_secs_f64(),
            now.0 - before.0,
            now.1 as i64 - before.1 as i64,
            now.0,
            resident()
        );
        now
    };
    let mut at = held();
    let t = Instant::now();
    let text = std::fs::read_to_string(&file).unwrap();
    let line = Line::from_json(&text).unwrap();
    drop(text);
    at = step("the line read", t, at);
    let t = Instant::now();
    let structures = StructureLibrary::load_dir(&lib.join("structures")).unwrap();
    at = step(
        &format!("the structure library ({} types)", structures.len()),
        t,
        at,
    );
    {
        use ohl_structures::structures::{TypeMember, TypeNode};
        let (mut ml, mut mc, mut nl, mut nc, mut strings, mut values) = (0, 0, 0, 0, 0, 0);
        let mut count_m = |v: &Vec<TypeMember>| {
            ml += v.len();
            mc += v.capacity();
            for m in v {
                strings += m.id.capacity()
                    + m.nodes[0].capacity()
                    + m.nodes[1].capacity()
                    + m.group.as_ref().map_or(0, String::capacity)
                    + m.section.as_ref().map_or(0, String::capacity)
                    + m.kind.as_ref().map_or(0, String::capacity)
                    + m.made_by.as_ref().map_or(0, String::capacity);
                values += [
                    &m.reference,
                    &m.roll,
                    &m.pretension,
                    &m.orientation,
                    &m.lk,
                    &m.cut_from,
                    &m.capacity_tension,
                    &m.capacity_compression,
                    &m.dead_load_factor,
                    &m.design,
                ]
                .iter()
                .filter(|v| v.is_some())
                .count();
            }
        };
        let mut nodes = |v: &Vec<TypeNode>| {
            nl += v.len();
            nc += v.capacity();
        };
        for t in structures.iter() {
            count_m(&t.members);
            nodes(&t.nodes);
            for e in &t.extensions {
                count_m(&e.members);
                nodes(&e.nodes);
            }
        }
        println!(
            "members {ml} (room for {mc}), joints {nl} (room for {nc}), the members' strings {:.1} MB, TOML values given {values}",
            strings as f64 / 1e6
        );
    }
    let mut d = Digest::default();
    for t in structures.iter() {
        std::io::Write::write_fmt(&mut d, format_args!("{t:?}")).unwrap();
    }
    println!("the library's digest {:016x}", d.0.finish());
    let t = Instant::now();
    let insulators = InsulatorLibrary::load_dir(&lib.join("insulators")).unwrap();
    at = step("the insulator library", t, at);
    let t = Instant::now();
    let cache = ResolveCache::default();
    let resolved = line
        .resolve_with(&structures, &insulators, Some(&cache))
        .unwrap();
    at = step(
        &format!("placed ({} structures)", resolved.structures.len()),
        t,
        at,
    );
    let t = Instant::now();
    let again = line
        .resolve_with(&structures, &insulators, Some(&cache))
        .unwrap();
    assert!(again == resolved);
    drop(again);
    step("placed again from the cache", t, at);
    let t = Instant::now();
    let mut d = Digest::default();
    serde_json::to_writer(&mut d, &resolved).unwrap();
    println!(
        "the placed line's digest {:016x} ({:.2} s)",
        d.0.finish(),
        t.elapsed().as_secs_f64()
    );
}
