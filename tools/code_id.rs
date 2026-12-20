// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

// Included by the build scripts of the programs that keep caches on disk
// (`crates/ohl-app/build.rs`, `crates/ohl-cli/build.rs`): both give the
// same id for the same code, so they share what the caches hold.

/// The code id (`OHL_CODE_ID`, `ohl_io::cache::set_code`): the git commit
/// the program is built from, and where the files of the workspace's
/// crates differ from it (changed, or new and not ignored) `+` and a
/// fingerprint of the differences, so that any change of the code gives
/// another id (code review 2026-12-20, I2: the caches of jumpers' cut
/// lengths and ground pieces were trusted across builds of one version).
/// `OHL_CODE_ID` in the environment overrides it; without git,
/// `unknown`. Run again whenever a file of the crates changes. Nothing is
/// fetched: the local git only.
fn code_id() {
    use std::hash::Hasher as _;
    println!("cargo:rerun-if-env-changed=OHL_CODE_ID");
    let dir = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let root = dir.join("../..");
    for watched in ["crates", "apps", "Cargo.lock"] {
        println!("cargo:rerun-if-changed={}", root.join(watched).display());
    }
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| o.stdout)
    };
    let id = match std::env::var("OHL_CODE_ID") {
        Ok(id) if !id.trim().is_empty() => id.trim().to_owned(),
        _ => match git(&["rev-parse", "HEAD"]) {
            None => "unknown".to_owned(),
            Some(commit) => {
                let commit = String::from_utf8_lossy(&commit).trim().to_owned();
                let places = ["crates", "apps", "Cargo.lock"];
                let mut args = vec!["diff", "HEAD", "--no-ext-diff", "--binary", "--"];
                args.extend(places);
                let changed = git(&args).unwrap_or_default();
                let mut args = vec!["ls-files", "--others", "--exclude-standard", "-z", "--"];
                args.extend(places);
                let new = git(&args).unwrap_or_default();
                if changed.is_empty() && new.is_empty() {
                    commit
                } else {
                    // (Two hashers of other starts: 128 bits.)
                    let mut h = [
                        std::hash::DefaultHasher::new(),
                        std::hash::DefaultHasher::new(),
                    ];
                    h[1].write_u8(1);
                    for h in &mut h {
                        h.write(&changed);
                        for name in new.split(|b| *b == 0).filter(|n| !n.is_empty()) {
                            h.write(name);
                            let path = root.join(String::from_utf8_lossy(name).as_ref());
                            h.write(&std::fs::read(path).unwrap_or_default());
                        }
                    }
                    format!("{commit}+{:016x}{:016x}", h[0].finish(), h[1].finish())
                }
            }
        },
    };
    println!("cargo:rustc-env=OHL_CODE_ID={id}");
}
