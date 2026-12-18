//! The trimmed state: the collective, cyclic, pedals, pitch and bank that
//! hold a helicopter steady at a speed and climb rate, found by Newton's
//! method on the full model (`loads::air_loads`): forces and moments all
//! zero with the rotor at 100 %. For air starts, for the autopilot's
//! references and for the checks (`--fly-check`, the tests): the power it
//! returns is the power required.

use super::loads::{self, Env, Pitches, TailState};
use super::rotor::RotorState;
use crate::aircraft::rotorcraft::Rotorcraft;
use glam::{DQuat, DVec3};

/// A trimmed state.
#[derive(Clone, Copy, Debug)]
pub struct Trim {
    /// the collective lever (0..1) and the cyclic and pedals (stick units, as `Plane::stick`)
    pub lever: f64,
    pub stick: DVec3,
    /// pitch (+ nose up) and bank (+ right) (rad)
    pub pitch: f64,
    pub roll: f64,
    /// the power the engines give (W, all together), the main rotor's and the anti-torque's share
    pub power: f64,
    pub p_main: f64,
    pub p_tail: f64,
    /// the main rotor's thrust (N) and the worst residual left (N or N m)
    #[allow(dead_code)] // (for tests and debugging)
    pub thrust: f64,
    #[allow(dead_code)]
    pub residual: f64,
}

/// Where the trim is sought.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    pub mass: f64,
    /// the centre of gravity (body frame, from the reference)
    pub cg: DVec3,
    /// true airspeed (m/s) forward and climb rate (m/s, + up)
    pub speed: f64,
    pub climb: f64,
    pub rho: f64,
    pub sound: f64,
    /// the hub's height over flat ground (m), if near
    pub hub_agl: Option<f64>,
    /// the rotor speed (fraction of 100 %)
    pub nr: f64,
}

/// What the model gives at a set of controls and attitude, after letting the
/// rotor's own states settle: residual forces (N) and moments (N m) and the loads.
fn evaluate(rc: &Rotorcraft, cs: &Case, x: &[f64; 6], rotor: &mut RotorState, tail: &mut TailState, settle: usize) -> ([f64; 6], loads::Loads) {
    let [lever, sx, sy, sz, pitch, roll] = *x;
    let q = DQuat::from_rotation_x(pitch) * DQuat::from_rotation_z(-roll);
    let inv = q.inverse();
    let v_level = DVec3::new(0.0, cs.climb, -cs.speed);
    let env = Env {
        v: inv * v_level,
        omega: DVec3::ZERO,
        gust_hub: DVec3::ZERO,
        gust_tail: DVec3::ZERO,
        grad: [DVec3::ZERO; 2],
        g_body: inv * DVec3::new(0.0, -9.81, 0.0),
        rho: cs.rho,
        sound: cs.sound,
        hub_agl: cs.hub_agl,
        cg: cs.cg,
        fan: 1.0,
        boom: true,
    };
    let ctl = super::pitches(rc, lever, DVec3::new(sx, sy, sz));
    rotor.omega = rc.main.omega() * cs.nr;
    let mut ld = loads::Loads::default();
    for _ in 0..settle {
        ld = loads::air_loads(rc, rotor, tail, &ctl, &env, 0.03);
    }
    let (k, _, _) = RotorState::axes(&rc.main);
    // the shaft's torque balances the rotor's at a steady speed; the fuselage takes it the other way
    let m = ld.moment + k * (rc.main.direction * rotor.torque);
    let f = ld.force + env.g_body * cs.mass;
    ([f.x, f.y, f.z, m.x, m.y, m.z], ld)
}

/// The engines' power that drives the rotors (W, all together).
pub fn engine_power(rc: &Rotorcraft, p_main: f64, p_tail: f64, nr: f64) -> f64 {
    (p_main + p_tail + rc.xmsn.loss[1] * nr * nr) / (1.0 - rc.xmsn.loss[0])
}

/// The trim at this case, if the model can hold it within the controls' travel.
/// Fast flight is reached by steps from slower trims (each the next one's start).
pub fn solve(rc: &Rotorcraft, cs: &Case) -> Option<Trim> {
    let mut x = [0.45, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut v = 0.0;
    while v + 15.0 < cs.speed.abs() {
        v += 15.0;
        if let Some((xs, _)) = newton(rc, &Case { speed: v * cs.speed.signum(), ..*cs }, x) {
            x = xs;
        }
    }
    let (x, t) = newton(rc, cs, x)?;
    let inside = (0.0..=1.0).contains(&x[0]) && x[1..4].iter().all(|v| v.abs() <= 1.0);
    inside.then_some(t)
}

/// Newton's method from `x0` (lever, stick x, y, z, pitch, roll), with a
/// step that is cut back until the residuals fall.
fn newton(rc: &Rotorcraft, cs: &Case, x0: [f64; 6]) -> Option<([f64; 6], Trim)> {
    let mut x = x0;
    let mut rotor = RotorState::new(&rc.main);
    let mut tail = TailState::default();
    let scale = [cs.mass * 9.81, cs.mass * 9.81, cs.mass * 9.81, 3.0e4, 3.0e4, 3.0e4];
    let size = |r: &[f64; 6]| r.iter().zip(scale).map(|(r, s)| (r / s).abs()).fold(0.0, f64::max);
    let debug = std::env::var_os("HELI_TRIM_DEBUG").is_some();
    let (mut r0, _) = evaluate(rc, cs, &x, &mut rotor, &mut tail, 60);
    for it in 0..30 {
        let norm = size(&r0);
        if !norm.is_finite() {
            return None;
        }
        if debug {
            eprintln!("it {it}: x {:?} r {:?} norm {norm:.4} T {:.0} P {:.0}", x.map(|v| (v * 1000.0).round() / 1000.0), r0.map(|v| v.round()), rotor.thrust, rotor.power);
        }
        if norm < 2e-4 {
            break;
        }
        // the Jacobian by finite differences (each from the settled state)
        let mut jac = [[0.0; 6]; 6];
        let h = [0.004, 0.004, 0.004, 0.004, 0.002, 0.002];
        for j in 0..6 {
            let mut xp = x;
            xp[j] += h[j];
            let (mut rs, mut ts) = (rotor.clone(), tail.clone());
            let (rp, _) = evaluate(rc, cs, &xp, &mut rs, &mut ts, 12);
            for i in 0..6 {
                jac[i][j] = (rp[i] - r0[i]) / h[j] / scale[i];
            }
        }
        let b: [f64; 6] = std::array::from_fn(|i| -r0[i] / scale[i]);
        let Some(dx) = gauss(jac, b) else { break };
        // held to sensible amounts, then cut back until it helps
        let lim = [0.15, 0.3, 0.3, 0.3, 0.08, 0.08];
        let k = (0..6).map(|j| dx[j].abs() / lim[j]).fold(1.0, f64::max);
        let mut taken = false;
        for a in [1.0, 0.5, 0.25, 0.1] {
            let xn: [f64; 6] = std::array::from_fn(|j| x[j] + a * dx[j] / k);
            let (mut rs, mut ts) = (rotor.clone(), tail.clone());
            let (rn, _) = evaluate(rc, cs, &xn, &mut rs, &mut ts, 25);
            if size(&rn) < norm || a == 0.1 {
                (x, r0, rotor, tail) = (xn, rn, rs, ts);
                taken = true;
                break;
            }
        }
        if !taken {
            break;
        }
    }
    let (r, _) = evaluate(rc, cs, &x, &mut rotor, &mut tail, 40);
    if size(&r) > 5e-3 {
        return None;
    }
    let residual = r.iter().map(|v| v.abs()).fold(0.0, f64::max);
    let (p_main, p_tail) = (rotor.power, tail.power);
    Some((x, Trim { lever: x[0], stick: DVec3::new(x[1], x[2], x[3]), pitch: x[4], roll: x[5], power: engine_power(rc, p_main, p_tail, cs.nr), p_main, p_tail, thrust: rotor.thrust, residual }))
}

/// Solves a x = b by Gaussian elimination with partial pivoting.
fn gauss(mut a: [[f64; 6]; 6], mut b: [f64; 6]) -> Option<[f64; 6]> {
    for c in 0..6 {
        let p = (c..6).max_by(|i, j| a[*i][c].abs().total_cmp(&a[*j][c].abs()))?;
        if a[p][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..6 {
            let f = a[r][c] / a[c][c];
            for k in c..6 {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = [0.0; 6];
    for r in (0..6).rev() {
        let s: f64 = (r + 1..6).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

impl Pitches {
    /// (for the instruments) the collective pitch in degrees
    #[allow(dead_code)] // (the cockpit's displays, segment 3)
    pub fn collective_deg(&self) -> f64 {
        self.theta0.to_degrees()
    }
}
