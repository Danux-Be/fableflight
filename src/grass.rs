//! Grass near the ground: single blades close by and tufts further out, on
//! the ground the terrain shows as grassland, lawn, scrub, marsh or a wood's
//! floor, blown by the wind and by what the aircraft does to the air.
//!
//! How it is drawn (render.rs, grass_gpu.rs, shaders/grass.wgsl):
//!
//! - A **grass map** is baked each frame, top down, from the terrain tiles
//!   about the camera (terrain.wgsl `fs_grass_map`): the ground's height, its
//!   colour in the aerial photo, and what grows there and how thickly (the
//!   land cover class, the photo's greenness, the night lights for town or
//!   country). Roads and airfield pavement are painted out of it.
//! - The ground about the camera is cut into `PATCH`-metre squares fixed to
//!   the ground. Squares near the camera are drawn as `NEAR_BLADES` curved
//!   blades each, those further out as `FAR_BLADES` wider tufts; each blade
//!   reads the map under it for its height, kind, colour and whether it grows
//!   at all. Between the rings, and toward the far edge, blades thin out at
//!   random, those about to go shrinking first, so nothing pops.
//! - Further off a patch draws fewer of its blades, each no thinner than a
//!   pixel (`blade_level`), and with fewer vertices (`blade_verts`): a curve
//!   of three segments close by, then two, then a single leaning triangle
//!   where a blade is only a few pixels tall. Each vertex works out its whole
//!   blade, so that is most of the cost; the shader also drops the blades a
//!   patch draws but does not grow before it does that work.
//! - A **wind field** about the camera (`WIND_N` x `WIND_TEXEL` m) holds how
//!   far the grass leans and how fast that changes, as damped springs pushed
//!   by the air moving over the ground: the surface wind with its gusts
//!   (gust.rs, `gust_band`), and the flows the aircraft makes (`Mover`). It
//!   is carried along as the camera moves, so a wash or a wake left on the
//!   grass stays where it was while it dies down.
//!
//! The flows over the ground (all fits to simple models, not measurements):
//! - a rotor's **downwash** turning outward along the ground, fastest just
//!   outside the tips (as game/downwash.rs, which throws up the spray and dust);
//! - a propeller's **slipstream** or a jet's **exhaust**, a round jet
//!   spreading behind the engine (momentum theory for the speed at the exit);
//! - the **wake vortices** of a wing flying low (wake.rs): each vortex and its
//!   image under the ground drive an outward flow under it of Γ/π · h/(y² + h²),
//!   for a vortex at height h, y to one side. They sink, spread apart near the
//!   ground, drift with the wind and decay as wake.rs has them.

use glam::{DVec2, DVec3, Vec3};

/// The grass map: texels a side and their size (m). It spans 256 m, the
/// furthest grass is drawn at (`Level`) is inside it.
pub const MAP_N: u32 = 512;
pub const MAP_TEXEL: f64 = 0.5;
/// The wind field: texels a side and their size (m).
pub const WIND_N: u32 = 256;
pub const WIND_TEXEL: f64 = 1.0;
/// Light over the map (sun and sky at the ground), texels a side.
pub const LIGHT_N: u32 = 16;
/// Side of a patch of grass (m).
pub const PATCH: f64 = 4.0;
/// Blades in a near patch; tufts in a far patch. A blade is drawn with 7
/// vertices close by, fewer further off (`blade_verts`), a tuft with 5 or 3.
pub const NEAR_BLADES: u32 = 16384;
pub const NEAR_VERTS: u32 = 7;
pub const FAR_BLADES: u32 = 192;
pub const FAR_VERTS: u32 = 5;
/// The vertex counts blades and tufts are drawn with (the index buffer has a run of each).
pub const BLADE_VERTS: [u32; 3] = [7, 5, 3];
pub const TUFT_VERTS: [u32; 2] = [5, 3];
/// Flows and mown strips sent each frame, at most.
pub const MAX_MOVERS: usize = 96;
pub const MAX_STRIPS: usize = 8;
/// Patches drawn at most, near and far together.
pub const MAX_PATCHES: usize = 8192;

/// What a grass map texel's kind is (terrain.wgsl `fs_grass_map`, grass.wgsl).
pub const K_LAWN: u32 = 1;
pub const K_MEADOW: u32 = 2;
pub const K_SCRUB: u32 = 3;
pub const K_WET: u32 = 4;
pub const K_WOOD: u32 = 5;
/// yellow-brown ground the land cover does not name: dry grass, or bare earth
pub const K_DRY: u32 = 6;

/// The grass uniform (grass.wgsl `GrassU`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GrassU {
    /// xy: centre of the grass map (camera-relative east, north, m), z: texel (m), w: texels a side
    pub map: [f32; 4],
    /// xy: corner of the wind field's texel (0, 0) (camera-relative east, north), z: texel (m), w: texels a side
    pub wind: [f32; 4],
    /// xy: how far the wind field's origin moved since the last frame (texels),
    /// z: 1 to start it afresh, w: frame number
    pub wshift: [i32; 4],
    /// x: near blades out to (m), y: tufts out to (m), z: density (0..1), w: blade width (x)
    pub lod: [f32; 4],
    /// x: dt (s), y: time (s, wrapped), z: movers, w: strips
    pub misc: [f32; 4],
    /// the surface wind at 10 m: east, north (m/s), its gustiness (0..1), the height the camera is above the ground (m)
    pub amb: [f32; 4],
    /// the aircraft's footprint: xy centre (camera-relative east, north), z the clearance under it (m), w 1 if there is one
    pub crush: [f32; 4],
    /// xy its forward axis (east, north), z half its length, w half its span (m)
    pub crush2: [f32; 4],
    /// per strip: ends (east, north, east, north), then (mown half width, 0, 0, 0)
    pub strips: [[f32; 4]; 2 * MAX_STRIPS],
    /// per mover, three rows (see `Mover::rows`)
    pub movers: [[f32; 4]; 3 * MAX_MOVERS],
}

/// A patch of grass to draw (an instance): its corner relative to the camera
/// (east, north, m), its place in the ground's lattice of patches (which
/// seeds its blades, so they stay put as the camera moves), and the vertices
/// each of its blades is drawn with.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Patch {
    pub rel: [f32; 2],
    pub cell: [i32; 2],
    pub verts: u32,
}

/// One draw of patches alike: blades or tufts, how many patches (they follow
/// one another in the list), and the vertices and the number of blades each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub far: bool,
    pub patches: u32,
    pub verts: u32,
    pub blades: u32,
}

/// A flow of air over the grass, in camera-relative east, north and height
/// above the ground (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mover {
    /// A rotor's downwash: under the hub at `at` (east, north), the hub `h`
    /// up, rotor radius `r`; `v` the outflow's peak speed along the ground.
    Wash { at: DVec2, h: f64, r: f64, v: f64 },
    /// A round jet leaving `at` (east, north, height) along unit `axis`
    /// (east, north, up) at `v`, radius `r0` there, widening by `spread` per metre.
    Jet { at: DVec3, axis: DVec3, v: f64, r0: f64, spread: f64 },
    /// A vortex line from `a` to `b` (east, north, height) of circulation
    /// `gamma` and core radius `core`; the flow under it runs along `out`.
    Vortex { a: DVec3, b: DVec3, gamma: f64, core: f64, out: DVec2 },
}

impl Mover {
    /// Its three uniform rows (grass.wgsl `mover_flow`): row 0 w is the kind.
    pub fn rows(&self) -> [[f32; 4]; 3] {
        let f = |x: f64| x as f32;
        match *self {
            Mover::Wash { at, h, r, v } => [[f(at.x), f(at.y), f(h), 0.0], [0.0, 0.0, 0.0, f(v)], [f(r), 0.0, 0.0, 0.0]],
            Mover::Jet { at, axis, v, r0, spread } => [[f(at.x), f(at.y), f(at.z), 1.0], [f(axis.x), f(axis.y), f(axis.z), f(v)], [f(r0), f(spread), 0.0, 0.0]],
            Mover::Vortex { a, b, gamma, core, out } => [[f(a.x), f(a.y), f(a.z), 2.0], [f(b.x), f(b.y), f(b.z), f(gamma)], [f(out.x), f(out.y), f(core), 0.0]],
        }
    }

    /// The wind it makes along the ground at `p` (east, north), m/s: the CPU
    /// twin of grass.wgsl `mover_flow`, for the tests.
    pub fn flow(&self, p: DVec2) -> DVec2 {
        match *self {
            Mover::Wash { at, h, r, v } => {
                let d = p - at;
                let dist = d.length();
                if dist < 1e-3 {
                    return DVec2::ZERO;
                }
                v * wash_profile(dist / r) * wash_height(h / r) * d / dist
            }
            Mover::Jet { at, axis, v, r0, spread } => {
                let d = DVec3::new(p.x - at.x, p.y - at.y, -at.z);
                let s = d.dot(axis);
                if s < 0.0 {
                    return DVec2::ZERO;
                }
                let rp = (d - axis * s).length();
                let rj = r0 + spread * s;
                let u = v * r0 / rj * (-2.0 * (rp / rj).powi(2)).exp();
                let flat = DVec2::new(axis.x, axis.y);
                let dir = if flat.length() > 0.2 { flat.normalize() } else { DVec2::new(d.x, d.y).normalize_or_zero() };
                dir * u
            }
            Mover::Vortex { a, b, gamma, core, out } => {
                let (a2, b2) = (DVec2::new(a.x, a.y), DVec2::new(b.x, b.y));
                let l = b2 - a2;
                let l2 = l.length_squared();
                if l2 < 1e-6 {
                    return DVec2::ZERO;
                }
                let t = (p - a2).dot(l) / l2;
                if !(0.0..1.0).contains(&t) {
                    return DVec2::ZERO;
                }
                let y = (p - (a2 + l * t)).length();
                let h = (a.z + (b.z - a.z) * t).max(0.3);
                out * (gamma / std::f64::consts::PI * h / (y * y + h * h + core * core))
            }
        }
    }
}

/// A rotor's outflow along the ground, as a share of its peak, at `x` rotor
/// radii out from under the hub: rising to the peak just outside the tips,
/// then falling away, gone by about five radii.
pub fn wash_profile(x: f64) -> f64 {
    let k = if x < 1.15 { x / 1.15 } else { (1.15 / x).powf(1.25) };
    k * (-(x / 5.0).powi(2)).exp()
}

/// How much of a rotor's outflow reaches the ground with the hub `x` rotor
/// radii up: all of it within a radius, falling off slowly to about a third
/// at four radii (two diameters) and little by six. Measured outwash stays
/// strong to a diameter or two up (e.g. Preston et al., "Assessment of
/// rotorcraft downwash", and FAA DOT/FAA/AR-10/19 on hover outwash), so this
/// reaches further than game/downwash.rs's dust, which needs more to lift.
pub fn wash_height(x: f64) -> f64 {
    if x >= WASH_TOP {
        return 0.0;
    }
    (-((x - 1.0).max(0.0) / 3.0).powi(2)).exp() * (1.0 - ((x - 5.0) / (WASH_TOP - 5.0)).clamp(0.0, 1.0))
}
/// The highest a rotor's wash moves the grass (rotor radii).
pub const WASH_TOP: f64 = 6.5;

/// The wash of a rotor of radius `r` with induced velocity `vi` (m/s), hub
/// `h` up, moving at `fast` over the ground (m/s): the outflow's peak speed
/// (as game/downwash.rs: through translational lift the wake trails away).
pub fn wash_speed(vi: f64, fast: f64) -> f64 {
    1.3 * vi * (1.0 - ((fast - 6.0) / 14.0).clamp(0.0, 1.0))
}

/// Speed of a propeller's slipstream (m/s) behind a disc of diameter `d`
/// giving thrust `t` (N) at airspeed `v` (momentum theory, the far wake).
pub fn slipstream(t: f64, d: f64, v: f64, rho: f64) -> f64 {
    let a = std::f64::consts::PI * 0.25 * d * d;
    (v * v + 2.0 * t.max(0.0) / (rho * a)).sqrt() - v
}

/// Speed of a jet's exhaust (m/s) over the air's for thrust `t` (N) out of a
/// nozzle of radius `r` (m): t = ρ A u² for a cold jet, which a hot one's
/// lower density makes faster but no stronger at the ground once it has mixed.
pub fn jet_speed(t: f64, r: f64, rho: f64) -> f64 {
    (t.max(0.0) / (rho * std::f64::consts::PI * r * r)).sqrt()
}

/// How far out the near blades and the tufts are drawn (m), the density (the
/// share of `NEAR_BLADES` grown where the grass is thickest), and how much
/// wider than their own the blades are drawn, at each grass level
/// (graphics.rs). Off draws none. The lower levels draw fewer blades, a
/// little wider, so that they still cover the ground: the cost is in the
/// blades, much less in their width.
pub fn reach(level: crate::graphics::Level) -> Option<(f32, f32, f32, f32)> {
    use crate::graphics::Level::*;
    match level {
        Off => None,
        Low => Some((16.0, 70.0, 0.36, 1.3)),
        Medium => Some((22.0, 90.0, 0.5, 1.15)),
        High => Some((30.0, 110.0, 0.7, 1.05)),
        Ultra => Some((40.0, 122.0, 0.9, 1.0)),
    }
}

/// What the game hands the renderer for the grass each frame.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// the camera's place on the ground's lattice (Globals east.w, north.w: game `wave_off`)
    pub off: DVec2,
    /// the camera's height above the ground (m)
    pub agl: f64,
    pub near: f32,
    pub far: f32,
    pub density: f32,
    /// how much wider the blades are drawn (`reach`)
    pub width: f32,
    pub dt: f32,
    pub time: f32,
    /// the surface wind at 10 m (east, north, m/s) and its gustiness
    pub wind: DVec2,
    pub gusty: f32,
    pub movers: Vec<Mover>,
    /// runways about: centreline ends (camera-relative east, north), the
    /// runway strip's half width, the runway's own half width (m), and whether it is paved
    pub strips: Vec<(DVec2, DVec2, f64, f64, bool)>,
    /// the aircraft's footprint: centre, forward (east, north), half length, half span, clearance (m)
    pub crush: Option<(DVec2, DVec2, f64, f64, f64)>,
}

/// Where the wind field sits: the ground cell (`WIND_TEXEL` m) of its corner texel.
pub fn wind_origin(off: DVec2) -> [i64; 2] {
    let h = (WIND_N / 2) as i64;
    [(off.x / WIND_TEXEL).floor() as i64 - h, (off.y / WIND_TEXEL).floor() as i64 - h]
}

impl Frame {
    /// The uniform for this frame, with the wind field's corner moved from
    /// `prev` (None: start it afresh), and the field's corner now.
    pub fn uniform(&self, prev: Option<[i64; 2]>, frame_no: u32) -> (GrassU, [i64; 2]) {
        let mut u: GrassU = bytemuck::Zeroable::zeroed();
        let (cx, cy) = self.map_centre();
        u.map = [cx as f32, cy as f32, MAP_TEXEL as f32, MAP_N as f32];
        let o = wind_origin(self.off);
        u.wind = [(o[0] as f64 * WIND_TEXEL - self.off.x) as f32, (o[1] as f64 * WIND_TEXEL - self.off.y) as f32, WIND_TEXEL as f32, WIND_N as f32];
        // (wave_off wraps at 65536 m: a jump that big is a fresh start)
        let shift = prev.map(|p| [o[0] - p[0], o[1] - p[1]]).filter(|s| s[0].abs() < WIND_N as i64 && s[1].abs() < WIND_N as i64);
        let s = shift.unwrap_or([0, 0]);
        u.wshift = [s[0] as i32, s[1] as i32, shift.is_none() as i32, frame_no as i32];
        u.lod = [self.near, self.far, self.density, self.width.max(0.1)];
        let n_mov = self.movers.len().min(MAX_MOVERS);
        let n_strip = self.strips.len().min(MAX_STRIPS);
        u.misc = [self.dt, self.time, n_mov as f32, n_strip as f32];
        u.amb = [self.wind.x as f32, self.wind.y as f32, self.gusty, self.agl as f32];
        if let Some((c, f, hl, hw, clear)) = self.crush {
            u.crush = [c.x as f32, c.y as f32, clear as f32, 1.0];
            u.crush2 = [f.x as f32, f.y as f32, hl as f32, hw as f32];
        }
        for (i, (a, b, strip, rwy, paved)) in self.strips.iter().take(n_strip).enumerate() {
            u.strips[2 * i] = [a.x as f32, a.y as f32, b.x as f32, b.y as f32];
            u.strips[2 * i + 1] = [*strip as f32, *rwy as f32, if *paved { 1.0 } else { 0.0 }, 0.0];
        }
        for (i, m) in self.movers.iter().take(n_mov).enumerate() {
            u.movers[3 * i..3 * i + 3].copy_from_slice(&m.rows());
        }
        (u, o)
    }

    /// The grass map's centre (camera-relative east, north), on its texel grid.
    pub fn map_centre(&self) -> (f64, f64) {
        let snap = |x: f64| (x / MAP_TEXEL).round() * MAP_TEXEL - x;
        (snap(self.off.x), snap(self.off.y))
    }

    /// The grass map's projection: east, north and up are the camera's
    /// tangent plane (Globals east, north, up), camera-relative points in.
    pub fn map_vp(&self, east: Vec3, north: Vec3) -> [[f32; 4]; 4] {
        let (cx, cy) = self.map_centre();
        let h = (0.5 * MAP_N as f64 * MAP_TEXEL) as f32;
        let (cx, cy) = (cx as f32, cy as f32);
        // rows: x = (P.east - cx) / h, y = (P.north - cy) / h, z = 0.5, w = 1 (columns below)
        [[east.x / h, north.x / h, 0.0, 0.0], [east.y / h, north.y / h, 0.0, 0.0], [east.z / h, north.z / h, 0.0, 0.0], [-cx / h, -cy / h, 0.5, 1.0]]
    }

    /// The patches to draw, for the camera's view-projection `vp`
    /// (camera-relative), east, north and up (with `cull` only those in its
    /// view; `px`: a pixel's size 1 m from the eye, m): the near ones
    /// (blades), then the far ones (tufts), and the draws that take them in
    /// turn, each a run of patches alike in how many of their blades they
    /// need and how many vertices each is drawn with.
    pub fn patches(&self, vp: &[[f32; 4]; 4], east: Vec3, north: Vec3, up: Vec3, cull: bool, px: f32) -> (Vec<Patch>, Vec<Draw>) {
        let far = self.far as f64;
        let near = self.near as f64;
        if self.agl > far {
            return (Vec::new(), Vec::new());
        }
        let m = glam::Mat4::from_cols_array_2d(vp);
        let r = |i: usize| m.row(i);
        let planes = [r(3) + r(0), r(3) - r(0), r(3) + r(1), r(3) - r(1)];
        let reach = (far * far - self.agl * self.agl).max(0.0).sqrt() + PATCH;
        let (i0, i1) = (((self.off.x - reach) / PATCH).floor() as i64, ((self.off.x + reach) / PATCH).floor() as i64);
        let (j0, j1) = (((self.off.y - reach) / PATCH).floor() as i64, ((self.off.y + reach) / PATCH).floor() as i64);
        let (mut nears, mut fars) = (Vec::new(), Vec::new());
        let half = PATCH * 0.5;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let e = i as f64 * PATCH - self.off.x;
                let n = j as f64 * PATCH - self.off.y;
                let (ce, cn) = (e + half, n + half);
                let flat = (ce * ce + cn * cn).sqrt();
                // nearest and furthest the patch's ground can be (it lies about `agl` below)
                let dmin = ((flat - half * std::f64::consts::SQRT_2).max(0.0).powi(2) + self.agl * self.agl).sqrt();
                let dmax = ((flat + half * std::f64::consts::SQRT_2).powi(2) + self.agl * self.agl).sqrt();
                if dmin > far {
                    continue;
                }
                // (the ground may rise or fall about the camera: as much as a 45° slope)
                let lo = -self.agl - 3.0 - flat;
                let hi = -self.agl + 3.0 + flat;
                let seen = !cull || planes.iter().all(|p| {
                    let pe = Vec3::new(p.truncate().dot(east), p.truncate().dot(north), p.truncate().dot(up));
                    let mut best = f32::MIN;
                    for (a, b, c) in [(e, n, lo), (e + PATCH, n, lo), (e, n + PATCH, lo), (e + PATCH, n + PATCH, lo), (e, n, hi), (e + PATCH, n, hi), (e, n + PATCH, hi), (e + PATCH, n + PATCH, hi)] {
                        let v = pe.x * a as f32 + pe.y * b as f32 + pe.z * c as f32 + p.w;
                        best = best.max(v);
                    }
                    // (the projection's planes are in camera-relative x, y, z: `pe` takes them to east, north, up)
                    best >= 0.0
                });
                if !seen {
                    continue;
                }
                let cell = [i.rem_euclid(1 << 20) as i32, j.rem_euclid(1 << 20) as i32];
                let p = Patch { rel: [e as f32, n as f32], cell, verts: 0 };
                if dmin < near {
                    nears.push((blade_level(dmin as f32, px / self.width.max(0.1), self.density), Patch { verts: blade_verts(dmin as f32, px), ..p }));
                }
                if dmax > near * 0.7 {
                    fars.push(Patch { verts: tuft_verts(dmin.max(near * 0.7) as f32, px), ..p });
                }
            }
        }
        // nearest first, so what is close fills the depth buffer first
        let key = |p: &Patch| (p.rel[0] + 2.0) * (p.rel[0] + 2.0) + (p.rel[1] + 2.0) * (p.rel[1] + 2.0);
        nears.sort_by(|a, b| key(&a.1).total_cmp(&key(&b.1)));
        fars.sort_by(|a, b| key(a).total_cmp(&key(b)));
        nears.truncate(MAX_PATCHES / 4);
        fars.truncate(MAX_PATCHES - nears.len());
        // then those drawn alike together, a draw for each such run
        nears.sort_by_key(|n| (n.0, std::cmp::Reverse(n.1.verts)));
        fars.sort_by_key(|p| std::cmp::Reverse(p.verts));
        let far_blades = ((FAR_BLADES as f32 * self.density.clamp(0.05, 1.0)).ceil() as u32).min(FAR_BLADES);
        let mut draws: Vec<Draw> = Vec::new();
        let near_ones = nears.iter().map(|(level, p)| (false, p.verts, NEAR_BLADES >> level));
        for (far, verts, blades) in near_ones.chain(fars.iter().map(|p| (true, p.verts, far_blades))) {
            match draws.last_mut() {
                Some(d) if (d.far, d.verts, d.blades) == (far, verts, blades) => d.patches += 1,
                _ => draws.push(Draw { far, patches: 1, verts, blades }),
            }
        }
        let mut all: Vec<Patch> = nears.into_iter().map(|n| n.1).collect();
        all.extend(fars);
        (all, draws)
    }
}

/// The widest a near blade grows (m: grass.wgsl's kinds).
pub const NEAR_WIDTH: f32 = 0.009;

/// How many of a near patch's blades are drawn, as a power of two less than
/// all of them, when its nearest point is `d` m away (`px`: a pixel's size at
/// 1 m). Further off, fewer blades, each widened to a pixel or so: grass.wgsl
/// keeps the first `keep` of them, which are spread evenly over the patch.
pub fn blade_level(d: f32, px: f32, density: f32) -> u32 {
    let keep = (NEAR_WIDTH / (0.9 * px * d.max(0.01))).min(1.0) * density.clamp(0.0, 1.0);
    let mut level = 0;
    while level < 6 && keep <= 0.5f32.powi(level as i32 + 1) {
        level += 1;
    }
    level
}

/// How many vertices each blade of a near patch is drawn with, its nearest
/// point `d` m away (`px`: a pixel's size at 1 m): a curve of three segments
/// close by; two where a blade is a dozen or so pixels tall (a pixel is about
/// 1.2 cm there); one, a straight leaning sliver, where it is only a few.
pub fn blade_verts(d: f32, px: f32) -> u32 {
    match px * d {
        s if s < 0.012 => 7,
        s if s < 0.026 => 5,
        _ => 3,
    }
}

/// The same for a far patch's tufts (wedges: their bend matters less).
pub fn tuft_verts(d: f32, px: f32) -> u32 {
    if px * d < 0.02 { 5 } else { 3 }
}

/// The index pattern of one blade of `verts` vertices (pairs up the blade, then the tip).
pub fn blade_indices(blades: u32, verts: u32) -> Vec<u32> {
    let rows = (verts - 1) / 2;
    let mut out = Vec::with_capacity((blades * (rows * 2 - 1) * 3) as usize);
    for b in 0..blades {
        let o = b * verts;
        for r in 0..rows - 1 {
            let (a0, a1, b0, b1) = (o + 2 * r, o + 2 * r + 1, o + 2 * r + 2, o + 2 * r + 3);
            out.extend_from_slice(&[a0, a1, b0, b0, a1, b1]);
        }
        let (a0, a1) = (o + 2 * (rows - 1), o + 2 * (rows - 1) + 1);
        out.extend_from_slice(&[a0, a1, o + verts - 1]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uniform_matches_the_shader_layout() {
        // 8 rows, then the strips and the movers (grass.wgsl GrassU)
        assert_eq!(std::mem::size_of::<GrassU>(), 16 * (8 + 2 * MAX_STRIPS + 3 * MAX_MOVERS));
        assert_eq!(std::mem::size_of::<Patch>(), 20);
    }

    #[test]
    fn blades_are_strips_ending_in_a_tip() {
        let near = blade_indices(2, NEAR_VERTS);
        assert_eq!(near.len(), 2 * 5 * 3);
        assert_eq!(&near[..15], &[0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5, 4, 5, 6]);
        assert_eq!(near[15], 7);
        let far = blade_indices(1, FAR_VERTS);
        assert_eq!(far, vec![0, 1, 2, 2, 1, 3, 2, 3, 4]);
        assert_eq!(blade_indices(2, 3), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn the_rotor_wash_peaks_outside_the_tips_and_dies_away() {
        let w = Mover::Wash { at: DVec2::ZERO, h: 4.0, r: 5.5, v: 16.0 };
        let at = |x: f64| w.flow(DVec2::new(x * 5.5, 0.0));
        assert!(at(1.15).x > at(0.5).x && at(1.15).x > at(2.0).x);
        assert!(at(0.5).x > 0.0, "it blows outward");
        assert!(at(5.0).length() < 0.2 * at(1.15).length());
        // a diameter and a half up the grass still lies over; hovering high, nothing reaches it
        assert!(wash_height(3.0) > 0.4 && wash_height(1.0) == 1.0);
        let high = Mover::Wash { at: DVec2::ZERO, h: 40.0, r: 5.5, v: 16.0 };
        assert_eq!(high.flow(DVec2::new(6.0, 0.0)).length(), 0.0);
        // an H145 in a hover (3,700 kg, 5.5 m rotor): flattening speeds at the tips
        let vi = (3700.0 * 9.81 / (2.0 * 1.225 * std::f64::consts::PI * 5.5 * 5.5)).sqrt();
        assert!((11.0..14.0).contains(&vi), "{vi}");
        assert!(wash_speed(vi, 0.0) > 14.0);
    }

    #[test]
    fn a_propeller_blows_the_grass_behind_it() {
        // a C172 at full power standing (about 2.4 kN through a 1.9 m propeller)
        let v = slipstream(2400.0, 1.9, 0.0, 1.225);
        assert!((25.0..40.0).contains(&v), "{v}");
        // the prop 1.2 m up, blowing aft (south here)
        let j = Mover::Jet { at: DVec3::new(0.0, 0.0, 1.2), axis: DVec3::new(0.0, -1.0, 0.0), v, r0: 0.95, spread: 0.12 };
        let behind = j.flow(DVec2::new(0.0, -6.0));
        assert!(behind.y < -3.0, "{behind}");
        assert_eq!(j.flow(DVec2::new(0.0, 5.0)), DVec2::ZERO, "nothing ahead");
        assert!(j.flow(DVec2::new(8.0, -6.0)).length() < 0.1 * behind.length(), "a narrow jet");
        // idling: barely a breath
        assert!(slipstream(150.0, 1.9, 0.0, 1.225) < 0.3 * v);
    }

    #[test]
    fn a_wing_low_over_the_grass_pushes_it_out_from_under_its_vortices() {
        // a C172 at 120 kt (62 m/s), 3 m up: Γ = W / (ρ V b0)
        let b0 = std::f64::consts::FRAC_PI_4 * 11.0;
        let g = 1100.0 * 9.81 / (1.225 * 62.0 * b0);
        let right = Mover::Vortex { a: DVec3::new(b0 / 2.0, -50.0, 3.0), b: DVec3::new(b0 / 2.0, 0.0, 3.0), gamma: g, core: 0.4, out: DVec2::X };
        let under = right.flow(DVec2::new(b0 / 2.0, -20.0));
        assert!(under.x > 1.0, "{under}");
        assert!(right.flow(DVec2::new(b0 / 2.0 + 15.0, -20.0)).x < 0.15 * under.x, "it falls off to the side");
        assert_eq!(right.flow(DVec2::new(b0 / 2.0, 10.0)), DVec2::ZERO, "not ahead of the aircraft");
        // a heavy jet's, 30 m up, is felt as a gust of several m/s
        let b0 = std::f64::consts::FRAC_PI_4 * 64.0;
        let g = 300_000.0 * 9.81 / (1.225 * 75.0 * b0);
        let heavy = Mover::Vortex { a: DVec3::new(0.0, -50.0, 30.0), b: DVec3::new(0.0, 0.0, 30.0), gamma: g, core: 2.0, out: DVec2::X };
        let u = heavy.flow(DVec2::new(0.0, -20.0)).length();
        assert!((4.0..15.0).contains(&u), "{u}");
    }

    #[test]
    fn patches_cover_what_the_camera_sees_and_stay_on_the_ground() {
        // looking north, level, 2 m up
        let (east, north, up) = (Vec3::X, Vec3::Z * -1.0, Vec3::Y);
        let view = crate::look_to(Vec3::ZERO, north, up);
        let proj = crate::perspective_rev(1.0, 16.0 / 9.0, 0.1);
        let vp = (proj * view).to_cols_array_2d();
        let f = Frame { off: DVec2::new(1000.3, 2000.7), agl: 2.0, near: 20.0, far: 100.0, density: 1.0, width: 1.0, ..Default::default() };
        let (p, draws) = f.patches(&vp, east, Vec3::new(0.0, 0.0, -1.0), up, true, 0.0016);
        let count = |far: bool| draws.iter().filter(|d| d.far == far).map(|d| d.patches as usize).sum::<usize>();
        let (nn, nf) = (count(false), count(true));
        // close by every blade, each a full curve; far off a few, and no more per patch draw by draw
        assert_eq!((draws[0].blades, draws[0].verts), (NEAR_BLADES, 7));
        let blades: Vec<_> = draws.iter().filter(|d| !d.far).collect();
        assert!(blades.windows(2).all(|w| w[0].blades >= w[1].blades));
        assert!(blades.iter().any(|d| d.verts == 3), "the furthest blades are single triangles");
        assert!(draws.iter().all(|d| if d.far { TUFT_VERTS.contains(&d.verts) } else { BLADE_VERTS.contains(&d.verts) }));
        // the blades come first, then the tufts, and the patches follow the draws
        assert!(draws.windows(2).all(|w| w[0].far <= w[1].far));
        assert!(nn > 10 && nf > 100, "{nn} {nf}");
        assert_eq!(p.len(), nn + nf);
        let mut i = 0;
        for d in &draws {
            assert!(p[i..i + d.patches as usize].iter().all(|q| q.verts == d.verts));
            i += d.patches as usize;
        }
        // the camera's own patch is drawn, near
        assert!(p[..nn].iter().any(|q| q.rel[0] <= 0.0 && q.rel[0] + PATCH as f32 > 0.0 && q.rel[1] <= 0.0 && q.rel[1] + PATCH as f32 > 0.0));
        // nothing well behind the camera (south, negative north), plenty ahead
        assert!(p.iter().all(|q| q.rel[1] > -30.0), "behind");
        assert!(p.iter().any(|q| q.rel[1] > 60.0), "ahead");
        // patches sit on the lattice: corner + camera place is a multiple of the patch
        for q in &p {
            let world = q.rel[0] as f64 + f.off.x;
            assert!((world / PATCH - (world / PATCH).round()).abs() < 1e-3);
            assert_eq!((world / PATCH).round() as i64, q.cell[0] as i64);
        }
        // high up, none
        let high = Frame { agl: 150.0, ..f.clone() };
        assert_eq!(high.patches(&vp, east, Vec3::new(0.0, 0.0, -1.0), up, true, 0.0016).0.len(), 0);
    }

    #[test]
    fn the_wind_field_follows_the_camera_and_starts_afresh_after_a_jump() {
        let f = Frame { off: DVec2::new(100.2, 50.9), ..Default::default() };
        let (u, o) = f.uniform(None, 0);
        assert_eq!(u.wshift[2], 1);
        // its corner is a whole texel, half the field behind
        assert!((u.wind[0] as f64 + f.off.x - o[0] as f64 * WIND_TEXEL).abs() < 1e-4);
        assert!((-(WIND_N as f32) * 0.5 - 1.0..=-(WIND_N as f32) * 0.5).contains(&u.wind[0]));
        let g = Frame { off: DVec2::new(103.5, 50.9), ..Default::default() };
        let (u2, _) = g.uniform(Some(o), 1);
        assert_eq!((u2.wshift[0], u2.wshift[1], u2.wshift[2]), (3, 0, 0));
        let far = Frame { off: DVec2::new(5000.0, 50.0), ..Default::default() };
        assert_eq!(far.uniform(Some(o), 2).0.wshift[2], 1);
    }

    #[test]
    fn the_map_is_centred_on_its_own_texels() {
        let f = Frame { off: DVec2::new(1234.37, 77.1), ..Default::default() };
        let (cx, cy) = f.map_centre();
        assert!(cx.abs() <= MAP_TEXEL * 0.5 && cy.abs() <= MAP_TEXEL * 0.5);
        let w = cx + f.off.x;
        assert!((w / MAP_TEXEL - (w / MAP_TEXEL).round()).abs() < 1e-9);
        // a point at the map's north-east corner lands on clip (1, 1)
        let m = glam::Mat4::from_cols_array_2d(&f.map_vp(Vec3::X, Vec3::Y));
        let h = 0.5 * MAP_N as f64 * MAP_TEXEL;
        let c = m * glam::Vec4::new((cx + h) as f32, (cy + h) as f32, 3.0, 1.0);
        assert!((c.x - 1.0).abs() < 1e-5 && (c.y - 1.0).abs() < 1e-5 && c.z == 0.5);
    }
}
