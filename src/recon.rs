//! Flying a reconstruction of a real accident: how the game sets a record
//! up (`plan`), and what it keeps of the flight for the debrief (`Flight`).
//!
//! Only the record goes in, and the plan says, line by line, which of the
//! settings came from it and which are the game's defaults because the
//! record had nothing (`Line`, `Src`). The weather is one observation
//! (usually from a station some miles away) spread over the whole sky; the
//! start is chosen by a fixed rule, stated on the briefing:
//! * takeoff or initial climb (or still on the ground): on the runway of the
//!   recorded airport, the recorded runway if it is on the map, else the one
//!   into the wind;
//! * approach or landing: on a 3° final to that airport;
//! * anything else, or no airport the game knows: in the air, 10 km (about
//!   three minutes) short of the accident site on the line from the nearest
//!   airport, heading for the site, 1,500 ft above the ground (lower under a
//!   lower ceiling, never under 700 ft).
//!
//! The aircraft is the game's of the record's family, or the nearest of its
//! light singles for a similar one (`accidents::stand_in`).
//!
//! Hand-written lessons (decision gates, a better start for a particular
//! case) are not written yet; `Scenario` is the place for them: `plan`
//! consults `scenario(ntsb)` and takes its start when it has one.
use crate::accidents::{Db, Fly, Phase, Pos, Rec};
use crate::{airports, cases, flightlog, geo, ground_elev, t, Game, Mode};

/// Where a line of the briefing comes from.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Src {
    /// the NTSB record
    Record,
    /// the game's default, because the record has nothing
    Default,
    /// the game's choice (the start rule, a limit of the simulation)
    Game,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// which line ("time", "clouds", …), and its name on the briefing
    pub id: &'static str,
    pub what: &'static str,
    pub value: String,
    pub src: Src,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// on the runway of an airport (index into `airports::Db`), lined up
    Runway { apt: u32, runway: Option<String> },
    /// on a 3° final to it
    Approach { apt: u32, runway: Option<String> },
    /// in the air: where (degrees), height above the ground (m), heading (radians)
    Air { lat: f64, lon: f64, agl: f64, heading: f64 },
}

/// The weather the game sets.
#[derive(Clone, Debug, PartialEq)]
pub struct Wx {
    pub clouds: f32,
    /// cloud base above the ground (m): added to the ground's height at the site
    pub base_agl: f32,
    pub depth: f32,
    pub haze: f32,
    /// m/s, and the direction it blows from (deg)
    pub wind: f64,
    pub wind_from: f64,
    pub gusts: f64,
    pub storms: f32,
    pub alto: f32,
}

/// A hand-written lesson for one case. None are written yet: this is where
/// one goes (its own start, the decision gates along the way, notes for
/// the briefing), and `plan` takes it into account.
pub struct Scenario {
    pub ntsb: &'static str,
    pub start: Option<Start>,
    pub notes: &'static [&'static str],
}

pub const SCENARIOS: &[Scenario] = &[];

pub fn scenario(ntsb: &str) -> Option<&'static Scenario> {
    SCENARIOS.iter().find(|s| s.ntsb == ntsb)
}

pub struct Plan {
    pub idx: u32,
    /// the accident site (degrees)
    pub site: (f64, f64),
    pub utc: f64,
    pub doy: f64,
    pub moon_age: f64,
    pub wx: Wx,
    pub start: Start,
    /// the game's aircraft it is flown in (`aircraft::by_key`)
    pub aircraft: &'static str,
    pub lines: Vec<Line>,
    /// what the reconstruction cannot be faithful about
    pub caveats: Vec<String>,
}

/// The thickest haze the reconstruction sets: visibility about 1.5 km (the
/// weather panel itself goes to 40, about 11 km).
pub const MAX_HAZE: f32 = 300.0;
const FT: f64 = 0.3048;

/// Haze for a visibility (km), the inverse of `Weather::visibility_km`.
pub fn haze_for(vis_km: f64) -> f32 {
    (((3.912 / (vis_km * 1000.0) - 13.558e-6) / 8.396e-6) as f32).clamp(0.2, MAX_HAZE)
}

/// Days since a new moon on a date (Meeus's mean new moon of 2000-01-06
/// 18:14 UTC, and the mean synodic month).
pub fn moon_age(date: u32, utc: f64) -> f64 {
    let (y, m, d) = ((date / 10000) as i64, (date / 100 % 100) as i64, (date % 100) as i64);
    // days from the civil date (Howard Hinnant's days_from_civil)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = (era * 146_097 + doe - 719_468) as f64 + utc / 24.0;
    let j2000_new = 10_962.0 + (18.0 + 14.0 / 60.0) / 24.0; // 2000-01-06 18:14 UTC, days since 1970
    (days - j2000_new).rem_euclid(29.530588)
}

/// "in the en route phase", or "in an unrecorded phase".
fn in_phase(p: Phase) -> String {
    match p {
        Phase::Unknown => t!("recon.in_unrecorded_phase").to_string(),
        p => t!("recon.in_phase", phase = p.name().to_lowercase()),
    }
}

pub fn plan(idx: u32, r: &Rec) -> Plan {
    let mut lines = Vec::new();
    let mut caveats = Vec::new();
    let mut line = |id: &'static str, what: &'static str, value: String, src: Src| lines.push(Line { id, what, value, src });
    let site = (r.lat, r.lon);
    // ---- date and time
    let doy = r.day_of_year();
    line("date", t!("recon.l.date"), t!("recon.date", date = r.date_str()), Src::Record);
    let utc = match r.utc_hours() {
        Some(h) => {
            line("time", t!("recon.l.time"), t!("recon.time", time = r.time_str(), local = crate::menu::hhmm(h + r.lon / 15.0)), Src::Record);
            h
        }
        None => {
            // Midday where it happened, or night if the record says night.
            let local = if r.night() { 22.0 } else { 12.0 };
            line("time", t!("recon.l.time"), t!("recon.time_default", local = crate::menu::hhmm(local), why = if r.night() { t!("recon.night_as_recorded") } else { t!("recon.midday") }), Src::Default);
            (local - r.lon / 15.0).rem_euclid(24.0)
        }
    };
    let moon = moon_age(r.date, utc);
    // ---- the weather
    let mut wx = Wx { clouds: 0.3, base_agl: 1500.0, depth: 3000.0, haze: 1.0, wind: 2.0, wind_from: 248.0, gusts: 0.1, storms: 0.0, alto: 0.15 };
    let cover = |c: &str| -> Option<(f32, &'static str)> {
        Some(match c {
            "OVC" => (0.97, t!("recon.cover.ovc")),
            "BKN" => (0.75, t!("recon.cover.bkn")),
            "VV" | "OBSC" => (1.0, t!("recon.cover.obsc")),
            "OVCT" => (0.8, t!("recon.cover.ovct")),
            "BKNT" => (0.6, t!("recon.cover.bknt")),
            "SCAT" => (0.4, t!("recon.cover.scat")),
            "FEW" => (0.2, t!("recon.cover.few")),
            "POBS" => (0.5, t!("recon.cover.pobs")),
            _ => return None,
        })
    };
    let clouds = t!("recon.l.clouds");
    match (r.ceil_ft, cover(r.ceil_cond), r.sky_ft, cover(r.sky_cond)) {
        (Some(h), c, _, _) => {
            let (amt, word) = c.unwrap_or((0.85, t!("recon.cover.ceiling")));
            (wx.clouds, wx.base_agl, wx.depth) = (amt, (h as f64 * FT) as f32, 1800.0);
            line("clouds", clouds, t!("recon.clouds_ceiling", cover = word, ft = format!("{h:.0}")), Src::Record);
        }
        (None, _, Some(h), Some((amt, word))) => {
            (wx.clouds, wx.base_agl) = (amt, (h as f64 * FT) as f32);
            line("clouds", clouds, t!("recon.clouds_no_ceiling", cover = word, ft = format!("{h:.0}")), Src::Record);
        }
        (None, _, _, _) if r.sky_cond == "CLER" => {
            wx.clouds = 0.03;
            line("clouds", clouds, t!("recon.clouds_clear").to_string(), Src::Record);
        }
        _ if r.imc() => {
            (wx.clouds, wx.base_agl, wx.depth) = (0.97, (800.0 * FT) as f32, 1800.0);
            line("clouds", clouds, t!("recon.clouds_imc").to_string(), Src::Default);
        }
        (None, _, None, Some((amt, word))) => {
            wx.clouds = amt;
            line("clouds", clouds, t!("recon.clouds_no_height", cover = word), Src::Default);
        }
        _ if r.ceil_cond == "NONE" => line("clouds", clouds, t!("recon.clouds_none_other").to_string(), Src::Default),
        _ => line("clouds", clouds, t!("recon.clouds_not_recorded").to_string(), Src::Default),
    }
    let visibility = t!("recon.l.visibility");
    match r.vis_sm {
        Some(v) if v >= 10.0 => {
            wx.haze = 1.0;
            line("visibility", visibility, t!("recon.vis_clear", v = format!("{v:.0}")), Src::Record);
        }
        Some(v) => {
            let km = v as f64 * 1.609;
            wx.haze = haze_for(km);
            let shown = 3.912 / (13.558e-6 + 8.396e-6 * wx.haze as f64) / 1000.0;
            if shown > km * 1.2 {
                line("visibility", visibility, t!("recon.vis_limit", v = v, km = format!("{shown:.1}"), sm = format!("{:.1}", shown / 1.609)), Src::Record);
                caveats.push(t!("recon.caveat.vis", v = v, sm = format!("{:.1}", shown / 1.609)));
            } else {
                line("visibility", visibility, t!("recon.vis_sm", v = v), Src::Record);
            }
        }
        None if r.imc() => {
            wx.haze = haze_for(4.8);
            line("visibility", visibility, t!("recon.vis_imc").to_string(), Src::Default);
        }
        None => line("visibility", visibility, t!("recon.vis_not_recorded").to_string(), Src::Default),
    }
    let var = r.wind_dir == "VRB";
    let wind = t!("recon.l.wind");
    match (r.wind_kt, r.wind_dir.parse::<f64>().ok().filter(|d| *d > 0.0 && *d <= 360.0)) {
        (Some(k), _) if k == 0.0 => {
            (wx.wind, wx.gusts) = (0.0, 0.0);
            line("wind", wind, t!("recon.wind_calm").to_string(), Src::Record);
        }
        (Some(k), Some(d)) => {
            (wx.wind, wx.wind_from) = (k as f64 / 1.94384, d);
            line("wind", wind, t!("recon.wind", dir = format!("{d:03.0}"), kt = format!("{k:.0}")), Src::Record);
        }
        (Some(k), None) => {
            wx.wind = k as f64 / 1.94384;
            line("wind", wind, t!("recon.wind_no_dir", kt = format!("{k:.0}"), why = if var { t!("recon.variable") } else { t!("recon.dir_not_recorded") }), if var { Src::Record } else { Src::Default });
        }
        _ => line("wind", wind, t!("recon.wind_not_recorded").to_string(), Src::Default),
    }
    match r.gust_kt {
        Some(g) => {
            // The game's gusts swing about ±2.5 sigma; sigma grows with the wind.
            let spread = ((g as f64 - r.wind_kt.unwrap_or(0.0) as f64) / 1.94384).max(0.0);
            wx.gusts = (spread / 2.5 / (1.0 + 0.35 * wx.wind)).clamp(0.1, 1.0);
            line("gusts", t!("recon.l.gusts"), t!("recon.gusts", kt = format!("{g:.0}")), Src::Record);
        }
        None => line("gusts", t!("recon.l.gusts"), t!("recon.gusts_none").to_string(), Src::Default),
    }
    line("storms", t!("recon.l.storms"), t!("recon.storms").to_string(), Src::Game);
    line("air", t!("recon.l.air"), t!("recon.air").to_string(), Src::Game);
    line("source", t!("recon.l.source"), if r.wx_station.is_empty() { t!("recon.source_none").to_string() } else { t!("recon.source", station = r.wx_station, dist = r.wx_dist.map(|d| t!("recon.source_dist", nm = format!("{d:.0}"))).unwrap_or_default()) }, Src::Game);
    // ---- the aircraft
    let aircraft = crate::accidents::stand_in(r.make, r.model, r.weight);
    let plane = crate::aircraft::by_key(aircraft).map_or(aircraft, |s| s.name);
    line("aircraft", t!("recon.l.aircraft"), if r.fly == Fly::InType { t!("recon.aircraft_in_type", plane = plane) } else { t!("recon.aircraft_similar", plane = plane) }, Src::Game);
    // ---- the start
    let db = airports::Db::get();
    let apt = (!r.apt.is_empty()).then(|| db.find(r.apt)).flatten();
    let runway = (!r.runway.is_empty()).then(|| r.runway.to_string());
    let departing = matches!(r.phase, Phase::Takeoff | Phase::Climb | Phase::Taxi | Phase::Standing);
    let arriving = matches!(r.phase, Phase::Approach | Phase::Landing);
    let rwy_note = runway.as_ref().map(|w| t!("recon.rwy_recorded", rwy = w)).unwrap_or_else(|| t!("recon.rwy_into_wind").to_string());
    let mut start = None;
    let mut start_note = String::new();
    if let Some(a) = apt.filter(|_| departing || arriving) {
        let ap = &db.apts[a as usize];
        if departing {
            start_note = t!("recon.start_runway", code = ap.code(), name = ap.name, rec = r.apt_rec, phase = r.phase.name().to_lowercase(), rwy = rwy_note);
            start = Some(Start::Runway { apt: a, runway });
        } else {
            start_note = t!("recon.start_final", code = ap.code(), name = ap.name, phase = r.phase.name().to_lowercase(), rwy = rwy_note);
            start = Some(Start::Approach { apt: a, runway });
        }
    }
    let start = match (scenario(r.ntsb).and_then(|s| s.start.clone()), start) {
        (Some(s), _) => {
            start_note = t!("recon.start_lesson").to_string();
            s
        }
        (None, Some(s)) => s,
        (None, None) => {
            // Ten kilometres short of the site, on the line from the nearest airport.
            let near = db.near(r.lat, r.lon, 80_000.0).into_iter().find(|(i, d)| *d > 3_000.0 && db.apts[*i as usize].any_paved());
            let p = geo::lla_to_pos(r.lat.to_radians(), r.lon.to_radians(), 0.0);
            let (e, n, _) = geo::enu(p);
            let (brg, from) = match near {
                Some((i, _)) => {
                    let a = &db.apts[i as usize];
                    let to = geo::lla_to_pos(a.lat.to_radians(), a.lon.to_radians(), 0.0) - p;
                    (to.dot(e).atan2(to.dot(n)), t!("recon.from_airport", code = a.code(), name = a.name))
                }
                None => (std::f64::consts::PI, t!("recon.from_south").to_string()),
            };
            let d = 10_000.0;
            let q = p + (e * brg.sin() + n * brg.cos()) * d;
            let (la, lo, _) = geo::pos_to_lla(q);
            let mut agl = 1500.0 * FT;
            if wx.clouds > 0.6 && (wx.base_agl as f64) < agl + 300.0 * FT {
                agl = (wx.base_agl as f64 - 300.0 * FT).max(700.0 * FT);
            }
            let why = if apt.is_none() && (departing || arriving) { t!("recon.why_no_airport").to_string() } else { t!("recon.why_phase", phase = in_phase(r.phase)) };
            start_note = t!("recon.start_air", from = from, ft = format!("{:.0}", agl / FT), why = why);
            Start::Air { lat: la.to_degrees(), lon: lo.to_degrees(), agl, heading: (brg + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) }
        }
    };
    line("start", t!("recon.l.start"), start_note, Src::Game);
    // ---- what cannot be faithful
    match r.fly {
        Fly::InType => caveats.push(t!("recon.caveat.in_type", ac = r.aircraft(), plane = plane)),
        _ => caveats.push(t!("recon.caveat.similar", ac = r.aircraft(), plane = plane)),
    }
    match r.pos {
        Pos::Airport => caveats.push(t!("recon.caveat.site_airport").to_string()),
        Pos::City => caveats.push(t!("recon.caveat.site_city").to_string()),
        _ => {}
    }
    caveats.push(t!("recon.caveat.weather").to_string());
    caveats.push(t!("recon.caveat.start").to_string());
    if r.n_aircraft > 1 {
        caveats.push(t!("recon.caveat.others", n = r.n_aircraft));
    }
    Plan { idx, site, utc, doy, moon_age: moon, wx, start, aircraft, lines, caveats }
}

/// How a reconstruction flight ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// landed, where (airport identifier, or empty off one)
    Landed(String),
    Crashed,
    /// came to rest broken, without the crash
    Wrecked,
    /// the pilot ended it in flight (or on the ground)
    Ended,
}

impl Outcome {
    pub fn text(&self) -> String {
        match self {
            Outcome::Landed(a) if a.is_empty() => t!("recon.out.landed_off").to_string(),
            Outcome::Landed(a) => t!("recon.out.landed_at", apt = a),
            Outcome::Crashed => t!("recon.out.crashed").to_string(),
            Outcome::Wrecked => t!("recon.out.wrecked").to_string(),
            Outcome::Ended => t!("recon.out.ended").to_string(),
        }
    }
}

/// A reconstruction being flown, for the site marker and the debrief.
pub struct Flight {
    pub plan: Plan,
    /// seconds flown since the start
    pub t: f64,
    /// closest the aircraft came to the site, over the ground (m)
    pub closest: f64,
    /// how it ended, the landing (if it landed), and when the debrief went up (`Game::real`)
    pub outcome: Option<Outcome>,
    pub landing: Option<crate::flightlog::Landing>,
    pub shown: Option<f64>,
    /// the ground's height at the site (m), once known
    pub site_h: f64,
}

impl Flight {
    pub fn new(plan: Plan, site_h: f64) -> Flight {
        Flight { plan, t: 0.0, closest: f64::INFINITY, outcome: None, landing: None, shown: None, site_h }
    }

    /// The aircraft is at `pos`: note how close it came to the site.
    pub fn track(&mut self, pos: glam::DVec3, dt: f64) {
        self.t += dt;
        let (la, lo) = self.plan.site;
        let site = geo::lla_to_pos(la.to_radians(), lo.to_radians(), 0.0);
        let d = (pos.normalize() * geo::R - site).length();
        self.closest = self.closest.min(d);
    }

    /// End the flight (the first ending counts).
    pub fn end(&mut self, o: Outcome) {
        if self.outcome.is_none() {
            self.outcome = Some(o);
        }
    }

    /// Still being flown: the site is marked, and how it ends is watched.
    pub fn live(&self) -> bool {
        self.outcome.is_none()
    }

    /// The debrief is up.
    pub fn debrief_up(&self) -> bool {
        self.shown.is_some()
    }
}

// ---------------------------------------------------------------- in the game

/// What the game keeps of the reconstructions.
#[derive(Default)]
pub struct State {
    /// the one being flown, or just ended with its debrief up
    pub flight: Option<Flight>,
    /// one being prepared: its plan, with the ground's height at the site and under an airborne start
    pub rx: Option<std::sync::mpsc::Receiver<(Plan, f64, f64)>>,
    /// one asked for on the command line (--case), flown once the game is up
    pub pending: Option<u32>,
    /// end the flight at this time (`Game::real`, --end-case-at), for scripted runs
    pub end_at: Option<f64>,
    /// the player's live weather and real-time clock, given back afterwards
    pub kept: Option<(bool, bool)>,
}

impl Game {
    /// A reconstruction is being flown (not yet over).
    pub(crate) fn recon_live(&self) -> bool {
        self.recon.flight.as_ref().is_some_and(|f| f.live())
    }

    /// Fly the reconstruction of a record: the ground's height at the site
    /// (and at an airborne start) is looked up in the background, then the
    /// aircraft, the weather, the date and time are set from the plan and
    /// the aircraft appears where the plan starts it (`case_ready`).
    pub(crate) fn fly_case(&mut self, i: u32) {
        let r = &Db::get().recs[i as usize];
        if !r.has_pos() || r.fly == Fly::ReadOnly {
            return;
        }
        let p = plan(i, r);
        self.cases.brief = None;
        self.recon.flight = None;
        self.set_pause_menu(false);
        self.info_open = false;
        self.status = t!("recon.preparing", ntsb = r.ntsb);
        self.status_until = self.real + 60.0;
        if self.mode == Mode::Menu {
            self.menu.look_at(r.lat, r.lon, 30_000.0);
            self.menu.starting = true;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let src = self.src.clone();
        std::thread::spawn(move || {
            let site_h = ground_elev(&src, p.site.0, p.site.1);
            let start_h = match p.start {
                Start::Air { lat, lon, .. } => ground_elev(&src, lat, lon),
                _ => 0.0,
            };
            let _ = tx.send((p, site_h, start_h));
        });
        self.recon.rx = Some(rx);
    }

    /// The plan, with the ground's heights: the aircraft, the weather, the
    /// day and the time from it, then the start.
    fn case_ready(&mut self, p: Plan, site_h: f64, start_h: f64) {
        self.trainer = None;
        self.leave_challenge();
        self.end_mission();
        self.career_flight = None;
        if let Some(spec) = crate::aircraft::by_key(p.aircraft) {
            self.set_aircraft(spec);
        }
        // (the player's live weather and real clock come back with `leave_case`)
        if self.recon.kept.is_none() {
            self.recon.kept = Some((self.wx.live, self.wx.real_time));
        }
        (self.wx.live, self.wx.real_time) = (false, false);
        let w = &p.wx;
        (self.wx.clouds, self.wx.cloud_base, self.wx.cloud_depth, self.wx.haze) = (w.clouds, w.base_agl, w.depth, w.haze);
        // (the case's cloud base is over its site, wherever the aircraft goes)
        self.wx.ground_fixed = Some(site_h);
        (self.wx.wind, self.wx.wind_from, self.wx.gusts) = (w.wind, w.wind_from, w.gusts);
        (self.wx.storms, self.wx.alto, self.wx.rain_set) = (w.storms, w.alto, None);
        self.wx.moon_age = p.moon_age;
        self.doy = p.doy;
        self.utc = p.utc;
        let r = &Db::get().recs[p.idx as usize];
        match p.start.clone() {
            Start::Runway { apt, runway } | Start::Approach { apt, runway } => {
                let approach = matches!(p.start, Start::Approach { .. });
                // An airport start takes the menu's local hour: the record's UTC there.
                let a = &airports::Db::get().apts[apt as usize];
                self.menu.hour = (p.utc + a.lon / 15.0).rem_euclid(24.0);
                self.start_airport(apt, runway, approach, false);
            }
            Start::Air { lat, lon, agl, heading } => {
                self.respawn(lat.to_radians(), lon.to_radians(), start_h + agl, heading);
                if self.mode == Mode::Menu {
                    self.loading = Some(crate::Loading::new(self.real));
                }
                self.mode = Mode::Fly;
                self.menu.starting = false;
            }
        }
        self.status = t!("recon.flying", ntsb = r.ntsb, ac = r.aircraft(), place = r.place());
        self.status_until = self.real + 12.0;
        self.recon.flight = Some(Flight::new(p, site_h));
    }

    /// Out of the reconstruction: the player's own weather and clock come back.
    pub(crate) fn leave_case(&mut self) {
        self.recon.flight = None;
        self.recon.rx = None;
        self.wx.ground_fixed = None;
        if let Some((live, real)) = self.recon.kept.take() {
            (self.wx.live, self.wx.real_time) = (live, real);
        }
    }

    /// The reconstruction is over: note how, and the debrief follows (after
    /// a crash, a moment later). The flight goes on into the logbook, with
    /// the case's number, when it ends.
    pub(crate) fn end_case(&mut self, o: Outcome) {
        let real = self.real;
        let Some(f) = self.recon.flight.as_mut().filter(|f| f.live()) else { return };
        let crashed = o == Outcome::Crashed;
        f.end(o);
        if !crashed {
            f.shown = Some(real);
        }
    }

    /// A touchdown ends the reconstruction: the debrief has the landing in it.
    pub(crate) fn recon_landed(&mut self, l: &flightlog::Landing) {
        if let Some(f) = self.recon.flight.as_mut().filter(|f| f.live()) {
            f.landing = Some(l.clone());
            self.end_case(Outcome::Landed(l.airport.clone().unwrap_or_default()));
        }
    }

    /// The NTSB number a flight starting now is logged with.
    pub(crate) fn recon_case(&self) -> Option<String> {
        self.recon.flight.as_ref().filter(|f| f.live()).map(|f| Db::get().recs[f.plan.idx as usize].ntsb.to_string())
    }

    /// A reconstruction asked for on the command line, and one being prepared.
    pub(crate) fn recon_starts(&mut self) {
        if let Some(i) = self.recon.pending.take() {
            self.fly_case(i);
        }
        if let Some((p, site_h, start_h)) = self.recon.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.recon.rx = None;
            self.case_ready(p, site_h, start_h);
        }
    }

    /// In flight: how close it comes to the site, and how it ends.
    pub(crate) fn recon_watch(&mut self, dt: f64) {
        if !self.recon_live() || self.mode != Mode::Fly || self.airport_rx.is_some() || self.loading.is_some() {
            return;
        }
        if self.crashed {
            self.end_case(Outcome::Crashed);
        } else if self.wreck_t > 2.0 {
            self.end_case(Outcome::Wrecked);
        } else if self.recon.end_at.is_some_and(|t| self.real > t) {
            self.recon.end_at = None;
            self.end_case(Outcome::Ended);
        } else if let Some(f) = self.recon.flight.as_mut() {
            f.track(self.plane.pos, dt);
        }
    }

    /// The accident site, marked where it lies with its distance and bearing
    /// (also with the HUD off), and the debrief once the flight is over.
    pub(crate) fn recon_ui(&mut self, ctx: &egui::Context) -> Option<cases::Act> {
        use egui::{Align2, Color32};
        // After a crash, a moment to see what happened first.
        let (real, crash_real) = (self.real, self.crash_real);
        if let Some(f) = self.recon.flight.as_mut().filter(|f| f.shown.is_none() && f.outcome == Some(Outcome::Crashed) && real - crash_real > 2.5) {
            f.shown = Some(real);
        }
        let f = self.recon.flight.as_ref()?;
        if f.live() {
            let (vp, cam) = self.live_view?;
            let (la, lo) = f.plan.site;
            let p = geo::lla_to_pos(la.to_radians(), lo.to_radians(), f.site_h + 2.0);
            let (e, n, u) = geo::enu(self.plane.pos);
            let to = p - self.plane.pos;
            let brg = to.dot(e).atan2(to.dot(n)).to_degrees().rem_euclid(360.0);
            let dist = (to - u * to.dot(u)).length();
            let r = &Db::get().recs[f.plan.idx as usize];
            let c = vp * (p - cam).as_vec3().extend(1.0);
            let screen = ctx.content_rect();
            if c.w > 0.0 {
                let at = egui::pos2(screen.left() + (c.x / c.w * 0.5 + 0.5) * screen.width(), screen.top() + (0.5 - c.y / c.w * 0.5) * screen.height());
                if screen.expand(40.0).contains(at) {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    let col = Color32::from_rgb(255, 150, 70);
                    let d = 7.0;
                    let diamond = vec![at + egui::vec2(0.0, -d), at + egui::vec2(d, 0.0), at + egui::vec2(0.0, d), at + egui::vec2(-d, 0.0)];
                    painter.add(egui::Shape::convex_polygon(diamond.clone(), Color32::from_black_alpha(60), egui::Stroke::new(3.5, Color32::from_black_alpha(140))));
                    painter.add(egui::Shape::closed_line(diamond, egui::Stroke::new(1.8, col)));
                    let title = if r.pos.approximate() { t!("recon.site_approx", ntsb = r.ntsb) } else { t!("recon.site", ntsb = r.ntsb) };
                    let nm = format!("{:.1}", dist / 1852.0).replace('.', crate::i18n::lang().text("number.decimal_point"));
                    let line2 = format!("{nm} nm  ·  {brg:03.0}°");
                    let shade = Color32::from_black_alpha(200);
                    for (k, (s, font, col)) in [(title.as_str(), crate::menu::semibold(12.5), col), (line2.as_str(), crate::menu::medium(11.0), Color32::WHITE)].into_iter().enumerate() {
                        let pos = at + egui::vec2(11.0, -13.0 + 14.0 * k as f32);
                        painter.text(pos + egui::vec2(1.0, 1.0), Align2::LEFT_TOP, s, font.clone(), shade);
                        painter.text(pos, Align2::LEFT_TOP, s, font, col);
                    }
                }
            }
            return None;
        }
        if f.debrief_up() && !self.pause_open {
            return cases::debrief(ctx, f, self.crashed);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haze_and_moon() {
        for km in [12.0, 20.0, 60.0, 3.0] {
            let mut x = crate::weather::Weather::new(0.3);
            x.haze = haze_for(km);
            assert!((x.visibility_km() - km).abs() < 0.01 * km, "{km} km");
        }
        assert_eq!(haze_for(0.1), MAX_HAZE);
        assert_eq!(haze_for(1000.0), 0.2);
        // A new moon (2024-01-11 11:57 UTC) and a full moon (2024-01-25 17:54 UTC).
        assert!(moon_age(20240111, 12.0) < 0.8 || moon_age(20240111, 12.0) > 29.0);
        assert!((moon_age(20240125, 18.0) - 14.77).abs() < 1.2);
    }

    #[test]
    fn plans_from_records() {
        let db = Db::get();
        // ERA23LA191: approach phase, near DXR (Danbury), visibility 10 sm,
        // clear, no wind recorded, 21:59 UTC; a Cessna 152, flown in the 172.
        let i = db.find("ERA23LA191").unwrap();
        let p = plan(i, &db.recs[i as usize]);
        match &p.start {
            Start::Approach { apt, .. } => assert_eq!(airports::Db::get().apts[*apt as usize].ident, "KDXR"),
            s => panic!("{s:?}"),
        }
        assert_eq!(p.aircraft, "c172");
        assert!((p.utc - (21.0 + 59.0 / 60.0)).abs() < 1e-9);
        assert_eq!((p.wx.clouds, p.wx.haze), (0.03, 1.0));
        let src = |id: &str| p.lines.iter().find(|l| l.id == id).map(|l| l.src);
        assert_eq!((src("time"), src("clouds"), src("visibility"), src("wind"), src("start"), src("aircraft")), (Some(Src::Record), Some(Src::Record), Some(Src::Record), Some(Src::Default), Some(Src::Game), Some(Src::Game)));
        assert!(p.caveats.iter().any(|c| c.contains("not the accident aircraft")));
        // LAX97FA143: a Cessna T210N en route, IMC at night, broken at 6000 ft,
        // 10 sm: in the air 10 km from the site, heading for it, in the
        // Bonanza (a 210 is over 3,000 lb).
        let i = db.find("LAX97FA143").unwrap();
        let r = &db.recs[i as usize];
        let p = plan(i, r);
        assert_eq!(p.aircraft, "bonanza");
        let Start::Air { lat, lon, agl, heading } = p.start else { panic!("{:?}", p.start) };
        let a = geo::lla_to_pos(lat.to_radians(), lon.to_radians(), 0.0);
        let s = geo::lla_to_pos(r.lat.to_radians(), r.lon.to_radians(), 0.0);
        assert!(((a - s).length() - 10_000.0).abs() < 50.0);
        let (e, n, _) = geo::enu(a);
        let to = s - a;
        let brg = to.dot(e).atan2(to.dot(n)).rem_euclid(std::f64::consts::TAU);
        assert!((brg - heading).abs() < 0.02, "heading {heading} to the site {brg}");
        assert!((agl - 1500.0 * FT).abs() < 1.0);
        assert_eq!((p.wx.clouds, (p.wx.base_agl as f64 / FT).round()), (0.75, 6000.0));
        assert!((p.utc - (3.0 + 16.0 / 60.0)).abs() < 1e-9);
        // A takeoff accident at an airport the game knows starts on its runway.
        let (j, t) = db.recs.iter().enumerate().find(|(_, r)| r.phase == Phase::Takeoff && !r.apt.is_empty() && r.fly == Fly::InType && r.has_pos()).unwrap();
        let p = plan(j as u32, t);
        assert!(matches!(p.start, Start::Runway { .. }), "{}: {:?}", t.ntsb, p.start);
        // No lesson is written yet.
        assert!(scenario(t.ntsb).is_none());
        // A low ceiling brings an airborne start down under it, but no lower than 700 ft.
        let low = db.recs.iter().enumerate().find(|(_, r)| r.has_pos() && r.fly != Fly::ReadOnly && r.phase == Phase::Enroute && r.ceil_ft.is_some_and(|c| c < 600.0) && matches!(r.ceil_cond, "OVC" | "BKN"));
        if let Some((j, r)) = low {
            let p = plan(j as u32, r);
            let Start::Air { agl, .. } = p.start else { panic!("{}: {:?}", r.ntsb, p.start) };
            assert!((agl - 700.0 * FT).abs() < 1.0, "{}: {agl}", r.ntsb);
        }
    }

    #[test]
    fn a_flight_keeps_the_closest_approach() {
        let db = Db::get();
        let i = db.find("ERA23LA191").unwrap();
        let r = &db.recs[i as usize];
        let mut f = Flight::new(plan(i, r), 0.0);
        let at = |d: f64| geo::lla_to_pos(r.lat.to_radians() + d / geo::R, r.lon.to_radians(), 300.0);
        for d in [5000.0, 1200.0, 300.0, 2000.0] {
            f.track(at(d), 1.0);
        }
        assert!((f.closest - 300.0).abs() < 1.0 && f.t == 4.0);
        assert!(f.live());
        f.end(Outcome::Crashed);
        f.end(Outcome::Ended);
        assert_eq!(f.outcome, Some(Outcome::Crashed));
        assert!(!f.live() && !f.debrief_up());
    }
}
