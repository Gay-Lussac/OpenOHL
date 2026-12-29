// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

//! ESRI Shapefiles (after the public *ESRI Shapefile Technical
//! Description*, 1998): `.shp` geometry, `.shx` index, `.dbf` attributes
//! (dBASE III), `.cpg` (UTF-8) and, for WGS84, `.prj`.
//!
//! Export: one shapefile per GIS layer ([`crate::gis`]: `structures`
//! PointZ, `routes` and `wires` PolyLineZ), zipped together. Import:
//! structures from a zipped shapefile (`.shp` with its `.dbf`) or a bare
//! `.shp` (points only, ids made up): points become structures, the
//! first polyline the route. Linear in the file size.

use std::io::{self, Read as _};

use ohl_line::Point;

use crate::gis::{Features, Geometry, Kind, Layer};
use crate::neutral::{Neutral, NeutralPoint};
use crate::tables::Cell;
use crate::{ExportModel, Exporter, Importer, Options};

const POINT_Z: i32 = 11;
const POLYLINE_Z: i32 = 13;

/// ESRI WKT of WGS84 (the `.prj` of longitude, latitude output).
pub const WGS84_PRJ: &str = "GEOGCS[\"GCS_WGS_1984\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]";

/// A bounding box: x min, y min, x max, y max, z min, z max.
struct Bounds([f64; 6]);

impl Bounds {
    fn new() -> Self {
        const FAR: f64 = f64::INFINITY;
        Self([FAR, FAR, -FAR, -FAR, FAR, -FAR])
    }

    fn add(&mut self, p: &Point) {
        let b = &mut self.0;
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
        b[4] = b[4].min(p[2]);
        b[5] = b[5].max(p[2]);
    }

    /// It (of nothing: zeros).
    fn get(self) -> [f64; 6] {
        if self.0[0] > self.0[2] {
            [0.0; 6]
        } else {
            self.0
        }
    }
}

/// Bounding box of points: x min, y min, x max, y max, z min, z max.
fn bounds<'a>(points: impl Iterator<Item = &'a Point>) -> [f64; 6] {
    let mut b = Bounds::new();
    points.for_each(|p| b.add(p));
    b.get()
}

/// The points of a geometry.
fn points_of(g: &Geometry) -> &[Point] {
    match g {
        Geometry::Point(p) => std::slice::from_ref(p),
        Geometry::Line(ps) => ps,
    }
}

fn header(out: &mut Vec<u8>, shape_type: i32, length_bytes: usize, b: [f64; 6]) {
    out.extend_from_slice(&9994i32.to_be_bytes());
    out.extend_from_slice(&[0; 20]);
    out.extend_from_slice(&((length_bytes / 2) as i32).to_be_bytes());
    out.extend_from_slice(&1000i32.to_le_bytes());
    out.extend_from_slice(&shape_type.to_le_bytes());
    for v in [b[0], b[1], b[2], b[3], b[4], b[5], 0.0, 0.0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn f64s(out: &mut Vec<u8>, values: impl IntoIterator<Item = f64>) {
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// One record's content.
fn record(g: &Geometry) -> Vec<u8> {
    let mut c = Vec::new();
    match g {
        Geometry::Point(p) => {
            c.extend_from_slice(&POINT_Z.to_le_bytes());
            f64s(&mut c, [p[0], p[1], p[2], 0.0]);
        }
        Geometry::Line(ps) => {
            let b = bounds(ps.iter());
            c.extend_from_slice(&POLYLINE_Z.to_le_bytes());
            f64s(&mut c, [b[0], b[1], b[2], b[3]]);
            c.extend_from_slice(&1i32.to_le_bytes());
            c.extend_from_slice(&(ps.len() as i32).to_le_bytes());
            c.extend_from_slice(&0i32.to_le_bytes());
            for p in ps {
                f64s(&mut c, [p[0], p[1]]);
            }
            f64s(&mut c, [b[4], b[5]]);
            f64s(&mut c, ps.iter().map(|p| p[2]));
            f64s(&mut c, [0.0, 0.0]);
            f64s(&mut c, ps.iter().map(|_| 0.0));
        }
    }
    c
}

/// The length of [`record`]'s content, bytes.
fn record_len(g: &Geometry) -> usize {
    match g {
        Geometry::Point(_) => 36,
        Geometry::Line(ps) => 80 + 32 * ps.len(),
    }
}

/// What the headers of a layer's `.shp` and `.shx` say.
struct Shapes {
    shape_type: i32,
    /// The `.shp`'s length, bytes.
    length: usize,
    count: usize,
    bounds: [f64; 6],
}

impl Shapes {
    fn of(layer: &dyn Features) -> io::Result<Self> {
        let (mut points, mut length, mut count) = (None, 100, 0);
        let mut b = Bounds::new();
        layer.each(false, &mut |g, _, _| {
            points.get_or_insert(matches!(g, Geometry::Point(_)));
            length += 8 + record_len(g);
            count += 1;
            points_of(g).iter().for_each(|p| b.add(p));
            Ok(())
        })?;
        // (Lengths and places are counted in pairs of bytes, in 32 bits.)
        if i32::try_from(length / 2).is_err() {
            return Err(io::Error::other(format!(
                "{}: {count} features are more than a shapefile can hold (4 GB of shapes)",
                layer.name()
            )));
        }
        let points = points.unwrap_or(layer.name() == "structures");
        Ok(Self {
            shape_type: if points { POINT_Z } else { POLYLINE_Z },
            length,
            count,
            bounds: b.get(),
        })
    }

    /// The `.shx`'s length, bytes.
    fn index_length(&self) -> usize {
        100 + 8 * self.count
    }

    /// Writes the `.shp`.
    fn shp(&self, layer: &dyn Features, out: &mut dyn io::Write) -> io::Result<()> {
        let mut head = Vec::new();
        header(&mut head, self.shape_type, self.length, self.bounds);
        out.write_all(&head)?;
        let mut k = 0i32;
        layer.each(false, &mut |g, _, _| {
            let r = record(g);
            k += 1;
            out.write_all(&k.to_be_bytes())?;
            out.write_all(&((r.len() / 2) as i32).to_be_bytes())?;
            out.write_all(&r)
        })
    }

    /// Writes the `.shx`.
    fn shx(&self, layer: &dyn Features, out: &mut dyn io::Write) -> io::Result<()> {
        let mut head = Vec::new();
        header(&mut head, self.shape_type, self.index_length(), self.bounds);
        out.write_all(&head)?;
        let mut at = 100;
        layer.each(false, &mut |g, _, _| {
            let n = record_len(g);
            out.write_all(&((at / 2) as i32).to_be_bytes())?;
            out.write_all(&((n / 2) as i32).to_be_bytes())?;
            at += 8 + n;
            Ok(())
        })
    }
}

/// The `.shp` and `.shx` of a layer.
pub fn shp_shx(layer: &dyn Features) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let shapes = Shapes::of(layer)?;
    let (mut shp, mut shx) = (Vec::with_capacity(shapes.length), Vec::new());
    shapes.shp(layer, &mut shp)?;
    shapes.shx(layer, &mut shx)?;
    Ok((shp, shx))
}

/// Text cut to `n` bytes at a character boundary.
fn cut(t: &str, n: usize) -> &str {
    let mut end = t.len().min(n);
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    &t[..end]
}

/// The fields of a layer's `.dbf`: type, width and decimals each.
fn fields(layer: &dyn Features) -> Vec<(u8, u8, u8)> {
    (layer.columns().iter())
        .map(|(_, k)| match k {
            Kind::Text => (b'C', 254, 0),
            Kind::Number => (b'N', 19, 6),
        })
        .collect()
}

/// The length of a `.dbf` of these fields without its records, and of one
/// record, bytes.
fn dbf_lengths(fields: &[(u8, u8, u8)]) -> (usize, usize) {
    let record = 1 + fields.iter().map(|w| usize::from(w.1)).sum::<usize>();
    (32 + 32 * fields.len() + 1, record)
}

/// The `.dbf` of a layer (text: C 254 UTF-8, a longer one cut and ended
/// by "…"; numbers: N 19.6).
pub fn dbf(layer: &dyn Features) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    write_dbf(layer, &mut out)?;
    Ok(out)
}

/// Writes [`dbf`], a feature at a time.
fn write_dbf(layer: &dyn Features, out: &mut dyn io::Write) -> io::Result<()> {
    let widths = fields(layer);
    let (header_len, record_len) = dbf_lengths(&widths);
    let count = u32::try_from(layer.count())
        .map_err(|_| io::Error::other("more features than a shapefile can hold"))?;
    let mut head = vec![0x03, 126, 10, 5];
    head.extend_from_slice(&count.to_le_bytes());
    head.extend_from_slice(&(header_len as u16).to_le_bytes());
    head.extend_from_slice(&(record_len as u16).to_le_bytes());
    head.extend_from_slice(&[0; 20]);
    for ((name, _), (t, len, dec)) in layer.columns().iter().zip(&widths) {
        let mut field = [0u8; 32];
        let n = cut(name, 10).as_bytes();
        field[..n.len()].copy_from_slice(n);
        field[11] = *t;
        field[16] = *len;
        field[17] = *dec;
        head.extend_from_slice(&field);
    }
    head.push(0x0d);
    out.write_all(&head)?;
    let mut row = Vec::with_capacity(record_len);
    layer.each(true, &mut |_, cells, _| {
        row.clear();
        row.push(b' ');
        for (k, (_, len, _)) in widths.iter().enumerate() {
            let len = usize::from(*len);
            let text = match cells.get(k).unwrap_or(&Cell::Empty) {
                // Cut, and seen to be (2026-12-26).
                Cell::Text(t) if t.len() > len => {
                    let mark = "…";
                    format!("{}{mark}", cut(t, len - mark.len()))
                }
                Cell::Text(t) => format!("{t:<len$}"),
                Cell::Number(x) if x.is_finite() => {
                    let s = format!("{x:.6}");
                    if s.len() > len {
                        format!("{:>len$}", format!("{x:.0}"))
                    } else {
                        format!("{s:>len$}")
                    }
                }
                _ => " ".repeat(len),
            };
            let bytes = text.as_bytes();
            // Multi-byte text may be wider than the field in bytes.
            row.extend_from_slice(&bytes[..bytes.len().min(len)]);
            row.extend(std::iter::repeat_n(b' ', len.saturating_sub(bytes.len())));
        }
        out.write_all(&row)
    })?;
    out.write_all(&[0x1a])
}

/// The most of a file held before it is packed, bytes.
const PIECE: usize = 64 << 20;

/// Hands on what is written in pieces of exactly `size` bytes and a rest.
///
/// What the packer makes of the same bytes depends a little on where the
/// pieces end (some bytes of the zip, never what is unpacked): a file up to
/// one piece is packed as one, as it always was.
struct Pieces<W: io::Write> {
    out: W,
    held: Vec<u8>,
    size: usize,
}

impl<W: io::Write> Pieces<W> {
    /// Hands on the rest.
    fn end(mut self) -> io::Result<()> {
        self.out.write_all(&self.held)
    }
}

impl<W: io::Write> io::Write for Pieces<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.held.len() == self.size {
            self.out.write_all(&self.held)?;
            self.held.clear();
        }
        let n = bytes.len().min(self.size - self.held.len());
        self.held.extend_from_slice(&bytes[..n]);
        Ok(n)
    }

    /// (Nothing: only [`Pieces::end`] ends a piece early.)
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Writes the layers as zipped shapefiles (`<layer>.shp`, `.shx`, `.dbf`,
/// `.cpg`, and `.prj` with one), a feature at a time: at most
/// 64 MB of them are held (2026-12-29; before, every file of a
/// layer whole, twice).
///
/// Expected cost: linear, four times through the features.
pub fn write_zip<W: io::Write + io::Seek>(
    out: W,
    layers: &[&dyn Features],
    prj: Option<&str>,
) -> Result<W, String> {
    write_zip_by(PIECE, out, layers, prj)
}

/// [`write_zip`], packed in pieces of `piece` bytes.
fn write_zip_by<W: io::Write + io::Seek>(
    piece: usize,
    out: W,
    layers: &[&dyn Features],
    prj: Option<&str>,
) -> Result<W, String> {
    let mut zip = zip::ZipWriter::new(out);
    let words = |e: &dyn std::fmt::Display| e.to_string();
    for layer in layers {
        let shapes = Shapes::of(layer).map_err(|e| words(&e))?;
        let (head, row) = dbf_lengths(&fields(layer));
        let mut file = |ext: &str,
                        size: usize,
                        write: &dyn Fn(&mut dyn io::Write) -> io::Result<()>|
         -> Result<(), String> {
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                // (Above 4 GB a zip notes the size in another way.)
                .large_file(u32::try_from(size).is_err());
            zip.start_file(format!("{}.{ext}", layer.name()), opts)
                .map_err(|e| words(&e))?;
            let mut to = Pieces {
                out: &mut zip,
                held: Vec::with_capacity(size.min(piece)),
                size: piece,
            };
            write(&mut to)
                .and_then(|()| to.end())
                .map_err(|e| words(&e))
        };
        file("shp", shapes.length, &|out| shapes.shp(layer, out))?;
        file("shx", shapes.index_length(), &|out| shapes.shx(layer, out))?;
        file("dbf", head + shapes.count * row + 1, &|out| {
            write_dbf(layer, out)
        })?;
        file("cpg", 5, &|out| out.write_all(b"UTF-8"))?;
        if let Some(p) = prj {
            file("prj", p.len(), &|out| out.write_all(p.as_bytes()))?;
        }
    }
    zip.finish().map_err(|e| words(&e))
}

/// The layers as zipped shapefiles ([`write_zip`]; the `.prj` for WGS84).
pub fn zip_layers(layers: &[Layer], wgs84: bool) -> Result<Vec<u8>, String> {
    let layers: Vec<&dyn Features> = layers.iter().map(|l| l as _).collect();
    let out = io::Cursor::new(Vec::new());
    Ok(write_zip(out, &layers, wgs84.then_some(WGS84_PRJ))?.into_inner())
}

/// Shapefiles: export of the GIS layers (zipped), import of structures.
pub struct Shapefile;

impl Exporter for Shapefile {
    fn id(&self) -> &str {
        "shapefile"
    }
    fn description(&self) -> &str {
        "Structures, routes and wires as zipped ESRI shapefiles (line CRS)"
    }
    fn extension(&self) -> &str {
        "zip"
    }
    fn export(&mut self, model: &ExportModel, options: &Options) -> Result<Vec<u8>, String> {
        let out = crate::gis::output(model, options, false)?;
        let layers = crate::gis::layers(model, options, &out, true)?;
        zip_layers(&layers, out.geographic())
    }
}

// Reading.

/// Largest member of a zip read (2 GiB): a crafted zip claiming more is
/// refused rather than read into memory.
const MAX_ZIP_MEMBER: u64 = 2 << 30;

/// Largest uncompressed size of all the shapefile members of a zip
/// together (a small zip may unpack to many gigabytes: security review
/// 2026-10-26, M7).
const MAX_ZIP_TOTAL: u64 = 2 << 30;

/// Most shapefile members (`.shp`, `.dbf`, `.prj`) in a zip.
const MAX_ZIP_FILES: usize = 300;

fn le_f64(b: &[u8], at: usize) -> Result<f64, String> {
    at.checked_add(8)
        .and_then(|end| b.get(at..end))
        .map(|s| f64::from_le_bytes(s.try_into().expect("8 bytes")))
        .ok_or_else(|| "shapefile: record cut short".to_owned())
}

fn le_i32(b: &[u8], at: usize) -> Result<i32, String> {
    at.checked_add(4)
        .and_then(|end| b.get(at..end))
        .map(|s| i32::from_le_bytes(s.try_into().expect("4 bytes")))
        .ok_or_else(|| "shapefile: record cut short".to_owned())
}

/// The records of a `.shp`: points and polylines (all parts joined).
pub fn read_shp(shp: &[u8]) -> Result<Vec<Geometry>, String> {
    if shp.len() < 100 || i32::from_be_bytes(shp[0..4].try_into().expect("4")) != 9994 {
        return Err("not a shapefile (.shp): file code 9994 missing".into());
    }
    let mut out = Vec::new();
    let mut at = 100;
    while at + 8 <= shp.len() {
        let words = i32::from_be_bytes(shp[at + 4..at + 8].try_into().expect("4"));
        let len = usize::try_from(words)
            .ok()
            .and_then(|w| w.checked_mul(2))
            .ok_or_else(|| format!("shapefile: record length {words} not valid"))?;
        let c = (at + 8)
            .checked_add(len)
            .and_then(|end| shp.get(at + 8..end))
            .ok_or("shapefile: record cut short")?;
        at += 8 + len;
        let t = le_i32(c, 0)?;
        match t {
            0 => {}
            1 | 11 | 21 => out.push(Geometry::Point([
                le_f64(c, 4)?,
                le_f64(c, 12)?,
                if t == 11 { le_f64(c, 20)? } else { f64::NAN },
            ])),
            3 | 13 | 23 => {
                let count = |v: i32| {
                    usize::try_from(v).map_err(|_| format!("shapefile: count {v} not valid"))
                };
                let parts = count(le_i32(c, 36)?)?;
                let n = count(le_i32(c, 40)?)?;
                // Each point takes at least 16 bytes of the record and each
                // part 4: more than that cannot be there.
                if n > c.len() / 16 || parts > c.len() / 4 {
                    return Err("shapefile: record cut short".into());
                }
                let xy = 44 + 4 * parts;
                let z = xy + 16 * n + 16;
                let mut ps = Vec::with_capacity(n);
                for k in 0..n {
                    ps.push([
                        le_f64(c, xy + 16 * k)?,
                        le_f64(c, xy + 16 * k + 8)?,
                        if t == 13 {
                            le_f64(c, z + 8 * k)?
                        } else {
                            f64::NAN
                        },
                    ]);
                }
                out.push(Geometry::Line(ps));
            }
            other => return Err(format!("shapefile: shape type {other} not supported")),
        }
    }
    Ok(out)
}

/// A point of a `.shp` record: the record's index (its `.dbf` row) and
/// the point (x, y, z).
pub type RecordPoint = (usize, [f64; 3]);

/// The points of a `.shp` for a survey (O37 part 2): every point of its
/// Point, PointZ, PointM, MultiPoint, MultiPointZ and MultiPointM
/// records, with the record's index (its `.dbf` row); `z` not a number
/// where the record holds no height (Point, PointM, MultiPoint(M)). The
/// second value counts the records of other shapes (lines, polygons),
/// not read.
pub fn read_shp_points(shp: &[u8]) -> Result<(Vec<RecordPoint>, usize), String> {
    if shp.len() < 100 || i32::from_be_bytes(shp[0..4].try_into().expect("4")) != 9994 {
        return Err("not a shapefile (.shp): file code 9994 missing".into());
    }
    let mut out = Vec::new();
    let mut other = 0;
    let mut at = 100;
    let mut record = 0;
    while at + 8 <= shp.len() {
        let words = i32::from_be_bytes(shp[at + 4..at + 8].try_into().expect("4"));
        let len = usize::try_from(words)
            .ok()
            .and_then(|w| w.checked_mul(2))
            .ok_or_else(|| format!("shapefile: record length {words} not valid"))?;
        let c = (at + 8)
            .checked_add(len)
            .and_then(|end| shp.get(at + 8..end))
            .ok_or("shapefile: record cut short")?;
        at += 8 + len;
        match le_i32(c, 0)? {
            0 => {}
            t @ (1 | 11 | 21) => out.push((
                record,
                [
                    le_f64(c, 4)?,
                    le_f64(c, 12)?,
                    if t == 11 { le_f64(c, 20)? } else { f64::NAN },
                ],
            )),
            t @ (8 | 18 | 28) => {
                let v = le_i32(c, 36)?;
                let n =
                    usize::try_from(v).map_err(|_| format!("shapefile: count {v} not valid"))?;
                // Each point takes at least 16 bytes of the record.
                if n > c.len() / 16 {
                    return Err("shapefile: record cut short".into());
                }
                let z = 40 + 16 * n + 16;
                for k in 0..n {
                    out.push((
                        record,
                        [
                            le_f64(c, 40 + 16 * k)?,
                            le_f64(c, 48 + 16 * k)?,
                            if t == 18 {
                                le_f64(c, z + 8 * k)?
                            } else {
                                f64::NAN
                            },
                        ],
                    ));
                }
            }
            _ => other += 1,
        }
        record += 1;
    }
    Ok((out, other))
}

/// The records of a `.dbf`: column names and text values (trimmed).
pub fn read_dbf(dbf: &[u8]) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    if dbf.len() < 32 {
        return Err("dBASE file too short".into());
    }
    let n = u32::from_le_bytes(dbf[4..8].try_into().expect("4")) as usize;
    let header = usize::from(u16::from_le_bytes(dbf[8..10].try_into().expect("2")));
    let record = usize::from(u16::from_le_bytes(dbf[10..12].try_into().expect("2")));
    let mut columns = Vec::new();
    let mut at = 32;
    while at + 32 <= header && dbf.get(at) != Some(&0x0d) {
        let d = dbf.get(at..at + 32).ok_or("dBASE header cut short")?;
        let name = d[..11].split(|&b| b == 0).next().unwrap_or(&[]);
        columns.push((
            String::from_utf8_lossy(name).into_owned(),
            usize::from(d[16]),
        ));
        at += 32;
    }
    // A record: a mark, then a byte or more per column.
    if record <= columns.len() {
        return Err(format!(
            "dBASE file: records of {record} bytes for {} columns",
            columns.len()
        ));
    }
    // No more rows than the bytes after the header can hold.
    let room = dbf.len().saturating_sub(header) / record.max(1);
    if n > room {
        return Err("dBASE file cut short".into());
    }
    let mut rows = Vec::with_capacity(n);
    for k in 0..n {
        let r = k
            .checked_mul(record)
            .and_then(|o| o.checked_add(header))
            .and_then(|start| dbf.get(start..start.checked_add(record)?))
            .ok_or("dBASE file cut short")?;
        let mut pos = 1;
        let mut row = Vec::with_capacity(columns.len());
        for (_, w) in &columns {
            let v = r.get(pos..pos + w).unwrap_or(&[]);
            row.push(String::from_utf8_lossy(v).trim().to_owned());
            pos += w;
        }
        rows.push(row);
    }
    Ok((columns.into_iter().map(|c| c.0).collect(), rows))
}

/// The points and route of a shapefile: a zip with `.shp` (and `.dbf`,
/// `.prj` read when there), or a bare `.shp`. Columns: option `id` (else
/// `id`, `name`, `structure`), `type`, `extension`, `orient_deg`. In a zip
/// holding several shapefiles, the points come from the one whose name
/// says `struct` (else the first), the route from the first polyline (a
/// `routes` shapefile first).
pub fn read(data: &[u8], options: &Options) -> Result<Neutral, String> {
    if !data.starts_with(b"PK") {
        return read_points(data, &[], options);
    }
    let files = zip_members(data, MAX_ZIP_TOTAL, MAX_ZIP_FILES)?;
    let mut stems: Vec<String> = files
        .keys()
        .filter_map(|n| n.strip_suffix(".shp").map(str::to_owned))
        .collect();
    stems.sort_by_key(|s| !s.contains("struct"));
    let main = stems.first().ok_or("no .shp in the zip")?.clone();
    let get = |stem: &str, ext: &str| files.get(&format!("{stem}.{ext}")).map(Vec::as_slice);
    let mut out = read_points(
        get(&main, "shp").unwrap_or_default(),
        get(&main, "dbf").unwrap_or_default(),
        options,
    )?;
    stems.sort_by_key(|s| !s.contains("route"));
    for stem in &stems {
        if !out.route.is_empty() {
            break;
        }
        if let Some(Geometry::Line(l)) = read_shp(get(stem, "shp").unwrap_or_default())?
            .into_iter()
            .find(|g| matches!(g, Geometry::Line(_)))
        {
            out.route = l;
        }
    }
    out.crs = crs_of_prj(get(&main, "prj"));
    out.name = Some(main.rsplit('/').next().unwrap_or(&main).to_owned());
    Ok(out)
}

/// The shapefile members of a zip (`.shp`, `.dbf`, `.prj`, by lower-case
/// name), at most `max_files` of them unpacking to at most `total` bytes
/// together.
pub(crate) fn zip_members(
    data: &[u8],
    total: u64,
    max_files: usize,
) -> Result<std::collections::BTreeMap<String, Vec<u8>>, String> {
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| format!("not a zip: {e}"))?;
    let mut files = std::collections::BTreeMap::new();
    // What is left of the budget of all members together.
    let mut left = total;
    for k in 0..zip.len() {
        let mut f = zip.by_index(k).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.to_ascii_lowercase();
        if [".shp", ".dbf", ".prj"].iter().any(|e| name.ends_with(e)) {
            if files.len() >= max_files {
                return Err(format!(
                    "more than {max_files} shapefile members in the zip"
                ));
            }
            // Counted as they unpack (the sizes the zip states may lie).
            let cap = MAX_ZIP_MEMBER.min(left);
            let mut v = Vec::new();
            (&mut f)
                .take(cap + 1)
                .read_to_end(&mut v)
                .map_err(|e| e.to_string())?;
            if v.len() as u64 > MAX_ZIP_MEMBER {
                return Err(format!("{name} in the zip is larger than 2 GiB"));
            }
            if v.len() as u64 > left {
                return Err(format!(
                    "the shapefiles in the zip unpack to more than {} MiB together",
                    total >> 20
                ));
            }
            left -= v.len() as u64;
            files.insert(name, v);
        }
    }
    Ok(files)
}

/// `EPSG:4326` for a geographic WGS84 `.prj`; none otherwise (the line's
/// coordinates are assumed).
fn crs_of_prj(prj: Option<&[u8]>) -> Option<String> {
    let t = String::from_utf8_lossy(prj?).to_ascii_uppercase();
    (t.starts_with("GEOGCS") && t.contains("WGS")).then(|| "EPSG:4326".to_owned())
}

fn read_points(shp: &[u8], dbf: &[u8], options: &Options) -> Result<Neutral, String> {
    let geoms = read_shp(shp)?;
    let (columns, rows) = if dbf.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        read_dbf(dbf)?
    };
    let col = |names: &[&str]| {
        names
            .iter()
            .find_map(|n| columns.iter().position(|c| c.eq_ignore_ascii_case(n)))
    };
    let id = match options.get("id") {
        Some(k) => Some(col(&[k.as_str()]).ok_or_else(|| format!("no column \"{k}\""))?),
        None => col(&["id", "name", "structure"]),
    };
    let (kind, ext, orient) = (
        col(&["type"]),
        col(&["extension"]),
        col(&["orient_deg", "orientatio"]),
    );
    let mut out = Neutral::default();
    for (k, g) in geoms.into_iter().enumerate() {
        let cell = |c: Option<usize>| {
            c.and_then(|c| rows.get(k)?.get(c))
                .filter(|v| !v.is_empty())
                .cloned()
        };
        match g {
            Geometry::Point(p) => out.points.push(NeutralPoint {
                id: cell(id),
                position: p,
                structure_type: cell(kind),
                extension: cell(ext),
                orientation_deg: cell(orient).and_then(|v| v.parse().ok()),
            }),
            Geometry::Line(l) if out.route.is_empty() => out.route = l,
            Geometry::Line(_) => {}
        }
    }
    Ok(out)
}

impl Importer for Shapefile {
    fn id(&self) -> &str {
        "structures-shp"
    }
    fn description(&self) -> &str {
        "Structures from shapefile points (.shp, or zipped with .dbf), along a polyline route"
    }
    fn extension(&self) -> &str {
        "shp"
    }
    fn import(
        &mut self,
        data: &[u8],
        base: Option<&ohl_line::Line>,
        options: &Options,
    ) -> Result<ohl_line::Line, String> {
        crate::neutral::to_line(read(data, options)?, base, options)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    /// The files of a layer written a feature at a time are those written
    /// from a whole one in one piece, as before 2026-12-28, to the byte:
    /// 40 000 points (a table of 21 MB), lines, and nothing at all.
    #[test]
    fn a_feature_at_a_time_writes_the_same_zip() {
        let point = |k: usize| {
            let x = (k * 7919 % 100_003) as f64 / 7.0;
            let cells = vec![
                Cell::Text(format!("S{} é", k % 311)),
                Cell::Number(x),
                Cell::Text("a".repeat(k % 300)),
                Cell::Empty,
            ];
            (Geometry::Point([x, 1e6 - x, x / 9.0]), cells)
        };
        let line = |k: usize| {
            let at = |j: usize| [j as f64, k as f64, 0.5];
            let cells = vec![Cell::Empty, Cell::Number(1e300)];
            (Geometry::Line((0..k).map(at).collect()), cells)
        };
        let layer = |name, features| Layer {
            name,
            columns: vec![
                ("text", Kind::Text),
                ("number", Kind::Number),
                ("a longer name", Kind::Text),
                ("none", Kind::Number),
            ],
            features,
        };
        let layers = [
            layer("points", (0..40_000).map(point).collect()),
            layer("lines", (0..5).map(line).collect()),
            layer("structures", Vec::new()),
            layer("wires", Vec::new()),
        ];
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for l in &layers {
            // Their lengths and boxes are as the headers say.
            let (shp, shx) = shp_shx(l).unwrap();
            let length = |f: &[u8]| i32::from_be_bytes(f[24..28].try_into().unwrap()) as usize * 2;
            assert_eq!((length(&shp), length(&shx)), (shp.len(), shx.len()));
            let all = l.features.iter().flat_map(|(g, _)| points_of(g));
            let b: Vec<u8> = bounds(all).iter().flat_map(|v| v.to_le_bytes()).collect();
            assert_eq!(shp[36..84], b);
            assert_eq!(read_shp(&shp).unwrap().len(), l.features.len());
            let table = dbf(l).unwrap();
            let (head, row) = dbf_lengths(&fields(l));
            assert_eq!(table.len(), head + row * l.features.len() + 1);
            for (ext, bytes) in [
                ("shp", shp),
                ("shx", shx),
                ("dbf", table),
                ("cpg", b"UTF-8".to_vec()),
                ("prj", WGS84_PRJ.as_bytes().to_vec()),
            ] {
                zip.start_file(format!("{}.{ext}", l.name), opts).unwrap();
                zip.write_all(&bytes).unwrap();
            }
        }
        let whole = zip.finish().unwrap().into_inner();
        // (Not the bytes printed.)
        assert!(zip_layers(&layers, true).unwrap() == whole);
        // Into a file as into memory.
        let mut file = tempfile::tempfile().unwrap();
        let each: Vec<&dyn Features> = layers.iter().map(|l| l as _).collect();
        write_zip(&mut file, &each, Some(WGS84_PRJ)).unwrap();
        let mut read = Vec::new();
        io::Seek::rewind(&mut file).unwrap();
        file.read_to_end(&mut read).unwrap();
        assert!(read == whole);
        // Packed in many pieces: the same files in it.
        let small = write_zip_by(10_007, io::Cursor::new(Vec::new()), &each, Some(WGS84_PRJ));
        let unpacked = |zip: &[u8]| -> Vec<(String, Vec<u8>)> {
            let mut zip = zip::ZipArchive::new(io::Cursor::new(zip)).unwrap();
            (0..zip.len())
                .map(|k| {
                    let mut f = zip.by_index(k).unwrap();
                    let mut bytes = Vec::new();
                    f.read_to_end(&mut bytes).unwrap();
                    (f.name().unwrap().to_string(), bytes)
                })
                .collect()
        };
        assert!(unpacked(small.unwrap().get_ref()) == unpacked(&whole));
    }

    /// A `.shp` of one record with the given length word and content.
    fn shp_with(words: i32, content: &[u8]) -> Vec<u8> {
        let mut shp = Vec::new();
        header(&mut shp, POLYLINE_Z, 108 + content.len(), [0.0; 6]);
        shp.extend_from_slice(&1i32.to_be_bytes());
        shp.extend_from_slice(&words.to_be_bytes());
        shp.extend_from_slice(content);
        shp
    }

    /// A polyline record's content claiming `parts` parts and `n` points.
    fn polyline(parts: i32, n: i32) -> Vec<u8> {
        let mut c = POLYLINE_Z.to_le_bytes().to_vec();
        c.extend_from_slice(&[0; 32]);
        c.extend_from_slice(&parts.to_le_bytes());
        c.extend_from_slice(&n.to_le_bytes());
        c
    }

    /// M7 (security review 2026-10-26): the members of a zip unpack to a
    /// bounded size together, and only so many of them are read.
    /// A text of a dBASE table holds 254 bytes: one as long is written
    /// whole, a longer one ends with "…", never within a character (each
    /// "é" two bytes: 125 of them and the three bytes of the mark).
    #[test]
    fn a_text_too_long_for_the_table_is_seen_to_be_cut() {
        let texts = [
            "short",
            &"a".repeat(254),
            &"é".repeat(127),
            &"é".repeat(128),
        ];
        let layer = Layer {
            name: "x",
            columns: vec![("text", Kind::Text)],
            features: texts
                .iter()
                .map(|t| {
                    (
                        Geometry::Point([0.0; 3]),
                        vec![Cell::Text((*t).to_string())],
                    )
                })
                .collect(),
        };
        let (_, rows) = read_dbf(&dbf(&layer).unwrap()).unwrap();
        let read: Vec<&str> = rows.iter().map(|r| r[0].as_str()).collect();
        assert_eq!(read[..3], texts[..3]);
        assert_eq!(read[3], "é".repeat(125) + "…");
    }

    #[test]
    fn zip_members_are_bounded_together() {
        let zip = |members: &[(&str, usize)]| {
            let mut out = std::io::Cursor::new(Vec::new());
            let mut z = zip::ZipWriter::new(&mut out);
            for (name, n) in members {
                z.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                z.write_all(&vec![0u8; *n]).unwrap();
            }
            z.finish().unwrap();
            out.into_inner()
        };
        let data = zip(&[("a.shp", 600), ("a.dbf", 600), ("readme.txt", 5000)]);
        assert_eq!(zip_members(&data, 1200, 10).unwrap().len(), 2);
        let e = zip_members(&data, 1000, 10).unwrap_err();
        assert!(e.contains("together"), "{e}");
        let e = zip_members(&data, 5000, 1).unwrap_err();
        assert!(e.contains("members"), "{e}");
    }

    #[test]
    fn crafted_shp_records_error_cleanly() {
        // Negative and too long record lengths.
        assert!(read_shp(&shp_with(-1, &[])).is_err());
        assert!(read_shp(&shp_with(i32::MAX, &[])).is_err());
        // Billions of points, or a negative count, in a 44-byte record.
        for (parts, n) in [(1, i32::MAX), (1, -5), (i32::MAX, 1), (-1, 1)] {
            let c = polyline(parts, n);
            assert!(read_shp(&shp_with(c.len() as i32 / 2, &c)).is_err());
        }
    }

    /// A `.dbf` header: record count, header and record lengths.
    fn dbf_with(n: u32, header: u16, record: u16) -> Vec<u8> {
        let mut dbf = vec![0x03, 126, 10, 5];
        dbf.extend_from_slice(&n.to_le_bytes());
        dbf.extend_from_slice(&header.to_le_bytes());
        dbf.extend_from_slice(&record.to_le_bytes());
        dbf.extend_from_slice(&[0; 20]);
        dbf
    }

    #[test]
    fn crafted_dbf_errors_cleanly() {
        // Header length beyond the file, field descriptors cut short.
        let mut dbf = dbf_with(1, 4000, 10);
        dbf.extend_from_slice(&[b'A'; 40]);
        assert!(read_dbf(&dbf).is_err());
        // Billions of records claimed, none there (also of length 0).
        for record in [u16::MAX, 0] {
            let mut dbf = dbf_with(u32::MAX, 33, record);
            dbf.push(0x0d);
            assert!(read_dbf(&dbf).is_err());
        }
    }

    #[test]
    fn a_dbf_record_holds_a_byte_of_every_column() {
        // 100 columns, 60 000 records of one byte: 6 million texts of a
        // file of 63 kB.
        let mut dbf = dbf_with(60_000, 32 + 100 * 32 + 1, 1);
        dbf.extend(vec![b'A'; 100 * 32]);
        dbf.push(0x0d);
        dbf.extend(vec![b' '; 60_000]);
        let e = read_dbf(&dbf).unwrap_err();
        assert!(e.contains("columns"), "{e}");
    }

    #[test]
    fn crafted_zip_errors_cleanly() {
        // A zip whose .shp holds a polyline claiming billions of points.
        let c = polyline(1, i32::MAX);
        let shp = shp_with(c.len() as i32 / 2, &c);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("a.shp", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&shp).unwrap();
        let data = zip.finish().unwrap().into_inner();
        assert!(read(&data, &Options::default()).is_err());
    }
}
