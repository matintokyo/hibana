//! Presentation. The simulation lives in `sim`. This file only decides what is
//! visible, and it does not rasterize text or rebuild a hold mark that has not changed.

use std::collections::HashMap;

use crate::atlas::{Art, Glyph};
use crate::audio::Cue;
use crate::draw::{Cam, Frame, Inst, Sky, Sprite, TEX_ARCH, TEX_FAR, TEX_FONT, TEX_MIST, TEX_NEAR, TEX_PROPS, TEX_TILE};
use crate::marks::{self, PlaneVert};
use crate::sim::{Action, Event, Run};

const PIX_X: f32 = 64.0;
const PIX_Z: f32 = 40.0;
const CREAM: [f32; 4] = [0.965, 0.945, 0.906, 1.0];
const GOLD: [f32; 4] = [0.941, 0.839, 0.612, 1.0];
const ROSE: [f32; 4] = [1.0, 0.690, 0.537, 1.0];

const START: u8 = 1;
const HOW: u8 = 2;
const SCORES: u8 = 3;
const NEXT: u8 = 4;
const BACK: u8 = 5;
const MENU: u8 = 6;
const PAUSE: u8 = 7;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Title,
    Play,
    Dying,
    Over,
    Paused,
    Tutorial,
    Scores,
}

struct Act {
    top: [f32; 4],
    bottom: [f32; 4],
    moon: [f32; 4],
    glow: [f32; 4],
    edge: [f32; 4],
    far: [f32; 4],
    near: [f32; 4],
    mist: [f32; 4],
}

fn act_of(gate: i32) -> &'static Act {
    const A: [Act; 4] = [
        Act { top: c(0x0B1224), bottom: c(0x06070E), moon: c(0xF4EEE2), glow: c(0x7896D6), edge: c(0xF0D69C), far: c(0x243656), near: c(0x101624), mist: c(0x9AADD0) },
        Act { top: c(0x071820), bottom: c(0x050E12), moon: c(0xD9F6F0), glow: c(0x4EC8C0), edge: c(0xB8F0E4), far: c(0x12343A), near: c(0x081416), mist: c(0x8ED0C8) },
        Act { top: c(0x140C22), bottom: c(0x090610), moon: c(0xF0E2FF), glow: c(0xA878DC), edge: c(0xE4C8FF), far: c(0x2A1844), near: c(0x120818), mist: c(0xC0A8E0) },
        Act { top: c(0x1C0C0E), bottom: c(0x0C0708), moon: c(0xFFE2CC), glow: c(0xFF7840), edge: c(0xFFC090), far: c(0x3A1814), near: c(0x160A0A), mist: c(0xE0A090) },
    ];
    &A[(gate.rem_euclid(4)) as usize]
}

const fn c(hex: u32) -> [f32; 4] {
    [
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    ]
}

const GEMS: [[f32; 4]; 7] = [
    c(0xF6F1E7), c(0xF0D69C), c(0xFFB089), c(0x9EE7E0), c(0xD7B6F5), c(0xFF9A62), c(0x8FCB9B),
];

const LESSONS: &[(&str, &str, &str)] = &[
    ("The spark", "The spark runs along the stones. One tap veers it to the other side.\n\nStay on the stones. Fall off and the run ends.", "Next"),
    ("Bends", "Tap when the spark is at the middle of the bend.\n\nToo early and it falls off. Too late and it misses the turn.", "Next"),
    ("Score", "Each stone scores 1 times your multiplier. The multiplier starts at x1.\n\nA Perfect is a tap at the middle of a bend. It adds 1 to the multiplier.\n\nA tap too early or too late sets the multiplier back to x1.", "Next"),
    ("Bonuses", "A lantern bend scores 3 times the multiplier. A gem scores 50, and that 50 is not multiplied. All seven colors score 1000 more, then the set clears.\n\nA gate makes the track faster. It does not add points.", "Next"),
    ("Bombs", "A red seal is a bomb. Tap on the stone before it and the spark hops over.\n\nLand on the bomb and the run ends.", "Next"),
    ("Hold & Release", "A Hold & Release line is a chevron, a shaft, and a ring, cut into three stones.\n\nPress on the chevron and keep holding through the shaft. Release on the ring.\n\nLet go early, or pass the chevron without holding, and the line breaks.", "Practice"),
];

pub struct Edges {
    pub down: bool,
    pub up: bool,
    pub pos: [f32; 2],
    pub pos_ok: bool,
    pub escape: bool,
    pub bot: bool,
    pub hidden: bool,
}

struct StoneDraw {
    i: i32,
    x: f32,
    z: f32,
    r: f32,
    line_id: i32,
    lantern: bool,
    bomb: bool,
    gem_color: i32,
    gate_to: i32,
}

struct Btn {
    id: u8,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

#[derive(Clone, Copy)]
struct Bit {
    p: [f32; 2],
    v: [f32; 2],
    life: f32,
    max: f32,
    s: f32,
    c: [f32; 4],
    g: f32,
}

#[derive(Clone)]
struct Floater {
    text: String,
    pos: [f32; 2],
    life: f32,
    max: f32,
    color: [f32; 4],
    size: u16,
}

#[derive(Clone, Copy)]
struct Mote {
    x: f32,
    y: f32,
    sp: f32,
    sc: f32,
    a: f32,
    ph: f32,
}

struct Save {
    best: i32,
    taught: bool,
    taught_jump: bool,
    taught_hold: bool,
    scores: Vec<(i32, u64)>,
}

pub struct Session {
    run: Run,
    phase: Phase,
    time: f32,
    cam_x: f32,
    cam_z: f32,
    cam_zoom: f32,
    anchor_y: f32,
    trauma: f32,
    shake: [f32; 2],
    flash_a: f32,
    score_punch: f32,
    spark_stretch: f32,
    dying_t: f32,
    flip_lock: f32,
    best: i32,
    taught: bool,
    taught_jump: bool,
    taught_hold: bool,
    scores: Vec<(i32, u64)>,
    drill: &'static str,
    lesson: usize,
    lesson_done: bool,
    drill_wait: f32,
    drill_retry: f32,
    final_score: i32,
    final_reason: crate::sim::Death,
    final_perfects: i32,
    final_gate: i32,
    showed_new: bool,
    from_over: bool,
    ignite: HashMap<i32, f32>,
    bits: Vec<Bit>,
    waves: Vec<( [f32; 2], f32, [f32; 4] )>,
    floaters: Vec<Floater>,
    trail: Vec<[f32; 2]>,
    trail_clock: f32,
    trail_a: f32,
    motes: Vec<Mote>,
    marks: Vec<(u64, Vec<PlaneVert>)>,
    buttons: Vec<Btn>,
    glyphs: HashMap<(char, u16), Glyph>,
    heights: HashMap<u16, f32>,
    uv: HashMap<&'static str, [f32; 4]>,
    view_w: f32,
    view_h: f32,
    safe_top: f32,
    safe_bottom: f32,
    rng: u32,
    title_clock: f32,
    title_step: i32,
    title_live: bool,
    gem_glint: [f32; 7],
    catches: Vec<([f32; 2], [f32; 2], usize, f32)>,
    pub perfects_seen: i32,
}

impl Session {
    pub fn new(art: &Art) -> Self {
        let save = load_save();
        let mut session = Self {
            run: Run::new(1, ""),
            phase: Phase::Title,
            time: 0.0,
            cam_x: 0.0,
            cam_z: 0.0,
            cam_zoom: 0.75,
            anchor_y: 0.64,
            trauma: 0.0,
            shake: [0.0, 0.0],
            flash_a: 0.0,
            score_punch: 1.0,
            spark_stretch: 0.0,
            dying_t: 0.0,
            flip_lock: 0.0,
            best: save.best,
            taught: save.taught,
            taught_jump: save.taught_jump,
            taught_hold: save.taught_hold,
            scores: save.scores,
            drill: "",
            lesson: 0,
            lesson_done: false,
            drill_wait: 0.0,
            drill_retry: 0.0,
            final_score: 0,
            final_reason: crate::sim::Death::Edge,
            final_perfects: 0,
            final_gate: 1,
            showed_new: false,
            from_over: false,
            ignite: HashMap::new(),
            bits: Vec::new(),
            waves: Vec::new(),
            floaters: Vec::new(),
            trail: Vec::new(),
            trail_clock: 0.0,
            trail_a: 0.0,
            motes: Vec::new(),
            marks: Vec::new(),
            buttons: Vec::new(),
            glyphs: art.glyphs.clone(),
            heights: art.line_height.clone(),
            uv: art.prop_uv.clone(),
            view_w: 402.0,
            view_h: 874.0,
            safe_top: 0.0,
            safe_bottom: 0.0,
            rng: 1,
            title_clock: 0.0,
            title_step: 0,
            title_live: false,
            gem_glint: [0.0; 7],
            catches: Vec::new(),
            perfects_seen: 0,
        };
        session.snap();
        let mut s = 1u32;
        for _ in 0..18 {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = |n: u32| (s.wrapping_mul(n | 1) >> 8) as f32 / (1u32 << 24) as f32;
            session.motes.push(Mote {
                x: r(3),
                y: r(5) * 0.62,
                sp: 0.006 + r(7) * 0.012,
                sc: 0.08 + r(9) * 0.14,
                a: 0.12 + r(11) * 0.26,
                ph: r(13) * 6.28,
            });
        }
        session
    }

    pub fn set_safe(&mut self, top: f32, bottom: f32) {
        self.safe_top = top;
        self.safe_bottom = bottom;
    }

    pub fn alive(&self) -> bool {
        self.run.alive
    }

    pub fn score(&self) -> i32 {
        self.run.score
    }

    pub fn perfects(&self) -> i32 {
        self.perfects_seen
    }

    pub fn update(&mut self, dt: f32, input: &Edges) -> Vec<Cue> {
        let mut cues = Vec::new();
        self.time += dt;
        self.flip_lock = (self.flip_lock - dt).max(0.0);
        self.update_anchor(dt);
        self.trauma = (self.trauma - dt * 1.65).max(0.0);
        let mag = self.trauma * self.trauma * 18.0;
        self.shake = [self.rand() * 2.0 - 1.0, self.rand() * 2.0 - 1.0];
        self.shake[0] *= mag;
        self.shake[1] *= mag;
        if input.hidden && self.phase == Phase::Play {
            self.phase = Phase::Paused;
            cues.push(Cue::Pause);
        }
        if input.escape {
            match self.phase {
                Phase::Tutorial | Phase::Scores => self.leave_sheet(&mut cues),
                Phase::Play => {
                    self.phase = Phase::Paused;
                    cues.push(Cue::Pause);
                }
                Phase::Paused => {
                    self.phase = Phase::Play;
                    cues.push(Cue::BeginRun);
                }
                _ => {}
            }
        }
        if input.down {
            self.on_press(input, &mut cues);
        }
        if input.up && (self.phase == Phase::Play || self.drilling()) {
            self.run.set_holding(false);
        }
        if input.bot && self.phase == Phase::Title && self.time > 0.4 {
            self.start_run(&mut cues);
        }
        if (self.phase == Phase::Play || self.drilling()) && !input.hidden {
            if input.bot && self.phase == Phase::Play {
                self.run.bot_tick(dt);
            }
            let events = self.run.step(dt);
            self.consume(events, &mut cues);
            self.trace(dt);
            if self.drilling() {
                self.advance_drill(dt, &mut cues);
            }
        } else if self.phase == Phase::Dying {
            self.dying_t += dt;
            if self.dying_t >= 0.70 {
                self.reveal(&mut cues);
            }
        }
        if self.phase != Phase::Dying {
            self.follow(dt);
        }
        self.decay(dt);
        self.title_music(dt, &mut cues);
        self.sync_mood(&mut cues);
        cues
    }

    pub fn paint(&mut self, frame: &mut Frame, w: f32, h: f32) {
        self.view_w = w.max(1.0);
        self.view_h = h.max(1.0);
        frame.clear();
        self.buttons.clear();
        let act = act_of(self.run.gate);
        let anchor = [w * 0.5, h * self.anchor_y];
        frame.cam = Cam {
            view: [w, h],
            cam_xz: [self.cam_x, self.cam_z],
            pix: [PIX_X, PIX_Z],
            anchor,
            shake: self.shake,
            zoom_pad: [self.cam_zoom, 0.0],
        };
        let drift = 0.86 + (self.time * 0.05).sin() * 0.008;
        frame.sky = Sky {
            resolution: [w, h],
            time: self.time,
            pad0: 0.0,
            top: act.top,
            bottom: act.bottom,
            moon: act.moon,
            glow: act.glow,
            moon_center: [drift, 0.072],
            moon_radius: 0.019,
            grain: 0.008,
        };
        frame.act = (self.run.gate.rem_euclid(4)) as usize;
        self.paint_backdrop(frame, act);
        self.paint_stones(frame, act);
        self.paint_arches(frame);
        self.paint_marks(frame);
        self.paint_trail(frame);
        self.paint_spark(frame);
        self.paint_fx(frame);
        self.paint_hud(frame, act);
    }

    fn on_press(&mut self, input: &Edges, cues: &mut Vec<Cue>) {
        let pos = input.pos;
        match self.phase {
            Phase::Title => match self.hit(pos) {
                Some(START) => self.start_run(cues),
                Some(HOW) => {
                    self.phase = Phase::Tutorial;
                    self.lesson = 0;
                    self.lesson_done = false;
                    self.drill = "";
                }
                Some(SCORES) => self.phase = Phase::Scores,
                _ => {}
            },
            Phase::Scores => {
                if self.hit(pos) == Some(BACK) {
                    self.leave_sheet(cues);
                }
            }
            Phase::Tutorial => {
                if self.drill.is_empty() {
                    if self.hit(pos) == Some(BACK) {
                        self.card_back(cues);
                    } else {
                        self.card_next(cues);
                    }
                } else if self.hit(pos) == Some(MENU) {
                    self.leave_sheet(cues);
                } else {
                    self.try_action(cues);
                }
            }
            Phase::Play => {
                if self.hit(pos) == Some(PAUSE) {
                    self.phase = Phase::Paused;
                    cues.push(Cue::Pause);
                } else {
                    self.try_action(cues);
                }
            }
            Phase::Paused => {
                self.phase = Phase::Play;
            }
            Phase::Over => match self.hit(pos) {
                Some(START) => self.start_run(cues),
                Some(SCORES) => {
                    self.from_over = true;
                    self.phase = Phase::Scores;
                }
                Some(HOW) => {
                    self.from_over = true;
                    self.phase = Phase::Tutorial;
                    self.lesson = 0;
                    self.lesson_done = false;
                    self.drill = "";
                }
                _ => {}
            },
            Phase::Dying => {}
        }
    }

    fn try_action(&mut self, cues: &mut Vec<Cue>) {
        self.run.set_holding(true);
        match self.run.press() {
            Action::Flip => {
                if self.flip_lock > 0.0 {
                    self.run.cancel_flip();
                    return;
                }
                self.flip_lock = 0.055;
                cues.push(Cue::Tap);
                self.spark_stretch = self.spark_stretch.max(0.1);
            }
            Action::Hop => self.spark_stretch = self.spark_stretch.max(0.18),
            Action::Line => {
                self.spark_stretch = self.spark_stretch.max(0.08);
                cues.push(Cue::LineBegin);
            }
            Action::None => {}
        }
    }

    fn start_run(&mut self, cues: &mut Vec<Cue>) {
        let seed = now_ms();
        self.run = Run::new(seed, "");
        self.drill = "";
        self.phase = Phase::Play;
        self.from_over = false;
        self.flash_a = self.flash_a.max(0.12);
        self.clear_fx();
        self.snap();
        self.title_live = false;
        cues.push(Cue::BeginRun);
        store_save(&self.save_now());
    }

    fn show_title(&mut self, cues: &mut Vec<Cue>) {
        let was = self.run.tutorial;
        self.phase = Phase::Title;
        self.from_over = false;
        self.drill = "";
        self.lesson = 0;
        self.lesson_done = false;
        if was {
            self.run = Run::new(now_ms(), "");
            self.clear_fx();
            self.snap();
        }
        self.title_live = false;
        cues.push(Cue::Title);
    }

    fn card_next(&mut self, cues: &mut Vec<Cue>) {
        if self.lesson_done || (self.from_over && self.lesson + 1 >= LESSONS.len()) {
            self.leave_sheet(cues);
            return;
        }
        if self.lesson + 1 < LESSONS.len() {
            self.lesson += 1;
            return;
        }
        self.begin_drill("turn", cues);
    }

    fn card_back(&mut self, cues: &mut Vec<Cue>) {
        if self.lesson > 0 && !self.lesson_done {
            self.lesson -= 1;
            return;
        }
        self.leave_sheet(cues);
    }

    fn leave_sheet(&mut self, cues: &mut Vec<Cue>) {
        if self.from_over {
            self.from_over = false;
            self.phase = Phase::Over;
            self.drill = "";
            self.lesson = 0;
            self.lesson_done = false;
            self.title_live = false;
            return;
        }
        self.show_title(cues);
    }

    fn begin_drill(&mut self, kind: &'static str, cues: &mut Vec<Cue>) {
        self.drill = kind;
        self.drill_wait = 0.0;
        self.drill_retry = 0.0;
        self.phase = Phase::Tutorial;
        self.run = Run::new(1, kind);
        self.clear_fx();
        self.snap();
        self.title_live = false;
        cues.push(Cue::BeginRun);
    }

    fn advance_drill(&mut self, dt: f32, cues: &mut Vec<Cue>) {
        self.drill_retry = (self.drill_retry - dt).max(0.0);
        if !self.run.drill_passed() {
            return;
        }
        self.drill_wait += dt;
        if self.drill_wait >= 0.65 {
            let next = match self.drill {
                "turn" => "bomb",
                "bomb" => "line",
                _ => "",
            };
            if next.is_empty() {
                self.lesson_done = true;
                self.drill = "";
            } else {
                self.begin_drill(next, cues);
            }
        }
    }

    fn fail_drill(&mut self, cues: &mut Vec<Cue>) {
        let kind = self.drill;
        self.run = Run::new(1, kind);
        self.clear_fx();
        self.snap();
        self.drill_wait = 0.0;
        self.drill_retry = 1.6;
        self.trauma = 0.35;
        self.flash_a = self.flash_a.max(0.28);
        cues.push(Cue::Die);
        cues.push(Cue::BeginRun);
    }

    fn consume(&mut self, events: Vec<Event>, cues: &mut Vec<Cue>) {
        for event in events {
            match event {
                Event::Land { index, corner, .. } => {
                    cues.push(Cue::Stone { index, gate: self.run.gate });
                    self.ignite.insert(index, 1.0);
                    self.spark_stretch = self.spark_stretch.max(0.12);
                    self.score_punch = self.score_punch.max(1.06);
                    if corner && !self.taught && self.phase == Phase::Play {
                        self.taught = true;
                        store_save(&self.save_now());
                    }
                }
                Event::Perfect { combo, x, z } => {
                    self.perfects_seen += 1;
                    cues.push(Cue::Perfect { combo });
                    self.score_punch = self.score_punch.max(1.18);
                    self.trauma = self.trauma.max(0.16);
                    self.flash_a = self.flash_a.max(0.06);
                    let at = self.project(x, z);
                    self.floater("PERFECT", [at[0], at[1] - 34.0], GOLD, 26);
                    self.burst(at, 8, GOLD, 110.0);
                    self.waves.push((at, 0.36, GOLD));
                }
                Event::Near { x, z } => {
                    self.trauma = self.trauma.max(0.34);
                    let at = self.project(x, z);
                    self.floater("CLOSE", [at[0], at[1] - 28.0], ROSE, 22);
                }
                Event::Break => {}
                Event::Gem { x, z, color, fresh, set } => {
                    cues.push(Cue::Gem);
                    self.score_punch = self.score_punch.max(1.12);
                    let at = self.project(x, z);
                    let tint = GEMS[color.clamp(0, 6) as usize];
                    self.floater("+50", [at[0], at[1] - 42.0], tint, 22);
                    self.burst(at, 7, tint, 90.0);
                    if fresh {
                        let socket = self.socket_at(color as usize);
                        self.catches.push((at, socket, color as usize, 0.0));
                    }
                    if set {
                        cues.push(Cue::GemSet);
                        self.score_punch = self.score_punch.max(1.28);
                        self.flash_a = self.flash_a.max(0.22);
                        self.trauma = self.trauma.max(0.2);
                        self.floater("+1000", [at[0], at[1] - 78.0], GOLD, 32);
                    }
                }
                Event::Hop { .. } => {
                    cues.push(Cue::Hop);
                    if !self.taught_jump && self.phase == Phase::Play {
                        self.taught_jump = true;
                        store_save(&self.save_now());
                    }
                }
                Event::Line { x, z } => {
                    cues.push(Cue::LineClear);
                    self.score_punch = self.score_punch.max(1.08);
                    let _ = (x, z);
                    if !self.taught_hold && self.phase == Phase::Play {
                        self.taught_hold = true;
                        store_save(&self.save_now());
                    }
                }
                Event::Lantern { x, z } => {
                    cues.push(Cue::Lantern);
                    self.score_punch = self.score_punch.max(1.14);
                    let at = self.project(x, z);
                    self.floater("+2", [at[0], at[1] - 18.0], GOLD, 22);
                }
                Event::Gate { gate, x, z } => {
                    cues.push(Cue::Gate);
                    self.flash_a = self.flash_a.max(0.14);
                    self.score_punch = self.score_punch.max(1.1);
                    let at = self.project(x, z);
                    self.floater(&format!("GATE {gate}"), [at[0], at[1] - 78.0], act_of(self.run.gate).edge, 26);
                }
                Event::Die { reason } => {
                    if self.drilling() {
                        self.fail_drill(cues);
                    } else if self.phase == Phase::Play {
                        self.phase = Phase::Dying;
                        self.dying_t = 0.0;
                        self.final_score = self.run.score;
                        self.final_reason = reason;
                        self.final_perfects = self.run.perfects;
                        self.final_gate = self.run.gate + 1;
                        self.trauma = 0.92;
                        self.flash_a = 0.62;
                        let at = self.project(self.run.px, self.run.pz);
                        self.burst(at, 26, c(0xFFB060), 220.0);
                        cues.push(Cue::Die);
                    }
                }
            }
        }
    }

    fn reveal(&mut self, cues: &mut Vec<Cue>) {
        let previous = self.best;
        if self.final_score > 0 {
            self.scores.push((self.final_score, now_ms() / 1000));
            self.scores.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
            self.scores.truncate(10);
            self.best = self.scores.first().map(|s| s.0).unwrap_or(self.best);
        }
        self.showed_new = self.final_score > previous && self.final_score > 0;
        store_save(&self.save_now());
        if self.showed_new {
            cues.push(Cue::Fanfare);
        }
        self.run = Run::new(now_ms(), "");
        self.clear_fx();
        self.snap();
        self.anchor_y = 0.46;
        self.phase = Phase::Over;
        self.flash_a = self.flash_a.max(0.22);
    }

    fn title_music(&mut self, dt: f32, cues: &mut Vec<Cue>) {
        let menu = matches!(self.phase, Phase::Title | Phase::Scores) || (self.phase == Phase::Tutorial && self.drill.is_empty());
        if !menu {
            self.title_live = false;
            return;
        }
        if !self.title_live {
            self.title_live = true;
            self.title_clock = 0.0;
            self.title_step = 1;
            cues.push(Cue::Title);
            return;
        }
        self.title_clock += dt;
        let hop = 1.0 / 2.22;
        if self.title_clock < hop {
            return;
        }
        self.title_clock %= hop;
        cues.push(Cue::Stone { index: self.title_step, gate: 0 });
        self.title_step = (self.title_step + 1) % 16;
    }

    fn sync_mood(&mut self, _cues: &mut [Cue]) {}

    fn decay(&mut self, dt: f32) {
        self.score_punch += (1.0 - self.score_punch) * (1.0 - (-12.0 * dt).exp());
        self.spark_stretch += (0.0 - self.spark_stretch) * (1.0 - (-9.0 * dt).exp());
        self.flash_a = (self.flash_a - dt * 2.4).max(0.0);
        self.ignite.retain(|_, v| {
            *v = (*v - dt * 2.6).max(0.0);
            *v > 0.0
        });
        for g in &mut self.gem_glint {
            *g = (*g - dt * 2.2).max(0.0);
        }
        let mut i = 0;
        while i < self.bits.len() {
            self.bits[i].life -= dt;
            self.bits[i].v[1] += self.bits[i].g * dt;
            self.bits[i].p[0] += self.bits[i].v[0] * dt;
            self.bits[i].p[1] += self.bits[i].v[1] * dt;
            if self.bits[i].life <= 0.0 {
                self.bits.swap_remove(i);
            } else {
                i += 1;
            }
        }
        self.waves.retain_mut(|w| {
            w.1 -= dt;
            w.1 > 0.0
        });
        for f in &mut self.floaters {
            f.life -= dt;
            f.pos[1] -= 42.0 * dt;
        }
        self.floaters.retain(|f| f.life > 0.0);
        for c in &mut self.catches {
            c.3 += dt / 0.46;
        }
        self.catches.retain(|c| c.3 < 1.0);
        if self.phase == Phase::Play || self.drilling() {
            self.trail_a = 1.0;
        } else {
            self.trail_a = (self.trail_a - dt * 1.6).max(0.0);
        }
    }

    fn trace(&mut self, dt: f32) {
        self.trail_clock += dt;
        if self.trail.is_empty() || self.trail_clock >= 0.012 {
            self.trail_clock = 0.0;
            self.trail.push([self.run.px, self.run.pz]);
            if self.trail.len() > 20 {
                self.trail.remove(0);
            }
        }
    }

    fn clear_fx(&mut self) {
        self.ignite.clear();
        self.bits.clear();
        self.waves.clear();
        self.floaters.clear();
        self.trail.clear();
        self.marks.clear();
        self.catches.clear();
    }

    fn snap(&mut self) {
        self.cam_x = self.run.px;
        self.cam_z = self.run.pz + 0.25;
        self.cam_zoom = self.desired_zoom();
    }

    fn follow(&mut self, dt: f32) {
        let kx = 1.0 - (-9.0 * dt).exp();
        let kz = 1.0 - (-7.5 * dt).exp();
        self.cam_x += (self.run.px - self.cam_x) * kx;
        self.cam_z += (self.run.pz + 0.25 - self.cam_z) * kz;
        let target = self.desired_zoom();
        let rate = if target < self.cam_zoom { 2.4 } else { 0.7 };
        self.cam_zoom += (target - self.cam_zoom) * (1.0 - (-rate * dt).exp());
    }

    fn desired_zoom(&self) -> f32 {
        let fit = self.zoom_to_fit();
        if fit >= 0.71 { 0.75 } else { fit.max(0.60) }
    }

    fn zoom_to_fit(&self) -> f32 {
        let half = self.view_w * 0.5 - 28.0;
        let mut max_dx = 1.2_f32;
        if self.run.platforms.is_empty() {
            return 0.75;
        }
        let last = (self.run.platforms.len() as i32 - 1).min(self.run.next_index + 8);
        let first = (self.run.next_index - 1).max(0);
        for i in first..=last {
            let p = &self.run.platforms[i as usize];
            max_dx = max_dx.max((p.x - self.run.px).abs());
            if let Some(alt) = &p.alt {
                max_dx = max_dx.max((alt.x - self.run.px).abs());
            }
        }
        let need = max_dx * PIX_X + 80.0;
        half / need.max(1.0)
    }

    fn update_anchor(&mut self, dt: f32) {
        if self.phase == Phase::Dying {
            return;
        }
        let target = match self.phase {
            Phase::Title => 0.64,
            Phase::Tutorial if self.drill.is_empty() => 0.70,
            Phase::Over | Phase::Scores => 0.46,
            _ => 0.62,
        };
        self.anchor_y += (target - self.anchor_y) * (1.0 - (-5.0 * dt).exp());
    }

    fn project(&self, x: f32, z: f32) -> [f32; 2] {
        let anchor = [self.view_w * 0.5, self.view_h * self.anchor_y];
        [
            (x - self.cam_x) * PIX_X * self.cam_zoom + anchor[0] + self.shake[0],
            -(z - self.cam_z) * PIX_Z * self.cam_zoom + anchor[1] + self.shake[1],
        ]
    }

    fn distance_fade(&self, ahead: f32) -> f32 {
        if ahead > 7.2 {
            (1.0 - (ahead - 7.2) / 3.4).clamp(0.0, 1.0)
        } else if ahead < -1.5 {
            ((ahead + 3.1) / 1.6).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    fn sky_cutoff(&self) -> f32 {
        match self.phase {
            Phase::Title | Phase::Scores => 0.30,
            Phase::Tutorial if self.drill.is_empty() => 0.30,
            Phase::Play | Phase::Paused | Phase::Dying => 0.15,
            Phase::Tutorial => 0.15,
            Phase::Over => 0.04,
        }
    }

    fn sky_band(&self, screen_y: f32) -> f32 {
        let limit = self.view_h * self.sky_cutoff();
        if screen_y >= limit + 54.0 {
            1.0
        } else {
            ((screen_y - limit) / 54.0).clamp(0.0, 1.0)
        }
    }

    fn paint_backdrop(&mut self, frame: &mut Frame, act: &Act) {
        self.ridges(frame, false, act.far, self.view_h * 0.40, self.view_h - self.view_h * 0.52 - self.view_h * 0.10, 16.0);
        self.ridges(frame, true, act.near, self.view_h * 0.52, self.view_h - self.view_h * 0.52, 30.0);
        let mist_c = [act.mist[0], act.mist[1], act.mist[2], 0.16];
        let mw = self.view_w * 1.35;
        self.sprite(&mut frame.back, TEX_MIST, false, [self.view_w * 0.5 + (self.time * 0.15).sin() * 12.0, self.view_h * 0.82], [mw, mw * 0.28], [0.0, 0.0, 1.0, 1.0], mist_c, 0.0, 0.0, 0.0);
        let motes = self.motes.clone();
        for mote in &motes {
            let x = (mote.x + mote.sp * self.time).fract();
            let y = mote.y + (self.time * 0.6 + mote.ph).sin() * 0.008;
            let tw = 0.65 + 0.35 * (self.time * 1.4 + mote.ph).sin();
            let a = mote.a * tw;
            if a < 0.02 {
                continue;
            }
            let sc = mote.sc * 64.0;
            self.sprite(&mut frame.back, TEX_PROPS, true, [x * self.view_w, y * self.view_h], [sc, sc], self.prop("mote"), [1.0, 0.93, 0.84, a], 0.0, 0.0, 0.0);
        }
    }

    fn ridges(&mut self, frame: &mut Frame, near: bool, tint: [f32; 4], height: f32, y: f32, parallax: f32) {
        let tex_w = if near { 2048.0 } else { 2048.0 };
        let tex_h = if near { 480.0 } else { 420.0 };
        let scale_y = height / tex_h;
        let width = tex_w * scale_y;
        let span = (width - 8.0).max(1.0);
        let mut scroll = (self.cam_x * parallax) % span;
        if scroll < 0.0 {
            scroll += span;
        }
        let tex = if near { TEX_NEAR } else { TEX_FAR };
        let mut i = 0.0;
        while -scroll + span * i - 24.0 < self.view_w + width {
            let x = -scroll + span * i - 24.0;
            if x + width > -8.0 {
                // The art is top-left anchored in the original. Center it.
                self.sprite(&mut frame.back, tex, false, [x + width * 0.5, y + height * 0.5], [width, height], [0.0, 0.0, 1.0, 1.0], tint, 0.0, 0.0, 0.0);
            }
            i += 1.0;
            if i > 4.0 {
                break;
            }
        }
    }

    fn paint_stones(&mut self, frame: &mut Frame, act: &Act) {
        if self.run.platforms.is_empty() {
            return;
        }
        let first = (self.run.next_index - 5).max(0);
        let last = (self.run.platforms.len() as i32 - 1).min(self.run.next_index + 13);
        let mut stones: Vec<(i32, bool)> = Vec::new();
        for i in first..=last {
            stones.push((i, false));
            if self.run.platforms[i as usize].alt.is_some() {
                stones.push((i, true));
            }
        }
        // Farther stones first so nearer ones cover them.
        stones.sort_by(|a, b| {
            let za = self.stone(a.0, a.1).z;
            let zb = self.stone(b.0, b.1).z;
            zb.partial_cmp(&za).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (i, alt) in stones {
            let draw = {
                let p = self.stone(i, alt);
                StoneDraw { i: p.i, x: p.x, z: p.z, r: p.r, line_id: p.line_id, lantern: p.lantern, bomb: p.bomb, gem_color: p.gem_color, gate_to: p.gate_to }
            };
            let at = self.project(draw.x, draw.z);
            let ahead = draw.z - self.run.pz;
            let mut fade = self.distance_fade(ahead) * self.sky_band(at[1]);
            if draw.gate_to > 0 && ahead > -0.4 {
                fade = fade.max(0.92);
            }
            if fade < 0.02 {
                continue;
            }
            let hot = self.ignite.get(&draw.i).copied().unwrap_or(0.0);
            let pop = 1.0 + 0.075 * hot;
            let s = 0.25 * draw.r * self.cam_zoom * pop;
            let tw = 512.0 * s;
            let th = 320.0 * s;
            self.sprite(&mut frame.back, TEX_PROPS, false, [at[0], at[1] + 16.0 * self.cam_zoom], [tw * 1.25, th * 0.62], self.prop("shadow"), [0.0, 0.0, 0.0, 0.40 * fade], 0.0, 0.0, 0.0);
            let quiet = if draw.line_id != 0 { 1.0 } else { 0.0 };
            let mode = if draw.line_id != 0 { 1.0 } else { 0.0 };
            self.sprite(&mut frame.back, TEX_TILE, false, at, [tw, th], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, fade], 0.0, quiet, mode);
            self.paint_stone_extras(frame, act, &draw, at, ahead, fade, hot);
        }
    }

    fn paint_stone_extras(&mut self, frame: &mut Frame, act: &Act, p: &StoneDraw, at: [f32; 2], ahead: f32, fade: f32, hot: f32) {
        let mut telegraph: f32 = 0.0;
        if p.lantern {
            telegraph = telegraph.max(0.55 + 0.25 * (self.time * 3.2).sin());
        }
        let bomb_live = p.bomb && p.i >= self.run.next_index;
        let bomb_done = p.bomb && p.i < self.run.next_index;
        if bomb_live {
            telegraph = telegraph.max(0.82 + 0.18 * (self.time * 4.2 + p.i as f32).sin());
        } else if bomb_done {
            telegraph = telegraph.max(0.62 + 0.16 * (self.time * 3.4 + p.i as f32).sin());
        }
        let mut edge = act.edge;
        if p.lantern {
            edge = c(0xFFD0A4);
        }
        if bomb_live {
            edge = c(0xFF3B2A);
        } else if bomb_done {
            edge = c(0x3DDC7A);
        }
        let mut glow_a = (telegraph + hot * 0.85).clamp(0.0, 1.0) * fade;
        if bomb_live && ahead > 0.0 {
            glow_a = glow_a.max(telegraph * self.sky_band(at[1]));
        }
        if glow_a > 0.04 {
            let mut gs = 0.62;
            if p.lantern { gs = 0.85; }
            if bomb_live { gs = 0.95; } else if bomb_done { gs = 0.9; }
            gs *= self.cam_zoom * (1.0 + hot * 0.25);
            let col = [edge[0], edge[1], edge[2], glow_a];
            self.sprite(&mut frame.back, TEX_PROPS, true, [at[0], at[1] - 2.0], [256.0 * gs, 256.0 * gs * 0.72], self.prop("glow"), col, 0.0, 0.0, 0.0);
        }
        if p.gem_color >= 0 && p.i >= self.run.next_index {
            let tint = GEMS[p.gem_color.clamp(0, 6) as usize];
            let bob = (self.time * 2.6 + p.i as f32).sin() * 2.6;
            let gem_at = [at[0], at[1] - 30.0 * self.cam_zoom + bob];
            let gem_fade = if ahead > 0.0 { self.sky_band(at[1]) } else { fade };
            let gscl = 0.40 * self.cam_zoom;
            let rot = (self.time * 0.7 + p.i as f32).sin() * 0.12;
            self.sprite(&mut frame.back, TEX_PROPS, true, gem_at, [256.0 * 0.72 * self.cam_zoom, 256.0 * 0.72 * self.cam_zoom], self.prop("glow"), [tint[0], tint[1], tint[2], 0.62 * gem_fade], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, false, gem_at, [192.0 * gscl, 192.0 * gscl], self.prop("gem"), [tint[0], tint[1], tint[2], gem_fade], rot, 0.0, 0.0);
        }
        if p.bomb {
            let pulse = 0.82 + 0.18 * (self.time * 4.2 + p.i as f32).sin();
            let bomb_fade = if ahead > 0.0 { self.sky_band(at[1]) } else { fade };
            let name = if bomb_done { "bomb_clear" } else { "bomb" };
            let sc = 0.52 * self.cam_zoom;
            if bomb_done {
                self.sprite(&mut frame.back, TEX_PROPS, true, [at[0], at[1] - 2.0], [256.0 * 1.75 * self.cam_zoom * pulse, 256.0 * 1.3 * self.cam_zoom * pulse], self.prop("glow"), [0.15, 1.0, 0.35, bomb_fade], 0.0, 0.0, 0.0);
            } else {
                self.sprite(&mut frame.back, TEX_PROPS, true, [at[0], at[1] - 2.0], [256.0 * 1.55 * self.cam_zoom * pulse, 256.0 * 1.15 * self.cam_zoom * pulse], self.prop("glow"), [1.0, 0.16, 0.05, bomb_fade], 0.0, 0.0, 0.0);
            }
            self.sprite(&mut frame.back, TEX_PROPS, false, at, [192.0 * sc, 192.0 * sc], self.prop(name), [1.0, 1.0, 1.0, bomb_fade], 0.0, 0.0, 0.0);
        }
    }

    fn paint_arches(&mut self, frame: &mut Frame) {
        if self.run.platforms.is_empty() {
            return;
        }
        let first = (self.run.next_index - 3).max(0);
        let last = (self.run.platforms.len() as i32 - 1).min(self.run.next_index + 16);
        let mut shown = 0;
        for i in first..=last {
            let (gate_to, x, z, r) = {
                let p = &self.run.platforms[i as usize];
                (p.gate_to, p.x, p.z, p.r)
            };
            if gate_to <= 0 {
                continue;
            }
            if shown >= 4 {
                break;
            }
            let at = self.project(x, z);
            let ahead = z - self.run.pz;
            let fade = if ahead > 13.5 {
                (1.0 - (ahead - 13.5) / 2.5).clamp(0.0, 1.0)
            } else if ahead < -1.2 {
                ((ahead + 2.4) / 1.2).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if fade < 0.02 {
                continue;
            }
            let sc = 0.295 * r * self.cam_zoom;
            self.sprite(&mut frame.back, TEX_ARCH, false, [at[0], at[1] - 88.0 * sc], [880.0 * sc, 720.0 * sc], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, fade], 0.0, 0.0, 0.0);
            let number_at = [at[0], at[1] + (252.0 - 448.0) * sc];
            self.text(&mut frame.back, &format!("{}", gate_to + 1), 20, number_at[0], number_at[1] - 12.0, [CREAM[0], CREAM[1], CREAM[2], fade], 1, 1.0);
            shown += 1;
        }
    }

    fn paint_marks(&mut self, frame: &mut Frame) {
        if self.run.platforms.is_empty() {
            return;
        }
        let first = (self.run.next_index - 8).max(0) as usize;
        let last = ((self.run.platforms.len() as i32 - 1).min(self.run.next_index + 20).max(0)) as usize;
        let mut ids: Vec<i32> = Vec::new();
        for p in &self.run.platforms[first..=last.min(self.run.platforms.len() - 1)] {
            if p.line_id != 0 && !ids.contains(&p.line_id) {
                ids.push(p.line_id);
            }
        }
        let mut slot = 0;
        for id in ids {
            let mut slots: [Option<usize>; 3] = [None; 3];
            for (i, p) in self.run.platforms.iter().enumerate().take(last + 1).skip(first) {
                if p.line_id == id && (0..3).contains(&p.line_at) {
                    slots[p.line_at as usize] = Some(i);
                }
            }
            let (Some(a), Some(b), Some(c)) = (slots[0], slots[1], slots[2]) else { continue };
            let zs = [self.run.platforms[a].z, self.run.platforms[b].z, self.run.platforms[c].z];
            let end_i = self.run.platforms[c].i;
            let pz = self.run.pz;
            let next = self.run.next_index;
            let held = self.run.line_hold == id;
            let mut fade = 0.0;
            for z in zs {
                fade += self.distance_fade(z - pz);
            }
            fade /= 3.0;
            if fade < 0.05 {
                continue;
            }
            let cleared = end_i < next;
            let stamp = ((id as u64) << 16) | ((held as u64) << 8) | ((cleared as u64) << 4) | (fade * 40.0).round() as u64;
            if slot < self.marks.len() && self.marks[slot].0 == stamp {
                frame.plane.extend_from_slice(&self.marks[slot].1);
            } else {
                let mesh = {
                let refs = [&self.run.platforms[a], &self.run.platforms[b], &self.run.platforms[c]];
                marks::paint(refs, fade, held, cleared)
            };
                frame.plane.extend_from_slice(&mesh);
                if slot < self.marks.len() {
                    self.marks[slot] = (stamp, mesh);
                } else {
                    self.marks.push((stamp, mesh));
                }
            }
            slot += 1;
        }
    }

    fn paint_trail(&mut self, frame: &mut Frame) {
        if self.trail_a < 0.02 || self.trail.len() < 2 {
            return;
        }
        let mut pts: Vec<[f32; 2]> = self.trail.iter().map(|p| self.project(p[0], p[1])).collect();
        if self.phase != Phase::Dying {
            pts.push(self.project(self.run.px, self.run.pz));
        }
        let width = 16.0 * self.cam_zoom;
        let core = 3.4 * self.cam_zoom;
        self.ribbon(frame, &pts, width, [1.0, 0.55, 0.22, 0.35 * self.trail_a]);
        self.ribbon(frame, &pts, core, [1.0, 0.92, 0.75, 0.9 * self.trail_a]);
    }

    fn ribbon(&mut self, frame: &mut Frame, pts: &[[f32; 2]], width: f32, color: [f32; 4]) {
        for w in pts.windows(2) {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if len < 0.5 {
                continue;
            }
            let ang = d[1].atan2(d[0]);
            let mid = [(w[0][0] + w[1][0]) * 0.5, (w[0][1] + w[1][1]) * 0.5];
            self.sprite(&mut frame.back, TEX_PROPS, true, mid, [len, width], self.prop("white"), color, ang, 0.0, 0.0);
        }
    }

    fn paint_spark(&mut self, frame: &mut Frame) {
        let at = if self.phase == Phase::Dying {
            let t = self.dying_t;
            let base = self.project(self.run.px, self.run.pz);
            [base[0], base[1] + t * t * 400.0]
        } else {
            let bob = (self.time * 5.0).sin() * 3.0 * self.cam_zoom;
            let lift = self.run.hop_lift() * 52.0 * self.cam_zoom;
            let p = self.project(self.run.px, self.run.pz);
            [p[0], p[1] - 14.0 * self.cam_zoom + bob - lift]
        };
        let fade = if self.phase == Phase::Dying {
            (1.0 - (self.dying_t - 0.08).max(0.0) / 0.55).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if fade < 0.02 {
            return;
        }
        let hs = 0.62 * self.cam_zoom * (1.0 + self.spark_stretch);
        self.sprite(&mut frame.front, TEX_PROPS, true, [at[0], at[1] + 2.0], [256.0 * hs, 256.0 * hs], self.prop("glow"), [1.0, 0.52, 0.2, 0.72 * fade], 0.0, 0.0, 0.0);
        let sc = 0.27 * self.cam_zoom * fade;
        let rot = (self.time * 1.4).sin() * 0.08;
        self.sprite(
            &mut frame.front,
            TEX_PROPS,
            false,
            at,
            [256.0 * sc * (1.0 + self.spark_stretch), 256.0 * sc * (1.0 - self.spark_stretch * 0.65)],
            self.prop("spark"),
            [1.0, 1.0, 1.0, fade],
            rot,
            0.0,
            0.0,
        );
    }

    fn paint_fx(&mut self, frame: &mut Frame) {
        let bits = self.bits.clone();
        for bit in &bits {
            let u = (bit.life / bit.max).clamp(0.0, 1.0);
            let s = bit.s * u * 64.0;
            let col = [bit.c[0], bit.c[1], bit.c[2], u];
            self.sprite(&mut frame.front, TEX_PROPS, true, bit.p, [s, s], self.prop("mote"), col, 0.0, 0.0, 0.0);
        }
        let waves = self.waves.clone();
        for wave in &waves {
            let u = 1.0 - wave.1 / 0.36;
            let s = (0.18 + (1.15 - 0.18) * u) * self.cam_zoom * 256.0;
            let col = [wave.2[0], wave.2[1], wave.2[2], (wave.1 / 0.36).clamp(0.0, 1.0)];
            self.sprite(&mut frame.front, TEX_PROPS, true, wave.0, [s, s], self.prop("ring"), col, 0.0, 0.0, 0.0);
        }
        let floaters = self.floaters.clone();
        for floater in &floaters {
            let a = (floater.life / floater.max).clamp(0.0, 1.0);
            let col = [floater.color[0], floater.color[1], floater.color[2], a];
            self.text(&mut frame.front, &floater.text, floater.size, floater.pos[0], floater.pos[1], col, 1, 1.0);
        }
        let catches = self.catches.clone();
        for catch in &catches {
            let u = catch.3.clamp(0.0, 1.0);
            let e = u * u * (3.0 - 2.0 * u);
            let pos = [catch.0[0] + (catch.1[0] - catch.0[0]) * e, catch.0[1] + (catch.1[1] - catch.0[1]) * e];
            let sc = (0.36 + (0.15 - 0.36) * e) * self.cam_zoom;
            let tint = GEMS[catch.2.min(6)];
            let a = if u < 0.86 { 1.0 } else { (1.0 - u) / 0.14 };
            self.sprite(&mut frame.front, TEX_PROPS, false, pos, [192.0 * sc, 192.0 * sc], self.prop("gem"), [tint[0], tint[1], tint[2], a], 0.0, 0.0, 0.0);
        }
    }

    fn paint_hud(&mut self, frame: &mut Frame, act: &Act) {
        let w = self.view_w;
        let h = self.view_h;
        let top = self.safe_top;
        let bottom = self.safe_bottom;
        let playing = matches!(self.phase, Phase::Play | Phase::Dying | Phase::Paused) || self.drilling();
        if playing {
            let shown = if self.phase == Phase::Dying { self.final_score } else { self.run.score };
            let ahead = self.best > 0 && self.run.score > self.best && self.phase == Phase::Play;
            let col = if ahead { GOLD } else { CREAM };
            self.text(&mut frame.hud, &shown.to_string(), 64, w * 0.5, top + 8.0, col, 1, self.score_punch);
            if !self.drilling() {
                self.text(&mut frame.hud, &format!("GATE  {}", self.run.gate + 1), 20, w * 0.5, top + 78.0, act.edge, 1, 1.0);
            }
            if self.best > 0 && !self.drilling() {
                self.text(&mut frame.hud, &format!("BEST  {}", self.best), 16, w * 0.5, top + 108.0, [CREAM[0], CREAM[1], CREAM[2], 0.7], 1, 1.0);
            }
            if self.run.multiplier() > 1 && playing {
                let y = top + if self.best > 0 { 132.0 } else { 108.0 };
                self.text(&mut frame.hud, &format!("×{}", self.run.multiplier()), 22, w * 0.5, y, GOLD, 1, 1.0);
            }
            self.paint_sockets(frame, top + 156.0);
            self.button(frame, PAUSE, "II", w - 64.0, top + 8.0, 48.0, 36.0, false);
            self.paint_coach(frame);
        }
        if self.phase == Phase::Paused {
            self.dim(frame, 0.28);
            self.text(&mut frame.hud, "Paused", 48, w * 0.5, h * 0.40, CREAM, 1, 1.0);
            self.text(&mut frame.hud, "Tap to continue", 20, w * 0.5, h * 0.40 + 58.0, [CREAM[0], CREAM[1], CREAM[2], 0.8], 1, 1.0);
        }
        if self.phase == Phase::Title {
            self.text(&mut frame.hud, "HIBANA", 48, w * 0.5, h * 0.09, CREAM, 1, 1.0);
            self.sprite(&mut frame.hud, TEX_PROPS, false, [w * 0.5, h * 0.09 + 100.0], [132.0, 68.0], self.prop("kanji"), [1.0, 1.0, 1.0, 1.0], 0.0, 0.0, 0.0);
            let pulse = 0.55 + 0.45 * (0.5 + 0.5 * (self.time * 2.4).sin());
            self.text(&mut frame.hud, "Tap to veer", 20, w * 0.5, h * 0.09 + 150.0, [CREAM[0], CREAM[1], CREAM[2], pulse], 1, 1.0);
            if self.best > 0 {
                self.text(&mut frame.hud, &format!("BEST  {}", self.best), 16, w * 0.5, h - bottom - 52.0 * 3.0 - 14.0 * 2.0 - 36.0, GOLD, 1, 1.0);
            }
            let bw = (w - 64.0).min(280.0);
            let x = (w - bw) * 0.5;
            let stack = 52.0 * 3.0 + 14.0 * 2.0;
            let y = h - bottom - stack;
            self.button(frame, START, "Start", x, y, bw, 52.0, true);
            self.button(frame, HOW, "How to play", x, y + 66.0, bw, 52.0, false);
            self.button(frame, SCORES, "Scores", x, y + 132.0, bw, 52.0, false);
        }
        if self.phase == Phase::Tutorial && self.drill.is_empty() {
            self.dim(frame, 0.42);
            let page = LESSONS[self.lesson.min(LESSONS.len() - 1)];
            let title = if self.lesson_done { "That's the run" } else { page.0 };
            let body = if self.lesson_done { "You can turn, hop a bomb, and clear a Hold & Release line." } else { page.1 };
            let next = if self.lesson_done || (self.from_over && self.lesson + 1 >= LESSONS.len()) {
                "Done"
            } else {
                page.2
            };
            self.text(&mut frame.hud, title, 32, w * 0.5, top + 16.0, CREAM, 1, 1.0);
            self.text_block(&mut frame.hud, body, 20, 32.0, top + 72.0, w - 64.0, [CREAM[0], CREAM[1], CREAM[2], 0.92]);
            let bw = (w - 80.0).min(240.0);
            let x = (w - bw) * 0.5;
            let y = h - bottom - 108.0;
            self.button(frame, NEXT, next, x, y, bw, 52.0, true);
            if !self.lesson_done {
                self.button(frame, BACK, "Back", x, y + 58.0, bw, 44.0, false);
            }
        }
        if self.drilling() {
            self.button(frame, MENU, "Menu", 16.0, top + 8.0, 96.0, 40.0, false);
            let banner = if self.run.drill_passed() {
                "Nice."
            } else if self.drill_retry > 0.0 {
                "Try again."
            } else {
                match self.drill {
                    "turn" => "Tap when the spark is at the middle of the bend.",
                    "bomb" => "Tap the stone before the bomb.",
                    "line" => "Hold from the chevron. Release on the ring.",
                    _ => "",
                }
            };
            self.text_block(&mut frame.hud, banner, 20, 24.0, h - bottom - 80.0, w - 48.0, CREAM);
        }
        if self.phase == Phase::Scores {
            self.dim(frame, 0.42);
            self.text(&mut frame.hud, "High Scores", 32, w * 0.5, top + 16.0, CREAM, 1, 1.0);
            if self.scores.is_empty() {
                self.text(&mut frame.hud, "No runs yet", 20, w * 0.5, top + 80.0, [CREAM[0], CREAM[1], CREAM[2], 0.7], 1, 1.0);
            } else {
                let rows: Vec<(i32, u64)> = self.scores.iter().take(10).copied().collect();
                for (i, (n, at)) in rows.iter().enumerate() {
                    let y = top + 78.0 + i as f32 * 32.0;
                    self.text(&mut frame.hud, &format!("{n}"), 20, 36.0, y, GOLD, 0, 1.0);
                    self.text(&mut frame.hud, &stamp(*at), 16, w - 36.0, y + 2.0, [CREAM[0], CREAM[1], CREAM[2], 0.65], 2, 1.0);
                }
            }
            let bw = (w - 80.0).min(240.0);
            self.button(frame, BACK, "Back", (w - bw) * 0.5, h - bottom - 64.0, bw, 48.0, false);
        }
        if self.phase == Phase::Over {
            self.dim(frame, 0.38);
            let bw = (w - 64.0).min(280.0);
            let x = (w - bw) * 0.5;
            let stack = 52.0 * 3.0 + 14.0 * 2.0;
            let by = h - bottom - stack;
            let y = top + (by - top) * 0.34;
            self.text(&mut frame.hud, self.final_reason.copy(), 26, w * 0.5, y, ROSE, 1, 1.0);
            if self.showed_new {
                self.text(&mut frame.hud, "NEW BEST", 20, w * 0.5, y + 34.0, GOLD, 1, 1.0);
            }
            self.text(&mut frame.hud, &self.final_score.to_string(), 64, w * 0.5, y + 70.0, CREAM, 1, 1.0);
            let mut meta = format!("Gate {}", self.final_gate);
            if self.final_perfects > 0 {
                meta.push_str(&format!("  ·  {} perfect", self.final_perfects));
            }
            self.text(&mut frame.hud, &meta, 16, w * 0.5, y + 150.0, [CREAM[0], CREAM[1], CREAM[2], 0.75], 1, 1.0);
            self.button(frame, START, "Retry", x, by, bw, 52.0, true);
            self.button(frame, SCORES, "High Scores", x, by + 66.0, bw, 52.0, false);
            self.button(frame, HOW, "How-To", x, by + 132.0, bw, 52.0, false);
        }
        if self.flash_a > 0.01 {
            self.sprite(&mut frame.hud, TEX_PROPS, false, [w * 0.5, h * 0.5], [w + 4.0, h + 4.0], self.prop("white"), [1.0, 0.96, 0.92, self.flash_a], 0.0, 0.0, 0.0);
        }
    }

    fn paint_sockets(&mut self, frame: &mut Frame, y: f32) {
        let side = 18.0;
        let gap = 6.0;
        let total = side * 7.0 + gap * 6.0;
        let x0 = (self.view_w - total) * 0.5;
        for i in 0..7 {
            let x = x0 + i as f32 * (side + gap);
            let lit = self.run.gem_filled[i];
            let tint = GEMS[i];
            self.sprite(&mut frame.hud, TEX_PROPS, false, [x + side * 0.5, y + side * 0.5], [side, side], self.prop("ring"), [tint[0], tint[1], tint[2], if lit { 0.9 } else { 0.32 }], 0.0, 0.0, 0.0);
            if lit {
                self.sprite(&mut frame.hud, TEX_PROPS, false, [x + side * 0.5, y + side * 0.5], [side * 0.72, side * 0.72], self.prop("gem"), tint, 0.0, 0.0, 0.0);
            }
        }
    }

    fn paint_coach(&mut self, frame: &mut Frame) {
        let start = (self.run.next_index - 1).max(0) as usize;
        let mut mark = "";
        let mut stone_i: Option<usize> = None;
        if self.drilling() && !self.run.drill_passed() {
            for (i, p) in self.run.platforms.iter().enumerate().skip(start) {
                if self.drill == "turn" && p.corner {
                    stone_i = Some(i);
                    mark = "TAP";
                    break;
                }
                if self.drill == "bomb" && p.bomb {
                    stone_i = Some(i);
                    mark = "JUMP";
                    break;
                }
                if self.drill == "line" && p.line_id != 0 && p.line_at == 0 {
                    stone_i = Some(i);
                    mark = "HOLD";
                    break;
                }
            }
        } else if !self.taught && self.phase == Phase::Play {
            for (i, p) in self.run.platforms.iter().enumerate().skip(start) {
                if p.corner {
                    stone_i = Some(i);
                    mark = "TAP";
                    break;
                }
            }
        } else if self.phase == Phase::Play {
            let mut best = 9999.0;
            if !self.taught_jump {
                for (i, p) in self.run.platforms.iter().enumerate().skip(start) {
                    if !p.bomb || p.i < 1 {
                        continue;
                    }
                    let ahead = p.z - self.run.pz;
                    if ahead < -0.2 || ahead > 9.0 || ahead >= best {
                        continue;
                    }
                    best = ahead;
                    stone_i = Some(i);
                    mark = "JUMP";
                }
            }
            if !self.taught_hold {
                for (i, p) in self.run.platforms.iter().enumerate().skip(start) {
                    if p.line_id == 0 || p.line_at != 0 {
                        continue;
                    }
                    let ahead = p.z - self.run.pz;
                    if ahead < -0.2 || ahead > 9.0 || ahead >= best {
                        continue;
                    }
                    best = ahead;
                    stone_i = Some(i);
                    mark = "HOLD";
                }
            }
        }
        let stone_xz = stone_i.map(|i| {
            let s = &self.run.platforms[i];
            (s.x, s.z, s.line_id)
        });
        if let Some((x, z, _)) = stone_xz {
            let pos = self.project(x, z);
            let pulse = 0.5 + 0.5 * (self.time * 4.4).sin();
            if mark == "TAP" {
                let sc = self.cam_zoom * (0.34 + pulse * 0.04);
                self.sprite(&mut frame.front, TEX_PROPS, true, pos, [256.0 * sc, 256.0 * sc], self.prop("ring"), [1.0, 0.9, 0.7, 0.28 + pulse * 0.35], 0.0, 0.0, 0.0);
                self.coach_word(frame, mark, pos, pulse);
            } else if !mark.is_empty() {
                self.coach_word(frame, mark, pos, pulse);
            }
        }
        let teaching = (self.drilling() && self.drill == "line" && !self.run.drill_passed()) || (self.phase == Phase::Play && !self.taught_hold);
        if !teaching {
            return;
        }
        let line_id = if self.run.line_hold != 0 {
            self.run.line_hold
        } else if mark == "HOLD" {
            stone_xz.map(|s| s.2).unwrap_or(0)
        } else {
            0
        };
        if line_id == 0 {
            return;
        }
        let end = self.run.platforms.iter().find(|p| p.line_id == line_id && p.line_at == 2).map(|p| (p.x, p.z));
        if let Some((x, z)) = end {
            let ahead = z - self.run.pz;
            if ahead < -0.2 || ahead > 11.0 {
                return;
            }
            let pos = self.project(x, z);
            let pulse = 0.5 + 0.5 * (self.time * 4.4).sin();
            self.coach_word(frame, "RELEASE", pos, pulse);
        }
    }

    fn coach_word(&mut self, frame: &mut Frame, word: &str, pos: [f32; 2], pulse: f32) {
        let width = self.measure(word, 20) + 8.0;
        let x = (pos[0] - width * 0.5).clamp(8.0, (self.view_w - width - 8.0).max(8.0));
        let y = pos[1] - 92.0 * self.cam_zoom;
        let a = 0.45 + pulse * 0.55;
        self.text(&mut frame.front, word, 20, x + width * 0.5, y, [GOLD[0], GOLD[1], GOLD[2], a], 1, 1.0);
    }

    fn dim(&mut self, frame: &mut Frame, a: f32) {
        self.sprite(&mut frame.hud, TEX_PROPS, false, [self.view_w * 0.5, self.view_h * 0.5], [self.view_w + 4.0, self.view_h + 4.0], self.prop("white"), [0.0, 0.0, 0.0, a], 0.0, self.view_w.min(self.view_h) * 0.02, 2.0);
    }

    fn button(&mut self, frame: &mut Frame, id: u8, label: &str, x: f32, y: f32, w: f32, h: f32, gold: bool) {
        self.buttons.push(Btn { id, x, y, w, h });
        let border = if gold { c(0xE8C36A) } else { CREAM };
        let fill = if gold { [0.16, 0.11, 0.05, 0.94] } else { [0.06, 0.07, 0.10, 0.88] };
        self.round(&mut frame.hud, x, y, w, h, border, 10.0);
        self.round(&mut frame.hud, x + 2.0, y + 2.0, w - 4.0, h - 4.0, fill, 8.0);
        self.text(&mut frame.hud, label, 20, x + w * 0.5, y + h * 0.5 - 12.0, CREAM, 1, 1.0);
    }

    fn round(&mut self, layer: &mut crate::draw::Layer, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], radius: f32) {
        self.sprite(layer, TEX_PROPS, false, [x + w * 0.5, y + h * 0.5], [w, h], self.prop("white"), color, 0.0, radius, 2.0);
    }

    fn sprite(&mut self, layer: &mut crate::draw::Layer, tex: u8, add: bool, center: [f32; 2], size: [f32; 2], uv: [f32; 4], color: [f32; 4], rot: f32, quiet: f32, mode: f32) {
        if color[3] < 0.015 || size[0] < 0.4 || size[1] < 0.4 {
            return;
        }
        let hw = size[0].abs() * 0.5 + 4.0;
        let hh = size[1].abs() * 0.5 + 4.0;
        if center[0] + hw < 0.0 || center[1] + hh < 0.0 || center[0] - hw > self.view_w || center[1] - hh > self.view_h {
            return;
        }
        layer.sprites.push(Sprite {
            inst: Inst { center, size, uv, color, rot_quiet_mode_pad: [rot, quiet, mode, 0.0] },
            tex,
            add,
        });
    }

    fn text(&mut self, layer: &mut crate::draw::Layer, text: &str, size: u16, x: f32, y: f32, color: [f32; 4], align: u8, scale: f32) {
        if color[3] < 0.02 || text.is_empty() {
            return;
        }
        let shadow = [0.02, 0.03, 0.06, color[3] * 0.72];
        self.text_run(layer, text, size, x + 1.2, y + 1.4, shadow, align, scale);
        self.text_run(layer, text, size, x, y, color, align, scale);
    }

    fn text_run(&mut self, layer: &mut crate::draw::Layer, text: &str, size: u16, x: f32, y: f32, color: [f32; 4], align: u8, scale: f32) {
        let size = nearest(size);
        let width = self.measure(text, size) * scale;
        let mut cursor = match align {
            1 => x - width * 0.5,
            2 => x - width,
            _ => x,
        };
        let lh = self.heights.get(&size).copied().unwrap_or(size as f32 * 1.2);
        let baseline = y + lh * 0.82 * scale;
        for ch in text.chars() {
            let Some(g) = self.glyphs.get(&(ch, size)).copied() else {
                cursor += size as f32 * 0.4 * scale;
                continue;
            };
            if g.w > 0.0 && g.h > 0.0 {
                let top = baseline - (g.y0 + g.h) * scale;
                let cx = cursor + (g.x0 + g.w * 0.5) * scale;
                let cy = top + g.h * 0.5 * scale;
                self.sprite(layer, TEX_FONT, false, [cx, cy], [g.w * scale, g.h * scale], g.uv, color, 0.0, 0.0, 0.0);
            }
            cursor += g.advance * scale;
        }
    }

    fn text_block(&mut self, layer: &mut crate::draw::Layer, text: &str, size: u16, x: f32, y: f32, max_w: f32, color: [f32; 4]) -> f32 {
        let size = nearest(size);
        let lh = self.heights.get(&size).copied().unwrap_or(size as f32 * 1.25);
        let mut cy = y;
        for paragraph in text.split('\n') {
            if paragraph.is_empty() {
                cy += lh * 0.55;
                continue;
            }
            let mut line = String::new();
            for word in paragraph.split(' ') {
                let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if self.measure(&trial, size) > max_w && !line.is_empty() {
                    self.text(layer, &line, size, x, cy, color, 0, 1.0);
                    cy += lh;
                    line = word.to_string();
                } else {
                    line = trial;
                }
            }
            if !line.is_empty() {
                self.text(layer, &line, size, x, cy, color, 0, 1.0);
                cy += lh;
            }
        }
        cy - y
    }

    fn measure(&self, text: &str, size: u16) -> f32 {
        let size = nearest(size);
        let mut w = 0.0;
        for ch in text.chars() {
            if let Some(g) = self.glyphs.get(&(ch, size)) {
                w += g.advance;
            } else {
                w += size as f32 * 0.4;
            }
        }
        w
    }

    fn prop(&self, name: &str) -> [f32; 4] {
        self.uv.get(name).copied().unwrap_or([0.0, 0.0, 1.0, 1.0])
    }

    fn stone(&self, i: i32, alt: bool) -> &crate::sim::Platform {
        let main = &self.run.platforms[i as usize];
        if alt { main.alt.as_ref().unwrap() } else { main }
    }

    fn socket_at(&self, i: usize) -> [f32; 2] {
        let side = 18.0;
        let gap = 6.0;
        let total = side * 7.0 + gap * 6.0;
        let x0 = (self.view_w - total) * 0.5;
        let x = x0 + i as f32 * (side + gap) + side * 0.5;
        [x, self.safe_top + 156.0 + side * 0.5]
    }

    fn hit(&self, p: [f32; 2]) -> Option<u8> {
        for b in self.buttons.iter().rev() {
            if p[0] >= b.x && p[0] <= b.x + b.w && p[1] >= b.y && p[1] <= b.y + b.h {
                return Some(b.id);
            }
        }
        None
    }

    fn drilling(&self) -> bool {
        self.phase == Phase::Tutorial && !self.drill.is_empty()
    }

    fn floater(&mut self, text: &str, pos: [f32; 2], color: [f32; 4], size: u16) {
        self.floaters.push(Floater { text: text.to_string(), pos, life: 0.72, max: 0.72, color, size });
    }

    fn burst(&mut self, pos: [f32; 2], count: i32, color: [f32; 4], speed: f32) {
        for _ in 0..count {
            let ang = self.rand() * std::f32::consts::TAU;
            let sp = speed * (0.25 + self.rand() * 0.75);
            let life = 0.28 + self.rand() * 0.34;
            let s = 0.12 + self.rand() * 0.22;
            let g = 20.0 + self.rand() * 240.0;
            self.bits.push(Bit {
                p: pos,
                v: [ang.cos() * sp, ang.sin() * sp],
                life,
                max: 0.62,
                s,
                c: color,
                g,
            });
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    fn save_now(&self) -> Save {
        Save { best: self.best, taught: self.taught, taught_jump: self.taught_jump, taught_hold: self.taught_hold, scores: self.scores.clone() }
    }
}

fn nearest(size: u16) -> u16 {
    const SIZES: [u16; 7] = [16, 20, 22, 26, 32, 48, 64];
    let mut best = SIZES[0];
    let mut best_d = u16::MAX;
    for s in SIZES {
        let d = size.abs_diff(s);
        if d < best_d {
            best = s;
            best_d = d;
        }
    }
    best
}

fn now_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now() as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(1)
    }
}

fn stamp(unix: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let z = (unix / 86400) as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let _ = y;
    format!("{} {}", MONTHS[(m as usize).saturating_sub(1).min(11)], d)
}

fn load_save() -> Save {
    parse_save(&read_store())
}

fn store_save(save: &Save) {
    write_store(&format_save(save));
}

fn format_save(save: &Save) -> String {
    let mut out = format!("1\n{}\n{} {} {}\n{}\n", save.best, save.taught as u8, save.taught_jump as u8, save.taught_hold as u8, save.scores.len());
    for (n, at) in &save.scores {
        out.push_str(&format!("{n} {at}\n"));
    }
    out
}

fn parse_save(raw: &str) -> Save {
    let mut lines = raw.lines();
    let _ = lines.next();
    let best = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let flags: Vec<u8> = lines.next().unwrap_or("").split_whitespace().filter_map(|s| s.parse().ok()).collect();
    let n: usize = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut scores = Vec::new();
    for _ in 0..n {
        if let Some(line) = lines.next() {
            let mut p = line.split_whitespace();
            let a = p.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let b = p.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            if a > 0 {
                scores.push((a, b));
            }
        }
    }
    Save {
        best,
        taught: flags.first().copied().unwrap_or(0) != 0,
        taught_jump: flags.get(1).copied().unwrap_or(0) != 0,
        taught_hold: flags.get(2).copied().unwrap_or(0) != 0,
        scores,
    }
}

fn read_store() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item("hibana").ok().flatten())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string("hibana.save").unwrap_or_default()
    }
}

fn write_store(text: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = s.set_item("hibana", text);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = std::fs::write("hibana.save", text);
    }
}
