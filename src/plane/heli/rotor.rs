//! The main rotor: blade element theory over the disc, with momentum-theory
//! inflow, at a game's fidelity.
//!
//! Each physics step the disc is swept at `NPSI` azimuths and `NR` radial
//! stations. At each element the air's velocity relative to the blade is
//! worked out from the hub's motion through the air, the fuselage's rotation,
//! the blade's own rotation and flapping, the induced flow (uniform, with
//! Drees' fore-aft and lateral gradients in forward flight: the transverse
//! flow effect) and the turbulence across the disc. The section's angle of
//! attack (pitch from the collective, twist and cyclic) and Mach number give
//! lift and drag from `section` (Prandtl-Glauert, Mach-dependent stall,
//! drag divergence, reverse flow on the retreating blade's root). Summed over
//! the blades: the rotor's force on the hub, its torque, and the flapping
//! moment at each azimuth.
//!
//! Flapping is solved in multi-blade coordinates (coning β0, longitudinal
//! β1c and lateral β1s, Johnson's/Padfield's conventions, ψ from the tail in
//! the direction of rotation) as a centre-spring rotor with the hinge offset
//! or the hingeless/bearingless rotor's equivalent offset as its stiffness
//! (λβ² = 1 + 3e/2(1-e)), quasi-steady: the inertial second derivatives are
//! dropped, which leaves the tip-path plane's first-order response with its
//! time constant of about 16/γΩ, the 90° (less with stiffness) phase lag of
//! flapping to cyclic pitch, the disc's gyroscopic lag behind the shaft when
//! the fuselage pitches or rolls (and the damping that gives), and the
//! flap-back of the disc with speed. The hub moment is the spring's:
//! (N/2) Kβ times the tilt of the disc relative to the shaft.
//!
//! Induced velocity: Glauert's momentum theory, vi = vh² / sqrt(V² + (Vn + vi)²),
//! with Hayden's ground effect (fading with speed); in the vortex ring state
//! (descending at -0.25..-2 vh with little forward speed) the empirical
//! universal inflow curve (Leishman, "Principles of Helicopter
//! Aerodynamics", the fourth-order fit k1..k4) replaces it, with an extra
//! inflow in the middle of the band (an estimate, see `step`) that costs
//! the rotor thrust at a given collective and makes more collective do less;
//! thrust and moment fluctuations are added on top (see `vrs`). The inflow
//! follows its steady value with Pitt-Peters' time constant 0.849/(4 λ Ω).
//!
//! Not modelled: lead-lag dynamics (the lag angle is quasi-static, for the
//! picture), blade elasticity and torsion, dynamic stall, the rotor's
//! interference with the fuselage other than the wake on the tail and the
//! download, and the inflow's higher harmonics.

use crate::aircraft::rotorcraft::{Airfoil, MainRotor};
use glam::DVec3;
use std::f64::consts::{PI, TAU};

/// Azimuth stations round the disc and radial stations along a blade.
pub const NPSI: usize = 16;
pub const NR: usize = 8;
/// Prandtl's tip loss, as a fixed fraction of the radius past which the blade lifts nothing.
const TIP_LOSS: f64 = 0.97;

/// The empirical induced velocity in the vortex ring state, vi/vh against
/// Vn/vh (Leishman's fit to the flight and wind tunnel data, κ taken as 1 so
/// it joins momentum theory at both ends).
fn vrs_inflow(x: f64) -> f64 {
    const K: [f64; 4] = [-1.125, -1.372, -1.718, -0.655];
    1.0 + K[0] * x + K[1] * x * x + K[2] * x.powi(3) + K[3] * x.powi(4)
}

pub(super) fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A blade section's lift and drag coefficients at angle of attack `alpha`
/// (any angle: past the stall and in reverse flow it is a flat plate) and
/// Mach number `mach`.
pub fn section(af: &Airfoil, alpha: f64, mach: f64) -> (f64, f64) {
    let m = mach.clamp(0.0, 0.95);
    let pg = 1.0 / (1.0 - m.min(0.85).powi(2)).sqrt();
    let slope = af.lift_slope * pg;
    let stall = af.stall[0] + (af.stall[1] - af.stall[0]) * ((m - 0.3) / 0.45).clamp(0.0, 1.0);
    let a = (alpha + PI).rem_euclid(TAU) - PI;
    let aa = a.abs();
    // Attached: linear up to the stall, flat beyond until it lets go.
    let cl_att = slope * a.clamp(-stall, stall);
    let mdd = af.mdd - 0.5 * aa.min(0.3);
    let wave = if m > mdd { 18.0 * (m - mdd).powi(3) + 0.6 * (m - mdd).powi(2) } else { 0.0 };
    let cd_att = af.cd0 + af.cd2 * a * a + wave;
    // Stalled (and reversed): a flat plate.
    let cl_fp = 1.05 * (2.0 * a).sin();
    let cd_fp = af.cd0 + 1.9 * a.sin().powi(2);
    let w = smooth(stall, stall + 0.1, aa);
    (cl_att + (cl_fp - cl_att) * w, cd_att + (cd_fp - cd_att) * w)
}

/// One blade: where it is and how it is loaded, for the picture, the
/// instruments and the damage model (segment 4).
#[derive(Clone, Copy, Debug)]
pub struct Blade {
    /// azimuth (rad, from over the tail in the direction of rotation)
    pub azimuth: f64,
    /// flap (up +), lead-lag (lead +) and feathering pitch (rad)
    pub flap: f64,
    pub lag: f64,
    pub pitch: f64,
    /// the flap bending moment at its root (N m) and that over the limit
    /// (`Limits::blade_moment`; 1 = at the limit)
    pub load: f64,
    pub bend: f64,
    /// what is left of it: 1 whole .. 0 gone (set by the damage model; the
    /// rotor's lift scales with the blades' mean), and the share of its mass
    /// left (the flapping spring's moment on the hub)
    pub integrity: f64,
    pub mass: f64,
    /// how long it has been loaded past its limit (s, weighted by how far)
    pub over: f64,
    /// a lasting bend from damage, as it is drawn (`Plane::rotor_draw`): the
    /// tip's flap (m, up +) and lag (m, lead +), and the twist at the tip
    /// (rad, leading edge up +). Set by the damage model; 0 when sound.
    pub warp: [f64; 3],
    /// a crease where it struck something and folded without breaking: the
    /// span fraction it is at (0: none), and how far the blade outboard of it
    /// is bent up and swept back (rad). Drawn and flown (`Plane::blade_point`).
    pub kink: [f64; 3],
}

impl Blade {
    /// How far a point at span fraction `x` of a blade `radius` long is moved
    /// by its crease (m): up the shaft, toward its leading edge, out along it.
    /// (plane.wgsl `blade_bend` draws the same.)
    pub fn kinked(&self, x: f64, radius: f64) -> DVec3 {
        let [at, up, back] = self.kink;
        if at <= 0.0 {
            return DVec3::ZERO;
        }
        // (the crease is rounded over 2 % of the span either side)
        let d = x - at;
        let out = if d <= -0.02 { 0.0 } else if d >= 0.02 { d } else { (d + 0.02) * (d + 0.02) / 0.08 } * radius;
        DVec3::new(up.sin(), -back.sin() * up.cos(), up.cos() * back.cos() - 1.0) * out
    }
}

/// The main rotor's state.
#[derive(Clone, Debug)]
pub struct RotorState {
    /// blade 0's azimuth (rad, growing), the rotor speed (rad/s)
    pub azimuth: f64,
    pub omega: f64,
    /// flapping in multi-blade coordinates (rad): coning, longitudinal
    /// (+: the disc tilted forward, high over the tail), lateral (+: high on
    /// the advancing side, ψ = 90°)
    pub beta0: f64,
    pub beta1c: f64,
    pub beta1s: f64,
    /// the uniform induced velocity at the disc (m/s, down)
    pub vi: f64,
    /// thrust along the tip-path plane's normal (N), the force on the hub
    /// and the hub (mast) moment, body frame (N, N m)
    pub thrust: f64,
    pub force: DVec3,
    pub hub_moment: DVec3,
    /// the air's torque on the rotor (N m; + drives it, as in autorotation)
    /// and the power it takes (W)
    pub torque: f64,
    pub power: f64,
    /// advance ratio, inflow ratio and thrust coefficient
    pub mu: f64,
    pub lambda: f64,
    pub ct: f64,
    /// the tip-path plane's normal (body frame)
    pub tpp: DVec3,
    /// the vortex ring state's severity (0..1), ground effect (the induced
    /// velocity's factor), the share of the retreating side that is stalled
    /// (retreating blade stall), the advancing tip's Mach number
    pub vrs: f64,
    pub ge: f64,
    pub stall: f64,
    pub tip_mach: f64,
    pub blades: Vec<Blade>,
    /// the root flap moment at each azimuth station (N m), for the blades' loads
    az_load: [f64; NPSI],
    /// the vortex ring state's slow random wandering (thrust, pitch, roll)
    noise: [f64; 3],
    seed: u64,
}

/// What the rotor sees this step.
pub struct RotorIn {
    /// the hub's velocity through the air (body frame, m/s)
    pub v_hub: DVec3,
    /// how the air's velocity changes across the disc: per metre aft along
    /// the shaft plane and per metre to the right (body frame, 1/s)
    pub grad: [DVec3; 2],
    /// the fuselage's rotation (body frame, rad/s)
    pub omega_b: DVec3,
    /// gravity in the body frame (m/s², pointing down)
    pub g_body: DVec3,
    pub rho: f64,
    pub sound: f64,
    /// blade pitch: collective at 0.75 R, cosine and sine cyclic (rad)
    pub theta0: f64,
    pub theta1c: f64,
    pub theta1s: f64,
    /// the hub's height over the ground (m), if the ground is near
    pub hub_agl: Option<f64>,
}

impl RotorState {
    pub fn new(mr: &MainRotor) -> Self {
        let b = Blade { azimuth: 0.0, flap: 0.0, lag: 0.0, pitch: 0.0, load: 0.0, bend: 0.0, integrity: 1.0, mass: 1.0, over: 0.0, warp: [0.0; 3], kink: [0.0; 3] };
        RotorState {
            azimuth: 0.0,
            omega: 0.0,
            beta0: -0.02,
            beta1c: 0.0,
            beta1s: 0.0,
            vi: 0.0,
            thrust: 0.0,
            force: DVec3::ZERO,
            hub_moment: DVec3::ZERO,
            torque: 0.0,
            power: 0.0,
            mu: 0.0,
            lambda: 0.0,
            ct: 0.0,
            tpp: DVec3::Y,
            vrs: 0.0,
            ge: 1.0,
            stall: 0.0,
            tip_mach: 0.0,
            blades: vec![b; mr.blades],
            az_load: [0.0; NPSI],
            noise: [0.0; 3],
            seed: 0x9e37_79b9_7f4a_7c15,
        }
    }

    /// The shaft's axis and the in-plane axes (aft, right), body frame.
    pub fn axes(mr: &MainRotor) -> (DVec3, DVec3, DVec3) {
        let (s, c) = mr.shaft_tilt.sin_cos();
        (DVec3::new(0.0, c, -s), DVec3::new(0.0, s, c), DVec3::X)
    }

    /// The direction from the hub to azimuth `psi` in the shaft plane, and the
    /// direction a blade there moves (body frame).
    pub fn radial(mr: &MainRotor, psi: f64) -> (DVec3, DVec3) {
        let (_, a, x) = Self::axes(mr);
        let (sp, cp) = psi.sin_cos();
        let d = mr.direction;
        (a * cp + x * (d * sp), -a * sp + x * (d * cp))
    }

    /// The thrust the rotor would make in this state if the induced
    /// velocity were `vi` (for tests and trim searches: one sweep, nothing kept).
    #[allow(dead_code)]
    pub fn probe(&self, mr: &MainRotor, inp: &RotorIn, vi: f64) -> f64 {
        let mut s = self.clone();
        s.vi = vi;
        s.sweep(mr, inp).thrust
    }

    fn rand(&mut self) -> f64 {
        // xorshift: the wandering need not be good noise, only cheap and repeatable.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// One step: the inflow, the sweep over the disc, the flapping, the
    /// blades. The rotor speed itself is the drivetrain's (`HeliState`).
    pub fn step(&mut self, mr: &MainRotor, inp: &RotorIn, dt: f64) {
        let r = mr.radius;
        let area = PI * r * r;
        let omega = self.omega.max(0.0);
        let (k_ax, _, _) = Self::axes(mr);
        let n_tpp = self.tpp_normal(mr);
        let v = inp.v_hub;
        let vn = v.dot(n_tpp);
        let vip = (v - n_tpp * vn).length();
        let omr = (omega * r).max(1.0);

        // ---- the induced velocity: momentum theory, the vortex ring state, ground effect
        let t = self.thrust.max(0.0);
        let vh = (t / (2.0 * inp.rho * area)).sqrt();
        let mut vi_ss = 0.0;
        self.vrs = 0.0;
        self.ge = 1.0;
        if vh > 0.2 {
            let mut x = self.vi.max(0.3 * vh);
            for _ in 0..10 {
                let den = (vip * vip + (vn + x).powi(2)).sqrt().max(0.3 * vh);
                x = 0.5 * x + 0.5 * vh * vh / den;
            }
            let xn = vn / vh;
            // in the ring state: little forward speed and descending at a quarter to twice vh
            let low = 1.0 - smooth(0.4, 1.0, vip / vh);
            let band = smooth(0.0, -0.25, xn) * (1.0 - smooth(-1.8, -2.05, xn));
            let w = low * band;
            let emp = vh * vrs_inflow(xn.clamp(-2.0, 0.0));
            // the danger: the middle of the band, where the wake recirculates
            self.vrs = low * smooth(-0.2, -0.55, xn) * (1.0 - smooth(-1.3, -1.8, xn));
            // The fit is the mean inflow measured; flying in the ring state
            // the rotor also loses thrust to the recirculating wake and more
            // collective feeds it (the "settling with power"): an extra
            // inflow as large as the hover's at full severity (an estimate chosen
            // so the thrust at a fixed collective falls by about 40 % and
            // raising the collective buys much less; not from data).
            vi_ss = x + (emp - x) * w + 1.0 * vh * self.vrs;
            // Hayden's ground effect on the induced power, fading with speed.
            if let Some(z) = inp.hub_agl {
                let z = z.max(0.4 * r);
                let k = 1.0 / (0.9926 + 0.0379 * (2.0 * r / z).powi(2));
                let fade = 1.0 / (1.0 + (vip / vh).powi(2));
                self.ge = 1.0 - (1.0 - k.min(1.0)) * fade;
                vi_ss *= self.ge;
            }
        }
        let lam = ((vn + self.vi).abs() / omr).max(0.03);
        let tau = if omega > 1.0 { (0.849 / (4.0 * lam * omega)).clamp(0.04, 0.5) } else { 0.5 };
        self.vi += (vi_ss - self.vi) * (1.0 - (-dt / tau).exp());

        // the vortex ring state's wandering: thrust and the disc's attitude
        let e = (-dt / 0.35).exp();
        for k in 0..3 {
            let n = self.rand();
            self.noise[k] = self.noise[k] * e + (1.0 - e * e).sqrt() * n;
        }

        // ---- the sweep
        let out = self.sweep(mr, inp);
        let sev = self.vrs;
        let wander = 1.0 + 0.18 * sev * self.noise[0];
        self.force = out.force * wander;
        self.thrust = out.thrust * wander;
        self.torque = out.torque * (1.0 + 0.1 * sev * self.noise[0]);
        self.power = -self.torque * omega;
        self.mu = vip / omr;
        self.lambda = (vn + self.vi) / omr;
        self.ct = self.thrust / (inp.rho * area * omr * omr);
        self.stall = out.stall;
        self.tip_mach = out.tip_mach;
        self.az_load = out.flap_moment;

        // ---- flapping (multi-blade coordinates, quasi-steady)
        let ib = mr.i_beta();
        let kappa = mr.stiffness();
        let w0 = mr.omega();
        if omega > 0.2 * w0 {
            let g = (inp.rho * mr.airfoil.lift_slope * mr.chord * r.powi(4) / ib) / 8.0;
            let ws = omega * dt;
            let [m0, m1c, m1s] = out.harmonics;
            // the ring state rocks the disc
            let (m1c, m1s) = (m1c + 0.012 * sev * self.noise[1], m1s + 0.012 * sev * self.noise[2]);
            self.beta0 = (self.beta0 + ws * m0 / g) / (1.0 + ws * (1.0 + kappa) / g);
            // (A + ws B) β' = A β + ws m, A = [[g, 2], [-2, g]], B = [[κ, g], [-g, κ]]
            let a = [[g + ws * kappa, 2.0 + ws * g], [-2.0 - ws * g, g + ws * kappa]];
            let rhs = [g * self.beta1c + 2.0 * self.beta1s + ws * m1c, -2.0 * self.beta1c + g * self.beta1s + ws * m1s];
            let det = a[0][0] * a[1][1] - a[0][1] * a[1][0];
            self.beta1c = (rhs[0] * a[1][1] - a[0][1] * rhs[1]) / det;
            self.beta1s = (a[0][0] * rhs[1] - a[1][0] * rhs[0]) / det;
        } else {
            // turning slowly or stopped: the blades sag onto their droop stops.
            let k = (dt / 0.5).min(1.0);
            self.beta0 += (-0.03 * (1.0 - omega / (0.2 * w0)).clamp(0.0, 1.0) - self.beta0) * k;
            self.beta1c -= self.beta1c * k;
            self.beta1s -= self.beta1s * k;
        }
        let lim = 0.25;
        self.beta0 = self.beta0.clamp(-0.06, lim);
        self.beta1c = self.beta1c.clamp(-lim, lim);
        self.beta1s = self.beta1s.clamp(-lim, lim);
        self.tpp = self.tpp_normal(mr);

        // the hub moment: the flapping spring, (N/2) Kβ times the tilt.
        let kb = kappa * ib * omega * omega;
        let (_, a_ax, x_ax) = Self::axes(mr);
        // (the blades' mass left: what is gone pulls on the hub no more)
        let n_mass = self.blades.iter().map(|b| b.mass).sum::<f64>();
        self.hub_moment = (a_ax.cross(k_ax) * self.beta1c + (x_ax * mr.direction).cross(k_ax) * self.beta1s) * (0.5 * n_mass * kb);
        let nb = mr.blades.max(1) as f64;

        // ---- the blades
        self.azimuth = (self.azimuth + omega * dt).rem_euclid(TAU * 64.0);
        let q_blade = self.torque / mr.blades.max(1) as f64;
        let lag = if omega > 1.0 { q_blade / (ib * omega * omega * 0.45) } else { 0.0 };
        for (k, b) in self.blades.iter_mut().enumerate() {
            let psi = self.azimuth + TAU * k as f64 / nb;
            let (sp, cp) = psi.sin_cos();
            b.azimuth = psi.rem_euclid(TAU);
            b.flap = self.beta0 + self.beta1c * cp + self.beta1s * sp;
            b.lag = lag.clamp(-0.12, 0.12);
            b.pitch = inp.theta0 + inp.theta1c * cp + inp.theta1s * sp;
            // the moment at the root: the flexbeam bent by the flap from its precone
            let j = b.azimuth / TAU * NPSI as f64;
            let (j0, f) = (j.floor() as usize % NPSI, j.fract());
            let aero = self.az_load[j0] * (1.0 - f) + self.az_load[(j0 + 1) % NPSI] * f;
            b.load = (kb * (b.flap - 0.04)).abs().max(0.25 * aero.abs());
        }
    }

    /// The tip-path plane's normal (body frame).
    fn tpp_normal(&self, mr: &MainRotor) -> DVec3 {
        let (k, a, x) = Self::axes(mr);
        (k - a * self.beta1c - x * (mr.direction * self.beta1s)).normalize()
    }

    /// The sweep over the disc: forces, torque, flapping moments, with the
    /// induced velocity and the flapping as they stand.
    fn sweep(&self, mr: &MainRotor, inp: &RotorIn) -> Sweep {
        let r = mr.radius;
        let omega = self.omega.max(0.0);
        let s = mr.direction;
        let (k_ax, a_ax, x_ax) = Self::axes(mr);
        let n_tpp = self.tpp_normal(mr);
        let v = inp.v_hub;
        let vn = v.dot(n_tpp);
        let v_ip = v - n_tpp * vn;
        let vip = v_ip.length();
        let omr = (omega * r).max(1.0);
        let mu = vip / omr;
        let lam = (vn + self.vi) / omr;
        // Drees: the inflow grows toward the back of the disc and the retreating side.
        let chi = mu.atan2(lam.abs().max(1e-4));
        let kx = if chi.sin() > 1e-3 { ((4.0 / 3.0) * (1.0 - chi.cos() - 1.8 * mu * mu) / chi.sin()).clamp(-0.5, 1.5) } else { 0.0 };
        let ky = -2.0 * mu;
        // the azimuth the free stream leaves the disc by
        let psi_d = if vip > 0.01 { (-s * v_ip.dot(x_ax)).atan2(-v_ip.dot(a_ax)) } else { 0.0 };
        let ib = mr.i_beta();
        let ibw2 = ib * omega * omega;
        let dr = (1.0 - mr.root) / NR as f64;
        let integrity = self.blades.iter().map(|b| b.integrity).sum::<f64>() / self.blades.len().max(1) as f64;
        let nb = mr.blades as f64 * integrity;
        let mut out = Sweep::default();
        let mut moments = [0.0; NPSI];
        let mut stall_w = (0.0, 0.0);
        for (j, mom) in moments.iter_mut().enumerate() {
            let psi = TAU * j as f64 / NPSI as f64;
            let (sp, cp) = psi.sin_cos();
            let rhat = a_ax * cp + x_ax * (s * sp);
            let that = -a_ax * sp + x_ax * (s * cp);
            let beta = self.beta0 + self.beta1c * cp + self.beta1s * sp;
            let (sb, cb) = beta.sin_cos();
            let rb = rhat * cb + k_ax * sb;
            let nbv = k_ax * cb - rhat * sb;
            let theta_c = inp.theta1c * cp + inp.theta1s * sp;
            let drees = |x: f64| 1.0 + kx * x * (psi - psi_d).cos() + ky * x * (psi - psi_d).sin();
            let mut f_az = DVec3::ZERO;
            let mut q_az = 0.0;
            let mut m_az = 0.0;
            for i in 0..NR {
                let x = mr.root + (i as f64 + 0.5) * dr;
                let lo = mr.root + i as f64 * dr;
                let tip = ((TIP_LOSS - lo) / dr).clamp(0.0, 1.0);
                let p = rb * (r * x);
                let air = inp.grad[0] * p.dot(a_ax) + inp.grad[1] * p.dot(x_ax);
                let vel = v + inp.omega_b.cross(p) + (k_ax * (s * omega)).cross(p) - air;
                let u = -n_tpp * (self.vi * drees(x)) - vel;
                let ut = -u.dot(that);
                let up = u.dot(nbv);
                let w2 = ut * ut + up * up;
                if w2 < 1e-6 {
                    continue;
                }
                let wv = w2.sqrt();
                let phi = up.atan2(ut);
                let theta = inp.theta0 + mr.twist * (x - 0.75) + theta_c;
                let alpha = theta + phi;
                let mach = wv / inp.sound;
                let (cl, cd) = section(&mr.airfoil, alpha, mach);
                let q = 0.5 * inp.rho * w2 * mr.chord * r * dr;
                let (cphi, sphi) = (ut / wv, up / wv);
                let f = (nbv * cphi + that * sphi) * (q * cl * tip) + (-that * cphi + nbv * sphi) * (q * cd);
                f_az += f;
                q_az += p.cross(f).dot(k_ax * s);
                m_az += r * x * f.dot(nbv);
                // the retreating side's stall, weighted by the air's push
                if sp * 1.0 < 0.0 && ut > 0.0 {
                    let st = mr.airfoil.stall[0] + (mr.airfoil.stall[1] - mr.airfoil.stall[0]) * ((mach - 0.3) / 0.45).clamp(0.0, 1.0);
                    stall_w.0 += q * smooth(st, st + 0.06, alpha.abs());
                    stall_w.1 += q;
                }
                if sp > 0.7 && x > 0.95 {
                    out.tip_mach = out.tip_mach.max(mach);
                }
            }
            // the moment that flaps the blade: the air, gravity (it droops) and the shaft's rotation (gyroscopic)
            let m_air = m_az;
            *mom = m_air;
            let mut m = m_air + mr.blade_mass * 0.5 * r * inp.g_body.dot(nbv);
            if ibw2 > 1.0 {
                m /= ibw2;
                m += -2.0 * s * inp.omega_b.dot(rhat) / omega;
            } else {
                m = 0.0;
            }
            out.force += f_az;
            out.torque += q_az;
            out.harmonics[0] += m;
            out.harmonics[1] += 2.0 * m * cp;
            out.harmonics[2] += 2.0 * m * sp;
        }
        let k = nb / NPSI as f64;
        out.force *= k;
        out.torque *= k;
        for h in out.harmonics.iter_mut() {
            *h /= NPSI as f64;
        }
        out.thrust = out.force.dot(n_tpp);
        out.flap_moment = moments;
        out.stall = if stall_w.1 > 0.0 { stall_w.0 / stall_w.1 } else { 0.0 };
        out
    }
}

#[derive(Default)]
struct Sweep {
    force: DVec3,
    thrust: f64,
    torque: f64,
    /// m0, m1c, m1s (the flap moment over Iβ Ω²)
    harmonics: [f64; 3],
    flap_moment: [f64; NPSI],
    stall: f64,
    tip_mach: f64,
}
