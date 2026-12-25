// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! The manual's pages as the applications open them: a path found on
//! this computer made plain, and the address of a page at a section, on
//! every system (2026-12-18: on Windows a found path read
//! `\\?\C:\Program Files\…` and the address `file://\\?\C:\…#…`, which no
//! browser opens).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui;

/// `path` without Windows' long-path prefix (`\\?\C:\…` → `C:\…`,
/// `\\?\UNC\server\share` → `\\server\share`), as `canonicalize` gives
/// it there; any other path as it is.
pub fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\")
        && rest.as_bytes().get(1) == Some(&b':')
    {
        return PathBuf::from(rest);
    }
    path
}

/// The `file:` address of page `path` (absolute) at section `anchor`
/// (none when empty): forward slashes, a drive letter after three
/// slashes, and the characters an address cannot hold (spaces, `%`, `#`,
/// `?`, …) written as `%xx`.
pub fn page_url(path: &Path, anchor: &str) -> String {
    let text = plain(path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/");
    let mut url = String::from("file://");
    if !text.starts_with('/') {
        url.push('/');
    }
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:".contains(&b) {
            url.push(char::from(b));
        } else {
            url.push_str(&format!("%{b:02X}"));
        }
    }
    if !anchor.is_empty() {
        url.push('#');
        url.push_str(anchor);
    }
    url
}

/// The first of the folders where `rel` (a path in the source tree, e.g.
/// `examples/starter`) exists: under the working folder, beside the
/// program or one of the folders above it, else (a debug build or a test)
/// in the source tree it was built from: a program handed on does not name
/// the folders of the computer it was built on.
pub fn shipped(rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        roots.extend(exe.ancestors().skip(1).map(Path::to_path_buf));
    }
    #[cfg(any(debug_assertions, test))]
    roots.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")));
    roots
        .into_iter()
        .map(|r| r.join(rel))
        .find(|p| p.exists())
        .map(|p| plain(std::fs::canonicalize(&p).unwrap_or(p)))
}

/// The file of the packages with the notices of what the programs hold of
/// others: each library, font and list of data, its licence and its texts
/// (written by `tools/third_party.py`). A build from the sources has none.
pub const NOTICES: &str = "THIRD-PARTY-NOTICES.txt";

/// Help's entry for [`NOTICES`], as every application shows it.
pub const NOTICES_LABEL: &str = "Libraries of others and their licences…";

/// [`NOTICES_LABEL`]: opens `file` (as [`shipped`] finds [`NOTICES`]) with
/// `open`; greyed out, with why, where there is none. When clicked, what
/// came of it.
pub fn notices_button(
    ui: &mut egui::Ui,
    file: Option<PathBuf>,
    open: impl FnOnce(&Path) -> Result<(), String>,
) -> Option<Result<(), String>> {
    let clicked = ui
        .add_enabled(file.is_some(), egui::Button::new(NOTICES_LABEL))
        .on_hover_text(
            "Every library, font and list of data of others in OpenOHL, with its licence: a \
             text file on this computer",
        )
        .on_disabled_hover_text(format!(
            "{NOTICES} comes with the packages; for a build from the sources, \
             tools/third_party.py writes it"
        ))
        .clicked();
    file.filter(|_| clicked).map(|f| open(&f))
}

/// Where a section of the manual is on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    /// In the built book: an address for the browser ([`open_url`]).
    Address(String),
    /// Its page's Markdown source ([`open`]).
    File(PathBuf),
}

/// The manual's `page` (e.g. `user-guide/structure-tools`) at `anchor`: the
/// built book's page, else its Markdown source.
pub fn section(page: &str, anchor: &str) -> Result<Section, String> {
    for b in ["target/book", "book"] {
        if let Some(p) = shipped(&format!("{b}/{page}.html")) {
            return Ok(Section::Address(page_url(&p, anchor)));
        }
    }
    shipped(&format!("docs/{page}.md"))
        .map(Section::File)
        .ok_or_else(|| format!("the manual is not on this computer ({page})"))
}

/// The address of the manual's `page` at `anchor`, when the built book is on
/// this computer (a plugin's help page may link to it).
pub fn address(page: &str, anchor: &str) -> Option<String> {
    match section(page, anchor) {
        Ok(Section::Address(url)) => Some(url),
        _ => None,
    }
}

/// Opens `path` with the system's program for it (a web page in the
/// browser, from this computer).
pub fn open(path: &Path) -> Result<(), String> {
    // Windows' URL handler takes the rest of its command line as it is,
    // quotes included: an address needs none.
    let done = if cfg!(target_os = "windows") && path.is_absolute() {
        start(page_url(path, "").as_ref())
    } else {
        start(path.as_os_str())
    };
    done.map_err(|e| format!("opening {}: {e}", path.display()))
}

/// Opens address `url` (a page of the manual, `file:`) in the system's
/// browser.
pub fn open_url(url: &str) -> Result<(), String> {
    start(url.as_ref()).map_err(|e| format!("opening {url}: {e}"))
}

fn start(what: &OsStr) -> std::io::Result<()> {
    opener(std::env::consts::OS, what).spawn().map(|_| ())
}

/// What opens `what` on system `os`: a program that takes it as its one
/// argument. On Windows the URL handler, not `cmd`, which reads `%` and
/// `&` in it as its own signs (a file's name may hold them).
fn opener(os: &str, what: &OsStr) -> Command {
    let mut command = match os {
        "macos" => Command::new("open"),
        "windows" => {
            let mut c = Command::new("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        }
        _ => Command::new("xdg-open"),
    };
    command.arg(what);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// The notices open where the package holds them; greyed out, a click
    /// opens nothing, where it does not.
    #[test]
    fn the_notices_open_where_they_are() {
        for file in [Some(PathBuf::from("/x/THIRD-PARTY-NOTICES.txt")), None] {
            let mut h = Harness::new_ui_state(
                |ui, opened: &mut Vec<PathBuf>| {
                    notices_button(ui, file.clone(), |p| {
                        opened.push(p.to_path_buf());
                        Ok(())
                    });
                },
                Vec::new(),
            );
            h.run();
            h.get_by_label(NOTICES_LABEL).click();
            h.run();
            assert_eq!(h.state().first(), file.as_ref());
        }
    }

    /// A file or an address is one argument of the program that opens it,
    /// whatever signs its name holds; no command interpreter in between.
    #[test]
    fn a_name_is_one_argument_of_what_opens_it() {
        for os in ["macos", "windows", "linux"] {
            for name in ["a page.html", "a&b&.html", "50%PATH%.html", "a^b|c.html"] {
                let c = opener(os, name.as_ref());
                let program = c.get_program().to_string_lossy().into_owned();
                assert!(["open", "rundll32", "xdg-open"].contains(&program.as_str()));
                let args: Vec<_> = c.get_args().collect();
                assert_eq!(args.last().unwrap(), &OsStr::new(name), "{os}");
                assert_eq!(args.len(), if os == "windows" { 2 } else { 1 }, "{os}");
            }
        }
        // As an address, what the handler is given for a file: no sign of
        // a command line is left in it.
        let url = page_url(Path::new(r"C:\a b\x&y^%Z%.html"), "");
        assert_eq!(url, "file:///C:/a%20b/x%26y%5E%25Z%25.html");
    }

    #[test]
    fn windows_long_paths_made_plain() {
        assert_eq!(
            plain(PathBuf::from(r"\\?\C:\Program Files\OpenOHL\book\a.html")),
            PathBuf::from(r"C:\Program Files\OpenOHL\book\a.html")
        );
        assert_eq!(
            plain(PathBuf::from(r"\\?\UNC\nas\docs\book\a.html")),
            PathBuf::from(r"\\nas\docs\book\a.html")
        );
        assert_eq!(
            plain(PathBuf::from("/Applications/x")),
            PathBuf::from("/Applications/x")
        );
    }

    #[test]
    fn page_addresses() {
        assert_eq!(
            page_url(
                Path::new(r"\\?\C:\Program Files\OpenOHL\book\user-guide\spotting.html"),
                "the-costs"
            ),
            "file:///C:/Program%20Files/OpenOHL/book/user-guide/spotting.html#the-costs"
        );
        assert_eq!(
            page_url(
                Path::new("/Applications/OHL-Design.app/Contents/Resources/book/a.html"),
                "x"
            ),
            "file:///Applications/OHL-Design.app/Contents/Resources/book/a.html#x"
        );
        assert_eq!(
            page_url(Path::new("/a b/c#d.html"), ""),
            "file:///a%20b/c%23d.html"
        );
    }
}
