//! The air's forces on a helicopter, all together: the main rotor
//! (`rotor.rs`), the anti-torque system, the fuselage (drag on three axes,
//! the download in the rotor's wash, Munk's unstable pitching and yawing
//! moments), the horizontal stabiliser with its endplates and the fin, each
//! in the air as it reaches them, the main rotor's wake included.
//!
//! The wake: a column the size of the disc going down from it at the
//! induced velocity (doubling within a radius below the disc), swept back by
//! the forward speed. At low speed it beats on the fuselage (the download)
//! and as the speed grows it sweeps aft over the stabiliser, which pitches
//! the nose up through the transition (the "pitch-up" most helicopters have
//! between about 15 and 40 kt), then passes behind and below the tail.
//!
//! The anti-torque system is worked by blade elements along one blade at a
//! single azimuth (no cyclic), with uniform inflow from momentum theory: an
//! open rotor (`TailRotor`), or a ducted fan (`Fenestron`) whose shroud adds
//! thrust (about as much as the fan in the hover, less as more air comes
//! through, ideal duct with an exit as big as the fan) for less induced power.
//! It has its own vortex ring state when the air comes back through it,
//! as it does yawing quickly toward the main rotor's torque (nose right
//! with a counter-clockwise rotor) or flying sideways toward that side: the
//! loss of tail rotor effectiveness, which Airbus Helicopters also
//! describes for the Fenestron (pedal needed to stop a yaw to the right grows
//! sharply; safety information notices on unanticipated yaw, recalled, not
//! re-read). NOTAR is flown as an unshrouded fan here (its blown boom's
//! circulation control is not modelled).

use super::rotor::{section, smooth, RotorIn, RotorState};
use crate::aircraft::rotorcraft::{AntiTorque, AntiTorqueKind, Rotorcraft, Surface};
use glam::DVec3;
use std::f64::consts::PI;

/// The anti-torque fan or rotor.
#[derive(Clone, Debug)]
pub struct TailState {
    /// thrust (N, + in the anti-torque direction), induced velocity (m/s), blade pitch (rad)
    pub thrust: f64,
    pub vi: f64,
    pub pitch: f64,
    /// the torque it takes at its own shaft (N m) and the power (W)
    pub torque: f64,
    pub power: f64,
    /// its vortex ring state's severity, and the share of its blade stalled (0..1)
    pub vrs: f64,
    pub stall: f64,
    noise: f64,
    seed: u64,
}

impl Default for TailState {
    fn default() -> Self {
        TailState { thrust: 0.0, vi: 0.0, pitch: 0.0, torque: 0.0, power: 0.0, vrs: 0.0, stall: 0.0, noise: 0.0, seed: 0x2545_f491_4f6c_dd1d }
    }
}

impl TailState {
    fn rand(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// One step: `rel` the fan's velocity through the air (body frame), `w`
    /// its speed (rad/s), `pedal` -1 full left .. 1 full right, `dir` the
    /// main rotor's direction (the anti-torque thrust is along +dir X).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, at: &AntiTorque, dir: f64, rel: DVec3, w: f64, pedal: f64, rho: f64, sound: f64, dt: f64) {
        let d = DVec3::X * dir;
        let v_ax = rel.dot(d);
        let v_ip = (rel - d * v_ax).length();
        self.pitch = at.pitch[0] + (at.pitch[1] - at.pitch[0]) * (pedal.clamp(-1.0, 1.0) + 1.0) * 0.5;
        const N: usize = 6;
        let dr = (1.0 - at.root) / N as f64;
        let ducted = at.kind == AntiTorqueKind::Fenestron;
        let pitch = self.pitch;
        // the blade elements at an induced velocity: (thrust with the shroud's, the fan's torque, how much is stalled)
        let bem = |vi: f64| {
            let (mut t_fan, mut q, mut stalled) = (0.0, 0.0, 0.0);
            for i in 0..N {
                let x = at.root + (i as f64 + 0.5) * dr;
                let re = at.radius * x;
                let ut = w * re;
                let up = -(v_ax + vi);
                let w2 = ut * ut + up * up + 0.5 * v_ip * v_ip;
                if w2 < 1e-6 {
                    continue;
                }
                let phi = up.atan2(ut);
                let alpha = pitch + phi;
                let (cl, cd) = section(&at.airfoil, alpha, w2.sqrt() / sound);
                let tip = if x > 0.95 { 0.85 } else { 1.0 };
                let qd = 0.5 * rho * w2 * at.chord * at.radius * dr;
                let (c, s) = (phi.cos(), phi.sin());
                t_fan += qd * (cl * tip * c + cd * s);
                q += -qd * (cl * tip * s - cd * c) * re;
                if alpha.abs() > at.airfoil.stall[0] {
                    stalled += 1.0;
                }
            }
            let nb = at.blades as f64;
            let shroud = if ducted { vi.abs() / (v_ax.abs() + vi.abs()).max(0.5) } else { 0.0 };
            (t_fan * nb * (1.0 + shroud), q * nb, stalled / N as f64)
        };
        // momentum: an open rotor T = 2 ρ A vi V', a duct with the exit the size of the fan T = ρ A vi V';
        // the vortex ring state's empirical inflow in between (as the main rotor's)
        let k = if ducted { 1.0 } else { 2.0 };
        let area = PI * at.radius * at.radius;
        let momentum = |total: f64| -> (f64, f64) {
            let sg = if total >= 0.0 { 1.0 } else { -1.0 };
            let vh = (total.abs() / (k * rho * area)).sqrt();
            if vh < 1e-3 {
                return (0.0, 0.0);
            }
            let va = sg * v_ax;
            let mut x = vh;
            for _ in 0..12 {
                let den = (v_ip * v_ip + (va + x).powi(2)).sqrt().max(0.3 * vh);
                x = 0.5 * x + 0.5 * vh * vh / den;
            }
            let xn = va / vh;
            let low = 1.0 - smooth(0.4, 1.0, v_ip / vh);
            let band = smooth(0.0, -0.25, xn) * (1.0 - smooth(-1.8, -2.05, xn));
            let xc = xn.clamp(-2.0, 0.0);
            let emp = vh * (1.0 - 1.125 * xc - 1.372 * xc * xc - 1.718 * xc.powi(3) - 0.655 * xc.powi(4));
            x += (emp - x) * low * band;
            (sg * x, low * smooth(-0.2, -0.55, xn) * (1.0 - smooth(-1.3, -1.8, xn)))
        };
        // The fan's inflow settles in hundredths of a second: solved for each
        // step (the induced velocity at which the blades' thrust and the
        // momentum agree; bisection, the difference rising with it).
        let (mut lo, mut hi) = (-150.0f64, 150.0f64);
        for _ in 0..34 {
            let mid = 0.5 * (lo + hi);
            if mid - momentum(bem(mid).0).0 > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let vi = 0.5 * (lo + hi);
        let (mut total, q, stalled) = bem(vi);
        self.vrs = momentum(total).1;
        // (a short lag for the picture and the sound, not the forces)
        self.vi += (vi - self.vi) * (1.0 - (-dt / 0.03).exp());
        let e = (-dt / 0.25).exp();
        let n = self.rand();
        self.noise = self.noise * e + (1.0 - e * e).sqrt() * n;
        total *= 1.0 + 0.3 * self.vrs * self.noise - 0.2 * self.vrs;
        self.thrust = total;
        self.torque = q;
        self.power = q * w;
        self.stall = stalled;
    }
}

/// The blade pitches the controls set, and the pedals.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pitches {
    pub theta0: f64,
    pub theta1c: f64,
    pub theta1s: f64,
    pub pedal: f64,
}

/// Where the helicopter is in the air.
#[derive(Clone, Copy, Debug)]
pub struct Env {
    /// the centre of gravity's velocity through the air (body frame), the body's rotation (rad/s)
    pub v: DVec3,
    pub omega: DVec3,
    /// the turbulence's extra air velocity at the hub and the tail over the
    /// CG's (body frame), and its gradient across the disc (see `RotorIn::grad`)
    pub gust_hub: DVec3,
    pub gust_tail: DVec3,
    pub grad: [DVec3; 2],
    /// gravity in the body frame (m/s²)
    pub g_body: DVec3,
    pub rho: f64,
    pub sound: f64,
    pub hub_agl: Option<f64>,
    /// the centre of gravity, body frame (its shift from the reference)
    pub cg: DVec3,
    /// what is left of the anti-torque fan (1 whole, 0 destroyed), and
    /// whether the tail boom (with the fan, the stabiliser and the fin) is there
    pub fan: f64,
    pub boom: bool,
}

/// What the air does to it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Loads {
    /// force (N) and moment about the centre of gravity (N m), body frame,
    /// without the drivetrain's torque reaction (the caller adds that)
    pub force: DVec3,
    pub moment: DVec3,
    /// the stabiliser's and fin's lift (N), for the instruments
    pub stab: f64,
    pub fin: f64,
}

/// A fixed surface's force (body frame) in the air `u` (the air's velocity
/// relative to it, body frame): normal `n`, chord pointing forward `f`.
fn surface(s: &Surface, n: DVec3, f: DVec3, u: DVec3, rho: f64) -> DVec3 {
    let un = u.dot(n);
    let uf = u.dot(f);
    let up = f * uf + n * un;
    let v2 = up.length_squared();
    if v2 < 0.01 {
        return DVec3::ZERO;
    }
    let a = un.atan2(-uf);
    let aa = a.abs();
    let cl_att = s.cl0 + s.lift_slope * a.clamp(-s.stall, s.stall);
    let cl_fp = 1.0 * (2.0 * a).sin();
    let w = smooth(s.stall, s.stall + 0.12, aa);
    let cl = cl_att + (cl_fp - cl_att) * w;
    let cd = 0.012 + 0.05 * a * a * (1.0 - w) + (1.2 * a.sin().powi(2)) * w;
    let q = 0.5 * rho * v2 * s.area;
    let lift = n * a.cos() + f * a.sin();
    lift * (q * cl) + up.normalize() * (q * cd)
}

/// The main rotor's wake: the air's velocity (body frame) it makes at body
/// point `p` (relative to the CG).
pub fn wake_at(rc: &Rotorcraft, rotor: &RotorState, hub: DVec3, v_hub: DVec3, p: DVec3) -> DVec3 {
    let r = rc.main.radius;
    let n = rotor.tpp;
    let h = (hub - p).dot(n);
    if h < -0.2 || rotor.vi <= 0.05 {
        return DVec3::ZERO;
    }
    let vn = v_hub.dot(n);
    let v_ip = v_hub - n * vn;
    // the wake goes down at the inflow (more below), and the free stream carries it back
    let down = (rotor.vi + (-vn).max(0.0) * 0.0 + vn.max(0.0)).max(0.5) + rotor.vi * smooth(0.0, r, h);
    let drift = -v_ip * (h.max(0.0) / down);
    let off = (p - hub) - n * (p - hub).dot(n) - drift;
    let inside = 1.0 - smooth(0.85 * r, 1.15 * r, off.length());
    -n * (rotor.vi * (1.0 + smooth(0.0, r, h)) * inside)
}

/// The air's forces and moments, advancing the rotor's and fan's own state by `dt`.
pub fn air_loads(rc: &Rotorcraft, rotor: &mut RotorState, tail: &mut TailState, ctl: &Pitches, env: &Env, dt: f64) -> Loads {
    let mr = &rc.main;
    let s = mr.direction;
    let rel = |p: DVec3| p - env.cg;
    let r_hub = rel(mr.hub);
    let v_hub = env.v + env.omega.cross(r_hub) - env.gust_hub;
    rotor.step(
        mr,
        &RotorIn { v_hub, grad: env.grad, omega_b: env.omega, g_body: env.g_body, rho: env.rho, sound: env.sound, theta0: ctl.theta0, theta1c: ctl.theta1c, theta1s: ctl.theta1s, hub_agl: env.hub_agl },
        dt,
    );
    let mut out = Loads { force: rotor.force, moment: r_hub.cross(rotor.force) + rotor.hub_moment, ..Default::default() };
    let wake = |p: DVec3| wake_at(rc, rotor, r_hub, v_hub, p);

    // the anti-torque system
    let at = &rc.anti;
    let r_t = rel(at.at);
    let v_t = env.v + env.omega.cross(r_t) - env.gust_tail - wake(r_t);
    let w_t = rotor.omega * at.gearing;
    tail.step(at, s, v_t, w_t, ctl.pedal, env.rho, env.sound, dt);
    if env.fan < 1.0 {
        // (a damaged fan pushes less; destroyed, nothing, and absorbs nothing)
        let k = env.fan.clamp(0.0, 1.0) * env.boom as u8 as f64;
        tail.thrust *= k;
        tail.power *= k;
    }
    let f_t = DVec3::X * (s * tail.thrust);
    out.force += f_t;
    out.moment += r_t.cross(f_t);

    // the fuselage
    let af = &rc.airframe;
    let r_f = rel(DVec3::new(0.0, 0.25, 0.0));
    let u = -(env.v + env.omega.cross(r_f) - wake(r_f));
    let um = u.length();
    let f_f = DVec3::new(af.drag[1] * u.x, af.drag[2] * u.y, af.drag[0] * u.z) * (0.5 * env.rho * um);
    out.force += f_f;
    out.moment += r_f.cross(f_f);
    if um > 2.0 {
        let q = 0.5 * env.rho * um * um * af.volume * 0.6;
        // (the air from below: nose up; from the right: nose left. Both unstable.)
        let alpha = u.y.atan2(u.z.abs().max(1e-3) * u.z.signum());
        let beta = (-u.x).atan2(u.z.abs().max(1e-3) * u.z.signum());
        out.moment.x += q * (2.0 * alpha).sin() * smooth(0.0, 0.3, u.z / um);
        out.moment.y += q * (2.0 * beta).sin() * smooth(0.0, 0.3, u.z / um);
    }
    // rotational damping of the long tail boom swinging through the air
    out.moment.y -= 0.5 * env.rho * um.max(5.0) * env.omega.y * if env.boom { 6.0 } else { 1.0 };
    if !env.boom {
        return out;
    }

    // the stabiliser, its endplates and the fin
    let fwd = DVec3::NEG_Z;
    for (sf, n, k) in [(&af.stab, DVec3::Y, 0), (&af.endplates, DVec3::X, 1), (&af.fin, DVec3::X * s, 2)] {
        let r = rel(sf.at);
        let u = -(env.v + env.omega.cross(r) - env.gust_tail - wake(r));
        let f = surface(sf, n, fwd, u, env.rho);
        out.force += f;
        out.moment += r.cross(f);
        match k {
            0 => out.stab = f.dot(n),
            2 => out.fin = f.dot(n),
            _ => {}
        }
    }
    out
}
