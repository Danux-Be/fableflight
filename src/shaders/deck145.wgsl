// The H145 D-3's Helionix displays (aircraft/h145/cockpit.rs): the pilot's
// flight and navigation display (FND), the Vehicle Management System page
// (VMS), the navigation map (NAVD), the standby instrument (IESI), the GPS
// nav/com's screen, the transponder's window and the AFCS panel's lights.
// Appended to plane.wgsl after deck747.wgsl and the others, whose helpers it
// uses (str_at, num_at, aa_fill, aa_line, sd_box, seg_line, put); the texts
// the shared legend table lacks are the H5_* constants (h145/cockpit.rs
// `text_wgsl`, packed as the legend strings are), drawn by `t5`.
//
// What each shows:
// - FND (portrait 6 x 8 in): along the top the AFCS's modes (the IAS hold,
//   the lateral mode HDG / NAV / APP, the vertical mode ALT / V/S, ATT when
//   only the attitude is held, SAS OFF in amber); the attitude (blue sky,
//   brown ground, the pitch scale every 5 deg, the bank scale and its
//   pointer, the slip index, the aircraft symbol), the speed tape (ticks
//   every 10 kt, the VNE barber pole), the altitude tape (ticks every 100 ft,
//   the selected altitude in cyan), the VSI; the radio altitude under the
//   attitude below 2,500 ft; the QNH; under them the compass rose (heading
//   up) with the heading bug and the bearing to the tuned NAV station, the
//   ground speed and the wind.
// - VMS: the first limit indicator (FLI) with a needle for each engine, its
//   scale 0 to 16 with the bands of the rating the engines are in (AEO:
//   green to the maximum continuous power, amber to the take-off power, red
//   at 10; OEI: green to OEI continuous, amber to the 30 s rating), the
//   limiting parameter (TQ, N1 or TOT) and the rating; NR (the pointer on
//   the left) and N2 1 and 2 (on the right) on one scale; the engines' TQ, N1,
//   TOT and state; fuel and fuel flow; the crew alerting messages (red
//   warnings, amber cautions, white advisories: h145/cockpit.rs `cas`).
// - NAVD: a heading-up map, 10 NM to the top ring: the tuned NAV station
//   (cyan) and the VORs near by (white), the heading, GS and TAS.
// - IESI: attitude, speed, altitude, heading, baro.
// - GPS: generic: COM 1 (made-up active and standby), NAV 1 (the tuned
//   frequency), a small map.
// - XPDR: 7000 ALT (not simulated).
// - AFCS lights (ids 160-167): green bars under the engaged buttons.
//
// Sources: see h145/cockpit.rs. The layout and the symbology follow
// published Helionix photographs (recalled: none could be retrieved while
// this was written), Airbus helicopter conventions (the FLI's scale with 10
// at take-off power) and the flight model's limits (h145/flight.rs): every
// position, size and colour band here is an estimate. Simplified: one page
// per display (no page selection); the CAS wording is representative; the
// map has no terrain, airspace or flight plan; no flight director; no
// synthetic vision.
//
// Interface:
// - `display145(id, uv, px)` from plane.wgsl `case 14u` for every
//   `mat::DISPLAY` quad of the H145's, only in the shader specialised to it
//   (KIND == 18u; render.rs `OWN_DISPLAYS`). ids: h145/cockpit.rs `screen`.
// - uv -1..1 across and up each screen (the MFDs 0.75 wide for 1 tall).
// - Data: O.params[0..1], G.cockpit rows 0-3, 4-7 (VORs), 8-9 (the
//   autopilot), and the H145's rows 12-19 (h145/cockpit.rs `globals`):
//   12 NR %, N2 1, N2 2, N1 1; 13 N1 2, TOT 1, TOT 2, TQ 1; 14 TQ 2, FLI 1,
//   FLI 2, fuel kg; 15 fuel flow kg/h, radio altitude ft, OAT C, VNE kt;
//   16 engine codes (switch x 8 + phase, + 64 failed), limiters (l1 + 3 l2),
//   ratings (r1 + 4 r2); 17 CAS bits, AFCS bits (sas 1, att 2, hdg hold 4,
//   upper hdg 8, alt 16, vs 32, ias 64), switches, volts; 18 collective %,
//   mast moment, OEI time s, rotor brake; 19 TAS kt, wind from deg, wind kt.

const H5_W = vec3f(0.93, 0.95, 0.97);
const H5_G = vec3f(0.18, 1.0, 0.32);
const H5_C = vec3f(0.25, 0.88, 1.0);
const H5_M = vec3f(1.0, 0.3, 1.0);
const H5_A = vec3f(1.0, 0.66, 0.06);
const H5_R = vec3f(1.0, 0.12, 0.08);
const H5_Y = vec3f(1.0, 0.92, 0.15);
const H5_SKY = vec3f(0.06, 0.36, 0.86);
const H5_GND = vec3f(0.45, 0.27, 0.09);
const H5_TAPE = vec3f(0.16, 0.17, 0.19);

// A packed H5_* text at c, glyph height h; align -1 left, 0 centred, 1 right (as str_at).
fn t5(p: vec2f, c: vec2f, s: vec4u, h: f32, aa: f32, align: f32) -> f32 {
  let n = s.w >> 24u;
  let sc = h * 0.5;
  let w = (f32(n) * 1.45 - 0.45) * sc;
  let q = (p - c + vec2f(w * 0.5 * (1.0 + align), h * 0.5)) / sc;
  if (q.x < -0.6 || q.x > f32(n) * 1.45 || q.y < -0.6 || q.y > 2.6) { return 0.0; }
  let k = i32(floor((q.x + 0.225) / 1.45));
  if (k < 0 || k >= i32(n)) { return 0.0; }
  let g = (s[u32(k) / 4u] >> (8u * (u32(k) % 4u))) & 255u;
  return glyph_ink(g, vec2f(q.x - f32(k) * 1.45, q.y), 0.19, aa / sc + 0.03);
}

fn afcs145() -> u32 { return u32(G.cockpit[17].y + 0.5); }
fn cas145() -> u32 { return u32(G.cockpit[17].x + 0.5); }
fn wrap180(a: f32) -> f32 { return (a % 360.0 + 540.0) % 360.0 - 180.0; }

// A filled triangle.
fn tri145(p: vec2f, a: vec2f, b: vec2f, c: vec2f, aa: f32) -> f32 {
  let e0 = b - a; let e1 = c - b; let e2 = a - c;
  let v0 = p - a; let v1 = p - b; let v2 = p - c;
  let pq0 = v0 - e0 * sat(dot(v0, e0) / dot(e0, e0));
  let pq1 = v1 - e1 * sat(dot(v1, e1) / dot(e1, e1));
  let pq2 = v2 - e2 * sat(dot(v2, e2) / dot(e2, e2));
  let s = sign(e0.x * e2.y - e0.y * e2.x);
  let d = min(min(vec2f(dot(pq0, pq0), s * (v0.x * e0.y - v0.y * e0.x)), vec2f(dot(pq1, pq1), s * (v1.x * e1.y - v1.y * e1.x))), vec2f(dot(pq2, pq2), s * (v2.x * e2.y - v2.y * e2.x)));
  return aa_fill(-sqrt(d.x) * sign(d.y), aa);
}

// ------------------------------------------------------------------ the attitude

// The attitude in a window: centre ac, half size hw, `k` per degree of pitch.
fn adi145(p: vec2f, ac: vec2f, hw: vec2f, k: f32, aa: f32, full: bool) -> vec3f {
  let pitch = O.params[1].x;
  let bank = O.params[1].y;
  let q = rot2(p - ac, rad(bank));
  let hy = q.y + pitch * k;
  var c = select(H5_GND, H5_SKY, hy > 0.0);
  c = put(c, H5_W, aa_line(hy, 0.004, aa));
  // the pitch scale: 5 deg ticks, 10 deg numbered
  let rel = q.y / k + pitch;
  let st = round(rel / 2.5) * 2.5;
  if (abs(st) > 0.1 && abs(st) <= 60.0) {
    let ten = abs(st % 10.0) < 0.1;
    let five = abs(st % 5.0) < 0.1;
    let hwid = select(select(0.02, 0.045, five), 0.09, ten) * select(0.6, 1.0, full);
    c = put(c, H5_W, aa_line((rel - st) * k, 0.003, aa) * step(abs(q.x), hwid) * step(abs(q.y), hw.y * 0.8));
    if (ten && full) {
      let y = (st - pitch) * k;
      c = put(c, H5_W, max(num_at(q, vec2f(-hwid - 0.035, y), abs(st), 0u, 1u, 0.03, aa, 0.0), num_at(q, vec2f(hwid + 0.035, y), abs(st), 0u, 1u, 0.03, aa, 0.0)));
    }
  }
  // the bank scale (10, 20, 30, 45, 60 deg) and its pointer, the slip index under it
  let r = p - ac;
  let rr = hw.y * 0.86;
  let ang = atan2(r.x, r.y);
  var marks = array<f32, 11>(-60.0, -45.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 45.0, 60.0);
  for (var i = 0; i < 11; i++) {
    let a = rad(marks[i]);
    let d = vec2f(sin(a), cos(a));
    let len = select(0.025, 0.04, abs(marks[i]) == 30.0 || abs(marks[i]) == 60.0);
    if (marks[i] != 0.0) { c = put(c, H5_W, seg_line(p, ac + d * rr, ac + d * (rr + len), 0.003, aa)); }
  }
  c = put(c, H5_W, tri145(p, ac + vec2f(0.0, rr + 0.002), ac + vec2f(-0.018, rr + 0.03), ac + vec2f(0.018, rr + 0.03), aa));
  c = put(c, H5_W, aa_line(length(r) - rr, 0.0025, aa) * step(abs(ang), rad(60.0)) * step(0.0, r.y));
  // the sky pointer (turns with the horizon) and the slip index
  let bp = rot2(vec2f(0.0, 1.0), -rad(bank));
  let bx = rot2(vec2f(1.0, 0.0), -rad(bank));
  let tip = ac + bp * (rr - 0.004);
  c = put(c, H5_Y, tri145(p, tip, tip - bp * 0.03 + bx * 0.018, tip - bp * 0.03 - bx * 0.018, aa));
  let slip = clamp(O.params[1].w, -1.0, 1.0) * 0.03;
  let sc = tip - bp * 0.038 + bx * slip;
  c = put(c, H5_Y, aa_fill(sd_box(rot2(p - sc, rad(bank)), vec2f(0.0), vec2f(0.02, 0.005)), aa));
  // the aircraft symbol: wings and the centre square (yellow, black edged)
  let w = 0.006;
  var s = min(sd_box(p, ac + vec2f(-0.13, 0.0), vec2f(0.055, w)), sd_box(p, ac + vec2f(0.13, 0.0), vec2f(0.055, w)));
  s = min(s, sd_box(p, ac + vec2f(-0.08, -0.015), vec2f(w, 0.02)));
  s = min(s, sd_box(p, ac + vec2f(0.08, -0.015), vec2f(w, 0.02)));
  s = min(s, sd_box(p, ac, vec2f(w * 1.3)));
  c = put(c, vec3f(0.0), aa_fill(s - 0.003, aa));
  c = put(c, H5_Y, aa_fill(s, aa));
  return c;
}

// ------------------------------------------------------------------ the FND

fn fnd145(p: vec2f, aa: f32) -> vec3f {
  let P0 = O.params[0];
  let ias = P0.x;
  let alt = P0.y;
  let vs = P0.z;
  let hdg = P0.w;
  let fb = afcs145();
  let apb = u32(G.cockpit[8].x + 0.5);
  var c = vec3f(0.0);
  let ac = vec2f(0.0, 0.38);
  let k = 0.011;
  // the attitude fills the upper part behind the tapes
  let win = sd_box(p, vec2f(0.0, 0.38), vec2f(0.75, 0.44));
  if (win < 0.0) { c = adi145(p, ac, vec2f(0.42, 0.42), k, aa, true); }
  // the radio altitude, under the aircraft symbol, below 2,500 ft
  let ra = G.cockpit[15].y;
  if (ra < 2500.0) {
    c = put(c, vec3f(0.0), aa_fill(sd_box(p, vec2f(0.0, 0.03), vec2f(0.09, 0.032)), aa) * 0.6);
    c = put(c, H5_G, num_at(p, vec2f(0.03, 0.03), select(round(ra / 10.0) * 10.0, round(ra), ra < 100.0), 0u, 1u, 0.038, aa, 1.0));
    c = put(c, H5_G, t5(p, vec2f(-0.08, 0.03), H5_RA, 0.026, aa, -1.0));
  }
  // The speed tape: 0.0045 a knot.
  let sx = -0.60;
  let ks = 0.0045;
  if (abs(p.x - sx) < 0.12 && abs(p.y - ac.y) < 0.40) {
    c = mix(c, H5_TAPE, 0.82);
    let v = (p.y - ac.y) / ks + ias;
    let tk = round(v / 10.0) * 10.0;
    if (tk >= 0.0) {
      let ten = aa_line((v - tk) * ks, 0.0025, aa) * step(sx + 0.075, p.x) * step(p.x, sx + 0.12);
      c = put(c, H5_W, ten);
      if (abs(tk % 20.0) < 0.1) { c = put(c, H5_W, num_at(p, vec2f(sx + 0.07, ac.y + (tk - ias) * ks), tk, 0u, 1u, 0.042, aa, 1.0)); }
    }
    // VNE: the red and white barber pole above it
    let vne = G.cockpit[15].w;
    if (v > vne) {
      let st = fract((p.y - p.x) * 30.0) < 0.5;
      c = put(c, select(H5_W, H5_R, st), step(sx + 0.10, p.x));
    }
  }
  // its readout
  {
    let bx = sd_box(p, vec2f(sx - 0.005, ac.y), vec2f(0.09, 0.042));
    c = put(c, vec3f(0.0), aa_fill(bx, aa));
    c = put(c, H5_W, aa_line(bx, 0.003, aa));
    c = put(c, H5_W, num_at(p, vec2f(sx + 0.075, ac.y), max(round(ias), 0.0), 0u, 1u, 0.058, aa, 1.0));
    c = put(c, H5_W, t5(p, vec2f(sx, ac.y + 0.43), H5_IAS, 0.03, aa, 0.0));
    // the IAS hold's target (cyan)
    if ((fb & 64u) != 0u) {
      c = put(c, H5_C, num_at(p, vec2f(sx, ac.y - 0.45), round(G.cockpit[8].w), 0u, 1u, 0.032, aa, 0.0));
      let by = ac.y + clamp(G.cockpit[8].w - ias, -88.0, 88.0) * ks;
      c = put(c, H5_C, aa_fill(sd_box(p, vec2f(sx + 0.11, by), vec2f(0.012, 0.016)), aa));
    }
  }
  // The altitude tape: 0.0005 a foot.
  let ax = 0.56;
  let ka = 0.0005;
  if (abs(p.x - ax) < 0.10 && abs(p.y - ac.y) < 0.40) {
    c = mix(c, H5_TAPE, 0.82);
    let v = (p.y - ac.y) / ka + alt;
    let tk = round(v / 100.0) * 100.0;
    c = put(c, H5_W, aa_line((v - tk) * ka, 0.0025, aa) * step(p.x, ax - 0.06) * step(ax - 0.10, p.x));
    if (abs(tk % 200.0) < 0.1) { c = put(c, H5_W, num_at(p, vec2f(ax - 0.055, ac.y + (tk - alt) * ka), tk, 0u, 1u, 0.036, aa, -1.0)); }
    // the ground (radio altitude) as a brown band at the bottom
    if (ra < 2500.0 && v < alt - ra) { c = put(c, H5_GND, 0.7); }
  }
  if ((fb & 16u) != 0u || (apb & 32u) != 0u) {
    let sa = G.cockpit[8].z;
    let by = ac.y + clamp(sa - alt, -780.0, 780.0) * ka;
    c = put(c, H5_C, aa_fill(sd_box(p, vec2f(ax - 0.10, by), vec2f(0.012, 0.016)), aa));
    c = put(c, H5_C, num_at(p, vec2f(ax, ac.y + 0.45), round(sa / 10.0) * 10.0, 0u, 1u, 0.032, aa, 0.0));
  }
  {
    let bx = sd_box(p, vec2f(ax + 0.01, ac.y), vec2f(0.11, 0.042));
    c = put(c, vec3f(0.0), aa_fill(bx, aa));
    c = put(c, H5_W, aa_line(bx, 0.003, aa));
    c = put(c, H5_W, num_at(p, vec2f(ax + 0.11, ac.y), round(alt / 10.0) * 10.0, 0u, 1u, 0.05, aa, 1.0));
    // QNH (hPa) under it
    c = put(c, H5_C, num_at(p, vec2f(ax + 0.11, ac.y - 0.45), round(G.cockpit[0].x * 0.338639), 0u, 4u, 0.038, aa, 1.0));
    c = put(c, H5_W, t5(p, vec2f(ax - 0.10, ac.y - 0.45), H5_QNH, 0.024, aa, -1.0));
  }
  // The VSI: +-2,000 fpm, the inner 1,000 doubled.
  let vx = 0.705;
  if (abs(p.x - vx) < 0.04 && abs(p.y - ac.y) < 0.36) {
    c = mix(c, H5_TAPE, 0.7);
    for (var i = -4; i <= 4; i++) {
      let f = f32(i) * 500.0;
      let y = ac.y + sign(f) * select(0.16 + (abs(f) - 1000.0) * 0.00016, abs(f) * 0.00016, abs(f) <= 1000.0);
      c = put(c, H5_W, aa_line(p.y - y, 0.002, aa) * step(p.x, vx - 0.005) * step(vx - select(0.02, 0.035, i % 2 == 0), p.x));
    }
  }
  {
    let v = clamp(vs, -2000.0, 2000.0);
    let y = ac.y + sign(v) * select(0.16 + (abs(v) - 1000.0) * 0.00016, abs(v) * 0.00016, abs(v) <= 1000.0);
    c = put(c, H5_W, seg_line(p, vec2f(vx + 0.035, ac.y), vec2f(vx - 0.03, y), 0.004, aa));
    if (abs(vs) > 100.0) { c = put(c, H5_W, num_at(p, vec2f(vx, ac.y + select(-0.40, 0.40, vs > 0.0)), round(abs(vs) / 50.0) * 50.0, 0u, 1u, 0.026, aa, 0.0)); }
  }
  // The AFCS modes along the top: IAS, the lateral mode, the vertical one.
  {
    let y = 0.91;
    c = put(c, H5_W * 0.6, aa_line(p.y - 0.865, 0.002, aa) * step(abs(p.x), 0.72));
    for (var i = -1; i <= 1; i++) { if (i != 0) { c = put(c, H5_W * 0.6, aa_line(p.x - f32(i) * 0.24, 0.002, aa) * step(0.87, p.y)); } }
    if ((fb & 64u) != 0u) { c = put(c, H5_G, t5(p, vec2f(-0.48, y), H5_IAS, 0.045, aa, 0.0)); }
    if ((apb & 16u) != 0u) { c = put(c, H5_G, t5(p, vec2f(0.0, y), H5_APP, 0.045, aa, 0.0)); }
    else if ((apb & 8u) != 0u) { c = put(c, H5_G, t5(p, vec2f(0.0, y), H5_NAV, 0.045, aa, 0.0)); }
    else if ((fb & 8u) != 0u) { c = put(c, H5_G, t5(p, vec2f(0.0, y), H5_HDG, 0.045, aa, 0.0)); }
    else if ((fb & 2u) != 0u) { c = put(c, H5_G, t5(p, vec2f(0.0, y), H5_ATT, 0.045, aa, 0.0)); }
    if ((fb & 16u) != 0u) { c = put(c, H5_G, t5(p, vec2f(0.48, y), H5_ALT, 0.045, aa, 0.0)); }
    else if ((fb & 32u) != 0u) {
      c = put(c, H5_G, t5(p, vec2f(0.40, y), H5_VS, 0.045, aa, 0.0));
      c = put(c, H5_C, num_at(p, vec2f(0.68, y), round(G.cockpit[9].x / 50.0) * 50.0, 0u, 1u, 0.036, aa, 1.0));
    } else if ((fb & 2u) != 0u) { c = put(c, H5_G, t5(p, vec2f(0.48, y), H5_ATT, 0.045, aa, 0.0)); }
    if ((fb & 1u) == 0u) { c = put(c, H5_A, t5(p, vec2f(0.0, y - 0.075), H5_SAS_OFF, 0.04, aa, 0.0)); }
  }
  // The compass rose, heading up.
  let rc = vec2f(0.0, -0.56);
  let rr = 0.33;
  let r = p - rc;
  let rl = length(r);
  if (rl < rr + 0.02 && p.y > -0.98) {
    let a = atan2(r.x, r.y);
    let brg = (degrees(a) + hdg + 360.0) % 360.0;
    let t5d = round(brg / 5.0) * 5.0;
    let tl = select(0.022, 0.04, abs(t5d % 10.0) < 0.1);
    c = put(c, H5_W, aa_line((brg - t5d) * rad(1.0) * rl, 0.0022, aa) * step(rr - tl, rl) * step(rl, rr));
  }
  for (var i = 0; i < 12; i++) {
    let b = f32(i) * 30.0;
    let a = rad(b - hdg);
    let at = rc + vec2f(sin(a), cos(a)) * (rr - 0.075);
    let q = rot2(p - at, a);
    var g = 0.0;
    switch i {
      case 0: { g = str_at(q, vec2f(0.0), S_N, 0.042, aa, 0.0); }
      case 3: { g = str_at(q, vec2f(0.0), S_E, 0.042, aa, 0.0); }
      case 6: { g = str_at(q, vec2f(0.0), S_S, 0.042, aa, 0.0); }
      case 9: { g = str_at(q, vec2f(0.0), S_W, 0.042, aa, 0.0); }
      default: { g = num_at(q, vec2f(0.0), f32(i) * 3.0, 0u, 1u, 0.04, aa, 0.0); }
    }
    c = put(c, H5_W, g);
  }
  // the heading bug (cyan) and the selected heading
  {
    let a = rad(G.cockpit[8].y - hdg);
    let d = vec2f(sin(a), cos(a));
    let x = vec2f(d.y, -d.x);
    let b0 = rc + d * rr;
    let bug = max(tri145(p, b0 + x * 0.025, b0 + x * 0.012 - d * 0.018, b0 + x * 0.025 + d * 0.012, aa), tri145(p, b0 - x * 0.025, b0 - x * 0.012 - d * 0.018, b0 - x * 0.025 + d * 0.012, aa));
    c = put(c, H5_C, bug);
    if ((fb & 8u) != 0u) { c = put(c, H5_C, num_at(p, vec2f(-0.66, -0.22), (round(G.cockpit[8].y) + 359.0) % 360.0 + 1.0, 0u, 3u, 0.034, aa, -1.0)); }
  }
  // the bearing to the tuned NAV station (cyan, double-ended)
  let st = G.cockpit[3];
  if (G.cockpit[1].x > 1.0 && st.z > 0.5) {
    let a = atan2(st.x, st.y) - rad(hdg);
    let d = vec2f(sin(a), cos(a));
    c = put(c, H5_C, max(seg_line(p, rc + d * 0.14, rc + d * (rr - 0.01), 0.004, aa), seg_line(p, rc - d * 0.14, rc - d * (rr - 0.01), 0.004, aa)));
    c = put(c, H5_C, tri145(p, rc + d * (rr - 0.005), rc + d * (rr - 0.05) + vec2f(d.y, -d.x) * 0.018, rc + d * (rr - 0.05) - vec2f(d.y, -d.x) * 0.018, aa));
    c = put(c, H5_C, t5(p, vec2f(0.66, -0.22), H5_NAV1, 0.028, aa, 1.0));
  }
  // the lubber line and the heading box, the aircraft in the middle
  c = put(c, H5_W, tri145(p, rc + vec2f(0.0, rr - 0.005), rc + vec2f(-0.015, rr + 0.02), rc + vec2f(0.015, rr + 0.02), aa));
  {
    let hb = sd_box(p, rc + vec2f(0.0, rr + 0.055), vec2f(0.075, 0.034));
    c = put(c, vec3f(0.0), aa_fill(hb, aa));
    c = put(c, H5_W, aa_line(hb, 0.0025, aa));
    c = put(c, H5_W, num_at(p, rc + vec2f(0.0, rr + 0.055), (round(hdg) + 359.0) % 360.0 + 1.0, 0u, 3u, 0.046, aa, 0.0));
  }
  c = put(c, H5_W, max(seg_line(p, rc + vec2f(0.0, 0.05), rc + vec2f(0.0, -0.05), 0.004, aa), seg_line(p, rc + vec2f(-0.04, 0.01), rc + vec2f(0.04, 0.01), 0.004, aa)));
  // GS (kt), the wind (from, kt, with its arrow)
  c = put(c, H5_W, t5(p, vec2f(-0.70, -0.88), H5_GS, 0.03, aa, -1.0));
  c = put(c, H5_G, num_at(p, vec2f(-0.56, -0.88), round(G.cockpit[0].z), 0u, 1u, 0.034, aa, -1.0));
  c = put(c, H5_W, t5(p, vec2f(-0.70, -0.94), H5_TAS, 0.03, aa, -1.0));
  c = put(c, H5_G, num_at(p, vec2f(-0.56, -0.94), round(G.cockpit[19].x), 0u, 1u, 0.034, aa, -1.0));
  let wk = G.cockpit[19].z;
  if (wk > 2.0) {
    let a = rad(G.cockpit[19].y + 180.0 - hdg);
    let d = vec2f(sin(a), cos(a));
    let wc = vec2f(0.62, -0.86);
    c = put(c, H5_C, seg_line(p, wc - d * 0.04, wc + d * 0.04, 0.004, aa));
    c = put(c, H5_C, tri145(p, wc + d * 0.055, wc + d * 0.03 + vec2f(d.y, -d.x) * 0.015, wc + d * 0.03 - vec2f(d.y, -d.x) * 0.015, aa));
    c = put(c, H5_C, num_at(p, vec2f(0.70, -0.95), round(wk), 0u, 1u, 0.03, aa, 1.0));
  }
  return c;
}

// ------------------------------------------------------------------ the VMS

fn cas_text(i: u32) -> vec4u {
  switch i {
    case 0u: { return H5_ENG1_FAIL; }
    case 1u: { return H5_ENG2_FAIL; }
    case 2u: { return H5_RPM_LO; }
    case 3u: { return H5_RPM_HI; }
    case 4u: { return H5_FUEL_LOW; }
    case 5u: { return H5_MAST; }
    case 8u: { return H5_GEN1; }
    case 9u: { return H5_GEN2; }
    case 10u: { return H5_PUMP1; }
    case 11u: { return H5_PUMP2; }
    case 12u: { return H5_RBRK; }
    case 13u: { return H5_AP_OFF; }
    case 14u: { return H5_BAT_DISCH; }
    case 16u: { return H5_ENG1_IDLE; }
    default: { return H5_ENG2_IDLE; }
  }
}

// The FLI's needle angle (0 at the top, clockwise) for a value 0..16.
fn fli_ang(v: f32) -> f32 { return rad(-125.0 + 250.0 * clamp(v, 0.0, 16.0) / 16.0); }

fn eng_state(code: f32) -> vec4u {
  let c = u32(code + 0.5);
  if ((c & 64u) != 0u) { return H5_FAIL; }
  switch c & 7u {
    case 1u: { return H5_CRANK; }
    case 2u: { return H5_START; }
    case 3u: { return H5_IDLE; }
    case 4u: { return H5_FLT; }
    default: { return H5_OFF; }
  }
}

fn vms145(p: vec2f, aa: f32) -> vec3f {
  let C12 = G.cockpit[12];
  let C13 = G.cockpit[13];
  let C14 = G.cockpit[14];
  let C15 = G.cockpit[15];
  let C16 = G.cockpit[16];
  var c = vec3f(0.0);
  let rat = u32(C16.w + 0.5);
  let oei = (rat % 4u) != 0u || (rat / 4u) != 0u;
  // ---- The FLI.
  let fc = vec2f(-0.30, 0.55);
  let fr = 0.34;
  let r = p - fc;
  let rl = length(r);
  let a = atan2(r.x, r.y);
  let v = (degrees(a) + 125.0) / 250.0 * 16.0;
  let on_arc = step(abs(a), rad(125.0));
  // the bands
  var band = H5_G;
  var lo = 7.8;
  var hi = 10.0;
  if (oei) { lo = 10.5; hi = 15.8; }
  if (v > lo) { band = H5_A; }
  if (v > hi) { band = vec3f(0.0); }
  c = put(c, band, aa_line(rl - fr + 0.012, 0.012, aa) * on_arc);
  c = put(c, H5_W, aa_line(rl - fr, 0.0025, aa) * on_arc);
  // the ticks: every 1, numbered every 2; the red line at the rating's limit
  let tk = round(v);
  if (tk >= 0.0 && tk <= 16.0) {
    let ta = fli_ang(tk);
    let tl = select(0.025, 0.045, tk % 2.0 < 0.5);
    c = put(c, H5_W, aa_line(sin(a - ta) * rl, 0.0025, aa) * step(fr - tl, rl) * step(rl, fr) * step(0.0, cos(a - ta)));
  }
  for (var i = 0; i <= 8; i++) {
    let n = f32(i * 2);
    let na = fli_ang(n);
    c = put(c, H5_W, num_at(p, fc + vec2f(sin(na), cos(na)) * (fr - 0.085), n, 0u, 1u, 0.044, aa, 0.0));
  }
  {
    let la = fli_ang(hi);
    let d = vec2f(sin(la), cos(la));
    c = put(c, H5_R, seg_line(p, fc + d * (fr - 0.05), fc + d * (fr + 0.02), 0.006, aa));
    // (the AEO maximum continuous power and, in OEI, the 2 min rating: white ticks)
    let ma = fli_ang(select(7.8, 15.1, oei));
    let m = vec2f(sin(ma), cos(ma));
    c = put(c, H5_W, seg_line(p, fc + m * (fr - 0.04), fc + m * (fr + 0.015), 0.004, aa));
  }
  // the needles: 1 and 2, numbered at their tips
  for (var e = 0; e < 2; e++) {
    let fv = select(C14.y, C14.z, e == 1);
    let code = u32(select(C16.x, C16.y, e == 1) + 0.5);
    if ((code & 7u) == 0u && fv < 0.05) { continue; }
    let na = fli_ang(fv);
    let d = vec2f(sin(na), cos(na));
    let x = vec2f(d.y, -d.x);
    let col = select(H5_W, H5_A, fv > lo);
    let tip = fc + d * (fr - 0.03);
    let body = max(tri145(p, tip, fc + x * 0.02 + d * 0.04, fc - x * 0.02 + d * 0.04, aa), aa_fill(length(p - fc) - 0.035, aa));
    c = put(c, col * 0.85, body);
    let lab = fc + d * (fr - 0.13);
    c = put(c, vec3f(0.0), num_at(p, lab, f32(e + 1), 0u, 1u, 0.03, aa, 0.0));
  }
  // the value (the higher engine's) and what limits it, the rating
  {
    let fv = max(C14.y, C14.z);
    let bx = sd_box(p, fc + vec2f(0.0, -0.20), vec2f(0.09, 0.042));
    c = put(c, vec3f(0.0), aa_fill(bx, aa));
    c = put(c, H5_W, aa_line(bx, 0.0025, aa));
    c = put(c, select(H5_G, select(H5_A, H5_R, fv > hi), fv > lo), num_at(p, fc + vec2f(0.0, -0.20), fv, 1u, 1u, 0.058, aa, 0.0));
    let l = u32(C16.z + 0.5);
    let lim = select(l % 3u, l / 3u, C14.z > C14.y);
    var ls = H5_TQ;
    if (lim == 1u) { ls = H5_N1; }
    if (lim == 2u) { ls = H5_TOT; }
    c = put(c, H5_W, t5(p, fc + vec2f(0.0, -0.28), ls, 0.04, aa, 0.0));
    c = put(c, H5_W, t5(p, fc + vec2f(-0.30, 0.33), H5_FLI, 0.035, aa, -1.0));
    let rk = max(rat % 4u, rat / 4u);
    if (rk == 1u) { c = put(c, H5_A, t5(p, vec2f(-0.30, 0.12), H5_OEI30, 0.034, aa, 0.0)); }
    else if (rk == 2u) { c = put(c, H5_A, t5(p, vec2f(-0.30, 0.12), H5_OEI2, 0.034, aa, 0.0)); }
    else if (rk == 3u) { c = put(c, H5_A, t5(p, vec2f(-0.30, 0.12), H5_OEIC, 0.034, aa, 0.0)); }
  }
  // ---- NR and N2 1 and 2 on one scale, 60 to 120 %.
  let sx = 0.40;
  let y0 = 0.14;
  let y1 = 0.88;
  let ky = (y1 - y0) / 60.0;
  if (abs(p.x - sx) < 0.012 && p.y > y0 && p.y < y1) {
    let pv = (p.y - y0) / ky + 60.0;
    var col = H5_W * 0.5;
    if (pv > 94.0 && pv < 107.5) { col = H5_G; }
    else if (pv > 85.0 && pv <= 94.0) { col = H5_A; }
    else if (pv < 80.0 || pv > 109.0) { col = H5_R; }
    c = put(c, col, 1.0);
  }
  for (var i = 0; i <= 6; i++) {
    let tv = 60.0 + f32(i) * 10.0;
    let y = y0 + (tv - 60.0) * ky;
    c = put(c, H5_W, seg_line(p, vec2f(sx - 0.03, y), vec2f(sx + 0.03, y), 0.0025, aa));
    if (i % 2 == 0) { c = put(c, H5_W, num_at(p, vec2f(sx + 0.17, y), tv, 0u, 1u, 0.038, aa, -1.0)); }
  }
  {
    let nr = C12.x;
    let y = y0 + (clamp(nr, 60.0, 120.0) - 60.0) * ky;
    let col = select(H5_W, H5_R, nr < 85.0 || nr > 109.0);
    c = put(c, col, tri145(p, vec2f(sx - 0.016, y), vec2f(sx - 0.07, y + 0.025), vec2f(sx - 0.07, y - 0.025), aa));
    c = put(c, H5_W, t5(p, vec2f(sx - 0.10, y1 + 0.04), H5_NR, 0.035, aa, 0.0));
    c = put(c, col, num_at(p, vec2f(sx - 0.11, y1 + 0.095), nr, 0u, 1u, 0.05, aa, 0.0));
    c = put(c, H5_W, t5(p, vec2f(sx + 0.10, y1 + 0.04), H5_N2, 0.035, aa, 0.0));
    for (var e = 0; e < 2; e++) {
      let n2 = select(C12.y, C12.z, e == 1);
      if (n2 < 1.0) { continue; }
      let yy = y0 + (clamp(n2, 60.0, 120.0) - 60.0) * ky;
      let xx = sx + 0.016 + f32(e) * 0.06;
      c = put(c, H5_W, tri145(p, vec2f(xx, yy), vec2f(xx + 0.05, yy + 0.022), vec2f(xx + 0.05, yy - 0.022), aa));
      c = put(c, vec3f(0.0), num_at(p, vec2f(xx + 0.034, yy), f32(e + 1), 0u, 1u, 0.024, aa, 0.0));
    }
  }
  // ---- The engines: TQ, N1, TOT, the state.
  c = put(c, H5_W * 0.5, aa_line(p.y - 0.025, 0.002, aa) * step(abs(p.x), 0.72));
  var cx = array<f32, 2>(-0.05, 0.42);
  c = put(c, H5_W, t5(p, vec2f(cx[0], -0.025), H5_ENG1, 0.042, aa, 0.0));
  c = put(c, H5_W, t5(p, vec2f(cx[1], -0.025), H5_ENG2, 0.042, aa, 0.0));
  var rows = array<f32, 4>(-0.10, -0.18, -0.26, -0.34);
  c = put(c, H5_W, t5(p, vec2f(-0.70, rows[0]), H5_TQ, 0.042, aa, -1.0));
  c = put(c, H5_W, t5(p, vec2f(-0.70, rows[1]), H5_N1, 0.042, aa, -1.0));
  c = put(c, H5_W, t5(p, vec2f(-0.70, rows[2]), H5_TOT, 0.042, aa, -1.0));
  for (var e = 0; e < 2; e++) {
    let x = cx[e];
    let tq = select(C13.w, C14.x, e == 1);
    let n1 = select(C12.w, C13.x, e == 1);
    let tot = select(C13.y, C13.z, e == 1);
    let col_tq = select(H5_G, select(H5_A, H5_R, tq > select(95.0, 150.0, oei)), tq > select(74.0, 100.0, oei));
    let col_n1 = select(H5_G, select(H5_A, H5_R, n1 > select(100.6, 105.7, oei)), n1 > select(98.5, 101.7, oei));
    let col_tot = select(H5_G, select(H5_A, H5_R, tot > select(918.0, 1006.0, oei)), tot > select(901.0, 945.0, oei));
    c = put(c, col_tq, num_at(p, vec2f(x + 0.14, rows[0]), tq, 0u, 1u, 0.054, aa, 1.0));
    c = put(c, col_n1, num_at(p, vec2f(x + 0.14, rows[1]), n1, 1u, 1u, 0.054, aa, 1.0));
    c = put(c, col_tot, num_at(p, vec2f(x + 0.14, rows[2]), round(tot), 0u, 1u, 0.054, aa, 1.0));
    let code = select(C16.x, C16.y, e == 1);
    let failed = (u32(code + 0.5) & 64u) != 0u;
    c = put(c, select(H5_W, H5_R, failed), t5(p, vec2f(x, rows[3]), eng_state(code), 0.042, aa, 0.0));
  }
  // ---- Fuel.
  c = put(c, H5_W * 0.5, aa_line(p.y + 0.39, 0.002, aa) * step(abs(p.x), 0.72));
  c = put(c, H5_W, t5(p, vec2f(-0.70, -0.445), H5_FUEL, 0.042, aa, -1.0));
  c = put(c, select(H5_G, H5_R, C14.w < 120.0), num_at(p, vec2f(-0.15, -0.445), round(C14.w), 0u, 1u, 0.052, aa, 1.0));
  c = put(c, H5_W, t5(p, vec2f(-0.13, -0.445), H5_KG, 0.034, aa, -1.0));
  c = put(c, H5_W, t5(p, vec2f(0.06, -0.445), H5_FF, 0.042, aa, -1.0));
  c = put(c, H5_G, num_at(p, vec2f(0.44, -0.445), round(C15.x), 0u, 1u, 0.052, aa, 1.0));
  c = put(c, H5_W, t5(p, vec2f(0.46, -0.445), H5_KGH, 0.034, aa, -1.0));
  // ---- The crew alerting messages, warnings first.
  c = put(c, H5_W * 0.5, aa_line(p.y + 0.50, 0.002, aa) * step(abs(p.x), 0.72));
  let bits = cas145();
  let lh = 0.075;
  let line = i32(floor((-0.515 - p.y) / lh));
  if (line >= 0 && line < 6 && abs(p.x) < 0.72) {
    var n = 0;
    for (var i = 0u; i < 18u; i++) {
      if ((bits & (1u << i)) == 0u) { continue; }
      if (n == line) {
        let col = select(select(H5_W, H5_A, i < 16u), H5_R, i < 8u);
        let y = -0.555 - f32(line) * lh;
        c = put(c, col, t5(p, vec2f(-0.68, y), cas_text(i), 0.05, aa, -1.0));
        break;
      }
      n = n + 1;
    }
  }
  return c;
}

// ------------------------------------------------------------------ the map

// A heading-up map round m (range `nm` to radius `rr`).
fn map145(p: vec2f, m: vec2f, rr: f32, nm: f32, aa: f32) -> vec3f {
  let hdg = O.params[0].w;
  var c = vec3f(0.0);
  let r = p - m;
  let rl = length(r);
  // the range rings (half and full) and the compass marks on the outer one
  c = put(c, H5_W * 0.55, aa_line(rl - rr, 0.002, aa) + aa_line(rl - rr * 0.5, 0.0015, aa) * step(fract(atan2(r.x, r.y) * 12.0), 0.5));
  let brg = (degrees(atan2(r.x, r.y)) + hdg + 360.0) % 360.0;
  let t10 = round(brg / 10.0) * 10.0;
  c = put(c, H5_W, aa_line((brg - t10) * rad(1.0) * rl, 0.002, aa) * step(rr, rl) * step(rl, rr + select(0.015, 0.03, abs(t10 % 30.0) < 0.1)));
  let k = rr / (nm / 10.0);
  // the VORs near by (white hexagons) and the tuned station (cyan)
  for (var i = 4; i < 8; i++) {
    let s = G.cockpit[i];
    if (s.z < 0.5) { continue; }
    let q = m + rot2(s.xy, rad(hdg)) * k;
    let d = abs(rot2(p - q, 0.0));
    let hex = max(d.x * 0.866 + d.y * 0.5, d.y) - 0.018;
    c = put(c, H5_W * 0.8, aa_line(hex, 0.0025, aa));
  }
  let st = G.cockpit[3];
  if (st.z > 0.5) {
    let q = m + rot2(st.xy, rad(hdg)) * k;
    let d = abs(p - q);
    let hex = max(d.x * 0.866 + d.y * 0.5, d.y) - 0.022;
    c = put(c, H5_C, aa_line(hex, 0.003, aa) + aa_fill(length(p - q) - 0.006, aa));
    c = put(c, H5_M, seg_line(p, m, q, 0.003, aa) * 0.8);
  }
  // the aircraft
  c = put(c, H5_W, tri145(p, m + vec2f(0.0, 0.04), m + vec2f(-0.025, -0.025), m + vec2f(0.025, -0.025), aa));
  return c;
}

fn navd145(p: vec2f, aa: f32) -> vec3f {
  let m = vec2f(0.0, -0.45);
  var c = map145(p, m, 1.05, 10.0, aa);
  // the heading on top, GS and TAS, the range
  let hb = sd_box(p, vec2f(0.0, 0.90), vec2f(0.09, 0.04));
  c = put(c, vec3f(0.0), aa_fill(hb, aa));
  c = put(c, H5_W, aa_line(hb, 0.0025, aa));
  c = put(c, H5_W, num_at(p, vec2f(0.0, 0.90), (round(O.params[0].w) + 359.0) % 360.0 + 1.0, 0u, 3u, 0.045, aa, 0.0));
  c = put(c, H5_W, t5(p, vec2f(-0.70, 0.90), H5_GS, 0.032, aa, -1.0));
  c = put(c, H5_G, num_at(p, vec2f(-0.56, 0.90), round(G.cockpit[0].z), 0u, 1u, 0.036, aa, -1.0));
  c = put(c, H5_W, t5(p, vec2f(-0.70, 0.83), H5_TAS, 0.032, aa, -1.0));
  c = put(c, H5_G, num_at(p, vec2f(-0.56, 0.83), round(G.cockpit[19].x), 0u, 1u, 0.036, aa, -1.0));
  c = put(c, H5_W, t5(p, vec2f(0.70, 0.90), H5_MAP, 0.032, aa, 1.0));
  c = put(c, H5_C, num_at(p, vec2f(0.60, 0.83), 10.0, 0u, 1u, 0.032, aa, 1.0));
  c = put(c, H5_C, t5(p, vec2f(0.70, 0.83), H5_NM, 0.028, aa, 1.0));
  c = put(c, H5_W * 0.7, num_at(p, vec2f(0.04, m.y + 0.525), 5.0, 0u, 1u, 0.026, aa, -1.0));
  // the tuned NAV frequency
  if (G.cockpit[1].x > 1.0) {
    c = put(c, H5_C, t5(p, vec2f(-0.70, -0.92), H5_NAV1, 0.03, aa, -1.0));
    c = put(c, H5_C, num_at(p, vec2f(-0.40, -0.92), G.cockpit[1].x, 2u, 1u, 0.034, aa, -1.0));
  }
  return c;
}

// ------------------------------------------------------------------ the IESI

fn iesi145(p: vec2f, aa: f32) -> vec3f {
  var c = adi145(p, vec2f(0.0, 0.05), vec2f(0.6, 0.62), 0.02, aa, false);
  // speed (left) and altitude (right) windows, the heading strip, baro
  let sb = sd_box(p, vec2f(-0.70, 0.05), vec2f(0.26, 0.13));
  c = put(c, vec3f(0.0), aa_fill(sb, aa));
  c = put(c, H5_W, num_at(p, vec2f(-0.48, 0.05), max(round(O.params[0].x), 0.0), 0u, 1u, 0.15, aa, 1.0));
  let ab = sd_box(p, vec2f(0.68, 0.05), vec2f(0.32, 0.13));
  c = put(c, vec3f(0.0), aa_fill(ab, aa));
  c = put(c, H5_W, num_at(p, vec2f(0.98, 0.05), round(O.params[0].y / 10.0) * 10.0, 0u, 1u, 0.13, aa, 1.0));
  if (p.y < -0.70) {
    c = vec3f(0.0);
    let hdg = O.params[0].w;
    let v = p.x / 0.012 + hdg;
    let tk = round(v / 10.0) * 10.0;
    c = put(c, H5_W, aa_line((v - tk) * 0.012, 0.008, aa) * step(-0.82, p.y) * step(p.y, -0.74));
    c = put(c, H5_W, num_at(p, vec2f(0.0, -0.90), (round(hdg) + 359.0) % 360.0 + 1.0, 0u, 3u, 0.14, aa, 0.0));
  }
  if (p.y > 0.80) {
    c = vec3f(0.0);
    c = put(c, H5_C, num_at(p, vec2f(0.4, 0.90), round(G.cockpit[0].x * 0.338639), 0u, 4u, 0.13, aa, 0.0));
    c = put(c, H5_W, t5(p, vec2f(-0.4, 0.90), H5_QNH, 0.11, aa, 0.0));
  }
  return c;
}

// ------------------------------------------------------------------ the GPS nav/com

fn gps145(p: vec2f, aa: f32) -> vec3f {
  var c = vec3f(0.02, 0.025, 0.035);
  // top bar: COM active / standby, NAV active
  if (p.y > 0.55) {
    c = vec3f(0.0);
    c = put(c, H5_W, t5(p, vec2f(-1.22, 0.85), H5_COM, 0.11, aa, -1.0));
    c = put(c, H5_G, t5(p, vec2f(-0.85, 0.85), H5_COM1, 0.15, aa, -1.0));
    c = put(c, H5_W, t5(p, vec2f(-0.85, 0.66), H5_COM2, 0.11, aa, -1.0));
    c = put(c, H5_W, t5(p, vec2f(0.25, 0.85), H5_NAV, 0.11, aa, -1.0));
    if (G.cockpit[1].x > 1.0) { c = put(c, H5_G, num_at(p, vec2f(0.55, 0.85), G.cockpit[1].x, 2u, 1u, 0.15, aa, -1.0)); }
    c = put(c, H5_W * 0.5, aa_line(p.y - 0.56, 0.006, aa));
    return c;
  }
  c = map145(p, vec2f(0.0, -0.35), 0.75, 10.0, aa * 1.2);
  c = put(c, H5_W, t5(p, vec2f(1.20, 0.42), H5_MAP, 0.10, aa, 1.0));
  return c;
}

// ------------------------------------------------------------------ the AFCS lights

fn ap_light145(k: u32, uv: vec2f, px: f32) -> vec3f {
  let fb = afcs145();
  let apb = u32(G.cockpit[8].x + 0.5);
  var on = false;
  switch k {
    case 0u, 1u: { on = (fb & 1u) != 0u; }
    case 2u: { on = (fb & 8u) != 0u; }
    case 3u: { on = (apb & 24u) == 8u; }
    case 4u: { on = (apb & 16u) != 0u; }
    case 5u: { on = (fb & 16u) != 0u; }
    case 6u: { on = (fb & 32u) != 0u; }
    default: { on = (fb & 64u) != 0u; }
  }
  if (!on) { return vec3f(0.0); }
  return H5_G * aa_fill(sd_box(uv, vec2f(0.0), vec2f(0.85, 0.55)), max(px, 0.05)) * 0.9;
}

// ------------------------------------------------------------------ the entry point

fn display145(id: u32, uv: vec2f, px: f32) -> vec3f {
  if (G.cockpit[2].z < 0.5) { return vec3f(0.0); }
  if (id >= 160u && id < 168u) { return ap_light145(id - 160u, uv, px); }
  switch id {
    case 150u: { return fnd145(uv * vec2f(0.75, 1.0), max(px, 0.0025)); }
    case 151u: { return vms145(uv * vec2f(0.75, 1.0), max(px, 0.0025)); }
    case 152u: { return navd145(uv * vec2f(0.75, 1.0), max(px, 0.0025)); }
    case 153u: { return iesi145(uv * vec2f(1.06, 1.0), max(px * 1.06, 0.006)); }
    case 154u: { return gps145(uv * vec2f(1.29, 1.0), max(px * 1.29, 0.006)); }
    case 155u: {
      let q = uv * vec2f(3.93, 1.0);
      let pu = max(px * 3.93, 0.02);
      return H5_G * (t5(q, vec2f(-0.4, 0.0), H5_CODE, 1.1, pu, 0.0) + t5(q, vec2f(2.4, 0.0), H5_ALT, 0.8, pu, 0.0)) * 0.9;
    }
    default: { return vec3f(0.0); }
  }
}
