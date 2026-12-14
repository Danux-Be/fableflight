//! The Archer III's cabin: the 1999 panel of the POH's Figure 7-15 ([P],
//! section 7), the overhead switch panel that sets the Archer III apart
//! from the earlier PA-28s, the power quadrant, and the hand-worked flap
//! lever and trim wheel between the seats.
//!
//! # Layout (from [P] Figure 7-15 and its key; positions scaled from the
//! drawing against the 41.5 in cabin, so good to a centimetre or two)
//!
//! - Left panel: the clock and the suction gauge outboard; airspeed,
//!   attitude and altimeter over turn coordinator, directional gyro and
//!   vertical speed; the annunciator panel at the top beside the altimeter
//!   and the VOR/LOC indicator under it. Lower left: the engine gauges
//!   (oil temperature, oil pressure, fuel pressure, the two fuel quantity
//!   gauges) and the tachometer next to the radios, the light dimmers.
//! - Centre: the radio stack (audio panel, GPS/com, nav/com, transponder),
//!   drawn as generic units with no maker's name; under it a row of four
//!   rockers (pitot heat is the one that works), the two-lever quadrant
//!   (throttle, mixture) with its friction knob, and the carburettor heat
//!   lever on the panel to its right (up OFF, down ON).
//! - Right panel: the ammeter (the real one is a digital readout: this is
//!   the simulator's round dial), the hour meter, cabin heat and defrost
//!   controls, the circuit breakers along the bottom.
//! - Overhead, in the roof behind the windshield's header: PRIME, START,
//!   BATT MASTR, ALTR, FUEL PUMP, MAG LEFT, MAG RIGHT, LANDG LIGHT, NAV
//!   LIGHT, STROB LIGHT, a flood light dimmer at each end ([P] 7.9, 7.13).
//! - Left side wall ahead of the seat: the fuel selector (LEFT, RIGHT, OFF).
//! - Between the seats: the flap lever (0, 10, 25, 40 degrees, a notch
//!   each) and the stabilator trim wheel; the parking brake handle under
//!   the left of the panel.
//!
//! # What works with the mouse
//!
//! Throttle, mixture (wheel); carburettor heat, pitot heat (click); flap
//! lever (wheel, a notch a detent); trim wheel and the wheel's electric trim
//! switch (wheel); parking brake (click); fuel selector (wheel or click);
//! toe brakes (hold); BATT MASTR, FUEL PUMP, MAG LEFT, MAG RIGHT, LANDG
//! LIGHT, NAV LIGHT, STROB LIGHT (click); START (hold); the overhead's left
//! dimmer (the cabin flood light) and the panel's PANEL dimmer (click); the
//! OBS, heading bug sync, altimeter setting and nav tuning knobs. A start
//! from cold follows [P] 4.5: BATT MASTR on, FUEL PUMP on, MAG LEFT on,
//! mixture rich, hold START, then MAG RIGHT on.
//!
//! # Simplified or decorative (and said so in docs/cockpit-audits/pa28.md)
//!
//! - PRIME is a fixed rocker: the simulator's engine needs no priming.
//! - ALTR moves with BATT MASTR: the simulator has one master switch.
//! - MAG LEFT and MAG RIGHT are the two halves of the simulator's one
//!   ignition (`Plane::pair_off`): the engine runs on either, and there is
//!   no rpm drop on one magneto.
//! - FUEL PUMP only shows on the fuel pressure gauge; the engine-driven
//!   pump never fails, so the engine does not need it.
//! - The annunciator lights, the avionics master and the other centre
//!   rockers, the breakers, the heater controls, the rudder trim knob, the
//!   right-hand dimmers, the audio panel and the transponder's buttons do
//!   not work. The legends are the nearest strings the shared legend table
//!   has ("PRIM" for PRIME, "ALT" for ALTR, "BATT MASTER", "STROBE LIGHT",
//!   "LANDING LIGHT"): that table may not grow (see `label`).
//! - The control wheels are the two-horn moulded wheel also used by the
//!   Bonanza here, not a copy of Piper's own; the maker's emblem is left off.
//! - Upholstery colours are an estimate (grey leather and cloth): no
//!   photograph of N343MM's cabin was found.

use super::*;
use crate::aircraft::Hotspot;
use glam::{Mat3, Quat, Vec2, Vec3};

/// The instrument panel's face and the footwell floor (body frame); the
/// panel is 70 cm ahead of the pilot's eye.
pub const PANEL_Z: f32 = -0.80;
pub const FLOOR_Y: f32 = -0.38;
/// The glareshield's top.
pub const GLARESHIELD_Y: f32 = 0.445;
/// The pilot's eye: over the front seat (occupants at station 80.5, [P]
/// section 6), behind the windshield, 66 cm over the cushion.
pub const EYE: Vec3 = Vec3::new(-0.275, 0.60, -0.10);
/// The throttle's pivot inside the quadrant (the mixture's is beside it).
pub const THROTTLE_PIVOT: Vec3 = Vec3::new(0.040, -0.045, PANEL_Z + 0.02);
/// The bottom edge of the left and right panels.
const PANEL_BOT: f32 = -0.06;
/// The centre section, which drops lower for the quadrant: x0, x1, bottom.
const CENTRE: [f32; 3] = [-0.025, 0.205, -0.125];
/// The fuel selector on the left side wall: station and height.
const SELECTOR: [f32; 2] = [-0.50, -0.03];
/// The front seats' cushion tops (x either side), and the back pair's.
const SEAT: Vec3 = Vec3::new(0.275, -0.06, -0.15);
const REAR_SEAT: Vec3 = Vec3::new(0.235, -0.045, 0.74);
const SEAT_HALF: f32 = 0.205;
/// The console between the front seats: half width, top, from and to (z).
const CONSOLE: [f32; 4] = [0.06, -0.165, -0.40, 0.20];
/// The flap lever's pivot and length, and the trim wheel's centre.
const FLAP_PIVOT: Vec3 = Vec3::new(-0.026, -0.175, 0.10);
const FLAP_LEN: f32 = 0.34;
const TRIM_WHEEL: Vec3 = Vec3::new(0.030, -0.180, 0.04);

const PANEL_COL: Mat = mt(mat::PLASTIC, 0.060, 0.061, 0.065);
const LOWER_COL: Mat = mt(mat::PLASTIC, 0.085, 0.086, 0.09);
const KNOB: Mat = mt(mat::PLASTIC, 0.02, 0.02, 0.022);
const RED: Mat = mt(mat::PLASTIC, 0.38, 0.025, 0.02);
const ROCKER: Mat = mt(mat::PLASTIC, 0.045, 0.045, 0.048);
/// (grey leather and cloth, a mid-grey carpet: estimates, see the notes)
const LEATHER: Mat = mt(mat::PLASTIC, 0.27, 0.27, 0.275);
const CLOTH: Mat = mt(mat::FABRIC, 0.20, 0.205, 0.22);
const CARPET: Mat = mt(mat::FABRIC, 0.075, 0.077, 0.085);
const LINING: Mat = mt(mat::PLASTIC, 0.55, 0.54, 0.52);
const STRAP: Mat = mt(mat::FABRIC, 0.05, 0.05, 0.055);
const FACE: Mat = mt(mat::GAUGE, 0.02, 0.02, 0.02);
const MOULDING: Mat = mt(mat::PLASTIC, 0.50, 0.49, 0.47);
const VINYL: Mat = mt(mat::PLASTIC, 0.27, 0.27, 0.275);
const KICK: Mat = mt(mat::PLASTIC, 0.13, 0.13, 0.14);
const PIPING: Mat = mt(mat::PLASTIC, 0.16, 0.16, 0.17);

/// Instrument ids (`c172::cabin::gauge`, plane.wgsl `gauge`); 72 is the
/// Archer's fuel pressure gauge.
mod g {
    pub use crate::aircraft::c172::cabin::gauge::*;
    pub const FUEL_PRESS: f32 = 72.0;
}

/// (instrument, x, y, face radius) on the panel: see the module notes.
const GAUGES: [(f32, f32, f32, f32); 16] = [
    (g::ASI, -0.365, 0.312, 0.040),
    (g::AI, -0.270, 0.312, 0.040),
    (g::ALT, -0.175, 0.312, 0.040),
    (g::TC, -0.365, 0.217, 0.040),
    (g::HI, -0.270, 0.217, 0.040),
    (g::VSI, -0.175, 0.217, 0.040),
    (g::CLOCK, -0.447, 0.322, 0.024),
    (g::SUCTION, -0.447, 0.235, 0.022),
    (g::CDI, -0.080, 0.217, 0.040),
    (g::OIL_T, -0.193, 0.124, 0.022),
    (g::OIL_P, -0.135, 0.124, 0.022),
    (g::FUEL_PRESS, -0.193, 0.065, 0.022),
    (g::FUEL_L, -0.193, 0.006, 0.022),
    (g::FUEL_R, -0.135, 0.006, 0.022),
    (g::TACH, -0.072, 0.066, 0.036),
    (g::AMPS, 0.215, 0.335, 0.022),
];
/// The radio stack's opening: x0, x1, y0, y1.
const STACK: [f32; 4] = [-0.018, 0.142, 0.196, 0.396];
/// The annunciator panel beside the altimeter: centre and half size.
const ANNUNC: [f32; 4] = [-0.080, 0.318, 0.036, 0.022];
/// The pitot heat rocker (one of the four under the stack), the
/// carburettor heat lever's slot (top: OFF) and its travel, the parking
/// brake handle and the PANEL dimmer.
const ROCKERS_Y: f32 = 0.166;
const PITOT_X: f32 = 0.077;
const CARB: Vec3 = Vec3::new(0.168, 0.040, PANEL_Z);
const CARB_TRAVEL: f32 = 0.055;
const PARK_BRAKE: Vec3 = Vec3::new(-0.405, -0.030, PANEL_Z);
const DIMMER: Vec3 = Vec3::new(-0.345, 0.050, PANEL_Z);

/// The overhead switch panel's face: its centre, the direction up its face
/// and its normal (down and aft, toward the pilots).
const OV_C: Vec3 = Vec3::new(0.0, 0.708, -0.300);
const OV_Y: Vec3 = Vec3::new(0.0, 0.8, 0.6);
const OV_N: Vec3 = Vec3::new(0.0, -0.6, 0.8);
/// The switches, left to right: the legend's two lines (the nearest the
/// legend table has: see the module notes).
const OVERHEAD: [(&str, &str); 10] = [("PRIM", ""), ("START", ""), ("BATT", "MASTER"), ("ALT", ""), ("FUEL PUMP", ""), ("MAG", "LEFT"), ("MAG", "RIGHT"), ("LANDING", "LIGHT"), ("NAV", "LIGHT"), ("STROBE", "LIGHT")];
fn ov(u: f32, v: f32, w: f32) -> Vec3 {
    OV_C + Vec3::X * u + OV_Y * v + OV_N * w
}
fn ov_rot() -> Quat {
    Quat::from_mat3(&Mat3::from_cols(Vec3::X, OV_Y, OV_N))
}
fn ov_x(i: usize) -> f32 {
    -0.135 + 0.030 * i as f32
}

pub fn build(b: &mut Builder) {
    let mut m = Mesh::default();
    lining(&mut m);
    floor(&mut m);
    panel(&mut m);
    glareshield(&mut m);
    quadrant(&mut m);
    console(&mut m);
    overhead(&mut m);
    sides(&mut m);
    b.fixed("cabin", G_FUSE, m);
    let mut s = Mesh::default();
    seats(&mut s);
    b.fixed("seats", G_FUSE, s);
    controls(b);
    switches(b);
    knobs(b);
}

// ---------------------------------------------------------------- helpers

/// Half width of the lining at station z, height y.
pub fn wall_x(z: f32, y: f32) -> f32 {
    let s = sec(z);
    0.955 * fuse_half(z, s.mid + (y - s.mid) / 0.96)
}
/// A small printed legend (white on the panel's grey); `text` must be in
/// `b747::deck::STRINGS`. (Do not add strings to that table for this
/// panel: it is a const array in the shader, and growing it took the
/// NVIDIA driver's compile from under a minute to over six.)
fn label(m: &mut Mesh, c: Vec3, ax: Vec3, ay: Vec3, hx: f32, hy: f32, text: &str) {
    use crate::aircraft::b747::deck;
    let mm = PANEL_COL.pat(pat::LEGEND).x((16 * deck::sid(text)) as f32);
    deck::rect(m, &mm, c, ax, ay, hx, hy);
}
/// A legend on the panel face.
fn plabel(m: &mut Mesh, x: f32, y: f32, hx: f32, hy: f32, text: &str) {
    label(m, Vec3::new(x, y, PANEL_Z + 0.0012), Vec3::X, Vec3::Y, hx, hy, text);
}
fn circle(c: Vec2, r: f32, n: usize) -> Vec<Vec2> {
    (0..n).map(|k| { let a = -(k as f32) / n as f32 * TAU; c + Vec2::new(a.cos(), a.sin()) * r }).collect()
}
/// Strap or bar between two points, `w` wide, lying flat against `n`.
fn strap(m: &mut Mesh, mm: &Mat, a: Vec3, c: Vec3, n: Vec3, w: f32, t: f32) {
    let d = (c - a).normalize();
    let x = n.cross(d).normalize();
    let rot = Quat::from_mat3(&Mat3::from_cols(x, d, x.cross(d)));
    m.rbox(mm, (a + c) * 0.5, Vec3::new(w * 0.5, (c - a).length() * 0.5, t * 0.5), t * 0.45, rot);
}

/// A swept solid along the centreline `pts`: at fraction `t` of its length
/// the cross-section `sec(t, a)` (a from 0 to TAU) is a point in the local
/// frame, x along `refd` (kept square to the path) and y across it. Grips,
/// handles and levers with real cross-sections rather than boxes.
fn sweep(m: &mut Mesh, mm: &Mat, pts: &[Vec3], refd: Vec3, sec: &dyn Fn(f32, f32) -> Vec2, segs: usize, caps: bool) {
    let n = pts.len();
    let mut len = vec![0.0f32; n];
    for i in 1..n {
        len[i] = len[i - 1] + (pts[i] - pts[i - 1]).length();
    }
    let total = len[n - 1].max(1e-6);
    let mut rows: Vec<Vec<SP>> = Vec::with_capacity(n);
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let tang = (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize();
        let x = (refd - tang * refd.dot(tang)).normalize();
        let y = tang.cross(x);
        frames.push(tang);
        let t = len[i] / total;
        rows.push((0..=segs).map(|k| { let a = k as f32 / segs as f32 * TAU; let s = sec(t, a); (pts[i] + x * s.x + y * s.y, [a * 0.01, len[i]], 0.0) }).collect());
    }
    m.grid(mm, &rows, true, true);
    if caps {
        for (i, d) in [(0usize, -1.0f32), (n - 1, 1.0)] {
            let ring: Vec<Vec3> = rows[i][..segs].iter().map(|s| s.0).collect();
            let c = ring.iter().copied().sum::<Vec3>() / segs as f32;
            m.fan(mm, c, &ring, frames[i] * d);
        }
    }
}
/// A smooth curve through the control points (Catmull-Rom), `per` points a span.
fn spline(ctl: &[Vec3], per: usize) -> Vec<Vec3> {
    let n = ctl.len();
    let p = |i: isize| ctl[i.clamp(0, n as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let (a, b, c, d) = (p(i as isize - 1), p(i as isize), p(i as isize + 1), p(i as isize + 2));
        for k in 0..per {
            let t = k as f32 / per as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3));
        }
    }
    out.push(ctl[n - 1]);
    out
}
/// A rounded-rectangle (superellipse) cross-section, half sizes `w` and `h`.
fn rsec(a: f32, w: f32, h: f32) -> Vec2 {
    let (c, s) = (a.cos(), a.sin());
    Vec2::new(w * c.signum() * c.abs().powf(0.45), h * s.signum() * s.abs().powf(0.45))
}

/// The cabin floor's height at station z: flat in the footwells, then over
/// the wing's skin, which runs through under the front seats (the main spar
/// under the back seat's front edge), and never under the belly skin.
pub fn floor_y(z: f32) -> f32 {
    static T: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    const Z0: f32 = FIREWALL_Z;
    const STEP: f32 = 0.01;
    let t = T.get_or_init(|| {
        let f = wing_foil();
        let (k0, k1) = (wing_sect(ROOT), wing_sect(0.56));
        let (le, te) = (k0.le.z, k0.le.z + k0.c);
        let top = |z: f32| {
            let mut y = wing_top(&f, ROOT, z).y;
            if z > k1.le.z {
                y = y.max(wing_top(&f, 0.56, z).y);
            }
            y + 0.03
        };
        let over = |z: f32| if z > le + 0.002 && z < te - 0.002 { top(z) } else { FLOOR_Y };
        let n = ((TAILCONE_Z - Z0) / STEP) as usize + 2;
        (0..n)
            .map(|i| {
                let z = Z0 + i as f32 * STEP;
                // A short ramp up to the leading edge, and down behind the trailing edge.
                let ramp = if z > le - 0.07 && z <= le + 0.002 {
                    FLOOR_Y + (top(le + 0.004) - FLOOR_Y) * smoothstep(le - 0.07, le + 0.002, z)
                } else if z >= te - 0.002 && z < te + 0.07 {
                    FLOOR_Y + (top(te - 0.004) - FLOOR_Y) * (1.0 - smoothstep(te - 0.002, te + 0.07, z))
                } else {
                    FLOOR_Y
                };
                over(z).max(ramp).max(FLOOR_Y).max(sec(z).bot + 0.05)
            })
            .collect()
    });
    let u = ((z - Z0) / STEP).clamp(0.0, (t.len() - 2) as f32);
    let i = u.floor() as usize;
    t[i] + (t[i + 1] - t[i]) * (u - i as f32)
}

// ---------------------------------------------------------------- shell

/// The lining: the skin's section a little inside it, from the firewall to
/// the baggage bulkhead; vinyl low on the walls, cloth headliner above.
/// The windows are cut out of it in the shader.
fn lining(m: &mut Mesh) {
    let (z0, z1) = (FIREWALL_Z + 0.01, TAILCONE_Z - 0.10);
    let nz = 90;
    let nt = 40;
    let rows: Vec<Vec<SP>> = (0..=nz)
        .map(|i| {
            let z = z0 + (z1 - z0) * i as f32 / nz as f32;
            let s = sec(z);
            (0..=nt)
                .map(|k| {
                    let th = k as f32 / nt as f32 * PI;
                    let p = sec_pt(&s, th);
                    let q = Vec2::new(p.x * 0.955, s.mid + (p.y - s.mid) * 0.96);
                    (Vec3::new(q.x, q.y, z), [z, th], 0.0)
                })
                .collect()
        })
        .collect();
    let mut half = Mesh::default();
    half.grid(&LINING.pat(pat::LINING), &rows, false, true);
    for v in &mut half.v {
        let y = v.pos[1];
        let c = if y > 0.66 {
            v.mat[0] = mat::FABRIC;
            Vec3::new(0.58, 0.57, 0.55)
        } else if y < 0.0 {
            Vec3::new(0.17, 0.17, 0.18)
        } else {
            Vec3::new(0.40, 0.39, 0.38)
        };
        v.col = [c.x, c.y, c.z, 1.0];
    }
    m.append(&half.mirror_x());
    m.append(&half);
    // The baggage bulkhead at the back.
    let s = sec(z1);
    let ring: Vec<Vec3> = (0..48).map(|k| { let p = sec_pt(&s, k as f32 / 48.0 * TAU); Vec3::new(p.x * 0.95, s.mid + (p.y - s.mid) * 0.95, z1) }).collect();
    m.fan(&LINING, Vec3::new(0.0, s.mid, z1), &ring, Vec3::NEG_Z);
    // The firewall's cabin side under the glareshield: an insulating blanket.
    let fz = FIREWALL_Z + 0.015;
    // (fine enough down the sides to follow the section's round lower
    // corners, and into the lining a little: no slot to the skin beyond)
    m.patch(&mt(mat::SATIN, 0.10, 0.10, 0.10), 8, 40, false, |a, c| {
        let y = FLOOR_Y - 0.01 + (0.40 - FLOOR_Y) * c;
        let x = (2.0 * a - 1.0) * (wall_x(fz, y) + 0.004);
        (Vec3::new(x, y, fz), [x, y], 0.0)
    });
}


/// The carpeted floor, wall to wall, with heel pads in the front footwells.
fn floor(m: &mut Mesh) {
    // (from just ahead of the firewall's blanket: no slot to the belly skin)
    let (z0, z1) = (FIREWALL_Z + 0.012, TAILCONE_Z - 0.11);
    let carpet = CARPET.pat(pat::CARPET);
    m.patch(&carpet, 220, 10, false, |a, c| {
        let z = z0 + (z1 - z0) * a;
        let y = floor_y(z);
        let x = (2.0 * c - 1.0) * (wall_x(z, y) + 0.004);
        (Vec3::new(x, y, z), [z, x], 0.0)
    });
    for xs in [-SEAT.x, SEAT.x] {
        m.rbox(&RUBBER, Vec3::new(xs, FLOOR_Y + 0.004, -0.80), Vec3::new(0.12, 0.004, 0.10), 0.003, Quat::IDENTITY);
        // The seat tracks on the floor over the wing.
        for dx in [-0.15f32, 0.15] {
            let rail: Vec<Vec3> = (0..=12).map(|k| { let z = SEAT.z - 0.27 + 0.50 * k as f32 / 12.0; Vec3::new(xs + dx, floor_y(z) + 0.006, z) }).collect();
            m.tube(&ALU.pat(pat::KNURL), &rail, &|_| 0.008, 6, true);
        }
    }
}

// ---------------------------------------------------------------- panel

/// The panel's outline: the side edges follow the lining, the centre
/// section drops lower for the quadrant, its corners chamfered.
fn panel_outline() -> Vec<Vec2> {
    let side = |y: f32| wall_x(PANEL_Z, y) - 0.006;
    let [x0, x1, yb] = CENTRE;
    let mut o = vec![
        Vec2::new(-side(PANEL_BOT), PANEL_BOT),
        Vec2::new(x0 - 0.018, PANEL_BOT),
        Vec2::new(x0, PANEL_BOT - 0.018),
        Vec2::new(x0, yb + 0.014),
        Vec2::new(x0 + 0.014, yb),
        Vec2::new(x1 - 0.014, yb),
        Vec2::new(x1, yb + 0.014),
        Vec2::new(x1, PANEL_BOT - 0.018),
        Vec2::new(x1 + 0.018, PANEL_BOT),
    ];
    let top = GLARESHIELD_Y - 0.03;
    for k in 0..=12 {
        let y = PANEL_BOT + (top - PANEL_BOT) * k as f32 / 12.0;
        o.push(Vec2::new(side(y), y));
    }
    for k in (1..=12).rev() {
        let y = PANEL_BOT + (top - PANEL_BOT) * k as f32 / 12.0;
        o.push(Vec2::new(-side(y), y));
    }
    o
}

/// A toggle switch in its bezel on the panel (fixed: these do not work).
fn toggle(m: &mut Mesh, x: f32, y: f32, up: bool) {
    let f = PANEL_Z + 0.0005;
    m.lathe(&CHROME, Vec3::new(x, y, f), Vec3::Z, &[[0.0058, 0.0], [0.0058, 0.0025], [0.0042, 0.0045], [0.0032, 0.0045]], 14, false);
    let a = Vec3::new(x, y, f + 0.004);
    let tip = a + Vec3::new(0.0, if up { 0.0085 } else { -0.0085 }, 0.011);
    m.tube(&CHROME, &[a, tip], &|t| 0.0021 - 0.0006 * t, 8, false);
    m.dome(&CHROME, tip, (tip - a).normalize(), 0.0026, 0.002, 8, 0.0);
}
/// A push-pull control: chrome shaft, a round knob with a flat face.
fn push_pull(m: &mut Mesh, c: Vec3, knob: &Mat) {
    m.lathe(&CHROME, c, Vec3::Z, &[[0.0075, 0.0], [0.0075, 0.002], [0.0035, 0.003], [0.0035, 0.012]], 14, false);
    m.lathe(knob, c + Vec3::Z * 0.012, Vec3::Z, &[[0.0035, 0.0], [0.010, 0.002], [0.0105, 0.010], [0.0085, 0.013], [0.0, 0.013]], 18, true);
}
/// A rocker switch's bezel on the panel face at (x, y).
fn rocker_bezel(m: &mut Mesh, x: f32, y: f32) {
    m.rbox(&BLACK, Vec3::new(x, y, PANEL_Z + 0.0015), Vec3::new(0.0105, 0.0155, 0.0015), 0.002, Quat::IDENTITY);
}

fn panel(m: &mut Mesh) {
    let z = PANEL_Z;
    let f = z + 0.0005;
    let [x0, x1, yb] = CENTRE;
    let rect_hole = |c: [f32; 4]| vec![Vec2::new(c[0] - c[2], c[1] - c[3]), Vec2::new(c[0] - c[2], c[1] + c[3]), Vec2::new(c[0] + c[2], c[1] + c[3]), Vec2::new(c[0] + c[2], c[1] - c[3])];
    let mut holes: Vec<Vec<Vec2>> = GAUGES.iter().map(|g| circle(Vec2::new(g.1, g.2), g.3 + 0.001, 32)).collect();
    holes.push(vec![Vec2::new(STACK[0], STACK[2]), Vec2::new(STACK[0], STACK[3]), Vec2::new(STACK[1], STACK[3]), Vec2::new(STACK[1], STACK[2])]);
    holes.push(rect_hole(ANNUNC));
    m.slab(&PANEL_COL.pat(pat::PANEL), &panel_outline(), &holes, Vec3::new(0.0, 0.0, z), Vec3::X, Vec3::Y, 0.012);
    // A lighter sub-panel round the quadrant, under the row of rockers.
    let sub = LOWER_COL.pat(pat::PANEL);
    let o = [Vec2::new(x0 + 0.004, yb + 0.016), Vec2::new(x0 + 0.016, yb + 0.004), Vec2::new(x1 - 0.016, yb + 0.004), Vec2::new(x1 - 0.004, yb + 0.016), Vec2::new(x1 - 0.004, 0.130), Vec2::new(x0 + 0.004, 0.130)];
    m.slab(&sub, &o, &[], Vec3::new(0.0, 0.0, z + 0.0012), Vec3::X, Vec3::Y, 0.0012);
    strap(m, &BLACK, Vec3::new(x0, 0.133, f + 0.0008), Vec3::new(x1, 0.133, f + 0.0008), Vec3::Z, 0.004, 0.0008);

    // Instruments: the recessed face, its bezel and four screws.
    for (k, &(id, x, y, r)) in GAUGES.iter().enumerate() {
        if r == 0.0 {
            continue;
        }
        let c = Vec3::new(x, y, z - 0.010);
        m.disc(&FACE.x(id), c, Vec3::Z, Vec3::Y, r, 40);
        m.lathe(&BLACK, c, Vec3::Z, &[[r, 0.0], [r, 0.0095], [r + 0.0035, 0.0125], [r + 0.0065, 0.0112], [r + 0.0068, 0.0098]], 40, false);
        let q = r * 1.06;
        for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.screw(&SCREW_BLACK, Vec3::new(x + dx * q, y + dy * q, f), Vec3::Z, if r > 0.03 { 0.0028 } else { 0.0022 }, k as f32 * 4.0 + dx + dy * 2.0);
        }
    }
    // Legends by the small gauges (the big dials carry their own).
    for &(x, y, w, text) in &[(-0.193f32, 0.154f32, 0.011f32, "OIL T"), (-0.135, 0.154, 0.011, "OIL P"), (-0.193, 0.095, 0.009, "FUEL"), (-0.160, 0.095, 0.011, "PRESS"), (-0.193, -0.024, 0.010, "LEFT"), (-0.135, -0.024, 0.011, "RIGHT"), (-0.164, 0.036, 0.016, "FUEL QTY"), (0.215, 0.366, 0.007, "AMP")] {
        plabel(m, x, y, w, 0.0035, text);
    }
    // The radio stack: audio panel, GPS and com, nav and com, transponder
    // (generic units: no maker's name or logo on any of them).
    let units: [(f32, f32, f32); 4] = [(0.396, 0.364, -1.0), (0.362, 0.294, 3.0), (0.292, 0.244, 0.0), (0.242, 0.196, 2.0)];
    for (k, &(y1, y0, disp)) in units.iter().enumerate() {
        let (cx, cy) = ((STACK[0] + STACK[1]) * 0.5, (y0 + y1) * 0.5);
        let (hx, hy) = ((STACK[1] - STACK[0]) * 0.5 - 0.001, (y1 - y0) * 0.5 - 0.0012);
        m.rbox(&mt(mat::PLASTIC, 0.04, 0.041, 0.045), Vec3::new(cx, cy, z - 0.003), Vec3::new(hx, hy, 0.008), 0.0025, Quat::IDENTITY);
        let fz = z + 0.0051;
        if disp >= 0.0 {
            let (dw, dh) = if disp == 3.0 { (0.042, 0.026) } else { (0.046, 0.0085) };
            let dx = cx - 0.012;
            m.rbox(&BLACK, Vec3::new(dx, cy + 0.003, fz - 0.0005), Vec3::new(dw + 0.003, dh + 0.003, 0.001), 0.001, Quat::IDENTITY);
            crate::aircraft::c172::cabin::rect(m, &mt(mat::DISPLAY, 0.0, 0.0, 0.0).x(disp), Vec3::new(dx, cy + 0.003, fz + 0.0007), Vec3::X, Vec3::Y, dw, dh);
            // Concentric knobs on the right (the nav-com's is a moving
            // target of its own: see `knobs`), a volume knob on the left.
            if disp != 0.0 {
                let kn = Vec3::new(STACK[1] - 0.014, cy - hy * 0.25, fz);
                m.lathe(&KNOB.pat(pat::KNURL), kn, Vec3::Z, &[[0.010, 0.0], [0.010, 0.008], [0.0088, 0.009], [0.0, 0.009]], 20, false);
                m.lathe(&KNOB.pat(pat::KNURL), kn + Vec3::Z * 0.009, Vec3::Z, &[[0.006, 0.0], [0.006, 0.008], [0.005, 0.009], [0.0, 0.009]], 16, false);
            }
            m.lathe(&KNOB, Vec3::new(STACK[0] + 0.010, cy + hy * 0.35, fz), Vec3::Z, &[[0.0055, 0.0], [0.0055, 0.006], [0.0, 0.007]], 14, false);
        }
        // Push buttons along the bottom (the audio panel: one row, with lamps).
        let nb = if disp == -1.0 { 9 } else if disp == 3.0 { 6 } else { 4 };
        for i in 0..nb {
            let (bx, by) = if disp == -1.0 { (STACK[0] + 0.012 + i as f32 * 0.0155, cy - 0.002) } else { (cx - 0.05 + i as f32 * 0.018, y0 + 0.0072) };
            m.rbox(&mt(mat::PLASTIC, 0.09, 0.09, 0.095).pat(pat::PLACARD), Vec3::new(bx, by, fz + 0.002), Vec3::new(0.0055, 0.0035, 0.0025), 0.0012, Quat::IDENTITY);
            if disp == -1.0 && i % 2 == 0 {
                m.disc(&mt(mat::LAMP, 0.2, 0.9, 0.3).x(lamp::ANNUNC), Vec3::new(bx, by + 0.0068, fz + 0.0005), Vec3::Z, Vec3::Y, 0.0012, 8);
            }
        }
        for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, 1.0)] {
            m.screw(&SCREW_BLACK, Vec3::new(cx + dx * (hx - 0.004), cy + dy * (hy - 0.003), fz), Vec3::Z, 0.0016, k as f32 * 3.0 + dx);
        }
    }
    // The annunciator panel: two rows of four lenses (unlit: see the notes)
    // in a black frame, the press-to-test button beside it.
    let [ax, ay, aw, ah] = ANNUNC;
    m.rbox(&BLACK, Vec3::new(ax, ay, z - 0.004), Vec3::new(aw, ah, 0.006), 0.002, Quat::IDENTITY);
    for r in 0..2 {
        for i in 0..4 {
            let col = if r == 0 && i < 2 { mt(mat::PLASTIC, 0.13, 0.015, 0.01) } else if r == 1 && i == 3 { mt(mat::PLASTIC, 0.015, 0.075, 0.025) } else { mt(mat::PLASTIC, 0.14, 0.085, 0.01) };
            m.rbox(&col, Vec3::new(ax - 0.0255 + i as f32 * 0.017, ay + 0.0095 - r as f32 * 0.019, f + 0.002), Vec3::new(0.0076, 0.0082, 0.0012), 0.001, Quat::IDENTITY);
        }
    }
    m.lathe(&mt(mat::PLASTIC, 0.08, 0.08, 0.085), Vec3::new(ax, ay + ah + 0.016, f), Vec3::Z, &[[0.0055, 0.0], [0.0055, 0.004], [0.004, 0.006], [0.0, 0.006]], 14, false);
    plabel(m, ax + 0.022, ay + ah + 0.016, 0.007, 0.003, "TEST");

    // The row of four rockers under the stack (pitot heat moves: `switches`).
    for (i, text) in ["RADIO", "", "", "PITOT HEAT"].iter().enumerate() {
        let x = PITOT_X - 0.090 + i as f32 * 0.030;
        rocker_bezel(m, x, ROCKERS_Y);
        if i < 3 {
            m.rbox(&ROCKER, Vec3::new(x, ROCKERS_Y, f + 0.0045), Vec3::new(0.0078, 0.0125, 0.0035), 0.002, Quat::from_rotation_x(if i == 0 { -0.15 } else { 0.15 }));
        }
        if !text.is_empty() {
            plabel(m, x, ROCKERS_Y - 0.021, if i == 3 { 0.013 } else { 0.008 }, 0.0031, text);
        }
    }
    // The carburettor heat lever's slot and its legends.
    m.rbox(&BLACK, CARB + Vec3::new(0.0, -CARB_TRAVEL * 0.5, 0.001), Vec3::new(0.0045, CARB_TRAVEL * 0.5 + 0.008, 0.0012), 0.002, Quat::IDENTITY);
    plabel(m, CARB.x + 0.019, CARB.y, 0.006, 0.0032, "OFF");
    plabel(m, CARB.x + 0.017, CARB.y - CARB_TRAVEL, 0.0045, 0.0032, "ON");
    // The left panel's lower edge: the dimmers (PANEL turns: `switches`),
    // the parking brake's legend, the ELT's remote switch at the far left.
    for (i, text) in ["PANEL", "RADIO", "LIGHTS"].iter().enumerate() {
        let p = DIMMER + Vec3::new(-0.045 * i as f32, 0.0, 0.0005);
        m.lathe(&CHROME, p, Vec3::Z, &[[0.009, 0.0], [0.009, 0.0015], [0.004, 0.0025]], 14, false);
        if i > 0 {
            dimmer_knob(m, p);
        }
        plabel(m, p.x, p.y + 0.0185, 0.011, 0.0032, text);
    }
    plabel(m, PARK_BRAKE.x, PARK_BRAKE.y + 0.021, 0.02, 0.0036, "PARK BRAKE");
    m.rbox(&mt(mat::PLASTIC, 0.5, 0.3, 0.02).pat(pat::PLACARD), Vec3::new(-0.455, 0.150, f + 0.002), Vec3::new(0.016, 0.022, 0.002), 0.002, Quat::IDENTITY);
    toggle(m, -0.455, 0.150, false);

    // The right panel: the hour meter, two blanking plates where a second
    // set of instruments would go, the heater and defroster push-pulls, the
    // circuit breakers in two rows along the bottom.
    m.rbox(&BLACK, Vec3::new(0.300, 0.335, f + 0.002), Vec3::new(0.022, 0.009, 0.003), 0.002, Quat::IDENTITY);
    crate::aircraft::c172::cabin::rect(m, &mt(mat::DISPLAY, 0.0, 0.0, 0.0).x(5.0), Vec3::new(0.300, 0.335, f + 0.0055), Vec3::X, Vec3::Y, 0.018, 0.006);
    for (x, y) in [(0.300f32, 0.235f32), (0.400, 0.235)] {
        let c = Vec3::new(x, y, f);
        m.lathe(&mt(mat::PLASTIC, 0.07, 0.071, 0.075), c, Vec3::Z, &[[0.043, 0.0], [0.043, 0.0012], [0.041, 0.002], [0.0, 0.002]], 32, false);
        for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            m.screw(&SCREW_BLACK, c + Vec3::new(dx * 0.039, dy * 0.039, 0.002), Vec3::Z, 0.0026, y * 40.0 + dx + dy * 2.0 + x);
        }
    }
    for (x, text, w) in [(0.385f32, "CABIN", 0.011f32), (0.435, "DEFOG", 0.011)] {
        push_pull(m, Vec3::new(x, 0.335, f), &KNOB);
        plabel(m, x, 0.357, w, 0.0034, text);
    }
    const CB: [[&str; 8]; 2] = [["FUEL PUMP", "START", "LANDING", "NAV", "STROBE", "PITOT HEAT", "PANEL", "FLAP"], ["COMM 1", "NAV 1", "COMM 2", "XPDR", "AUDIO", "RADIO", "TRIM", "SPARE"]];
    for (r, row) in CB.iter().enumerate() {
        for (i, text) in row.iter().enumerate() {
            let p = Vec3::new(0.252 + i as f32 * 0.030, 0.028 - r as f32 * 0.046, f);
            m.lathe(&BLACK, p, Vec3::Z, &[[0.0065, 0.0], [0.0065, 0.002], [0.0048, 0.003], [0.0048, 0.009], [0.004, 0.0105], [0.0, 0.0105]], 12, false);
            m.disc(&PAINT_WHITE, p + Vec3::Z * 0.0106, Vec3::Z, Vec3::Y, 0.0022, 8);
            plabel(m, p.x, p.y - 0.0145, 0.0125, 0.0031, text);
        }
    }
    let plate = mt(mat::PLASTIC, 0.16, 0.16, 0.15).pat(pat::PLACARD);
    m.rbox(&plate, Vec3::new(0.35, 0.130, f), Vec3::new(0.07, 0.014, 0.0005), 0.0003, Quat::IDENTITY);
    m.rbox(&plate, Vec3::new(-0.40, 0.085, f), Vec3::new(0.035, 0.006, 0.0005), 0.0003, Quat::IDENTITY);
    // The screws round the panel.
    for (x, y) in [(-0.47f32, 0.385f32), (0.47, 0.385), (-0.50, PANEL_BOT + 0.012), (0.50, PANEL_BOT + 0.012), (-0.035, 0.385), (0.16, 0.385), (x0 + 0.014, yb + 0.022), (x1 - 0.014, yb + 0.022), (-0.30, PANEL_BOT + 0.010), (0.23, 0.385), (-0.20, 0.385), (0.36, 0.180)] {
        m.screw(&SCREW_BLACK, Vec3::new(x, y, f), Vec3::Z, 0.0026, x * 11.0 + y);
    }
    // The compass, hung at the windshield's centre over the glareshield.
    let c = Vec3::new(0.0, GLARESHIELD_Y + 0.055, PANEL_Z - 0.10);
    m.rbox(&BLACK, c + Vec3::new(0.0, -0.036, -0.012), Vec3::new(0.012, 0.014, 0.012), 0.005, Quat::IDENTITY);
    m.rbox(&BLACK, c, Vec3::new(0.034, 0.028, 0.03), 0.011, Quat::IDENTITY);
    crate::aircraft::c172::cabin::rect(m, &FACE.x(g::COMPASS), c + Vec3::Z * 0.0302, Vec3::X, Vec3::Y, 0.025, 0.016);
}

/// A dimmer's knurled knob with its white index.
fn dimmer_knob(m: &mut Mesh, p: Vec3) {
    m.lathe(&KNOB.pat(pat::KNURL), p + Vec3::Z * 0.0025, Vec3::Z, &[[0.0075, 0.0], [0.0075, 0.009], [0.0062, 0.0105], [0.0, 0.0105]], 18, false);
    m.rbox(&PAINT_WHITE, p + Vec3::new(0.0, 0.0045, 0.0132), Vec3::new(0.0007, 0.0025, 0.0003), 0.0002, Quat::IDENTITY);
}

/// The glareshield: a padded brow along the panel's top edge, then a shelf
/// forward to the windshield's foot, kept inside the skin.
fn glareshield(m: &mut Mesh) {
    let z = PANEL_Z;
    let gs = mt(mat::FABRIC, 0.022, 0.022, 0.024);
    let top = GLARESHIELD_Y - 0.03;
    let hw = |y: f32| wall_x(z, y) - 0.01;
    let brow: Vec<Vec3> = (0..=24).map(|k| { let x = (k as f32 / 12.0 - 1.0) * hw(top); Vec3::new(x, top + 0.012, z + 0.012) }).collect();
    m.tube(&mt(mat::PLASTIC, 0.03, 0.03, 0.032), &brow, &|_| 0.016, 12, true);
    m.patch(&gs, 30, 12, false, |a, c| {
        let zz = z + 0.02 - c * (z + 0.02 - (FIREWALL_Z + 0.06));
        let x = (2.0 * a - 1.0) * hw(top);
        let y = GLARESHIELD_Y - 0.002 - 0.012 * c;
        // Under the cowl deck and the windshield, inside the walls.
        let y = y.min(fuse_top(zz, x) - 0.02);
        let xc = x.signum() * x.abs().min(wall_x(zz, y) - 0.012);
        let y = y.min(fuse_top(zz, xc) - 0.02);
        (Vec3::new(xc, y, zz), [x, c], 0.0)
    });
    // The face under the brow, down to the panel (hides the panel's back).
    m.patch(&gs, 24, 2, false, |a, c| {
        let x = (2.0 * a - 1.0) * hw(top);
        (Vec3::new(x, top + c * (GLARESHIELD_Y - top), z - 0.002), [x, c], 0.0)
    });
}

/// The power quadrant's housing, standing out of the sub-panel: the two
/// slots, the legends, the friction knob on its right side ([P] 7.9).
fn quadrant(m: &mut Mesh) {
    let q = THROTTLE_PIVOT;
    let (x0, x1) = (q.x - 0.025, q.x + 0.070);
    let c = Vec3::new((x0 + x1) * 0.5, q.y + 0.010, PANEL_Z + 0.02);
    m.rbox(&PANEL_COL.pat(pat::PANEL), c, Vec3::new((x1 - x0) * 0.5, 0.032, 0.022), 0.006, Quat::IDENTITY);
    let top = c.y + 0.032;
    for k in 0..2 {
        let x = q.x + k as f32 * 0.045;
        m.rbox(&mt(mat::BLACK, 0.004, 0.004, 0.004), Vec3::new(x, top + 0.0004, PANEL_Z + 0.02), Vec3::new(0.004, 0.0012, 0.019), 0.001, Quat::IDENTITY);
        for s in [-1.0f32, 1.0] {
            m.rbox(&mt(mat::FABRIC, 0.015, 0.015, 0.016), Vec3::new(x + s * 0.0042, top + 0.0005, PANEL_Z + 0.02), Vec3::new(0.0012, 0.0008, 0.0185), 0.0005, Quat::IDENTITY);
        }
    }
    let fz = PANEL_Z + 0.0425;
    for (k, (text, w)) in [("THROTTLE", 0.019f32), ("MIXTURE", 0.018)].iter().enumerate() {
        label(m, Vec3::new(q.x + k as f32 * 0.045, c.y + 0.016, fz), Vec3::X, Vec3::Y, *w, 0.0036, text);
    }
    for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.screw(&SCREW_BLACK, Vec3::new(c.x + dx * ((x1 - x0) * 0.5 - 0.007), c.y + dy * 0.024, fz), Vec3::Z, 0.0019, dx * 3.0 + dy);
    }
    let fk = Vec3::new(x1, c.y - 0.004, PANEL_Z + 0.022);
    m.lathe(&CHROME, fk, Vec3::X, &[[0.009, 0.0], [0.009, 0.0015], [0.0035, 0.0025], [0.0035, 0.006]], 16, false);
    m.lathe(&KNOB.pat(pat::KNURL), fk + Vec3::X * 0.006, Vec3::X, &[[0.0, 0.0], [0.0085, 0.0], [0.0095, 0.0015], [0.0095, 0.010], [0.0085, 0.0115], [0.0, 0.0115]], 24, false);
}

/// The console on the floor between the front seats: the flap lever's
/// slot with its notch placard and the trim wheel's well with the trim
/// indicator beside it, the rudder trim knob at its forward end.
fn console(m: &mut Mesh) {
    let [hw, top, z0, z1] = CONSOLE;
    let col = LOWER_COL.pat(pat::PANEL);
    let o = [Vec2::new(z0, FLOOR_Y - 0.01), Vec2::new(z0, top - 0.03), Vec2::new(z0 + 0.04, top), Vec2::new(z1, top), Vec2::new(z1, FLOOR_Y - 0.01)];
    // (outline in z and y, extruded across the console)
    m.slab(&col, &o.map(|p| Vec2::new(-p.x, p.y)), &[], Vec3::new(-hw, 0.0, 0.0), Vec3::NEG_Z, Vec3::Y, 0.0);
    m.slab(&col, &o, &[], Vec3::new(hw, 0.0, 0.0), Vec3::Z, Vec3::Y, 0.0);
    m.rbox(&col, Vec3::new(0.0, top - 0.004, (z0 + 0.04 + z1) * 0.5), Vec3::new(hw, 0.004, (z1 - z0 - 0.04) * 0.5), 0.003, Quat::IDENTITY);
    let nose = Quat::from_rotation_x(-(0.03f32).atan2(0.04));
    m.rbox(&col, Vec3::new(0.0, top - 0.017, z0 + 0.019), Vec3::new(hw, 0.004, 0.027), 0.003, nose);
    m.rbox(&col, Vec3::new(0.0, (top - 0.03 + FLOOR_Y) * 0.5, z0 + 0.002), Vec3::new(hw, (top - 0.03 - FLOOR_Y) * 0.5, 0.003), 0.002, Quat::IDENTITY);
    m.rbox(&col, Vec3::new(0.0, (top + FLOOR_Y) * 0.5 - 0.04, z1 - 0.002), Vec3::new(hw, (top - FLOOR_Y) * 0.5 + 0.04, 0.003), 0.002, Quat::IDENTITY);
    // The flap lever's slot, and the trim wheel's well.
    let y = top + 0.0005;
    m.rbox(&BLACK, Vec3::new(FLAP_PIVOT.x, y, FLAP_PIVOT.z - 0.10), Vec3::new(0.0075, 0.0008, 0.13), 0.0005, Quat::IDENTITY);
    m.rbox(&BLACK, Vec3::new(TRIM_WHEEL.x, y, TRIM_WHEEL.z), Vec3::new(0.011, 0.0008, 0.052), 0.0005, Quat::IDENTITY);
    // The trim indicator beside the wheel (nose down forward).
    let sc = Vec3::new(TRIM_WHEEL.x - 0.026, y + 0.0006, TRIM_WHEEL.z);
    crate::aircraft::c172::cabin::rect(m, &FACE.x(g::TRIM_SCALE), sc, Vec3::X, Vec3::NEG_Z, 0.008, 0.045);
    label(m, Vec3::new(0.0, y + 0.0006, TRIM_WHEEL.z + 0.070), Vec3::X, Vec3::NEG_Z, 0.009, 0.0035, "TRIM");
    label(m, sc + Vec3::new(0.0, 0.0, -0.054), Vec3::X, Vec3::NEG_Z, 0.005, 0.003, "ND");
    label(m, sc + Vec3::new(0.0, 0.0, 0.054), Vec3::X, Vec3::NEG_Z, 0.005, 0.003, "NU");
    label(m, Vec3::new(FLAP_PIVOT.x + 0.045, y + 0.0006, FLAP_PIVOT.z - 0.19), Vec3::X, Vec3::NEG_Z, 0.011, 0.0035, "FLAPS");
    // The rudder trim knob on the console's nose (decorative).
    let rk = Vec3::new(0.025, top - 0.016, z0 + 0.020);
    let n = nose * Vec3::Y;
    m.lathe(&CHROME, rk, n, &[[0.011, 0.0], [0.011, 0.0015], [0.005, 0.003]], 16, false);
    m.lathe(&KNOB.pat(pat::KNURL), rk + n * 0.003, n, &[[0.0, 0.0], [0.0125, 0.0], [0.0135, 0.002], [0.0135, 0.012], [0.012, 0.014], [0.0, 0.014]], 24, false);
    label(m, rk + nose * Vec3::new(-0.050, 0.0045, 0.0), Vec3::X, nose * Vec3::NEG_Z, 0.019, 0.0033, "RUDDER TRIM");
}

/// The overhead switch panel's housing in the roof, its bezels, legends and
/// the fixed PRIME rocker (the others move: `switches`).
fn overhead(m: &mut Mesh) {
    let rot = ov_rot();
    let col = mt(mat::PLASTIC, 0.085, 0.086, 0.09);
    m.rbox(&col.pat(pat::PANEL), ov(0.0, 0.0, -0.012), Vec3::new(0.202, 0.036, 0.012), 0.006, rot);
    // (a fairing up to the headliner behind it)
    m.rbox(&MOULDING, ov(0.0, 0.006, -0.026), Vec3::new(0.212, 0.040, 0.010), 0.008, rot);
    for (i, (a, c)) in OVERHEAD.iter().enumerate() {
        let u = ov_x(i);
        m.rbox(&BLACK, ov(u, 0.0, 0.0012), Vec3::new(0.0105, 0.0150, 0.0012), 0.002, rot);
        let wide = |t: &str| 0.0021 * t.len() as f32;
        if c.is_empty() {
            label(m, ov(u, -0.024, 0.0006), Vec3::X, OV_Y, wide(a).min(0.0135), 0.0031, a);
        } else {
            label(m, ov(u, 0.0245, 0.0006), Vec3::X, OV_Y, wide(a).min(0.0135), 0.0031, a);
            label(m, ov(u, -0.024, 0.0006), Vec3::X, OV_Y, wide(c).min(0.0135), 0.0031, c);
        }
        if i == 0 {
            m.rbox(&ROCKER, ov(u, 0.0, 0.0045), Vec3::new(0.0078, 0.0122, 0.0035), 0.002, rot);
        }
    }
    // The flood light dimmers at each end (the left one turns: `switches`).
    for u in [-0.178f32, 0.178] {
        m.lathe(&CHROME, ov(u, 0.0, 0.0), OV_N, &[[0.009, 0.0], [0.009, 0.0015], [0.004, 0.0025]], 14, false);
        label(m, ov(u, -0.024, 0.0006), Vec3::X, OV_Y, 0.011, 0.0031, "FLOOD");
    }
    m.lathe(&KNOB.pat(pat::KNURL), ov(0.178, 0.0, 0.0025), OV_N, &[[0.0075, 0.0], [0.0075, 0.009], [0.0062, 0.0105], [0.0, 0.0105]], 18, false);
    for (u, v) in [(-0.195f32, 0.029f32), (0.195, 0.029), (-0.195, -0.029), (0.195, -0.029)] {
        m.screw(&SCREW_BLACK, ov(u, v, 0.0003), OV_N, 0.0022, u * 9.0 + v);
    }
}


// ---------------------------------------------------------------- walls and trim

/// A point on the lining at station z and angle th round the section (as
/// `lining` builds it: 0 on the roof's centre line, PI/2 on the right side).
fn lin_pt(z: f32, th: f32) -> Vec3 {
    let s = sec(z);
    let p = sec_pt(&s, th);
    Vec3::new(p.x * 0.955, s.mid + (p.y - s.mid) * 0.96, z)
}
/// The lining's normal there, facing into the cabin.
fn lin_n(z: f32, th: f32) -> Vec3 {
    let e = 0.003;
    let n = (lin_pt(z, th + e) - lin_pt(z, th - e)).cross(lin_pt(z + e, th) - lin_pt(z - e, th)).normalize();
    let p = lin_pt(z, th);
    if n.dot(Vec3::new(0.0, sec(z).mid, z) - p) < 0.0 { -n } else { n }
}
/// The angle round the lining's section at z whose point is `x` out on the right.
fn lin_th(z: f32, x: f32) -> f32 {
    let (mut a, mut b) = (0.0f32, FRAC_PI_2);
    for _ in 0..30 {
        let m = (a + b) * 0.5;
        if lin_pt(z, m).x < x { a = m } else { b = m }
    }
    (a + b) * 0.5
}
/// A point `off` inboard of the right side's lining at station z, height y
/// (below the roof's curve), and the inboard normal there.
fn wall(z: f32, y: f32, off: f32) -> (Vec3, Vec3) {
    let e = 0.004;
    let wy = (wall_x(z, y + e) - wall_x(z, y - e)) / (2.0 * e);
    let wz = (wall_x(z + e, y) - wall_x(z - e, y)) / (2.0 * e);
    let n = Vec3::new(-1.0, wy, wz).normalize();
    (Vec3::new(wall_x(z, y), y, z) + n * off, n)
}
/// Turn the normals of the vertices from `from` on to face into the cabin.
fn face_in(m: &mut Mesh, from: usize) {
    let k = from + (m.v.len() - from) / 2;
    let (p, n) = (Vec3::from(m.v[k].pos), Vec3::from(m.v[k].nrm));
    if n.dot(Vec3::new(0.0, sec(p.z).mid, p.z) - p) < 0.0 {
        for v in &mut m.v[from..] {
            v.nrm = (-Vec3::from(v.nrm)).into();
        }
    }
}
/// a..b in steps of about `step`, with extra rows within `r` of each end.
fn steps(a: f32, b: f32, r: f32, step: f32) -> Vec<f32> {
    let mut t = vec![a, a + r * 0.3, a + r * 0.7, a + r];
    let n = (((b - a - 2.0 * r) / step).ceil() as usize).max(1);
    t.extend((1..n).map(|k| a + r + (b - a - 2.0 * r) * k as f32 / n as f32));
    t.extend([b - r, b - r * 0.7, b - r * 0.3, b]);
    t
}
/// A padded trim panel on the right wall: z0..z1 by y0..y1, `off` proud of
/// the lining, its edges rolled back to it over `r`.
fn wall_panel(m: &mut Mesh, mm: &Mat, z: [f32; 2], y: [f32; 2], off: f32, r: f32) {
    let ys = steps(y[0], y[1], r, 0.03);
    let rows: Vec<Vec<SP>> = steps(z[0], z[1], r, 0.03)
        .iter()
        .map(|&zz| {
            ys.iter()
                .map(|&yy| {
                    let e = ((zz - z[0]).min(z[1] - zz).min(yy - y[0]).min(y[1] - yy) / r).clamp(0.0, 1.0);
                    let o = 0.001 + (off - 0.001) * (1.0 - (1.0 - e) * (1.0 - e)).sqrt();
                    (wall(zz, yy, o).0, [zz, yy], 0.0)
                })
                .collect()
        })
        .collect();
    let from = m.v.len();
    m.grid(mm, &rows, false, false);
    face_in(m, from);
}
/// Piping or a stitched seam on the right wall from (z, y) to (z, y).
fn wall_line(m: &mut Mesh, mm: &Mat, a: (f32, f32), c: (f32, f32), off: f32, r: f32) {
    let n = ((Vec2::new(c.0 - a.0, c.1 - a.1).length() / 0.02).ceil() as usize).max(1);
    let pts: Vec<Vec3> = (0..=n).map(|k| { let t = k as f32 / n as f32; wall(a.0 + (c.0 - a.0) * t, a.1 + (c.1 - a.1) * t, off).0 }).collect();
    m.tube(mm, &pts, &|_| r, 6, true);
}
/// A screw in a cup washer on the right wall, `off` proud of the lining.
fn wall_screw(m: &mut Mesh, washer: &Mat, z: f32, y: f32, off: f32) {
    let (p, n) = wall(z, y, off);
    m.lathe(washer, p, n, &[[0.0045, 0.0], [0.0045, 0.0005], [0.0033, 0.0013], [0.0, 0.0013]], 14, false);
    m.screw(&mt(mat::SCREW, 0.30, 0.28, 0.25).x(1.0), p + n * 0.001, n, 0.0025, z * 31.0 + y * 7.0);
}
/// Screws round a panel's edge, `inset` in from it, about `pitch` apart.
fn panel_screws(m: &mut Mesh, washer: &Mat, z: [f32; 2], y: [f32; 2], inset: f32, off: f32, pitch: f32) {
    let (z0, z1, y0, y1) = (z[0] + inset, z[1] - inset, y[0] + inset, y[1] - inset);
    let nz = ((z1 - z0) / pitch).round().max(1.0) as usize;
    let ny = ((y1 - y0) / pitch).round().max(1.0) as usize;
    for k in 0..=nz {
        let zz = z0 + (z1 - z0) * k as f32 / nz as f32;
        wall_screw(m, washer, zz, y0, off);
        wall_screw(m, washer, zz, y1, off);
    }
    for k in 1..ny {
        let yy = y0 + (y1 - y0) * k as f32 / ny as f32;
        wall_screw(m, washer, z0, yy, off);
        wall_screw(m, washer, z1, yy, off);
    }
}

/// Where the windshield's opening ends on the lining at angle th, going aft.
fn windshield_edge(th: f32) -> Option<f32> {
    let w = |z: f32| window(lin_pt(z, th));
    let (mut z, mut inside) = (FIREWALL_Z + 0.02, false);
    while z < 0.0 {
        if w(z) < 0.0 {
            inside = true;
        } else if inside {
            let (mut a, mut b) = (z - 0.005, z);
            for _ in 0..24 {
                let c = (a + b) * 0.5;
                if w(c) < 0.0 { a = c } else { b = c }
            }
            return Some((a + b) * 0.5);
        }
        z += 0.005;
    }
    None
}

/// The windshield posts' trim, up each side from the glareshield and across
/// the header over the windshield: a slim moulding over the post, from the
/// windshield's edge back to the first side window's surround (on the roof,
/// a strip 7 cm wide). Right half; mirrored.
fn post_trim(m: &mut Mesh) {
    let mut rows: Vec<(f32, f32, f32)> = Vec::new();
    for k in 0..=80 {
        let th = k as f32 / 80.0 * 1.25;
        let Some(ze) = windshield_edge(th) else { continue };
        if lin_pt(ze, th).y < GLARESHIELD_Y + 0.004 {
            break;
        }
        // Back to where the side window's surround begins, if there is one.
        let (mut zf, mut prev, mut z) = (ze + 0.07, 1.0f32, ze + 0.012);
        while z < ze + 0.17 {
            let v = window(lin_pt(z, th));
            // (stopping short of the surround's flange: no two faces on top of each other)
            if z > ze + 0.03 && v < prev && v < 0.028 {
                zf = z;
                break;
            }
            prev = v;
            z += 0.002;
        }
        rows.push((th, ze, zf - ze));
    }
    if rows.len() < 2 {
        return;
    }
    // Smooth the width where the side window's top edge starts.
    let w: Vec<f32> = (0..rows.len()).map(|i| { let (a, b) = (i.saturating_sub(2), (i + 2).min(rows.len() - 1)); rows[a..=b].iter().map(|r| r.2).sum::<f32>() / (b - a + 1) as f32 }).collect();
    let grid: Vec<Vec<SP>> = rows
        .iter()
        .zip(&w)
        .map(|(&(th, ze, _), &wd)| {
            (0..=8)
                .map(|j| {
                    let t = j as f32 / 8.0;
                    let z = ze - 0.004 + (wd + 0.004) * t;
                    let off = 0.001 + 0.009 * (t * PI).sin().max(0.0).powf(0.5);
                    (lin_pt(z, th) + lin_n(z, th) * off, [z, th], 0.0)
                })
                .collect()
        })
        .collect();
    let from = m.v.len();
    m.grid(&MOULDING, &grid, false, false);
    face_in(m, from);
    // Two screws up each post, and the header's at its ends.
    for (i, &(th, ze, _)) in rows.iter().enumerate() {
        if i % 12 == 6 {
            let z = ze + w[i] * 0.5;
            let (p, n) = (lin_pt(z, th), lin_n(z, th));
            m.screw(&mt(mat::SCREW, 0.40, 0.38, 0.34).x(1.0), p + n * 0.0098, n, 0.0024, th * 13.0);
        }
    }
}

/// A moulded surround round a side window's opening (right side; mirrored):
/// a lip over the glass's edge, a rounded face, a flange onto the wall.
fn window_surround(m: &mut Mesh, c: Vec2) {
    let sd = |q: Vec2| window(Vec3::new(0.5, q.y, q.x));
    let n = 96;
    let flange = 0.024;
    let prof = [(-0.003f32, 0.004f32), (0.0015, 0.0095), (0.011, 0.0085), (flange, 0.0015)];
    let mut rows: Vec<Vec<SP>> = Vec::new();
    let mut screws = Vec::new();
    for k in 0..=n {
        let a = k as f32 / n as f32 * TAU;
        let d = Vec2::new(a.cos(), a.sin());
        let mut r = 0.0;
        while sd(c + d * r) < 0.0 && r < 0.8 {
            r += 0.01;
        }
        let (mut lo, mut hi) = (r - 0.01, r);
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            if sd(c + d * mid) < 0.0 { lo = mid } else { hi = mid }
        }
        let e = c + d * (lo + hi) * 0.5;
        let h = 0.002;
        let g = Vec2::new(sd(e + Vec2::X * h) - sd(e - Vec2::X * h), sd(e + Vec2::Y * h) - sd(e - Vec2::Y * h)).normalize();
        rows.push(prof.iter().map(|&(s, off)| { let q = e + g * s; (wall(q.x, q.y, off).0, [q.x, s], 0.0) }).collect());
        if k % 12 == 6 {
            screws.push(e + g * 0.0125);
        }
    }
    let from = m.v.len();
    m.grid(&MOULDING, &rows, false, false);
    face_in(m, from);
    for q in screws {
        let (p, nn) = wall(q.x, q.y, 0.0088);
        m.screw(&mt(mat::SCREW, 0.40, 0.38, 0.34).x(1.0), p, nn, 0.0024, q.x * 17.0);
    }
}

/// The sun visors, folded up under the headliner aft of the header trim,
/// outboard of the overhead switch panel: padded vinyl boards on a chrome
/// rod, a bracket at the inboard end and a clip at the outboard one.
/// Right; mirrored.
fn visor(m: &mut Mesh) {
    // Aft of the header strip (7 cm wide), over the pilot's and the
    // passenger's heads, inboard of the side windows' surrounds.
    let (xa, xb) = (0.235f32, 0.405f32);
    let ze = [xa, (xa + xb) * 0.5, xb].iter().filter_map(|&x| windshield_edge(lin_th(-0.25, x))).fold(-1.0f32, f32::max);
    let (z0, z1) = (ze + 0.085, ze + 0.235);
    let ths: Vec<f32> = (0..=10).map(|k| { let x = xa + (xb - xa) * k as f32 / 10.0; lin_th(z0, x) }).collect();
    let face = |z: f32, th: f32, off: f32| lin_pt(z, th) + lin_n(z, th) * off;
    for (off, mm) in [(0.024f32, mt(mat::PLASTIC, 0.44, 0.43, 0.41)), (0.012, mt(mat::PLASTIC, 0.40, 0.39, 0.37))] {
        let rows: Vec<Vec<SP>> = ths.iter().map(|&th| (0..=6).map(|j| { let z = z0 + (z1 - z0) * j as f32 / 6.0; (face(z, th, off), [z, th], 0.0) }).collect()).collect();
        let from = m.v.len();
        m.grid(&mm, &rows, false, false);
        face_in(m, from);
        if off < 0.02 {
            // (the top face looks up at the headliner)
            for v in &mut m.v[from..] {
                v.nrm = (-Vec3::from(v.nrm)).into();
            }
        }
    }
    // The padded rim round the board's edge.
    let (ta, tb) = (ths[0], ths[ths.len() - 1]);
    let mut rim = Vec::new();
    for k in 0..=10 { rim.push(face(z0, ta + (tb - ta) * k as f32 / 10.0, 0.018)); }
    for k in 1..=6 { rim.push(face(z0 + (z1 - z0) * k as f32 / 6.0, tb, 0.018)); }
    for k in (0..10).rev() { rim.push(face(z1, ta + (tb - ta) * k as f32 / 10.0, 0.018)); }
    for k in (0..6).rev() { rim.push(face(z0 + (z1 - z0) * k as f32 / 6.0, ta, 0.018)); }
    m.tube(&PIPING, &rim, &|_| 0.0062, 8, false);
    // The rod along its forward edge, the bracket and the clip.
    let t0 = lin_th(z0, 0.215);
    let rod: Vec<Vec3> = (0..=12).map(|k| face(z0 - 0.003, t0 + (tb - t0) * k as f32 / 12.0, 0.018)).collect();
    m.tube(&CHROME, &rod, &|_| 0.0038, 8, true);
    let (bp, bn) = (lin_pt(z0 - 0.003, t0), lin_n(z0 - 0.003, t0));
    m.rbox(&mt(mat::PLASTIC, 0.40, 0.39, 0.37), bp + bn * 0.011, Vec3::new(0.008, 0.012, 0.012), 0.004, Quat::from_rotation_arc(Vec3::Y, bn));
    let tc = lin_th(z1 - 0.03, xb + 0.012);
    let (cp, cn) = (lin_pt(z1 - 0.03, tc), lin_n(z1 - 0.03, tc));
    m.rbox(&mt(mat::PLASTIC, 0.40, 0.39, 0.37), cp + cn * 0.009, Vec3::new(0.006, 0.010, 0.014), 0.003, Quat::from_rotation_arc(Vec3::Y, cn));
}

/// The headliner's seams across the roof between the windows' tops.
/// Right half; mirrored.
fn headliner(m: &mut Mesh) {
    for z in [0.02f32, 0.36, 0.70, 1.04] {
        let floor = if z < 0.5 { 0.745 } else { 0.66 };
        let pts: Vec<Vec3> = (0..=24)
            .map(|k| k as f32 / 24.0 * 1.2)
            .take_while(|&th| lin_pt(z, th).y > floor)
            .map(|th| lin_pt(z, th) + lin_n(z, th) * 0.0015)
            .collect();
        if pts.len() > 1 {
            m.tube(&mt(mat::FABRIC, 0.46, 0.45, 0.43), &pts, &|_| 0.003, 6, true);
        }
    }
}

/// The walls: the moulded trim round the windshield posts and the windows,
/// vinyl side panels with cloth inserts and armrests, the kick panels, the
/// door's seal and handle, the fuel selector's plate on the left wall, air
/// vents, the sun visors, the headliner's seams and the cabin flood light.
fn sides(m: &mut Mesh) {
    // Built on the right and mirrored where both sides are alike.
    let mut both = Mesh::default();
    post_trim(&mut both);
    window_surround(&mut both, Vec2::new(0.0, 0.47));
    for w in WINDOWS {
        window_surround(&mut both, Vec2::new((w[0] + w[2]) * 0.5, (w[1] + w[3]) * 0.5));
    }
    visor(&mut both);
    headliner(&mut both);
    // The kick panels in the footwells.
    wall_panel(&mut both, &KICK, [FIREWALL_Z + 0.06, -0.63], [FLOOR_Y + 0.025, -0.12], 0.007, 0.012);
    panel_screws(&mut both, &KICK, [FIREWALL_Z + 0.06, -0.63], [FLOOR_Y + 0.025, -0.12], 0.014, 0.0072, 0.14);
    let insert = CLOTH.pat(pat::SEAT);
    // The panels under the second and third windows, both sides.
    let top = 0.150;
    wall_panel(&mut both, &VINYL, [0.56, 1.60], [-0.10, top], 0.010, 0.012);
    wall_panel(&mut both, &insert, [0.63, 1.53], [0.0, top - 0.04], 0.0135, 0.006);
    wall_line(&mut both, &PIPING, (0.572, top - 0.004), (1.588, top - 0.004), 0.0095, 0.0028);
    panel_screws(&mut both, &PIPING, [0.56, 1.60], [-0.10, top], 0.012, 0.0095, 0.17);
    // The air vents in the walls by the panel.
    let (vz, vy) = (PANEL_Z + 0.09, 0.19);
    let vx = wall_x(vz, vy);
    let n = Vec3::new(-1.0, 0.0, 0.2).normalize();
    both.lathe(&CHROME, Vec3::new(vx, vy, vz), n, &[[0.026, 0.0], [0.026, 0.004], [0.021, 0.008], [0.019, 0.008]], 20, false);
    both.lathe(&BLACK, Vec3::new(vx - 0.004, vy, vz), n, &[[0.019, 0.0], [0.018, 0.007], [0.013, 0.012], [0.007, 0.014], [0.0, 0.014]], 16, true);
    m.append(&both.mirror_x());
    m.append(&both);

    // The front side panels: the door's on the right, the left one from
    // behind the fuel selector back. Built on the right; the left mirrored.
    let top = 0.195;
    for (side, z0) in [(1.0f32, -0.45f32), (-1.0, -0.38)] {
        let z1 = 0.47;
        let mut s = Mesh::default();
        wall_panel(&mut s, &VINYL, [z0, z1], [-0.13, top], 0.011, 0.012);
        let (iz0, iz1) = (z0 + 0.05, z1 - 0.07);
        wall_panel(&mut s, &insert, [iz0, iz1], [0.085, top - 0.03], 0.0145, 0.006);
        for (a, c) in [((iz0, 0.085), (iz1, 0.085)), ((iz0, top - 0.03), (iz1, top - 0.03)), ((iz0, 0.085), (iz0, top - 0.03)), ((iz1, 0.085), (iz1, top - 0.03))] {
            wall_line(&mut s, &PIPING, a, c, 0.0128, 0.0022);
        }
        panel_screws(&mut s, &PIPING, [z0, z1], [-0.13, top], 0.012, 0.0105, 0.16);
        // The armrest: a padded bar along the panel, a pull cup in its top.
        let (az0, az1) = (-0.26f32, 0.16f32);
        let (p, nn) = wall((az0 + az1) * 0.5, 0.045, 0.034);
        s.rbox(&VINYL, p, Vec3::new(0.024, 0.022, (az1 - az0) * 0.5), 0.015, Quat::IDENTITY);
        s.rbox(&PIPING, p + Vec3::new(0.0, -0.020, 0.0) - nn * 0.012, Vec3::new(0.018, 0.006, (az1 - az0) * 0.5 - 0.01), 0.004, Quat::IDENTITY);
        s.rbox(&BLACK, p + Vec3::new(-0.002, 0.0205, -(az1 - az0) * 0.5 + 0.06), Vec3::new(0.011, 0.003, 0.03), 0.003, Quat::IDENTITY);
        if side > 0.0 {
            // The door's inside handle at its aft edge, and the upper latch.
            let hz = 0.44;
            let hx = wall_x(hz, 0.10);
            s.rbox(&BLACK, Vec3::new(hx - 0.013, 0.10, hz), Vec3::new(0.004, 0.03, 0.05), 0.004, Quat::IDENTITY);
            s.rbox(&CHROME, Vec3::new(hx - 0.027, 0.10, hz), Vec3::new(0.008, 0.009, 0.045), 0.006, Quat::IDENTITY);
            m.append(&s);
        } else {
            m.append(&s.mirror_x());
        }
    }
    // The door's seal round its opening on the right (see `DOOR`).
    let mut pts = Vec::new();
    for k in 0..DOOR.len() {
        let (a, c) = (Vec2::from(DOOR[k]), Vec2::from(DOOR[(k + 1) % DOOR.len()]));
        let n = ((c - a).length() / 0.03).ceil() as usize;
        for i in 0..n {
            let q = a.lerp(c, i as f32 / n as f32);
            let y = q.y.min(sec(q.x).top * 0.96 + sec(q.x).mid * 0.04 - 0.03).max(floor_y(q.x) + 0.01);
            pts.push(Vec3::new(wall_x(q.x, y) - 0.004, y, q.x));
        }
    }
    // (where the outline is held to the roof or the floor two of its points
    // can fall together: a tube cannot have a segment of no length)
    pts.dedup_by(|a, b| a.distance(*b) < 0.004);
    if pts[0].distance(*pts.last().unwrap()) < 0.004 {
        pts.pop();
    }
    pts.push(pts[0]);
    m.tube(&mt(mat::RUBBER, 0.03, 0.03, 0.03), &pts, &|_| 0.006, 6, false);
    let (lp, ln) = wall(0.20, 0.735, 0.008);
    m.rbox(&CHROME, lp, Vec3::new(0.008, 0.01, 0.03), 0.004, Quat::from_rotation_arc(Vec3::X, -ln));

    // The fuel selector's plate on the left wall ahead of the seat, and its
    // placard: RIGHT forward, LEFT aft, OFF at the bottom (the arrangement
    // on the plate is this model's; [P] 7.15 gives only the three positions).
    let (p, n, up, fwd) = selector_frame();
    m.lathe(&mt(mat::PLASTIC, 0.10, 0.10, 0.105), p - n * 0.006, n, &[[0.060, 0.0], [0.060, 0.004], [0.056, 0.006], [0.0, 0.006]], 36, false);
    m.disc(&mt(mat::PLASTIC, 0.46, 0.45, 0.42), p + n * 0.0005, n, up, 0.050, 32);
    for (d, text, w) in [(-fwd, "LEFT", 0.010f32), (fwd, "RIGHT", 0.012), (-up, "OFF", 0.008), (up, "FUEL", 0.009)] {
        label(m, p + n * 0.001 + d * 0.035, fwd, up, w, 0.0042, text);
    }

    // The cabin flood light in the roof between the seats' heads.
    let top = sec(0.20).top * 0.96 + sec(0.20).mid * 0.04;
    m.rbox(&MOULDING, Vec3::new(0.0, top - 0.008, 0.20), Vec3::new(0.05, 0.010, 0.07), 0.008, Quat::IDENTITY);
    m.lathe(&mt(mat::LAMP, 0.92, 0.91, 0.86).x(lamp::DOME), Vec3::new(0.0, top - 0.018, 0.20), Vec3::NEG_Y, &[[0.03, 0.0], [0.03, 0.004], [0.022, 0.009], [0.0, 0.01]], 18, true);
}

/// The fuel selector on the left wall: its centre on the lining, the
/// inboard normal, and up and forward along the wall.
fn selector_frame() -> (Vec3, Vec3, Vec3, Vec3) {
    let (p, n) = wall(SELECTOR[0], SELECTOR[1], 0.008);
    let (p, n) = (Vec3::new(-p.x, p.y, p.z), Vec3::new(-n.x, n.y, n.z));
    let up = (Vec3::Y - n * n.dot(Vec3::Y)).normalize();
    (p, n, up, up.cross(n))
}

// ---------------------------------------------------------------- seats

/// A seat, built facing forward with the cushion's top middle at the
/// origin, then turned and moved to `at`. `half` is the seat's half width.
/// The frame's legs reach down to the floor, or to the curved lining.
fn seat(m: &mut Mesh, at: Vec3, aft: bool, headrest: bool, half: f32) {
    let turn = if aft { Quat::from_rotation_y(PI) } else { Quat::IDENTITY };
    let mut s = Mesh::default();
    let cloth = CLOTH.pat(pat::SEAT);
    let tilt = Quat::from_rotation_x(0.08);
    s.rbox(&cloth, tilt * Vec3::new(0.0, -0.035, 0.0), Vec3::new(half - 0.04, 0.035, 0.21), 0.03, tilt);
    for sx in [-1.0f32, 1.0] {
        s.rbox(&LEATHER, tilt * Vec3::new(sx * (half - 0.024), -0.03, 0.0), Vec3::new(0.03, 0.045, 0.22), 0.026, tilt);
    }
    s.rbox(&LEATHER, tilt * Vec3::new(0.0, -0.035, -0.205), Vec3::new(half, 0.042, 0.03), 0.028, tilt);
    s.rbox(&LEATHER, tilt * Vec3::new(0.0, -0.075, 0.0), Vec3::new(half - 0.005, 0.012, 0.21), 0.008, tilt);
    // The back, leaning from its hinge behind the cushion.
    let rot = Quat::from_rotation_x(0.22);
    let hinge = Vec3::new(0.0, -0.02, 0.22);
    let bk = |p: Vec3| hinge + rot * p;
    let h = 0.30;
    s.rbox(&cloth, bk(Vec3::new(0.0, h, 0.0)), Vec3::new(half - 0.04, h - 0.03, 0.04), 0.03, rot);
    for sx in [-1.0f32, 1.0] {
        s.rbox(&LEATHER, bk(Vec3::new(sx * (half - 0.024), h, 0.012)), Vec3::new(0.03, h, 0.055), 0.026, rot);
    }
    s.rbox(&LEATHER, bk(Vec3::new(0.0, 2.0 * h - 0.012, 0.012)), Vec3::new(half, 0.028, 0.055), 0.026, rot);
    s.rbox(&LEATHER, bk(Vec3::new(0.0, h, 0.058)), Vec3::new(half - 0.004, h, 0.012), 0.01, rot);
    if headrest {
        s.rbox(&LEATHER, bk(Vec3::new(0.0, 2.0 * h + 0.10, 0.015)), Vec3::new(0.11, 0.06, 0.04), 0.03, rot);
        for dx in [-0.07f32, 0.07] {
            s.tube(&CHROME, &[bk(Vec3::new(dx, 2.0 * h, 0.012)), bk(Vec3::new(dx, 2.0 * h + 0.05, 0.012))], &|_| 0.0045, 8, false);
        }
    }
    // The frame: four legs down to the rails, the adjuster bar under the front.
    let lx = half - 0.055;
    for (dx, dz) in [(-lx, -0.17f32), (lx, -0.17), (-lx, 0.17), (lx, 0.17)] {
        let w = turn * Vec3::new(dx, 0.0, dz) + at;
        let mut y = floor_y(w.z);
        while wall_x(w.z, y) < w.x.abs() + 0.02 && y < at.y - 0.1 {
            y += 0.005;
        }
        let foot = y - at.y + 0.004;
        s.tube(&GREY, &[Vec3::new(dx, -0.08, dz), Vec3::new(dx, foot, dz)], &|_| 0.009, 8, true);
    }
    s.tube(&CHROME, &[Vec3::new(-0.06, -0.085, -0.20), Vec3::new(-0.06, -0.095, -0.235), Vec3::new(0.06, -0.095, -0.235), Vec3::new(0.06, -0.085, -0.20)], &|_| 0.004, 6, false);
    for v in &mut s.v {
        v.pos = (turn * Vec3::from(v.pos) + at).into();
        v.nrm = (turn * Vec3::from(v.nrm)).into();
    }
    m.append(&s);
}

fn seats(m: &mut Mesh) {
    let belt = STRAP.pat(pat::WEBBING);
    // The front pair, on their tracks over the wing.
    for xs in [-SEAT.x, SEAT.x] {
        let c = Vec3::new(xs, SEAT.y, SEAT.z);
        seat(m, c, false, true, SEAT_HALF);
        // The lap belt's halves on the cushion; the shoulder harness from
        // the roof down across the outboard shoulder.
        let so = xs.signum();
        let buckle = c + Vec3::new(-so * 0.06, 0.004, 0.02);
        strap(m, &belt, c + Vec3::new(so * 0.20, 0.004, 0.17), buckle - Vec3::X * so * 0.03, Vec3::Y, 0.045, 0.003);
        strap(m, &belt, c + Vec3::new(-so * 0.20, 0.004, 0.16), buckle + Vec3::X * so * 0.02, Vec3::Y, 0.045, 0.003);
        m.rbox(&CHROME, buckle, Vec3::new(0.03, 0.005, 0.022), 0.003, Quat::from_rotation_y(0.3 * so));
        let roof = Vec3::new(so * 0.40, 0.655, c.z + 0.50);
        let shoulder = c + Vec3::new(so * 0.13, 0.505, 0.285);
        strap(m, &belt, roof, shoulder + Vec3::new(0.0, 0.02, 0.03), Vec3::new(-so * 0.3, 0.3, -1.0).normalize(), 0.045, 0.003);
        strap(m, &belt, shoulder, buckle + Vec3::new(0.0, 0.004, 0.0), Vec3::new(0.0, 0.25, -1.0).normalize(), 0.045, 0.003);
        m.rbox(&CHROME, roof - Vec3::Y * 0.02, Vec3::new(0.012, 0.02, 0.008), 0.003, Quat::IDENTITY);
    }
    // The back pair, closer together as the cabin narrows, without headrests.
    for so in [-1.0f32, 1.0] {
        let c = Vec3::new(so * REAR_SEAT.x, REAR_SEAT.y, REAR_SEAT.z);
        seat(m, c, false, false, 0.195);
        strap(m, &belt, c + Vec3::new(so * 0.19, 0.004, 0.17), c + Vec3::new(-so * 0.04, 0.004, 0.02), Vec3::Y, 0.045, 0.003);
    }
}

// ---------------------------------------------------------------- controls

/// The control wheels' hubs: each on its own column straight out of the
/// panel under the attitude indicator and its opposite number.
const HUB: Vec3 = Vec3::new(-0.27, 0.125, -0.52);
const HUB2: Vec3 = Vec3::new(0.27, 0.125, -0.52);
/// The rubber-grained grips and the wheel's moulded body.
const GRIP: Mat = mt(mat::PLASTIC, 0.016, 0.016, 0.017);
const WHEEL_BODY: Mat = mt(mat::PLASTIC, 0.03, 0.03, 0.032);

/// A control wheel and its column: two horns rising from a bar under a
/// moulded hub, the grips contoured for the fingers (the same generic
/// moulded wheel as the Bonanza's here: see the module notes). On the
/// pilot's, the electric trim rocker on the left grip under the thumb, a
/// red disconnect button on top of it and the microphone switch on its
/// forward face, a map light under the hub ([P] 7.9: electric pitch trim on
/// the left horn of the pilot's wheel). About 29 cm across the horns.
fn yoke(b: &mut Builder, hub: Vec3, pilot: bool) {
    // The column: a chrome tube straight out of the panel that slides fore
    // and aft with the elevator, and the clamp the wheel is bolted to.
    let base = Vec3::new(hub.x, hub.y, PANEL_Z);
    let mut col = Mesh::default();
    // (the clamp runs on into the wheel's moulded hub, so that no gap shows
    // between the column and the wheel)
    col.tube(&CHROME, &[base - Vec3::Z * 0.12, hub - Vec3::Z * 0.030], &|_| 0.0125, 18, false);
    col.lathe(&BLACK, hub - Vec3::Z * 0.046, Vec3::Z, &[[0.0125, 0.0], [0.0165, 0.002], [0.0165, 0.040], [0.0145, 0.042]], 18, false);
    col.bolt(&SCREW_STEEL, hub + Vec3::new(0.0, 0.0165, -0.038), Vec3::Y, 0.0028);
    let column = b.add("control column", G_FUSE, col, Anim::slide(Drive::new(Input::Pitch, 0.07), Vec3::Z), base, Vec3::Z, None);
    // Where it comes out of the panel: a chrome escutcheon and its screws.
    let mut collar = Mesh::default();
    collar.lathe(&CHROME, base, Vec3::Z, &[[0.027, 0.0], [0.027, 0.003], [0.021, 0.008], [0.0138, 0.009]], 28, false);
    for a in [0.6f32, 0.6 + PI] {
        collar.screw(&SCREW_STEEL, base + Vec3::new(a.cos() * 0.0225, a.sin() * 0.0225, 0.0045), Vec3::Z, 0.0019, a + hub.x);
    }
    b.fixed("cabin", G_FUSE, collar);

    // The wheel, built round its hub c (the column's axis).
    let c = hub + Vec3::Z * 0.004;
    let zc = 0.012;
    let half: [(f32, f32); 8] = [(-0.116, 0.104), (-0.123, 0.094), (-0.136, 0.064), (-0.140, 0.032), (-0.132, 0.002), (-0.106, -0.026), (-0.060, -0.040), (0.0, -0.043)];
    let mut ctl: Vec<Vec3> = half.iter().map(|&(x, y)| c + Vec3::new(x, y, zc)).collect();
    ctl.extend(half.iter().rev().skip(1).map(|&(x, y)| c + Vec3::new(-x, y, zc)));
    let pts = spline(&ctl, 7);
    let mut arc = vec![0.0f32; pts.len()];
    for i in 1..pts.len() {
        arc[i] = arc[i - 1] + (pts[i] - pts[i - 1]).length();
    }
    let total = arc[pts.len() - 1];
    let at = |t: f32| -> (f32, Vec3) {
        let s = t * total;
        let i = arc.partition_point(|&a| a < s).clamp(1, pts.len() - 1);
        let f = ((s - arc[i - 1]) / (arc[i] - arc[i - 1]).max(1e-6)).clamp(0.0, 1.0);
        (s, pts[i - 1].lerp(pts[i], f) - c)
    };
    let tip = 0.012;
    let sec = |t: f32, a: f32| -> Vec2 {
        let (s, p) = at(t);
        // The grips: where the horns stand up, thicker than the bar.
        let g = smoothstep(-0.012, 0.016, p.y) * smoothstep(0.085, 0.11, p.x.abs());
        let (mut w, mut d) = (0.0105 + 0.008 * g, 0.0125 + 0.008 * g);
        // Four finger contours on the forward face, down from the top.
        let from_top = s.min(total - s);
        let fw = (-a.cos()).max(0.0);
        if from_top > 0.024 && from_top < 0.11 {
            d += g * fw * fw * 0.0024 * (0.5 + 0.5 * ((from_top - 0.024) / 0.0215 * TAU).cos());
        }
        // A rounded end on each horn.
        let k = if from_top < tip { 0.3 + 0.7 * (1.0 - (1.0 - from_top / tip).powi(2)).sqrt() } else { 1.0 };
        w *= k;
        d *= k;
        // (between an ellipse and a rounded square: a moulded grip)
        (rsec(a, d, w) + Vec2::new(a.cos() * d, a.sin() * w)) * 0.5
    };
    let mut y = Mesh::default();
    sweep(&mut y, &GRIP, &pts, Vec3::Z, &sec, 20, true);
    // The hub: a moulded body over the bar, its face plate (the factory
    // emblem's place, left plain here) and the screws that hold it.
    y.rbox(&WHEEL_BODY, c + Vec3::new(0.0, -0.014, 0.004), Vec3::new(0.056, 0.031, 0.021), 0.016, Quat::IDENTITY);
    y.rbox(&WHEEL_BODY, c + Vec3::new(0.0, -0.036, 0.010), Vec3::new(0.075, 0.012, 0.015), 0.010, Quat::IDENTITY);
    y.rbox(&mt(mat::ALU, 0.55, 0.55, 0.57), c + Vec3::new(0.0, -0.010, 0.0255), Vec3::new(0.030, 0.012, 0.0008), 0.0025, Quat::IDENTITY);
    y.rbox(&BLACK, c + Vec3::new(0.0, -0.010, 0.0265), Vec3::new(0.024, 0.0075, 0.0004), 0.002, Quat::IDENTITY);
    for dx in [-0.042f32, 0.042] {
        y.screw(&SCREW_BLACK, c + Vec3::new(dx, -0.030, 0.0252), Vec3::Z, 0.0021, dx * 50.0 + hub.x);
    }
    let mut trim_at = None;
    // The left grip's top and its faces, at about the third finger.
    let top = c + Vec3::new(-0.123, 0.094, zc);
    if pilot {
        // The electric trim switch: a black base on the aft face of the left
        // grip near its top, two rocker halves side by side (both must move
        // together), ribbed for the thumb.
        let sw = Vec3::new(-0.126, 0.072, zc + 0.0185);
        let tilt = Quat::from_rotation_z(-0.12);
        y.rbox(&BLACK, c + sw, Vec3::new(0.0085, 0.0115, 0.003), 0.0022, tilt);
        for dx in [-0.0033f32, 0.0033] {
            let p = c + sw + tilt * Vec3::new(dx, 0.0, 0.0042);
            y.rbox(&mt(mat::PLASTIC, 0.07, 0.07, 0.075), p, Vec3::new(0.0026, 0.0082, 0.0022), 0.0012, tilt * Quat::from_rotation_x(0.12));
            for k in 0..3 {
                y.rbox(&mt(mat::PLASTIC, 0.12, 0.12, 0.125), p + tilt * Vec3::new(0.0, -0.004 + k as f32 * 0.004, 0.0024), Vec3::new(0.0022, 0.0006, 0.0005), 0.0003, tilt);
            }
        }
        trim_at = Some(sw + Vec3::Z * 0.008);
        // The red interrupt / disconnect button on the grip's top, in its bezel.
        let up = Vec3::new(-0.25, 1.0, 0.25).normalize();
        y.lathe(&BLACK, top + up * 0.0105, up, &[[0.0068, 0.0], [0.0068, 0.002], [0.0055, 0.003]], 14, false);
        y.dome(&mt(mat::PLASTIC, 0.42, 0.03, 0.025), top + up * 0.0128, up, 0.0052, 0.0035, 12, 0.0);
        // The map light under the hub, aimed at the pilot's knees.
        y.lathe(&CHROME, c + Vec3::new(0.026, -0.047, 0.004), Vec3::new(0.0, -1.0, 0.4), &[[0.006, 0.0], [0.006, 0.003], [0.0045, 0.004]], 12, false);
        y.dome(&mt(mat::GLASS, 0.6, 0.6, 0.55), c + Vec3::new(0.026, -0.0505, 0.0055), Vec3::new(0.0, -1.0, 0.4), 0.0045, 0.002, 10, 0.0);
    }
    // The microphone switch on the forward face of the left grip, a black
    // trigger under the index finger (both wheels).
    y.rbox(&BLACK, top + Vec3::new(0.002, -0.020, -0.0175), Vec3::new(0.0065, 0.0085, 0.003), 0.0025, Quat::from_rotation_x(0.15));
    let wheel = b.add("yoke", G_FUSE, y, Anim::hinge(Drive::new(Input::Roll, -0.7)), hub, Vec3::Z, Some(column));
    if let Some(t) = trim_at {
        // (the target is on the rocker, 4 mm off the hub's plane)
        b.pieces[wheel].hotspot = Some(Hotspot::wheel(t + Vec3::Z * 0.004, 0.010, "trim_down", "trim_up"));
    }
}

fn controls(b: &mut Builder) {
    yoke(b, HUB, true);
    yoke(b, HUB2, false);

    // Rudder pedals with toe brakes, hinged low on a bar in each footwell
    // (the pilot's brakes work with the mouse; the copilot's follow).
    let pz = -0.90;
    let py = FLOOR_Y + 0.035;
    for xs in [-SEAT.x, SEAT.x] {
        let mut tt = Mesh::default();
        tt.tube(&GREY, &[Vec3::new(xs - 0.14, py, pz), Vec3::new(xs + 0.14, py, pz)], &|_| 0.011, 10, true);
        for dx in [-0.135f32, 0.0, 0.135] {
            tt.rbox(&GREY, Vec3::new(xs + dx, py - 0.016, pz), Vec3::new(0.012, 0.02, 0.018), 0.004, Quat::IDENTITY);
        }
        b.fixed("rudder bar", G_FUSE, tt);
        for dx in [-0.085f32, 0.085] {
            let mut p = Mesh::default();
            let pv = Vec3::new(xs + dx, py, pz);
            let pc = pv + Vec3::new(0.0, 0.15, 0.06);
            // The arm: a flattened steel bar up from the hinge, bent aft.
            let arm = [pv, pv + Vec3::new(0.0, 0.06, 0.012), pc - Vec3::Y * 0.035 - Vec3::Z * 0.006];
            sweep(&mut p, &GREY, &arm, Vec3::X, &|_, a| rsec(a, 0.009, 0.0055), 12, true);
            // The pedal: a cast plate, wider at the top (the toe brake), its
            // edges rolled, a ridged rubber tread on its face (Beech pedals:
            // estimate from photographs, 8 cm wide, 14 cm tall).
            let tilt = Quat::from_rotation_x(-0.42);
            let outline: Vec<Vec2> = {
                let mut o = Vec::new();
                for k in 0..=8 {
                    let a = PI + PI * k as f32 / 8.0;
                    o.push(Vec2::new(0.031 * a.cos(), -0.058 + 0.012 * a.sin()));
                }
                for k in 0..=8 {
                    let a = PI * k as f32 / 8.0;
                    o.push(Vec2::new(0.040 * a.cos(), 0.058 + 0.014 * a.sin()));
                }
                o
            };
            let (ax, ay) = (tilt * Vec3::X, tilt * Vec3::Y);
            p.slab(&mt(mat::ALU, 0.40, 0.40, 0.41), &outline, &[], pc + tilt * Vec3::Z * 0.004, ax, ay, 0.008);
            let pad: Vec<Vec2> = outline.iter().map(|q| *q * Vec2::new(0.85, 0.9)).collect();
            p.slab(&RUBBER, &pad, &[], pc + tilt * Vec3::Z * 0.0055, ax, ay, 0.0015);
            for k in 0..9 {
                let y = -0.052 + k as f32 * 0.014;
                let hw = 0.026 + 0.008 * (y + 0.052) / 0.112;
                p.rbox(&RUBBER, pc + tilt * Vec3::new(0.0, y, 0.0065), Vec3::new(hw, 0.0022, 0.0012), 0.0008, tilt);
            }
            // The toe brake's master cylinder behind the pedal, down to the floor.
            let mc = pc + tilt * Vec3::new(0.0, 0.03, -0.006);
            p.tube(&mt(mat::ALU, 0.5, 0.5, 0.52), &[mc, mc + Vec3::new(0.0, -0.06, -0.075)], &|t| if t < 0.55 { 0.0085 } else { 0.0045 }, 12, true);
            let side = dx.signum();
            let piece = b.add("pedal", G_FUSE, p, Anim::hinge2(Drive::new(Input::Yaw, -side * 0.18), Drive::new(Input::Brake(side), -0.14)), pv, Vec3::X, None);
            if xs < 0.0 {
                b.pieces[piece].hotspot = Some(Hotspot::hold(pc - pv + tilt * Vec3::new(0.0, 0.03, 0.01), 0.036, if dx < 0.0 { "brake_left" } else { "brake_right" }));
            }
        }
    }

    // The quadrant's two levers, pushed forward for more: the throttle's
    // black knob and the mixture's red one, each on a flat steel blade.
    let knob_at = Vec3::new(0.0, 0.10, 0.075);
    let d = knob_at.normalize();
    let blade = Quat::from_mat3(&Mat3::from_cols(Vec3::X, d, Vec3::X.cross(d)));
    for (k, (name, input, up, down)) in [("throttle", Input::Throttle, "throttle_up", "throttle_down"), ("mixture knob", Input::Mixture, "mixture_rich", "mixture_lean")].iter().enumerate() {
        let pv = THROTTLE_PIVOT + Vec3::X * (k as f32 * 0.045);
        let mut lv = Mesh::default();
        let len = knob_at.length() - 0.012;
        lv.rbox(&mt(mat::STEEL, 0.42, 0.42, 0.43), pv + d * (len * 0.5 - 0.01), Vec3::new(0.0028, len * 0.5 + 0.01, 0.0065), 0.0018, blade);
        let kc = pv + knob_at;
        let (r, w, col) = if k == 0 { (0.0145, 0.017, mt(mat::PLASTIC, 0.012, 0.012, 0.013)) } else { (0.0125, 0.0135, RED) };
        lv.lathe(&col, kc - Vec3::X * w, Vec3::X, &[[0.0, 0.0], [r * 0.82, 0.0], [r * 0.97, 0.0015], [r, 0.004], [r, 2.0 * w - 0.004], [r * 0.97, 2.0 * w - 0.0015], [r * 0.82, 2.0 * w], [0.0, 2.0 * w]], 28, true);
        if k == 1 {
            // (the mixture knob's raised ribs, to tell it by feel)
            for i in 0..10 {
                let a = i as f32 / 10.0 * TAU;
                let n = d * a.cos() + Vec3::X.cross(d) * a.sin();
                if n.dot(-d) < 0.8 {
                    lv.rbox(&RED, kc + n * r, Vec3::new(w - 0.003, 0.0012, 0.0016), 0.0006, Quat::from_rotation_arc(Vec3::Y, n));
                }
            }
        }
        lv.lathe(&mt(mat::STEEL, 0.6, 0.6, 0.62).x(1.0), kc - d * (r + 0.006), d, &[[0.0055, 0.0], [0.0055, 0.0065], [0.0045, 0.0075]], 12, false);
        let piece = b.add(name, G_FUSE, lv, Anim::hinge(Drive::new(*input, -0.7).offset(0.35)), pv, Vec3::X, None);
        b.pieces[piece].hotspot = Some(Hotspot::wheel(knob_at, 0.018, up, down));
    }

    // The carburettor heat lever in its slot right of the quadrant: up
    // OFF, down ON ([P] 7.9).
    let mut ch = Mesh::default();
    ch.tube(&mt(mat::STEEL, 0.5, 0.5, 0.52), &[CARB - Vec3::Z * 0.004, CARB + Vec3::Z * 0.020], &|_| 0.0026, 8, false);
    ch.rbox(&mt(mat::PLASTIC, 0.03, 0.03, 0.032), CARB + Vec3::Z * 0.026, Vec3::new(0.0105, 0.0075, 0.0075), 0.0045, Quat::IDENTITY);
    let k = b.add("carb heat knob", G_FUSE, ch, Anim::slide(Drive::new(Input::CarbHeat, CARB_TRAVEL), Vec3::NEG_Y), CARB, Vec3::NEG_Y, None);
    b.pieces[k].hotspot = Some(Hotspot::click(Vec3::Z * 0.026, 0.015, "carb_heat"));

    // The flap lever between the seats: down along the console with the
    // flaps up, pulled up a notch at a time to 10, 25 and 40 degrees, a
    // release button in the end of its grip ([P] 7.11).
    let a0 = 0.10f32;
    let dir = Vec3::new(0.0, a0.sin(), -a0.cos());
    let mut fl = Mesh::default();
    fl.tube(&CHROME, &[FLAP_PIVOT, FLAP_PIVOT + dir * (FLAP_LEN - 0.12)], &|_| 0.0075, 12, false);
    let along: Vec<Vec3> = (0..=14).map(|k| FLAP_PIVOT + dir * (FLAP_LEN - 0.125 + 0.125 * k as f32 / 14.0)).collect();
    sweep(&mut fl, &mt(mat::PLASTIC, 0.03, 0.03, 0.032), &along, Vec3::X, &|t, a| {
        let end = (1.0 - (2.0 * t - 1.0).abs()).min(0.1) / 0.1;
        let k = 0.75 + 0.25 * (1.0 - (1.0 - end).powi(2)).sqrt();
        // (finger grooves along the underside)
        let groove = if a.sin() < -0.2 { 1.0 - 0.10 * (0.5 + 0.5 * (t * 4.0 * TAU).cos()) } else { 1.0 };
        Vec2::new(a.cos(), a.sin()) * 0.0128 * k * groove
    }, 18, true);
    fl.lathe(&CHROME, FLAP_PIVOT + dir * FLAP_LEN, dir, &[[0.0055, 0.0], [0.0055, 0.006], [0.0045, 0.0075], [0.0, 0.0075]], 12, false);
    let k = b.add("flap lever", G_FUSE, fl, Anim::hinge(Drive::new(Input::FlapLever, 0.75)), FLAP_PIVOT, Vec3::X, None);
    b.pieces[k].hotspot = Some(Hotspot::wheel(dir * (FLAP_LEN - 0.055), 0.022, "flaps_up", "flaps_down"));

    // The stabilator trim wheel standing out of the console: rolled
    // forward, nose down. A black moulded wheel ribbed across its tread,
    // with a white index (about 10 cm across: estimate).
    let mut w = Mesh::default();
    let wc = TRIM_WHEEL;
    let wm = mt(mat::PLASTIC, 0.035, 0.035, 0.037);
    w.lathe(&wm, wc - Vec3::X * 0.007, Vec3::X, &[[0.0, 0.0], [0.014, 0.0], [0.036, 0.003], [0.042, 0.002], [0.0445, 0.0], [0.0500, 0.0], [0.0520, 0.002], [0.0520, 0.012], [0.0500, 0.014], [0.0445, 0.014], [0.042, 0.012], [0.036, 0.011], [0.016, 0.013], [0.0, 0.0145]], 48, false);
    for i in 0..44 {
        let a = i as f32 / 44.0 * TAU;
        let n = Vec3::new(0.0, a.cos(), a.sin());
        w.rbox(&wm, wc + n * 0.0523, Vec3::new(0.0055, 0.0011, 0.0013), 0.0006, Quat::from_rotation_x(a));
    }
    w.rbox(&PAINT_WHITE, wc + Vec3::new(0.0, 0.0530, 0.0), Vec3::new(0.004, 0.0009, 0.0035), 0.0005, Quat::IDENTITY);
    let k = b.add("trim wheel", G_FUSE, w, Anim::hinge(Drive::new(Input::Trim, 9.0)), wc, Vec3::X, None);
    b.pieces[k].hotspot = Some(Hotspot::wheel(Vec3::new(0.0, 0.050, 0.0), 0.022, "trim_down", "trim_up"));
}

/// The switches, handles and the fuel selector that show how they are set.
fn switches(b: &mut Builder) {
    // The overhead's rockers: each tips on its own pivot with its setting.
    let rot = ov_rot();
    let on = |input: Input| Drive::new(input, -0.32).offset(0.16);
    let list: [(usize, &'static str, Drive, Option<Hotspot>, bool); 9] = [
        // START springs back: it tips only while the starter turns.
        (1, "start switch", Drive::new(Input::Ignition, -0.32).ramp(1.1, 1.5).offset(0.16), Some(Hotspot::hold(Vec3::ZERO, 0.011, "starter")), false),
        (2, "master switch", on(Input::Master), Some(Hotspot::click(Vec3::ZERO, 0.011, "master")), true),
        // (ALTR follows BATT MASTR: the simulator has one master switch)
        (3, "alternator switch", on(Input::Master), None, true),
        (4, "fuel pump switch", on(Input::Switch(0)), Some(Hotspot::click(Vec3::ZERO, 0.011, "fuel_pump")), false),
        (5, "left magneto switch", on(Input::FuelControl(0)), Some(Hotspot::click(Vec3::ZERO, 0.011, "mag_left")), false),
        (6, "right magneto switch", on(Input::FuelControl(1)), Some(Hotspot::click(Vec3::ZERO, 0.011, "mag_right")), false),
        (7, "landing light switch", on(Input::LandingLights), Some(Hotspot::click(Vec3::ZERO, 0.011, "landing_lights")), false),
        (8, "nav light switch", on(Input::Switch(1)), Some(Hotspot::click(Vec3::ZERO, 0.011, "nav_lights")), false),
        (9, "strobe light switch", on(Input::Switch(2)), Some(Hotspot::click(Vec3::ZERO, 0.011, "strobes")), false),
    ];
    for (i, name, drive, hot, red) in list {
        let u = ov_x(i);
        let mut r = Mesh::default();
        r.rbox(if red { &RED } else { &ROCKER }, ov(u, 0.0, 0.0045), Vec3::new(0.0078, 0.0122, 0.0035), 0.002, rot);
        // (a white bar across the half that stands out when the switch is on)
        r.rbox(&PAINT_WHITE, ov(u, 0.0075, 0.0081), Vec3::new(0.005, 0.0008, 0.0003), 0.0002, rot);
        let k = b.add(name, G_FUSE, r, Anim::hinge(drive), ov(u, 0.0, 0.001), Vec3::X, None);
        if let Some(mut h) = hot {
            // (the target on the rocker's face)
            h.at = (OV_N * 0.007).to_array();
            b.pieces[k].hotspot = Some(h);
        }
    }
    // The overhead's left dimmer works the cabin flood light, the panel's
    // PANEL dimmer the instrument lights (on or off: the simulator's lights
    // do not dim).
    let mut km = Mesh::default();
    km.lathe(&KNOB.pat(pat::KNURL), ov(-0.178, 0.0, 0.0025), OV_N, &[[0.0075, 0.0], [0.0075, 0.009], [0.0062, 0.0105], [0.0, 0.0105]], 18, false);
    km.rbox(&PAINT_WHITE, ov(-0.178, 0.0045, 0.0132), Vec3::new(0.0007, 0.0025, 0.0003), 0.0002, rot);
    let k = b.add("flood light dimmer", G_FUSE, km, Anim::hinge(Drive::new(Input::DomeLight, -2.2)), ov(-0.178, 0.0, 0.0), OV_N, None);
    b.pieces[k].hotspot = Some(Hotspot::click(OV_N * 0.010, 0.011, "dome_light"));
    let p = DIMMER + Vec3::Z * 0.0005;
    let mut km = Mesh::default();
    dimmer_knob(&mut km, p);
    let k = b.add("panel light dimmer", G_FUSE, km, Anim::hinge(Drive::new(Input::PanelLights, -2.2)), p, Vec3::Z, None);
    b.pieces[k].hotspot = Some(Hotspot::click(Vec3::Z * 0.009, 0.0095, "panel_lights"));

    // The pitot heat rocker, the last of the four under the radios.
    let c = Vec3::new(PITOT_X, ROCKERS_Y, PANEL_Z + 0.005);
    let mut r = Mesh::default();
    r.rbox(&ROCKER, c, Vec3::new(0.0078, 0.0125, 0.0035), 0.002, Quat::IDENTITY);
    r.rbox(&PAINT_WHITE, c + Vec3::new(0.0, 0.0075, 0.0036), Vec3::new(0.005, 0.0008, 0.0003), 0.0002, Quat::IDENTITY);
    let k = b.add("pitot heat switch", G_FUSE, r, Anim::hinge(Drive::new(Input::PitotHeat, -0.32).offset(0.16)), c - Vec3::Z * 0.0035, Vec3::X, None);
    b.pieces[k].hotspot = Some(Hotspot::click(Vec3::Z * 0.007, 0.011, "pitot_heat"));

    // The parking brake: a T handle under the left of the panel, pulled
    // out when set ([P] 7.19: pull the handle back and push its button; the
    // button is not modelled apart).
    let mut p = Mesh::default();
    p.tube(&CHROME, &[PARK_BRAKE - Vec3::Z * 0.04, PARK_BRAKE + Vec3::Z * 0.020], &|_| 0.0032, 10, false);
    p.lathe(&mt(mat::PLASTIC, 0.04, 0.04, 0.042), PARK_BRAKE + Vec3::Z * 0.016, Vec3::Z, &[[0.0032, 0.0], [0.0065, 0.003], [0.0065, 0.006]], 12, false);
    let along: Vec<Vec3> = (0..=14).map(|k| PARK_BRAKE + Vec3::new(-0.026 + 0.052 * k as f32 / 14.0, 0.0, 0.026)).collect();
    sweep(&mut p, &mt(mat::PLASTIC, 0.035, 0.035, 0.037), &along, Vec3::Z, &|t, a| {
        let end = (1.0 - (2.0 * t - 1.0).abs()).min(0.12) / 0.12;
        let k = 0.55 + 0.45 * (1.0 - (1.0 - end).powi(2)).sqrt();
        // (a groove underneath for the fingers)
        let groove = if a.sin() < -0.3 { 1.0 - 0.18 * (-a.sin()) * (t * PI).sin() } else { 1.0 };
        rsec(a, 0.0068 * k, 0.0072 * k * groove)
    }, 18, true);
    let k = b.add("parking brake", G_FUSE, p, Anim::slide(Drive::new(Input::ParkingBrake, 0.035), Vec3::Z), PARK_BRAKE, Vec3::Z, None);
    b.pieces[k].hotspot = Some(Hotspot::click(Vec3::Z * 0.026, 0.02, "parking_brake"));
    let mut nut = Mesh::default();
    nut.bolt(&CHROME, PARK_BRAKE + Vec3::Z * 0.0005, Vec3::Z, 0.0062);
    b.fixed("cabin", G_FUSE, nut);

    // The fuel selector's handle on the left wall: its pointer at the tank
    // selected, or down at OFF.
    let (p, n, up, fwd) = selector_frame();
    let mut h = Mesh::default();
    let along: Vec<Vec3> = (0..=16).map(|k| p + n * 0.0125 + up * (-0.022 + 0.066 * k as f32 / 16.0)).collect();
    sweep(&mut h, &RED, &along, n, &|t, a| {
        let tall = 0.0105 * (1.0 - 0.55 * ((t - 0.35) / 0.65).max(0.0)) * (1.0 - ((0.12 - t).max(0.0) / 0.12).powi(2) * 0.6);
        let wide = 0.0062 * if t > 0.7 { 1.0 - 0.75 * (t - 0.7) / 0.3 } else { 1.0 } * (1.0 - ((0.08 - t).max(0.0) / 0.08).powi(2) * 0.5);
        rsec(a, tall, wide)
    }, 16, true);
    h.rbox(&PAINT_WHITE, p + n * 0.0232 + up * 0.022, Vec3::new(0.0012, 0.014, 0.0006), 0.0005, Quat::from_mat3(&Mat3::from_cols(fwd, up, n)));
    h.lathe(&CHROME, p, n, &[[0.012, 0.0], [0.012, 0.004], [0.0, 0.005]], 14, false);
    // (`FuelSelector` counts Center 0, Right 1, Off 2, Left 3: a quarter
    // turn each from straight up, which this selector never shows)
    let k = b.add("fuel selector", G_FUSE, h, Anim::hinge(Drive::new(Input::FuelValve, -FRAC_PI_2)), p, n, None);
    let mut t = Hotspot::wheel(n * 0.018, 0.026, "fuel_next", "fuel_prev");
    t.click = Some("fuel_valve");
    b.pieces[k].hotspot = Some(t);
}

/// Knobs that work but do not move: on the instruments (OBS, heading
/// indicator, altimeter setting) and the nav receiver's tuning.
fn knobs(b: &mut Builder) {
    let z = PANEL_Z + 0.004;
    let gauge_knob = |id: f32| {
        let g = GAUGES.iter().find(|g| g.0 == id).unwrap();
        Vec3::new(g.1 - g.3 * 0.82, g.2 - g.3 * 0.82, z)
    };
    let nav = Vec3::new(STACK[1] - 0.014, 0.268 - 0.006, PANEL_Z + 0.0051);
    let list: [(Vec3, Hotspot); 4] = [
        (gauge_knob(g::CDI), Hotspot::wheel(Vec3::ZERO, 0.012, "obs_right", "obs_left")),
        (gauge_knob(g::HI), Hotspot::click(Vec3::ZERO, 0.012, "heading_sync")),
        (gauge_knob(g::ALT), Hotspot::click(Vec3::ZERO, 0.012, "baro_qnh")),
        (nav, Hotspot::wheel(Vec3::ZERO, 0.013, "nav_next", "nav_prev")),
    ];
    for (c, mut h) in list {
        let mut m = Mesh::default();
        m.lathe(&KNOB.pat(pat::KNURL), c, Vec3::Z, &[[0.009, 0.0], [0.009, 0.008], [0.0078, 0.0095], [0.0, 0.0095]], 18, false);
        m.lathe(&KNOB.pat(pat::KNURL), c + Vec3::Z * 0.0095, Vec3::Z, &[[0.0055, 0.0], [0.0055, 0.007], [0.0045, 0.008], [0.0, 0.008]], 14, false);
        let k = b.add("panel knob", G_FUSE, m, Anim::Fixed, c, Vec3::Z, None);
        h.at = (Vec3::from(h.at) + Vec3::Z * 0.009).to_array();
        b.pieces[k].hotspot = Some(h);
    }
}

// ---------------------------------------------------------------- what the eye sees

/// Whether a look from `eye` along `d` (body frame) ends on something in the
/// cabin (true) or goes out through the glass (false).
pub fn sees_inside(eye: Vec3, d: Vec3) -> bool {
    let mut t = 0.02;
    while t < 3.5 {
        let p = eye + d * t;
        if p.z > FIREWALL_Z && p.z < TAILCONE_Z && p.y < floor_y(p.z) + 0.01 {
            return true;
        }
        if p.z < PANEL_Z + 0.01 && p.y < GLARESHIELD_Y {
            return true;
        }
        if p.z < FIREWALL_Z || p.z > TAILCONE_Z - 0.10 || p.x.abs() > wall_x(p.z, p.y) {
            return window(p) >= 0.0;
        }
        t += 0.015 + t * 0.01;
    }
    true
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn instrument_cutouts_do_not_overlap() {
        for (i, &(_, x, y, r)) in GAUGES.iter().enumerate() {
            for &(_, xx, yy, rr) in &GAUGES[i + 1..] {
                assert!(Vec2::new(x - xx, y - yy).length() > r + rr + 0.012, "overlapping instruments at {x},{y} / {xx},{yy}");
            }
            assert!(x.abs() + r + 0.008 < wall_x(PANEL_Z, y), "instrument at {x},{y} off the panel");
            assert!(y + r + 0.008 < GLARESHIELD_Y - 0.03 && y - r - 0.008 > PANEL_BOT, "instrument at {x},{y} off the panel's height");
            let s = STACK;
            assert!(x + r < s[0] - 0.005 || x - r > s[1] + 0.005 || y + r < s[2] - 0.005, "instrument at {x},{y} in the radio stack");
            let a = ANNUNC;
            assert!((x - a[0]).abs() > r + a[2] + 0.008 || (y - a[1]).abs() > r + a[3] + 0.008, "instrument at {x},{y} in the annunciator panel");
            // Clear of the control columns where they come out of the panel.
            for hub in [HUB, HUB2] {
                assert!(Vec2::new(x - hub.x, y - hub.y).length() > r + 0.030, "instrument at {x},{y} behind a control column");
            }
        }
    }

    /// The overhead switches are in the handbook's order, a sphere each with
    /// room between them, under the headliner and inside the skin.
    #[test]
    fn overhead_switches_are_in_order() {
        let mut b = Builder::default();
        build(&mut b);
        let at = |name: &str| { let p = b.pieces.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no {name}")); p.pivot + Vec3::from(p.hotspot.unwrap().at) };
        let order = ["start switch", "master switch", "fuel pump switch", "left magneto switch", "right magneto switch", "landing light switch", "nav light switch", "strobe light switch"];
        for w in order.windows(2) {
            let (a, c) = (at(w[0]), at(w[1]));
            assert!(c.x - a.x > 0.025, "{} is not right of {}", w[1], w[0]);
        }
        for i in 0..OVERHEAD.len() {
            for v in [-0.036f32, 0.036] {
                let p = ov(ov_x(i), v, -0.024);
                assert!(p.y < fuse_top(p.z, p.x) - 0.004, "overhead panel through the roof at {p}");
            }
        }
        // START is held, the magnetos are two switches of their own.
        let start = b.pieces.iter().find(|p| p.name == "start switch").unwrap().hotspot.unwrap();
        assert_eq!((start.hold, start.click), (Some("starter"), None));
        assert!((OV_Y.length() - 1.0).abs() < 1e-5 && (OV_N.length() - 1.0).abs() < 1e-5 && OV_Y.dot(OV_N).abs() < 1e-5);
    }

    /// The seats and the floor sit over the wing's skin where it runs
    /// through the cabin, and the front cushion fits the pilot.
    #[test]
    fn floor_and_seats_clear_the_wing() {
        let f = wing_foil();
        for i in 0..=80 {
            let z = -0.70 + 2.1 * i as f32 / 80.0;
            for x in [ROOT, 0.50, 0.56] {
                let k = wing_sect(x);
                if z > k.le.z + 0.01 && z < k.le.z + k.c - 0.01 {
                    assert!(floor_y(z) > wing_top(&f, x, z).y + 0.005, "floor under the wing at z {z}, x {x}");
                }
            }
        }
        // The wing's skin starts inside the lining: none of it shows in the cabin.
        assert!(ROOT < wall_x(0.0, -0.25) && ROOT > CONSOLE[0]);
        let cushion = SEAT.y - 0.075;
        assert!(cushion > floor_y(SEAT.z + 0.17), "front seat cushion bottom {cushion} under the floor {}", floor_y(SEAT.z + 0.17));
        let sitting = EYE.y - SEAT.y;
        assert!(sitting > 0.58 && sitting < 0.80, "eye {sitting} m over the cushion");
        assert!((EYE.x + SEAT.x).abs() < 1e-6);
    }

    /// The cockpit stays a sane size for a mesh drawn every frame.
    #[test]
    fn cockpit_mesh_budget() {
        let mut b = Builder::default();
        build(&mut b);
        let (mut v, mut t, mut cv) = (0usize, 0usize, 0usize);
        for p in &b.pieces {
            v += p.mesh.v.len();
            t += p.mesh.i.len() / 3;
            if p.anim != Anim::Fixed {
                cv += p.mesh.v.len();
            }
        }
        println!("pa28 cabin: {} pieces, {v} vertices, {t} triangles; moving controls {cv} vertices", b.pieces.len());
        assert!(v < 900_000 && cv < 120_000, "cabin {v} vertices, controls {cv}");
    }

    /// No part of any seat goes through the lining (and so the skin).
    #[test]
    fn seats_stay_inside_the_cabin() {
        let mut m = Mesh::default();
        seats(&mut m);
        for v in &m.v {
            let p = Vec3::from(v.pos);
            let s = sec(p.z);
            assert!(p.x.abs() < wall_x(p.z, p.y), "seat vertex {p} outside the cabin wall {}", wall_x(p.z, p.y));
            assert!(p.y < s.mid + (s.top - s.mid) * 0.96, "seat vertex {p} through the headliner");
            assert!(p.z < TAILCONE_Z - 0.10, "seat vertex {p} behind the baggage bulkhead");
        }
    }
}
