// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! Writes a route's drawings and profile in the formats chosen, the same
//! way for the command line and the desktop app.
//!
//! Files, for route `R` (`R-profile…` when the plan is left out):
//!
//! | format | one continuous drawing | sheets (`--page`) |
//! |---|---|---|
//! | SVG, PNG, DXF | `R.svg` … | `R-sheet-01.svg` … |
//! | DXF R2010's images | `R-image-1.png` … | `R-sheet-01-image-1.png` … |
//! | PDF | `R.pdf` (one page) | `R.pdf` (a page per sheet) |
//! | DXF model space | `R-plan-model.dxf`, `R-profile-model.dxf` | the same |
//! | CSV, XML | `R-profile.csv`, `R-profile.xml` | the same |
//!
//! [`Export::suffix`] goes after `R` in every name (a plan set's second
//! drawing of a kind: `R-2-sheet-01.svg`, `R-2.pdf` …). The pages of a
//! plan set's one PDF are kept when asked ([`Export::keep_pages`],
//! [`Written::pages`]) and written by [`write_one_pdf`].

use std::path::{Path, PathBuf};

use ohl_core::budget::Budget;

use crate::{Options, Page, RouteDrawing};

/// An output format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Format {
    /// SVG sheets.
    Svg,
    /// DXF sheets and model space (R12, or R2010: [`Export::dxf`]).
    Dxf,
    /// Vector PDF, a page per sheet.
    Pdf,
    /// PNG images of the sheets.
    Png,
    /// The profile's numbers as CSV.
    Csv,
    /// The profile's numbers as OHL profile XML.
    Xml,
}

impl Format {
    /// Every format.
    pub const ALL: [Self; 6] = [
        Self::Svg,
        Self::Dxf,
        Self::Pdf,
        Self::Png,
        Self::Csv,
        Self::Xml,
    ];

    /// Its name (and file extension).
    pub fn name(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Dxf => "dxf",
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Csv => "csv",
            Self::Xml => "xml",
        }
    }

    /// What it writes, in a few words.
    pub fn description(self) -> &'static str {
        match self {
            Self::Svg => "SVG sheets",
            Self::Dxf => "DXF (R12 or R2010): sheets in mm, plan and profile in model space",
            Self::Pdf => "PDF, a page per sheet",
            Self::Png => "PNG images of the sheets",
            Self::Csv => "profile numbers (CSV)",
            Self::Xml => "profile numbers (OHL profile XML)",
        }
    }

    /// The format named `name` (any case).
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|f| f.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// What to write.
#[derive(Debug, Clone, PartialEq)]
pub struct Export {
    /// Formats.
    pub formats: Vec<Format>,
    /// Sheets of this format (split at structures), or one continuous
    /// drawing.
    pub page: Option<Page>,
    /// Sheets of the optimised size and orientation instead
    /// ([`crate::paper`]; it takes the place of `page`).
    pub optimise: Option<crate::paper::Optimise>,
    /// Resolution of PNG images, dots per inch.
    pub dpi: f64,
    /// The DXF version written (none: the sheet template's `[dxf]
    /// version`, R12 when it gives none; the other plans: R12).
    pub dxf: Option<crate::dxf::DxfVersion>,
    /// After the route's (or the plan's) name in every file name: a plan
    /// set's second drawing of a kind `-2`, its third `-3` … (empty: the
    /// names as always).
    pub suffix: String,
    /// The name the route's files take in place of the route's own
    /// (empty: the route's, as always), before `suffix`: a name the user
    /// gave the drawing ([`named`]).
    pub name: String,
    /// The pages drawn kept in [`Written::pages`] (sheets only: a
    /// continuous drawing is not kept), for a plan set's one PDF. Off by
    /// default: the pages hold the orthophotos under the plan.
    pub keep_pages: bool,
}

impl Export {
    /// The DXF version it writes with template `t`: its own, else the
    /// template's.
    pub fn dxf_version(&self, t: &crate::template::SheetTemplate) -> crate::dxf::DxfVersion {
        self.dxf.unwrap_or(t.dxf.version)
    }

    /// Whether the export writes sheets (not one continuous drawing).
    pub fn paged(&self) -> bool {
        self.page.is_some() || self.optimise.is_some()
    }
}

impl Default for Export {
    fn default() -> Self {
        Self {
            formats: vec![Format::Svg],
            page: None,
            optimise: None,
            dpi: 150.0,
            dxf: None,
            suffix: String::new(),
            name: String::new(),
            keep_pages: false,
        }
    }
}

/// What was written.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Written {
    /// Files, in the order written.
    pub files: Vec<PathBuf>,
    /// Sheets per drawing format (1 for a continuous drawing).
    pub sheets: usize,
    /// Problems found (a span longer than the sheet, a profile taller than
    /// it, elevations overlapping, a lower PNG resolution).
    pub warnings: Vec<String>,
    /// The optimised layout chosen ([`Export::optimise`]), in words.
    pub paper: Option<String>,
    /// The pages drawn, in order, when [`Export::keep_pages`] asks for
    /// them and the export writes sheets (else none).
    pub pages: Vec<crate::model::Drawing>,
}

/// `id` as part of a file name: characters other than letters, digits,
/// `-`, `_` and `.` become `_`.
pub fn file_stem(id: &str) -> String {
    let s: String = id
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "route".into() } else { s }
}

/// The file name of a drawing the user named `name`: the name, and with
/// `several` drawings written under it (routes, plans of several
/// alignments) each one's own `part` after it, so no file overwrites
/// another. Empty `name`: empty (the drawing keeps the name it has).
pub fn named(name: &str, part: &str, several: bool) -> String {
    let name = name.trim();
    if name.is_empty() {
        String::new()
    } else if several {
        format!("{name}-{part}")
    } else {
        name.to_owned()
    }
}

/// `suffix` as part of a file name (empty stays empty).
fn file_stem_part(suffix: &str) -> String {
    if suffix.is_empty() {
        String::new()
    } else {
        file_stem(suffix)
    }
}

/// Writes route `d`'s drawings and profile into `dir` (created) in the
/// formats of `e`, at the scales and station range of `o`.
///
/// Expected cost: a few ms per sheet for SVG, DXF and CSV, ≈ 0.1 s per
/// sheet for PDF, ≈ 0.5 s per A1 sheet at 150 dpi for PNG. Exit clause:
/// `budget` is checked before every file (time limit, cancel), and stops
/// the export with the reason.
pub fn write_route(
    d: &RouteDrawing,
    o: &Options,
    e: &Export,
    dir: &Path,
    budget: &Budget,
) -> Result<Written, String> {
    crate::check_break_clearance(o.break_clearance)?;
    if !o.more_stations.is_empty() {
        crate::check_station_ranges(&o.station_ranges())?;
    }
    if e.paged()
        && let Some(why) = o.template.missing_fields(&o.fields)
    {
        return Err(why);
    }
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let mut run = budget.start();
    let mut written = Written::default();
    let own = if e.name.trim().is_empty() {
        &d.route
    } else {
        &e.name
    };
    let route = format!("{}{}", file_stem(own), file_stem_part(&e.suffix));
    let stem = if o.plan {
        route.clone()
    } else {
        format!("{route}-profile")
    };
    // The sheets drawn, then the set's other pages around them (a title
    // page, notes, an appendix: [`crate::pages`]), each with its file
    // name's number.
    let mut sheets_drawn: Vec<crate::Sheet> = Vec::new();
    let drawings: Vec<crate::model::Drawing> = match (&e.optimise, &e.page) {
        (Some(opt), _) => {
            let best =
                crate::paper::best(d, o, opt).ok_or("no paper size to lay the sheets out on")?;
            written.paper = Some(format!(
                "{} ({}; {} warning(s), {:.2} m² of paper, {:.0} % filled)",
                best.label,
                best.sizes(),
                best.warnings,
                best.area,
                best.fill * 100.0
            ));
            let sheets = crate::paper::draw(d, o, &best);
            for s in &sheets {
                for w in &s.warnings {
                    written
                        .warnings
                        .push(format!("sheet {} ({}): {w}", s.number, s.page.name));
                }
            }
            sheets_drawn = sheets;
            Vec::new()
        }
        (None, None) => {
            let (drawing, _, warnings) = crate::layout::continuous(d, o);
            written.warnings.extend(warnings);
            if o.stations.is_some() && !o.more_stations.is_empty() {
                written.warnings.push(
                    "several station ranges: one continuous drawing runs from the first range's \
                     start to the last range's end (sheets draw each range on its own)"
                        .into(),
                );
            }
            vec![drawing]
        }
        (None, Some(page)) => {
            let sheets = crate::sheets(d, o, page);
            for s in &sheets {
                for w in &s.warnings {
                    written.warnings.push(format!("sheet {}: {w}", s.number));
                }
            }
            sheets_drawn = sheets;
            Vec::new()
        }
    };
    let paged = e.paged();
    // Each page's number in its file's name: the sheets' 01 …, the front
    // pages' 00, 00.1 …, the appendix's A1 ….
    let (drawings, numbers): (Vec<crate::model::Drawing>, Vec<String>) = if paged {
        let set = crate::pages::set_pages(&d.shown(o.plan_half_width), o, &sheets_drawn);
        written.sheets = sheets_drawn.len();
        for p in set.front.iter().chain(&set.back) {
            for w in &p.warnings {
                written.warnings.push(format!("sheet {}: {w}", p.label));
            }
        }
        let padded = |l: &str| match l.split_once('.') {
            Some((a, b)) => format!("{a:0>2}.{b}"),
            None if l.starts_with('A') => l.to_owned(),
            None => format!("{l:0>2}"),
        };
        set.front
            .into_iter()
            .map(|p| (p.drawing, padded(&p.label)))
            .chain(
                sheets_drawn
                    .into_iter()
                    .map(|s| (s.drawing, format!("{:02}", s.number))),
            )
            .chain(set.back.into_iter().map(|p| (p.drawing, padded(&p.label))))
            .unzip()
    } else {
        written.sheets = drawings.len();
        (drawings, vec![String::new()])
    };
    let name = |k: usize, ext: &str| {
        if paged {
            format!("{stem}-sheet-{}.{ext}", numbers[k])
        } else {
            format!("{stem}.{ext}")
        }
    };
    let mut put = |file: String, bytes: &[u8], run: &mut ohl_core::budget::Run| {
        run.step().map_err(|s| format!("export {s}"))?;
        let path = dir.join(file);
        std::fs::write(&path, bytes).map_err(|err| format!("{}: {err}", path.display()))?;
        written.files.push(path);
        Ok::<(), String>(())
    };
    let mut formats = e.formats.clone();
    formats.sort();
    formats.dedup();
    let mut png_dpi: Option<f64> = None;
    for format in formats {
        match format {
            Format::Svg => {
                for (k, drawing) in drawings.iter().enumerate() {
                    put(name(k, "svg"), drawing.svg().as_bytes(), &mut run)?;
                }
            }
            Format::Dxf => {
                let version = e.dxf_version(&o.template);
                let mut said = DxfLeftOut::default();
                for (k, drawing) in drawings.iter().enumerate() {
                    let file = name(k, "dxf");
                    let x = crate::dxf::write_dxf(drawing, version, file_stem_of(&file));
                    said.add(&x);
                    for (image, bytes) in &x.images {
                        put(image.clone(), bytes, &mut run)?;
                    }
                    put(file, x.text.as_bytes(), &mut run)?;
                }
                written.warnings.extend(said.warnings());
                if o.plan {
                    let plan = crate::plan_model(d, o);
                    let file = format!("{route}-plan-model.dxf");
                    let x = crate::dxf::write_dxf(&plan, version, file_stem_of(&file));
                    put(file, x.text.as_bytes(), &mut run)?;
                }
                let profile = crate::profile_model(d, o);
                let file = format!("{route}-profile-model.dxf");
                let x = crate::dxf::write_dxf(&profile, version, file_stem_of(&file));
                put(file, x.text.as_bytes(), &mut run)?;
            }
            Format::Pdf => {
                let pages: Vec<&crate::model::Drawing> = drawings.iter().collect();
                let title = format!("Route {} {}", d.route, d.name);
                put(
                    format!("{stem}.pdf"),
                    &crate::pdf::write(&pages, title.trim()),
                    &mut run,
                )?;
            }
            Format::Png => {
                for (k, drawing) in drawings.iter().enumerate() {
                    let (png, dpi) = crate::png::render(drawing, e.dpi)?;
                    if dpi < e.dpi - 0.5 {
                        png_dpi = Some(png_dpi.map_or(dpi, |p: f64| p.min(dpi)));
                    }
                    put(name(k, "png"), &png, &mut run)?;
                }
            }
            Format::Csv => put(
                format!("{route}-profile.csv"),
                crate::profile_csv(d, o).as_bytes(),
                &mut run,
            )?,
            Format::Xml => put(
                format!("{route}-profile.xml"),
                crate::profile_xml(d, o).as_bytes(),
                &mut run,
            )?,
        }
    }
    if let Some(dpi) = png_dpi {
        written.warnings.push(format!(
            "PNG drawn at {dpi:.0} dpi instead of {:.0} (at most {:.0} million pixels per image)",
            e.dpi,
            crate::png::MAX_PIXELS / 1e6
        ));
    }
    if e.keep_pages && paged {
        written.pages = drawings;
    }
    Ok(written)
}

/// `file` without its extension.
fn file_stem_of(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// What the DXF files of an export left out (R12), file by file.
#[derive(Default)]
struct DxfLeftOut {
    /// Files without the tables' white ground.
    fills: usize,
    /// PNG/JPEG logos left out.
    logos: usize,
    /// Files without the orthophoto.
    photos: usize,
}

impl DxfLeftOut {
    fn add(&mut self, x: &crate::dxf::Dxf) {
        self.fills += usize::from(x.fills_left_out > 0);
        self.logos += x.logos_left_out;
        self.photos += usize::from(x.photos_left_out > 0);
    }

    /// The export's warnings about them (none: nothing left out).
    fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.fills > 0 {
            out.push(format!(
                "DXF: the white ground of tables and detail insets left out of {} sheet(s) \
                 (R12 cannot fill: the plan or profile under them shows through there; DXF \
                 R2010, the SVG, PDF and PNG hold it)",
                self.fills
            ));
        }
        if self.logos > 0 {
            out.push(format!(
                "DXF: {} PNG/JPEG logo image(s) left out of the sheets (R12 has no images; SVG \
                 logos are written as outlines; DXF R2010 holds them)",
                self.logos
            ));
        }
        if self.photos > 0 {
            out.push(format!(
                "DXF: the orthophoto under the plan left out of {} sheet(s) (R12 has no images; \
                 DXF R2010, the SVG, PDF and PNG hold it)",
                self.photos
            ));
        }
        out
    }
}

/// Writes the sheets of one of the other plans (the phase plan, the route
/// and situation plans: [`crate::plans`]) into `dir` as `stem`-NN.svg /
/// .dxf / .png and one `stem`.pdf, the formats of `e` that hold sheets
/// (CSV and XML are the profile's: not written); [`Export::suffix`] after
/// `stem`, the sheets' drawings kept when [`Export::keep_pages`] asks.
pub fn write_plan(
    sheets: Vec<crate::Sheet>,
    e: &Export,
    stem: &str,
    title: &str,
    dir: &Path,
    budget: &Budget,
) -> Result<Written, String> {
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let mut run = budget.start();
    let mut written = Written {
        sheets: sheets.len(),
        ..Written::default()
    };
    for s in &sheets {
        for w in &s.warnings {
            written.warnings.push(format!("sheet {}: {w}", s.number));
        }
    }
    let stem = format!("{}{}", file_stem(stem), file_stem_part(&e.suffix));
    let mut put = |file: String, bytes: &[u8], run: &mut ohl_core::budget::Run| {
        run.step().map_err(|s| format!("export {s}"))?;
        let path = dir.join(file);
        std::fs::write(&path, bytes).map_err(|err| format!("{}: {err}", path.display()))?;
        written.files.push(path);
        Ok::<(), String>(())
    };
    let mut formats = e.formats.clone();
    formats.sort();
    formats.dedup();
    for format in formats {
        match format {
            Format::Svg => {
                for s in &sheets {
                    let name = format!("{stem}-{:02}.svg", s.number);
                    put(name, s.drawing.svg().as_bytes(), &mut run)?;
                }
            }
            Format::Dxf => {
                let version = e.dxf.unwrap_or_default();
                let mut said = DxfLeftOut::default();
                for s in &sheets {
                    let name = format!("{stem}-{:02}.dxf", s.number);
                    let x = crate::dxf::write_dxf(&s.drawing, version, file_stem_of(&name));
                    said.add(&x);
                    for (image, bytes) in &x.images {
                        put(image.clone(), bytes, &mut run)?;
                    }
                    put(name, x.text.as_bytes(), &mut run)?;
                }
                written.warnings.extend(said.warnings());
            }
            Format::Pdf => {
                let pages: Vec<&crate::model::Drawing> =
                    sheets.iter().map(|s| &s.drawing).collect();
                put(
                    format!("{stem}.pdf"),
                    &crate::pdf::write(&pages, title),
                    &mut run,
                )?;
            }
            Format::Png => {
                for s in &sheets {
                    let (png, _) = crate::png::render(&s.drawing, e.dpi)?;
                    put(format!("{stem}-{:02}.png", s.number), &png, &mut run)?;
                }
            }
            Format::Csv | Format::Xml => {}
        }
    }
    if e.keep_pages {
        written.pages = sheets.into_iter().map(|s| s.drawing).collect();
    }
    Ok(written)
}

/// Writes `pages` (a plan set's drawings, in order) into `dir` as one PDF,
/// `name`.pdf, titled `name`; its path.
pub fn write_one_pdf(
    pages: &[crate::model::Drawing],
    name: &str,
    dir: &Path,
) -> Result<PathBuf, String> {
    if pages.is_empty() {
        return Err("no sheets to put into one PDF".into());
    }
    std::fs::create_dir_all(dir).map_err(|err| format!("{}: {err}", dir.display()))?;
    let refs: Vec<&crate::model::Drawing> = pages.iter().collect();
    let path = dir.join(format!("{}.pdf", file_stem(name)));
    std::fs::write(&path, crate::pdf::write(&refs, name.trim()))
        .map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Drawing;
    use crate::page_format;
    use crate::tests::main_route;

    #[test]
    fn every_format_is_written() {
        let o = Options {
            vertical_scale: 500.0,
            clearance: Some(7.0),
            stations: Some([100.0, 1000.0]),
            ..Options::default()
        };
        let d = main_route(&o);
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-drawing-export-{}", std::process::id())),
        );
        let e = Export {
            formats: Format::ALL.to_vec(),
            page: page_format("A3"),
            dpi: 50.0,
            ..Default::default()
        };
        let w = write_route(&d, &o, &e, &dir, &Budget::new().max_iterations(100)).unwrap();
        let names: Vec<String> = w
            .files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        // 100–1000 on A3 (772 m per sheet): split at T3 (0+640).
        assert_eq!(w.sheets, 2, "{names:?}");
        for n in [
            "main-sheet-01.svg",
            "main-sheet-02.dxf",
            "main-plan-model.dxf",
            "main-profile-model.dxf",
            "main.pdf",
            "main-sheet-02.png",
            "main-profile.csv",
            "main-profile.xml",
        ] {
            assert!(names.iter().any(|x| x == n), "{n} not in {names:?}");
        }
        for p in &w.files {
            assert!(std::fs::metadata(p).unwrap().len() > 100, "{}", p.display());
        }
        // The exit clause: a budget of 3 files stops the export.
        let stopped = write_route(&d, &o, &e, &dir, &Budget::new().max_iterations(3));
        assert!(stopped.unwrap_err().contains("limit of 3 iterations"));
        // The profile alone, one continuous drawing.
        let profile = Options { plan: false, ..o };
        let e = Export {
            formats: vec![Format::Svg, Format::Dxf],
            page: None,
            dpi: 50.0,
            ..Default::default()
        };
        let w = write_route(&d, &profile, &e, &dir, &Budget::new()).unwrap();
        let names: Vec<_> = w.files.iter().map(|p| p.file_name().unwrap()).collect();
        assert_eq!(
            names,
            [
                "main-profile.svg",
                "main-profile.dxf",
                "main-profile-model.dxf"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(file_stem("a/b c"), "a_b_c");
        assert_eq!(Format::parse("PDF"), Some(Format::Pdf));
    }

    /// The DXF version (O26 item 6): R12 by default, the template's
    /// `[dxf] version`, the export's own over it; in R2010 the sheets and
    /// the model space, a PNG logo's image file written beside its sheet.
    #[test]
    fn dxf_versions_are_chosen() {
        use crate::dxf::DxfVersion;
        let mut d = Drawing::sheet(4.0, 2.0);
        d.items
            .push(crate::model::Item::Fill(crate::model::Fill::rect(
                crate::model::Layer::Logo,
                [0.0, 0.0, 4.0, 2.0],
                crate::model::Color(0, 90, 160),
            )));
        let (png, _) = crate::png::render(&d, 25.4).unwrap();
        let o = Options {
            vertical_scale: 500.0,
            stations: Some([100.0, 1000.0]),
            logos: vec![crate::Logo {
                href: format!("data:image/png;base64,{}", crate::base64(&png)),
                width: 30.0,
            }],
            ..Options::default()
        };
        let route = main_route(&o);
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-drawing-dxf-{}", std::process::id())),
        );
        let e = Export {
            formats: vec![Format::Dxf],
            page: page_format("A3"),
            ..Default::default()
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
        let w = write_route(&route, &o, &e, &dir, &Budget::new()).unwrap();
        assert!(read("main-sheet-01.dxf").contains("AC1009"));
        assert!(
            w.warnings
                .iter()
                .any(|x| x.contains("PNG/JPEG logo image(s) left out")),
            "{:?}",
            w.warnings
        );
        // The template's.
        let mut t = (*o.template).clone();
        t.dxf.version = DxfVersion::R2010;
        let newer = Options {
            template: std::sync::Arc::new(t),
            ..o.clone()
        };
        let w = write_route(&route, &newer, &e, &dir, &Budget::new()).unwrap();
        for f in [
            "main-sheet-01.dxf",
            "main-plan-model.dxf",
            "main-profile-model.dxf",
        ] {
            assert!(read(f).contains("AC1024"), "{f}");
        }
        assert!(
            w.warnings.iter().all(|x| !x.starts_with("DXF")),
            "{:?}",
            w.warnings
        );
        let image = dir.join("main-sheet-01-image-1.png");
        assert_eq!(std::fs::read(&image).unwrap(), png);
        assert!(w.files.contains(&image));
        assert!(read("main-sheet-01.dxf").contains("main-sheet-01-image-1.png"));
        // The export's own over the template's.
        let older = Export {
            dxf: Some(DxfVersion::R12),
            ..e.clone()
        };
        write_route(&route, &newer, &older, &dir, &Budget::new()).unwrap();
        assert!(read("main-sheet-01.dxf").contains("AC1009"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A plan set's one PDF (decided 2026-10-25): the pages of two drawings
    /// kept (the sheets, a set's second phase plan named apart) and
    /// written in order into one file; a continuous drawing keeps none.
    #[test]
    fn one_pdf_holds_the_pages_of_two_drawings() {
        let o = Options {
            vertical_scale: 500.0,
            stations: Some([100.0, 1000.0]),
            ..Options::default()
        };
        let d = main_route(&o);
        let dir = crate::temp_dirs::removed_at_end(
            std::env::temp_dir().join(format!("ohl-drawing-one-pdf-{}", std::process::id())),
        );
        let a3 = page_format("A3").unwrap();
        let e = Export {
            formats: vec![Format::Svg],
            page: Some(a3.clone()),
            keep_pages: true,
            ..Default::default()
        };
        let sheets = write_route(&d, &o, &e, &dir, &Budget::new()).unwrap();
        assert_eq!(sheets.pages.len(), 2);
        let second = Export {
            suffix: "-2".into(),
            ..e.clone()
        };
        let plan = crate::plans::phase_plan(&d, &o, &a3);
        let phase =
            write_plan(plan, &second, "main-phase-plan", "t", &dir, &Budget::new()).unwrap();
        assert!(!phase.pages.is_empty());
        assert!(
            phase.files[0].ends_with("main-phase-plan-2-01.svg"),
            "{:?}",
            phase.files
        );
        let pages: Vec<_> = sheets.pages.into_iter().chain(phase.pages).collect();
        let path = write_one_pdf(&pages, "Plan set", &dir).unwrap();
        assert!(path.ends_with("Plan_set.pdf"));
        let read = crate::pdf::read_back(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(read.len(), pages.len());
        // Not kept unless asked, nor for one continuous drawing.
        let off = Export {
            keep_pages: false,
            ..e.clone()
        };
        assert!(
            write_route(&d, &o, &off, &dir, &Budget::new())
                .unwrap()
                .pages
                .is_empty()
        );
        let continuous = Export { page: None, ..e };
        assert!(
            write_route(&d, &o, &continuous, &dir, &Budget::new())
                .unwrap()
                .pages
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
