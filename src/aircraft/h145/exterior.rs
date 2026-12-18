//! The H145 D-3's airframe outside: the pod with its glazing and doors, the
//! engine deck and cowlings, the tail boom, the Fenestron's shroud and fin,
//! the stabiliser, the ventral fin, the skids, the lights
//! and antennas. The rotors are `rotor.rs`.
//!
//! Every shape here is read from [R]'s dimensioned three-view (see `mod.rs`)
//! in its own coordinates: `d` metres aft of the nose, `h` metres over the
//! ground on the low standard skids, `x` out to the right. The body frame
//! is z = d - 3.50, y = h - 1.55 (`at`). The side view was digitised on a
//! metric grid laid over the drawing (333.9 px/m); the plan view gives the
//! widths (its scale is about 3 % off the side view's, and was corrected to
//! the 1.73 m width the notice prints). Photographs of D-3s (Wikimedia
//! Commons: LX-HSL of Luxembourg Air Rescue, "Christoph 80", a Saxon
//! police D-3) settled what the drawing leaves open: the cross sections,
//! the glazing's frames, the doors' gaps. Where they are guessed it says so.
//!
//! The window and door outlines here are also drawn by the shader
//! (plane.wgsl `window_h145`, `door_h145`): keep the two in step.
//!
//! Construction: the H145's skins are composite (carbon and glass fibre
//! panels) on a metal frame, with the cowlings and fairings glassfibre: what
//! shows is the panel seams, the doors' gaps, rows of flush rivets round the
//! cabin's windows and the fasteners round the cowlings (`relief_h145`); the
//! latches, vents, screws and antennas are `details.rs`.

use super::{at, bz, by, details};
use crate::airframe::{lamp, mat, mt, pat, Anim, Builder, Curve, Drive, Input, Mat, Mesh, Role, SP, ALU, BLACK, G_ENGINE, G_FUSE, G_GEAR, G_TAIL, RUBBER, SCREW_PAINT, WHITE};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// ---------------------------------------------------------------- sections

/// A lofted body's cross-section keys: `d`, half width, top, the height it
/// is widest at, bottom (all in metres, drawing coordinates), and the
/// squareness of its upper and lower halves (superellipse exponents: 2 is
/// an ellipse, higher is boxier).
pub type Key = [f32; 7];

/// The pod: the nose and cabin, the cabin's aft end with the clamshell
/// doors closing up into the boom. The heights are the side view's outlines;
/// the widths the plan view's; the sides of the cabin are near vertical and
/// flat (the cabin is 1.40 m wide inside [Vp]).
pub const POD: [Key; 33] = [
    [0.000, 0.120, 1.420, 1.340, 1.270, 2.0, 2.0], // the nose's blunt tip
    [0.020, 0.250, 1.520, 1.335, 1.225, 2.0, 2.0],
    [0.050, 0.340, 1.590, 1.333, 1.190, 2.1, 2.0],
    [0.100, 0.450, 1.670, 1.333, 1.150, 2.2, 2.1],
    [0.200, 0.555, 1.790, 1.335, 1.080, 2.3, 2.2],
    [0.300, 0.620, 1.890, 1.340, 1.025, 2.4, 2.3],
    [0.500, 0.700, 2.030, 1.355, 0.920, 2.5, 2.5],
    [0.750, 0.760, 2.180, 1.375, 0.800, 2.6, 2.7],
    [1.000, 0.800, 2.290, 1.395, 0.740, 2.7, 2.9],
    [1.300, 0.830, 2.375, 1.415, 0.680, 2.9, 3.1],
    [1.500, 0.842, 2.395, 1.425, 0.650, 3.0, 3.2],
    [1.800, 0.852, 2.360, 1.435, 0.605, 3.1, 3.3],
    [2.200, 0.860, 2.345, 1.445, 0.565, 3.2, 3.4],
    [2.600, 0.865, 2.340, 1.450, 0.525, 3.2, 3.5],
    [3.000, 0.865, 2.335, 1.450, 0.500, 3.2, 3.5],
    [3.500, 0.865, 2.330, 1.455, 0.480, 3.2, 3.5],
    [3.900, 0.865, 2.300, 1.460, 0.465, 3.2, 3.5],
    [4.200, 0.862, 2.230, 1.465, 0.460, 3.2, 3.4],
    [4.500, 0.855, 2.130, 1.470, 0.495, 3.2, 3.3],
    [4.800, 0.838, 2.030, 1.480, 0.575, 3.1, 3.1],
    [5.000, 0.820, 1.975, 1.490, 0.655, 3.0, 2.9],
    [5.200, 0.790, 1.945, 1.505, 0.760, 2.9, 2.7],
    [5.400, 0.750, 1.930, 1.530, 0.910, 2.8, 2.5],
    [5.600, 0.690, 1.925, 1.565, 1.090, 2.7, 2.4],
    [5.800, 0.600, 1.925, 1.610, 1.320, 2.6, 2.3],
    [5.900, 0.535, 1.925, 1.650, 1.440, 2.5, 2.3],
    [6.000, 0.450, 1.925, 1.700, 1.580, 2.4, 2.2],
    [6.060, 0.380, 1.925, 1.740, 1.670, 2.3, 2.2],
    [6.100, 0.320, 1.925, 1.775, 1.740, 2.2, 2.2],
    [6.130, 0.260, 1.925, 1.810, 1.800, 2.2, 2.2],
    [6.150, 0.210, 1.925, 1.840, 1.850, 2.2, 2.2],
    [6.165, 0.150, 1.925, 1.860, 1.880, 2.2, 2.2],
    [6.175, 0.060, 1.925, 1.880, 1.900, 2.0, 2.0],
];
/// The engine deck: the fairing rising from the windscreen's top edge, the
/// cowlings over the two Arriels and the main gearbox, sloping down aft into
/// the tail boom, which runs on to the Fenestron's shroud. Its bottom is
/// buried in the pod's roof as far back as the pod goes.
pub const DECK: [Key; 20] = [
    [1.400, 0.120, 2.330, 2.300, 2.250, 2.4, 3.0],
    [1.460, 0.300, 2.400, 2.320, 2.200, 2.6, 3.0],
    [1.600, 0.420, 2.520, 2.340, 2.180, 2.8, 3.0],
    [1.800, 0.490, 2.610, 2.370, 2.180, 3.0, 3.0],
    [2.100, 0.530, 2.700, 2.400, 2.180, 3.2, 3.0],
    [2.600, 0.555, 2.800, 2.440, 2.180, 3.4, 3.0],
    [3.000, 0.565, 2.910, 2.480, 2.180, 3.6, 3.0],
    [3.300, 0.570, 2.950, 2.500, 2.180, 3.6, 3.0],
    [4.350, 0.570, 2.950, 2.500, 2.150, 3.6, 3.0],
    [4.700, 0.555, 2.880, 2.460, 2.000, 3.4, 3.0],
    [5.000, 0.520, 2.810, 2.410, 1.930, 3.2, 3.0],
    [5.500, 0.440, 2.690, 2.320, 1.910, 3.0, 2.8],
    [5.900, 0.320, 2.570, 2.230, 1.915, 2.8, 2.6],
    [6.200, 0.215, 2.430, 2.190, 1.935, 2.5, 2.4],
    [6.600, 0.195, 2.415, 2.170, 1.920, 2.3, 2.3],
    [7.500, 0.182, 2.360, 2.120, 1.880, 2.3, 2.3],
    [8.000, 0.176, 2.315, 2.080, 1.840, 2.3, 2.3],
    [9.000, 0.170, 2.270, 2.035, 1.800, 2.3, 2.3],
    [9.400, 0.170, 2.265, 2.030, 1.795, 2.3, 2.3],
    [9.700, 0.170, 2.265, 2.030, 1.795, 2.3, 2.3],
];
/// Where the cowlings end and the boom begins (its splice, a seam), and the
/// boom's end inside the shroud.
pub const BOOM_D: f32 = 6.20;
pub const BOOM_END_D: f32 = 9.70;

#[derive(Clone, Copy, Debug)]
pub struct Sec {
    pub w: f32,
    pub top: f32,
    pub mid: f32,
    pub bot: f32,
    pub nt: f32,
    pub nb: f32,
}

/// Monotone cubic through the keys' column `col` at `d` (no overshoot).
fn pchip(k: &[Key], col: usize, d: f32) -> f32 {
    let n = k.len();
    if d <= k[0][0] {
        return k[0][col];
    }
    if d >= k[n - 1][0] {
        return k[n - 1][col];
    }
    let i = (0..n - 1).find(|&i| d < k[i + 1][0]).unwrap_or(n - 2);
    let h = |i: usize| k[i + 1][0] - k[i][0];
    let dd = |i: usize| (k[i + 1][col] - k[i][col]) / h(i);
    let slope = |i: usize| -> f32 {
        if i == 0 {
            return dd(0);
        }
        if i == n - 1 {
            return dd(n - 2);
        }
        let (a, b) = (dd(i - 1), dd(i));
        if a * b <= 0.0 {
            0.0
        } else {
            let (w1, w2) = (2.0 * h(i) + h(i - 1), h(i) + 2.0 * h(i - 1));
            (w1 + w2) / (w1 / a + w2 / b)
        }
    };
    let t = (d - k[i][0]) / h(i);
    let (y0, y1, m0, m1) = (k[i][col], k[i + 1][col], slope(i) * h(i), slope(i + 1) * h(i));
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * m0 + (-2.0 * t3 + 3.0 * t2) * y1 + (t3 - t2) * m1
}
pub fn sec(k: &[Key], d: f32) -> Sec {
    Sec { w: pchip(k, 1, d), top: pchip(k, 2, d), mid: pchip(k, 3, d), bot: pchip(k, 4, d), nt: pchip(k, 5, d), nb: pchip(k, 6, d) }
}
/// The point at angle `th` round a section (0 the top, pi/2 the right side,
/// pi the bottom): (x, h).
pub fn sec_pt(s: &Sec, th: f32) -> Vec2 {
    let (sn, cs) = th.sin_cos();
    let n = if cs > 0.0 { s.nt } else { s.nb };
    let e = |v: f32| v.signum() * v.abs().powf(2.0 / n);
    let hh = if cs > 0.0 { s.top - s.mid } else { s.mid - s.bot };
    Vec2::new(s.w * e(sn), s.mid + hh * e(cs))
}
/// The pod's skin at (d, h) on side `sx`, and its outward normal.
pub fn pod_at(d: f32, h: f32, sx: f32) -> (Vec3, Vec3) {
    on_body(&POD, d, h, sx)
}
pub fn deck_at(d: f32, h: f32, sx: f32) -> (Vec3, Vec3) {
    on_body(&DECK, d, h, sx)
}
fn on_body(k: &[Key], d: f32, h: f32, sx: f32) -> (Vec3, Vec3) {
    let s = sec(k, d);
    let (mut a, mut b) = (0.0f32, PI);
    for _ in 0..30 {
        let m = (a + b) * 0.5;
        if sec_pt(&s, m).y > h { a = m } else { b = m }
    }
    let th = (a + b) * 0.5;
    let p = body_pt(k, d, th);
    let e = 1e-3;
    let n = (body_pt(k, d + e, th) - body_pt(k, d - e, th)).cross(body_pt(k, d, th + e) - body_pt(k, d, th - e)).normalize_or_zero();
    (Vec3::new(p.x * sx, p.y, p.z), Vec3::new(n.x * sx, n.y, n.z))
}
/// The point at angle `th` (0 the top) round the pod or the deck at `d`, and its normal.
pub fn pod_th(d: f32, th: f32, sx: f32) -> (Vec3, Vec3) {
    round_body(&POD, d, th, sx)
}
pub fn deck_th(d: f32, th: f32, sx: f32) -> (Vec3, Vec3) {
    round_body(&DECK, d, th, sx)
}
fn round_body(k: &[Key], d: f32, th: f32, sx: f32) -> (Vec3, Vec3) {
    let p = body_pt(k, d, th);
    let e = 2e-3;
    // (on the centreline by symmetry; a superellipse's flat top has no slope across there)
    let a = th.clamp(0.02, PI - 0.02);
    let mut n = (body_pt(k, d + e, a) - body_pt(k, d - e, a)).cross(body_pt(k, d, a + e) - body_pt(k, d, a - e)).normalize_or_zero();
    if a != th {
        n.x = 0.0;
        n = n.normalize_or_zero();
    }
    (Vec3::new(p.x * sx, p.y, p.z), Vec3::new(n.x * sx, n.y, n.z))
}
fn body_pt(k: &[Key], d: f32, th: f32) -> Vec3 {
    let p = sec_pt(&sec(k, d), th);
    at(p.x, d, p.y)
}

// ---------------------------------------------------------------- openings

/// The front edge of the pilots' doors: the windscreen's pillar, sloping
/// back from the chin to the roof ([R]: 0.52 m aft of the nose at the
/// door's sill 0.94 m up, 1.645 m aft at the roof).
pub fn pillar(h: f32) -> f32 {
    0.52 + (h - 0.94) * 0.827
}
/// Signed distance to a rounded rectangle whose straight edges run lo..hi.
pub fn sd_rect(p: Vec2, lo: Vec2, hi: Vec2) -> f32 {
    let c = (lo + hi) * 0.5;
    let h = (hi - lo) * 0.5;
    let q = (p - c).abs() - h;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}
/// Signed distance to a convex polygon (counter-clockwise or not).
pub fn sd_poly(p: Vec2, v: &[Vec2]) -> f32 {
    let n = v.len();
    let mut d = (p - v[0]).length_squared();
    let mut s = 1.0f32;
    let mut j = n - 1;
    for i in 0..n {
        let e = v[j] - v[i];
        let w = p - v[i];
        let b = w - e * (w.dot(e) / e.dot(e)).clamp(0.0, 1.0);
        d = d.min(b.length_squared());
        let c1 = p.y >= v[i].y;
        let c2 = p.y < v[j].y;
        let c3 = e.x * w.y > e.y * w.x;
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

/// The windscreen's top edge (d at the centreline, how far it comes forward per square metre out).
pub const SCREEN_TOP: [f32; 2] = [1.45, 0.35];
/// The frame between the windscreen and the chin windows: its height at the nose and its rise aft.
pub const CHIN_FRAME: [f32; 2] = [1.30, 0.04];
/// The pilots' door windows (d, h), forward edges parallel to the pillar.
pub const DOOR_UPPER: [[f32; 2]; 4] = [[0.97, 1.38], [1.86, 1.34], [1.86, 2.10], [1.58, 2.12]];
pub const DOOR_LOWER: [[f32; 2]; 4] = [[0.70, 1.00], [1.84, 1.00], [1.84, 1.26], [0.92, 1.27]];
/// The rounded windows: d0, h0, d1, h1 of their straight edges, corner radius:
/// the sliding doors' and the cabin's aft one each side.
pub const SLIDE_WIN: [f32; 5] = [2.08, 1.18, 2.80, 1.98, 0.06];
/// (the aft one 0.64 m long: measured on a photograph, `details` [P1])
pub const AFT_WIN: [f32; 5] = [3.31, 1.55, 3.85, 1.95, 0.05];
/// The trapezoid window ahead of the clamshells (its aft edge leaning).
pub const TRAP_WIN: [[f32; 2]; 4] = [[4.20, 1.53], [4.42, 1.53], [4.57, 1.90], [4.20, 1.92]];
/// The small oval window over the clamshell's hinge: centre, half axes.
pub const OVAL_WIN: [f32; 4] = [4.73, 1.90, 0.075, 0.045];
/// The clamshell doors' windows, a slanted parallelogram along the aft contour.
pub const CLAM_WIN: [[f32; 2]; 4] = [[5.44, 1.24], [5.67, 1.23], [5.96, 1.70], [5.76, 1.71]];

fn v2(a: [[f32; 2]; 4]) -> [Vec2; 4] {
    a.map(|p| Vec2::new(p[0], p[1]))
}

/// Signed distance to the nearest window opening (negative inside), body
/// frame; plane.wgsl `window_h145` is the same.
pub fn window(p: Vec3) -> f32 {
    let d = p.z + 3.50;
    let h = p.y + 1.55;
    let ax = p.x.abs();
    let q = Vec2::new(d, h);
    // The windscreen and the chin windows: everything ahead of the pillars
    // above the lower nose, less the frames: the centre post, the frame
    // between the windscreen and the chin windows, the nose's tip.
    let fwd = d - (pillar(h) - 0.05);
    let top = d - (SCREEN_TOP[0] - SCREEN_TOP[1] * p.x * p.x);
    let mut w = fwd.max(top);
    let post = 0.028 - ax;
    let frame = 0.03 - (h - (CHIN_FRAME[0] + CHIN_FRAME[1] * d)).abs();
    let chin_bottom = (1.30 - 0.6 * d).max(1.02) - h;
    let tip = 0.06 - d;
    w = w.max(post).max(frame).max(chin_bottom).max(tip);
    if ax > 0.40 {
        w = w.min(sd_poly(q, &v2(DOOR_UPPER)) - 0.04);
        w = w.min(sd_poly(q, &v2(DOOR_LOWER)) - 0.03);
        w = w.min(sd_rect(q, Vec2::new(SLIDE_WIN[0], SLIDE_WIN[1]), Vec2::new(SLIDE_WIN[2], SLIDE_WIN[3])) - SLIDE_WIN[4]);
        w = w.min(sd_rect(q, Vec2::new(AFT_WIN[0], AFT_WIN[1]), Vec2::new(AFT_WIN[2], AFT_WIN[3])) - AFT_WIN[4]);
        w = w.min(sd_poly(q, &v2(TRAP_WIN)) - 0.035);
        let o = (q - Vec2::new(OVAL_WIN[0], OVAL_WIN[1])) / Vec2::new(OVAL_WIN[2], OVAL_WIN[3]);
        w = w.min((o.length() - 1.0) * OVAL_WIN[3]);
    }
    if ax > 0.10 {
        w = w.min(sd_poly(q, &v2(CLAM_WIN)) - 0.035);
    }
    w
}

/// Which door a point of the pod's skin is on (body frame).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Door {
    None,
    /// the pilots' hinged doors, the sliding cabin doors, the clamshells
    Pilot,
    Slide,
    Clam,
}
/// The doors' outlines (d, h): the pilots' between the pillar and the
/// sliding door; the sliding doors 1.97 to 3.02 m aft; the clamshells, the
/// whole aft end of the pod under 1.78 m behind their slanted front edges.
pub const PILOT_DOOR: [f32; 4] = [0.94, 2.30, 1.955, 0.0];
pub const SLIDE_DOOR: [f32; 4] = [1.965, 3.02, 0.88, 2.30];
pub const CLAM_TOP: f32 = 1.78;
/// The clamshells' front edge: upright under `CLAM_KNEE`, then leaning aft along the hinges.
pub const CLAM_FRONT: [f32; 2] = [4.58, 4.98];
pub const CLAM_KNEE: f32 = 1.22;
pub const CLAM_SILL: f32 = 0.72;
fn clam_front(h: f32) -> f32 {
    if h < CLAM_KNEE { CLAM_FRONT[0] } else { CLAM_FRONT[0] + (CLAM_FRONT[1] - CLAM_FRONT[0]) * (h - CLAM_KNEE) / (CLAM_TOP - CLAM_KNEE) }
}
pub fn door_at(p: Vec3) -> Door {
    let d = p.z + 3.50;
    let h = p.y + 1.55;
    let ax = p.x.abs();
    if ax > 0.45 && h > PILOT_DOOR[0] && h < PILOT_DOOR[1] && d < PILOT_DOOR[2] && d > pillar(h) {
        return Door::Pilot;
    }
    if ax > 0.45 && d > SLIDE_DOOR[0] && d < SLIDE_DOOR[1] && h > SLIDE_DOOR[2] && h < SLIDE_DOOR[3] {
        return Door::Slide;
    }
    if h < CLAM_TOP && h > CLAM_SILL && d > clam_front(h) {
        return Door::Clam;
    }
    Door::None
}

// ---------------------------------------------------------------- materials

/// The skin: the scheme's paint (`livery_h145`).
const SKIN: Mat = WHITE;
const SKIN_FUSE: Mat = WHITE.pat(pat::FUSE);
const SKIN_COWL: Mat = WHITE.pat(pat::COWL);
const SKIN_TAIL: Mat = WHITE.pat(pat::TAIL);
const GLASS: Mat = mt(mat::GLASS, 0.0, 0.0, 0.0);
const GRILLE: Mat = mt(mat::BLACK, 0.03, 0.03, 0.032);
const SOOT: Mat = mt(mat::EXHAUST, 0.030, 0.026, 0.023);
/// The exhaust pipes: stainless steel browned by the heat.
const PIPE: Mat = mt(mat::STEEL, 0.30, 0.245, 0.195);
const SATIN_GREY: Mat = mt(mat::SATIN, 0.10, 0.10, 0.105);
const SKID_PAINT: Mat = mt(mat::SATIN, 0.035, 0.035, 0.037);
const STEP_TREAD: Mat = mt(mat::BLACK, 0.02, 0.02, 0.022).pat(pat::TREAD);

// ---------------------------------------------------------------- the pod

/// Stations from `d0` to `d1`, closer where the shape turns quickly.
fn stations(d0: f32, d1: f32, fine: &dyn Fn(f32) -> f32) -> Vec<f32> {
    let mut v = vec![d0];
    let mut d = d0;
    while d < d1 - 1e-4 {
        d = (d + fine(d)).min(d1);
        v.push(d);
    }
    v
}

/// The right half of a lofted body as rows (stations) of points from the top
/// round to the keel, surface coordinates (z, arc from the top).
fn half_rows(k: &[Key], ds: &[f32], nt: usize) -> Vec<Vec<SP>> {
    ds.iter()
        .map(|&d| {
            let s = sec(k, d);
            let mut arc = 0.0;
            let mut prev = sec_pt(&s, 0.0);
            (0..=nt)
                .map(|i| {
                    // (bunched toward the top and the keel's turn, where the curvature is)
                    let u = i as f32 / nt as f32;
                    let th = (u - 0.08 * (TAU * u).sin() / TAU * 2.0) * PI;
                    let p = sec_pt(&s, th);
                    arc += (p - prev).length();
                    prev = p;
                    (at(p.x, d, p.y), [bz(d), arc], 0.0)
                })
                .collect()
        })
        .collect()
}

/// Triangles of `m` sorted into `n` meshes by `which` of their middles.
fn sort_tris(m: &Mesh, n: usize, which: impl Fn(Vec3) -> usize) -> Vec<Mesh> {
    let mut out = vec![Mesh::default(); n];
    let mut remap = vec![vec![u32::MAX; m.v.len()]; n];
    for t in m.i.chunks(3) {
        let c = t.iter().map(|&i| Vec3::from(m.v[i as usize].pos)).sum::<Vec3>() / 3.0;
        let k = which(c);
        if k >= n {
            continue;
        }
        for &i in t {
            let r = &mut remap[k][i as usize];
            if *r == u32::MAX {
                *r = out[k].v.len() as u32;
                out[k].v.push(m.v[i as usize]);
            }
            out[k].i.push(*r);
        }
    }
    out
}

/// The left half from the right: mirrored, its surface coordinate negative.
fn mirrored(m: &Mesh) -> Mesh {
    let mut l = m.mirror_x();
    for v in &mut l.v {
        v.uv[1] = -v.uv[1];
    }
    l
}

/// The pod's skin, its doors and its glass.
fn pod(b: &mut Builder) {
    let ds = stations(0.0, 6.175, &|d| if d < 0.12 { 0.01 } else if d < 1.6 { 0.025 } else if d > 5.9 { 0.012 } else { 0.03 });
    let rows = half_rows(&POD, &ds, 84);
    let mut right = Mesh::default();
    right.grid(&SKIN_FUSE, &rows, false, false);
    // Doors: 0 skin, 1 pilot's door, 2 sliding door, 3 clamshell.
    let parts = sort_tris(&right, 4, |c| match door_at(c) {
        Door::None => 0,
        Door::Pilot => 1,
        Door::Slide => 2,
        Door::Clam => 3,
    });
    let mut parts = parts;
    let glass_from = [parts[1].clone(), parts[2].clone(), parts[3].clone()];
    door_fittings(&mut parts[1], Door::Pilot);
    door_fittings(&mut parts[2], Door::Slide);
    door_fittings(&mut parts[3], Door::Clam);
    let mut skin = parts[0].clone();
    door_fittings(&mut skin, Door::None);
    // The nose's tip and the tail end closed (both are small blunt caps).
    let mut caps = Mesh::default();
    for (d, n) in [(0.0f32, -1.0f32), (6.175, 1.0)] {
        let s = sec(&POD, d);
        let ring: Vec<Vec3> = (0..=48).map(|i| { let p = sec_pt(&s, i as f32 / 48.0 * PI); at(p.x, d, p.y) }).collect();
        let c = at(0.0, d + n * 0.004, s.mid);
        caps.fan(&SKIN_FUSE, c, &ring, Vec3::new(0.0, 0.0, n));
    }
    skin.append(&caps);
    let l = mirrored(&skin);
    skin.append(&l);
    seams_and_fasteners(&mut skin);
    b.fixed("pod", G_FUSE, skin);

    // ---- the doors (all opened together by the canopy key: Input::Canopy)
    // The pilots' doors: hinged on the pillar, swinging out 65°.
    let (pa, pb) = (pod_at(pillar(0.94), 0.94, 1.0).0, pod_at(pillar(2.25), 2.25, 1.0).0);
    let axis = (pb - pa).normalize();
    let door = parts[1].clone();
    let (l, r) = b.pair(["left pilot door", "right pilot door"], [G_FUSE, G_FUSE], door, |_| Anim::hinge(Drive::new(Input::Canopy, 1.13).smooth(0.0, 0.8)), (pa + pb) * 0.5 - Vec3::X * 0.01, axis, [None, None]);
    door_glass(b, &glass_from[0], [l, r], ["left pilot door glass", "right pilot door glass"]);
    let _ = (l, r);
    // The sliding doors: out of their frames onto the rails, then 1.05 m aft.
    let (cl, cr) = b.pair(["left door carrier", "right door carrier"], [G_FUSE, G_FUSE], Mesh::default(), |s| Anim::slide(Drive { input: Input::Canopy, curve: Curve::Ramp(0.0, 0.18), gain: 0.055, offset: 0.0 }, Vec3::new(s, 0.0, 0.0)), Vec3::ZERO, Vec3::Y, [None, None]);
    let (sl, sr) = b.pair(["left sliding door", "right sliding door"], [G_FUSE, G_FUSE], parts[2].clone(), |_| Anim::slide(Drive { input: Input::Canopy, curve: Curve::Smooth(0.18, 1.0), gain: 1.05, offset: 0.0 }, Vec3::Z), Vec3::ZERO, Vec3::Y, [Some(cl), Some(cr)]);
    door_glass(b, &glass_from[1], [sl, sr], ["left sliding door glass", "right sliding door glass"]);
    // The clamshells: hinged along their slanted front edges, swinging out
    // and forward 110° (each its side's half of the pod's tail end).
    let (ca, cb) = (pod_at(CLAM_FRONT[0] + 0.02, CLAM_KNEE, 1.0).0, pod_at(CLAM_FRONT[1] + 0.02, CLAM_TOP - 0.02, 1.0).0);
    let axis = (cb - ca).normalize();
    let (kl, kr) = b.pair(["left clamshell door", "right clamshell door"], [G_FUSE, G_FUSE], parts[3].clone(), |_| Anim::hinge(Drive::new(Input::Canopy, 1.9).smooth(0.1, 1.0)), (ca + cb) * 0.5, axis, [None, None]);
    door_glass(b, &glass_from[2], [kl, kr], ["left clamshell glass", "right clamshell glass"]);

    // ---- the fixed glass: the windscreen, the chin windows, the cabin's aft windows
    let mut g = Mesh::default();
    g.grid(&GLASS, &rows, false, false);
    let keep: Vec<bool> = g.v.iter().map(|v| window(Vec3::from(v.pos)) < 0.025 && door_at(Vec3::from(v.pos)) == Door::None).collect();
    g.i = g.i.chunks(3).filter(|t| t.iter().any(|&i| keep[i as usize])).flatten().copied().collect();
    let l = g.mirror_x();
    g.append(&l);
    let k = b.fixed("windscreen", G_FUSE, g);
    b.pieces[k].glass = true;
    b.pieces[k].occluder = false;
}

/// A door's windows: the door's own skin again, as glass where it is open,
/// moving with the door (both sides; the meshes are the right side's).
fn door_glass(b: &mut Builder, right: &Mesh, parent: [usize; 2], names: [&'static str; 2]) {
    let mut g = right.clone();
    for v in &mut g.v {
        v.mat = [mat::GLASS, 0.0, 0.0, 0.0];
        v.col = [0.0, 0.0, 0.0, 1.0];
    }
    let keep: Vec<bool> = g.v.iter().map(|v| window(Vec3::from(v.pos)) < 0.03).collect();
    g.i = g.i.chunks(3).filter(|t| t.iter().any(|&i| keep[i as usize])).flatten().copied().collect();
    if g.i.is_empty() {
        return;
    }
    let l = g.mirror_x();
    for (side, mesh) in [(0, l), (1, g)] {
        let k = b.add(names[side], G_FUSE, mesh, Anim::Fixed, Vec3::ZERO, Vec3::X, Some(parent[side]));
        b.pieces[k].glass = true;
        b.pieces[k].occluder = false;
    }
}

/// Fasteners that stand proud of the skin: the screws round the nose's
/// access panel and the door handles (the seams themselves are drawn by the shader).
fn seams_and_fasteners(m: &mut Mesh) {
    for sx in [-1.0f32, 1.0] {
        // the avionics bay's access panel in the nose, under the chin windows
        for k in 0..7 {
            let d = 0.22 + k as f32 * 0.06;
            let h = 0.98 + (0.45 - d).max(0.0) * 0.5 - 0.04;
            let (p, n) = pod_at(d, h, sx);
            m.screw(&SCREW_PAINT, p + n * 0.0004, n, 0.0045, d * 31.0 + sx);
        }
    }
}

// ---------------------------------------------------------------- engine deck and boom

fn deck(b: &mut Builder) {
    let ds = stations(1.40, BOOM_END_D, &|d| if d < 1.7 { 0.02 } else if d < 6.4 { 0.04 } else { 0.10 });
    let rows = half_rows(&DECK, &ds, 64);
    let mut right = Mesh::default();
    right.grid(&SKIN_COWL, &rows, false, false);
    // The boom (aft of the cowlings' splice) is the tail's: it breaks off with it.
    let parts = sort_tris(&right, 2, |c| if c.z + 3.50 < BOOM_D { 0 } else { 1 });
    let mut cowl = parts[0].clone();
    let mut boom = parts[1].clone();
    for v in &mut boom.v {
        v.mat[1] = pat::TAIL;
    }
    let s = sec(&DECK, 1.40);
    let ring: Vec<Vec3> = (0..=32).map(|i| { let p = sec_pt(&s, i as f32 / 32.0 * PI); at(p.x, 1.40, p.y) }).collect();
    cowl.fan(&SKIN_COWL, at(0.0, 1.396, s.mid), &ring, Vec3::NEG_Z);
    for m in [&mut cowl, &mut boom] {
        let l = mirrored(m);
        m.append(&l);
    }
    // The part buried in the pod's roof (the deck's underside and the front
    // of its cap) would show inside the cabin, over the crew's heads, so
    // its vertices there are lifted onto the roof (5 mm out): the deck's
    // underside lies on it, whole, and casts no ragged shadow.
    for v in &mut cowl.v {
        let p = Vec3::from(v.pos);
        if inside_pod(p, -0.005) {
            let d = p.z + 3.50;
            let s = sec(&POD, d);
            let u = (p.x.abs() / s.w).min(1.0);
            let k = (1.0 - u.powf(s.nt * 0.5)).max(0.0).powf(2.0 / s.nt);
            let h = s.mid + (s.top - s.mid) * k + 0.005;
            if h - 1.55 > p.y {
                v.pos[1] = h - 1.55;
            }
        }
    }
    intakes_exhausts(&mut cowl);
    mast_fairing(&mut cowl);
    details::cowlings(&mut cowl);
    details::boom(&mut boom);
    let k = b.fixed("engine cowlings", G_ENGINE, cowl);
    let _ = k;
    let k = b.fixed("tail boom", G_TAIL, boom);
    b.role(k, Role::TailCone);
}

/// Whether a body-frame point is inside the pod's skin by `m` or more (m < 0: or within -m outside).
pub fn inside_pod(c: Vec3, m: f32) -> bool {
    let d = c.z + 3.50;
    let h = c.y + 1.55;
    if !(0.0..=6.175).contains(&d) {
        return false;
    }
    let mut s = sec(&POD, d);
    s.w -= m;
    s.top -= m;
    s.bot += m;
    if h >= s.top || h <= s.bot || s.w <= 0.0 {
        return false;
    }
    let (hh, n) = if h > s.mid { (s.top - s.mid, s.nt) } else { (s.mid - s.bot, s.nb) };
    let v = ((h - s.mid) / hh).abs().min(1.0);
    c.x.abs() < s.w * (1.0 - v.powf(n * 0.5)).max(0.0).powf(2.0 / n)
}

/// A framed opening in the cowling's flank, d0..d1 by h0..h1: the dark hole
/// with its slanted louvres (a pitch apart), inside a raised frame held by screws.
fn louvred(m: &mut Mesh, sx: f32, [d0, d1, h0, h1]: [f32; 4], pitch: f32) {
    m.patch(&GRILLE, 10, 8, sx > 0.0, |u, v| {
        let (d, h) = (d0 + (d1 - d0) * u, h0 + (h1 - h0) * v);
        let (p, n) = deck_at(d, h, sx);
        (p + n * 0.002, [d, h], 0.0)
    });
    let n = ((h1 - h0) / pitch).floor() as usize;
    for k in 0..n {
        let h = h0 + (k as f32 + 0.5) * (h1 - h0) / n as f32;
        // a blade leaning out and down, its upper edge on the skin
        let mut rows: Vec<Vec<SP>> = Vec::new();
        for i in 0..=6 {
            let d = d0 + (d1 - d0) * i as f32 / 6.0;
            let (p, nn) = deck_at(d, h, sx);
            let dn = Vec3::NEG_Y * (pitch * 0.55);
            rows.push(vec![(p + nn * 0.003, [d, 0.0], 0.0), (p + nn * 0.020 + dn, [d, 0.5], 0.0), (p + nn * 0.017 + dn, [d, 0.6], 0.0), (p + nn * 0.001 - Vec3::Y * 0.004, [d, 1.0], 0.0)]);
        }
        m.grid(&SATIN_GREY, &rows, false, sx > 0.0);
        m.grid(&SATIN_GREY, &rows, false, sx < 0.0);
    }
    let c = [(d0, h0), (d1, h0), (d1, h1), (d0, h1), (d0, h0)];
    for w in c.windows(2) {
        let pts: Vec<Vec3> = (0..=6).map(|i| {
            let t = i as f32 / 6.0;
            let (p, nn) = deck_at(w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t, sx);
            p + nn * 0.006
        }).collect();
        m.tube(&SKIN_COWL, &pts, &|_| 0.013, 8, true);
        for t in [0.2f32, 0.5, 0.8] {
            let (p, nn) = deck_at(w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t, sx);
            m.screw(&SCREW_PAINT, p + nn * 0.0195, nn, 0.0045, t * 17.0 + w[0].0);
        }
    }
}

/// The oil cooler's opening ahead of the intakes (`details`), and the
/// two exhausts (the left engine's on the left). The places are [R]'s side
/// view's; the sizes of the openings est. from photographs.
fn intakes_exhausts(m: &mut Mesh) {
    for sx in [-1.0f32, 1.0] {
        // (the small opening in the fairing ahead of the gearbox, [P2] and [P3] in `details`)
        louvred(m, sx, [2.36, 2.54, 2.50, 2.60], 0.030);
        // The exhaust: a round steel pipe out of a fairing in the cowling's
        // flank, aimed out, up and aft, its rolled lip standing 0.30 m clear. (The skin leans
        // some 50° to the pipe, so it crosses the pipe up to 0.17 m out: the dark
        // end of the bore stands just past that.)
        let (c, _) = deck_at(5.27, 2.50, sx);
        let dir = (Vec3::new(sx * 0.62, 0.26, 0.74)).normalize();
        let side = dir.cross(Vec3::Y).normalize();
        let upp = side.cross(dir).normalize();
        let ring = |r: f32, k: usize, n: usize| -> Vec3 {
            let a = k as f32 / n as f32 * TAU;
            side * (a.cos() * r) + upp * (a.sin() * r)
        };
        let base = c - dir * 0.16;
        let tip = c + dir * 0.30;
        let segs = 40;
        let len = (tip - base).length();
        let mut body = |mt_: &Mat, prof: &[(f32, f32)], inner: bool| {
            let rows: Vec<Vec<SP>> = prof.iter().map(|&(t, r)| {
                let o = base.lerp(tip, t);
                (0..=segs).map(|k| (o + ring(r, k, segs), [k as f32 / segs as f32, t * len], 0.0)).collect()
            }).collect();
            m.grid(mt_, &rows, true, inner);
        };
        // the fairing it comes out of (painted), then the pipe, heat-browned, and its sooty bore
        body(&SKIN_COWL, &[(0.0, 0.250), (0.35, 0.225), (0.58, 0.192), (0.61, 0.180), (0.60, 0.150)], false);
        body(&PIPE, &[(0.30, 0.150), (0.80, 0.148), (0.955, 0.150), (0.975, 0.156), (0.992, 0.156), (1.0, 0.150)], false);
        body(&SOOT, &[(1.0, 0.150), (0.97, 0.143), (0.78, 0.138)], true);
        let o = base.lerp(tip, 0.78);
        let back: Vec<Vec3> = (0..segs).map(|k| o + ring(0.138, k, segs)).collect();
        m.fan(&mt(mat::BLACK, 0.006, 0.006, 0.006), o, &back, dir);
        // the clamp round the pipe
        let o = base.lerp(tip, 0.72);
        m.lathe(&mt(mat::STEEL, 0.40, 0.40, 0.41), o, dir, &[[0.149, -0.011], [0.154, -0.011], [0.154, 0.011], [0.149, 0.011]], segs, false);
    }
}

/// What is fixed to the cabin doors and the skin round them, on the right
/// side (the left is its mirror): the handles in their pans, the pilots'
/// doors' hinges, the sliding doors' rails, the clamshells' hinges and latch.
/// `which` the door it goes on (`Door::None`: the fixed skin). Places and
/// sizes est. from photographs of D-3s.
fn door_fittings(m: &mut Mesh, which: Door) {
    let steel = mt(mat::STEEL, 0.52, 0.52, 0.54);
    // a handle: a dark pan let into the skin, its lever across it
    let mut handle = |d: f32, h: f32, len: f32| {
        m.patch(&GRILLE, 8, 6, true, |u, v| {
            let (a, b) = ((u - 0.5) * TAU * 0.5, (v - 0.5) * 2.0);
            let (p, n) = pod_at(d + a.sin() * (len * 0.5 + 0.018), h + b * a.cos().max(0.05) * 0.030, 1.0);
            (p + n * 0.0015, [d, h], 0.0)
        });
        let at_ = |x: f32, out: f32| { let (p, n) = pod_at(x, h, 1.0); p + n * out };
        m.tube(&steel, &[at_(d - len * 0.5, 0.003), at_(d - len * 0.42, 0.018), at_(d + len * 0.42, 0.018), at_(d + len * 0.5, 0.010)], &|_| 0.0075, 10, true);
    };
    match which {
        Door::Pilot => {
            handle(1.80, 1.303, 0.13);
            details::window_screws(m, &v2(DOOR_UPPER), 0.04, 0.13);
            details::window_screws(m, &v2(DOOR_LOWER), 0.03, 0.13);
        }
        Door::Slide => {
            handle(2.16, 1.06, 0.15);
            let [d0, h0, d1, h1, r] = SLIDE_WIN;
            details::window_screws(m, &[Vec2::new(d0, h0), Vec2::new(d1, h0), Vec2::new(d1, h1), Vec2::new(d0, h1)], r, 0.15);
        }
        Door::Clam => details::clamshell(m),
        Door::None => {
            details::cabin(m);
            let [d0, h0, d1, h1, r] = AFT_WIN;
            details::window_screws(m, &[Vec2::new(d0, h0), Vec2::new(d1, h0), Vec2::new(d1, h1), Vec2::new(d0, h1)], r, 0.13);
            details::window_screws(m, &v2(TRAP_WIN), 0.035, 0.13);
            // the pilots' doors' two hinges on the pillar
            for h in [1.12f32, 1.86] {
                let (p, n) = pod_at(pillar(h) - 0.018, h, 1.0);
                let ax = (pod_at(pillar(h + 0.05), h + 0.05, 1.0).0 - pod_at(pillar(h - 0.05), h - 0.05, 1.0).0).normalize();
                m.tube(&SKIN, &[p + n * 0.006 - ax * 0.045, p + n * 0.010, p + n * 0.006 + ax * 0.045], &|_| 0.012, 10, true);
                m.tube(&steel, &[p + n * 0.010 - ax * 0.052, p + n * 0.010 + ax * 0.052], &|_| 0.005, 8, true);
            }
            // the sliding door's rails aft of its frame: a channel, the track in it
            for (h, d0, d1) in [(1.385f32, 3.05f32, 4.12f32), (2.17, 3.05, 4.02)] {
                for (w, out, mt_) in [(0.021f32, 0.0016f32, GRILLE), (0.008, 0.0045, steel)] {
                    m.patch(&mt_, 24, 2, true, |u, v| {
                        let (p, n) = pod_at(d0 + (d1 - d0) * u, h + (v - 0.5) * 2.0 * w, 1.0);
                        (p + n * out, [u, v], 0.0)
                    });
                }
                for k in 0..9 {
                    let d = d0 + (d1 - d0) * (k as f32 + 0.5) / 9.0;
                    for s in [-1.0f32, 1.0] {
                        let (p, n) = pod_at(d, h + s * 0.030, 1.0);
                        m.screw(&SCREW_PAINT, p + n * 0.0006, n, 0.0045, d * 13.0 + s);
                    }
                }
            }
            // the clamshells' hinges along their slanted front edges
            for h in [1.36f32, 1.64] {
                let d = clam_front(h) - 0.02;
                let (p, n) = pod_at(d, h, 1.0);
                m.rbox(&SKIN, p + n * 0.008, Vec3::new(0.012, 0.035, 0.030), 0.008, Quat::IDENTITY);
                m.tube(&steel, &[p + n * 0.018 - Vec3::Y * 0.042, p + n * 0.018 + Vec3::Y * 0.042], &|_| 0.006, 8, true);
            }
            // the static port's plate and a drain
            let (p, n) = pod_at(3.135, 1.62, 1.0);
            m.lathe(&steel, p, n, &[[0.0, 0.0012], [0.022, 0.0012], [0.024, 0.0]], 20, false);
            m.disc(&GRILLE, p + n * 0.0016, n, Vec3::Y, 0.003, 10);
        }
    }
}

/// The windscreens' wipers, parked up the centre post (est. from photographs).
fn wipers(m: &mut Mesh) {
    for sx in [-1.0f32, 1.0] {
        let p = |d: f32, x: f32| -> (Vec3, Vec3) {
            // on the glass at a half breadth x: down the section from the top
            let s = sec(&POD, d);
            let (mut a, mut b) = (0.0f32, FRAC_PI_2);
            for _ in 0..24 {
                let k = (a + b) * 0.5;
                if sec_pt(&s, k).x < x { a = k } else { b = k }
            }
            let h = sec_pt(&s, a).y;
            on_body(&POD, d, h, sx)
        };
        // (the spindle at the glass's foot, beside the nose's frame)
        let (a, an) = p(0.085, 0.20);
        let (b, bn) = p(0.40, 0.14);
        let (c, cn) = p(0.74, 0.085);
        let (e, en) = p(0.17, 0.085);
        let (f, fng) = p(0.44, 0.085);
        m.lathe(&SATIN_GREY, a, an, &[[0.0, 0.034], [0.014, 0.034], [0.020, 0.026], [0.022, 0.0]], 14, true);
        m.tube(&SATIN_GREY, &[a + an * 0.026, b + bn * 0.030, f + fng * 0.018], &|t| 0.007 - 0.003 * t, 8, true);
        m.tube(&RUBBER, &[e + en * 0.008, f + fng * 0.010, c + cn * 0.008], &|_| 0.0055, 8, true);
    }
}

/// The rotor mast's fairing on the deck: the base the mast stands out of
/// (the swashplate and its links are the rotor's, `rotor.rs`).
fn mast_fairing(m: &mut Mesh) {
    let hub = super::HUB;
    let c = Vec3::new(0.0, by(2.93), hub.z);
    m.lathe(&SKIN_COWL, c, Vec3::Y, &[[0.0, 0.07], [0.20, 0.07], [0.27, 0.04], [0.32, 0.0], [0.34, -0.05]], 32, true);
}

// ---------------------------------------------------------------- the tail

/// The Fenestron's centre (d, h) and its duct's radius ([R]: 1.15 m fan).
pub const FAN_DH: [f32; 2] = [10.52, 2.05];
pub const DUCT_R: f32 = 0.60;
/// The shroud's and the fin's outline in the side view (d, h), clockwise
/// from the fin's leading edge at the boom: read from [R].
pub const TAIL_OUTLINE: [[f32; 2]; 26] = [
    [9.30, 2.26],
    [9.62, 2.62],
    [9.92, 3.02],
    [10.22, 3.44],
    [10.50, 3.86],
    [10.62, 3.885],
    [11.10, 3.870],
    [11.58, 3.845],
    [11.62, 3.80],
    [11.48, 3.40],
    [11.36, 3.02],
    [11.32, 2.86],
    [11.42, 2.62],
    [11.56, 2.32],
    [11.66, 2.06],
    [11.62, 1.92],
    [11.50, 1.80],
    [11.30, 1.62],
    [11.02, 1.46],
    [10.78, 1.34],
    [10.50, 1.28],
    [10.22, 1.31],
    [9.98, 1.39],
    [9.74, 1.50],
    [9.50, 1.64],
    [9.30, 1.80],
];
/// The shroud's half thickness round the duct, and the fin's at its root and tip.
pub const SHROUD_T: f32 = 0.175;
pub const FIN_T: [f32; 2] = [0.085, 0.045];

/// Where a ray out from the fan's centre at angle `a` (0 aft, pi/2 up)
/// leaves the outline: its distance.
pub fn outline_r(a: f32) -> f32 {
    let c = Vec2::new(FAN_DH[0], FAN_DH[1]);
    let dir = Vec2::new(a.cos(), a.sin());
    let n = TAIL_OUTLINE.len();
    let mut best = 0.0f32;
    for i in 0..n {
        let p = Vec2::new(TAIL_OUTLINE[i][0], TAIL_OUTLINE[i][1]) - c;
        let q = Vec2::new(TAIL_OUTLINE[(i + 1) % n][0], TAIL_OUTLINE[(i + 1) % n][1]) - c;
        let e = q - p;
        let den = dir.x * e.y - dir.y * e.x;
        if den.abs() < 1e-9 {
            continue;
        }
        let t = (p.x * e.y - p.y * e.x) / den;
        let u = (p.x * dir.y - p.y * dir.x) / den;
        if t > 0.0 && (-1e-4..=1.0001).contains(&u) {
            best = best.max(t);
        }
    }
    best
}
/// The tail's half thickness at (d, h): the shroud round the duct, thinning
/// into the fin above it and to the fin's trailing edge.
fn tail_t(d: f32, h: f32) -> f32 {
    let r = Vec2::new(d - FAN_DH[0], h - FAN_DH[1]).length();
    let shroud = SHROUD_T * (1.0 - ((r - 0.95) / 0.5).clamp(0.0, 1.0));
    let up = ((h - 2.85) / (3.88 - 2.85)).clamp(0.0, 1.0);
    let fin = FIN_T[0] + (FIN_T[1] - FIN_T[0]) * up;
    shroud.max(fin)
}

/// The shroud's or the fin's side at (d, h), and its outward normal (as `shroud` builds it).
pub fn shroud_at(d: f32, h: f32, sx: f32) -> (Vec3, Vec3) {
    let x = |d: f32, h: f32| {
        let q = Vec2::new(d - FAN_DH[0], h - FAN_DH[1]);
        tail_t(d, h).min((outline_r(q.y.atan2(q.x)) - q.length()) * 0.9 + 0.006).max(0.0)
    };
    let e = 0.004;
    let n = Vec3::new(1.0, -(x(d, h + e) - x(d, h - e)) / (2.0 * e), -(x(d + e, h) - x(d - e, h)) / (2.0 * e)).normalize();
    (at(sx * x(d, h), d, h), Vec3::new(n.x * sx, n.y, n.z))
}

/// The shroud and the fin: one closed body round the duct, made in polar
/// rows out from the fan's centre (right face, rounded rim, left face, the
/// duct's wall with its lips).
fn shroud(b: &mut Builder) {
    let c = Vec2::new(FAN_DH[0], FAN_DH[1]);
    let na = 220;
    let mut rows: Vec<Vec<SP>> = Vec::new();
    for i in 0..=na {
        let a = i as f32 / na as f32 * TAU;
        let dir = Vec2::new(a.cos(), a.sin());
        let ro = outline_r(a);
        let mut row: Vec<SP> = Vec::new();
        let pt = |r: f32, x: f32| -> Vec3 { let q = c + dir * r; at(x, q.x, q.y) };
        let lip = 0.05;
        let tw = SHROUD_T;
        // the duct's wall, outlet (left) to inlet (right)
        for k in 0..4 {
            let t = k as f32 / 4.0;
            row.push((pt(DUCT_R, -tw + lip + (2.0 * tw - 2.0 * lip) * t), [a, -tw + lip + t * (2.0 * tw - 2.0 * lip)], 0.0));
        }
        // the inlet's rounded lip (right), out onto the right face
        for k in 0..=5 {
            let t = k as f32 / 5.0 * FRAC_PI_2;
            row.push((pt(DUCT_R + lip * 1.6 * (1.0 - t.cos()), tw - lip + lip * t.sin()), [a, tw - lip + t * lip], 0.0));
        }
        let nf = 12;
        let r0 = DUCT_R + lip * 1.6;
        let face = |r: f32| -> f32 { let q = c + dir * r; tail_t(q.x, q.y).min((ro - r) * 0.9 + 0.006).max(0.0) };
        for k in 1..nf {
            let r = r0 + (ro - r0) * k as f32 / nf as f32;
            row.push((pt(r, face(r)), [a, 1.0 + r], 0.0));
        }
        row.push((pt(ro, 0.0), [a, 1.0 + ro], 0.0));
        for k in (1..nf).rev() {
            let r = r0 + (ro - r0) * k as f32 / nf as f32;
            row.push((pt(r, -face(r)), [a, -1.0 - r], 0.0));
        }
        // the outlet's lip (left), back to the duct's wall
        for k in (0..=5).rev() {
            let t = k as f32 / 5.0 * FRAC_PI_2;
            row.push((pt(DUCT_R + lip * 1.6 * (1.0 - t.cos()), -(tw - lip + lip * t.sin())), [a, -tw + lip - t * lip], 0.0));
        }
        rows.push(row);
    }
    // The rim's last points squeeze the faces onto the outline: round it a little.
    let mut m = Mesh::default();
    m.grid(&SKIN_TAIL, &rows, false, false);
    details::fin(&mut m);
    let k = b.fixed("fenestron shroud", G_TAIL, m);
    b.role(k, Role::Stab);
    stators(b);
}

/// The stator vanes downstream of the fan (on the left, where the air goes
/// out), leaning to straighten the swirl, and the gearbox's hub fairing
/// they hold in the middle.
fn stators(b: &mut Builder) {
    let mut m = Mesh::default();
    let fan = super::FAN;
    // The drive shaft's fairing, from the boom through the duct's front wall
    // to the gearbox, level, thicker than the vanes (`details` [P1]).
    let arm: Vec<Vec<SP>> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            let (w, hh) = (0.052 + 0.022 * t * t, 0.048 + 0.030 * t * t);
            (0..=16).map(|j| { let a = j as f32 / 16.0 * TAU; let z = -(DUCT_R + 0.01) * (1.0 - t) - 0.06 * t; (Vec3::new(-0.105 + a.cos() * w, fan.y + a.sin() * hh, fan.z + z), [z, a], 0.0) }).collect()
        })
        .collect();
    m.grid(&SKIN_TAIL, &arm, false, true);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        m.screw(&SCREW_PAINT, Vec3::new(-0.101, fan.y + a.cos() * 0.170, fan.z + a.sin() * 0.170), Vec3::new(0.0, a.cos(), a.sin()), 0.006, a);
    }
    // The fan gearbox's fairing: a cone pointing out of the outlet, and its
    // short drum on the inlet side round the fan's hub.
    m.lathe(&SKIN_TAIL, Vec3::new(-0.05, fan.y, fan.z), Vec3::NEG_X, &[[0.17, 0.0], [0.17, 0.05], [0.15, 0.09], [0.10, 0.12], [0.0, 0.13]], 24, true);
    m.lathe(&SATIN_GREY, Vec3::new(0.05, fan.y, fan.z), Vec3::X, &[[0.0, 0.0], [0.10, 0.0], [0.11, 0.03], [0.11, 0.05]], 24, true);
    // Ten vanes from it out to the duct's wall, set at a stagger to take the
    // swirl out of the fan's wake (est. 25°), and leaning round against the
    // fan's turning (est. 12°), as photographs show them.
    let (r0, r1) = (0.16f32, DUCT_R + 0.01);
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU + 0.31;
        let lean = 0.21;
        let mid = a + lean * 0.5;
        let c = fan + Quat::from_rotation_x(mid) * Vec3::new(-0.10, (r0 + r1) * 0.5, 0.0);
        let rot = Quat::from_rotation_x(mid) * Quat::from_rotation_z(0.0) * Quat::from_rotation_y(0.44) * Quat::from_rotation_x(0.0);
        // (radial along local y, chord along local x, thickness along local z)
        let len = (r1 - r0) * 0.5 / (lean * 0.5).cos();
        m.rbox(&SATIN_GREY, c, Vec3::new(0.048, len, 0.007), 0.005, rot);
    }
    let k = b.fixed("fenestron stators", G_TAIL, m);
    b.role(k, Role::TailRotor);
}

/// The horizontal stabiliser through the boom ([R]: 8.70 to 9.24 m aft of
/// the nose, 2.0 m up, 2.71 m across). A plain surface with capped tips:
/// the D-3 in photographs (see `details`) has no endplates, unlike the D-2.
/// d0, d1, h, half span to the caps, half span over them.
pub const STAB: [f32; 5] = [8.70, 9.24, 2.00, 1.320, 1.355];
fn stabiliser(b: &mut Builder) {
    let mut m = Mesh::default();
    let (d0, d1, h, half, tip) = (STAB[0], STAB[1], STAB[2], STAB[3], STAB[4]);
    let c = d1 - d0;
    // An inverted cambered section (lift down), 13 % thick (est.).
    let foil = |u: f32| -> (f32, f32) {
        let t = 0.13 * c * 5.0 * (0.2969 * u.sqrt() - 0.126 * u - 0.3516 * u * u + 0.2843 * u.powi(3) - 0.1036 * u.powi(4));
        let camber = -0.025 * c * 4.0 * u * (1.0 - u);
        (camber + t, camber - t)
    };
    for sx in [-1.0f32, 1.0] {
        m.patch(&SKIN_TAIL, 12, 24, sx < 0.0, |s, v| {
            let x = sx * half * s;
            let (u, upper) = if v < 0.5 { (1.0 - v * 2.0, true) } else { ((v - 0.5) * 2.0, false) };
            let u = u * u;
            let (yu, yl) = foil(u);
            let y = if upper { yu } else { yl };
            (at(x, d0 + c * u, h + y), [x, if upper { u * c } else { -u * c }], 0.0)
        });
        // The tip: the section closed by a cap rounded over 3.5 cm.
        let rows: Vec<Vec<SP>> = (0..=5)
            .map(|i| {
                let t = i as f32 / 5.0 * FRAC_PI_2;
                (0..=24)
                    .map(|j| {
                        let v = j as f32 / 24.0;
                        let (u, upper) = if v < 0.5 { (1.0 - v * 2.0, true) } else { ((v - 0.5) * 2.0, false) };
                        let u = u * u;
                        let (yu, yl) = foil(u);
                        let mid = 0.5 * (yu + yl);
                        let y = mid + (if upper { yu } else { yl } - mid) * t.cos();
                        (at(sx * (half + (tip - half) * t.sin()), d0 + c * u, h + y), [half + t, u], 0.0)
                    })
                    .collect()
            })
            .collect();
        m.grid(&SKIN_TAIL, &rows, false, sx < 0.0);
        details::stabiliser(&mut m, sx, half, &|x, u, upper| {
            let (yu, yl) = foil(u);
            at(x, d0 + c * u, h + if upper { yu } else { yl })
        });
    }
    let k = b.fixed("stabiliser", G_TAIL, m);
    b.role(k, Role::Stab);
}

/// The ventral fin under the shroud, which keeps the Fenestron off the
/// ground in a flare ([R]: 0.98 m clearance).
fn ventral(b: &mut Builder) {
    let outline = [
        Vec2::new(10.00, 1.42), Vec2::new(10.22, 1.12), Vec2::new(10.36, 1.02), Vec2::new(10.62, 1.00),
        Vec2::new(10.95, 1.10), Vec2::new(11.10, 1.22), Vec2::new(11.12, 1.50),
    ];
    let mut m = Mesh::default();
    let t = 0.03;
    let local: Vec<Vec2> = outline.iter().map(|p| Vec2::new(p.x, p.y)).collect();
    for sx in [-1.0f32, 1.0] {
        let o = at(sx * t, 0.0, 0.0);
        m.slab(&SKIN_TAIL, &local, &[], o, Vec3::Z, Vec3::Y, 0.0);
        if sx < 0.0 {
            let n0 = m.v.len() - local.len();
            for v in &mut m.v[n0..] {
                v.nrm = [-1.0, 0.0, 0.0];
            }
        } else {
            let n0 = m.v.len() - local.len();
            for v in &mut m.v[n0..] {
                v.nrm = [1.0, 0.0, 0.0];
            }
        }
    }
    // its edge, rounded
    let n = outline.len();
    let mut rows: Vec<Vec<SP>> = Vec::new();
    for i in 0..n {
        let p = outline[i];
        rows.push((0..=6).map(|k| {
            let a = k as f32 / 6.0 * PI;
            let prev = outline[i.saturating_sub(1)];
            let next = outline[(i + 1).min(n - 1)];
            let tan = (next - prev).normalize_or_zero();
            let out = Vec2::new(tan.y, -tan.x);
            let q = p + out * (a.sin() * t * 0.6);
            (at(-a.cos() * t, q.x, q.y), [p.x, a], 0.0)
        }).collect());
    }
    m.grid(&SKIN_TAIL, &rows, false, false);
    // The tail bumper's skid plate under it.
    let mut s = Mesh::default();
    s.rbox(&mt(mat::STEEL, 0.4, 0.4, 0.42), at(0.0, 10.62, 0.995), Vec3::new(0.036, 0.012, 0.20), 0.008, Quat::from_rotation_x(-0.15));
    m.append(&s);
    let k = b.fixed("ventral fin", G_TAIL, m);
    b.role(k, Role::Stab);
}

// ---------------------------------------------------------------- skids

/// The skids ([R]: 2.40 m across their outsides on the low standard gear;
/// the cross tubes 2.08 and 3.97 m aft of the nose): round aluminium tubes
/// turned up at the front, with the long steps on brackets.
pub const SKID_X: f32 = 1.16;
pub const SKID_R: f32 = 0.040;
pub const SKID_D: [f32; 2] = [1.62, 4.40];
pub const CROSS_D: [f32; 2] = [2.08, 3.97];
/// The upturned toe: a bend of 0.30 m radius, turned through 81°.
pub const TOE_R: f32 = 0.30;
pub const TOE_SWEEP: f32 = FRAC_PI_2 * 0.9;
/// Where each cross tube leaves its fairing under the cabin (`x` out, `h`
/// up; est.): the outer half bends about here, as the tubes do under load.
pub const ROOT_X: f32 = 0.55;
pub const ROOT_H: f32 = 0.553;
/// The cross tube's height over the ground at `x` across: upright at the
/// skids, flat across the belly.
pub fn cross_h(x: f32) -> f32 {
    let ax = (x.abs() / SKID_X).min(1.0);
    SKID_R + (0.56 - SKID_R) * (1.0 - ax.powi(6)).max(0.0).powf(0.5)
}
/// One cross tube from `x0` to `x1` across, at station `d`.
fn cross_tube(m: &mut Mesh, d: f32, x0: f32, x1: f32) {
    let pts: Vec<Vec3> = (0..=12).map(|k| {
        let x = x0 + (x1 - x0) * k as f32 / 12.0;
        at(x, d, cross_h(x))
    }).collect();
    m.tube(&SKID_PAINT, &pts, &|_| 0.042, 14, true);
}

/// The skid gear. The cross tubes are aluminium springs: under the weight
/// they bend at the knee, the skids splay out and the cabin settles, and a
/// drop past the limit bends them for good or tears a skid away
/// (`plane::heli` works out how far: `Input::Rotor(11..=14)`, each cross
/// tube end's deflection, the lasting sag included). So each side is a
/// piece of its own that turns up and out about the cross tubes' roots
/// under the cabin, and its skid tube pitches between its two cross tubes;
/// the outer half of each cross tube turns with its own end. The middle of
/// the cross tubes stays on the cabin, and with it whatever is left when a
/// skid is torn off.
fn skids(b: &mut Builder) {
    let lever = SKID_X - ROOT_X;
    let span = CROSS_D[1] - CROSS_D[0];
    let mid = 0.5 * (CROSS_D[0] + CROSS_D[1]);
    // The cross tubes' middles, their fairings and their clamps under the cabin.
    let mut fixed = Mesh::default();
    for d in CROSS_D {
        cross_tube(&mut fixed, d, -ROOT_X - 0.04, ROOT_X + 0.04);
        for sx in [-1.0f32, 1.0] {
            fixed.rbox(&SKIN, at(sx * ROOT_X, d, 0.53), Vec3::new(0.16, 0.05, 0.11), 0.04, Quat::IDENTITY);
        }
    }
    details::cross_mounts(&mut fixed);
    b.fixed("cross tubes", G_GEAR, fixed);
    for (side, sx) in [(0u8, -1.0f32), (1, 1.0)] {
        let x = sx * SKID_X;
        // (left: about -Z, so that a positive turn lifts the skid on either side)
        let axis = Vec3::Z * sx;
        let root = at(sx * ROOT_X, mid, ROOT_H);
        let [front, rear] = [Input::Rotor(11 + side), Input::Rotor(13 + side)];
        // the side's mount: up and out by the mean of its two ends
        let mount = b.add(["left skid mount", "right skid mount"][side as usize], G_GEAR, Mesh::default(), Anim::hinge2(Drive::new(front, 0.5 / lever), Drive::new(rear, 0.5 / lever)), root, axis, None);
        b.role(mount, Role::Gear(side));
        // the skid tube itself, pitched by the difference between its ends
        let mut m = Mesh::default();
        let mut pts = Vec::new();
        for k in (0..=8).rev() {
            let a = k as f32 / 8.0 * TOE_SWEEP;
            pts.push(at(x, SKID_D[0] - a.sin() * TOE_R, SKID_R + (1.0 - a.cos()) * TOE_R));
        }
        for k in 1..=6 {
            pts.push(at(x, SKID_D[0] + (SKID_D[1] - SKID_D[0]) * k as f32 / 6.0, SKID_R));
        }
        m.tube(&SKID_PAINT, &pts, &|_| SKID_R, 14, true);
        // the saddles where the cross tubes meet it, on top (flush underneath)
        for d in CROSS_D {
            m.tube(&SKID_PAINT, &[at(x, d - 0.07, SKID_R + 0.012), at(x, d + 0.07, SKID_R + 0.012)], &|_| 0.052, 14, true);
        }
        // the long step, clamped on the cross tubes where they turn down, and
        // braced from its outer edge to their knees
        let sh = 0.50;
        let sxs = sx * (SKID_X - 0.17);
        m.rbox(&STEP_TREAD, at(sxs, mid, sh), Vec3::new(0.07, 0.012, 1.25), 0.006, Quat::IDENTITY);
        for d in CROSS_D {
            let knee = SKID_X - 0.04;
            m.tube(&SKID_PAINT, &[at(sxs + sx * 0.055, d + 0.045, sh - 0.014), at(sx * knee, d + 0.045, cross_h(knee) + 0.02)], &|_| 0.011, 8, true);
        }
        details::skid(&mut m, sx);
        let tube = b.add(["left skid", "right skid"][side as usize], G_GEAR, m, Anim::hinge2(Drive::new(rear, 1.0 / span), Drive::new(front, -1.0 / span)), at(x, mid, SKID_R), Vec3::NEG_X, Some(mount));
        b.role(tube, Role::Gear(side));
        // the cross tubes' outer halves, each bent by its own end
        for (i, d) in CROSS_D.into_iter().enumerate() {
            let mut c = Mesh::default();
            let (x0, x1) = if sx < 0.0 { (-SKID_X, -ROOT_X + 0.04) } else { (ROOT_X - 0.04, SKID_X) };
            cross_tube(&mut c, d, x0, x1);
            details::cross_knee(&mut c, sx, d);
            let names = [["left front cross tube", "left aft cross tube"], ["right front cross tube", "right aft cross tube"]];
            let k = b.add(names[side as usize][i], G_GEAR, c, Anim::hinge(Drive::new([front, rear][i], 1.0 / lever)), at(sx * ROOT_X, d, ROOT_H), axis, None);
            b.role(k, Role::Gear(side));
        }
    }
}

// ---------------------------------------------------------------- lights, antennas, wire cutters

fn lights_antennas(b: &mut Builder) {
    let mut m = Mesh::default();
    // The anti-collision beacon under the cabin. (The fin's, the tail light
    // and the boom's antennas are in the tail's own pieces, `details`: here,
    // in the fuselage's, they would stay behind when the tail breaks off.)
    let mut belly = Mesh::default();
    belly.dome(&mt(mat::LAMP, 0.9, 0.08, 0.05).x(lamp::BEACON), at(0.0, 3.30, 0.468), Vec3::NEG_Y, 0.035, 0.045, 14, 0.0);
    // The landing light (and searchlight) under the nose, behind the chin.
    belly.lathe(&ALU, at(0.32, 1.10, 0.64), Vec3::NEG_Y, &[[0.0, 0.0], [0.10, 0.0], [0.11, 0.06], [0.10, 0.10]], 20, false);
    belly.disc(&mt(mat::LAMP, 0.95, 0.95, 0.9).x(lamp::LANDING), at(0.32, 1.10, 0.535), Vec3::new(0.0, -0.6, -0.8), Vec3::Z, 0.085, 20);
    // Blade antennas under the cabin (positions est. from photographs).
    for (d, h, up) in [(2.70f32, 0.53, -1.0f32), (4.90, 0.62, -1.0)] {
        let base = at(0.0, d, h);
        let blade = [Vec2::new(0.0, 0.0), Vec2::new(0.20, 0.0), Vec2::new(0.13, 0.22 * up.abs()), Vec2::new(0.07, 0.22)];
        let pts: Vec<Vec2> = blade.iter().map(|p| Vec2::new(p.x, p.y * up)).collect();
        belly.slab(&BLACK, &pts, &[], base + Vec3::X * 0.006, Vec3::Z, Vec3::Y, 0.012);
    }
    m.dome(&mt(mat::SATIN, 0.75, 0.75, 0.73), at(0.0, 4.55, 2.95), Vec3::Y, 0.06, 0.025, 16, 0.0);
    // The wire strike protection: the upper cutter over the windscreen, the
    // lower one under the chin (typical on HEMS and police D-3s; fitted here).
    m.tube(&SATIN_GREY, &[at(0.0, 1.42, 2.40), at(0.0, 1.18, 2.58), at(0.0, 1.10, 2.62)], &|t| 0.014 - 0.008 * t, 8, true);
    m.slab(&SATIN_GREY, &[Vec2::new(1.42, 2.40), Vec2::new(1.62, 2.53), Vec2::new(1.62, 2.58), Vec2::new(1.13, 2.61)].map(|p| Vec2::new(bz(p.x), by(p.y))), &[], Vec3::X * 0.006, Vec3::Z, Vec3::Y, 0.012);
    belly.slab(&SATIN_GREY, &[Vec2::new(0.42, 0.97), Vec2::new(0.80, 0.80), Vec2::new(0.86, 0.80), Vec2::new(0.36, 0.95)].map(|p| Vec2::new(bz(p.x), by(p.y))), &[], Vec3::X * 0.006, Vec3::Z, Vec3::Y, 0.012);
    // The pitot tubes either side of the nose, over the chin windows.
    for sx in [-1.0f32, 1.0] {
        let (p, n) = pod_at(0.62, 1.62, sx);
        m.tube(&mt(mat::STEEL, 0.6, 0.6, 0.62), &[p - n * 0.01, p + n * 0.06, p + n * 0.06 + Vec3::new(0.0, 0.0, -0.12)], &|_| 0.008, 8, true);
    }
    details::belly(&mut belly);
    wipers(&mut m);
    let k = b.fixed("lights and antennas", G_FUSE, m);
    let _ = k;
    b.fixed("belly lights and antennas", G_FUSE, belly);
}

/// Everything outside but the rotors.
pub fn build(b: &mut Builder) {
    pod(b);
    deck(b);
    shroud(b);
    stabiliser(b);
    ventral(b);
    skids(b);
    lights_antennas(b);
}
