//! What the game tells the grass each frame (grass.rs): how far it reaches,
//! the wind over it, the runways' mown strips, and the air the aircraft
//! throws at it: rotor downwash, propeller slipstream or jet blast, and the
//! wake vortices of a wing flying low (its own, and those of the traffic
//! about, from wake.rs).

use crate::*;
use grass::Mover;

/// How far about the camera flows matter to the grass (m): the wind field's half side and a little.
const REACH: f64 = 180.0;

impl Game {
    /// The grass to draw this frame, if any (`dt`: simulated time step, 0 when paused).
    pub(crate) fn grass_frame(&mut self, cam: DVec3, dt: f64, in_menu: bool) -> Option<grass::Frame> {
        let (near, far, density, width) = grass::reach(self.gfx_eff.grass)?;
        let (la, lo, alt) = geo::pos_to_lla(cam);
        let cam_ground = self.world.ground(la, lo)?;
        let agl = alt - cam_ground.h;
        let (east, north, up) = geo::enu(cam);
        // The player's own wake, laid whatever the camera does, so it is there to see.
        let spec = &self.plane.spec;
        let span = spec.rotor.map_or(spec.b, |r| 2.0 * r.main.radius);
        if dt > 0.0 && !in_menu {
            let me = wake::Source { id: 1, pos: self.plane.pos, vel: self.plane.vel, span, mass: self.plane.mass() };
            let (wx, world) = (&self.wx, &self.world);
            let ground_at = |p: DVec3| {
                let (la, lo, _) = geo::pos_to_lla(p);
                world.ground(la, lo).map(|g| g.h)
            };
            self.grass_wake.sigma = self.wakes.sigma;
            self.grass_wake.step(dt, self.time, &[me], |p, agl| wx.steady(p, agl), ground_at, cam_ground.h, self.plane.pos);
        }
        if agl > far as f64 {
            return None;
        }
        let en = |p: DVec3| {
            let r = p - cam;
            DVec2::new(r.dot(east), r.dot(north))
        };
        let ground_h = |p: DVec3| {
            let (la, lo, _) = geo::pos_to_lla(p);
            self.world.ground(la, lo).map_or(cam_ground.h, |g| g.h)
        };
        let height = |p: DVec3| geo::pos_to_lla(p).2;
        let mut movers = Vec::new();
        let ac = self.plane.model_pos();
        let ac_near = !in_menu && en(ac).length() < REACH + 60.0;
        let ac_ground = if ac_near { ground_h(ac) } else { cam_ground.h };
        let ac_agl = height(ac) - ac_ground;
        let rho = 1.225 * (-height(ac).max(0.0) / 8500.0).exp();
        // A rotor's downwash, spreading out along the ground.
        if let (true, Some(rc), Some(h)) = (ac_near, spec.rotor, self.plane.heli()) {
            let hub = ac + self.plane.rot * rc.main.hub;
            let hub_agl = (height(hub) - ac_ground).max(0.5);
            let air = self.plane.vel - self.plane.wind;
            let u = hub.normalize();
            let fast = (air - u * air.dot(u)).length();
            let v = grass::wash_speed(h.rotor.vi, fast) * (h.rotor.thrust / 2_000.0).clamp(0.0, 1.0);
            if v > 0.5 && hub_agl < grass::WASH_TOP * rc.main.radius {
                // (the wake is blown back by the time it is down, as game/downwash.rs has it)
                let flat = air - u * air.dot(u);
                let mid = hub - flat * (hub_agl / (1.6 * h.rotor.vi).max(6.0));
                movers.push(Mover::Wash { at: en(mid), h: hub_agl, r: rc.main.radius, v });
            }
        }
        // Propeller slipstreams and jet exhausts, low enough to reach the grass.
        let thrust = self.plane.engine_thrust();
        if ac_near && thrust > 50.0 && ac_agl < 40.0 {
            let aft = self.plane.rot * DVec3::Z;
            let axis = DVec3::new(aft.dot(east), aft.dot(north), aft.dot(up));
            let v_air = (self.plane.vel - self.plane.wind).length();
            let mut jets = Vec::new();
            match &spec.engine {
                aircraft::Engine::Piston(pe) => {
                    // the propeller on the centreline, its hub a radius above its lowest tip
                    let low = spec.hard[6];
                    let hub = DVec3::new(0.0, low.y + 0.5 * pe.prop_d, low.z);
                    jets.push((hub, grass::slipstream(thrust, pe.prop_d, v_air, rho), 0.5 * pe.prop_d, 0.1));
                }
                aircraft::Engine::Fan(fe) => {
                    let mounts = contrails::spec_engines(spec, self.plane.stage);
                    let each = thrust / mounts.len().max(1) as f64;
                    let r = heathaze::nozzle_radius(fe.thrust) as f64;
                    for m in &mounts {
                        jets.push((m.pos.as_dvec3(), grass::jet_speed(each, r, rho), r, 0.08));
                    }
                }
                _ => {}
            }
            for (at, v, r0, spread) in jets {
                if v < 1.0 {
                    continue;
                }
                let p = ac + self.plane.rot * at;
                let e = en(p);
                movers.push(Mover::Jet { at: DVec3::new(e.x, e.y, height(p) - ac_ground), axis, v, r0, spread });
            }
        }
        // Wake vortices low over the ground: the player's own (with the stretch
        // up to the aircraft itself) and those of the traffic about.
        let mut segs = self.grass_wake.near(cam, REACH, self.time);
        if ac_near {
            let me = wake::Source { id: 1, pos: self.plane.pos, vel: self.plane.vel, span, mass: self.plane.mass() };
            segs.extend(self.grass_wake.head(&me, self.time));
        }
        segs.extend(self.wakes.near(cam, REACH, self.time));
        for s in &segs {
            let (lines, gamma, core) = s.lines();
            for (a, b, side) in lines {
                let g = ground_h((a + b) * 0.5);
                let (ha, hb) = (height(a) - g, height(b) - g);
                // (out of reach of the grass, a vortex more than a few times its core's height up hardly stirs it)
                if ha.min(hb) > 120.0 || gamma < 1.0 {
                    continue;
                }
                let (ea, eb) = (en(a), en(b));
                let along = (eb - ea).normalize_or_zero();
                // the air under each runs out from under the pair: to the right under the right one
                let right = DVec2::new(along.y, -along.x);
                // (older to newer is the way the aircraft flew)
                movers.push(Mover::Vortex { a: DVec3::new(ea.x, ea.y, ha), b: DVec3::new(eb.x, eb.y, hb), gamma, core, out: right * side });
                if movers.len() >= grass::MAX_MOVERS {
                    break;
                }
            }
        }
        movers.truncate(grass::MAX_MOVERS);
        // The grass of the runways' strips is kept cut (a grass runway's own
        // surface short, the rest of the strip longer), out to the strip's
        // edge: 75 m from the centreline on a big instrument runway, 40 m on a
        // small grass one (ICAO Annex 14, 3.4: graded portion of the strip).
        let mut strips = Vec::new();
        let db = airports::Db::get();
        for (i, _) in db.near(la.to_degrees(), lo.to_degrees(), 3_000.0) {
            for r in &db.apts[i as usize].rwys {
                let (Some(a), Some(b)) = (r.pos[0], r.pos[1]) else { continue };
                let p = |(lat, lon): (f64, f64)| geo::lla_to_pos(lat.to_radians(), lon.to_radians(), cam_ground.h);
                let (ea, eb) = (en(p(a)), en(p(b)));
                let half = 0.5 * r.width as f64;
                let strip = if r.paved { (half + 50.0).min(75.0) } else { (half + 25.0).min(40.0) };
                strips.push((ea, eb, strip, half, r.paved));
            }
        }
        strips.truncate(grass::MAX_STRIPS);
        // Pressed down under the aircraft standing or sitting on it.
        let crush = (ac_near && ac_agl < 6.0).then(|| {
            let h = spec.hard;
            let fwd = self.plane.rot * DVec3::NEG_Z;
            let f2 = DVec2::new(fwd.dot(east), fwd.dot(north)).normalize_or_zero();
            let mid = ac + self.plane.rot * ((h[0] + h[3]) * 0.5);
            let clear = [h[5], h[1], h[2]].iter().map(|&q| height(ac + self.plane.rot * q) - ac_ground).fold(f64::MAX, f64::min);
            (en(mid), f2, 0.5 * (h[0].z - h[3].z).abs() + 0.3, h[2].x.abs().max(h[1].x.abs()).max(0.8), clear.max(0.0))
        });
        let w = self.wx.steady(cam, 10.0);
        Some(grass::Frame {
            off: self.wave_off,
            agl,
            near,
            far,
            density,
            width,
            dt: dt as f32,
            time: self.time.rem_euclid(3600.0) as f32,
            wind: DVec2::new(w.dot(east), w.dot(north)),
            gusty: self.wx.gusts as f32,
            movers,
            strips,
            crush,
        })
    }
}
