// Grass near the ground (grass.rs): blades close by and tufts further out,
// grown from the grass map (terrain.wgsl `fs_grass_map`) and bent by the
// wind field (`cs_wind`), which the surface wind and the aircraft's own
// flows push about.
struct GrassU {
  map: vec4f,     // xy: the grass map's centre (camera-relative east, north), z: texel (m), w: texels a side
  wind: vec4f,    // xy: corner of the wind field's texel (0, 0), z: texel (m), w: texels a side
  wshift: vec4i,  // xy: how far the wind field moved since the last frame (texels), z: 1 = start afresh, w: frame
  lod: vec4f,     // x: blades out to (m), y: tufts out to (m), z: density, w: blade width (x)
  misc: vec4f,    // x: dt (s), y: time (s), z: movers, w: strips
  amb: vec4f,     // xy: the surface wind at 10 m (east, north, m/s), z: gustiness, w: camera height above the ground
  crush: vec4f,   // the aircraft's footprint: xy centre, z clearance under it, w on
  crush2: vec4f,  // xy forward, z half length, w half span
  strips: array<vec4f, 16>,
  movers: array<vec4f, 288>,
};
@group(1) @binding(0) var<uniform> U: GrassU;
// The grass map: height (height_of - G.up.w), and the photo's colour (sqrt)
// with what grows (a: kind * 32 + density * 31, / 255).
@group(1) @binding(1) var t_gh: texture_2d<f32>;
@group(1) @binding(2) var t_gc: texture_2d<f32>;
// The wind field: lean (east, north, as a share of the blade's height) and how fast it changes.
@group(1) @binding(3) var t_wind: texture_2d<f32>;
// Sun and sky light at the ground over the map.
@group(1) @binding(4) var t_lsun: texture_2d<f32>;
@group(1) @binding(5) var t_lamb: texture_2d<f32>;
// (compute only) the wind field last frame, and what this frame's is written to.
@group(1) @binding(6) var t_wprev: texture_2d<f32>;
@group(1) @binding(7) var t_wout: texture_storage_2d<rgba16float, write>;
@group(1) @binding(8) var t_lsun_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(9) var t_lamb_out: texture_storage_2d<rgba16float, write>;

const K_LAWN = 1u;
const K_MEADOW = 2u;
const K_SCRUB = 3u;
const K_WET = 4u;
const K_WOOD = 5u;
const K_DRY = 6u;
const PATCH = 4.0;
const NEAR_BLADES = 16384u;
const FAR_BLADES = 192u;
const LIGHT_N = 16u;

fn pcg(v: u32) -> u32 {
  let s = v * 747796405u + 2891336453u;
  let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
  return (w >> 22u) ^ w;
}
// A random number in [0, 1) from a hash state: step the state with `pcg` first
// (no pointer to the caller's state: that crashes AMD's Windows driver, tests/shaders.rs).
fn u01(h: u32) -> f32 {
  return f32(h >> 8u) / 16777216.0;
}

// The camera-relative point at (e, n) on the camera's tangent plane, at
// height `hrel` above the camera's own (as height_of measures it).
fn at_en(e: f32, n: f32, hrel: f32) -> vec3f {
  return G.east.xyz * e + G.north.xyz * n + G.up.xyz * (hrel - (e * e + n * n) / (2.0 * G.planet.w));
}
// Where (e, n) is on the grass map, in texels (row 0 is the north edge).
fn map_px(e: f32, n: f32) -> vec2f {
  return vec2f((e - U.map.x) / U.map.z + 0.5 * U.map.w, 0.5 * U.map.w - (n - U.map.y) / U.map.z);
}
fn map_h(px: vec2f) -> f32 {
  let p = px - 0.5;
  let i = vec2i(floor(p));
  let f = p - floor(p);
  let hi = vec2i(i32(U.map.w) - 1);
  let a = textureLoad(t_gh, clamp(i, vec2i(0), hi), 0).r;
  let b = textureLoad(t_gh, clamp(i + vec2i(1, 0), vec2i(0), hi), 0).r;
  let c = textureLoad(t_gh, clamp(i + vec2i(0, 1), vec2i(0), hi), 0).r;
  let d = textureLoad(t_gh, clamp(i + vec2i(1, 1), vec2i(0), hi), 0).r;
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
// The runways about (grass.rs `Frame::strips`): x how far into a strip the
// point is (1 inside, fading out at its edge over a few metres), y 1 on a
// grass runway itself (kept short), z 1 by a paved runway (the long-grass strip).
fn mown(p: vec2f) -> vec3f {
  var m = vec3f(0.0);
  for (var i = 0u; i < u32(U.misc.w); i++) {
    let s = U.strips[2u * i];
    let k = U.strips[2u * i + 1u];
    let ab = s.zw - s.xy;
    let t = clamp(dot(p - s.xy, ab) / max(dot(ab, ab), 1e-4), 0.0, 1.0);
    let d = length(p - s.xy - ab * t) + (textureSampleLevel(t_wave, s_repeat, p * 0.09 + G.east.w * 0.0, 0.0).a - 0.5) * 3.0;
    let inside = 1.0 - smoothstep(k.x - 6.0, k.x, d);
    if (inside > m.x) {
      m = vec3f(inside, (1.0 - smoothstep(k.y - 1.0, k.y + 1.0, d)) * (1.0 - k.z), k.z);
    }
  }
  return m;
}
struct GVOut {
  @builtin(position) clip: vec4f,
  @location(0) P: vec3f,
  @location(1) N: vec3f,
  @location(2) col: vec3f,
  @location(3) tipc: vec3f,
  @location(4) tv: vec2f,          // up the blade (0..1), across it (-1..1)
  @location(5) sun: vec3f,
  @location(6) amb: vec3f,
  @location(7) @interpolate(flat) misc: vec4f,  // x: where the tip colour starts, y: openness at the root, z: how much light gets through, w: far
};
fn gone() -> GVOut {
  return GVOut(vec4f(2.0, 2.0, 2.0, 1.0), vec3f(0.0), vec3f(0.0, 0.0, 1.0), vec3f(0.0), vec3f(0.0), vec2f(0.0), vec3f(0.0), vec3f(0.0), vec4f(0.0));
}

// Vertex `vi` of a patch's blades (or tufts), each drawn with `verts`
// vertices: 7 (three segments), 5 (two) or 3 (one triangle), grass.rs `blade_verts`.
fn blade_vertex(vi: u32, rel: vec2f, cell: vec2i, verts: u32, far: bool) -> GVOut {
  let b = vi / verts;
  let k = vi % verts;
  var h = pcg(u32(cell.x) * 73856093u ^ u32(cell.y) * 19349663u ^ pcg(b + select(0u, 0x9e3779b9u, far)));
  // Spread evenly over the patch along a low-discrepancy sequence (Roberts'
  // R2), from a place of the patch's own: any first so many of them cover it
  // evenly, so drawing fewer (the density setting) thins it evenly.
  var hp = pcg(u32(cell.x) * 19349663u ^ u32(cell.y) * 83492791u ^ select(0u, 0x5bd1e995u, far));
  // (jittered by up to about their spacing, which hides the sequence's rows)
  let sp = inverseSqrt(f32(select(NEAR_BLADES, FAR_BLADES, far)));
  hp = pcg(hp);
  let r120a = u01(hp);
  hp = pcg(hp);
  let r120b = u01(hp);
  h = pcg(h);
  let r120c = u01(h);
  h = pcg(h);
  let r120d = u01(h);
  let q = fract(vec2f(r120a, r120b) + f32(b) * vec2f(0.7548776662, 0.5698402910) + (vec2f(r120c, r120d) - 0.5) * sp * 1.4);
  h = pcg(h);
  let r1 = u01(h);
  h = pcg(h);
  let r2 = u01(h);
  // Ring by ring: blades out to `near_end`, tufts from a little before it to
  // `far_end`, the first `keep` of a patch's blades (grass.rs `blade_level`
  // draws no more of them than about that). Most of the blades that do not
  // grow are known here, before the work below: what share of them could at
  // most, at the widest blade there is (below, `keep` for this one's own).
  let order = (f32(b) + 0.5) / f32(select(NEAR_BLADES, FAR_BLADES, far));
  let e = rel.x + q.x * PATCH;
  let n = rel.y + q.y * PATCH;
  let near_end = U.lod.x;
  let far_end = U.lod.y;
  let pxk = G.misc.w;
  // (no nearer than it is along the ground)
  let d0 = max(length(vec2f(e, n)), 0.1);
  let wd_max = select(0.009, 0.009 * 7.0, far) * U.lod.w;
  if (d0 >= select(near_end, far_end, far) || U.lod.z * min(wd_max / (pxk * d0 * select(0.9, 1.4, far)), 1.0) <= order) { return gone(); }
  let px = map_px(e, n);
  if (any(px < vec2f(0.5)) || any(px > vec2f(U.map.w - 0.5))) { return gone(); }
  let c = textureLoad(t_gc, vec2i(px), 0);
  let packed = u32(round(c.a * 255.0));
  let kind = packed >> 5u;
  let dens = f32(packed & 31u) / 31.0;
  // (no kind grows more than its density says)
  if (kind == 0u || r1 > dens) { return gone(); }
  let hrel = map_h(px);
  let root = at_en(e, n, hrel - 0.02);
  let d = length(root);
  // How many of the blades grow here (each its own threshold, so the same ones every frame).
  let wc = vec2f(e + G.east.w, n + G.north.w);
  let big = textureSampleLevel(t_wave, s_repeat, wc / 29.0, 0.0).a * 0.6 + textureSampleLevel(t_wave, s_repeat, wc / 11.3 + 0.37, 0.0).a * 0.4;
  let mid = textureSampleLevel(t_wave, s_repeat, wc / 3.1 + 0.71, 0.0).a;
  let mw = mown(vec2f(e, n));
  // Kind by kind: height (m), width (m), how readily it bends, the share of blades that grow.
  var ht = 0.0;
  var wd = 0.009;
  var stiff = 1.0;
  var share = 1.0;
  h = pcg(h);
  let r159a = u01(h);
  var lean0 = 0.15 + 0.25 * r159a;
  h = pcg(h);
  let r160a = u01(h);
  var face = r160a * 6.2831853;
  var dry = 0.04;
  var head = false;
  var ground = c.rgb * c.rgb;
  let gsum = ground.r + ground.g + ground.b + 1e-4;
  let gex = (2.0 * ground.g - ground.r - ground.b) / gsum;
  // A photo's pixel takes in blades, shade and soil together: the sunlit
  // blades on top are a little brighter, those under them darker (the roots' shade, below).
  var col = ground * 1.1;
  switch kind {
    case K_LAWN: {
      ht = 0.05 + 0.05 * r2 + 0.03 * mid;
      wd = 0.0068;
      stiff = 0.6;
      share = 1.0;
      lean0 *= 0.6;
      dry = 0.02;
    }
    case K_MEADOW: {
      // Taller where the patches are, cut short where it was mown or grazed.
      ht = mix(0.16, 0.55, smoothstep(0.25, 0.75, big)) * (0.65 + 0.7 * r2);
      wd = 0.0082;
      share = 0.62 + 0.38 * smoothstep(0.2, 0.7, mid);
      dry = 0.06 + 0.3 * smoothstep(0.55, 0.9, big);
      h = pcg(h);
      let r184a = u01(h);
      head = r184a < 0.07 * smoothstep(0.3, 0.6, big);
    }
    case K_SCRUB: {
      // Tussocks: bunches about a metre apart, the blades fanning out from each.
      let cs = 1.25;
      let cid = floor(wc / cs);
      var hc = pcg(u32(i32(cid.x) & 0xffff) * 92837111u ^ u32(i32(cid.y) & 0xffff) * 689287499u);
      hc = pcg(hc);
      let r191a = u01(hc);
      hc = pcg(hc);
      let r191b = u01(hc);
      let centre = (cid + 0.2 + 0.6 * vec2f(r191a, r191b)) * cs;
      hc = pcg(hc);
      let r192a = u01(hc);
      let rc = 0.3 + 0.3 * r192a;
      let off = wc - centre;
      let rr = length(off) / rc;
      if (rr > 1.0) { share = 0.07; } else { share = 0.95; }
      hc = pcg(hc);
      let r196a = u01(hc);
      ht = (0.3 + 0.45 * r196a) * (1.0 - 0.55 * rr * rr) * (0.8 + 0.4 * r2);
      if (rr > 1.0) { ht = 0.08 + 0.1 * r2; }
      wd = 0.006;
      stiff = 0.75;
      face = atan2(off.y, off.x) + 1.5707963;
      lean0 = 0.2 + 0.5 * min(rr, 1.0);
      dry = 0.45;
      col = mix(col, vec3f(1.0, 0.85, 0.5) * clamp(luma(ground) * 1.4, 0.03, 0.18), 0.35);
    }
    case K_WET: {
      // Rushes and sedges, upright and dark, in clumps.
      ht = (0.45 + 0.6 * r2) * (0.6 + 0.4 * mid);
      wd = 0.009;
      stiff = 0.55;
      share = 0.4 + 0.5 * smoothstep(0.3, 0.7, mid);
      lean0 *= 0.3;
      dry = 0.12;
      col *= vec3f(0.8, 0.95, 0.8);
    }
    case K_DRY: {
      // Grass dried out in the summer, or bare earth: grass along the runways, thinly elsewhere.
      ht = mix(0.12, 0.4, smoothstep(0.25, 0.75, big)) * (0.65 + 0.7 * r2);
      wd = 0.0075;
      share = mix(0.3 * smoothstep(0.35, 0.7, mid), 0.95, mw.x);
      dry = 0.85;
      h = pcg(h);
      let r221a = u01(h);
      head = r221a < 0.1 * smoothstep(0.3, 0.6, big);
    }
    case K_WOOD: {
      // Thin grass in the shade of the trees (the photo shows their crowns, not it).
      ht = 0.12 + 0.2 * r2;
      wd = 0.009;
      share = 0.18 * smoothstep(0.35, 0.75, mid);
      col = vec3f(0.035, 0.06, 0.02) * (0.8 + 0.4 * big);
      dry = 0.2;
    }
    default: {}
  }
  // Beside a paved runway the grass of the strip is kept at 15-30 cm: long
  // enough that birds do not like it (the "long grass" policy, e.g. UK CAA
  // CAP 772: 150-200 mm), short enough for an aircraft that runs off. A grass
  // runway itself is mown short, the strip either side of it a little longer.
  if (mw.x > 0.0 && kind != K_WET && kind != K_WOOD) {
    let strip = mix(0.09 + 0.07 * r2, (0.13 + 0.12 * r2) * (0.8 + 0.4 * mid), mw.z);
    ht = mix(ht, mix(strip, 0.045 + 0.035 * r2, mw.y), mw.x);
    share = mix(share, 0.95, mw.x);
    stiff = mix(stiff, 0.7, mw.x);
    head = head && mw.x < 0.5;
  }
  if (r1 > dens * share) { return gone(); }
  // The photo's colour where it is a plausible grass colour, else a plain green.
  if (kind != K_WOOD) {
    let plain = vec3f(0.065, 0.1, 0.03) * clamp(luma(ground) * 9.0, 0.5, 1.5);
    col = mix(plain * 1.35, col, smoothstep(-0.06, 0.04, gex) * smoothstep(0.45, 0.25, luma(ground)));
  }
  var keep: f32;
  var w = wd * U.lod.w;
  if (far) {
    keep = smoothstep(near_end * 0.7, near_end, d) * (1.0 - smoothstep(far_end * 0.6, far_end, d));
    // A tuft stands for the blades about it: as wide as they are between
    // them (a tenth as many tufts, wedges rather than strips).
    w *= 7.0;
  } else {
    keep = 1.0 - smoothstep(near_end * 0.7, near_end, d);
  }
  // No thinner than a pixel: fewer, wider blades cover as much as many thin ones.
  let wmin = pxk * d * select(0.9, 1.4, far);
  keep *= min(w / wmin, 1.0);
  w = max(w, wmin);
  keep *= U.lod.z;
  let k2 = keep - order;
  if (k2 <= 0.0) { return gone(); }
  // The last of them, about to go, shrink into the ground first.
  ht *= mix(0.25, 1.0, clamp(k2 / (0.4 * keep), 0.0, 1.0));
  // Buried under snow, and pressed flat under the aircraft standing on it.
  if (snow_on()) { ht *= 1.0 - smoothstep(0.25, 0.75, snow_at(root, G.up.xyz, G.up.xyz, 0.0)); }
  if (U.crush.w > 0.0) {
    let q = vec2f(e, n) - U.crush.xy;
    let f = U.crush2.xy;
    let a = dot(q, f) / U.crush2.z;
    let s = dot(q, vec2f(-f.y, f.x)) / U.crush2.w;
    if (a * a + s * s < 1.0) { ht = min(ht, max(U.crush.z - 0.06, 0.02)); }
  }
  if (ht < 0.012) { return gone(); }
  if (head) { ht *= 1.25; w *= 0.7; }

  // Colour: each blade its own shade, some dry, all of them paler at the tip.
  h = pcg(h);
  let r282a = u01(h);
  col *= 0.62 + 0.6 * r282a;
  h = pcg(h);
  let r283a = u01(h);
  col = mix(col, col * vec3f(1.12, 1.0, 0.7), r283a * 0.35);
  // Dead grass is paler than green grass, though not by much: about the
  // ground's own brightness again and a half, the colour of straw.
  let straw = vec3f(1.0, 0.8, 0.45) * clamp(luma(ground) * 1.6, 0.04, 0.2);
  h = pcg(h);
  let r287a = u01(h);
  h = pcg(h);
  let r287b = u01(h);
  if (r287a < dry) { col = mix(col, straw, 0.55 + 0.35 * r287b); }
  // Out of season the grass goes dull and straw-coloured (season.rs).
  col = mix(col, straw * 0.9, G.alto.w * 0.55);
  col = min(col, vec3f(0.4));
  // Far out the tufts take the ground's own colour, so where they thin out there is no edge.
  col = mix(col, ground, smoothstep(far_end * 0.45, far_end, d) * 0.7);
  var tipc = col * vec3f(1.12, 1.1, 0.9);
  var tip_from = 0.55;
  h = pcg(h);
  let flower = u01(h) < 0.012;
  if (head) {
    h = pcg(h);
    let r298a = u01(h);
    tipc = straw * vec3f(0.85, 0.75, 0.7) * (0.8 + 0.4 * r298a);
    tip_from = 0.72;
  } else if (kind == K_MEADOW && !far && flower) {
    // Now and then a flower.
    h = pcg(h);
    let r302a = u01(h);
    tipc = select(vec3f(0.75, 0.72, 0.62), vec3f(0.75, 0.55, 0.05), r302a < 0.5);
    tip_from = 0.88;
    ht *= 0.8;
  }

  // The wind field, and each blade's own flutter in it.
  let wuv = vec2f((e - U.wind.x), (n - U.wind.y)) / (U.wind.z * U.wind.w);
  let ws = textureSampleLevel(t_wind, s_clamp, wuv, 0.0);
  let thrash = clamp(length(ws.zw) * 0.5 + length(ws.xy) * 0.6, 0.0, 1.0);
  h = pcg(h);
  let r311a = u01(h);
  let ph = r311a * 6.2831853;
  h = pcg(h);
  let r312a = u01(h);
  let fq = 3.0 + 3.0 * r312a + 7.0 * thrash;
  let tm = U.misc.y;
  let flut = vec2f(sin(tm * fq + ph), sin(tm * fq * 1.37 + ph * 2.1)) * (0.03 + 0.4 * thrash);
  let rest = vec2f(cos(face + 1.5707963), sin(face + 1.5707963)) * lean0;
  // Short, stiff grass barely leans; tall grass lies over (and pivots, so it leans more at the tip).
  let resp = stiff * mix(0.6, 1.15, smoothstep(0.05, 0.5, ht));
  var lean = rest * (1.0 - 0.6 * min(length(ws.xy), 1.0)) + (ws.xy + flut) * resp;
  let ll = length(lean);
  if (ll > 0.95) { lean *= 0.95 / ll; }

  // The blade: a curve from the root to the tip, its length kept as it bends.
  let E3 = G.east.xyz;
  let N3 = G.north.xyz;
  let U3 = G.up.xyz;
  let off = (E3 * lean.x + N3 * lean.y) * ht;
  let th = ht * sqrt(max(1.0 - dot(lean, lean), 0.09));
  let tip = root + off + U3 * th;
  let ctl = root + U3 * (th * 0.75 + ht * 0.12) + off * 0.15;
  let side = E3 * cos(face) + N3 * sin(face);
  var t: f32;
  var across = 0.0;
  if (k == verts - 1u) {
    t = 1.0;
  } else {
    let row = k / 2u;
    t = select(select(select(0.0, 0.4, row == 1u), 0.75, row == 2u), select(0.0, 0.55, row == 1u), verts < 7u);
    across = select(-1.0, 1.0, (k & 1u) == 1u);
  }
  let p = mix(mix(root, ctl, t), mix(ctl, tip, t), t);
  let tang = normalize((ctl - root) * (1.0 - t) + (tip - ctl) * t + U3 * 1e-4);
  let width = select(w * (1.0 - pow(t, 1.6)), w * (1.0 - t * 0.95), far) * 0.5;
  let P = p + side * across * width;
  // Rounded across the blade, so it is not lit as one flat strip.
  let nb = normalize(cross(side, tang));
  let N = normalize(nb + side * across * 0.45 + U3 * 0.15);
  let luv = px / U.map.w;
  let sun = textureSampleLevel(t_lsun, s_clamp, luv, 0.0).rgb;
  let amb = textureSampleLevel(t_lamb, s_clamp, luv, 0.0).rgb;
  // Down among the blades little sky gets in: the more so the thicker they grow.
  let open = select(mix(0.9, 0.6, dens * share), 0.8, far);
  let through = select(0.7, 0.45, kind == K_WET || kind == K_SCRUB);
  return GVOut(G.view_proj * vec4f(P, 1.0), P, N, col, tipc, vec2f(t, across), sun, amb, vec4f(tip_from, open, through, select(0.0, 1.0, far)));
}

@vertex fn vs_near(@builtin(vertex_index) vi: u32, @location(0) rel: vec2f, @location(1) cell: vec2i, @location(2) verts: u32) -> GVOut {
  return blade_vertex(vi, rel, cell, verts, false);
}
@vertex fn vs_far(@builtin(vertex_index) vi: u32, @location(0) rel: vec2f, @location(1) cell: vec2i, @location(2) verts: u32) -> GVOut {
  return blade_vertex(vi, rel, cell, verts, true);
}

// One filtered tap of the finest shadow cascade that covers a point (trees.wgsl `shadow_fast`),
// Then the aircraft's own shadow (common.wgsl `plane_shadow`), as the ground under it has.
fn grass_shadow(P: vec3f, N: vec3f) -> f32 {
  return world_shadow(P, N) * plane_shadow(P, N);
}
fn world_shadow(P: vec3f, N: vec3f) -> f32 {
  let cmask = u32(G.lite.w);
  if (cmask == 0u || G.csm.w <= 0.0) { return 1.0; }
  for (var c = 0; c < 3; c++) {
    if ((cmask & (1u << u32(c))) == 0u) { continue; }
    let tex = G.csm[c];
    let q = G.shadow_vp[c] * vec4f(P + N * tex * 1.8 + G.sun_dir.xyz * tex * 0.8, 1.0);
    let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
    if (min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)) <= 0.01 || q.z <= 0.0 || q.z >= 1.0) { continue; }
    return textureSampleCompareLevel(t_shadow, s_shadow, uv, c, q.z - 0.00003);
  }
  return 1.0;
}

struct GOut { @location(0) c: vec4f, @location(1) n: vec4f, @location(2) amb: f32 };
@fragment fn fs(in: GVOut) -> GOut {
  if (photo_hides(in.P, in.clip.xy)) { discard; }
  let V = normalize(in.P);
  var Nb = normalize(in.N);
  if (dot(Nb, V) > 0.0) { Nb = -Nb; }
  // Shaded mostly as the canopy they make together (whose face is the
  // ground's), a little as each blade's own: lit as one, a lawn reads as the
  // ground it covers, with every blade a little lighter or darker.
  let N = normalize(mix(Nb, G.up.xyz, 0.6));
  let t = in.tv.x;
  var albedo = mix(in.col, in.tipc, smoothstep(in.misc.x, 1.0, t));
  // A paler midrib.
  albedo *= 0.9 + 0.14 * (1.0 - abs(in.tv.y));
  let upn = G.up.xyz;
  // Dark down at the roots, where the blades crowd the sky and the sun out.
  let ao = mix(in.misc.y, 1.0, smoothstep(0.0, 0.9, t));
  let sun_on = (in.sun.x + in.sun.y + in.sun.z) > 0.0;
  var sh = 0.0;
  if (sun_on) { sh = grass_shadow(in.P, N) * mix(in.misc.y, 1.0, smoothstep(0.0, 0.6, t)); }
  let L = G.sun_dir.xyz;
  let ndl = dot(N, L);
  // Blades face every which way: a soft wrap on the lit side, and the light
  // coming through them, yellow-green, from behind (strongest looking toward the sun).
  let wrap = max(ndl * 0.55 + 0.45, 0.0);
  let vs = max(dot(V, L), 0.0);
  let trans = (0.2 + 0.8 * max(-ndl, 0.0)) * (0.15 + 1.6 * vs * vs * vs * vs) * in.misc.z;
  let up = dot(N, upn);
  let sky = 0.55 + 0.45 * up;
  // A waxy sheen, and the sky's at a glancing angle.
  let H = normalize(L - V);
  // (broad: a blade is a rough, waxy surface, normalised Blinn-Phong with
  // F0 0.04 at about roughness 0.5, so a field shines toward the sun as a whole
  // rather than glinting blade by blade)
  let gloss = pow(max(dot(N, H), 0.0), 8.0) * (16.0 / (8.0 * PI)) * 0.04 * max(ndl, 0.0) * sh;
  // (each blade's own face, seen edge-on, catches the sky: a little, as a
  // leaf's wax does, F0 about 0.04)
  let fres = pow(1.0 - abs(dot(Nb, V)), 5.0);
  let sheen = in.amb * (0.04 + 0.2 * fres) * 0.25 * ao;
  let lit = in.sun * sh;
  let moon = moon_light(upn, 0.0) * max(dot(N, G.moon.xyz) * 0.5 + 0.5, 0.0) * ao;
  g_amb = albedo * in.amb * sky * ao + sheen;
  let c = albedo * ((lit * (wrap + trans * vec3f(1.1, 1.25, 0.45)) + moon) / PI + in.amb * sky * ao + point_light(in.P, N)) + lit * gloss + sheen;
  return GOut(vec4f(c, 1.0), vec4f(N, 0.0), amb_share(c));
}

// ---------------------------------------------------------------- the wind field
// The wind each flow makes along the ground at p (east, north), and the
// turbulence it brings (m/s): grass.rs `Mover::flow` is its twin.
fn mover_flow(i: u32, p: vec2f) -> vec3f {
  let a = U.movers[3u * i];
  let b = U.movers[3u * i + 1u];
  let c = U.movers[3u * i + 2u];
  let kind = u32(a.w + 0.5);
  if (kind == 0u) {
    // A rotor's downwash spreading out along the ground.
    let d = p - a.xy;
    let dist = length(d);
    let x = dist / c.x;
    let prof = select(pow(1.15 / max(x, 1e-3), 1.25), x / 1.15, x < 1.15) * exp(-(x / 5.0) * (x / 5.0));
    // (grass.rs `wash_height`)
    let hx = a.z / c.x;
    let near = exp(-pow(max(hx - 1.0, 0.0) / 3.0, 2.0)) * (1.0 - clamp((hx - 5.0) / 1.5, 0.0, 1.0));
    let v = b.w * prof * near;
    let dir = select(vec2f(0.0), d / dist, dist > 1e-3);
    // Under the disc the air comes straight down: no steady lean, all buffeting.
    let under = b.w * near * exp(-x * x) * 0.9;
    return vec3f(dir * v, 0.35 * v + under);
  }
  if (kind == 1u) {
    // A round jet: a propeller's slipstream or an engine's exhaust.
    let d = vec3f(p - a.xy, -a.z);
    let s = dot(d, b.xyz);
    if (s < 0.0) { return vec3f(0.0); }
    let rp = length(d - b.xyz * s);
    let rj = c.x + c.y * s;
    let u = b.w * c.x / rj * exp(-2.0 * (rp / rj) * (rp / rj));
    let flat = b.xy;
    let dir = select(normalize(d.xy + 1e-4), normalize(flat), length(flat) > 0.2);
    return vec3f(dir * u, 0.4 * u);
  }
  // A wake vortex and its image under the ground: the air under it runs out sideways.
  let l = b.xy - a.xy;
  let l2 = dot(l, l);
  if (l2 < 1e-6) { return vec3f(0.0); }
  let t = dot(p - a.xy, l) / l2;
  if (t < 0.0 || t >= 1.0) { return vec3f(0.0); }
  let y = length(p - a.xy - l * t);
  let hh = max(mix(a.z, b.z, t), 0.3);
  let u = b.w / PI * hh / (y * y + hh * hh + c.z * c.z);
  return vec3f(c.xy * u, 0.5 * u);
}

@compute @workgroup_size(8, 8) fn cs_wind(@builtin(global_invocation_id) id: vec3u) {
  let nw = u32(U.wind.w);
  if (id.x >= nw || id.y >= nw) { return; }
  let pid = vec2i(id.xy) + U.wshift.xy;
  var s = vec4f(0.0);
  if (U.wshift.z == 0 && all(pid >= vec2i(0)) && all(pid < vec2i(i32(nw)))) { s = textureLoad(t_wprev, pid, 0); }
  let e = U.wind.x + (f32(id.x) + 0.5) * U.wind.z;
  let n = U.wind.y + (f32(id.y) + 0.5) * U.wind.z;
  // The surface wind down at the grass: about half the 10 m wind over grass
  // (log profile, z0 3 cm), stronger and weaker as the gusts roll through.
  var u = U.amb.xy * 0.5;
  if (gust_on()) {
    let g = gust_band(G.east.xyz * e + G.north.xyz * n, 6.0);
    u *= max(1.0 + 0.25 * g * (0.6 + U.amb.z), 0.0);
  }
  var turb = length(u) * (0.2 + 0.3 * U.amb.z);
  for (var i = 0u; i < u32(U.misc.z); i++) {
    let f = mover_flow(i, vec2f(e, n));
    u += f.xy;
    turb += f.z;
  }
  // Drag on the blades grows with the square of the speed; they give way and lie flat.
  let sp = length(u);
  var aim = select(vec2f(0.0), u / max(sp, 1e-3) * (sp * sp / (sp * sp + 49.0)), sp > 1e-3);
  // Eddies a few metres across come and go: turbulent air tosses the grass about.
  let wc = vec2f(e + G.east.w, n + G.north.w);
  let tm = U.misc.y;
  let q = textureSampleLevel(t_noise, s_repeat, vec3f(wc / 7.0, tm * 0.35), 0.0);
  let q2 = textureSampleLevel(t_noise, s_repeat, vec3f(wc / 2.3 + 0.5, tm * 1.1 + 0.3), 0.0);
  let jt = clamp(turb / 9.0, 0.0, 0.7);
  aim += ((q.rg - 0.5) * 1.4 + (q2.gb - 0.5) * 0.8) * jt;
  // Damped springs (about 1.3 Hz, lightly damped: grass rocks back and forth).
  let dt = clamp(U.misc.x, 0.0, 0.1);
  let steps = max(1u, u32(ceil(dt / 0.02)));
  let hs = dt / f32(steps);
  let w0 = 6.2831853 * 1.3;
  let z = 0.22;
  var dsp = s.xy;
  var vel = s.zw;
  for (var k = 0u; k < steps; k++) {
    let acc = w0 * w0 * (aim - dsp) - 2.0 * z * w0 * vel;
    vel += acc * hs;
    dsp += vel * hs;
  }
  let dl = length(dsp);
  if (dl > 1.2) { dsp *= 1.2 / dl; }
  let vl = length(vel);
  if (vl > 25.0) { vel *= 25.0 / vl; }
  textureStore(t_wout, id.xy, vec4f(dsp, vel));
}

// Sun and sky light at the ground over the map, coarsely (cloud shadows and
// smoke are hundreds of metres across): the blades read it.
@compute @workgroup_size(8, 8) fn cs_light(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= LIGHT_N || id.y >= LIGHT_N) { return; }
  let uv = (vec2f(id.xy) + 0.5) / f32(LIGHT_N);
  let side = U.map.z * U.map.w;
  let e = U.map.x + (uv.x - 0.5) * side;
  let n = U.map.y - (uv.y - 0.5) * side;
  let px = vec2i(clamp(uv * U.map.w, vec2f(0.0), vec2f(U.map.w - 1.0)));
  let l = light_at(at_en(e, n, textureLoad(t_gh, px, 0).r + 0.3));
  textureStore(t_lsun_out, id.xy, vec4f(l.sun, 0.0));
  textureStore(t_lamb_out, id.xy, vec4f(l.amb, 0.0));
}
