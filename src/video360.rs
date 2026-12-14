//! 360° video: the pilot's seat as a sphere the viewer looks round in (YouTube,
//! a phone, a headset), for the approach trainer's video maker (approachvideo.rs,
//! `--video-view 360`).
//!
//! How each frame is made, and why that way:
//!
//! - **Six views from the pilot's eye, one after another.** Each is a whole
//!   frame of the game (game/frame.rs), the simulation held still between
//!   them, with its own camera: ahead, right, behind, left, up and down
//!   ([`Face`]), turned with the airframe (heading, pitch and roll) as a 360°
//!   camera bolted to the cockpit would be. Drawing each as an ordinary frame,
//!   rather than six views inside one, keeps everything that is worked out per
//!   camera (the scenery streamed and culled, the levels of detail, the gates
//!   projected) right for each view.
//! - **Square, a little wider than 90°.** A face is drawn [`Cube::size`] pixels
//!   square with a field of view of [`Cube::fov`], exactly 90° over its middle
//!   [`Cube::face`] pixels and a margin of [`Cube::margin`] on each side. What
//!   works from neighbouring pixels (ambient occlusion, bloom, the anti-aliasing
//!   of the scaled frame) runs short at a picture's edge; the margin keeps that
//!   edge out of what is used, and gives the resampling real pixels to blend
//!   with right up to the seam.
//! - **Made into one equirectangular frame here** ([`equirect`]), not by
//!   ffmpeg's `v360`: the face order and which way up each lies stay in this
//!   file, tested against the renderer's own camera maths; the margins are used
//!   (v360 would be handed cropped faces and stop at their edges); and the
//!   encoder is fed frames as for a flat video. Each output pixel is the mean of
//!   four bilinear samples (a face's edge holds twice the pixels per degree of
//!   its middle, which a single sample would alias). It costs a fraction of a
//!   second a frame on the CPU, beside seconds for the six views.
//! - **Tagged as spherical after encoding** ([`tag`]): ffmpeg 6.1 writes the
//!   MP4's spherical boxes only when its input already carries them, and has no
//!   option to add them. Both of Google's forms are written into the video
//!   track: Spherical Video V1 (an `uuid` box with the GSpherical XML, what
//!   YouTube's own injector writes) and V2 (`st3d` and `sv3d` in the sample
//!   entry, which ffmpeg, VLC and most players read). Mono only.

use glam::{DMat3, DQuat, DVec3};
use std::f64::consts::{FRAC_PI_2, PI};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

// ---------------------------------------------------------------- the six views

/// One of the six views, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Ahead,
    Right,
    Behind,
    Left,
    Up,
    Down,
}

impl Face {
    pub const ALL: [Face; 6] = [Face::Ahead, Face::Right, Face::Behind, Face::Left, Face::Up, Face::Down];

    /// The view's turn from looking ahead, in the body frame (+X right, +Y up,
    /// -Z ahead). The four round the horizon are upright; up has the tail at
    /// its top (the head tipped back), down the nose (the head bowed).
    pub fn rot(self) -> DQuat {
        match self {
            Face::Ahead => DQuat::IDENTITY,
            Face::Right => DQuat::from_rotation_y(-FRAC_PI_2),
            Face::Behind => DQuat::from_rotation_y(PI),
            Face::Left => DQuat::from_rotation_y(FRAC_PI_2),
            Face::Up => DQuat::from_rotation_x(FRAC_PI_2),
            Face::Down => DQuat::from_rotation_x(-FRAC_PI_2),
        }
    }

    #[cfg(test)]
    pub fn name(self) -> &'static str {
        match self {
            Face::Ahead => "ahead",
            Face::Right => "right",
            Face::Behind => "behind",
            Face::Left => "left",
            Face::Up => "up",
            Face::Down => "down",
        }
    }

    /// The face a direction (body frame) is nearest the middle of. ([`equirect`]
    /// does the same, in its own loop.)
    #[cfg(test)]
    pub fn of(d: DVec3) -> Face {
        let a = d.abs();
        if a.z >= a.x && a.z >= a.y {
            if d.z <= 0.0 { Face::Ahead } else { Face::Behind }
        } else if a.x >= a.y {
            if d.x > 0.0 { Face::Right } else { Face::Left }
        } else if d.y > 0.0 {
            Face::Up
        } else {
            Face::Down
        }
    }
}

/// The camera of a view in the world: which way it looks and which way is up,
/// for an aircraft at attitude `plane_rot` (body to world).
pub fn view(plane_rot: DQuat, face: Face) -> (DVec3, DVec3) {
    let r = plane_rot * face.rot();
    (r * DVec3::NEG_Z, r * DVec3::Y)
}

/// The size of the views for a video `width` pixels wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cube {
    /// The 90° middle of a view (pixels): about the equirectangular frame's
    /// width over π, so that the middle of a face has the frame's own pixels
    /// to the degree.
    pub face: u32,
    /// Drawn on each side beyond the 90°, and not used but to blend with.
    pub margin: u32,
    /// The square drawn: `face + 2 margin`.
    pub size: u32,
}

impl Cube {
    pub fn for_width(width: u32) -> Cube {
        let face = ((width as f64 / PI / 2.0).ceil() as u32 * 2).max(16);
        let margin = face.div_ceil(16);
        Cube { face, margin, size: face + 2 * margin }
    }

    /// The field of view each view is drawn with, across and up and down (rad):
    /// exactly 90° over the middle `face` pixels.
    pub fn fov(&self) -> f64 {
        2.0 * (self.size as f64 / self.face as f64).atan()
    }

    /// Where a direction in a view's camera space (-Z ahead, +X right, +Y up)
    /// falls in its drawn square, in pixels from the top left (pixel `i`
    /// covers `i..i+1`). None behind the camera. ([`equirect`] does the same, in
    /// its own loop.)
    #[cfg(test)]
    pub fn pixel(&self, c: DVec3) -> Option<(f64, f64)> {
        if c.z >= -1e-12 {
            return None;
        }
        let k = 0.5 * self.face as f64 / -c.z;
        let mid = 0.5 * self.size as f64;
        Some((mid + c.x * k, mid - c.y * k))
    }
}

/// The direction (body frame) at `(u, v)` of an equirectangular frame, both 0
/// to 1 from the top left: ahead in the middle, the right to the right, behind
/// at both edges, straight up along the top. ([`equirect`] does the same, in its own loop.)
#[cfg(test)]
pub fn equirect_dir(u: f64, v: f64) -> DVec3 {
    let lon = (u - 0.5) * 2.0 * PI;
    let lat = (0.5 - v) * PI;
    DVec3::new(lat.cos() * lon.sin(), lat.sin(), -lat.cos() * lon.cos())
}

/// Where a direction (body frame) is drawn: its face, and the pixel there.
#[cfg(test)]
pub fn face_pixel(cube: &Cube, d: DVec3) -> (Face, f64, f64) {
    let f = Face::of(d);
    let c = f.rot().inverse() * d;
    let (x, y) = cube.pixel(c).unwrap_or((0.0, 0.0));
    (f, x, y)
}

/// The six views (RGBA, `cube.size` square, in [`Face::ALL`]'s order) made into one
/// equirectangular frame `w` by `h`, on all the cores.
pub fn equirect(faces: &[image::RgbaImage], cube: &Cube, w: u32, h: u32) -> image::RgbImage {
    assert_eq!(faces.len(), 6, "six views");
    let n = cube.size as usize;
    assert!(faces.iter().all(|f| f.width() as usize == n && f.height() as usize == n), "views {n} square");
    // the turn from the body frame into each view's camera, rows
    let m: Vec<[[f32; 3]; 3]> = Face::ALL
        .iter()
        .map(|f| {
            let t = DMat3::from_quat(f.rot().inverse()).transpose();
            [t.x_axis, t.y_axis, t.z_axis].map(|r| [r.x as f32, r.y as f32, r.z as f32])
        })
        .collect();
    // four samples a pixel, at its quarters: the sines and cosines of their longitudes and latitudes
    let (wf, hf) = (w as f64, h as f64);
    let lon: Vec<(f32, f32)> = (0..2 * w as usize).map(|k| (((k as f64 + 0.5) / (2.0 * wf) - 0.5) * 2.0 * PI).sin_cos()).map(|(s, c)| (s as f32, c as f32)).collect();
    let lat: Vec<(f32, f32)> = (0..2 * h as usize).map(|k| ((0.5 - (k as f64 + 0.5) / (2.0 * hf)) * PI).sin_cos()).map(|(s, c)| (s as f32, c as f32)).collect();
    let half = 0.5 * cube.face as f32;
    let mid = 0.5 * cube.size as f32;
    let raws: Vec<&[u8]> = faces.iter().map(|f| f.as_raw().as_slice()).collect();
    let sample = |d: [f32; 3]| -> [f32; 3] {
        let (ax, ay, az) = (d[0].abs(), d[1].abs(), d[2].abs());
        let f = if az >= ax && az >= ay {
            if d[2] <= 0.0 { 0 } else { 2 }
        } else if ax >= ay {
            if d[0] > 0.0 { 1 } else { 3 }
        } else if d[1] > 0.0 {
            4
        } else {
            5
        };
        let r = &m[f];
        let c = [0, 1, 2].map(|i| r[i][0] * d[0] + r[i][1] * d[1] + r[i][2] * d[2]);
        let k = half / -c[2].min(-1e-6);
        // (pixel centres at i + 0.5)
        let x = (mid + c[0] * k - 0.5).clamp(0.0, (n - 1) as f32);
        let y = (mid - c[1] * k - 0.5).clamp(0.0, (n - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(n - 1), (y0 + 1).min(n - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = raws[f];
        let at = |xx: usize, yy: usize, ch: usize| p[(yy * n + xx) * 4 + ch] as f32;
        [0, 1, 2].map(|ch| {
            let a = at(x0, y0, ch) + (at(x1, y0, ch) - at(x0, y0, ch)) * fx;
            let b = at(x0, y1, ch) + (at(x1, y1, ch) - at(x0, y1, ch)) * fx;
            a + (b - a) * fy
        })
    };
    let mut out = image::RgbImage::new(w, h);
    let row_bytes = w as usize * 3;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let rows_each = (h as usize).div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (chunk, buf) in out.chunks_mut(rows_each * row_bytes).enumerate() {
            let (lon, lat, sample) = (&lon, &lat, &sample);
            s.spawn(move || {
                for (r, row) in buf.chunks_mut(row_bytes).enumerate() {
                    let j = chunk * rows_each + r;
                    for (i, px) in row.chunks_mut(3).enumerate() {
                        let mut acc = [0.0f32; 3];
                        for (sj, si) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                            let (sl, cl) = lat[2 * j + sj];
                            let (so, co) = lon[2 * i + si];
                            let v = sample([cl * so, sl, -cl * co]);
                            for ch in 0..3 {
                                acc[ch] += v[ch];
                            }
                        }
                        for ch in 0..3 {
                            px[ch] = (acc[ch] * 0.25).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            });
        }
    });
    out
}

// ---------------------------------------------------------------- the MP4's spherical boxes

/// Spherical Video V1's box type (an `uuid` box in the video track).
pub const V1_UUID: [u8; 16] = [0xff, 0xcc, 0x82, 0x63, 0xf8, 0x55, 0x4a, 0x93, 0x88, 0x14, 0x58, 0x7a, 0x02, 0x52, 0x1f, 0xdd];
/// Who made it, as both forms say.
const SOFTWARE: &str = "Fable Flight";

/// V1's XML (github.com/google/spatial-media, docs/spherical-video-rfc.md).
pub fn v1_xml() -> String {
    format!(
        "<?xml version=\"1.0\"?><rdf:SphericalVideo xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" xmlns:GSpherical=\"http://ns.google.com/videos/1.0/spherical/\"><GSpherical:Spherical>true</GSpherical:Spherical><GSpherical:Stitched>true</GSpherical:Stitched><GSpherical:StitchingSoftware>{SOFTWARE}</GSpherical:StitchingSoftware><GSpherical:ProjectionType>equirectangular</GSpherical:ProjectionType></rdf:SphericalVideo>"
    )
}

fn mk_box(typ: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + body.len());
    b.extend_from_slice(&(8 + body.len() as u32).to_be_bytes());
    b.extend_from_slice(typ);
    b.extend_from_slice(body);
    b
}

/// A box with a version and flags (all zero here).
fn full_box(typ: &[u8; 4], body: &[u8]) -> Vec<u8> {
    mk_box(typ, &[&[0u8; 4][..], body].concat())
}

/// V1: the `uuid` box that goes into the video's `trak`.
pub fn v1_box() -> Vec<u8> {
    mk_box(b"uuid", &[&V1_UUID[..], v1_xml().as_bytes()].concat())
}

/// V2 (github.com/google/spatial-media, docs/spherical-video-v2-rfc.md): mono
/// (`st3d`), equirectangular over the whole sphere, no turn (`sv3d`); they go
/// into the video's sample entry.
pub fn v2_boxes() -> Vec<u8> {
    let st3d = full_box(b"st3d", &[0]);
    let svhd = full_box(b"svhd", &[SOFTWARE.as_bytes(), &[0]].concat());
    let prhd = full_box(b"prhd", &[0u8; 12]);
    let equi = full_box(b"equi", &[0u8; 16]);
    let proj = mk_box(b"proj", &[prhd, equi].concat());
    let sv3d = mk_box(b"sv3d", &[svhd, proj].concat());
    [st3d, sv3d].concat()
}

/// A box in a buffer: where it starts, its whole size, its header's, its type.
#[derive(Clone, Copy, Debug)]
struct Bx {
    start: usize,
    size: usize,
    hdr: usize,
    typ: [u8; 4],
}

impl Bx {
    fn end(&self) -> usize {
        self.start + self.size
    }
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be64(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The box at `at`, within `end`.
fn parse_box(b: &[u8], at: usize, end: usize) -> Option<Bx> {
    let size = be32(b, at)? as usize;
    let typ: [u8; 4] = b.get(at + 4..at + 8)?.try_into().ok()?;
    let (size, hdr) = match size {
        0 => (end - at, 8),
        1 => (be64(b, at + 8)? as usize, 16),
        s => (s, 8),
    };
    (size >= hdr && at + size <= end).then_some(Bx { start: at, size, hdr, typ })
}

/// Where a box's children start, past its header (and its own fields), for the boxes looked into.
fn child_offset(typ: &[u8; 4]) -> Option<usize> {
    match typ {
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"edts" | b"dinf" | b"udta" | b"sv3d" | b"proj" => Some(0),
        b"stsd" => Some(8),
        // the visual sample entries: 78 bytes of their own before their boxes
        b"avc1" | b"avc3" | b"hvc1" | b"hev1" | b"mp4v" | b"av01" | b"vp09" => Some(78),
        _ => None,
    }
}

fn children(b: &[u8], p: &Bx) -> Vec<Bx> {
    let Some(off) = child_offset(&p.typ) else { return Vec::new() };
    let mut v = Vec::new();
    let mut at = p.start + p.hdr + off;
    while at + 8 <= p.end() {
        let Some(c) = parse_box(b, at, p.end()) else { break };
        at = c.end();
        v.push(c);
    }
    v
}

fn child(b: &[u8], p: &Bx, typ: &[u8; 4]) -> Option<Bx> {
    children(b, p).into_iter().find(|c| &c.typ == typ)
}

/// The video track in a `moov` (at the buffer's start): the boxes from `moov`
/// down to its first sample entry.
fn video_path(b: &[u8]) -> Option<Vec<Bx>> {
    let moov = parse_box(b, 0, b.len()).filter(|m| &m.typ == b"moov")?;
    for trak in children(b, &moov).into_iter().filter(|c| &c.typ == b"trak") {
        let Some(mdia) = child(b, &trak, b"mdia") else { continue };
        let Some(hdlr) = child(b, &mdia, b"hdlr") else { continue };
        if b.get(hdlr.start + hdlr.hdr + 8..hdlr.start + hdlr.hdr + 12) != Some(b"vide") {
            continue;
        }
        let minf = child(b, &mdia, b"minf")?;
        let stbl = child(b, &minf, b"stbl")?;
        let stsd = child(b, &stbl, b"stsd")?;
        let entry = children(b, &stsd).into_iter().next()?;
        return Some(vec![moov, trak, mdia, minf, stbl, stsd, entry]);
    }
    None
}

/// `data` put into `buf` at `at`, inside each of `boxes`, their sizes grown with it.
fn insert(buf: &mut Vec<u8>, boxes: &[Bx], at: usize, data: &[u8]) -> Result<(), String> {
    for bx in boxes {
        if bx.hdr == 16 {
            let s = be64(buf, bx.start + 8).ok_or("a box cut short")? + data.len() as u64;
            buf[bx.start + 8..bx.start + 16].copy_from_slice(&s.to_be_bytes());
        } else {
            let s = u32::try_from(bx.size + data.len()).map_err(|_| "a box too large to grow")?;
            buf[bx.start..bx.start + 4].copy_from_slice(&s.to_be_bytes());
        }
    }
    buf.splice(at..at, data.iter().copied());
    Ok(())
}

/// What a file says about its projection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spherical {
    /// V1: the XML's projection type, when the `uuid` box says it is spherical.
    pub v1: Option<String>,
    /// V2: the projection in `sv3d` (`equirectangular`, `cubemap`, `mesh`).
    pub v2: Option<String>,
    /// V2: `st3d`'s stereo mode (0 mono).
    pub stereo: Option<u8>,
}

impl Spherical {
    /// Both forms say equirectangular, and mono.
    pub fn is_equirect(&self) -> bool {
        self.v1.as_deref() == Some("equirectangular") && self.v2.as_deref() == Some("equirectangular") && self.stereo == Some(0)
    }
}

/// What the video track of a `moov` says (V1 and V2).
fn read_moov(b: &[u8]) -> Spherical {
    let mut s = Spherical::default();
    let Some(path) = video_path(b) else { return s };
    let (trak, entry) = (path[1], path[6]);
    for u in children(b, &trak).into_iter().filter(|c| &c.typ == b"uuid") {
        let body = &b[u.start + u.hdr..u.end()];
        if body.len() > 16 && body[..16] == V1_UUID {
            let xml = String::from_utf8_lossy(&body[16..]);
            let tag = |name: &str| xml.split(&format!("<GSpherical:{name}>")).nth(1).and_then(|r| r.split('<').next()).map(|v| v.trim().to_string());
            if tag("Spherical").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
                s.v1 = tag("ProjectionType");
            }
        }
    }
    if let Some(st3d) = child(b, &entry, b"st3d") {
        s.stereo = b.get(st3d.start + st3d.hdr + 4).copied();
    }
    if let Some(proj) = child(b, &entry, b"sv3d").and_then(|sv| child(b, &sv, b"proj")) {
        let kinds = children(b, &proj);
        s.v2 = kinds.iter().find_map(|k| match &k.typ {
            b"equi" => Some("equirectangular".to_string()),
            b"cbmp" => Some("cubemap".to_string()),
            b"mshp" => Some("mesh".to_string()),
            _ => None,
        });
    }
    s
}

/// The `moov` with the spherical boxes in its video track; None when they are there already.
fn tag_moov(moov: &[u8]) -> Result<Option<Vec<u8>>, String> {
    let had = read_moov(moov);
    if had.v1.is_some() || had.v2.is_some() {
        return Ok(None);
    }
    let mut b = moov.to_vec();
    // V2, at the end of the sample entry, inside everything down to it
    let path = video_path(&b).ok_or("no video track")?;
    let entry = path[6];
    if child_offset(&entry.typ).is_none() {
        return Err(format!("the video's sample entry '{}' is not one this knows", String::from_utf8_lossy(&entry.typ)));
    }
    insert(&mut b, &path, entry.end(), &v2_boxes())?;
    // V1, at the end of the track
    let path = video_path(&b).ok_or("no video track")?;
    let trak = path[1];
    insert(&mut b, &path[..2], trak.end(), &v1_box())?;
    Ok(Some(b))
}

/// The chunk offsets (`stco`, `co64`) at or past `from` moved on by `delta`.
fn shift_offsets(b: &mut [u8], p: &Bx, from: u64, delta: u64) -> Result<(), String> {
    for c in children(b, p) {
        match &c.typ {
            b"stco" | b"co64" => {
                let wide = &c.typ == b"co64";
                let n = be32(b, c.start + c.hdr + 4).ok_or("a chunk table cut short")? as usize;
                let first = c.start + c.hdr + 8;
                let w = if wide { 8 } else { 4 };
                if first + n * w > c.end() {
                    return Err("a chunk table runs past its box".into());
                }
                for k in 0..n {
                    let at = first + k * w;
                    if wide {
                        let o = be64(b, at).unwrap_or(0);
                        if o >= from {
                            b[at..at + 8].copy_from_slice(&(o + delta).to_be_bytes());
                        }
                    } else {
                        let o = be32(b, at).unwrap_or(0) as u64;
                        if o >= from {
                            let v = u32::try_from(o + delta).map_err(|_| "a chunk offset past 4 GB in a 32-bit table")?;
                            b[at..at + 4].copy_from_slice(&v.to_be_bytes());
                        }
                    }
                }
            }
            _ if child_offset(&c.typ) == Some(0) => shift_offsets(b, &c, from, delta)?,
            _ => {}
        }
    }
    Ok(())
}

/// The file's top-level boxes: type, start, size.
fn top_level(f: &mut std::fs::File) -> Result<Vec<([u8; 4], u64, u64)>, String> {
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut v = Vec::new();
    let mut at = 0u64;
    while at + 8 <= len {
        let mut h = [0u8; 16];
        f.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let got = f.read(&mut h).map_err(|e| e.to_string())?;
        if got < 8 {
            break;
        }
        let typ: [u8; 4] = h[4..8].try_into().unwrap_or_default();
        let size = match u32::from_be_bytes(h[0..4].try_into().unwrap_or_default()) {
            0 => len - at,
            1 if got >= 16 => u64::from_be_bytes(h[8..16].try_into().unwrap_or_default()),
            1 => return Err("a box cut short".into()),
            s => s as u64,
        };
        if size < 8 || at + size > len {
            return Err(format!("a box '{}' runs past the end of the file", String::from_utf8_lossy(&typ)));
        }
        v.push((typ, at, size));
        at += size;
    }
    Ok(v)
}

fn read_box(f: &mut std::fs::File, start: u64, size: u64) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; usize::try_from(size).map_err(|_| "a moov too large")?];
    f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    f.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

/// What an MP4 says about its projection.
pub fn read(path: &Path) -> Result<Spherical, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let top = top_level(&mut f)?;
    let (_, start, size) = top.iter().find(|b| &b.0 == b"moov").copied().ok_or("no moov box")?;
    Ok(read_moov(&read_box(&mut f, start, size)?))
}

/// Tags an MP4 as a mono equirectangular 360° video (V1 and V2, see the top of
/// this file), in place: the file is written anew beside it and put in its
/// place. Nothing is done to a file tagged already.
pub fn tag(path: &Path) -> Result<(), String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let top = top_level(&mut f)?;
    let moovs: Vec<_> = top.iter().filter(|b| &b.0 == b"moov").collect();
    let &&(_, start, size) = moovs.first().ok_or("no moov box")?;
    if moovs.len() > 1 {
        return Err("more than one moov box".into());
    }
    let old = read_box(&mut f, start, size)?;
    let Some(mut new) = tag_moov(&old)? else { return Ok(()) };
    // (the data past the moov moves on by what it grew)
    let delta = (new.len() - old.len()) as u64;
    let moov = parse_box(&new, 0, new.len()).ok_or("the new moov box")?;
    shift_offsets(&mut new, &moov, start + size, delta)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "video.mp4".into());
    let tmp = path.with_file_name(format!(".{name}.tagging"));
    let result = (|| -> Result<(), String> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?);
        f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        std::io::copy(&mut (&mut f).take(start), &mut out).map_err(|e| e.to_string())?;
        out.write_all(&new).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(start + size)).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut out).map_err(|e| e.to_string())?;
        let out = out.into_inner().map_err(|e| e.to_string())?;
        out.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: DVec3, b: DVec3) -> bool {
        (a - b).length() < 1e-9
    }

    /// Each view looks where it should, with the aircraft turned, pitched and rolled:
    /// the cube turns with the airframe, ahead along the nose.
    #[test]
    fn the_views_turn_with_the_aircraft() {
        let level = DQuat::IDENTITY;
        assert!(close(view(level, Face::Ahead).0, DVec3::NEG_Z) && close(view(level, Face::Ahead).1, DVec3::Y));
        assert!(close(view(level, Face::Right).0, DVec3::X) && close(view(level, Face::Left).0, DVec3::NEG_X));
        assert!(close(view(level, Face::Behind).0, DVec3::Z));
        assert!(close(view(level, Face::Up).0, DVec3::Y) && close(view(level, Face::Up).1, DVec3::Z));
        assert!(close(view(level, Face::Down).0, DVec3::NEG_Y) && close(view(level, Face::Down).1, DVec3::NEG_Z));
        // heading 75°, 10° nose up, 30° right wing down (the game's body frame: yaw about +Y, pitch about +X, roll about -Z)
        let rot = DQuat::from_rotation_y(-75f64.to_radians()) * DQuat::from_rotation_x(10f64.to_radians()) * DQuat::from_rotation_z(-30f64.to_radians());
        let (fwd, right, up) = (rot * DVec3::NEG_Z, rot * DVec3::X, rot * DVec3::Y);
        assert!(fwd.y > 0.17 && right.y < -0.4, "pitched up, rolled right: {fwd} {right}");
        let want = [(Face::Ahead, fwd, up), (Face::Right, right, up), (Face::Behind, -fwd, up), (Face::Left, -right, up), (Face::Up, up, -fwd), (Face::Down, -up, fwd)];
        for (f, d, u) in want {
            let (vd, vu) = view(rot, f);
            assert!(close(vd, d) && close(vu, u), "{}: {vd} {vu}, wanted {d} {u}", f.name());
        }
        // the six cover every direction once: each face's middle is its own, its corners a tie
        for f in Face::ALL {
            assert_eq!(Face::of(f.rot() * DVec3::NEG_Z), f);
        }
    }

    #[test]
    fn cube_sizes_and_field_of_view() {
        let c = Cube::for_width(3840);
        assert_eq!((c.face, c.margin, c.size), (1224, 77, 1378));
        assert!(c.face as f64 >= 3840.0 / PI && c.size % 2 == 0);
        let c6 = Cube::for_width(5760);
        assert!(c6.size <= 2880 && c6.face as f64 >= 5760.0 / PI);
        let c2 = Cube::for_width(1920);
        assert_eq!(c2.face, 612);
        // the drawn square is wider than 90°, by exactly its margin
        let fov = c.fov();
        assert!(fov > FRAC_PI_2 && fov < 100f64.to_radians(), "{}", fov.to_degrees());
        let (x, y) = c.pixel(DVec3::new(1.0, 1.0, -1.0)).unwrap();
        assert!((x - (c.margin + c.face) as f64).abs() < 1e-9 && (y - c.margin as f64).abs() < 1e-9);
        let (x, _) = c.pixel(DVec3::new((fov / 2.0).tan(), 0.0, -1.0)).unwrap();
        assert!((x - c.size as f64).abs() < 1e-6);
        assert!(c.pixel(DVec3::Z).is_none());
    }

    /// The equirectangular frame: ahead in the middle, right a quarter round to the
    /// right, behind at both edges, up along the top; every direction lands inside
    /// its face's 90° middle and comes back from its pixel.
    #[test]
    fn equirect_directions_and_faces() {
        let c = Cube::for_width(3840);
        assert!(close(equirect_dir(0.5, 0.5), DVec3::NEG_Z));
        assert!(close(equirect_dir(0.75, 0.5), DVec3::X) && close(equirect_dir(0.25, 0.5), DVec3::NEG_X));
        assert!(close(equirect_dir(0.0, 0.5), DVec3::Z) && close(equirect_dir(1.0, 0.5), DVec3::Z));
        assert!(close(equirect_dir(0.3, 0.0), DVec3::Y) && close(equirect_dir(0.9, 1.0), DVec3::NEG_Y));
        let mid = c.size as f64 / 2.0;
        for (u, v, f) in [(0.5, 0.5, Face::Ahead), (0.75, 0.5, Face::Right), (0.0, 0.5, Face::Behind), (0.25, 0.5, Face::Left), (0.5, 0.0, Face::Up), (0.5, 1.0, Face::Down)] {
            let (got, x, y) = face_pixel(&c, equirect_dir(u, v));
            assert_eq!(got, f);
            assert!((x - mid).abs() < 1e-6 && (y - mid).abs() < 1e-6, "{}: {x} {y}", f.name());
        }
        // up from ahead is towards the top of the ahead view; on the up view, the nose is at the bottom
        let (_, _, y) = face_pixel(&c, equirect_dir(0.5, 0.4));
        assert!(y < mid);
        let (f, _, y) = face_pixel(&c, equirect_dir(0.5, 0.1));
        assert!(f == Face::Up && y > mid);
        let (lo, hi) = (c.margin as f64 - 1e-9, (c.margin + c.face) as f64 + 1e-9);
        for k in 0..20_000 {
            let (u, v) = ((k as f64 * 0.618_033_988_7).fract(), (k as f64 * 0.414_213_562_3).fract());
            let d = equirect_dir(u, v);
            let (f, x, y) = face_pixel(&c, d);
            assert!((lo..=hi).contains(&x) && (lo..=hi).contains(&y), "{u} {v}: {} {x} {y}", f.name());
            let mid = c.size as f64 / 2.0;
            let back = (f.rot() * DVec3::new((x - mid) / (c.face as f64 / 2.0), (mid - y) / (c.face as f64 / 2.0), -1.0)).normalize();
            assert!(close(back, d), "{back} {d}");
        }
    }

    /// The whole way, as the game draws it: each view drawn through the renderer's
    /// own camera (`look_to`, `perspective_rev`, as game/frame.rs builds it from
    /// `view`) with the aircraft rolled and pitched, each pixel painted with the
    /// world direction it sees; the frame made of them shows every pixel's own
    /// direction, turned into the body frame: no seam, no face upside down.
    #[test]
    fn equirect_from_views_drawn_as_the_renderer_draws_them() {
        let (w, h) = (256u32, 128u32);
        let c = Cube::for_width(w);
        let rot = DQuat::from_rotation_y(0.7) * DQuat::from_rotation_x(-0.2) * DQuat::from_rotation_z(0.5);
        let paint = |d: DVec3| [0, 1, 2].map(|i| ((d[i] * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8);
        let faces: Vec<image::RgbaImage> = Face::ALL
            .iter()
            .map(|&f| {
                let (dir, up) = view(rot, f);
                let vp = crate::perspective_rev(c.fov() as f32, 1.0, 0.1) * crate::look_to(glam::Vec3::ZERO, dir.as_vec3(), up.as_vec3());
                let inv = vp.inverse();
                image::RgbaImage::from_fn(c.size, c.size, |i, j| {
                    let ndc = glam::Vec2::new((i as f32 + 0.5) / c.size as f32 * 2.0 - 1.0, 1.0 - (j as f32 + 0.5) / c.size as f32 * 2.0);
                    let p = inv * glam::Vec4::new(ndc.x, ndc.y, 0.5, 1.0);
                    let world = (p.truncate() / p.w).as_dvec3().normalize();
                    let [r, g, b] = paint(rot.inverse() * world);
                    image::Rgba([r, g, b, 255])
                })
            })
            .collect();
        let out = equirect(&faces, &c, w, h);
        let mut worst = 0i32;
        for j in 4..h - 4 {
            for i in 0..w {
                let d = equirect_dir((i as f64 + 0.5) / w as f64, (j as f64 + 0.5) / h as f64);
                let want = paint(d);
                let got = out.get_pixel(i, j).0;
                for ch in 0..3 {
                    worst = worst.max((got[ch] as i32 - want[ch] as i32).abs());
                }
            }
        }
        // (a pixel's four samples spread over its width: the colour moves ~3 levels a pixel here)
        assert!(worst <= 4, "worst {worst}");
        // and the six views told apart: flat colours land where they belong
        let flat: Vec<image::RgbaImage> = (0..6u8).map(|k| image::RgbaImage::from_pixel(c.size, c.size, image::Rgba([k * 40, 0, 0, 255]))).collect();
        let out = equirect(&flat, &c, w, h);
        let at = |u: f64, v: f64| out.get_pixel(((u * w as f64) as u32).min(w - 1), ((v * h as f64) as u32).min(h - 1)).0[0] / 40;
        assert_eq!([at(0.5, 0.5), at(0.75, 0.5), at(0.01, 0.5), at(0.25, 0.5), at(0.5, 0.02), at(0.5, 0.98)], [0, 1, 2, 3, 4, 5]);
    }

    // ---- the MP4 boxes

    fn bx(typ: &[u8; 4], body: &[u8]) -> Vec<u8> {
        mk_box(typ, body)
    }

    /// A small MP4 by hand: ftyp, a moov with a video and a sound track (each with
    /// a chunk table), then the mdat; or the moov after the mdat.
    fn little_mp4(moov_first: bool, wide: bool) -> (Vec<u8>, Vec<u8>) {
        let samples: Vec<u8> = (0..200u32).map(|i| (i * 7 % 251) as u8).collect();
        let ftyp = bx(b"ftyp", b"isom\0\0\x02\0isomiso2avc1mp41");
        let build = |chunk0: u64| -> Vec<u8> {
            let table = |offs: &[u64]| -> Vec<u8> {
                if wide {
                    full_box(b"co64", &[&(offs.len() as u32).to_be_bytes()[..], &offs.iter().flat_map(|o| o.to_be_bytes()).collect::<Vec<u8>>()].concat())
                } else {
                    full_box(b"stco", &[&(offs.len() as u32).to_be_bytes()[..], &offs.iter().flat_map(|o| (*o as u32).to_be_bytes()).collect::<Vec<u8>>()].concat())
                }
            };
            let hdlr = |kind: &[u8; 4]| full_box(b"hdlr", &[&[0u8; 4][..], kind, &[0u8; 12], b"Handler\0"].concat());
            let avcc = bx(b"avcC", &[1, 100, 0, 31, 0xff, 0xe0]);
            let avc1 = bx(b"avc1", &[&[0u8; 6][..], &[0, 1], &[0u8; 16], &64u16.to_be_bytes(), &32u16.to_be_bytes(), &[0, 0x48, 0, 0, 0, 0x48, 0, 0], &[0u8; 4], &[0, 1], &[0u8; 32], &[0, 0x18, 0xff, 0xff], &avcc].concat());
            let stsd_v = full_box(b"stsd", &[&1u32.to_be_bytes()[..], &avc1].concat());
            let mp4a = bx(b"mp4a", &[0u8; 28]);
            let stsd_a = full_box(b"stsd", &[&1u32.to_be_bytes()[..], &mp4a].concat());
            let trak = |kind: &[u8; 4], stsd: &[u8], offs: &[u64]| bx(b"trak", &[bx(b"tkhd", &[0u8; 84]), bx(b"mdia", &[bx(b"mdhd", &[0u8; 24]), hdlr(kind), bx(b"minf", &[bx(b"vmhd", &[0u8; 12]), bx(b"stbl", &[stsd.to_vec(), table(offs)].concat())].concat())].concat())].concat());
            bx(b"moov", &[bx(b"mvhd", &[0u8; 100]), trak(b"vide", &stsd_v, &[chunk0, chunk0 + 100]), trak(b"soun", &stsd_a, &[chunk0 + 50, chunk0 + 150])].concat())
        };
        let mdat = bx(b"mdat", &samples);
        let file = if moov_first {
            let moov_len = build(0).len() as u64;
            let chunk0 = ftyp.len() as u64 + moov_len + 8;
            [ftyp.clone(), build(chunk0), mdat].concat()
        } else {
            let chunk0 = ftyp.len() as u64 + 8;
            [ftyp.clone(), mdat, build(chunk0)].concat()
        };
        (file, samples)
    }

    /// Each track's chunks, read through its chunk table.
    fn chunks(file: &[u8]) -> Vec<Vec<u8>> {
        let mut f = Vec::new();
        let mut at = 0;
        while at + 8 <= file.len() {
            let b = parse_box(file, at, file.len()).unwrap();
            if &b.typ == b"moov" {
                let m = &file[b.start..b.end()];
                let moov = parse_box(m, 0, m.len()).unwrap();
                for trak in children(m, &moov).into_iter().filter(|c| &c.typ == b"trak") {
                    let stbl = [b"mdia", b"minf", b"stbl"].iter().fold(trak, |p, t| child(m, &p, t).unwrap());
                    let t = children(m, &stbl).into_iter().find(|c| &c.typ == b"stco" || &c.typ == b"co64").unwrap();
                    let n = be32(m, t.start + 12).unwrap() as usize;
                    for k in 0..n {
                        let o = if &t.typ == b"co64" { be64(m, t.start + 16 + 8 * k).unwrap() } else { be32(m, t.start + 16 + 4 * k).unwrap() as u64 } as usize;
                        f.push(file[o..o + 50].to_vec());
                    }
                }
            }
            at = b.end();
        }
        f
    }

    #[test]
    fn spherical_boxes_written_and_read_back() {
        let dir = std::env::temp_dir().join(format!("fablegame-360-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (moov_first, wide) in [(true, false), (false, false), (true, true)] {
            let (file, samples) = little_mp4(moov_first, wide);
            let before = chunks(&file);
            assert_eq!(before[0], samples[0..50]);
            let p = dir.join(format!("t-{moov_first}-{wide}.mp4"));
            std::fs::write(&p, &file).unwrap();
            assert_eq!(read(&p).unwrap(), Spherical::default());
            tag(&p).unwrap();
            let s = read(&p).unwrap();
            assert!(s.is_equirect(), "{s:?}");
            let tagged = std::fs::read(&p).unwrap();
            assert_eq!(tagged.len(), file.len() + v1_box().len() + v2_boxes().len());
            // every chunk still found where its table says, whichever side of the moov the data is
            assert_eq!(chunks(&tagged), before, "moov first {moov_first}");
            // the boxes where they belong: V1 in the video track only, V2 in its sample entry
            let top = parse_box(&tagged, 0, tagged.len()).unwrap();
            let moov_at = if moov_first { top.end() } else { top.end() + 8 + samples.len() };
            let m = &tagged[moov_at..];
            let path = video_path(m).unwrap();
            assert_eq!(children(m, &path[1]).last().map(|b| b.typ), Some(*b"uuid"));
            let kinds: Vec<[u8; 4]> = children(m, &path[6]).iter().map(|b| b.typ).collect();
            assert_eq!(kinds, [*b"avcC", *b"st3d", *b"sv3d"]);
            let moov = parse_box(m, 0, m.len()).unwrap();
            let sound = children(m, &moov).into_iter().filter(|c| &c.typ == b"trak").nth(1).unwrap();
            assert!(children(m, &sound).iter().all(|b| &b.typ != b"uuid"));
            // the sizes all add up: every box in the moov parses to its parent's end
            fn whole(b: &[u8], p: &Bx) -> bool {
                let cs = children(b, p);
                cs.iter().all(|c| whole(b, c)) && (child_offset(&p.typ).is_none() || cs.last().is_none_or(|l| l.end() == p.end()))
            }
            assert!(whole(m, &moov));
            assert!(v1_xml().contains("<GSpherical:ProjectionType>equirectangular</GSpherical:ProjectionType>"));
            // a second time: nothing changes
            tag(&p).unwrap();
            assert_eq!(std::fs::read(&p).unwrap(), tagged);
        }
        // not an MP4
        let p = dir.join("x.mp4");
        std::fs::write(&p, b"not a video at all").unwrap();
        assert!(tag(&p).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"not a video at all");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A real file from this machine's ffmpeg (skipped without one): tagged, it still
    /// decodes to the end, and ffprobe reports it spherical, equirectangular.
    #[test]
    fn spherical_tag_on_a_real_encode() {
        let Some(ff) = crate::approachvideo::find_ffmpeg(None) else { return };
        let probe = ff.with_file_name(if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" });
        if !probe.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("fablegame-360-real-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.mp4");
        let ok = std::process::Command::new(&ff).args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-f", "lavfi", "-i", "testsrc=size=128x64:rate=10", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=44100", "-t", "1", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart"]).arg(&p).status().is_ok_and(|s| s.success());
        if !ok {
            return;
        }
        tag(&p).unwrap();
        assert!(read(&p).unwrap().is_equirect());
        let out = std::process::Command::new(&probe).args(["-v", "error", "-show_streams", "-select_streams", "v:0", "-of", "json"]).arg(&p).output().unwrap();
        let j = String::from_utf8_lossy(&out.stdout);
        assert!(j.contains("\"side_data_type\": \"Spherical Mapping\"") && j.contains("\"projection\": \"equirectangular\""), "{j}");
        let dec = std::process::Command::new(&ff).args(["-v", "error", "-nostdin", "-i"]).arg(&p).args(["-f", "null", "-"]).output().unwrap();
        assert!(dec.status.success() && dec.stderr.is_empty(), "{}", String::from_utf8_lossy(&dec.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
