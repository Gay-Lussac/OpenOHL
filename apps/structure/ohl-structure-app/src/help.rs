// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Help › **User guide** and **Start from scratch (tutorial)**, as in
//! OHL-Design: the manual on this computer (the book built by `mdbook
//! build` in `target/book` or `book`, else its Markdown sources in
//! `docs/`), opened with the system's program for the file — nothing is
//! fetched from the internet.

use std::path::{Path, PathBuf};

use eframe::egui;

/// The first of the folders where `rel` (a path in the source tree, e.g.
/// `examples/starter`) exists: under the working folder, beside the
/// program or one of the folders above it, else in the source tree it was
/// built from.
pub fn shipped(rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        roots.extend(exe.ancestors().skip(1).map(Path::to_path_buf));
    }
    roots.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.."
    )));
    roots
        .into_iter()
        .map(|r| r.join(rel))
        .find(|p| p.exists())
        .map(|p| ohl_ui::manual::plain(std::fs::canonicalize(&p).unwrap_or(p)))
}

/// A page of the manual the Help menu opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The user guide of this program.
    UserGuide,
    /// The tutorial, "Start from scratch — your first line".
    Tutorial,
    /// The glossary: one name per object, with drawings.
    Glossary,
}

impl Page {
    /// Every page, in the Help menu's order.
    pub const ALL: [Page; 3] = [Page::UserGuide, Page::Tutorial, Page::Glossary];

    /// Name in the Help menu.
    pub fn name(self) -> &'static str {
        match self {
            Page::UserGuide => "User guide",
            Page::Tutorial => "Start from scratch (tutorial)",
            Page::Glossary => "Glossary",
        }
    }

    /// What it opens, in the hover text.
    pub fn tip(self) -> &'static str {
        match self {
            Page::UserGuide => {
                "The manual of OHL-Structure on this computer: its panels, levels, loads and \
                 results"
            }
            Page::Tutorial => {
                "Your first line, step by step from an empty project made from the starter \
                 template (File › New project…, Starter): route, alignment, structures, \
                 strings, wires, jumpers"
            }
            Page::Glossary => {
                "One name per object: what each term means (structure, string, wire point, \
                 set, section, conductor path…), with drawings"
            }
        }
    }

    /// Why it is greyed out (no page found on this computer).
    pub fn missing(self) -> &'static str {
        match self {
            Page::UserGuide => {
                "The manual is not on this computer: build it with `mdbook build` in the \
                 OpenOHL folder (target/book), or read docs/ there"
            }
            Page::Tutorial => {
                "The tutorial is not on this computer: build the manual with `mdbook build` \
                 in the OpenOHL folder (target/book), or read docs/tutorial/index.md"
            }
            Page::Glossary => {
                "The glossary is not on this computer: build the manual with `mdbook build` \
                 in the OpenOHL folder (target/book), or read docs/user-guide/glossary.md"
            }
        }
    }

    /// Its pages in the book, the first found is opened (without
    /// extension: `.html` in the built book, `.md` in the sources).
    fn candidates(self) -> &'static [&'static str] {
        match self {
            Page::UserGuide => &["user-guide/structure-app", "introduction"],
            Page::Tutorial => &["tutorial/index", "tutorial/00-before-you-start"],
            Page::Glossary => &["user-guide/glossary"],
        }
    }

    /// The file to open: the built book's page, else its Markdown source;
    /// `None` when neither is on this computer.
    pub fn file(self) -> Option<PathBuf> {
        let books = ["target/book", "book"];
        for page in self.candidates() {
            for b in books {
                if let Some(p) = shipped(&format!("{b}/{page}.html")) {
                    return Some(p);
                }
            }
        }
        self.candidates()
            .iter()
            .find_map(|page| shipped(&format!("docs/{page}.md")))
    }
}

/// Files opened (tests: nothing is started).
#[cfg(test)]
pub static OPENED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Opens `path` with the system's program for it (a web page in the
/// browser, from this computer).
#[cfg(not(test))]
pub fn open(path: &Path) -> Result<(), String> {
    let mut command = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    } else {
        std::process::Command::new("xdg-open")
    };
    command
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("opening {}: {e}", path.display()))
}

/// Tests: the file is noted, nothing is started.
#[cfg(test)]
pub fn open(path: &Path) -> Result<(), String> {
    OPENED.lock().unwrap().push(path.to_path_buf());
    Ok(())
}

/// Opens address `url` (a page of the manual, `file:`) in the system's
/// browser: on Windows through the URL handler, not `cmd`, which reads
/// `%` and `&` in it.
#[cfg(not(test))]
pub fn open_url(url: &str) -> Result<(), String> {
    let mut command = if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        std::process::Command::new("xdg-open")
    };
    command
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("opening {url}: {e}"))
}

/// Tests: the address is noted, nothing is started.
#[cfg(test)]
pub fn open_url(url: &str) -> Result<(), String> {
    open(Path::new(url))
}

/// Opens the manual's `page` (e.g. `user-guide/structure-tools`) at
/// `anchor`: the built book's page, else its Markdown source.
pub fn open_section(page: &str, anchor: &str) -> Result<(), String> {
    for b in ["target/book", "book"] {
        if let Some(p) = shipped(&format!("{b}/{page}.html")) {
            return open_url(&ohl_ui::manual::page_url(&p, anchor));
        }
    }
    let p = shipped(&format!("docs/{page}.md"))
        .ok_or_else(|| format!("the manual is not on this computer ({page})"))?;
    open(&p)
}

/// A panel's or a window's **`title`: user guide ↗** (the help pages'
/// guidelines, `docs/development/help-pages.md` § 1: every window opens
/// its own page at its own section; the same widget as OHL-Design's):
/// opens the manual's page `guide.0` (e.g. `user-guide/structure-geometry`)
/// at section `guide.1`. Why it did not open is shown under it until the
/// next click; what it opened, or why not, is kept ([`guide_outcome`]).
pub fn guide_button(ui: &mut egui::Ui, title: &str, guide: (&str, &str)) {
    let id = guide_id(title);
    if ui
        .small_button(format!("{title}: user guide ↗"))
        .on_hover_text(format!(
            "Help › User guide: {title} — every setting, what it changes, and its theory"
        ))
        .clicked()
    {
        let r = open_section(guide.0, guide.1).map(|()| format!("{}#{}", guide.0, guide.1));
        ui.data_mut(|d| d.insert_temp(id, r));
    }
    if let Some(Err(e)) = ui.data(|d| d.get_temp::<Result<String, String>>(id)) {
        ohl_ui::messages::error_label(
            ui,
            egui::RichText::new(format!("The user guide did not open: {e}")).small(),
        );
    }
}

/// What the **`title`: user guide ↗** ([`guide_button`]) opened last: the
/// page and its section (`page#anchor`), or why it did not open; `None`
/// before a click.
#[cfg_attr(not(test), allow(dead_code))] // read by the panels' tests
pub fn guide_outcome(ctx: &egui::Context, title: &str) -> Option<Result<String, String>> {
    ctx.data(|d| d.get_temp::<Result<String, String>>(guide_id(title)))
}

fn guide_id(title: &str) -> egui::Id {
    egui::Id::new(("user-guide-button", title))
}

/// The tools' page of the manual (OHL-Structure's tools, the Detail
/// view's).
pub const TOOLS_PAGE: &str = "user-guide/structure-tools";

/// A tool window's top ([`ohl_ui::tool_window::intro`]): `what` it does,
/// `more` behind a (?), User guide ↗ opening the tools' page at `anchor`.
pub fn tool_intro(ui: &mut egui::Ui, what: &str, more: &str, anchor: &str) {
    ohl_ui::tool_window::intro(ui, what, more, anchor, || open_section(TOOLS_PAGE, anchor));
}

/// The Help menu's entries for the manual: one per [`Page`] (greyed out,
/// with where it looked, when the manual is not on this computer). What
/// went wrong goes to `status`.
pub fn manual_entries(ui: &mut egui::Ui, status: &mut Option<(String, bool)>) {
    for page in Page::ALL {
        let file = page.file();
        let r = ui
            .add_enabled(
                file.is_some(),
                egui::Button::new(format!("{}…", page.name())),
            )
            .on_hover_text(page.tip())
            .on_disabled_hover_text(page.missing());
        if r.clicked()
            && let Some(f) = file
        {
            *status = Some(match open(&f) {
                Ok(()) => (format!("{} opened: {}", page.name(), f.display()), false),
                Err(e) => (e, true),
            });
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user guide is found (the book or its sources); the tutorial
    /// too once its chapters are in docs/tutorial.
    #[test]
    fn help_pages_resolve_to_files() {
        let guide = Page::UserGuide.file().expect("the user guide");
        assert!(guide.is_file(), "{}", guide.display());
        let glossary = Page::Glossary.file().expect("the glossary");
        assert!(glossary.is_file(), "{}", glossary.display());
        let tutorial = shipped("docs/tutorial");
        match Page::Tutorial.file() {
            Some(f) => assert!(f.is_file(), "{}", f.display()),
            None => assert!(tutorial.is_none(), "docs/tutorial has no first page"),
        }
    }
}
