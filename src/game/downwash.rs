//! A helicopter's rotor wash where it meets the ground: the air the rotor
//! throws down turns outward there and runs along the surface in a ring,
//! taking spray off water, snow off snow and dust off bare ground with it.
//!
//! The flight model gives the rotor's induced velocity (`RotorState::vi`)
//! and the hub's height; the outflow's speed and reach over them are fits
//! by eye to what films of hovering light twins show, not measurements:
//! strongest with the hub under one rotor radius up, gone by about four,
//! peaking a little outside the tips, swept aft and left behind as the
//! aircraft moves off (through translational lift it trails out of sight).

use crate::*;

impl Game {
    /// This frame's wash (`dt` s of simulated time) into the particles.
    pub(crate) fn rotor_wash(&mut self, dt: f64, femit: &mut Vec<(DVec3, render::Particle)>) {
        let Some(rc) = self.spec.rotor else { return };
        let Some((vi, thrust)) = self.plane.heli().map(|h| (h.rotor.vi, h.rotor.thrust)) else { return };
        if dt <= 0.0 || thrust < 2_000.0 || vi < 2.0 {
            return;
        }
        let big = rc.main.radius;
        let hub = self.plane.model_pos() + self.plane.rot * rc.main.hub;
        let (la, lo, hh) = geo::pos_to_lla(hub);
        let Some(g) = self.world.ground(la, lo) else { return };
        let agl = (hh - g.h).max(1.0);
        if agl > 4.0 * big {
            return;
        }
        let (e, n, u) = geo::enu(hub);
        // how far the wake is blown back by the time it is down, and how much of it is left there
        let air = self.plane.vel - self.plane.wind;
        let flat = air - u * air.dot(u);
        let fast = flat.length();
        let near = 1.0 - ((agl / big - 1.0) / 3.0).clamp(0.0, 1.0);
        let wash = (vi / 10.0).min(1.5) * near * near * (1.0 - ((fast - 6.0) / 14.0).clamp(0.0, 1.0));
        if wash < 0.04 {
            return;
        }
        let mid = hub - flat * (agl / (1.6 * vi).max(6.0));
        let snowy = self.snowy_at(self.plane.pos);
        self.anchor_fx(self.plane.pos);
        // (about 130 a second at full strength, each faint: a dozen overlap at any point of the ring)
        let want = 130.0 * wash * dt;
        let mut k = want as usize;
        if (self.rng.f() as f64) < want.fract() {
            k += 1;
        }
        for _ in 0..k.min(12) {
            let a = self.rng.range(0.0, std::f32::consts::TAU) as f64;
            let out = e * a.cos() + n * a.sin();
            let r = big * self.rng.range(0.75, 1.6) as f64;
            let (pa, po, _) = geo::pos_to_lla(mid + out * r);
            let Some(gr) = self.world.ground(pa, po) else { continue };
            let at = geo::lla_to_pos(pa, po, gr.h + 0.15);
            let paved = !gr.water && !matches!(self.world.surface(at), gear::Surface::Turf | gear::Surface::Rough);
            let q = &mut self.rng;
            // the outflow: fastest just outside the tips, a little lift off the surface at its rolling front
            let speed = (1.3 * vi * wash) as f32 * q.range(0.6, 1.1);
            let (o, up) = (out.as_vec3(), u.as_vec3());
            let vel = o * speed + up * q.range(0.2, 1.6) * wash as f32 + q.dir() * 0.6;
            let s = wash.min(1.0) as f32;
            let part = if gr.water {
                // fine spray torn off the ripples, and now and then the heavier drops
                if q.f() < 0.4 {
                    render::Particle { vel: (vel + up * 1.5).into(), life: q.range(0.5, 1.1), size0: q.range(0.06, 0.14), size1: q.range(0.15, 0.35), kind: crash::DROPS, drag: 0.8, seed: q.f(), alpha: 0.35 * s, ..Default::default() }
                } else {
                    render::Particle { vel: vel.into(), life: q.range(0.7, 1.7), size0: q.range(0.3, 0.7), size1: q.range(1.2, 2.8), kind: crash::MIST, drag: 1.1, buoy: 0.05, seed: q.f(), alpha: q.range(0.02, 0.06) * s, ..Default::default() }
                }
            } else if snowy {
                render::Particle { vel: vel.into(), life: q.range(1.5, 3.5), size0: q.range(0.5, 1.0), size1: q.range(2.5, 5.5), kind: crash::MIST, drag: 1.0, buoy: 0.08, seed: q.f(), alpha: q.range(0.07, 0.16) * s, ..Default::default() }
            } else if paved {
                // a swept runway has only a little grit to give
                if q.f() > 0.12 {
                    continue;
                }
                render::Particle { vel: vel.into(), life: q.range(0.8, 1.8), size0: q.range(0.2, 0.5), size1: q.range(1.0, 2.2), kind: crash::DUST, drag: 1.2, buoy: 0.05, seed: q.f(), alpha: q.range(0.02, 0.05) * s, ..Default::default() }
            } else if q.f() < 0.08 {
                // grass cuttings and dead leaves, bowled along
                render::Particle { vel: (vel + up * 1.0).into(), life: q.range(1.5, 3.5), size0: q.range(0.03, 0.07), size1: q.range(0.03, 0.07), kind: crash::LEAF, drag: 1.2, seed: q.f(), alpha: 0.9, ..Default::default() }
            } else {
                render::Particle { vel: vel.into(), life: q.range(0.8, 2.0), size0: q.range(0.3, 0.7), size1: q.range(1.2, 2.8), kind: crash::DUST, drag: 1.1, buoy: 0.10, seed: q.f(), alpha: q.range(0.008, 0.028) * s, ..Default::default() }
            };
            femit.push((at, part));
        }
    }
}
