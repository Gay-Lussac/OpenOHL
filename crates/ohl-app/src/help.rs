// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Help › **User guide**, **Start from scratch (tutorial)** and **About**:
//! the manual on this computer (the book built by `mdbook build` in
//! `target/book` or `book`, else its Markdown sources in `docs/`), opened
//! with the system's program for the file — nothing is fetched from the
//! internet. Also where the files shipped with the program are found
//! (the starter template, the example).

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
    roots.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")));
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
                "The manual of OHL-Design on this computer: every menu, page and tool"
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
            Page::UserGuide => &["user-guide/desktop-app", "introduction"],
            Page::Tutorial => &["tutorial/index", "tutorial/00-before-you-start"],
            Page::Glossary => &["user-guide/glossary"],
        }
    }

    /// The file to open: the built book's page, else its Markdown source;
    /// `None` when neither is on this computer.
    pub fn file(self) -> Option<PathBuf> {
        page_file(self.candidates(), shipped).map(|(p, _)| p)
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

/// Opens web address `url` in the system's browser (an organisation's
/// sign-in page: its `&`s kept whole on every system).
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
        .map_err(|e| format!("opening the browser: {e}"))
}

/// Tests: the address is noted, nothing is started.
#[cfg(test)]
pub fn open_url(url: &str) -> Result<(), String> {
    OPENED.lock().unwrap().push(PathBuf::from(url));
    Ok(())
}

/// Opens the manual's page `page` (e.g. `user-guide/analyses`, without
/// extension) at section `anchor`: the built book's page, else its
/// Markdown source (the section's heading then to look for). What was
/// opened, or why not.
pub fn open_section(page: &str, anchor: &str) -> Result<String, String> {
    match page_file(&[page], shipped) {
        Some((p, true)) => {
            let url = ohl_ui::manual::page_url(&p, anchor);
            open_url(&url)?;
            Ok(url)
        }
        Some((p, false)) => {
            open(&p)?;
            Ok(format!("{} (section {anchor})", p.display()))
        }
        None => Err(format!("the manual is not on this computer ({page})")),
    }
}

/// The first of `pages` (paths in the book without extension, e.g.
/// `user-guide/analyses`) found by `find` (a path of the source tree → the
/// file, [`shipped`]): in the built book (`target/book` or `book`, `.html`;
/// `true`), else — only where no candidate is in a built book — its
/// Markdown source (`docs/…md`, `false`; a build from the sources). The
/// applications ship the book without the sources (2026-12-09), so the
/// sources are read only where the book is missing.
fn page_file(pages: &[&str], find: impl Fn(&str) -> Option<PathBuf>) -> Option<(PathBuf, bool)> {
    for page in pages {
        for b in ["target/book", "book"] {
            if let Some(p) = find(&format!("{b}/{page}.html")) {
                return Some((p, true));
            }
        }
    }
    pages
        .iter()
        .find_map(|page| find(&format!("docs/{page}.md")))
        .map(|p| (p, false))
}

/// A window's or a page's **`title`: user guide ↗** (the help pages'
/// guidelines, `docs/development/help-pages.md` § 1: every window opens
/// its own page at its own section; the one form of the button in every
/// window, decided 2026-12-06): opens the manual's page `guide.0` (e.g.
/// `user-guide/spotting`) at section `guide.1`. Why it did not open is
/// shown under it until the next click; what it opened, or why not, is
/// kept ([`guide_outcome`]). When clicked: the same for a window's
/// status line, as `(text, error)`; `None` otherwise.
pub fn guide_button(ui: &mut egui::Ui, title: &str, guide: (&str, &str)) -> Option<(String, bool)> {
    let id = guide_id(title);
    let mut said = None;
    if ui
        .small_button(format!("{title}: user guide ↗"))
        .on_hover_text(format!(
            "Help › User guide: {title} — every setting, what it changes, and its theory"
        ))
        .clicked()
    {
        let r = open_section(guide.0, guide.1);
        said = Some(match &r {
            Ok(m) => (format!("user guide opened: {m}"), false),
            Err(e) => (format!("The user guide did not open: {e}"), true),
        });
        ui.data_mut(|d| d.insert_temp(id, r));
    }
    if let Some(Err(e)) = ui.data(|d| d.get_temp::<Result<String, String>>(id)) {
        crate::menu::error_label(
            ui,
            egui::RichText::new(format!("The user guide did not open: {e}")).small(),
        );
    }
    said
}

/// What the **`title`: user guide ↗** ([`guide_button`]) opened last: the
/// page and its section, or why it did not open; `None` before a click.
#[cfg_attr(not(test), allow(dead_code))] // read by the windows' tests
pub fn guide_outcome(ctx: &egui::Context, title: &str) -> Option<Result<String, String>> {
    ctx.data(|d| d.get_temp::<Result<String, String>>(guide_id(title)))
}

fn guide_id(title: &str) -> egui::Id {
    egui::Id::new(("user-guide-button", title))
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

/// The About window's section of the manual.
pub const ABOUT_HELP: (&str, &str) = ("user-guide/project-windows", "about-ohl-design");

/// The About window's text: the program, its version and build, what it
/// is, its licence.
pub fn about_ui(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add(crate::icons::mark(ui.ctx(), 48.0));
        ui.heading(crate::APP_NAME);
    });
    ui.label(format!("Version {}", crate::structure_app::VERSION));
    ui.label(
        "The line application of OpenOHL: sag-tension, clearances and line layout in 3D, \
         plan and profile. Its structures open in OHL-Structure; the command line is ohl.",
    );
    ui.label(
        egui::RichText::new(
            "Free software under the GNU Affero General Public License v3.0 or later. Help › User guide, Start \
             from scratch and Glossary open the manual on this computer.",
        )
        .small()
        .weak(),
    );
    guide_button(ui, "About", ABOUT_HELP);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user guide, the glossary and the tutorial are found (the book
    /// or its sources).
    #[test]
    fn help_pages_resolve_to_files() {
        for page in Page::ALL {
            let f = page
                .file()
                .unwrap_or_else(|| panic!("{}: not found", page.name()));
            assert!(f.is_file(), "{}", f.display());
        }
        assert!(shipped("docs/tutorial/index.md").is_some());
        assert!(shipped("examples/starter/README.md").is_some());
    }

    /// The built book first; the Markdown sources only where the book is
    /// missing (a build from the sources); the shipped layout — the book
    /// without the sources (2026-12-09) — opens the book; neither: none.
    #[test]
    fn the_book_first_the_sources_only_without_it() {
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-help-{}", std::process::id())),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let put = |rel: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        };
        let find = |rel: &str| Some(dir.join(rel)).filter(|p| p.exists());
        let pages = ["user-guide/desktop-app", "introduction"];
        assert_eq!(page_file(&pages, find), None);
        // A build from the sources: the Markdown.
        put("docs/introduction.md");
        put("docs/user-guide/desktop-app.md");
        assert_eq!(
            page_file(&pages, find),
            Some((dir.join("docs/user-guide/desktop-app.md"), false))
        );
        // The book built beside them: the book's page, even a later
        // candidate's before the first one's source.
        put("book/introduction.html");
        assert_eq!(
            page_file(&pages, find),
            Some((dir.join("book/introduction.html"), true))
        );
        // As shipped: the book alone.
        std::fs::remove_dir_all(dir.join("docs")).unwrap();
        put("book/user-guide/desktop-app.html");
        assert_eq!(
            page_file(&pages, find),
            Some((dir.join("book/user-guide/desktop-app.html"), true))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
