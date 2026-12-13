// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! ASCII DXF of a [`Drawing`], in one of two versions ([`DxfVersion`]):
//!
//! - **R12** (`AC1009`, the default): LINE, POLYLINE, TEXT and CIRCLE
//!   entities on the drawing's layers, a LAYER table with colours, a line
//!   type per dash pattern. R12 opens in every CAD program (and imports
//!   into DWG-based ones); it has no line weights, true colours, fills or
//!   images, so pens become the nearest AutoCAD colour index (ACI), SVG
//!   logos are written as their outlines (layer `OHL_TITLE_IMAGE`), and
//!   PNG/JPEG logos, the plan's orthophoto and filled areas (the tables'
//!   white ground) are left out — counted in [`Dxf`], said in the file's
//!   comments and the export's warnings.
//! - **R2010** (`AC1024`): the same entities as LINE, LWPOLYLINE, TEXT and
//!   CIRCLE with **line weights** (group 370, the pen's width to the
//!   nearest standard weight), **true colours** (group 420, beside the
//!   nearest ACI; black and dark greys stay ACI 7, black on paper and
//!   white on a dark screen), **filled areas** and filled circles as solid
//!   HATCH, bold texts in a style of their own, and PNG/JPEG logos and the
//!   orthophoto as **IMAGE** entities whose image files are written beside
//!   the DXF ([`Dxf::images`]: referred to by file name, so they are kept
//!   in the DXF's folder). Text is UTF-8 (R2007 and later), so every
//!   character is kept. The file holds what DXF R2000 and later readers
//!   require: handles and owners, the nine symbol tables, the model and
//!   paper space blocks and layouts, the root dictionary with its groups,
//!   layouts, plot style names and images. R2010 because it is the last
//!   change of the DXF structure most CAD programs read (2013 and 2018 add
//!   nothing a drawing here needs) and it is written here as R12 is, with
//!   no library. Written to the DXF reference; not opened in a CAD program
//!   here (none can be run on the machine that builds it): the tests read
//!   it back with the project's own DXF reader and check its structure.
//!
//! A sheet is written in mm (y up from the sheet's bottom left corner);
//! model space in metres as it is. What a clip region hides is cut away
//! (DXF entities have no clipping): polylines and filled areas at its
//! edges, texts and circles whose point lies outside, images by their
//! own clip boundary (R2010).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::model::{
    Anchor, Color, Drawing, Image, Item, Layer, Space, clip_polygon, clip_polyline, inside,
};

/// The DXF version written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub enum DxfVersion {
    /// AutoCAD R12 (`AC1009`): read everywhere; no line weights, true
    /// colours, fills or images.
    #[default]
    R12,
    /// AutoCAD 2010 (`AC1024`): line weights, true colours, fills, images
    /// beside the file, UTF-8 text.
    R2010,
}

impl DxfVersion {
    /// Every version.
    pub const ALL: [Self; 2] = [Self::R12, Self::R2010];

    /// Its name: `R12`, `R2010`.
    pub fn name(self) -> &'static str {
        match self {
            Self::R12 => "R12",
            Self::R2010 => "R2010",
        }
    }

    /// Its `$ACADVER`.
    pub fn acadver(self) -> &'static str {
        match self {
            Self::R12 => "AC1009",
            Self::R2010 => "AC1024",
        }
    }

    /// What it holds, in a few words.
    pub fn description(self) -> &'static str {
        match self {
            Self::R12 => {
                "R12: opens in every CAD program; no line weights, true colours, fills or images"
            }
            Self::R2010 => {
                "R2010: line weights, true colours, the tables' white ground, logos and the \
                 orthophoto as images written beside the file"
            }
        }
    }

    /// The version named `text`: `R12`, `12`, `AC1009`, `R2010`, `2010`,
    /// `AC1024` (any case).
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim().to_ascii_uppercase();
        let t = t.strip_prefix('R').unwrap_or(&t);
        match t {
            "12" | "AC1009" => Some(Self::R12),
            "2010" | "AC1024" => Some(Self::R2010),
            _ => None,
        }
    }
}

impl std::fmt::Display for DxfVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl<'de> serde::Deserialize<'de> for DxfVersion {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse(&text).ok_or_else(|| {
            serde::de::Error::custom(format!("DXF version \"{text}\": R12 or R2010"))
        })
    }
}

/// A DXF file made from a drawing, with what it refers to and what it
/// could not hold.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dxf {
    /// The file's text.
    pub text: String,
    /// The image files it refers to (R2010), to write beside it: file
    /// name, bytes.
    pub images: Vec<(String, Vec<u8>)>,
    /// PNG/JPEG logos left out (R12).
    pub logos_left_out: usize,
    /// Orthophotos left out (R12).
    pub photos_left_out: usize,
    /// Filled areas left out (R12): the tables' white ground.
    pub fills_left_out: usize,
}

/// The AutoCAD colour index (ACI 1–255) nearest to `c`; black, white and
/// dark greys are 7 (black on white paper, white on a dark screen).
pub fn aci(c: Color) -> u8 {
    let (r, g, b) = (f64::from(c.0), f64::from(c.1), f64::from(c.2));
    let grey = (r - g).abs() < 24.0 && (g - b).abs() < 24.0 && (r - b).abs() < 24.0;
    if grey && (r + g + b) / 3.0 < 96.0 || r + g + b > 3.0 * 245.0 {
        return 7;
    }
    (1..=255u8)
        .filter(|&i| i != 7)
        .min_by(|&i, &j| {
            let d = |k: u8| {
                let [x, y, z] = aci_rgb(k);
                (f64::from(x) - r).powi(2) + (f64::from(y) - g).powi(2) + (f64::from(z) - b).powi(2)
            };
            d(i).total_cmp(&d(j))
        })
        .unwrap_or(7)
}

/// The RGB colour of ACI `i` (approximate: the standard 24 hues × 5 shades
/// × 2 saturations, and greys).
pub fn aci_rgb(i: u8) -> [u8; 3] {
    match i {
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        0 | 7 => [255, 255, 255],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        10..=249 => {
            let hue = f64::from((i - 10) / 10) * 15.0;
            let shade = (i - 10) % 10;
            let value = [1.0, 0.65, 0.5, 0.3, 0.15][usize::from(shade / 2)];
            let saturation = if shade.is_multiple_of(2) { 1.0 } else { 0.5 };
            hsv(hue, saturation, value)
        }
        _ => {
            let v = [51, 80, 105, 130, 190, 255][usize::from(i - 250)];
            [v, v, v]
        }
    }
}

fn hsv(h: f64, s: f64, v: f64) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let byte = |t: f64| ((t + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [byte(r), byte(g), byte(b)]
}

/// The colour groups of `c` in R2010: the ACI and the true colour (none
/// for black and dark greys, which stay ACI 7 to show on a dark screen;
/// white is ACI 255 with its true colour, so that it stays white).
pub fn true_color(c: Color) -> (u8, Option<u32>) {
    let rgb = (u32::from(c.0) << 16) | (u32::from(c.1) << 8) | u32::from(c.2);
    match aci(c) {
        7 if u32::from(c.0) + u32::from(c.1) + u32::from(c.2) > 3 * 245 => (255, Some(rgb)),
        7 => (7, None),
        i => (i, Some(rgb)),
    }
}

/// The standard line weights of DXF (group 370), in 1/100 mm.
pub const LINE_WEIGHTS: [i32; 24] = [
    0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200,
    211,
];

/// The standard line weight nearest to a pen of `width` mm, in 1/100 mm
/// (the readers take only these).
pub fn line_weight(width: f64) -> i32 {
    let w = (width * 100.0).max(0.0);
    LINE_WEIGHTS
        .into_iter()
        .min_by(|a, b| {
            (f64::from(*a) - w)
                .abs()
                .total_cmp(&(f64::from(*b) - w).abs())
        })
        .unwrap_or(25)
}

/// DXF text in R12's own codes (the file's code page is ANSI_1252):
/// ASCII as is (`%` as `%%%`), `°` `±` `⌀` as `%%d` `%%p` `%%c`, other
/// Windows-1252 characters as `%%nnn` (their code, three digits), others
/// `?`. (R12 knows no `\U+XXXX`.)
pub(crate) fn dxf_text(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        match c {
            '%' => out.push_str("%%%"),
            ' '..='~' => out.push(c),
            '\n' | '\r' | '\t' => out.push(' '),
            '°' => out.push_str("%%d"),
            '±' => out.push_str("%%p"),
            '⌀' => out.push_str("%%c"),
            c => match crate::pdf::win_ansi(c) {
                b'?' => out.push('?'),
                b => {
                    let _ = write!(out, "%%{b:03}");
                }
            },
        }
    }
    out
}

/// DXF text in R2010 (UTF-8): every character as it is, but `%` as `%%%`
/// and `^` as `^ ` (the codes of TEXT), line breaks and other control
/// characters as spaces.
pub(crate) fn dxf_text_utf8(t: &str) -> String {
    let mut out = String::new();
    for c in t.chars() {
        match c {
            '%' => out.push_str("%%%"),
            '^' => out.push_str("^ "),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

struct Writer {
    out: String,
}

impl Writer {
    fn pair(&mut self, code: i32, value: impl std::fmt::Display) {
        let _ = write!(self.out, "{code:>3}\n{value}\n");
    }
    fn num(&mut self, code: i32, v: f64) {
        let v = if v.abs() < 5e-5 { 0.0 } else { v };
        self.pair(code, format!("{v:.4}"));
    }
    fn point(&mut self, code: i32, p: [f64; 2]) {
        self.num(code, p[0]);
        self.num(code + 10, p[1]);
        self.num(code + 20, 0.0);
    }
}

/// Handles of an R2010 file, given out in order (upper-case hex).
struct Handles(u32);

impl Handles {
    fn next(&mut self) -> String {
        self.0 += 1;
        format!("{:X}", self.0)
    }
}

/// What an R2010 entity carries besides its geometry.
struct Look<'a> {
    layer: &'a str,
    ltype: Option<&'a str>,
    color: Color,
    weight: Option<i32>,
}

/// An image entity's object: its handle, its reactor's, the image's
/// handle, the file and its size in pixels.
struct ImageDef {
    def: String,
    reactor: String,
    image: String,
    file: String,
    pixels: [u32; 2],
}

/// The R2010 parts of the writer: handles, the model space's block
/// record (every entity's owner), the image objects to write.
struct Newer {
    handles: Handles,
    model: String,
    defs: Vec<ImageDef>,
}

impl Newer {
    /// An entity's common groups.
    fn head(&mut self, e: &mut Writer, kind: &str, look: &Look) -> String {
        let h = self.handles.next();
        e.pair(0, kind);
        e.pair(5, &h);
        e.pair(330, &self.model);
        e.pair(100, "AcDbEntity");
        e.pair(8, look.layer);
        if let Some(l) = look.ltype {
            e.pair(6, l);
        }
        let (i, rgb) = true_color(look.color);
        e.pair(62, i);
        if let Some(rgb) = rgb {
            e.pair(420, rgb);
        }
        if let Some(w) = look.weight {
            e.pair(370, w);
        }
        h
    }

    /// A solid HATCH over polygon `pts` (DXF coordinates).
    fn fill(&mut self, e: &mut Writer, layer: &str, color: Color, pts: &[[f64; 2]]) {
        let look = Look {
            layer,
            ltype: None,
            color,
            weight: None,
        };
        self.head(e, "HATCH", &look);
        hatch_start(e);
        e.pair(92, 3); // external, polyline
        e.pair(72, 0); // no bulges
        e.pair(73, 1); // closed
        e.pair(93, pts.len());
        for q in pts {
            e.num(10, q[0]);
            e.num(20, q[1]);
        }
        e.pair(97, 0);
        hatch_end(e);
    }

    /// A solid HATCH over the circle at `c` of radius `r`.
    fn disc(&mut self, e: &mut Writer, layer: &str, color: Color, c: [f64; 2], r: f64) {
        let look = Look {
            layer,
            ltype: None,
            color,
            weight: None,
        };
        self.head(e, "HATCH", &look);
        hatch_start(e);
        e.pair(92, 1); // external, edges
        e.pair(93, 1);
        e.pair(72, 2); // a circular arc
        e.num(10, c[0]);
        e.num(20, c[1]);
        e.num(40, r);
        e.num(50, 0.0);
        e.num(51, 360.0);
        e.pair(73, 1);
        e.pair(97, 0);
        hatch_end(e);
    }
}

fn hatch_start(e: &mut Writer) {
    e.pair(100, "AcDbHatch");
    e.point(10, [0.0, 0.0]);
    e.num(210, 0.0);
    e.num(220, 0.0);
    e.num(230, 1.0);
    e.pair(2, "SOLID");
    e.pair(70, 1);
    e.pair(71, 0);
    e.pair(91, 1);
}

fn hatch_end(e: &mut Writer) {
    e.pair(75, 0);
    e.pair(76, 1);
    e.pair(98, 0);
}

/// The width and height in pixels of PNG or JPEG `bytes` (none: neither,
/// or broken).
pub(crate) fn image_size(bytes: &[u8]) -> Option<[u32; 2]> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..16) == Some(b"IHDR") {
        let be = |k: usize| Some(u32::from_be_bytes(bytes.get(k..k + 4)?.try_into().ok()?));
        return Some([be(16)?, be(20)?]).filter(|s| s[0] > 0 && s[1] > 0);
    }
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    // JPEG: the markers up to a start of frame (SOF0–SOF15 but DHT, JPG,
    // DAC), which holds the height, then the width.
    let mut k = 2;
    while k + 4 <= bytes.len() {
        if bytes[k] != 0xff {
            return None;
        }
        let marker = bytes[k + 1];
        if marker == 0xff {
            k += 1;
            continue;
        }
        let len = usize::from(u16::from_be_bytes([bytes[k + 2], bytes[k + 3]]));
        if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            let s = bytes.get(k + 5..k + 9)?;
            let (h, w) = (
                u32::from(u16::from_be_bytes([s[0], s[1]])),
                u32::from(u16::from_be_bytes([s[2], s[3]])),
            );
            return (w > 0 && h > 0).then_some([w, h]);
        }
        k += 2 + len;
    }
    None
}

/// A raster image's bytes, file extension and size from its data URI
/// (PNG or JPEG; none: another kind, or broken).
fn raster(href: &str) -> Option<(Vec<u8>, &'static str, [u32; 2])> {
    let (ext, data) = match href.strip_prefix("data:image/png;base64,") {
        Some(d) => ("png", d),
        None => ("jpg", href.strip_prefix("data:image/jpeg;base64,")?),
    };
    let bytes = crate::unbase64(data)?;
    let size = image_size(&bytes)?;
    Some((bytes, ext, size))
}

/// The drawing as R12 ASCII DXF.
pub fn write(d: &Drawing) -> String {
    write_dxf(d, DxfVersion::R12, "").text
}

/// The drawing as R12 ASCII DXF, and how many raster images (PNG, JPEG)
/// were left out (R12 has no images; SVG images are written as their
/// outlines).
pub fn write_counted(d: &Drawing) -> (String, usize) {
    let x = write_dxf(d, DxfVersion::R12, "");
    (x.text, x.logos_left_out)
}

/// The drawing as ASCII DXF of `version`; `stem` names the image files an
/// R2010 file refers to (`stem-image-1.png` …, written beside it by the
/// caller from [`Dxf::images`]).
///
/// Expected cost: linear in the drawing's items (a few ms per sheet); an
/// R2010 file with images also decodes each image's header and holds its
/// bytes.
pub fn write_dxf(d: &Drawing, version: DxfVersion, stem: &str) -> Dxf {
    let newer = version == DxfVersion::R2010;
    let sheet = d.space == Space::Sheet;
    let to_dxf = |p: [f64; 2]| if sheet { [p[0], d.height - p[1]] } else { p };
    let mut x = Dxf::default();
    // R2010: the handles of what the entities and tables refer to, first.
    let mut handles = Handles(0x1f);
    let model_br = handles.next();
    let paper_br = handles.next();
    let layout_model = handles.next();
    let layout_paper = handles.next();
    let mut nw = Newer {
        handles,
        model: model_br.clone(),
        defs: Vec::new(),
    };
    // Line types: one per dash pattern, in order of first use.
    let mut dashes: Vec<Vec<f64>> = Vec::new();
    let mut pen_dash = |dash: &Option<Vec<f64>>| -> String {
        match dash {
            None => "CONTINUOUS".to_owned(),
            Some(pattern) => {
                let k = dashes.iter().position(|p| p == pattern).unwrap_or_else(|| {
                    dashes.push(pattern.clone());
                    dashes.len() - 1
                });
                format!("OHL_DASH{}", k + 1)
            }
        }
    };
    // Entities first (they name the line types used).
    let mut e = Writer { out: String::new() };
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    let mut see = |p: [f64; 2]| {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    };
    let background = d.flat().iter().any(|(i, _)| match i {
        Item::Path(p) => p.layer == Layer::BackgroundDrawings,
        Item::Text(t) => t.layer == Layer::BackgroundDrawings,
        Item::Circle(c) => c.layer == Layer::BackgroundDrawings,
        _ => false,
    });
    let photo_drawn = d.flat().iter().any(|(i, _)| {
        matches!(i, Item::Image(img) if img.pixels.is_some() && img.layer == Layer::BackgroundPhoto)
    });
    for (item, clip) in d.flat() {
        match item {
            Item::Path(p) => {
                let runs = match clip {
                    Some(r) => clip_polyline(
                        &if p.closed {
                            let mut q = p.points.clone();
                            q.extend(p.points.first().copied());
                            q
                        } else {
                            p.points.clone()
                        },
                        r,
                    ),
                    None => vec![p.points.clone()],
                };
                let closed = p.closed && clip.is_none();
                let ltype = pen_dash(&p.pen.dash);
                for run in runs.into_iter().filter(|r| r.len() >= 2) {
                    let pts: Vec<[f64; 2]> = run.into_iter().map(to_dxf).collect();
                    pts.iter().for_each(|q| see(*q));
                    if newer {
                        let look = Look {
                            layer: p.layer.name(),
                            ltype: Some(ltype.as_str()),
                            color: p.pen.color,
                            weight: Some(line_weight(p.pen.width)),
                        };
                        if pts.len() == 2 && !closed {
                            nw.head(&mut e, "LINE", &look);
                            e.pair(100, "AcDbLine");
                            e.point(10, pts[0]);
                            e.point(11, pts[1]);
                        } else {
                            nw.head(&mut e, "LWPOLYLINE", &look);
                            e.pair(100, "AcDbPolyline");
                            e.pair(90, pts.len());
                            e.pair(70, i32::from(closed));
                            e.num(43, 0.0);
                            for q in pts {
                                e.num(10, q[0]);
                                e.num(20, q[1]);
                            }
                        }
                    } else if pts.len() == 2 && !closed {
                        e.pair(0, "LINE");
                        e.pair(8, p.layer.name());
                        e.pair(6, &ltype);
                        e.pair(62, aci(p.pen.color));
                        e.point(10, pts[0]);
                        e.point(11, pts[1]);
                    } else {
                        e.pair(0, "POLYLINE");
                        e.pair(8, p.layer.name());
                        e.pair(6, &ltype);
                        e.pair(62, aci(p.pen.color));
                        e.pair(66, 1);
                        e.point(10, [0.0, 0.0]);
                        e.pair(70, i32::from(closed));
                        for q in pts {
                            e.pair(0, "VERTEX");
                            e.pair(8, p.layer.name());
                            e.point(10, q);
                        }
                        e.pair(0, "SEQEND");
                        e.pair(8, p.layer.name());
                    }
                }
            }
            Item::Text(t) => {
                if clip.is_some_and(|r| !inside(t.at, r)) || t.text.trim().is_empty() {
                    continue;
                }
                let at = to_dxf(t.at);
                see(at);
                let justify = match t.anchor {
                    Anchor::Start => 0,
                    Anchor::Middle => 1,
                    Anchor::End => 2,
                };
                if newer {
                    let look = Look {
                        layer: t.layer.name(),
                        ltype: None,
                        color: t.color,
                        weight: None,
                    };
                    nw.head(&mut e, "TEXT", &look);
                    e.pair(100, "AcDbText");
                    e.point(10, at);
                    e.num(40, t.size * 0.7);
                    e.pair(1, dxf_text_utf8(&t.text));
                    e.pair(7, if t.bold { "OHL_BOLD" } else { "Standard" });
                    if justify != 0 {
                        e.pair(72, justify);
                        e.point(11, at);
                    }
                    e.pair(100, "AcDbText");
                    e.pair(73, 0);
                    continue;
                }
                e.pair(0, "TEXT");
                e.pair(8, t.layer.name());
                e.pair(62, aci(t.color));
                e.point(10, at);
                e.num(40, t.size * 0.7);
                e.pair(1, dxf_text(&t.text));
                if justify != 0 {
                    e.pair(72, justify);
                    e.point(11, at);
                }
            }
            Item::Circle(c) => {
                if clip.is_some_and(|r| !inside(c.centre, r)) {
                    continue;
                }
                let at = to_dxf(c.centre);
                see(at);
                let color = c
                    .stroke
                    .as_ref()
                    .map(|p| p.color)
                    .or(c.fill)
                    .unwrap_or(Color::BLACK);
                if newer {
                    if let Some(fill) = c.fill {
                        nw.disc(&mut e, c.layer.name(), fill, at, c.radius);
                    }
                    // The outline also of a disc without one (in the
                    // fill's colour, the thinnest weight), as R12 writes
                    // it: a reader that skips hatches still has the dot.
                    let (outline, weight) = match &c.stroke {
                        Some(pen) => (Some(pen.color), line_weight(pen.width)),
                        None => (c.fill, LINE_WEIGHTS[0]),
                    };
                    if let Some(outline) = outline {
                        let look = Look {
                            layer: c.layer.name(),
                            ltype: None,
                            color: outline,
                            weight: Some(weight),
                        };
                        nw.head(&mut e, "CIRCLE", &look);
                        e.pair(100, "AcDbCircle");
                        e.point(10, at);
                        e.num(40, c.radius);
                    }
                    continue;
                }
                e.pair(0, "CIRCLE");
                e.pair(8, c.layer.name());
                e.pair(62, aci(color));
                e.point(10, at);
                e.num(40, c.radius);
            }
            Item::Fill(f) => {
                let pts = match clip {
                    Some(r) => clip_polygon(&f.points, r),
                    None => f.points.clone(),
                };
                if pts.len() < 3 {
                    continue;
                }
                if !newer {
                    x.fills_left_out += 1;
                    continue;
                }
                let pts: Vec<[f64; 2]> = pts.into_iter().map(to_dxf).collect();
                pts.iter().for_each(|q| see(*q));
                nw.fill(&mut e, f.layer.name(), f.color, &pts);
            }
            Item::Image(img) => {
                let photo = img.pixels.is_some();
                if newer && let Some((bytes, ext, pixels)) = raster(&img.href) {
                    let file = format!("{}-image-{}.{ext}", stem_or(stem), nw.defs.len() + 1);
                    let placed = image_entity(&mut e, &mut nw, d, img, pixels, clip, &file);
                    if let Some(corners) = placed {
                        corners.iter().for_each(|q| see(*q));
                        x.images.push((file, bytes));
                    }
                    continue;
                }
                if photo {
                    // A photo (the plan's orthophoto) in R12: no images.
                    x.photos_left_out += 1;
                    continue;
                }
                match crate::outline::svg_outlines(&img.href, img.at, img.width, img.height) {
                    Some(lines) => {
                        for (pts, closed, color) in lines {
                            let pts: Vec<[f64; 2]> = pts.into_iter().map(to_dxf).collect();
                            pts.iter().for_each(|q| see(*q));
                            if newer {
                                let look = Look {
                                    layer: Layer::TitleImage.name(),
                                    ltype: Some("CONTINUOUS"),
                                    color,
                                    weight: None,
                                };
                                nw.head(&mut e, "LWPOLYLINE", &look);
                                e.pair(100, "AcDbPolyline");
                                e.pair(90, pts.len());
                                e.pair(70, i32::from(closed));
                                e.num(43, 0.0);
                                for q in pts {
                                    e.num(10, q[0]);
                                    e.num(20, q[1]);
                                }
                                continue;
                            }
                            e.pair(0, "POLYLINE");
                            e.pair(8, Layer::TitleImage.name());
                            e.pair(6, "CONTINUOUS");
                            e.pair(62, aci(color));
                            e.pair(66, 1);
                            e.point(10, [0.0, 0.0]);
                            e.pair(70, i32::from(closed));
                            for q in pts {
                                e.pair(0, "VERTEX");
                                e.pair(8, Layer::TitleImage.name());
                                e.point(10, q);
                            }
                            e.pair(0, "SEQEND");
                            e.pair(8, Layer::TitleImage.name());
                        }
                    }
                    None => x.logos_left_out += 1,
                }
            }
            Item::Clip(_) => {}
        }
    }
    if sheet {
        see([0.0, 0.0]);
        see([d.width, d.height]);
    }
    if !lo[0].is_finite() {
        (lo, hi) = ([0.0; 2], [0.0; 2]);
    }
    // The layers: the backgrounds' only when drawn (a drawing without them
    // stays as before); R12 never holds the photo.
    let layers: Vec<Layer> = Layer::ALL
        .into_iter()
        .filter(|l| match l {
            Layer::BackgroundPhoto => newer && photo_drawn,
            Layer::BackgroundDrawings => background,
            _ => true,
        })
        .collect();
    let extent = Extent {
        lo,
        hi,
        sheet,
        line_scale: d.line_scale,
    };
    x.text = if newer {
        let parts = Parts {
            model_br,
            paper_br,
            layout_model,
            layout_paper,
        };
        newer_file(&mut nw, &parts, &extent, &dashes, &layers, &e.out)
    } else {
        r12_file(&x, &extent, &dashes, &layers, &e.out)
    };
    x
}

/// `stem`, or `drawing` when empty.
fn stem_or(stem: &str) -> &str {
    if stem.trim().is_empty() {
        "drawing"
    } else {
        stem
    }
}

/// Writes an IMAGE entity of `img` (`pixels` across and down) referring to
/// `file`, cut to `clip` by its clip boundary, and keeps its objects; the
/// corners it covers (DXF coordinates), none when the clip hides it.
#[allow(clippy::too_many_arguments)]
fn image_entity(
    e: &mut Writer,
    nw: &mut Newer,
    d: &Drawing,
    img: &Image,
    pixels: [u32; 2],
    clip: Option<[f64; 4]>,
    file: &str,
) -> Option<[[f64; 2]; 2]> {
    let sheet = d.space == Space::Sheet;
    let [pw, ph] = [f64::from(pixels[0]), f64::from(pixels[1])];
    // The rectangle drawn: a photo fills its box; a logo keeps its
    // proportions at the box's left, centred up and down.
    let (w, h, left, top) = if img.pixels.is_some() {
        (img.width, img.height, img.at[0], img.at[1])
    } else {
        let k = (img.width / pw).min(img.height / ph);
        let (w, h) = (pw * k, ph * k);
        let down = if sheet { 1.0 } else { -1.0 };
        (w, h, img.at[0], img.at[1] + down * (img.height - h) / 2.0)
    };
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    // Its lower left corner in DXF coordinates.
    let base = if sheet {
        [left, d.height - (top + h)]
    } else {
        [left, top - h]
    };
    // The part a clip region (a sheet's) lets show, in pixels from the
    // top left corner.
    let mut boundary = None;
    if let Some(r) = clip.filter(|_| sheet) {
        let (x0, y0) = (r[0].max(left), r[1].max(top));
        let (x1, y1) = ((r[0] + r[2]).min(left + w), (r[1] + r[3]).min(top + h));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let whole =
            x0 <= left + 1e-9 && y0 <= top + 1e-9 && x1 >= left + w - 1e-9 && y1 >= top + h - 1e-9;
        if !whole {
            let px = |x: f64| (x - left) / w * pw - 0.5;
            let py = |y: f64| (y - top) / h * ph - 0.5;
            boundary = Some([[px(x0), py(y0)], [px(x1), py(y1)]]);
        }
    }
    let look = Look {
        layer: img.layer.name(),
        ltype: None,
        color: Color::BLACK,
        weight: None,
    };
    let image = nw.head(e, "IMAGE", &look);
    let def = nw.handles.next();
    let reactor = nw.handles.next();
    e.pair(100, "AcDbRasterImage");
    e.pair(90, 0);
    e.point(10, base);
    e.num(11, w / pw);
    e.num(21, 0.0);
    e.num(31, 0.0);
    e.num(12, 0.0);
    e.num(22, h / ph);
    e.num(32, 0.0);
    e.num(13, pw);
    e.num(23, ph);
    e.pair(340, &def);
    e.pair(70, if boundary.is_some() { 7 } else { 3 });
    e.pair(280, i32::from(boundary.is_some()));
    e.pair(281, 50);
    e.pair(282, 50);
    e.pair(283, 0);
    e.pair(360, &reactor);
    e.pair(71, 1);
    let corners = boundary.unwrap_or([[-0.5, -0.5], [pw - 0.5, ph - 0.5]]);
    e.pair(91, 2);
    for c in corners {
        e.num(14, c[0]);
        e.num(24, c[1]);
    }
    nw.defs.push(ImageDef {
        def,
        reactor,
        image,
        file: file.to_owned(),
        pixels,
    });
    Some([base, [base[0] + w, base[1] + h]])
}

/// The drawing's extent and units.
struct Extent {
    lo: [f64; 2],
    hi: [f64; 2],
    sheet: bool,
    line_scale: f64,
}

/// The extent's header variables (both versions).
fn header_extent(w: &mut Writer, x: &Extent) {
    w.pair(9, "$INSBASE");
    w.point(10, [0.0, 0.0]);
    w.pair(9, "$EXTMIN");
    w.point(10, x.lo);
    w.pair(9, "$EXTMAX");
    w.point(10, x.hi);
    w.pair(9, "$LIMMIN");
    w.num(10, x.lo[0]);
    w.num(20, x.lo[1]);
    w.pair(9, "$LIMMAX");
    w.num(10, x.hi[0]);
    w.num(20, x.hi[1]);
    w.pair(9, "$LTSCALE");
    w.num(40, x.line_scale);
    w.pair(9, "$MEASUREMENT");
    w.pair(70, 1);
    w.pair(9, "$INSUNITS");
    w.pair(70, if x.sheet { 4 } else { 6 });
}

/// A dash pattern's elements: pairs of on, off (an odd pattern repeats,
/// as in SVG).
fn dash_elements(pattern: &[f64]) -> Vec<f64> {
    let mut elements = pattern.to_vec();
    if !elements.len().is_multiple_of(2) {
        elements.extend(pattern.iter().copied());
    }
    elements
}

/// The whole R12 file around `entities`.
fn r12_file(
    x: &Dxf,
    extent: &Extent,
    dashes: &[Vec<f64>],
    layers: &[Layer],
    entities: &str,
) -> String {
    let mut w = Writer { out: String::new() };
    w.pair(999, "OpenOHL drawing (DXF R12)");
    if x.logos_left_out > 0 {
        w.pair(
            999,
            format!(
                "{} raster image(s) (logos) not written: R12 has no images",
                x.logos_left_out
            ),
        );
    }
    if x.photos_left_out > 0 {
        w.pair(
            999,
            format!(
                "{} orthophoto(s) of the plan not written: R12 has no images",
                x.photos_left_out
            ),
        );
    }
    if x.fills_left_out > 0 {
        w.pair(
            999,
            format!(
                "{} filled area(s) (the white ground of tables and detail insets) not written: \
                 R12 cannot fill",
                x.fills_left_out
            ),
        );
    }
    w.pair(0, "SECTION");
    w.pair(2, "HEADER");
    w.pair(9, "$ACADVER");
    w.pair(1, "AC1009");
    w.pair(9, "$DWGCODEPAGE");
    w.pair(3, "ANSI_1252");
    header_extent(&mut w, extent);
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "TABLES");
    w.pair(0, "TABLE");
    w.pair(2, "LTYPE");
    w.pair(70, dashes.len() + 1);
    w.pair(0, "LTYPE");
    w.pair(2, "CONTINUOUS");
    w.pair(70, 0);
    w.pair(3, "Solid line");
    w.pair(72, 65);
    w.pair(73, 0);
    w.num(40, 0.0);
    for (k, pattern) in dashes.iter().enumerate() {
        let elements = dash_elements(pattern);
        w.pair(0, "LTYPE");
        w.pair(2, format!("OHL_DASH{}", k + 1));
        w.pair(70, 0);
        let text: Vec<String> = pattern.iter().map(f64::to_string).collect();
        w.pair(3, format!("dashes {} mm", text.join(" ")));
        w.pair(72, 65);
        w.pair(73, elements.len());
        w.num(40, elements.iter().sum());
        for (j, v) in elements.iter().enumerate() {
            w.num(49, if j.is_multiple_of(2) { *v } else { -*v });
        }
    }
    w.pair(0, "ENDTAB");
    w.pair(0, "TABLE");
    w.pair(2, "LAYER");
    w.pair(70, layers.len() + 1);
    w.pair(0, "LAYER");
    w.pair(2, "0");
    w.pair(70, 0);
    w.pair(62, 7);
    w.pair(6, "CONTINUOUS");
    for layer in layers {
        w.pair(0, "LAYER");
        w.pair(2, layer.name());
        w.pair(70, 0);
        w.pair(62, aci(layer.color()));
        w.pair(6, "CONTINUOUS");
    }
    w.pair(0, "ENDTAB");
    w.pair(0, "TABLE");
    w.pair(2, "STYLE");
    w.pair(70, 1);
    w.pair(0, "STYLE");
    w.pair(2, "STANDARD");
    w.pair(70, 0);
    w.num(40, 0.0);
    w.num(41, 1.0);
    w.num(50, 0.0);
    w.pair(71, 0);
    w.num(42, 2.5);
    w.pair(3, "txt");
    w.pair(4, "");
    w.pair(0, "ENDTAB");
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "BLOCKS");
    w.pair(0, "ENDSEC");
    w.pair(0, "SECTION");
    w.pair(2, "ENTITIES");
    w.out.push_str(entities);
    w.pair(0, "ENDSEC");
    w.pair(0, "EOF");
    w.out
}

/// The handles of the model and paper space's block records and layouts.
struct Parts {
    model_br: String,
    paper_br: String,
    layout_model: String,
    layout_paper: String,
}

/// A symbol table's start; its handle.
fn table(w: &mut Writer, h: &mut Handles, name: &str, count: usize) -> String {
    let t = h.next();
    w.pair(0, "TABLE");
    w.pair(2, name);
    w.pair(5, &t);
    w.pair(330, 0);
    w.pair(100, "AcDbSymbolTable");
    w.pair(70, count);
    t
}

/// A symbol table record's start (handle, owner, subclasses).
fn record(w: &mut Writer, h: &mut Handles, kind: &str, owner: &str, subclass: &str) {
    w.pair(0, kind);
    w.pair(5, h.next());
    w.pair(330, owner);
    w.pair(100, "AcDbSymbolTableRecord");
    w.pair(100, subclass);
}

/// A dictionary's start: handle, its owner's reactor, owner.
fn dictionary(w: &mut Writer, kind: &str, handle: &str, owner: &str) {
    w.pair(0, kind);
    w.pair(5, handle);
    if owner != "0" {
        w.pair(102, "{ACAD_REACTORS");
        w.pair(330, owner);
        w.pair(102, "}");
    }
    w.pair(330, owner);
    w.pair(100, "AcDbDictionary");
    w.pair(281, 1);
}

/// A layout object (model or paper space) of block record `br`.
fn layout(w: &mut Writer, handle: &str, owner: &str, name: &str, tab: i32, br: &str) {
    w.pair(0, "LAYOUT");
    w.pair(5, handle);
    w.pair(102, "{ACAD_REACTORS");
    w.pair(330, owner);
    w.pair(102, "}");
    w.pair(330, owner);
    w.pair(100, "AcDbPlotSettings");
    w.pair(1, "");
    w.pair(4, "");
    w.pair(6, "");
    for code in 40..=49 {
        w.num(code, 0.0);
    }
    w.num(140, 0.0);
    w.num(141, 0.0);
    w.num(142, 1.0);
    w.num(143, 1.0);
    w.pair(70, 688);
    w.pair(72, 1);
    w.pair(73, 0);
    w.pair(74, 5);
    w.pair(7, "");
    w.pair(75, 16);
    w.num(147, 1.0);
    w.num(148, 0.0);
    w.num(149, 0.0);
    w.pair(100, "AcDbLayout");
    w.pair(1, name);
    w.pair(70, 1);
    w.pair(71, tab);
    w.num(10, 0.0);
    w.num(20, 0.0);
    w.num(11, 420.0);
    w.num(21, 297.0);
    w.point(12, [0.0, 0.0]);
    w.point(14, [0.0, 0.0]);
    w.point(15, [0.0, 0.0]);
    w.num(146, 0.0);
    w.point(13, [0.0, 0.0]);
    w.num(16, 1.0);
    w.num(26, 0.0);
    w.num(36, 0.0);
    w.num(17, 0.0);
    w.num(27, 1.0);
    w.num(37, 0.0);
    w.pair(76, 0);
    w.pair(330, br);
}

/// The whole R2010 file around `entities` (whose handles `nw` gave out).
fn newer_file(
    nw: &mut Newer,
    parts: &Parts,
    extent: &Extent,
    dashes: &[Vec<f64>],
    layers: &[Layer],
    entities: &str,
) -> String {
    let h = &mut nw.handles;
    let images = !nw.defs.is_empty();
    // The objects' handles (the tables refer to the plot style's).
    let root = h.next();
    let groups = h.next();
    let layouts = h.next();
    let plot_styles = h.next();
    let normal = h.next();
    let (image_dict, image_vars) = if images {
        (h.next(), h.next())
    } else {
        (String::new(), String::new())
    };

    let mut w = Writer { out: String::new() };
    // CLASSES.
    w.pair(0, "SECTION");
    w.pair(2, "CLASSES");
    let mut class = |name: &str, cpp: &str, app: &str, flags: i32, entity: bool| {
        w.pair(0, "CLASS");
        w.pair(1, name);
        w.pair(2, cpp);
        w.pair(3, app);
        w.pair(90, flags);
        w.pair(91, 0);
        w.pair(280, 0);
        w.pair(281, i32::from(entity));
    };
    class(
        "ACDBDICTIONARYWDFLT",
        "AcDbDictionaryWithDefault",
        "ObjectDBX Classes",
        0,
        false,
    );
    class(
        "ACDBPLACEHOLDER",
        "AcDbPlaceHolder",
        "ObjectDBX Classes",
        0,
        false,
    );
    class("LAYOUT", "AcDbLayout", "ObjectDBX Classes", 0, false);
    if images {
        class("IMAGE", "AcDbRasterImage", "ISM", 2175, true);
        class("IMAGEDEF", "AcDbRasterImageDef", "ISM", 0, false);
        class(
            "IMAGEDEF_REACTOR",
            "AcDbRasterImageDefReactor",
            "ISM",
            1,
            false,
        );
        class("RASTERVARIABLES", "AcDbRasterVariables", "ISM", 0, false);
    }
    w.pair(0, "ENDSEC");

    // TABLES.
    w.pair(0, "SECTION");
    w.pair(2, "TABLES");
    let t = table(&mut w, h, "VPORT", 1);
    record(&mut w, h, "VPORT", &t, "AcDbViewportTableRecord");
    w.pair(2, "*Active");
    w.pair(70, 0);
    w.num(10, 0.0);
    w.num(20, 0.0);
    w.num(11, 1.0);
    w.num(21, 1.0);
    let (span_x, span_y) = (
        (extent.hi[0] - extent.lo[0]).max(1.0),
        (extent.hi[1] - extent.lo[1]).max(1.0),
    );
    w.num(12, (extent.lo[0] + extent.hi[0]) / 2.0);
    w.num(22, (extent.lo[1] + extent.hi[1]) / 2.0);
    w.num(13, 0.0);
    w.num(23, 0.0);
    w.num(14, 10.0);
    w.num(24, 10.0);
    w.num(15, 10.0);
    w.num(25, 10.0);
    w.num(16, 0.0);
    w.num(26, 0.0);
    w.num(36, 1.0);
    w.num(17, 0.0);
    w.num(27, 0.0);
    w.num(37, 0.0);
    w.num(40, span_y.max(span_x / 1.5) * 1.05);
    w.num(41, 1.5);
    w.num(42, 50.0);
    w.num(43, 0.0);
    w.num(44, 0.0);
    w.num(50, 0.0);
    w.num(51, 0.0);
    w.pair(71, 0);
    w.pair(72, 100);
    w.pair(73, 1);
    w.pair(74, 3);
    w.pair(75, 0);
    w.pair(76, 0);
    w.pair(77, 0);
    w.pair(78, 0);
    w.pair(0, "ENDTAB");

    let t = table(&mut w, h, "LTYPE", dashes.len() + 3);
    for (name, text) in [
        ("ByBlock", ""),
        ("ByLayer", ""),
        ("CONTINUOUS", "Solid line"),
    ] {
        record(&mut w, h, "LTYPE", &t, "AcDbLinetypeTableRecord");
        w.pair(2, name);
        w.pair(70, 0);
        w.pair(3, text);
        w.pair(72, 65);
        w.pair(73, 0);
        w.num(40, 0.0);
    }
    for (k, pattern) in dashes.iter().enumerate() {
        let elements = dash_elements(pattern);
        record(&mut w, h, "LTYPE", &t, "AcDbLinetypeTableRecord");
        w.pair(2, format!("OHL_DASH{}", k + 1));
        w.pair(70, 0);
        let text: Vec<String> = pattern.iter().map(f64::to_string).collect();
        w.pair(3, format!("dashes {} mm", text.join(" ")));
        w.pair(72, 65);
        w.pair(73, elements.len());
        w.num(40, elements.iter().sum());
        for (j, v) in elements.iter().enumerate() {
            w.num(49, if j.is_multiple_of(2) { *v } else { -*v });
            w.pair(74, 0);
        }
    }
    w.pair(0, "ENDTAB");

    let t = table(&mut w, h, "LAYER", layers.len() + 1);
    let layer_record = |w: &mut Writer, h: &mut Handles, name: &str, color: Color| {
        record(w, h, "LAYER", &t, "AcDbLayerTableRecord");
        w.pair(2, name);
        w.pair(70, 0);
        let (i, rgb) = true_color(color);
        w.pair(62, i);
        if let Some(rgb) = rgb {
            w.pair(420, rgb);
        }
        w.pair(6, "CONTINUOUS");
        w.pair(370, -3);
        w.pair(390, &normal);
    };
    layer_record(&mut w, h, "0", Color::BLACK);
    for layer in layers {
        layer_record(&mut w, h, layer.name(), layer.color());
    }
    w.pair(0, "ENDTAB");

    let t = table(&mut w, h, "STYLE", 2);
    for (name, font) in [("Standard", "arial.ttf"), ("OHL_BOLD", "arialbd.ttf")] {
        record(&mut w, h, "STYLE", &t, "AcDbTextStyleTableRecord");
        w.pair(2, name);
        w.pair(70, 0);
        w.num(40, 0.0);
        w.num(41, 1.0);
        w.num(50, 0.0);
        w.pair(71, 0);
        w.num(42, 2.5);
        w.pair(3, font);
        w.pair(4, "");
    }
    w.pair(0, "ENDTAB");

    for name in ["VIEW", "UCS"] {
        table(&mut w, h, name, 0);
        w.pair(0, "ENDTAB");
    }

    let t = table(&mut w, h, "APPID", 1);
    record(&mut w, h, "APPID", &t, "AcDbRegAppTableRecord");
    w.pair(2, "ACAD");
    w.pair(70, 0);
    w.pair(0, "ENDTAB");

    let t = table(&mut w, h, "DIMSTYLE", 1);
    w.pair(100, "AcDbDimStyleTable");
    w.pair(71, 0);
    w.pair(0, "DIMSTYLE");
    w.pair(105, h.next());
    w.pair(330, &t);
    w.pair(100, "AcDbSymbolTableRecord");
    w.pair(100, "AcDbDimStyleTableRecord");
    w.pair(2, "Standard");
    w.pair(70, 0);
    w.pair(0, "ENDTAB");

    let t = table(&mut w, h, "BLOCK_RECORD", 2);
    for (br, name, lay) in [
        (&parts.model_br, "*Model_Space", &parts.layout_model),
        (&parts.paper_br, "*Paper_Space", &parts.layout_paper),
    ] {
        w.pair(0, "BLOCK_RECORD");
        w.pair(5, br);
        w.pair(330, &t);
        w.pair(100, "AcDbSymbolTableRecord");
        w.pair(100, "AcDbBlockTableRecord");
        w.pair(2, name);
        w.pair(340, lay);
        w.pair(70, 0);
        w.pair(280, 1);
        w.pair(281, 0);
    }
    w.pair(0, "ENDTAB");
    w.pair(0, "ENDSEC");

    // BLOCKS: the model and paper space.
    w.pair(0, "SECTION");
    w.pair(2, "BLOCKS");
    for (br, name, paper) in [
        (&parts.model_br, "*Model_Space", false),
        (&parts.paper_br, "*Paper_Space", true),
    ] {
        w.pair(0, "BLOCK");
        w.pair(5, h.next());
        w.pair(330, br);
        w.pair(100, "AcDbEntity");
        if paper {
            w.pair(67, 1);
        }
        w.pair(8, "0");
        w.pair(100, "AcDbBlockBegin");
        w.pair(2, name);
        w.pair(70, 0);
        w.point(10, [0.0, 0.0]);
        w.pair(3, name);
        w.pair(1, "");
        w.pair(0, "ENDBLK");
        w.pair(5, h.next());
        w.pair(330, br);
        w.pair(100, "AcDbEntity");
        if paper {
            w.pair(67, 1);
        }
        w.pair(8, "0");
        w.pair(100, "AcDbBlockEnd");
    }
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "ENTITIES");
    w.out.push_str(entities);
    w.pair(0, "ENDSEC");

    // OBJECTS.
    w.pair(0, "SECTION");
    w.pair(2, "OBJECTS");
    dictionary(&mut w, "DICTIONARY", &root, "0");
    let mut entries = vec![("ACAD_GROUP", &groups)];
    if images {
        entries.push(("ACAD_IMAGE_DICT", &image_dict));
        entries.push(("ACAD_IMAGE_VARS", &image_vars));
    }
    entries.push(("ACAD_LAYOUT", &layouts));
    entries.push(("ACAD_PLOTSTYLENAME", &plot_styles));
    for (name, handle) in entries {
        w.pair(3, name);
        w.pair(350, handle);
    }
    dictionary(&mut w, "DICTIONARY", &groups, &root);
    dictionary(&mut w, "DICTIONARY", &layouts, &root);
    w.pair(3, "Layout1");
    w.pair(350, &parts.layout_paper);
    w.pair(3, "Model");
    w.pair(350, &parts.layout_model);
    dictionary(&mut w, "ACDBDICTIONARYWDFLT", &plot_styles, &root);
    w.pair(3, "Normal");
    w.pair(350, &normal);
    w.pair(100, "AcDbDictionaryWithDefault");
    w.pair(340, &normal);
    w.pair(0, "ACDBPLACEHOLDER");
    w.pair(5, &normal);
    w.pair(102, "{ACAD_REACTORS");
    w.pair(330, &plot_styles);
    w.pair(102, "}");
    w.pair(330, &plot_styles);
    layout(
        &mut w,
        &parts.layout_model,
        &layouts,
        "Model",
        0,
        &parts.model_br,
    );
    layout(
        &mut w,
        &parts.layout_paper,
        &layouts,
        "Layout1",
        1,
        &parts.paper_br,
    );
    if images {
        dictionary(&mut w, "DICTIONARY", &image_dict, &root);
        for d in &nw.defs {
            let name = d.file.rsplit_once('.').map_or(d.file.as_str(), |(n, _)| n);
            w.pair(3, name);
            w.pair(350, &d.def);
        }
        w.pair(0, "RASTERVARIABLES");
        w.pair(5, &image_vars);
        w.pair(102, "{ACAD_REACTORS");
        w.pair(330, &root);
        w.pair(102, "}");
        w.pair(330, &root);
        w.pair(100, "AcDbRasterVariables");
        w.pair(90, 0);
        w.pair(70, 0);
        w.pair(71, 1);
        w.pair(72, 0);
        for d in &nw.defs {
            w.pair(0, "IMAGEDEF");
            w.pair(5, &d.def);
            w.pair(102, "{ACAD_REACTORS");
            w.pair(330, &image_dict);
            w.pair(330, &d.reactor);
            w.pair(102, "}");
            w.pair(330, &image_dict);
            w.pair(100, "AcDbRasterImageDef");
            w.pair(90, 0);
            w.pair(1, &d.file);
            w.num(10, f64::from(d.pixels[0]));
            w.num(20, f64::from(d.pixels[1]));
            w.num(11, 1.0);
            w.num(21, 1.0);
            w.pair(280, 1);
            w.pair(281, 0);
            w.pair(0, "IMAGEDEF_REACTOR");
            w.pair(5, &d.reactor);
            w.pair(330, &d.image);
            w.pair(100, "AcDbRasterImageDefReactor");
            w.pair(90, 2);
            w.pair(330, &d.image);
        }
    }
    w.pair(0, "ENDSEC");
    w.pair(0, "EOF");

    // The header last: $HANDSEED above every handle given out.
    let mut head = Writer { out: String::new() };
    head.pair(999, "OpenOHL drawing (DXF R2010)");
    head.pair(0, "SECTION");
    head.pair(2, "HEADER");
    head.pair(9, "$ACADVER");
    head.pair(1, "AC1024");
    head.pair(9, "$DWGCODEPAGE");
    head.pair(3, "ANSI_1252");
    header_extent(&mut head, extent);
    head.pair(9, "$LWDISPLAY");
    head.pair(290, 1);
    head.pair(9, "$HANDSEED");
    head.pair(5, h.next());
    head.pair(0, "ENDSEC");
    head.out + &w.out
}

/// A DXF file read back as group code / value pairs, for tests and
/// checks of written files.
pub fn read_pairs(text: &str) -> Result<Vec<(i32, String)>, String> {
    let lines: Vec<&str> = text.lines().collect();
    if !lines.len().is_multiple_of(2) {
        return Err("odd number of lines".into());
    }
    lines
        .chunks(2)
        .enumerate()
        .map(|(k, c)| {
            let code = c[0]
                .trim()
                .parse::<i32>()
                .map_err(|_| format!("line {}: group code \"{}\"", 2 * k + 1, c[0]))?;
            Ok((code, c[1].to_owned()))
        })
        .collect()
}

/// Entity counts by type in the ENTITIES section of a DXF file.
pub fn entity_counts(pairs: &[(i32, String)]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut in_entities = false;
    let mut previous_was_section = false;
    for (code, value) in pairs {
        if *code == 2 && previous_was_section {
            in_entities = value == "ENTITIES";
        }
        previous_was_section = *code == 0 && value == "SECTION";
        if *code == 0 && value == "ENDSEC" {
            in_entities = false;
        }
        if in_entities && *code == 0 {
            *counts.entry(value.clone()).or_insert(0) += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clip, Path, Pen};
    use crate::tests::main_route;
    use crate::{Options, page_format, plan_model, profile_model, sheets};

    /// The values of `code` in the entities of type `entity`, by entity.
    fn values(pairs: &[(i32, String)], entity: &str, code: i32) -> Vec<Vec<f64>> {
        let mut out: Vec<Vec<f64>> = Vec::new();
        let mut current: Option<Vec<f64>> = None;
        for (c, v) in pairs {
            if *c == 0 {
                if let Some(x) = current.take() {
                    out.push(x);
                }
                if v == entity {
                    current = Some(Vec::new());
                }
            } else if *c == code
                && let Some(x) = current.as_mut()
            {
                x.push(v.trim().parse().unwrap());
            }
        }
        out
    }

    #[test]
    fn aci_colours() {
        assert_eq!(aci(Color(255, 0, 0)), 1);
        assert_eq!(aci(Color(0, 0, 255)), 5);
        assert_eq!(aci(Color::BLACK), 7);
        assert_eq!(aci(Color(0x33, 0x33, 0x33)), 7);
        assert_eq!(aci(Color(0x80, 0x80, 0x80)), 8);
        assert_eq!(aci_rgb(10), [255, 0, 0]);
        assert_eq!(aci_rgb(11), [255, 128, 128]);
        assert_eq!(aci_rgb(250), [51, 51, 51]);
    }

    #[test]
    fn sheets_clip_and_flip() {
        let mut d = Drawing::sheet(100.0, 50.0);
        d.items.push(Item::Clip(Clip {
            rect: [10.0, 10.0, 20.0, 20.0],
            items: vec![Item::Path(Path {
                layer: Layer::Wires,
                points: vec![[0.0, 20.0], [40.0, 20.0]],
                closed: false,
                pen: Pen::new(Color(255, 0, 0), 0.3).dashed("3 1.5"),
                title: None,
            })],
        }));
        let text = write(&d);
        let pairs = read_pairs(&text).unwrap();
        let lines = values(&pairs, "LINE", 10);
        assert_eq!(lines, vec![vec![10.0]]);
        // y flipped: 50 − 20.
        assert_eq!(values(&pairs, "LINE", 21), vec![vec![30.0]]);
        assert!(text.contains("OHL_DASH1") && text.contains("AC1009"));
        assert!(pairs.last().is_some_and(|p| p.1 == "EOF"));
        assert_eq!(dxf_text("1+250 – T3 ×2"), "1+250 %%150 T3 %%2152");
        assert_eq!(dxf_text("5° ±1 % Ω"), "5%%d %%p1 %%% ?");
    }

    #[test]
    fn route_drawings_read_back() {
        let o = Options {
            clearance: Some(7.0),
            vertical_scale: 500.0,
            ..Options::default()
        };
        let d = main_route(&o);
        // A sheet in mm: inside the A3 sheet, every layer listed.
        let sheet = &sheets(&d, &o, &page_format("A3").unwrap())[0];
        let text = write(&sheet.drawing);
        let pairs = read_pairs(&text).unwrap();
        let counts = entity_counts(&pairs);
        assert!(counts["POLYLINE"] > 10 && counts["TEXT"] > 10, "{counts:?}");
        assert_eq!(counts["POLYLINE"], counts["SEQEND"]);
        // Every layer but the backgrounds' (only when drawn).
        for layer in Layer::ALL
            .into_iter()
            .filter(|l| !matches!(l, Layer::BackgroundDrawings | Layer::BackgroundPhoto))
        {
            assert!(
                pairs.iter().any(|(c, v)| *c == 2 && v == layer.name()),
                "{}",
                layer.name()
            );
        }
        for x in values(&pairs, "VERTEX", 10).into_iter().flatten() {
            assert!((0.0..=420.0).contains(&x));
        }

        // The plan in project coordinates: the structures at their places.
        let plan = write(&plan_model(&d, &o));
        let pairs = read_pairs(&plan).unwrap();
        let texts = values(&pairs, "TEXT", 10);
        for m in &d.structures {
            assert!(
                texts.iter().any(|t| (t[0] - (m.xy[0] + 3.0)).abs() < 1e-3),
                "{}",
                m.id
            );
        }
        assert!(plan.contains("$INSUNITS\n 70\n6"));

        // The profile by station and exaggerated height (×4 at 1:2000 / 1:500):
        // T2's mast stands at station 310.
        let profile = write(&profile_model(&d, &o));
        let pairs = read_pairs(&profile).unwrap();
        let t2 = &d.structures[1];
        let masts: Vec<Vec<f64>> = values(&pairs, "LINE", 10)
            .into_iter()
            .zip(values(&pairs, "LINE", 20))
            .map(|(x, y)| vec![x[0], y[0]])
            .collect();
        assert!(
            masts
                .iter()
                .any(|p| (p[0] - t2.station).abs() < 1e-3 && (p[1] - 4.0 * t2.base).abs() < 1e-2),
            "{masts:?}"
        );
    }

    #[test]
    fn versions_parse() {
        for (t, v) in [
            ("R12", DxfVersion::R12),
            ("12", DxfVersion::R12),
            ("ac1009", DxfVersion::R12),
            ("r2010", DxfVersion::R2010),
            ("2010", DxfVersion::R2010),
            ("AC1024", DxfVersion::R2010),
        ] {
            assert_eq!(DxfVersion::parse(t), Some(v), "{t}");
        }
        assert_eq!(DxfVersion::parse("R14"), None);
        assert_eq!(DxfVersion::default(), DxfVersion::R12);
        assert_eq!(line_weight(0.25), 25);
        assert_eq!(line_weight(0.7), 70);
        assert_eq!(line_weight(0.12), 13);
        assert_eq!(true_color(Color::BLACK), (7, None));
        assert_eq!(true_color(Color(255, 255, 255)), (255, Some(0xffffff)));
        assert_eq!(true_color(Color(0, 0x66, 0xcc)).1, Some(0x0066cc));
        assert_eq!(dxf_text_utf8("5 % Ω ^ a\nb"), "5 %%% Ω ^  a b");
    }

    /// The handles an R2010 file gives (codes 5 and 105) and every
    /// reference to one (owners 330, pointers 340, 350, 360): each
    /// reference names a handle given (or 0, no owner), no handle twice,
    /// `$HANDSEED` above them all.
    fn check_handles(pairs: &[(i32, String)]) {
        let mut given = std::collections::BTreeSet::new();
        for (c, v) in pairs {
            if (*c == 5 || *c == 105) && !given.insert(v.clone()) {
                panic!("handle {v} twice");
            }
        }
        let seed = pairs
            .iter()
            .position(|(c, v)| *c == 9 && v == "$HANDSEED")
            .map(|k| u32::from_str_radix(&pairs[k + 1].1, 16).unwrap())
            .expect("$HANDSEED");
        // Handles in the header (the seed itself) are not given.
        let header_end = pairs
            .iter()
            .position(|(c, v)| *c == 0 && v == "ENDSEC")
            .unwrap();
        for (c, v) in &pairs[header_end..] {
            if *c == 5 || *c == 105 {
                assert!(u32::from_str_radix(v, 16).unwrap() < seed, "{v} ≥ seed");
            }
            if matches!(c, 330 | 340 | 350 | 360) {
                assert!(
                    v == "0" || given.contains(v),
                    "code {c}: {v} names no handle"
                );
            }
        }
    }

    /// A tiny PNG and a tiny JPEG as data URIs.
    fn rasters() -> (String, String) {
        let mut d = Drawing::sheet(4.0, 2.0);
        d.items.push(Item::Fill(crate::model::Fill::rect(
            Layer::Logo,
            [0.0, 0.0, 2.0, 2.0],
            Color(200, 0, 0),
        )));
        let (png, _) = crate::png::render(&d, 25.4).unwrap();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode(&[128u8; 3 * 6 * 4], 6, 4, image::ExtendedColorType::Rgb8)
            .unwrap();
        (
            format!("data:image/png;base64,{}", crate::base64(&png)),
            format!("data:image/jpeg;base64,{}", crate::base64(&jpeg)),
        )
    }

    /// R2010 (O26 item 6): a route's sheet with a filled area, a PNG logo
    /// and a photo in a clip region, read back — by the project's own DXF
    /// reader (what CAD readers take: layers, true colours, lines, texts)
    /// and by its structure (sections, handles and owners, line weights,
    /// the image objects); the same lines and texts as in R12.
    #[test]
    fn r2010_sheets_read_back() {
        let o = Options {
            clearance: Some(7.0),
            vertical_scale: 500.0,
            ..Options::default()
        };
        let d = main_route(&o);
        let mut sheet = sheets(&d, &o, &page_format("A3").unwrap())
            .remove(0)
            .drawing;
        let (png, jpeg) = rasters();
        sheet.items.push(Item::Fill(crate::model::Fill::rect(
            Layer::Tables,
            [300.0, 20.0, 60.0, 30.0],
            Color(255, 255, 255),
        )));
        sheet.items.push(Item::Image(Image {
            layer: Layer::Logo,
            at: [10.0, 10.0],
            width: 40.0,
            height: 10.0,
            href: png,
            pixels: None,
        }));
        sheet.items.push(Item::Clip(Clip {
            rect: [100.0, 50.0, 50.0, 50.0],
            items: vec![Item::Image(Image {
                layer: Layer::BackgroundPhoto,
                at: [80.0, 40.0],
                width: 60.0,
                height: 40.0,
                href: jpeg,
                pixels: Some([6, 4]),
            })],
        }));
        sheet.items.push(Item::Text(crate::model::Text {
            layer: Layer::Annotation,
            at: [200.0, 100.0],
            text: "Ω 5 % ±".into(),
            size: 3.0,
            anchor: Anchor::Start,
            bold: true,
            color: Color::BLACK,
        }));
        let new = write_dxf(&sheet, DxfVersion::R2010, "main-sheet-01");
        let old = write_dxf(&sheet, DxfVersion::R12, "main-sheet-01");
        assert_eq!(
            (new.fills_left_out, new.logos_left_out, new.photos_left_out),
            (0, 0, 0)
        );
        assert_eq!(
            (old.fills_left_out, old.logos_left_out, old.photos_left_out),
            (1, 1, 1)
        );
        assert!(old.images.is_empty());
        let names: Vec<&str> = new.images.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            ["main-sheet-01-image-1.png", "main-sheet-01-image-2.jpg"]
        );

        let pairs = read_pairs(&new.text).unwrap();
        assert!(pairs.last().is_some_and(|p| p.1 == "EOF"));
        let sections: Vec<&str> = pairs
            .windows(2)
            .filter(|w| w[0] == (0, "SECTION".to_owned()))
            .map(|w| w[1].1.as_str())
            .collect();
        assert_eq!(
            sections,
            [
                "HEADER", "CLASSES", "TABLES", "BLOCKS", "ENTITIES", "OBJECTS"
            ]
        );
        assert!(new.text.contains("$ACADVER\n  1\nAC1024"));
        check_handles(&pairs);
        let counts = entity_counts(&pairs);
        assert!(
            counts["LWPOLYLINE"] > 10 && counts["TEXT"] > 10,
            "{counts:?}"
        );
        assert!(!counts.contains_key("POLYLINE") && !counts.contains_key("VERTEX"));
        assert_eq!(counts["IMAGE"], 2);
        assert!(counts["HATCH"] >= 1, "{counts:?}");
        // Every entity owned by the model space, every weight a standard
        // one, the true colours given.
        let model = pairs
            .windows(4)
            .find(|w| w[0].1 == "BLOCK_RECORD" && w[3] == (100, "AcDbSymbolTableRecord".into()))
            .map(|w| w[1].1.clone())
            .unwrap();
        let start = pairs.iter().position(|p| p.1 == "ENTITIES").unwrap();
        let end = start + pairs[start..].iter().position(|p| p.1 == "ENDSEC").unwrap();
        for w in pairs[start..end].windows(3) {
            if w[0].0 == 0 {
                assert_eq!(w[1].0, 5, "{:?}", w[0]);
                assert_eq!(w[2], (330, model.clone()));
            }
        }
        for (c, v) in &pairs[start..end] {
            if *c == 370 {
                assert!(LINE_WEIGHTS.contains(&v.parse().unwrap()), "{v}");
            }
        }
        assert!(new.text.contains("420\n26316"), "the wires' 0066cc");
        assert!(new.text.contains("  2\nSOLID") && new.text.contains("420\n16777215"));
        assert!(new.text.contains("  1\nΩ 5 %%% ±") && new.text.contains("  7\nOHL_BOLD"));
        // The images: their definitions, the photo cut by its clip
        // boundary (its left 20 mm of 60 hidden: from pixel 1.5 of 6).
        assert!(new.text.contains("  1\nmain-sheet-01-image-1.png"));
        let clip_x: Vec<f64> = values(&pairs, "IMAGE", 14).concat();
        assert!(clip_x.contains(&1.5), "{clip_x:?}");

        // The project's reader takes both versions alike.
        let a = ohl_background::dxf::read_dxf(new.text.as_bytes()).unwrap();
        let b = ohl_background::dxf::read_dxf(old.text.as_bytes()).unwrap();
        assert_eq!(a.lines.len(), b.lines.len());
        assert_eq!(a.texts.len(), b.texts.len());
        for (x, y) in a.lines.iter().zip(&b.lines) {
            assert_eq!(x.points.len(), y.points.len());
            for (p, q) in x.points.iter().zip(&y.points) {
                assert!((p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3);
            }
        }
        let wires = a.layers.iter().find(|l| l.name == "OHL_WIRES").unwrap();
        assert_eq!(wires.color, [0x00, 0x66, 0xcc]);
        assert!(
            a.texts.iter().any(|t| t.text == "Ω 5 % ±"),
            "UTF-8 text kept"
        );
        // The hatches: the fill, and the filled dots (each with its
        // outline too, read above as R12's circle).
        assert_eq!(a.skipped.get("HATCH"), Some(&counts["HATCH"]));
        assert!(counts["HATCH"] > 1, "{counts:?}");
        assert_eq!(a.skipped.get("IMAGE"), Some(&2));
    }

    /// Model space in R2010: the plan in project coordinates as in R12.
    #[test]
    fn r2010_model_space_reads_back() {
        let o = Options {
            vertical_scale: 500.0,
            ..Options::default()
        };
        let d = main_route(&o);
        let plan = plan_model(&d, &o);
        let new = write_dxf(&plan, DxfVersion::R2010, "main-plan-model");
        let pairs = read_pairs(&new.text).unwrap();
        check_handles(&pairs);
        assert!(new.text.contains("$INSUNITS\n 70\n6"));
        let a = ohl_background::dxf::read_dxf(new.text.as_bytes()).unwrap();
        let b = ohl_background::dxf::read_dxf(write(&plan).as_bytes()).unwrap();
        assert_eq!(a.lines.len(), b.lines.len());
        assert_eq!(a.texts.len(), b.texts.len());
    }
}
