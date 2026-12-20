// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The user's plugin settings, shared by the applications (the line
//! application `ohl-design` and OHL-Structure): the plugin folders added and
//! the plugins turned off, in [`SETTINGS_FILE`] in the user's plugin
//! directory (beside the plugins installed there). A plugin added or turned
//! off in one application is so in the other.
//!
//! ```toml
//! # OpenOHL plugin settings (written by the applications)
//! folders = ["/Users/me/plugins-in-progress"]
//! disabled = ["geojson"]
//!
//! # What the user allowed, per plugin version (security review
//! # 2026-10-26): a Python plugin unsandboxed, a WebAssembly plugin more
//! # time or memory a call than the defaults.
//! [allowed."my-script@0.1.0"]
//! unsandboxed = true
//! [allowed."esri-grid@0.1.0"]
//! memory-mib = 1024
//! ```
//!
//! `allowed` is written only when something is allowed (an older
//! application reads the file as before until then).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// The settings file's name in the user's plugin directory.
pub const SETTINGS_FILE: &str = "settings.toml";

/// The data folder (eframe's storage id) holding the user's plugin
/// directory, shared by both applications: the line application's, the
/// name from before OpenOHL kept so that nothing is lost (storage id:
/// kept). One constant, so that the two applications never look in
/// different folders (code review 2026-10-26).
pub const STORAGE_ID: &str = "OLS CAD"; // storage id: kept

/// The user's plugin directory's name in the [`STORAGE_ID`] data folder.
pub const USER_DIR: &str = "plugins";

/// The user's plugin directory in the data folder `storage_dir` (the
/// folder of [`STORAGE_ID`]).
pub fn user_dir(storage_dir: &Path) -> PathBuf {
    storage_dir.join(USER_DIR)
}

/// The data folder of [`STORAGE_ID`] found without a window library, for
/// the command line: the folder the applications use (eframe's storage
/// folder: macOS `~/Library/Application Support/OLS-CAD`, Linux
/// `$XDG_DATA_HOME/olscad` or `~/.local/share/olscad`, Windows
/// `%APPDATA%\OLS CAD\data`; a test in OHL-Design keeps the two equal).
pub fn shared_storage_dir() -> Option<PathBuf> {
    let home = std::env::home_dir();
    if cfg!(target_os = "macos") {
        home.map(|h| {
            h.join("Library")
                .join("Application Support")
                .join(STORAGE_ID.replace(|c: char| c.is_ascii_whitespace(), "-"))
        })
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(STORAGE_ID).join("data"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home.map(|h| h.join(".local").join("share")))
            .map(|p| {
                p.join(
                    STORAGE_ID
                        .to_lowercase()
                        .replace(|c: char| c.is_ascii_whitespace(), ""),
                )
            })
    }
}

/// For the command line: what the user allowed the plugins in the
/// applications' plugin manager (the shared settings, [`shared_storage_dir`])
/// applies here too, so that a plugin allowed once there is not held to the
/// defaults by `ohl` (reported 2026-10-27). Nothing read (no settings
/// yet, or unreadable: said in `Err`): nothing allowed.
pub fn load_shared_consents() -> Result<(), String> {
    let Some(dir) = shared_storage_dir() else {
        return Ok(());
    };
    let path = PluginSettings::path(&user_dir(&dir));
    if let Some(s) = PluginSettings::load(&path)? {
        set_consents(&s.allowed);
    }
    Ok(())
}

/// The plugin folders added and the plugins turned off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginSettings {
    /// Folders whose plugins are used where they are.
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// Plugins turned off, by name.
    #[serde(default)]
    pub disabled: BTreeSet<String>,
    /// What the user allowed, by plugin version (`name@version`,
    /// [`consent_key`]): asked once in the plugin manager, asked again for
    /// another version.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub allowed: BTreeMap<String, Consent>,
}

/// What the user allowed a plugin version (security review 2026-10-26):
/// to run unsandboxed (a Python plugin), more time or memory a call than
/// the defaults (a WebAssembly plugin, up to these).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Consent {
    /// Runs with the user's rights (a Python plugin).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsandboxed: bool,
    /// Longest call, seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// Largest memory, MiB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mib: Option<u64>,
}

impl Consent {
    /// In words: what is (to be) allowed.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if self.unsandboxed {
            parts.push(
                "runs Python with your rights — not sandboxed: it may read, change or send                  anything you may"
                    .to_owned(),
            );
        }
        if let Some(s) = self.seconds {
            parts.push(format!("up to {s} s a call (default 5 s)"));
        }
        if let Some(m) = self.memory_mib {
            parts.push(format!("up to {m} MiB of memory (default 256 MiB)"));
        }
        parts.join("; ")
    }
}

/// The key of a plugin version in [`PluginSettings::allowed`].
pub fn consent_key(name: &str, version: &str) -> String {
    format!("{name}@{version}")
}

/// Forgets what the user allowed plugin `name`, every version of it:
/// when the plugin is removed or installed again, so that more time or
/// memory is asked for again (decided 2026-11-12). Whether anything was
/// forgotten.
pub fn forget_consents(allowed: &mut BTreeMap<String, Consent>, name: &str) -> bool {
    let before = allowed.len();
    let prefix = format!("{name}@");
    allowed.retain(|k, _| !k.starts_with(&prefix));
    allowed.len() != before
}

/// What the user allowed, for the plugins this program loads (set by the
/// applications from their settings).
static CONSENTS: Mutex<BTreeMap<String, Consent>> = Mutex::new(BTreeMap::new());

/// Sets what the user allowed (from [`PluginSettings::allowed`]).
pub fn set_consents(allowed: &BTreeMap<String, Consent>) {
    *CONSENTS.lock().unwrap_or_else(|e| e.into_inner()) = allowed.clone();
}

/// What the user allowed plugin `name` of version `version`.
pub fn consent_for(name: &str, version: &str) -> Option<Consent> {
    CONSENTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&consent_key(name, version))
        .copied()
}

impl PluginSettings {
    /// The settings file of the user's plugin directory `user_dir`.
    pub fn path(user_dir: &Path) -> PathBuf {
        user_dir.join(SETTINGS_FILE)
    }

    /// Reads `path`: `Ok(None)` when there is no such file, `Err` when it
    /// does not read (what is wrong, with the file).
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Writes `path` (its folder made if needed), through a file beside it
    /// renamed into place: another application reading it at that moment
    /// sees the old file or the new one, never half of it.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let body = toml::to_string(self).map_err(|e| e.to_string())?;
        let text = format!("# OpenOHL plugin settings (written by the applications)\n{body}");
        write_replacing(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Writes `bytes` to `path` (its folder made where needed) whole: beside
/// it first, under a name of its own for each write (two writes at once
/// never share it), then renamed into place; what was written beside it
/// goes where the writing or the rename fails. (The same as
/// `ohl_io::cache::write_replacing`, which this crate cannot reach: `ohl-io`
/// depends on it.)
fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let beside = path.with_extension(format!("toml.{}-{n}.tmp", std::process::id()));
    std::fs::write(&beside, bytes)
        .and_then(|()| std::fs::rename(&beside, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saved from several threads at once: the file one of them whole,
    /// nothing left beside it.
    #[test]
    fn saves_at_once_leave_one_whole_file() {
        let dir = std::env::temp_dir().join(format!("ohl-plugin-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = PluginSettings::path(&dir.join("plugins"));
        std::thread::scope(|s| {
            for k in 0..8 {
                let path = &path;
                s.spawn(move || {
                    for _ in 0..20 {
                        let settings = PluginSettings {
                            folders: vec![PathBuf::from(format!("/folder/{k}"))],
                            ..PluginSettings::default()
                        };
                        settings.save(path).unwrap();
                    }
                });
            }
        });
        let read = PluginSettings::load(&path).unwrap().unwrap();
        assert_eq!(read.folders.len(), 1);
        let left: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Written and read back; no file is no settings; a typo is an error
    /// naming the file.
    #[test]
    fn settings_round_trip() {
        let dir = std::env::temp_dir().join(format!("ohl-plugin-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = PluginSettings::path(&dir.join("plugins"));
        assert_eq!(PluginSettings::load(&path), Ok(None));
        let mut s = PluginSettings {
            folders: vec![PathBuf::from("/somewhere/plugins")],
            disabled: ["geojson".to_owned()].into(),
            ..PluginSettings::default()
        };
        s.save(&path).unwrap();
        // Nothing allowed: the file as before (older applications read it).
        assert!(!std::fs::read_to_string(&path).unwrap().contains("allowed"));
        assert_eq!(PluginSettings::load(&path), Ok(Some(s.clone())));
        s.allowed.insert(
            consent_key("grid", "0.1.0"),
            Consent {
                memory_mib: Some(1024),
                ..Consent::default()
            },
        );
        s.allowed.insert(
            consent_key("script", "1.0.0"),
            Consent {
                unsandboxed: true,
                ..Consent::default()
            },
        );
        s.save(&path).unwrap();
        assert_eq!(PluginSettings::load(&path), Ok(Some(s.clone())));
        std::fs::write(&path, "folder = []\n").unwrap();
        let e = PluginSettings::load(&path).unwrap_err();
        assert!(e.contains("settings.toml") && e.contains("folder"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Both applications find the plugins in one folder: the line
    /// application's data folder from before OpenOHL (kept), `plugins`.
    #[test]
    fn the_plugin_folder_is_one_for_both_applications() {
        assert_eq!(STORAGE_ID, "OLS CAD");
        assert_eq!(
            user_dir(Path::new("/data/OLS CAD")),
            Path::new("/data/OLS CAD/plugins")
        );
    }
    /// A plugin removed or installed again is asked about again: every
    /// version's consent goes, another plugin's stays (also one whose name
    /// starts alike).
    #[test]
    fn a_plugin_removed_is_asked_again() {
        let mut allowed = BTreeMap::new();
        for k in ["grid@0.1.0", "grid@0.2.0", "grid-more@0.1.0"] {
            allowed.insert(k.to_owned(), Consent::default());
        }
        assert!(forget_consents(&mut allowed, "grid"));
        assert_eq!(allowed.keys().collect::<Vec<_>>(), ["grid-more@0.1.0"]);
        assert!(!forget_consents(&mut allowed, "grid"));
    }
}
