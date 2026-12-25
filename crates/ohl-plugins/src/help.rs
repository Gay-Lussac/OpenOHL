// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! A plugin's own help pages (2026-11-12): the manifest's optional
//! `[help]` table names, per thing the plugin provides, a Markdown page
//! shipped in its folder, and an overview of the whole plugin.
//!
//! ```toml
//! [help]
//! overview = "docs/index.md"            # the plugin as a whole
//! design-code = "docs/load-cases.md"    # its weather and load cases
//!
//! [help.check]                          # per check id (its `checks` list)
//! my-check = "docs/my-check.md"
//!
//! [help.preset]                         # per rule preset name
//! "roads" = "docs/roads.md"
//!
//! [help.column]                         # per [[column]] name
//! [help.sheet-template]                 # per sheet template name
//! [help.class-scheme]                   # per class scheme name
//! ```
//!
//! A page is rendered to a plain HTML page in a folder of the user's own
//! ([`viewable`]) — with the other Markdown pages of its folder, its links
//! to them made links to theirs and its pictures read from the plugin's
//! folder — and that is opened. **Everything a page shows comes from the
//! plugin's folder** (decided 2026-12-25): a picture from elsewhere is not
//! shown, HTML written in a page is shown as text, and the rendered page
//! forbids the browser scripts and anything remote. A web address stays a
//! link, marked, followed only at the reader's click.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

/// The file extensions a help page may have.
pub const PAGE_EXTENSIONS: [&str; 2] = ["md", "markdown"];

/// The pictures a help page may show, by their file extension.
pub const PICTURE_EXTENSIONS: [&str; 6] = ["svg", "png", "jpg", "jpeg", "gif", "webp"];

/// A help page has at most this many bytes.
const LARGEST_PAGE: u64 = 4 << 20;

/// What a rendered page lets the browser load: its own style and pictures
/// from this computer; no script, nothing remote, no form.
const POLICY: &str = "default-src 'none'; img-src file:; style-src 'unsafe-inline'; \
                      base-uri 'none'; form-action 'none'";

/// The manifest's `[help]` table: the plugin's own help pages, paths
/// inside its folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct HelpPages {
    /// The plugin as a whole (the Plugin manager's *Help* button).
    #[serde(default)]
    pub overview: Option<PathBuf>,
    /// A design code's weather and load cases from its parameter file
    /// (Project › Criteria › Design code).
    #[serde(default)]
    pub design_code: Option<PathBuf>,
    /// Per check id (a check plugin's checks).
    #[serde(default)]
    pub check: BTreeMap<String, PathBuf>,
    /// Per rule preset name (a design code's presets).
    #[serde(default)]
    pub preset: BTreeMap<String, PathBuf>,
    /// Per table column name (`[[column]]`).
    #[serde(default)]
    pub column: BTreeMap<String, PathBuf>,
    /// Per sheet template name.
    #[serde(default)]
    pub sheet_template: BTreeMap<String, PathBuf>,
    /// Per LiDAR class scheme name.
    #[serde(default)]
    pub class_scheme: BTreeMap<String, PathBuf>,
    /// The pages declared that are not used, and why (said in the Plugin
    /// manager; an error of `ohl plugin check`).
    #[serde(skip)]
    pub left_out: Vec<String>,
}

/// What a help page is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpTopic<'a> {
    /// The plugin as a whole.
    Overview,
    /// Its weather and load cases (a design code).
    DesignCode,
    /// One of its checks, by id.
    Check(&'a str),
    /// One of its rule presets, by name.
    Preset(&'a str),
    /// One of its table columns, by name.
    Column(&'a str),
    /// One of its sheet templates, by name.
    SheetTemplate(&'a str),
    /// One of its class schemes, by name.
    ClassScheme(&'a str),
}

impl HelpPages {
    /// Whether no page is declared.
    pub fn is_empty(&self) -> bool {
        self.pages().is_empty()
    }

    /// The page declared for `topic` (relative to the plugin's folder).
    pub fn page(&self, topic: HelpTopic<'_>) -> Option<&Path> {
        let p = match topic {
            HelpTopic::Overview => self.overview.as_ref(),
            HelpTopic::DesignCode => self.design_code.as_ref(),
            HelpTopic::Check(id) => self.check.get(id),
            HelpTopic::Preset(n) => self.preset.get(n),
            HelpTopic::Column(n) => self.column.get(n),
            HelpTopic::SheetTemplate(n) => self.sheet_template.get(n),
            HelpTopic::ClassScheme(n) => self.class_scheme.get(n),
        };
        p.map(PathBuf::as_path)
    }

    /// Every page declared, with what it is about in words (`check
    /// my-check`), the overview first.
    pub fn pages(&self) -> Vec<(String, &Path)> {
        let mut out: Vec<(String, &Path)> = Vec::new();
        if let Some(p) = &self.overview {
            out.push(("overview".into(), p));
        }
        if let Some(p) = &self.design_code {
            out.push(("design code".into(), p));
        }
        for (what, map) in [
            ("check", &self.check),
            ("preset", &self.preset),
            ("column", &self.column),
            ("sheet template", &self.sheet_template),
            ("class scheme", &self.class_scheme),
        ] {
            out.extend(
                map.iter()
                    .map(|(k, p)| (format!("{what} {k}"), p.as_path())),
            );
        }
        out
    }

    /// The Plugin manager's *Help* menu (2026-12-06): the overview first,
    /// titled *Home* (the plugin's own front page), then every other page
    /// once (several topics may share a page), titled by the page's first
    /// heading (read from the plugin's folder `dir`), else as
    /// [`HelpPages::pages`] words its first topic.
    pub fn menu(&self, dir: &Path) -> Vec<(String, PathBuf)> {
        let mut out: Vec<(String, PathBuf)> = Vec::new();
        for (what, p) in self.pages() {
            if out.iter().any(|(_, q)| q == p) {
                continue;
            }
            let title = if what == "overview" {
                "Home".to_owned()
            } else {
                page_title(dir, p).unwrap_or(what)
            };
            out.push((title, p.to_path_buf()));
        }
        out
    }

    /// Takes out the pages that may not be used — outside the plugin's
    /// folder, of another kind than [`PAGE_EXTENSIONS`], or with a name an
    /// address or a program could read otherwise — and says so in
    /// `left_out`: the plugin works without them.
    pub fn leave_out(&mut self) {
        let mut out = Vec::new();
        for (what, page) in [
            ("overview", &mut self.overview),
            ("design code", &mut self.design_code),
        ] {
            if let Some(Err(why)) = page.as_deref().map(may_be_page) {
                out.push(format!("{what} {why}"));
                *page = None;
            }
        }
        for (what, pages) in [
            ("check", &mut self.check),
            ("preset", &mut self.preset),
            ("column", &mut self.column),
            ("sheet template", &mut self.sheet_template),
            ("class scheme", &mut self.class_scheme),
        ] {
            pages.retain(|k, p| match may_be_page(p) {
                Ok(()) => true,
                Err(why) => {
                    out.push(format!("{what} {k} {why}"));
                    false
                }
            });
        }
        self.left_out = out;
    }

    /// The pages declared that are not in the plugin's folder `dir`
    /// (`ohl plugin check` reports them).
    pub fn missing(&self, dir: &Path) -> Vec<String> {
        self.pages()
            .into_iter()
            .filter(|(_, p)| inside(dir, p).is_none())
            .map(|(what, p)| format!("{what}: {} not found", p.display()))
            .collect()
    }

    /// What the pages of the plugin in `dir` ask for and do not get
    /// (`ohl plugin check` reports each as an error): pictures and links
    /// that are not in its folder, by page and address. Looked at are the
    /// pages declared and those their links lead to.
    pub fn refused(&self, dir: &Path) -> Vec<String> {
        let mut pages: Vec<PathBuf> = Vec::new();
        for (_, p) in self.pages() {
            if !pages.iter().any(|q| q == p) && inside(dir, p).is_some() {
                pages.push(p.to_owned());
            }
        }
        let mut out = Vec::new();
        let mut k = 0;
        while let Some(page) = pages.get(k).cloned() {
            k += 1;
            let place = Place {
                dir,
                folder: page.parent().unwrap_or(Path::new("")),
                manual: &|_, _| Some(String::new()),
            };
            match read_page(dir, &page) {
                Ok(text) => {
                    let r = render(&text, &place, "");
                    let named = |r: String| format!("{}: {r}", page.display());
                    out.extend(r.refused.into_iter().map(named));
                    for p in r.pages {
                        if !pages.contains(&p) {
                            pages.push(p);
                        }
                    }
                }
                Err(e) => out.push(e),
            }
        }
        out
    }
}

/// Whether `p` may be a help page's path.
fn may_be_page(p: &Path) -> Result<(), String> {
    let shown = p.display();
    let inside = p.components().all(|c| matches!(c, Component::Normal(_)));
    if !inside || p.as_os_str().is_empty() {
        return Err(format!("{shown}: a file inside the plugin's folder"));
    }
    if !is_page(p) {
        return Err(format!(
            "{shown}: a page is Markdown, ending in .{}",
            PAGE_EXTENSIONS.join(" or .")
        ));
    }
    let plain = |name: &str| {
        name.trim() == name
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "-_. ".contains(c))
    };
    if !p.iter().all(|c| c.to_str().is_some_and(plain)) {
        return Err(format!(
            "{shown}: a page's name has letters, digits, '-', '_', '.' and spaces between them"
        ));
    }
    Ok(())
}

/// File `rel` of the plugin's folder `dir`, when it is there and lies in
/// that folder, links of the file system followed.
fn inside(dir: &Path, rel: &Path) -> Option<PathBuf> {
    let file = dir.join(rel);
    let real = file.canonicalize().ok()?;
    let root = dir.canonicalize().ok()?;
    (real.is_file() && real.starts_with(root)).then_some(file)
}

/// The Markdown pages in folder `folder` of the plugin in `dir` (relative
/// to `dir`), by name.
fn pages_in(dir: &Path, folder: &Path) -> Result<Vec<PathBuf>, String> {
    let src = dir.join(folder);
    let entries = std::fs::read_dir(&src).map_err(|e| format!("{}: {e}", src.display()))?;
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| folder.join(e.file_name()))
        .filter(|p| may_be_page(p).is_ok() && inside(dir, p).is_some())
        .collect();
    out.sort_unstable();
    Ok(out)
}

/// The text of page `page` of the plugin in `dir`.
fn read_page(dir: &Path, page: &Path) -> Result<String, String> {
    let file = inside(dir, page)
        .ok_or_else(|| format!("help page {} not found", dir.join(page).display()))?;
    let e = |e: std::io::Error| format!("{}: {e}", page.display());
    if std::fs::metadata(&file).map_err(e)?.len() > LARGEST_PAGE {
        return Err(format!(
            "{}: a help page of more than {} MB",
            page.display(),
            LARGEST_PAGE >> 20
        ));
    }
    std::fs::read_to_string(&file).map_err(e)
}

/// The first heading of page `page` (`# Title`, without a trailing
/// `{#id}`); none when the file can't be read or has none.
fn page_title(dir: &Path, page: &Path) -> Option<String> {
    let text = read_page(dir, page).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("# "))?;
    let line = match line.rfind("{#") {
        Some(k) if line.trim_end().ends_with('}') => &line[..k],
        _ => line,
    };
    let title = line.trim().to_owned();
    (!title.is_empty()).then_some(title)
}

/// The pages the plugin in `dir` declares (none when its manifest does
/// not read): read once per change of its manifest (the windows ask
/// every frame).
pub fn pages_of(dir: &Path) -> HelpPages {
    type Cache = BTreeMap<PathBuf, (Option<std::time::SystemTime>, HelpPages)>;
    static CACHE: std::sync::Mutex<Cache> = std::sync::Mutex::new(BTreeMap::new());
    let stamp = std::fs::metadata(crate::manifest_path(dir))
        .and_then(|m| m.modified())
        .ok();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((s, pages)) = cache.get(dir)
        && *s == stamp
    {
        return pages.clone();
    }
    let pages = crate::Manifest::load(dir)
        .map(|m| m.help)
        .unwrap_or_default();
    cache.insert(dir.to_owned(), (stamp, pages.clone()));
    pages
}

/// The page the plugin in `dir` declares for `topic`, when the file is
/// there (absolute).
pub fn page_file(dir: &Path, topic: HelpTopic<'_>) -> Option<PathBuf> {
    page_in(dir, pages_of(dir).page(topic)?)
}

/// Page `page` of the plugin in `dir`, when the file is there (absolute).
pub(crate) fn page_in(dir: &Path, page: &Path) -> Option<PathBuf> {
    inside(dir, page)
}

/// Where the pages of the programs' manual are: the address of its page
/// (`user-guide/clearances`) at a section, if it is on this computer.
pub type Manual<'a> = &'a dyn Fn(&str, &str) -> Option<String>;

/// The file to open for `topic` of the plugin in `dir` ([`viewable`],
/// rendered into `cache`), or why there is none.
pub fn file_to_open(
    dir: &Path,
    topic: HelpTopic<'_>,
    cache: &Path,
    manual: Manual<'_>,
) -> Result<PathBuf, String> {
    let pages = pages_of(dir);
    let page = pages
        .page(topic)
        .ok_or_else(|| format!("{}: no help page for this", dir.display()))?;
    viewable(dir, page, cache, manual)
}

/// Whether `path` ends as a Markdown page does.
fn is_page(path: &Path) -> bool {
    ends_in(path, &PAGE_EXTENSIONS)
}

fn ends_in(path: &Path, extensions: &[&str]) -> bool {
    (path.extension())
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The folder the pages are rendered into: `plugin-help` in the user's own
/// data folder of the programs ([`crate::settings::shared_storage_dir`]),
/// else one of this run with a name nobody knows before, in the system's
/// temporary folder. Only the user may enter it.
pub fn default_cache() -> Result<PathBuf, String> {
    static OF_THIS_RUN: std::sync::OnceLock<Result<PathBuf, String>> = std::sync::OnceLock::new();
    match crate::settings::shared_storage_dir() {
        Some(d) => own_folder(&d.join("plugin-help"), true),
        None => OF_THIS_RUN
            .get_or_init(|| {
                use std::hash::{BuildHasher, Hasher};
                // (The standard library's own random start of a hash.)
                let word = || {
                    std::collections::hash_map::RandomState::new()
                        .build_hasher()
                        .finish()
                };
                let name = format!("ohl-plugin-help-{:016x}{:016x}", word(), word());
                own_folder(&std::env::temp_dir().join(name), false)
            })
            .clone(),
    }
}

/// Folder `path`, made so that only the user may enter it; with `there` it
/// may exist already.
fn own_folder(path: &Path, there: bool) -> Result<PathBuf, String> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(there);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path.to_owned())
}

/// The file to show for page `page` (relative) of the plugin in `dir`: the
/// page rendered (with the other Markdown pages of its folder) into
/// `cache`, in a folder of its own per plugin folder. An error when the
/// page is missing or cannot be written.
pub fn viewable(
    dir: &Path,
    page: &Path,
    cache: &Path,
    manual: Manual<'_>,
) -> Result<PathBuf, String> {
    may_be_page(page)?;
    let own = read_page(dir, page)?;
    let folder = page.parent().unwrap_or(Path::new(""));
    let place = Place {
        dir,
        folder,
        manual,
    };
    let out_dir = cache.join(cache_name(dir));
    let target = |p: &Path| out_dir.join(p.with_extension("html"));
    let parent = out_dir.join(folder);
    std::fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let write = |p: &Path, text: &str| {
        let target = target(p);
        let html = render(text, &place, &title_of(p)).html;
        std::fs::write(&target, html).map_err(|e| format!("{}: {e}", target.display()))
    };
    for p in pages_in(dir, folder)? {
        // (Another page that does not read keeps nobody from this one.)
        if p != page
            && let Ok(text) = read_page(dir, &p)
        {
            write(&p, &text)?;
        }
    }
    write(page, &own)?;
    Ok(target(page))
}

/// The cache folder's name for the plugin folder `dir`: its name and a
/// hash of its path (two plugins of one name apart).
fn cache_name(dir: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    dir.hash(&mut h);
    let name = dir
        .file_name()
        .map_or("plugin".into(), |n| n.to_string_lossy().into_owned());
    format!("{name}-{:016x}", h.finish())
}

fn title_of(p: &Path) -> String {
    p.file_stem()
        .map_or(String::new(), |s| s.to_string_lossy().into_owned())
}

/// `path` as a `file://` URL (spaces and the URL's own signs escaped).
pub fn file_url(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if s.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for ch in s.chars() {
        match ch {
            ' ' => out.push_str("%20"),
            '%' => out.push_str("%25"),
            '#' => out.push_str("%23"),
            '?' => out.push_str("%3F"),
            c => out.push(c),
        }
    }
    out
}

/// Where a page's pictures and links are looked for.
struct Place<'a> {
    /// The plugin's folder.
    dir: &'a Path,
    /// The page's folder in it.
    folder: &'a Path,
    manual: Manual<'a>,
}

impl Place<'_> {
    /// The path in the plugin's folder that `url`, written in the page,
    /// names; none when it is not relative or leaves the folder.
    fn path(&self, url: &str) -> Option<PathBuf> {
        if url.is_empty() || url.starts_with(['/', '\\']) || url.contains(':') {
            return None;
        }
        let mut out: Vec<std::ffi::OsString> =
            self.folder.iter().map(std::ffi::OsStr::to_owned).collect();
        for part in url.replace("%20", " ").split(['/', '\\']) {
            match part {
                "" | "." => {}
                ".." => {
                    out.pop()?;
                }
                p => out.push(p.into()),
            }
        }
        Some(out.iter().collect())
    }

    /// The address of picture `url`, if the plugin holds it.
    fn picture(&self, url: &str) -> Option<String> {
        let path = self.path(url)?;
        ends_in(&path, &PICTURE_EXTENSIONS)
            .then(|| inside(self.dir, &path))
            .flatten()
            .map(|p| file_url(&p))
    }

    /// The address a link to `url` has in the rendered page: a section, a
    /// Markdown page of the same folder (its rendered page), a picture of
    /// the plugin, a page of the programs' manual, or a web or mail
    /// address; none for anything else.
    fn link(&self, url: &str) -> Option<String> {
        if url.starts_with('#') || is_web(url) || starts(url, "mailto:") {
            return Some(url.to_owned());
        }
        let (path, anchor) = url.split_once('#').unwrap_or((url, ""));
        if let Some(page) = manual_page(path) {
            return (self.manual)(page, anchor);
        }
        let of_page = self.path(path)?;
        if is_page(&of_page) {
            inside(self.dir, &of_page)?;
            // (Rendered are the pages of one folder.)
            let name = (of_page.parent() == Some(self.folder)).then(|| of_page.file_name())??;
            let page = Path::new(name).with_extension("html");
            let mut out = page.to_string_lossy().replace(' ', "%20");
            if !anchor.is_empty() {
                out.push('#');
                out.push_str(anchor);
            }
            return Some(out);
        }
        self.picture(path)
    }
}

/// Whether `url` starts with scheme `with`, in any case.
fn starts(url: &str, with: &str) -> bool {
    url.get(..with.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(with))
}

fn is_web(url: &str) -> bool {
    starts(url, "https://") || starts(url, "http://")
}

/// The page of the programs' manual `path` names: `manual:` and the page
/// (`manual:user-guide/clearances`), or the address of a page in an
/// installed program's own book.
fn manual_page(path: &str) -> Option<&str> {
    let page = match path.strip_prefix("manual:") {
        Some(p) => p,
        None if starts(path, "file:") => path.split_once("/Contents/Resources/book/")?.1,
        None => return None,
    };
    let page = page.strip_suffix(".html").unwrap_or(page);
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_/".contains(c);
    (!page.is_empty() && !page.starts_with('/') && page.chars().all(plain)).then_some(page)
}

/// The name of a place in a page, `<a id="name">`: letters, digits, `-`
/// and `_`, and nothing else in the mark.
fn place_named(html: &str) -> Option<&str> {
    let id = html.strip_prefix("<a id=\"")?.strip_suffix("\">")?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    (!id.is_empty() && id.chars().all(plain)).then_some(id)
}

/// A heading's anchor as the manual's book makes it: lower case, letters
/// and digits kept, spaces made `-`.
fn slug(text: &str) -> String {
    text.trim()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c.to_lowercase().next().unwrap_or(c))
            } else if c.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// A page rendered.
struct Rendered {
    html: String,
    /// What it asked for that is not shown: pictures and links, by address.
    refused: Vec<String>,
    /// The plugin's pages it links to.
    pages: Vec<PathBuf>,
}

/// The Markdown `text` of a page at `place` as a whole HTML page titled by
/// its first heading, else `fallback`.
fn render(text: &str, place: &Place<'_>, fallback: &str) -> Rendered {
    use pulldown_cmark::{CowStr, Event, LinkType, Options, Parser, Tag, TagEnd};
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_HEADING_ATTRIBUTES;
    let (mut refused, mut pages) = (Vec::new(), Vec::new());
    let mut events: Vec<Event<'_>> = Vec::new();
    // The links and pictures open now: whether each is kept.
    let mut open: Vec<bool> = Vec::new();
    // HTML written in the page, a block of it.
    let mut block: Option<String> = None;
    // The places named (`<a id="…">`) not closed yet.
    let mut places = 0;
    for e in Parser::new_ext(text, options) {
        match e {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let to = match link_type {
                    LinkType::Email => Some(dest_url.to_string()),
                    _ => place.link(&dest_url),
                };
                open.push(to.is_some());
                let Some(to) = to else {
                    refused.push(format!(
                        "link {dest_url}: neither a page beside this one nor a picture of the plugin"
                    ));
                    continue;
                };
                let path = dest_url.split('#').next().unwrap_or_default();
                pages.extend(place.path(path).filter(|p| is_page(p)));
                let title = if is_web(&to) && title.is_empty() {
                    CowStr::from(format!("On the internet: {to}"))
                } else {
                    title
                };
                events.push(Event::Start(Tag::Link {
                    link_type,
                    dest_url: CowStr::from(to),
                    title,
                    id,
                }));
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let from = place.picture(&dest_url);
                open.push(from.is_some());
                match from {
                    Some(from) => events.push(Event::Start(Tag::Image {
                        link_type,
                        dest_url: CowStr::from(from),
                        title,
                        id,
                    })),
                    None => {
                        refused.push(format!("picture {dest_url}: not in the plugin's folder"));
                        events.push(Event::Text("[picture not in the plugin: ".into()));
                    }
                }
            }
            // (A heading keeps its anchor, no other attribute.)
            Event::Start(Tag::Heading { level, id, .. }) => {
                events.push(Event::Start(Tag::Heading {
                    level,
                    id,
                    classes: Vec::new(),
                    attrs: Vec::new(),
                }));
            }
            Event::End(TagEnd::Link) => {
                if open.pop().unwrap_or(true) {
                    events.push(e);
                }
            }
            Event::End(TagEnd::Image) => {
                let kept = open.pop().unwrap_or(true);
                events.push(if kept { e } else { Event::Text("]".into()) });
            }
            Event::Start(Tag::HtmlBlock) => block = Some(String::new()),
            Event::End(TagEnd::HtmlBlock) => {
                let html = block.take().unwrap_or_default();
                let html = html.trim().to_owned();
                if !html.starts_with("<!--") {
                    events.push(Event::Start(Tag::Paragraph));
                    events.push(Event::Text(html.into()));
                    events.push(Event::End(TagEnd::Paragraph));
                }
            }
            Event::Html(t) | Event::InlineHtml(t) => match (&mut block, &*t) {
                (Some(b), t) => b.push_str(t),
                // Three marks without a content of their own.
                (None, "<br>" | "<br/>" | "<br />") => events.push(Event::HardBreak),
                (None, "<sub>" | "</sub>" | "<sup>" | "</sup>") => {
                    events.push(Event::InlineHtml(t));
                }
                (None, c) if c.starts_with("<!--") => {}
                // A place a link leads to: its name alone is kept.
                (None, c) if place_named(c).is_some() => {
                    let id = place_named(c).unwrap_or_default();
                    events.push(Event::InlineHtml(format!("<a id=\"{id}\"></a>").into()));
                    places += 1;
                }
                (None, "</a>") if places > 0 => places -= 1,
                (None, _) => events.push(Event::Text(t)),
            },
            e => events.push(e),
        }
    }
    // Headings get their anchors (the links between pages use them).
    let mut title = None;
    let mut k = 0;
    while k < events.len() {
        if let Event::Start(Tag::Heading { id: None, .. }) = &events[k] {
            let mut words = String::new();
            let mut j = k + 1;
            while j < events.len() && !matches!(events[j], Event::End(TagEnd::Heading(_))) {
                if let Event::Text(t) | Event::Code(t) = &events[j] {
                    words.push_str(t);
                }
                j += 1;
            }
            if title.is_none() {
                title = Some(words.clone());
            }
            if let Event::Start(Tag::Heading { id, .. }) = &mut events[k] {
                *id = Some(CowStr::from(slug(&words)));
            }
        }
        k += 1;
    }
    let mut body = String::new();
    pulldown_cmark::html::push_html(&mut body, events.into_iter());
    let title = title.unwrap_or_else(|| fallback.to_owned());
    let escaped = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let html = format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\">\
         <meta name=\"referrer\" content=\"no-referrer\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{escaped}</title><style>{STYLE}</style></head>\n<body><main>\n{body}</main></body></html>\n"
    );
    Rendered {
        html,
        refused,
        pages,
    }
}

/// The rendered pages' style: readable, light and dark.
const STYLE: &str = "body{margin:0;font:16px/1.55 system-ui,-apple-system,'Segoe UI',sans-serif;\
background:#fff;color:#1d1d1f}main{max-width:52rem;margin:0 auto;padding:1.5rem 1rem 4rem}\
img{max-width:100%}table{border-collapse:collapse;margin:1rem 0}td,th{border:1px solid #ccc;\
padding:.3rem .6rem;vertical-align:top}th{background:#f3f3f3}code{background:#f3f3f3;\
padding:.1rem .25rem;border-radius:3px}pre{background:#f3f3f3;padding:.75rem;overflow:auto}\
pre code{padding:0}a{color:#0b62c4}a[href^='http']::after{content:' \\2197'}blockquote{margin:1rem 0;padding:.25rem 1rem;\
border-left:3px solid #ccc;color:#555}@media (prefers-color-scheme: dark){body{\
background:#1e1e1e;color:#e6e6e6}th,code,pre{background:#2b2b2b}td,th{border-color:#444}\
a{color:#6cb2ff}blockquote{color:#aaa;border-color:#555}}";

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin's folder for a test, taken away at its end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("ohl-help-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("my plugin/docs")).unwrap();
            Self(root)
        }

        fn dir(&self) -> PathBuf {
            self.0.join("my plugin")
        }

        fn write(&self, rel: &str, text: &str) {
            std::fs::write(self.dir().join(rel), text).unwrap();
        }

        fn page(&self, text: &str) -> (String, Vec<String>) {
            let dir = self.dir();
            let place = Place {
                dir: &dir,
                folder: Path::new("docs"),
                manual: &|page, at| Some(format!("file:///book/{page}.html#{at}")),
            };
            let r = render(text, &place, "x");
            (r.html, r.refused)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const NO_MANUAL: Manual<'static> = &|_, _| None;

    #[test]
    fn markdown_is_rendered_with_links_and_anchors() {
        let f = Folder::new("render");
        f.write("docs/fig.svg", "<svg/>");
        f.write("docs/other.md", "# Other\n");
        let (html, refused) = f.page(
            "# My check\n\nSee [the other](other.md#step-2), ![a](fig.svg) and \
             [web](https://example.org).\n\n## Step 2\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n\
             [rules](manual:user-guide/clearances#rules), CO<sub>2</sub>, a <case> of it\n\n\
             - <a id=\"here\"></a>a place, [to it](#here)\n",
        );
        assert!(refused.is_empty(), "{refused:?}");
        assert!(html.contains("<title>My check</title>"), "{html}");
        assert!(html.contains("href=\"other.html#step-2\""), "{html}");
        assert!(html.contains("my%20plugin/docs/fig.svg\""), "{html}");
        // A web address is a link, told from the plugin's own pages.
        assert!(
            html.contains(
                "href=\"https://example.org\" title=\"On the internet: https://example.org\""
            ),
            "{html}"
        );
        assert!(html.contains("a[href^='http']::after"), "{html}");
        assert!(html.contains("<h2 id=\"step-2\">"), "{html}");
        assert!(html.contains("<table>"), "{html}");
        assert!(
            html.contains("href=\"file:///book/user-guide/clearances.html#rules\""),
            "{html}"
        );
        assert!(
            html.contains("CO<sub>2</sub>, a &lt;case&gt; of it"),
            "{html}"
        );
        assert!(html.contains("<a id=\"here\"></a>a place"), "{html}");
        assert!(html.contains("href=\"#here\""), "{html}");
        // An older form of a link to the manual, of an installed program.
        let old = "[m](file:///Applications/X.app/Contents/Resources/book/user-guide/a.html#b)";
        let (html, _) = f.page(old);
        assert!(
            html.contains("href=\"file:///book/user-guide/a.html#b\""),
            "{html}"
        );
    }

    /// Everything a page shows is the plugin's: no script, no HTML of its
    /// own, no picture or file from elsewhere; and what was asked for is
    /// said.
    #[test]
    fn a_page_shows_only_what_the_plugin_holds() {
        let f = Folder::new("own");
        std::fs::write(f.0.join("outside.svg"), "<svg/>").unwrap();
        f.write("docs/page.html", "<p>x</p>");
        #[cfg(unix)]
        std::os::unix::fs::symlink(f.0.join("outside.svg"), f.dir().join("docs/link.svg")).unwrap();
        let (html, refused) = f.page(
            "# T\n\n<script>alert(1)</script>\n\ntext <img src=\"https://example.org/a.png\"> on\n\n\
             ![far](https://example.org/b.png) ![up](../../outside.svg) ![l](link.svg) \
             ![d](data:image/svg+xml,x) ![s](//example.org/c.png)\n\n\
             [j](javascript:alert(1)) [f](file:///etc/hosts) [h](page.html) [u](../../x.md) \
             <javascript:alert(2)>\n\n<!-- a note -->\n\n\
             on <a id=\"p\" onclick=\"x()\">here</a>\n\n## H {#h onclick=x}\n",
        );
        let body = &html[html.find("<body>").unwrap()..];
        assert!(
            !body.contains("<script") && !body.contains("<img"),
            "{body}"
        );
        assert!(!body.contains("<a ") && !body.contains("a note"), "{body}");
        assert!(body.contains("&lt;script&gt;"), "{body}");
        assert!(body.contains("<h2 id=\"h\">"), "{body}");
        assert!(body.contains("[picture not in the plugin: far]"), "{body}");
        for asked in [
            "picture https://example.org/b.png",
            "picture ../../outside.svg",
            "picture data:image/svg+xml,x",
            "picture //example.org/c.png",
            "link javascript:alert(1)",
            "link file:///etc/hosts",
            "link page.html",
            "link ../../x.md",
        ] {
            assert!(
                refused.iter().any(|r| r.starts_with(asked)),
                "{asked}: {refused:?}"
            );
        }
        #[cfg(unix)]
        assert!(refused.iter().any(|r| r.starts_with("picture link.svg")));
        // The browser is told so as well.
        let policy = html.find("Content-Security-Policy").unwrap();
        assert!(policy < html.find("<title>").unwrap());
        assert!(html.contains("default-src 'none'") && !html.contains("script-src"));
    }

    #[test]
    fn viewable_renders_the_pages_of_the_folder() {
        let f = Folder::new("view");
        let dir = f.dir();
        f.write("docs/a.md", "# A\n\n[b](b.md)\n");
        f.write("docs/b.md", "# B\n");
        f.write("docs/c.html", "<p>c</p>");
        let cache = f.0.join("cache");
        let view = |p: &str| viewable(&dir, Path::new(p), &cache, NO_MANUAL);
        let a = view("docs/a.md").unwrap();
        assert!(a.starts_with(&cache) && a.ends_with("docs/a.html"));
        assert!(
            std::fs::read_to_string(&a)
                .unwrap()
                .contains("href=\"b.html\"")
        );
        assert!(
            a.with_file_name("b.html").is_file(),
            "its folder's pages too"
        );
        assert!(view("docs/c.html").unwrap_err().contains("Markdown"));
        assert!(view("docs/none.md").is_err());
        assert!(view("../a.md").is_err());
        // A link of the file system to a page elsewhere is not the plugin's.
        std::fs::write(f.0.join("elsewhere.md"), "# E\n").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(f.0.join("elsewhere.md"), dir.join("docs/e.md")).unwrap();
            assert!(view("docs/e.md").is_err());
            assert!(!a.with_file_name("e.html").exists());
        }
    }

    /// The folder of the pages is the user's own.
    #[cfg(unix)]
    #[test]
    fn the_folder_of_the_pages_is_the_users_own() {
        use std::os::unix::fs::PermissionsExt;
        let f = Folder::new("folder");
        let made = own_folder(&f.0.join("data/plugin-help"), true).unwrap();
        let mode = std::fs::metadata(&made).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        assert!(own_folder(&made, true).is_ok());
        // One in the temporary folder is never one that is there already.
        assert!(own_folder(&made, false).is_err());
    }

    /// A page that may not be used is left out and said; the others stay.
    #[test]
    fn pages_that_may_not_be_used_are_left_out() {
        let mut h = HelpPages::default();
        h.leave_out();
        assert!(h.is_empty() && h.left_out.is_empty());
        for (k, p) in [
            ("up", "../x.md"),
            ("root", "/x.md"),
            ("pdf", "docs/x.pdf"),
            ("html", "docs/x.html"),
            ("signs", "docs/a&b.md"),
            ("good", "docs/my page.md"),
        ] {
            h.check.insert(k.into(), p.into());
        }
        h.overview = Some("index.htm".into());
        h.leave_out();
        assert_eq!(h.left_out.len(), 6, "{:?}", h.left_out);
        assert_eq!(h.pages().len(), 1);
        assert_eq!(
            h.page(HelpTopic::Check("good")),
            Some(Path::new("docs/my page.md"))
        );
        assert_eq!(h.page(HelpTopic::Check("html")), None);
        assert_eq!(h.missing(Path::new("/nowhere")).len(), 1);
    }
}
