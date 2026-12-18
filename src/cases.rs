//! The accident globe: real NTSB investigations on the start screen's
//! globe, with filters down the side, a timeline along the bottom, a list
//! of what is in view, and the accident card. It is a screen of the start
//! menu of its own (`menu::Screen::Accidents`), opened from Career ›
//! Real accidents, or with `--menu-screen accidents`; a flight's places
//! page and a reconstruction's debrief lead back to it.
//!
//! What is drawn comes from the record (see accidents.rs), and the card
//! keeps the two apart: "the record" is what the NTSB recorded and
//! concluded, quoted as it stands; anything the game adds (the category,
//! the operation group, an approximate position, what it can fly) is
//! labelled as ours.
//!
//! Tens of thousands of points are drawn with the UI painter: each frame
//! the filtered records are projected, those behind the planet or off the
//! screen dropped, and the rest gathered on a grid of screen cells. A cell
//! with one record is a pin; a cell with more is a bubble with the count,
//! in the colour of its commonest cause, and it falls apart into pins as
//! the globe is zoomed in. Clicking a bubble zooms in on it.
use crate::accidents::{self, Cause, Db, Filter, Fly, Op, PhaseGroup, Rec};
use crate::menu::{self, ACCENT, DIM, TEXT};
use crate::recon::{self, Src};
use crate::{aircraft, i18n, padui, t, Game, Mode};
use egui::{vec2, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui};
use glam::{DVec3, Mat4};

/// Aircraft offered as one click under the search box: (label, what it searches for).
pub const COMMON: &[(&str, &str)] = &[
    ("Cessna 172", "cessna 172"),
    ("Cessna 182", "cessna 182"),
    ("Piper PA-28", "piper pa28"),
    ("Beech Bonanza", "beech 35"),
    ("Cirrus SR22", "cirrus sr22"),
    ("Robinson R44", "robinson r44"),
    ("Boeing", "boeing"),
];

/// What the accident screens ask the game to do, once the UI is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// close the card, else leave the accident globe
    Back,
    /// open a record's card (and look at it)
    Select(u32),
    /// turn the globe to a spot and height (degrees, metres)
    LookAt(f64, f64, f64),
    /// show the briefing for a record ("Fly this")
    Brief(u32),
    /// fly the reconstruction of a record (from the briefing, or again from the debrief)
    Fly(u32),
    /// the debrief: carry on flying, or back to the accident globe
    KeepFlying,
    ToGlobe,
}

/// A bubble of records drawn last frame: centre (physical pixels), radius, where it is on the globe.
#[derive(Clone, Copy)]
struct Bubble {
    x: f32,
    y: f32,
    r: f32,
    lat: f64,
    lon: f64,
}

#[derive(Default, Clone)]
struct Counts {
    cause: [usize; 12],
    op: [usize; 4],
    fly: [usize; 3],
}

pub struct Cases {
    /// the screen to go back to when the globe is left
    pub back: menu::Screen,
    pub filter: Filter,
    /// the extra filters are unfolded
    pub more: bool,
    /// the record whose card is open
    pub card: Option<u32>,
    /// the list row under the mouse (its pin is picked out)
    pub hover: Option<u32>,
    /// the filtered set and what it was filtered with
    set: Vec<u32>,
    set_key: Option<Filter>,
    /// how many each chip would show, and the timeline's bars (all years)
    counts: Counts,
    hist: Vec<u32>,
    hist_key: Option<Filter>,
    /// the filtered records on screen last frame, newest first
    pub in_view: Vec<u32>,
    /// pins and bubbles drawn last frame (physical pixels), for clicks
    pins: Vec<(u32, f32, f32)>,
    bubbles: Vec<Bubble>,
    /// the timeline handle being dragged: 0 the start, 1 the end
    drag: Option<u8>,
    /// the briefing showing, and its plan
    pub brief: Option<recon::Plan>,
}

/// "12 345", the menus' way.
fn n(x: usize) -> String {
    menu::thousands(x as f64)
}

impl Cases {
    pub fn new() -> Self {
        Cases { back: menu::Screen::Career, filter: Filter::default(), more: false, card: None, hover: None, set: Vec::new(), set_key: None, counts: Counts::default(), hist: Vec::new(), hist_key: None, in_view: Vec::new(), pins: Vec::new(), bubbles: Vec::new(), drag: None, brief: None }
    }

    /// The records the filter lets through (filtered again only when it changes).
    pub fn set(&mut self) -> &[u32] {
        if self.set_key.as_ref() != Some(&self.filter) {
            let db = Db::get();
            self.set = db.filter(&self.filter);
            // Each chip's count: what it would show with the rest of the filter as it is.
            let mut c = Counts::default();
            let all = |f: &Filter| db.filter(f);
            for &i in &all(&Filter { causes: u16::MAX, ..self.filter.clone() }) {
                c.cause[db.recs[i as usize].cause as usize] += 1;
            }
            for &i in &all(&Filter { ops: u8::MAX, ..self.filter.clone() }) {
                c.op[db.recs[i as usize].op as usize] += 1;
            }
            for &i in &all(&Filter { fly: u8::MAX, ..self.filter.clone() }) {
                c.fly[db.recs[i as usize].fly as usize] += 1;
            }
            self.counts = c;
            // (the years' bars do not change while only the years do)
            let nd = self.filter.without_dates();
            if self.hist_key.as_ref() != Some(&nd) {
                self.hist = db.histogram(&all(&nd));
                self.hist_key = Some(nd);
            }
            self.set_key = Some(self.filter.clone());
        }
        &self.set
    }

    /// Set the filter from a command-line spec, for scripted screenshots:
    /// comma-separated `text=…`, `cause=fuel+loc`, `op=ga+commercial`,
    /// `fly=type+similar`, `phase=arrival`, `from=1990`, `to=2010`, and the
    /// switches `fatal`, `imc`, `night`, `video`, `no-incidents`, `more`.
    pub fn apply_spec(&mut self, spec: &str) {
        let f = &mut self.filter;
        for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            let words: Vec<&str> = v.split('+').map(str::trim).collect();
            match k {
                "text" => f.text = v.to_string(),
                "cause" => f.causes = Cause::ALL.iter().filter(|c| words.iter().any(|w| format!("{c:?}").eq_ignore_ascii_case(w))).fold(0, |m, c| m | c.bit()),
                "op" => f.ops = Op::ALL.iter().filter(|o| words.iter().any(|w| format!("{o:?}").eq_ignore_ascii_case(w))).fold(0, |m, o| m | o.bit()),
                "fly" => f.fly = Fly::ALL.iter().filter(|x| words.iter().any(|w| format!("{x:?}").to_lowercase().contains(&w.to_lowercase()))).fold(0, |m, x| m | x.bit()),
                "phase" => f.phases = PhaseGroup::ALL.iter().filter(|x| words.iter().any(|w| format!("{x:?}").eq_ignore_ascii_case(w))).fold(0, |m, x| m | x.bit()),
                "from" => f.from = v.parse::<u32>().map(|y| y * 10000 + 101).unwrap_or(f.from),
                "to" => f.to = v.parse::<u32>().map(|y| y * 10000 + 1231).unwrap_or(f.to),
                "fatal" => f.fatal_only = true,
                "imc" => f.imc_only = true,
                "night" => f.night_only = true,
                "video" => f.video_only = true,
                "no-incidents" => f.incidents = false,
                "more" => self.more = true,
                "all" => {}
                other => eprintln!("unknown accident filter {other}"),
            }
        }
    }

    /// What a click on the globe (physical pixels) lands on: a pin opens its
    /// card, a bubble is zoomed into.
    pub fn click(&self, x: f32, y: f32, alt: f64) -> Option<Act> {
        if let Some(p) = self.pins.iter().map(|&(i, px, py)| (i, (px - x).hypot(py - y))).filter(|p| p.1 < 11.0).min_by(|a, b| a.1.total_cmp(&b.1)) {
            return Some(Act::Select(p.0));
        }
        self.bubbles.iter().find(|b| (b.x - x).hypot(b.y - y) < b.r + 3.0).map(|b| Act::LookAt(b.lat, b.lon, (alt * 0.3).max(4_000.0)))
    }

    /// The pin nearest a screen point (physical pixels) within `r`, for the gamepad's crosshair.
    pub fn pin_near(&self, x: f32, y: f32, r: f32) -> Option<u32> {
        self.pins.iter().map(|&(i, px, py)| (i, (px - x).hypot(py - y))).filter(|p| p.1 < r).min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0)
    }

    /// Draw the filtered records on the globe. `vp` and `cam` are the
    /// globe camera's; `w`, `h` the screen in physical pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_globe(&mut self, p: &egui::Painter, vp: Mat4, cam: DVec3, w: f32, h: f32, ppp: f32, alt: f64, time: f64) {
        let db = Db::get();
        self.set();
        let t0 = std::time::Instant::now();
        let camf = cam.as_vec3();
        let camn = camf.normalize();
        // A record is on the near side when the camera is above its horizon.
        let horizon = (crate::geo::R / cam.length()) as f32;
        let project = |xyz: [f32; 3]| -> Option<Pos2> {
            let n = glam::Vec3::from(xyz);
            if n.dot(camn) < horizon + 0.002 {
                return None;
            }
            let c = vp * (n * crate::geo::R as f32 - camf).extend(1.0);
            if c.w <= 0.0 {
                return None;
            }
            let (x, y) = ((c.x / c.w * 0.5 + 0.5) * w, (0.5 - c.y / c.w * 0.5) * h);
            (x > -20.0 && y > -20.0 && x < w + 20.0 && y < h + 20.0).then(|| Pos2::new(x, y))
        };
        // Gather what is on screen into cells, finer as the globe comes closer.
        let cell = ppp * if alt > 3.0e6 { 34.0 } else if alt > 3.0e5 { 26.0 } else { 16.0 };
        struct Cell {
            n: usize,
            sx: f32,
            sy: f32,
            xyz: glam::Vec3,
            by: [u32; 12],
            first: u32,
            video: bool,
        }
        let mut cells: Vec<Cell> = Vec::new();
        // Which cell each screen cell is (a flat grid over the screen and a margin round it).
        let (gx, gy) = (((w + 40.0) / cell).ceil() as usize + 1, ((h + 40.0) / cell).ceil() as usize + 1);
        let mut at = vec![u32::MAX; gx * gy];
        self.in_view.clear();
        for &i in self.set.iter().rev() {
            let r = &db.pts[i as usize];
            let Some(s) = project(r.xyz) else { continue };
            self.in_view.push(i);
            let key = (((s.y + 20.0) / cell) as usize).min(gy - 1) * gx + (((s.x + 20.0) / cell) as usize).min(gx - 1);
            if at[key] == u32::MAX {
                at[key] = cells.len() as u32;
                cells.push(Cell { n: 0, sx: 0.0, sy: 0.0, xyz: glam::Vec3::ZERO, by: [0; 12], first: i, video: false });
            }
            let c = &mut cells[at[key] as usize];
            c.n += 1;
            c.sx += s.x;
            c.sy += s.y;
            c.xyz += glam::Vec3::from(r.xyz);
            c.by[r.cause as usize] += 1;
            c.video |= r.video;
        }
        self.pins.clear();
        self.bubbles.clear();
        let col = |c: Cause, a: u8| {
            let [r, g, b] = c.colour();
            Color32::from_rgba_unmultiplied(r, g, b, a)
        };
        let to_ui = |x: f32, y: f32| Pos2::new(x / ppp, y / ppp);
        let mut big: Vec<&Cell> = cells.iter().filter(|c| c.n > 1).collect();
        big.sort_by_key(|c| c.n);
        for c in big {
            let (x, y) = (c.sx / c.n as f32, c.sy / c.n as f32);
            let top = (0..12).max_by_key(|&k| c.by[k]).unwrap_or(10);
            let rad = (5.0 + 2.6 * (c.n as f32).log2()).min(cell / ppp * 0.55);
            let centre = to_ui(x, y);
            p.circle_filled(centre, rad, col(Cause::ALL[top], 150));
            p.circle_stroke(centre, rad, Stroke::new(1.2, col(Cause::ALL[top], 235)));
            if c.video {
                p.circle_stroke(centre, rad + 2.5, Stroke::new(1.0, Color32::from_white_alpha(200)));
            }
            let label = if c.n >= 10_000 { format!("{}k", c.n / 1000) } else { c.n.to_string() };
            p.text(centre, Align2::CENTER_CENTER, label, FontId::proportional(if c.n >= 1000 { 10.5 } else { 11.0 }), Color32::from_rgb(12, 14, 18));
            let n = c.xyz.normalize();
            self.bubbles.push(Bubble { x, y, r: rad * ppp, lat: n.z.asin().to_degrees() as f64, lon: n.y.atan2(n.x).to_degrees() as f64 });
        }
        for c in cells.iter().filter(|c| c.n == 1) {
            let r = &db.recs[c.first as usize];
            let centre = to_ui(c.sx, c.sy);
            self.pins.push((c.first, c.sx, c.sy));
            pin(p, centre, r, 1.0);
        }
        log::debug!("accident globe: {} filtered, {} on screen, {} bubbles, {} pins in {:.2} ms", self.set.len(), self.in_view.len(), self.bubbles.len(), self.pins.len(), t0.elapsed().as_secs_f64() * 1000.0);
        // The record under the mouse in the list, and the one whose card is open.
        let pulse = 1.0 + 0.25 * (time * 3.0).sin() as f32;
        for (i, ring) in [(self.hover, 13.0), (self.card, 11.0 * pulse)] {
            let Some(i) = i else { continue };
            let r = &db.recs[i as usize];
            if let Some(s) = r.has_pos().then(|| project(r.xyz)).flatten() {
                let c = to_ui(s.x, s.y);
                p.circle_stroke(c, ring, Stroke::new(3.0, Color32::from_black_alpha(140)));
                p.circle_stroke(c, ring, Stroke::new(1.8, ACCENT));
                pin(p, c, r, 1.3);
            }
        }
    }

    /// The panels: filters on the left, the list or the card on the right,
    /// the timeline along the bottom. Returns what was asked for.
    pub fn panels(&mut self, ctx: &egui::Context) -> Option<Act> {
        let mut act = None;
        let screen = ctx.content_rect();
        let narrow = screen.width() < 1200.0;
        let (lw, rw) = if narrow { (262.0, 300.0) } else { (300.0, 360.0) };
        let tl_h = 86.0;
        // (the side panels end above the timeline)
        let max_h = screen.height() - tl_h - 76.0;
        self.set();
        let db = Db::get();
        // ---- filters
        egui::Area::new(egui::Id::unique("cases_filters")).anchor(Align2::LEFT_TOP, [14.0, 14.0]).show(ctx, |ui| {
            menu::panel().inner_margin(14.0).show(ui, |ui| {
                ui.set_width(lw);
                egui::ScrollArea::vertical().id_salt("cases_filters_scroll").max_height(max_h).min_scrolled_height(max_h).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t!("cases.title")).font(menu::bold(20.0)).color(Color32::WHITE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(RichText::new(t!("cases.back")).size(12.5)).on_hover_text(t!("cases.back_hint")).clicked() {
                                act = Some(Act::Back);
                            }
                        });
                    });
                    ui.label(RichText::new(t!("cases.subtitle")).size(12.5).color(ACCENT));
                    ui.add_space(4.0);
                    menu::heading(ui, t!("cases.h_aircraft"));
                    ui.add(egui::TextEdit::singleline(&mut self.filter.text).desired_width(lw - 6.0).hint_text(t!("cases.search_hint")).margin(vec2(6.0, 4.0)));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for (label, q) in COMMON {
                            let on = self.filter.text.trim().eq_ignore_ascii_case(q);
                            if ui.add(egui::Button::new(RichText::new(*label).size(11.5)).selected(on)).clicked() {
                                self.filter.text = if on { String::new() } else { q.to_string() };
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        menu::heading(ui, t!("cases.h_cause"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(t!("cases.none")).clicked() {
                                self.filter.causes = 0;
                            }
                            if ui.small_button(t!("cases.all")).clicked() {
                                self.filter.causes = u16::MAX;
                            }
                        });
                    });
                    // The legend is the filter: a colour per category, its count, click to show or hide.
                    for c in Cause::ALL {
                        let on = self.filter.causes & c.bit() != 0;
                        let k = self.counts.cause[c as usize];
                        if legend_row(ui, c, on, k).on_hover_text(c.name()).clicked() {
                            self.filter.causes ^= c.bit();
                        }
                    }
                    ui.label(RichText::new(t!("cases.categories_note")).size(10.5).color(DIM));
                    ui.add_space(4.0);
                    menu::heading(ui, t!("cases.h_operation"));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for o in Op::ALL {
                            let on = self.filter.ops & o.bit() != 0;
                            let label = format!("{} {}", o.name(), n(self.counts.op[o as usize]));
                            if ui.add(egui::Button::new(RichText::new(label).size(11.5)).selected(on)).on_hover_text(op_hint(o)).clicked() {
                                self.filter.ops ^= o.bit();
                            }
                        }
                    });
                    menu::heading(ui, t!("cases.h_fly"));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                        for (f, label) in [(Fly::InType, t!("cases.fly_in_type")), (Fly::Similar, t!("cases.fly_similar")), (Fly::ReadOnly, t!("acc.fly.read_only"))] {
                            let on = self.filter.fly & f.bit() != 0;
                            let label = format!("{label} {}", n(self.counts.fly[f as usize]));
                            if ui.add(egui::Button::new(RichText::new(label).size(11.5)).selected(on)).on_hover_text(fly_hint(f)).clicked() {
                                self.filter.fly ^= f.bit();
                            }
                        }
                    });
                    ui.add_space(2.0);
                    let more = egui::CollapsingHeader::new(RichText::new(t!("cases.more")).size(12.5).color(TEXT)).id_salt("cases_more").open(Some(self.more)).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            for (on, label) in [(&mut self.filter.imc_only, t!("cases.imc_only")), (&mut self.filter.night_only, t!("cases.night_only")), (&mut self.filter.fatal_only, t!("cases.fatal_only")), (&mut self.filter.video_only, t!("cases.video_only"))] {
                                if ui.add(egui::Button::new(RichText::new(label).size(11.5)).selected(*on)).clicked() {
                                    *on = !*on;
                                }
                            }
                        });
                        ui.label(RichText::new(t!("cases.phase")).size(11.5).color(DIM));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            for g in PhaseGroup::ALL {
                                let on = self.filter.phases & g.bit() != 0;
                                if ui.add(egui::Button::new(RichText::new(g.name()).size(11.5)).selected(on)).clicked() {
                                    self.filter.phases ^= g.bit();
                                }
                            }
                        });
                        ui.checkbox(&mut self.filter.incidents, RichText::new(t!("cases.incidents")).size(12.0));
                    });
                    if more.header_response.clicked() {
                        self.more = !self.more;
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new(t!("cases.shown", shown = n(self.set.len()), total = n(db.recs.len()), view = n(self.in_view.len()))).size(12.0).color(TEXT));
                    if self.filter != Filter::default() && ui.small_button(t!("cases.clear")).clicked() {
                        self.filter = Filter::default();
                    }
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new(t!("cases.data_note")).size(10.5).color(DIM)).wrap());
                    padui::follow_focus(ui);
                });
            });
        });
        // ---- the list, or the card
        egui::Area::new(egui::Id::unique("cases_right")).anchor(Align2::RIGHT_TOP, [-14.0, 14.0]).show(ctx, |ui| {
            menu::panel().inner_margin(14.0).show(ui, |ui| {
                ui.set_width(rw);
                if let Some(i) = self.card {
                    if let Some(a) = card(ui, i, max_h) {
                        act = Some(a);
                    }
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t!("cases.in_view")).size(11.5).strong().color(ACCENT));
                    ui.label(RichText::new(t!("cases.in_view_n", n = n(self.in_view.len()))).size(11.5).color(DIM));
                });
                if self.in_view.is_empty() {
                    ui.add(egui::Label::new(RichText::new(t!("cases.nothing")).size(12.5).color(DIM)).wrap());
                }
                let mut hover = None;
                egui::ScrollArea::vertical().id_salt("cases_list").max_height(max_h - 30.0).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_width(rw);
                    for &i in self.in_view.iter().take(300) {
                        let r = &db.recs[i as usize];
                        let resp = list_row(ui, r, rw);
                        if resp.hovered() {
                            hover = Some(i);
                        }
                        if resp.clicked() {
                            act = Some(Act::Select(i));
                        }
                    }
                    if self.in_view.len() > 300 {
                        ui.label(RichText::new(t!("cases.more_n", n = n(self.in_view.len() - 300))).size(11.5).color(DIM));
                    }
                });
                self.hover = hover;
            });
        });
        // ---- the timeline
        let tw = (screen.width() - 28.0).min(1400.0);
        egui::Area::new(egui::Id::unique("cases_timeline")).anchor(Align2::CENTER_BOTTOM, [0.0, -30.0]).show(ctx, |ui| {
            menu::panel().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_width(tw - 24.0);
                self.timeline(ui, tw - 24.0, tl_h - 22.0);
            });
        });
        act
    }

    /// Year bars of the filtered set (all years), under a two-handled range.
    fn timeline(&mut self, ui: &mut Ui, width: f32, height: f32) {
        let db = Db::get();
        let (y0, y1) = db.years;
        let years = (y1 - y0 + 1) as f32;
        let (from, to) = ((self.filter.from / 10000).clamp(y0 as u32, y1 as u32) as f32, (self.filter.to / 10000).clamp(y0 as u32, y1 as u32) as f32);
        let label_w = 150.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
        let bars = Rect::from_min_max(rect.min + vec2(label_w, 0.0), rect.max - vec2(0.0, 14.0));
        let x_of = |y: f32| bars.left() + (y - y0 as f32) / years * bars.width();
        let year_at = |x: f32| ((x - bars.left()) / bars.width() * years + y0 as f32 - 0.5).round().clamp(y0 as f32, y1 as f32);
        let p = ui.painter_at(rect);
        let max = self.hist.iter().copied().max().unwrap_or(1).max(1) as f32;
        let bw = bars.width() / years;
        for (k, &c) in self.hist.iter().enumerate() {
            let y = y0 as f32 + k as f32;
            let hgt = (c as f32 / max).sqrt() * bars.height();
            let inside = y >= from && y <= to;
            let r = Rect::from_min_max(Pos2::new(x_of(y) + bw * 0.12, bars.bottom() - hgt.max(if c > 0 { 1.5 } else { 0.0 })), Pos2::new(x_of(y) + bw * 0.88, bars.bottom()));
            p.rect_filled(r, 1.0, if inside { ACCENT.gamma_multiply(0.85) } else { Color32::from_white_alpha(40) });
            if (y as u16).is_multiple_of(5) || y as u16 == y0 {
                p.text(Pos2::new(x_of(y) + bw * 0.5, bars.bottom() + 7.0), Align2::CENTER_CENTER, format!("{}", y as u16), FontId::proportional(10.0), DIM);
            }
        }
        // The handles: at the start of the first year and the end of the last.
        let hx = [x_of(from), x_of(to + 1.0)];
        for (k, x) in hx.iter().enumerate() {
            let hot = self.drag == Some(k as u8);
            p.line_segment([Pos2::new(*x, bars.top() - 2.0), Pos2::new(*x, bars.bottom() + 2.0)], Stroke::new(if hot { 3.0 } else { 2.0 }, Color32::WHITE));
            p.rect_filled(Rect::from_center_size(Pos2::new(*x, bars.top() + 6.0), vec2(9.0, 14.0)), 3.0, if hot { ACCENT } else { Color32::WHITE });
        }
        p.rect_filled(Rect::from_min_max(Pos2::new(hx[0], bars.top()), Pos2::new(hx[1], bars.bottom())), 0.0, ACCENT.gamma_multiply(0.06));
        let shown = self.set.len();
        p.text(rect.left_top() + vec2(0.0, 6.0), Align2::LEFT_TOP, t!("cases.timeline"), FontId::proportional(11.0), ACCENT);
        p.text(rect.left_top() + vec2(0.0, 22.0), Align2::LEFT_TOP, format!("{:.0} – {:.0}", from, to), FontId::proportional(17.0), Color32::WHITE);
        p.text(rect.left_top() + vec2(0.0, 44.0), Align2::LEFT_TOP, i18n::plural(shown as u64, "cases.records").replace(&shown.to_string(), &n(shown)), FontId::proportional(12.0), DIM);
        // Dragging the nearer handle; a click puts the nearer handle on that year.
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.drag_started() || resp.clicked() {
                self.drag = Some(if (pos.x - hx[0]).abs() <= (pos.x - hx[1]).abs() { 0 } else { 1 });
            }
            if resp.dragged() || resp.clicked() {
                if let Some(k) = self.drag {
                    let y = year_at(if k == 0 { pos.x + bw * 0.5 } else { pos.x - bw * 0.5 }) as u32;
                    if k == 0 {
                        self.filter.from = y.min(to as u32) * 10000 + 101;
                    } else {
                        self.filter.to = y.max(from as u32) * 10000 + 1231;
                    }
                }
            }
        }
        if resp.double_clicked() {
            (self.filter.from, self.filter.to) = (0, 99_999_999);
        }
        if resp.drag_stopped() || resp.clicked() {
            self.drag = None;
        }
        resp.on_hover_text(t!("cases.timeline_hint"));
    }
}

/// A record's pin: a dot in its cause's colour; hollow where its position
/// is approximate; a white ring round it when there is a video debrief.
fn pin(p: &egui::Painter, c: Pos2, r: &Rec, scale: f32) {
    let [cr, cg, cb] = r.cause.colour();
    let col = Color32::from_rgb(cr, cg, cb);
    let rad = 4.2 * scale;
    p.circle_filled(c, rad + 1.2, Color32::from_black_alpha(170));
    if r.pos.approximate() {
        p.circle_stroke(c, rad - 0.6, Stroke::new(2.0, col));
    } else {
        p.circle_filled(c, rad, col);
    }
    if r.video.is_some() {
        p.circle_stroke(c, rad + 3.0, Stroke::new(1.6, Color32::WHITE));
    }
}

fn op_hint(o: Op) -> &'static str {
    match o {
        Op::Ga => t!("cases.op_hint.ga"),
        Op::Commercial => t!("cases.op_hint.commercial"),
        Op::Public => t!("cases.op_hint.public"),
        Op::Unknown => t!("cases.op_hint.unknown"),
    }
}

fn fly_hint(f: Fly) -> &'static str {
    match f {
        Fly::InType => t!("cases.fly_hint.in_type"),
        Fly::Similar => t!("cases.fly_hint.similar"),
        Fly::ReadOnly => t!("cases.fly_hint.read_only"),
    }
}

/// One line of the legend: the colour, the name, the count; dimmed when hidden.
fn legend_row(ui: &mut Ui, c: Cause, on: bool, k: usize) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 4.0, Color32::from_white_alpha(10));
    }
    let [r, g, b] = c.colour();
    let col = Color32::from_rgb(r, g, b);
    let dot = rect.left_center() + vec2(8.0, 0.0);
    if on {
        p.circle_filled(dot, 5.0, col);
    } else {
        p.circle_stroke(dot, 4.5, Stroke::new(1.2, col.gamma_multiply(0.6)));
    }
    let tc = if on { TEXT } else { DIM.gamma_multiply(0.8) };
    p.text(rect.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, c.short(), FontId::proportional(12.5), tc);
    p.text(rect.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, n(k), FontId::monospace(11.5), tc);
    resp
}

/// One record in the list: the colour, date, place, aircraft, the toll.
fn list_row(ui: &mut Ui, r: &Rec, w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w - 10.0, 36.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, 5.0, Color32::from_white_alpha(14));
    }
    let [cr, cg, cb] = r.cause.colour();
    p.circle_filled(rect.left_top() + vec2(7.0, 11.0), 4.5, Color32::from_rgb(cr, cg, cb));
    let x = rect.left() + 18.0;
    let place: String = r.place().chars().take(30).collect();
    p.text(Pos2::new(x, rect.top() + 3.0), Align2::LEFT_TOP, format!("{}  {}", r.date_str(), place), FontId::proportional(12.5), Color32::WHITE);
    let ac: String = r.aircraft().chars().take(if r.video.is_some() { 22 } else { 30 }).collect();
    p.text(Pos2::new(x, rect.top() + 19.0), Align2::LEFT_TOP, format!("{ac}  ·  {}", r.cause.short()), FontId::proportional(11.0), DIM);
    let toll = if r.fatal > 0 { i18n::plural(r.fatal as u64, "cases.killed") } else { r.injury.name().to_string() };
    let tc = if r.fatal() { Color32::from_rgb(255, 120, 100) } else { DIM };
    p.text(Pos2::new(rect.right() - 2.0, rect.top() + 3.0), Align2::RIGHT_TOP, toll, FontId::proportional(11.0), tc);
    if r.video.is_some() {
        p.text(Pos2::new(rect.right() - 2.0, rect.top() + 19.0), Align2::RIGHT_TOP, t!("cases.video_tag"), FontId::proportional(10.5), Color32::WHITE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A field of the record: name, value (wrapped).
fn field(ui: &mut Ui, k: &str, v: impl Into<String>) {
    ui.label(RichText::new(k).size(12.0).color(DIM));
    ui.add(egui::Label::new(RichText::new(v.into()).size(12.5).color(TEXT)).wrap());
    ui.end_row();
}

/// The conditions as the record has them, line by line (`None` where it has nothing).
pub fn conditions(r: &Rec) -> Vec<(&'static str, Option<String>)> {
    let deg = |d: &str| format!("{:03}", d.parse::<u32>().unwrap_or(0));
    let wind = match (r.wind_dir, r.wind_kt) {
        (_, Some(k)) if k == 0.0 => Some(t!("cases.wx.calm").to_string()),
        ("VRB", Some(k)) => Some(t!("cases.wx.variable_at", kt = format!("{k:.0}"))),
        ("VRB", None) => Some(t!("cases.wx.variable").to_string()),
        (d, Some(k)) if !d.is_empty() => Some(t!("cases.wx.wind", dir = deg(d), kt = format!("{k:.0}"))),
        ("", Some(k)) => Some(t!("cases.wx.wind_no_dir", kt = format!("{k:.0}"))),
        (d, None) if !d.is_empty() => Some(t!("cases.wx.wind_no_speed", dir = deg(d))),
        _ => None,
    }
    .map(|w| w + &r.gust_kt.map(|g| t!("cases.wx.gusting", kt = format!("{g:.0}"))).unwrap_or_default());
    let cover = |c: &str| match c {
        "BKN" => t!("cases.sky.bkn"),
        "OVC" => t!("cases.sky.ovc"),
        "VV" => t!("cases.sky.vv"),
        "OBSC" => t!("cases.sky.obsc"),
        "FEW" => t!("cases.sky.few"),
        "SCAT" => t!("cases.sky.scat"),
        "BKNT" => t!("cases.sky.bknt"),
        "OVCT" => t!("cases.sky.ovct"),
        "POBS" => t!("cases.sky.pobs"),
        "CLER" => t!("cases.sky.cler"),
        "NONE" => t!("cases.sky.none"),
        _ => "",
    };
    let ceiling = match (r.ceil_ft, cover(r.ceil_cond)) {
        (Some(h), c) => Some(t!("cases.wx.ceiling_at", cover = if c.is_empty() { t!("cases.wx.ceiling_word") } else { c }, ft = n(h as usize))),
        (None, _) if r.ceil_cond == "NONE" => Some(t!("cases.wx.no_ceiling").to_string()),
        (None, c) if !c.is_empty() => Some(c.to_string()),
        _ => None,
    };
    let sky = match (r.sky_ft, cover(r.sky_cond)) {
        (Some(h), c) => Some(t!("cases.wx.cloud_at", cover = if c.is_empty() { t!("cases.wx.cloud_word") } else { c }, ft = n(h as usize))),
        (None, c) if !c.is_empty() => Some(c.to_string()),
        _ => None,
    };
    let c_of = |f: f32| (f - 32.0) * 5.0 / 9.0;
    let temp = match (r.temp_f, r.dew_f) {
        (Some(tf), Some(d)) => Some(t!("cases.wx.temp_dew", t = format!("{tf:.0}"), tc = format!("{:.0}", c_of(tf)), d = format!("{d:.0}"), dc = format!("{:.0}", c_of(d)))),
        (Some(tf), None) => Some(t!("cases.wx.temp", t = format!("{tf:.0}"), tc = format!("{:.0}", c_of(tf)))),
        _ => None,
    };
    let station = (!r.wx_station.is_empty()).then(|| {
        let mut s = r.wx_station.to_string();
        if let Some(d) = r.wx_dist {
            s += &t!("cases.wx.station_dist", nm = format!("{d:.0}"));
        }
        if !r.wx_time.is_empty() {
            s += &t!("cases.wx.observed_at", time = r.wx_time);
        }
        s
    });
    let vis = r.vis_sm.map(|v| t!("cases.wx.vis_sm", v = if v < 1.0 { format!("{v:.2}").trim_end_matches('0').to_string() } else { format!("{v:.0}") }));
    vec![
        (t!("cases.c.conditions"), match r.wx { "VMC" => Some(t!("cases.wx.vmc").to_string()), "IMC" => Some(t!("cases.wx.imc").to_string()), _ => None }),
        (t!("cases.c.light"), (!r.light.is_empty()).then(|| r.light_name().to_string())),
        (t!("cases.c.wind"), wind),
        (t!("cases.c.visibility"), vis),
        (t!("cases.c.ceiling"), ceiling),
        (t!("cases.c.other_cloud"), sky),
        (t!("cases.c.temperature"), temp),
        (t!("cases.c.altimeter"), r.altim.map(|a| format!("{a:.2} inHg"))),
        (t!("cases.c.observed"), station),
    ]
}

/// The game's aircraft a record would be flown in, and its name.
pub fn plane_for(r: &Rec) -> &'static aircraft::Spec {
    aircraft::by_key(accidents::stand_in(r.make, r.model, r.weight)).unwrap_or(aircraft::BUILTIN[0])
}

/// What the game can do with a record, in a sentence.
pub fn fly_note(r: &Rec) -> String {
    let plane = plane_for(r).name;
    match r.fly {
        Fly::InType => t!("cases.fly_note.in_type", plane = plane),
        Fly::Similar => t!("cases.fly_note.similar", plane = plane),
        Fly::ReadOnly => t!("cases.fly_note.read_only").to_string(),
    }
}

/// The accident card. Returns what was asked for (`Back` closes the card).
pub fn card(ui: &mut Ui, i: u32, max_h: f32) -> Option<Act> {
    let db = Db::get();
    let r = &db.recs[i as usize];
    let mut act = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(r.date_str()).font(menu::bold(18.0)).color(Color32::WHITE));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(RichText::new("×").size(13.0)).on_hover_text(t!("cases.close_hint")).clicked() {
                act = Some(Act::Back);
            }
        });
    });
    ui.label(RichText::new(r.place()).size(14.0).color(ACCENT));
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("NTSB {}", r.ntsb)).monospace().size(13.0).color(Color32::WHITE));
        if ui.small_button(t!("cases.copy")).on_hover_text(t!("cases.copy_hint")).clicked() {
            ui.ctx().copy_text(r.ntsb.to_string());
        }
        ui.label(RichText::new(if r.incident { t!("cases.incident") } else { t!("cases.accident") }).size(12.0).color(DIM));
    });
    let tx = db.text(i);
    let buttons_h = 150.0 + 40.0 * db.videos_of(i).len() as f32;
    egui::ScrollArea::vertical().id_salt(("card", i)).max_height((max_h - 85.0 - buttons_h).max(100.0)).show(ui, |ui| {
        // ---- the record
        paper(ui, t!("cases.pc_title"), |ui| {
            if !tx.cause.is_empty() {
                ui.add(egui::Label::new(RichText::new(format!("“{}”", tx.cause)).size(13.0).color(INK)).wrap());
            } else if r.named {
                ui.add(egui::Label::new(RichText::new(t!("cases.named")).size(12.5).italics().color(INK)).wrap());
            } else {
                ui.add(egui::Label::new(RichText::new(r.status.no_cause()).size(12.5).italics().color(INK)).wrap());
            }
            ui.label(RichText::new(r.status.name()).size(11.0).color(PAPER_DIM));
        });
        ui.add_space(6.0);
        menu::heading(ui, t!("cases.h_record"));
        let nr = t!("cases.nr");
        egui::Grid::new(("card_rec", i)).num_columns(2).spacing([10.0, 3.0]).min_col_width(78.0).show(ui, |ui| {
            field(ui, t!("cases.f.when"), format!("{}, {}", r.date_str(), r.time_str()));
            field(ui, t!("cases.f.where"), r.place());
            if !r.apt_rec.is_empty() || !r.apt_name.is_empty() {
                let mut a = format!("{} {}", r.apt_rec, r.apt_name).trim().to_string();
                if let Some(d) = r.apt_dist {
                    a += &t!("cases.mi_away", d = format!("{d:.1}"));
                }
                field(ui, t!("cases.f.airport"), a);
            }
            field(ui, t!("cases.f.aircraft"), r.aircraft());
            let weight = r.weight.map(|w| t!("cases.lb_max", lb = n(w as usize))).unwrap_or_default();
            field(ui, t!("cases.f.type"), format!("{}, {}{weight}{}", r.category_name(), r.engines_name(), if r.homebuilt { t!("cases.homebuilt") } else { "" }));
            field(ui, t!("cases.f.registration"), if r.reg.is_empty() { nr } else { r.reg });
            if r.n_aircraft > 1 {
                field(ui, t!("cases.f.also"), if r.other_aircraft.is_empty() { i18n::plural((r.n_aircraft - 1) as u64, "cases.other_aircraft") } else { r.other_aircraft.to_string() });
            }
            field(ui, t!("cases.f.operation"), accidents::far_name(r.far));
            let mut inj = t!("cases.injuries", f = r.fatal, s = r.serious, m = r.minor, u = r.uninjured);
            if r.ground_fatal > 0 {
                inj += &t!("cases.ground_killed", n = r.ground_fatal);
            }
            field(ui, t!("cases.f.injuries"), format!("{} · {inj}", r.injury.name()));
            field(ui, t!("cases.f.damage"), r.damage_name());
            if !tx.defining.is_empty() {
                field(ui, t!("cases.f.defining"), tx.defining);
            }
        });
        ui.add_space(4.0);
        menu::heading(ui, t!("cases.h_conditions"));
        egui::Grid::new(("card_wx", i)).num_columns(2).spacing([10.0, 3.0]).min_col_width(78.0).show(ui, |ui| {
            for (k, v) in conditions(r) {
                field(ui, k, v.unwrap_or_else(|| nr.to_string()));
            }
        });
        if !tx.findings.is_empty() {
            ui.add_space(4.0);
            let k: usize = tx.findings.iter().map(|f| f.iter().filter(|x| x.0 != 'O').count()).sum();
            egui::CollapsingHeader::new(RichText::new(t!("cases.findings_n", n = k)).size(12.5).color(TEXT)).id_salt(("card_find", i)).show(ui, |ui| {
                findings(ui, &tx.findings);
            });
        }
        ui.add_space(6.0);
        // ---- ours
        egui::Frame::new().fill(Color32::from_white_alpha(8)).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(t!("cases.notes_title")).size(10.5).strong().color(DIM));
            let [cr, cg, cb] = r.cause.colour();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("●").color(Color32::from_rgb(cr, cg, cb)));
                ui.label(RichText::new(t!("cases.category", c = r.cause.name())).size(11.5).color(TEXT));
            });
            ui.add(egui::Label::new(RichText::new(t!("cases.op_group", op = r.op.name(), pos = r.pos.note())).size(11.5).color(TEXT)).wrap());
            ui.add(egui::Label::new(RichText::new(fly_note(r)).size(11.5).color(if r.fly == Fly::ReadOnly { DIM } else { ACCENT })).wrap());
        });
    });
    ui.add_space(6.0);
    let flyable = r.fly != Fly::ReadOnly && r.has_pos();
    let fly = menu::wide_button(ui, t!("cases.fly"), padui::Hint::of("", "A"), true, flyable).on_disabled_hover_text(if r.has_pos() { t!("cases.fly_read_only") } else { t!("cases.fly_no_pos") });
    if fly.clicked() {
        act = Some(Act::Brief(i));
    }
    video_buttons(ui, i);
    if menu::wide_button(ui, t!("cases.read_report"), padui::Hint::Text(t!("cases.opens_browser")), false, true).on_hover_text(accidents::report_url(r.ntsb)).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(accidents::report_url(r.ntsb)));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(RichText::new(t!("cases.carol_note", ntsb = r.ntsb)).size(10.5).color(DIM));
        ui.hyperlink_to(RichText::new("CAROL").size(10.5), accidents::CAROL);
    });
    act
}

/// "Watch the debrief — <channel>" for each video matched to the record
/// (assets/accident_videos.tsv): it opens YouTube in the browser. Only the
/// channel is named here; the game shows nothing of the video itself (several
/// titles name the people who died).
fn video_buttons(ui: &mut Ui, i: u32) {
    for v in Db::get().videos_of(i) {
        if menu::wide_button(ui, &t!("cases.watch", channel = v.channel), padui::Hint::Text("YouTube"), false, true).on_hover_text(v.url()).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(v.url()));
        }
    }
}

/// The findings, aircraft by aircraft: C cause, F factor; before 2008 under
/// each occurrence's heading. (The NTSB's words, not translated.)
pub fn findings(ui: &mut Ui, f: &[Vec<(char, &str)>]) {
    for (k, ac) in f.iter().enumerate() {
        if f.len() > 1 {
            ui.label(RichText::new(t!("cases.aircraft_n", n = k + 1)).size(11.5).strong().color(TEXT));
        }
        for (flag, s) in ac {
            match flag {
                'O' => {
                    ui.add(egui::Label::new(RichText::new(*s).size(11.5).strong().color(TEXT)).wrap());
                }
                _ => {
                    let tag = match flag {
                        'C' => t!("cases.tag_cause"),
                        'F' => t!("cases.tag_factor"),
                        _ => "",
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if !tag.is_empty() {
                            ui.label(RichText::new(tag).size(10.5).strong().color(if *flag == 'C' { Color32::from_rgb(255, 140, 110) } else { ACCENT }));
                        }
                        ui.add(egui::Label::new(RichText::new(*s).size(11.5).color(DIM)).wrap());
                    });
                }
            }
        }
    }
}

/// The record's look: dark ink on paper.
const INK: Color32 = Color32::from_rgb(28, 26, 22);
const PAPER_DIM: Color32 = Color32::from_rgb(90, 84, 74);

/// A panel of what the record says, on paper.
fn paper(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(Color32::from_rgb(236, 232, 222)).corner_radius(6.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(10.5).strong().color(Color32::from_rgb(120, 70, 20)));
        body(ui);
    });
}

/// A panel of what the game does, on glass.
fn glass(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(Color32::from_white_alpha(8)).stroke(Stroke::new(1.0, Color32::from_white_alpha(16))).corner_radius(6.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(10.5).strong().color(ACCENT));
        body(ui);
    });
}

/// A screen-wide shade under a briefing or a debrief, which also keeps
/// clicks from going through to what is behind.
fn shade(ctx: &egui::Context, id: &str, alpha: u8) {
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique(id)).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        ui.allocate_response(screen.size(), Sense::click());
        ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(alpha));
    });
}

/// The briefing before a reconstruction: what happened, from the record
/// only, then how the game sets it up, line by line with where each setting
/// came from, and what it cannot reproduce.
pub fn briefing(ctx: &egui::Context, plan: &recon::Plan) -> Option<Act> {
    let db = Db::get();
    let r = &db.recs[plan.idx as usize];
    let mut act = None;
    let screen = ctx.content_rect();
    shade(ctx, "brief_dim", 150);
    let w = (screen.width() - 60.0).min(640.0);
    egui::Area::new(egui::Id::unique("brief")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        menu::panel().inner_margin(16.0).show(ui, |ui| {
            ui.set_width(w);
            ui.label(RichText::new(t!("recon.brief.title")).size(11.5).strong().color(ACCENT));
            ui.label(RichText::new(format!("{} · {}", r.aircraft(), r.place())).font(menu::bold(19.0)).color(Color32::WHITE));
            ui.label(RichText::new(format!("{}, {} · NTSB {} · {}", r.date_str(), r.time_str(), r.ntsb, r.fly.name())).size(12.5).color(DIM));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("brief_scroll").max_height((screen.height() - 230.0).max(150.0)).show(ui, |ui| {
                paper(ui, t!("recon.brief.what_happened"), |ui| {
                    let reg = if r.reg.is_empty() { t!("recon.brief.reg_not_recorded").to_string() } else { r.reg.to_string() };
                    let reg = if r.n_aircraft > 1 { t!("recon.brief.one_of", reg = reg, n = r.n_aircraft) } else { reg };
                    let what = if r.incident { t!("recon.brief.an_incident") } else { t!("recon.brief.an_accident") };
                    let mut s = t!("recon.brief.story", date = r.date_str(), time = r.time_str(), ac = r.aircraft(), reg = reg, op = accidents::far_name(r.far).to_lowercase(), what = what, place = r.place());
                    let tx = db.text(plan.idx);
                    if !tx.defining.is_empty() {
                        s += " ";
                        s += &t!("recon.brief.defining", ev = tx.defining);
                    }
                    s += " ";
                    s += &t!("recon.brief.injuries", f = r.fatal, s = r.serious, m = r.minor, u = r.uninjured, d = r.damage_name().to_lowercase());
                    ui.add(egui::Label::new(RichText::new(s).size(12.5).color(INK)).wrap());
                    let wx: Vec<String> = conditions(r).into_iter().filter_map(|(k, v)| v.map(|v| format!("{}: {v}", k.to_lowercase()))).collect();
                    let wx = if wx.is_empty() { t!("recon.brief.none_recorded").to_string() } else { wx.join("; ") };
                    ui.add(egui::Label::new(RichText::new(t!("recon.brief.conditions", wx = wx)).size(12.0).color(INK)).wrap());
                    ui.label(RichText::new(t!("recon.brief.cause_later")).size(11.0).italics().color(PAPER_DIM));
                });
                ui.add_space(6.0);
                glass(ui, t!("recon.brief.setup"), |ui| {
                    egui::Grid::new("brief_lines").num_columns(3).spacing([8.0, 3.0]).show(ui, |ui| {
                        for l in &plan.lines {
                            ui.label(RichText::new(l.what).size(12.0).color(DIM));
                            let (tag, col) = match l.src {
                                Src::Record => (t!("recon.brief.src_record"), Color32::from_rgb(120, 230, 140)),
                                Src::Default => (t!("recon.brief.src_default"), Color32::from_rgb(255, 170, 60)),
                                Src::Game => (t!("recon.brief.src_game"), Color32::from_rgb(150, 180, 255)),
                            };
                            ui.label(RichText::new(tag).size(10.5).strong().color(col));
                            ui.add(egui::Label::new(RichText::new(&l.value).size(12.0).color(TEXT)).wrap());
                            ui.end_row();
                        }
                    });
                    ui.label(RichText::new(t!("recon.brief.src_key")).size(10.5).color(DIM));
                });
                ui.add_space(6.0);
                if let Some(sc) = recon::scenario(r.ntsb) {
                    glass(ui, t!("recon.brief.lesson"), |ui| {
                        for n in sc.notes {
                            ui.add(egui::Label::new(RichText::new(*n).size(12.0).color(TEXT)).wrap());
                        }
                    });
                    ui.add_space(6.0);
                }
                glass(ui, t!("recon.brief.cannot"), |ui| {
                    for c in &plan.caveats {
                        ui.add(egui::Label::new(RichText::new(format!("• {c}")).size(12.0).color(TEXT)).wrap());
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new(t!("recon.brief.site_note")).size(11.5).color(DIM));
            });
            ui.add_space(8.0);
            ui.columns(2, |c| {
                if menu::wide_button(&mut c[0], t!("recon.brief.back"), padui::Hint::of("Esc", "B"), false, true).clicked() {
                    act = Some(Act::Back);
                }
                if menu::wide_button(&mut c[1], t!("recon.brief.fly"), padui::Hint::of("Enter", "A"), true, true).clicked() {
                    act = Some(Act::Fly(plan.idx));
                }
            });
        });
    });
    act
}

/// The debrief at the end of a reconstruction: the NTSB's probable cause
/// and findings first, as they stand, then what this flight did, kept apart.
pub fn debrief(ctx: &egui::Context, f: &recon::Flight, crashed: bool) -> Option<Act> {
    let db = Db::get();
    let i = f.plan.idx;
    let r = &db.recs[i as usize];
    let tx = db.text(i);
    let mut act = None;
    let screen = ctx.content_rect();
    shade(ctx, "debrief_dim", 120);
    let w = (screen.width() - 60.0).min(640.0);
    egui::Area::new(egui::Id::unique("debrief")).order(egui::Order::Foreground).anchor(Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
        menu::panel().inner_margin(16.0).show(ui, |ui| {
            ui.set_width(w);
            ui.label(RichText::new(t!("recon.debrief.title")).size(11.5).strong().color(ACCENT));
            ui.label(RichText::new(format!("{} · {} · {}", r.aircraft(), r.place(), r.date_str())).font(menu::bold(18.0)).color(Color32::WHITE));
            ui.label(RichText::new(format!("NTSB {}", r.ntsb)).monospace().size(12.5).color(DIM));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("debrief_scroll").max_height((screen.height() - 270.0 - 40.0 * db.videos_of(i).len() as f32).max(120.0)).show(ui, |ui| {
                paper(ui, t!("recon.debrief.found"), |ui| {
                    if !tx.cause.is_empty() {
                        ui.label(RichText::new(t!("recon.debrief.probable_cause")).size(11.0).strong().color(INK));
                        ui.add(egui::Label::new(RichText::new(format!("“{}”", tx.cause)).size(13.0).color(INK)).wrap());
                    } else if r.named {
                        ui.add(egui::Label::new(RichText::new(t!("cases.named")).size(12.5).italics().color(INK)).wrap());
                    } else {
                        ui.add(egui::Label::new(RichText::new(r.status.no_cause()).size(12.5).italics().color(INK)).wrap());
                    }
                    let cited: Vec<&(char, &str)> = tx.findings.iter().flatten().filter(|x| x.0 == 'C' || x.0 == 'F').collect();
                    if !cited.is_empty() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(t!("recon.debrief.cited")).size(11.0).strong().color(INK));
                        for (flag, s) in cited {
                            ui.add(egui::Label::new(RichText::new(format!("{flag}  {s}")).size(11.5).color(INK)).wrap());
                        }
                    }
                    ui.label(RichText::new(r.status.name()).size(10.5).color(PAPER_DIM));
                });
                ui.add_space(6.0);
                glass(ui, t!("recon.debrief.yours"), |ui| {
                    egui::Grid::new("debrief_flight").num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
                        let row = |ui: &mut Ui, k: &str, v: String| {
                            ui.label(RichText::new(k).size(12.0).color(DIM));
                            ui.label(RichText::new(v).size(12.5).color(TEXT));
                            ui.end_row();
                        };
                        let outcome = f.outcome.as_ref().map(|o| o.text()).unwrap_or_else(|| if crashed { t!("recon.out.crashed").to_string() } else { t!("recon.debrief.in_flight").to_string() });
                        row(ui, t!("recon.debrief.outcome"), outcome);
                        row(ui, t!("recon.debrief.time"), if f.t < 3600.0 { t!("recon.debrief.min_s", m = (f.t / 60.0) as u32, s = format!("{:02}", (f.t % 60.0) as u32)) } else { crate::profile::hhmm(f.t) });
                        let near = if f.closest.is_finite() {
                            let nm = format!("{:.1}", f.closest / 1852.0).replace('.', i18n::lang().text("number.decimal_point"));
                            let m = n(f.closest.round() as usize);
                            if r.pos.approximate() { t!("recon.debrief.closest_approx", nm = nm, m = m) } else { t!("recon.debrief.closest", nm = nm, m = m) }
                        } else {
                            "—".into()
                        };
                        row(ui, t!("recon.debrief.closest_to"), near);
                        if let Some(l) = &f.landing {
                            row(ui, t!("recon.debrief.landing"), l.summary());
                        }
                    });
                    let plane = aircraft::by_key(f.plan.aircraft).map_or("", |s| s.name);
                    let note = if r.fly == Fly::InType { t!("recon.debrief.note_in_type", plane = plane) } else { t!("recon.debrief.note_similar", plane = plane) };
                    ui.add(egui::Label::new(RichText::new(note).size(11.0).color(DIM)).wrap());
                });
            });
            ui.add_space(8.0);
            video_buttons(ui, i);
            if menu::wide_button(ui, t!("cases.read_report"), padui::Hint::Text(t!("cases.opens_browser")), false, true).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(accidents::report_url(r.ntsb)));
            }
            ui.columns(2, |c| {
                if menu::wide_button(&mut c[0], t!("recon.debrief.again"), padui::Hint::None, false, true).clicked() {
                    act = Some(Act::Fly(i));
                }
                if menu::wide_button(&mut c[1], t!("recon.debrief.globe"), padui::Hint::None, false, true).clicked() {
                    act = Some(Act::ToGlobe);
                }
            });
            // (a row of its own: the primary button's big letters need the width, in French too)
            let go_on = if crashed { t!("recon.debrief.close") } else { t!("recon.debrief.keep_flying") };
            if menu::wide_button(ui, go_on, padui::Hint::of("Enter", "B"), true, true).clicked() {
                act = Some(Act::KeepFlying);
            }
        });
    });
    act
}

impl Game {
    /// The accident globe, looking at the United States (where most of the
    /// NTSB's investigations are); Esc goes back to `back`.
    pub(crate) fn open_accidents(&mut self, back: menu::Screen) {
        self.cases.back = if back == menu::Screen::Accidents { menu::Screen::Career } else { back };
        self.cases.card = None;
        self.menu.screen = menu::Screen::Accidents;
        self.menu.look_at(38.5, -97.0, 7.5e6);
        self.pad_home = true;
    }

    /// Carry out what the accident screens asked for.
    pub(crate) fn case_act(&mut self, a: Act) {
        match a {
            Act::Back if self.cases.brief.is_some() => self.cases.brief = None,
            Act::Back if self.cases.card.is_some() => self.cases.card = None,
            Act::Back => {
                self.menu.screen = self.cases.back;
                self.pad_home = true;
            }
            Act::Select(i) => {
                let r = &Db::get().recs[i as usize];
                self.cases.card = Some(i);
                if r.has_pos() {
                    self.menu.look_at(r.lat, r.lon, self.menu.alt.clamp(60_000.0, 2.5e6));
                }
            }
            Act::LookAt(lat, lon, alt) => self.menu.look_at(lat, lon, alt),
            Act::Brief(i) => self.cases.brief = Some(recon::plan(i, &Db::get().recs[i as usize])),
            Act::Fly(i) => self.fly_case(i),
            // the debrief put away: the flight goes on (in the reconstruction's weather) as an ordinary one
            Act::KeepFlying => self.recon.flight = None,
            Act::ToGlobe => self.accidents_from_flight(),
        }
    }

    /// The accident globe's pins and panels, over the start screen's globe
    /// (start_menu.rs): what was asked for, carried out after the frame's ui.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn accidents_ui(&mut self, ctx: &egui::Context, painter: &egui::Painter, vp: Mat4, cam: DVec3, w: f32, h: f32) -> Option<Act> {
        let ppp = ctx.pixels_per_point();
        self.cases.draw_globe(painter, vp, cam, w, h, ppp, self.menu.alt, self.real);
        let act = self.cases.panels(ctx);
        match &self.cases.brief {
            Some(plan) => briefing(ctx, plan).or(act),
            None => act,
        }
    }

    /// The gamepad's X on the accident globe: the pin at the crosshair, else the bubble.
    pub(crate) fn accidents_pick_centre(&mut self) {
        let size = self.window.inner_size();
        let (w, h) = (size.width.max(1) as f32, size.height.max(1) as f32);
        let r = 28.0 * self.egui_ctx.pixels_per_point();
        if let Some(i) = self.cases.pin_near(w * 0.5, h * 0.5, r) {
            self.case_act(Act::Select(i));
        } else if let Some(a) = self.cases.click(w * 0.5, h * 0.5, self.menu.alt) {
            self.case_act(a);
        }
    }

    /// A click (not a drag) on the accident globe, in physical pixels.
    pub(crate) fn accidents_click(&mut self, x: f64, y: f64) {
        if let Some(a) = self.cases.click(x as f32, y as f32, self.menu.alt) {
            self.case_act(a);
        }
    }

    /// Activities › Real accidents: what the accident globe is, and the way
    /// onto it. True when it is asked for.
    pub(crate) fn accidents_tab(&mut self, ui: &mut Ui, w: f32) -> bool {
        let db = Db::get();
        let mut open = false;
        ui.add_space(18.0);
        ui.allocate_ui_with_layout(vec2(w.min(760.0), 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.label(RichText::new(t!("cases.tab_title")).font(menu::semibold(24.0)).color(Color32::WHITE));
            ui.add_space(8.0);
            ui.add(egui::Label::new(RichText::new(t!("cases.tab_about")).font(menu::label()).color(TEXT)).wrap());
            ui.add_space(6.0);
            let fly = db.pts.iter().filter(|p| p.fly != Fly::ReadOnly as u8).count();
            ui.label(RichText::new(t!("cases.tab_counts", n = n(db.recs.len()), fly = n(fly))).font(menu::caption()).color(DIM));
            ui.add_space(12.0);
            // the causes' colours, as the globe shows them
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 6.0);
                for c in Cause::ALL {
                    let [r, g, b] = c.colour();
                    ui.label(RichText::new(format!("● {}", c.short())).font(menu::caption()).color(Color32::from_rgb(r, g, b)));
                }
            });
            ui.add_space(16.0);
            let b = menu::wide_button(ui, t!("cases.tab_open"), padui::Hint::None, true, true);
            if b.clicked() {
                open = true;
            }
            self.pad_home_focus(&b);
            ui.add_space(12.0);
            ui.add(egui::Label::new(RichText::new(t!("cases.tab_note")).font(menu::caption()).color(DIM)).wrap());
        });
        open
    }

    /// Back to the start screen from a flight, on the accident globe (the
    /// flight panel's places, the debrief's "Accident globe"), with
    /// the card of the reconstruction just flown.
    pub(crate) fn accidents_from_flight(&mut self) {
        let case = self.recon.flight.as_ref().map(|f| f.plan.idx);
        self.to_globe();
        self.open_accidents(menu::Screen::Career);
        if let Some(i) = case {
            self.case_act(Act::Select(i));
        }
        debug_assert!(self.mode == Mode::Menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_specs() {
        let mut c = Cases::new();
        c.apply_spec("text=cessna 172,cause=fuel+loc,op=ga,fly=type+similar,phase=arrival,from=1990,to=2010,fatal,imc,night,video,no-incidents,more");
        let f = &c.filter;
        assert_eq!(f.text, "cessna 172");
        assert_eq!(f.causes, Cause::Fuel.bit() | Cause::Loc.bit());
        assert_eq!(f.ops, Op::Ga.bit());
        assert_eq!(f.fly, Fly::InType.bit() | Fly::Similar.bit());
        assert_eq!(f.phases, PhaseGroup::Arrival.bit());
        assert_eq!((f.from, f.to), (19900101, 20101231));
        assert!(f.fatal_only && f.imc_only && f.night_only && f.video_only && !f.incidents && c.more);
        // "all" leaves everything through.
        let mut c = Cases::new();
        c.apply_spec("all");
        assert_eq!(c.filter, Filter::default());
    }

    /// The card's conditions say what the record has and leave out nothing
    /// silently: each line is there, `None` where nothing was recorded.
    #[test]
    fn conditions_from_a_record() {
        let db = Db::get();
        // LAX97FA143: IMC, night (dark), ceiling broken at 6000 ft.
        let r = &db.recs[db.find("LAX97FA143").unwrap() as usize];
        let c = conditions(r);
        assert_eq!(c.len(), 9);
        assert_eq!(c[0].1.as_deref(), Some("IMC (instrument)"));
        assert_eq!(c[1].1.as_deref(), Some("Night, dark"));
        assert_eq!(c[4].1.as_deref(), Some(format!("Broken at {} ft above the ground", menu::thousands(6000.0)).as_str()));
        // ERA23LA191 is flown in a Cessna 172RG, as a similar aircraft.
        let r = &db.recs[db.find("ERA23LA191").unwrap() as usize];
        assert_eq!(plane_for(r).keys[0], "c172");
        assert!(fly_note(r).contains(plane_for(r).name));
    }
}
