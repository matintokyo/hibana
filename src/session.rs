//! Presentation. The simulation lives in `sim`. This file only decides what is
//! visible, and it does not rasterize text or rebuild a hold mark that has not changed.

use std::collections::HashMap;

use crate::atlas::{Art, Glyph};
use crate::audio::Cue;
use crate::draw::{Cam, Frame, Inst, Sky, Sprite, TEX_ARCH, TEX_FAR, TEX_FONT, TEX_MIST, TEX_NEAR, TEX_PROPS, TEX_TILE};
use crate::marks::{self, PlaneVert};
use crate::sim::{Action, Event, Run, PERFECT_DIST, TICK};

const PIX_X: f32 = 64.0;
const PIX_Z: f32 = 40.0;
const CREAM: [f32; 4] = [0.965, 0.945, 0.906, 1.0];
const GOLD: [f32; 4] = [0.941, 0.839, 0.612, 1.0];
const ROSE: [f32; 4] = [1.0, 0.690, 0.537, 1.0];

/// Light, in stones from the last lantern. The whole scene is lit to
/// `LANTERN_FULL`, then darkens until `LANTERN_REACH`, so the stretch before
/// the next lantern is dark. Stones darken to `AMBIENT_NEAR` near the spark
/// and `AMBIENT_EDGE` toward the edges; the sky and hills
/// only to `SKY_FLOOR`. The spark lights the stones right around it, and the
/// lantern just passed lights its neighbors, so the next bend can be read.
const LANTERN_FULL: f32 = 5.0;
const LANTERN_REACH: f32 = 13.0;
const LANTERN_NEAR: f32 = 1.6;
const LANTERN_NEAR_REACH: f32 = 3.4;
const SPARK_FULL: f32 = 2.6;
const SPARK_REACH: f32 = 4.8;
/// How bright the spark's own light is in full darkness. Near a lantern it is 1.
const SPARK_DARK: f32 = 0.46;
/// In the dark, stones near the spark keep `AMBIENT_NEAR` of their light,
/// fading to `AMBIENT_EDGE` toward the screen's edges, so the track ahead
/// can be read while the edges close in. Distances are shares of the
/// screen's height, measured from the spark.
const AMBIENT_NEAR: f32 = 0.80;
const AMBIENT_EDGE: f32 = 0.35;
const AMBIENT_INNER: f32 = 0.28;
const AMBIENT_OUTER: f32 = 0.66;
/// How dark the edges of the sky and hills get in full darkness.
const VIGNETTE: f32 = 0.40;
/// How far ahead, in seconds, beats are scheduled before the spark reaches them.
const BEAT_AHEAD: f32 = 0.12;
/// Seconds a banked bonus takes to fly from its lantern into the score.
const FLY_TIME: f32 = 0.6;
const SKY_FLOOR: f32 = 0.75;
/// The moon's radius, as a share of the screen's height.
const MOON_RADIUS: f32 = 0.045;
/// The lantern picture's size on screen, before the camera zoom.
const LANTERN_SCALE: f32 = 0.5;
/// How far the lantern's footprint hangs above its stone, before zoom.
const LANTERN_LIFT: f32 = 10.0;
/// How far below the picture's middle its footprint is, in picture pixels.
const LANTERN_FOOT: f32 = 42.0;

const START: u8 = 1;
const HOW: u8 = 2;
const SCORES: u8 = 3;
const TAB_SCORE: u8 = 11;
const TAB_COMBO: u8 = 12;
const TAB_GATE: u8 = 13;
const NEXT: u8 = 4;
const BACK: u8 = 5;
const MENU: u8 = 6;
const PAUSE: u8 = 7;
const HOME: u8 = 8;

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

/// How to play, in order: each move's card is followed by its practice, then
/// the cards on scoring. Each card is a title, its text, its button, the
/// practice that follows it, if any, and the scene shown behind it.
const LESSONS: &[(&str, &str, &str, &str, &str)] = &[
    ("Veer", "Your spark races along a path of stones.\n\nTap to veer: the spark turns to the other side.\n\nTurn at each bend. Miss it and the spark falls off.", "Practice", "turn", "turn"),
    ("Jump the Rift", "A Rift is a stone with a glowing red edge.\n\nTap while you are on the stone before it, and the spark jumps over.\n\nRun over a Rift and the game ends.", "Practice", "bomb", "bomb"),
    ("Hold the Tether", "A Tether runs across three stones, from a circle to a square.\n\nPress on the circle and keep holding. Let go on the square.\n\nLet go too early, or don't press at the circle, and the game ends.", "Practice", "line", "line"),
    ("Points and bonus", "Every stone you pass adds 1 point to your score.\n\nIt also adds 1 to your bonus, collected at the next lantern.", "Next", "", "start"),
    ("Perfects and the multiplier", "Turn with the spark right over a bend's gold circle: that's a Perfect.\n\nEach Perfect in a row adds 1 to your multiplier, starting from ×0.\n\nTurn off center and the multiplier drops back to ×0.", "Next", "", "perfect"),
    ("Lanterns", "A lantern waits at the end of every 16 stones.\n\nPass it to add your bonus, times your multiplier, to your score. Then the bonus starts again.\n\nFall before the next lantern and the bonus is lost.", "Next", "", "lantern"),
    ("Gems", "Gems wait where the path splits.\n\nEach gem adds 50 to your bonus.\n\nCollect all seven colors for 1000 points.", "Done", "", "gem"),
];

pub struct Edges {
    pub down: bool,
    pub up: bool,
    pub pos: [f32; 2],
    pub escape: bool,
    pub bot: bool,
    pub hidden: bool,
    /// How long before this frame the press came, in seconds.
    pub down_ago: f32,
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

/// A banked bonus on its way from a lantern into the score.
#[derive(Clone, Copy)]
struct Fly {
    from: [f32; 2],
    amount: i32,
    t: f32,
}

#[derive(Clone, Copy)]
struct Hold {
    id: i32,
    from: f32,
    to: f32,
    live: bool,
}

/// A finished run, as kept for the High Scores lists.
#[derive(Clone)]
struct Entry {
    score: i32,
    combo: i32,
    gate: i32,
    at: u64,
    name: String,
}

impl Entry {
    /// The value a High Scores list sorts by: 0 score, 1 combo, 2 gate.
    fn by(&self, tab: u8) -> i32 {
        match tab {
            1 => self.combo,
            2 => self.gate,
            _ => self.score,
        }
    }
}

/// A list's top runs, best first, newest first among equals.
fn ranked(entries: &[Entry], tab: u8) -> Vec<Entry> {
    let mut list = entries.to_vec();
    list.sort_by(|a, b| b.by(tab).cmp(&a.by(tab)).then(b.at.cmp(&a.at)));
    list.truncate(10);
    list
}

struct Save {
    best: i32,
    scores: Vec<Entry>,
    /// The name last entered, offered again next time.
    last_name: String,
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
    scores: Vec<Entry>,
    /// Which High Scores list is shown: by score, best combo, or gate.
    scores_tab: u8,
    /// The name last entered, and the run waiting for its name, if any.
    last_name: String,
    naming: Option<u64>,
    drill: &'static str,
    lesson: usize,
    /// The scene behind the current How to play card, and the point the
    /// camera frames with the spark.
    card_scene: &'static str,
    card_focus: Option<[f32; 2]>,
    drill_wait: f32,
    drill_retry: f32,
    final_score: i32,
    final_reason: crate::sim::Death,
    final_combo: i32,
    /// Which of the run's best combo and gate beat every earlier run.
    new_combo: bool,
    new_gate: bool,
    final_gate: i32,
    showed_new: bool,
    ignite: HashMap<i32, f32>,
    bits: Vec<Bit>,
    waves: Vec<( [f32; 2], f32, [f32; 4] )>,
    floaters: Vec<Floater>,
    trail: Vec<[f32; 2]>,
    trail_clock: f32,
    trail_a: f32,
    motes: Vec<Mote>,
    /// Hold-mark meshes, kept until the line, its hold, or its fade changes.
    marks: Vec<((i32, i32, i32, i32), Vec<PlaneVert>)>,
    buttons: Vec<Btn>,
    glyphs: HashMap<(char, u16), Glyph>,
    heights: HashMap<u16, f32>,
    uv: HashMap<&'static str, [f32; 4]>,
    view_w: f32,
    view_h: f32,
    safe_top: f32,
    safe_bottom: f32,
    rng: u32,
    gem_glint: [f32; 7],
    catches: Vec<([f32; 2], [f32; 2], usize, f32)>,
    perfects_seen: i32,
    /// The last lantern lit, and the light over the whole scene (1 is full),
    /// which eases toward what the distance from that lantern calls for.
    light_z: f32,
    env: f32,
    /// Holds on a line: line id, where the press began, and where it ended
    /// or has reached. Live while the press is still down.
    holds: Vec<Hold>,
    /// Bonuses flying into the score. The score shown waits for them to land.
    flies: Vec<Fly>,
    /// The next stone whose beat is not yet scheduled.
    beat_next: i32,
    /// Time not yet played, less than one tick, carried to the next frame.
    bank: f32,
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
            scores: save.scores,
            scores_tab: 0,
            last_name: save.last_name,
            naming: None,
            drill: "",
            lesson: 0,
            card_scene: "",
            card_focus: None,
            drill_wait: 0.0,
            drill_retry: 0.0,
            final_score: 0,
            final_reason: crate::sim::Death::Edge,
            final_combo: 0,
            new_combo: false,
            new_gate: false,
            final_gate: 1,
            showed_new: false,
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
            gem_glint: [0.0; 7],
            catches: Vec::new(),
            perfects_seen: 0,
            light_z: 0.0,
            env: 1.0,
            holds: Vec::new(),
            flies: Vec::new(),
            beat_next: 0,
            bank: 0.0,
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
                ph: r(13) * std::f32::consts::TAU,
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
                Phase::Tutorial | Phase::Scores => self.show_title(&mut cues),
                Phase::Play => {
                    self.phase = Phase::Paused;
                    cues.push(Cue::Pause);
                }
                Phase::Paused => self.resume(&mut cues),
                _ => {}
            }
        }
        if let Some(at) = self.naming {
            if let Some(raw) = take_name() {
                let name = clean_name(&raw);
                if let Some(entry) = self.scores.iter_mut().find(|e| e.at == at) {
                    entry.name = name.clone();
                }
                self.last_name = name;
                self.naming = None;
                cues.push(Cue::Button);
                store_save(&self.save_now());
            }
        }
        // The run moves in whole ticks. Time short of a tick waits in the bank.
        let running = (self.phase == Phase::Play || self.drilling()) && !input.hidden;
        if running {
            self.bank += dt;
        } else {
            self.bank = 0.0;
        }
        // A press acts on the tick it came in: play the ticks up to it first.
        if input.down && running && self.hit(input.pos).is_none() {
            // How far ahead of the run's present the press came, to the nearest tick.
            let mut to_press = (self.bank - input.down_ago.clamp(0.0, dt)).max(0.0);
            let mut events = Vec::new();
            while to_press >= TICK * 0.5 && self.bank >= TICK && self.run.alive {
                events.extend(self.run.step(TICK));
                self.bank -= TICK;
                to_press -= TICK;
            }
            self.consume(events, &mut cues);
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
            let mut events = Vec::new();
            while self.bank >= TICK && self.run.alive {
                if input.bot && self.phase == Phase::Play {
                    self.run.bot_tick(TICK);
                }
                events.extend(self.run.step(TICK));
                self.bank -= TICK;
            }
            self.consume(events, &mut cues);
            self.track_holds();
            self.trace(dt);
            self.schedule_beats(&mut cues);
            if self.drilling() {
                self.advance_drill(dt);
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
            zoom_pad: [self.cam_zoom, self.time],
        };
        let sky = self.sky_light();
        let moon_at = self.moon_center();
        frame.sky = Sky {
            resolution: [w, h],
            time: self.time,
            pad0: 0.0,
            top: dim(act.top, sky),
            bottom: dim(act.bottom, sky),
            moon: dim(act.moon, 0.55 + 0.45 * sky),
            glow: dim(act.glow, sky),
            moon_center: [moon_at[0] / w, moon_at[1] / h],
            moon_radius: MOON_RADIUS,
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
        // Every button clicks, except those that start the music: Start, Retry,
        // and a card's button into its practice run open on the run's own beat.
        if let Some(id) = self.hit(pos) {
            if id != START && !(id == NEXT && self.starts_practice()) {
                cues.push(Cue::Button);
            }
        }
        match self.phase {
            Phase::Title => match self.hit(pos) {
                Some(START) => self.start_run(cues),
                Some(HOW) => {
                    self.phase = Phase::Tutorial;
                    self.lesson = 0;
                    self.drill = "";
                    self.show_card_scene();
                }
                Some(SCORES) => {
                    self.phase = Phase::Scores;
                    self.scores_tab = 0;
                }
                _ => {}
            },
            Phase::Scores => match self.hit(pos) {
                Some(BACK) => self.show_title(cues),
                Some(TAB_SCORE) => self.scores_tab = 0,
                Some(TAB_COMBO) => self.scores_tab = 1,
                Some(TAB_GATE) => self.scores_tab = 2,
                _ => {}
            },
            Phase::Tutorial => {
                if self.drill.is_empty() {
                    if self.hit(pos) == Some(BACK) {
                        self.card_back(cues);
                    } else {
                        self.card_next(cues);
                    }
                } else if self.hit(pos) == Some(MENU) {
                    self.show_title(cues);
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
            Phase::Paused => self.resume(cues),
            Phase::Over => match self.hit(pos) {
                Some(START) => self.start_run(cues),
                Some(HOME) => self.show_title(cues),
                _ => {}
            },
            Phase::Dying => {}
        }
    }

    /// Back to the run. The cue also lifts the audio pause.
    fn resume(&mut self, cues: &mut Vec<Cue>) {
        self.phase = Phase::Play;
        cues.push(Cue::BeginRun);
        // Beats scheduled before the pause were cut; schedule them again.
        self.beat_next = 0;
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
        self.flash_a = self.flash_a.max(0.12);
        self.clear_fx();
        self.snap();
        cues.push(Cue::BeginRun);
        store_save(&self.save_now());
    }

    fn show_title(&mut self, cues: &mut Vec<Cue>) {
        // A practice run or a card's scene leaves its own track behind, so the
        // title gets a fresh one.
        let was = self.run.tutorial || self.phase == Phase::Tutorial;
        self.phase = Phase::Title;
        self.drill = "";
        self.lesson = 0;
        self.card_focus = None;
        if was {
            self.run = Run::new(now_ms(), "");
            self.clear_fx();
            self.snap();
        }
        cues.push(Cue::Title);
    }

    /// Whether the card on show leads into a practice run.
    fn starts_practice(&self) -> bool {
        self.phase == Phase::Tutorial
            && self.drill.is_empty()
            && !LESSONS[self.lesson.min(LESSONS.len() - 1)].3.is_empty()
    }

    /// The card's button: its practice if it has one, else the next card,
    /// or back to the title after the last.
    fn card_next(&mut self, cues: &mut Vec<Cue>) {
        let practice = LESSONS[self.lesson.min(LESSONS.len() - 1)].3;
        if !practice.is_empty() {
            self.begin_drill(practice, cues);
        } else if self.lesson + 1 < LESSONS.len() {
            self.lesson += 1;
            self.show_card_scene();
        } else {
            self.show_title(cues);
        }
    }

    fn card_back(&mut self, cues: &mut Vec<Cue>) {
        if self.lesson > 0 {
            self.lesson -= 1;
            self.show_card_scene();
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
        cues.push(Cue::BeginRun);
    }

    fn advance_drill(&mut self, dt: f32) {
        self.drill_retry = (self.drill_retry - dt).max(0.0);
        if !self.run.drill_passed() {
            return;
        }
        self.drill_wait += dt;
        if self.drill_wait >= 0.65 {
            // Practice passed: on to the next card.
            self.drill = "";
            self.lesson = (self.lesson + 1).min(LESSONS.len() - 1);
            self.show_card_scene();
        }
    }

    /// Sets up the still scene behind the current card: a run paused with the
    /// element the card explains just ahead of the spark.
    fn show_card_scene(&mut self) {
        let scene = LESSONS[self.lesson.min(LESSONS.len() - 1)].4;
        let mut run = match scene {
            "turn" | "bomb" | "line" => Run::new(1, scene),
            _ => Run::new(7, ""),
        };
        // Where the element is, once it is a couple of stones ahead.
        let element = |run: &Run| -> Option<[f32; 2]> {
            let pz = run.pz;
            let near = |z: f32| (1.6..=3.2).contains(&(z - pz));
            let hit = |q: &crate::sim::Platform| match scene {
                "turn" => q.corner,
                "bomb" => q.bomb,
                "line" => q.line_id != 0 && q.line_at == 0,
                "lantern" => q.lantern,
                "gem" => q.gem_color >= 0,
                _ => false,
            };
            run.platforms
                .iter()
                .flat_map(|p| std::iter::once(p).chain(p.alt.as_deref()))
                .find(|q| hit(q) && near(q.z))
                .map(|q| [q.x, q.z])
        };
        // Play on with the bot until the scene is ready.
        let mut focus = None;
        let mut perfect: Option<(i32, f32, f32)> = None;
        let mut guard = 0;
        while run.alive && guard < 40_000 {
            if scene == "start" && run.pz >= 7.0 {
                break;
            }
            if scene != "start" && scene != "perfect" {
                if let Some(at) = element(&run) {
                    focus = Some(at);
                    break;
                }
            }
            run.bot_tick(TICK);
            for event in run.step(TICK) {
                if let Event::Perfect { combo, x, z } = event {
                    if scene == "perfect" && combo >= 2 {
                        perfect = Some((combo, x, z));
                    }
                }
            }
            if perfect.is_some() {
                break;
            }
            guard += 1;
        }
        self.card_scene = scene;
        self.run = run;
        self.clear_fx();
        self.card_focus = focus.or(perfect.map(|(_, x, z)| [x, z]));
        // The Points and bonus card frames the run from its first scoring stone.
        if scene == "start" {
            self.card_focus = self.run.platforms.get(1).map(|p| [p.x, p.z]);
        }
        self.snap();
        // The Perfects card shows the moment a Perfect lands.
        if let Some((combo, x, z)) = perfect {
            let at = self.project(x, z);
            self.floater(&format!("PERFECT  ×{combo}"), [at[0], at[1] - 34.0], GOLD, 26);
            self.waves.push((at, 0.2, GOLD));
            self.burst(at, 8, GOLD, 60.0);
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
                Event::Land { index, .. } => {
                    self.ignite.insert(index, 1.0);
                    self.spark_stretch = self.spark_stretch.max(0.12);
                    self.score_punch = self.score_punch.max(1.06);
                }
                Event::Perfect { combo, x, z } => {
                    self.perfects_seen += 1;
                    cues.push(Cue::Perfect { combo });
                    self.score_punch = self.score_punch.max(1.18);
                    self.trauma = self.trauma.max(0.16);
                    self.flash_a = self.flash_a.max(0.06);
                    let at = self.project(x, z);
                    self.floater(&format!("PERFECT  ×{combo}"), [at[0], at[1] - 34.0], GOLD, 26);
                    self.burst(at, 8, GOLD, 110.0);
                    self.waves.push((at, 0.36, GOLD));
                }
                Event::Near { x, z } => {
                    self.trauma = self.trauma.max(0.34);
                    let at = self.project(x, z);
                    self.floater("CLOSE", [at[0], at[1] - 28.0], ROSE, 22);
                }
                Event::Break { x, z } => {
                    // The multiplier is lost where the player is looking.
                    let at = self.project(x, z);
                    self.floater("×0", [at[0], at[1] - 58.0], ROSE, 26);
                }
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
                Event::Hop => {
                    cues.push(Cue::Hop);
                }
                Event::Line => {
                    cues.push(Cue::LineClear);
                    self.score_punch = self.score_punch.max(1.08);
                }
                Event::Bank { bonus, mult, x, z } => {
                    let gained = bonus * mult;
                    cues.push(Cue::Bank { gained });
                    self.light_z = z;
                    let at = self.project(x, z);
                    if gained > 0 {
                        // The bonus flies up from the lantern into the score.
                        self.flies.push(Fly { from: [at[0], at[1] - 76.0], amount: gained, t: 0.0 });
                        self.burst(at, 12, c(0xFFD0A4), 140.0);
                    } else {
                        self.floater("×0", [at[0], at[1] - 76.0], ROSE, 26);
                    }
                    self.waves.push((at, 0.36, c(0xFFD0A4)));
                }
                Event::Gate { gate, x, z } => {
                    cues.push(Cue::Gate);
                    self.flash_a = self.flash_a.max(0.14);
                    self.score_punch = self.score_punch.max(1.1);
                    let at = self.project(x, z);
                    self.floater(&format!("GATE {gate}"), [at[0], at[1] - 120.0], act_of(self.run.gate).edge, 26);
                }
                Event::Die { reason } => {
                    if self.drilling() {
                        self.fail_drill(cues);
                    } else if self.phase == Phase::Play {
                        self.phase = Phase::Dying;
                        self.dying_t = 0.0;
                        self.final_score = self.run.score;
                        self.final_reason = reason;
                        self.final_combo = self.run.max_combo;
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
        let best_combo = self.scores.iter().map(|e| e.combo).max().unwrap_or(0);
        let best_gate = self.scores.iter().map(|e| e.gate).max().unwrap_or(0);
        self.new_combo = self.final_score > 0 && self.final_combo > best_combo;
        self.new_gate = self.final_score > 0 && self.final_gate > best_gate && !self.scores.is_empty();
        if self.final_score > 0 {
            let at = now_ms() / 1000;
            let name = if self.last_name.is_empty() { "Player".to_string() } else { self.last_name.clone() };
            self.scores.push(Entry { score: self.final_score, combo: self.final_combo, gate: self.final_gate, at, name });
            // Keep every run that is in the top 10 of any of the three lists.
            let mut keep: Vec<Entry> = Vec::new();
            for tab in 0..3 {
                for e in ranked(&self.scores, tab) {
                    if !keep.iter().any(|k| k.at == e.at && k.score == e.score) {
                        keep.push(e);
                    }
                }
            }
            let made_it = keep.iter().any(|k| k.at == at && k.score == self.final_score);
            self.scores = keep;
            // A run in a top ten asks for the player's name.
            if made_it && ask_name(&self.last_name) {
                self.naming = Some(at);
            }
            self.best = self.scores.iter().map(|e| e.score).max().unwrap_or(0);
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
        // A How to play card holds its scene still, effects and all.
        let still = self.phase == Phase::Tutorial && self.drill.is_empty();
        if !still {
            self.waves.retain_mut(|w| {
                w.1 -= dt;
                w.1 > 0.0
            });
            for f in &mut self.floaters {
                f.life -= dt;
                f.pos[1] -= 42.0 * dt;
            }
            self.floaters.retain(|f| f.life > 0.0);
        }
        let target = if self.dark() {
            1.0 - smooth(LANTERN_FULL, LANTERN_REACH, self.run.pz - self.light_z)
        } else {
            1.0
        };
        self.env += (target - self.env) * (1.0 - (-5.0 * dt).exp());
        let mut landed = false;
        for f in &mut self.flies {
            f.t += dt / FLY_TIME;
            landed |= f.t >= 1.0;
        }
        if landed {
            self.flies.retain(|f| f.t < 1.0);
            self.score_punch = self.score_punch.max(1.35);
            self.flash_a = self.flash_a.max(0.08);
        }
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

    /// Schedules the beat of each stone the spark is about to cross, timed to
    /// the moment it crosses the stone's center. Speed is steady between
    /// gates, so that moment is known a little ahead.
    fn schedule_beats(&mut self, cues: &mut Vec<Cue>) {
        if !self.run.alive || self.run.speed <= 0.0 {
            return;
        }
        let mut i = self.beat_next.max(self.run.next_index);
        while let Some(p) = self.run.platforms.get(i as usize) {
            let dz = p.z - self.run.pz;
            if dz > self.run.speed * BEAT_AHEAD {
                break;
            }
            // A Rift has no beat: hopping it plays only the hop's own tone.
            if !p.bomb {
                let gate = if p.gate_to > self.run.gate { p.gate_to } else { self.run.gate };
                cues.push(Cue::Stone { index: p.i, gate, delay: (dz / self.run.speed).max(0.0) });
            }
            i += 1;
        }
        self.beat_next = i;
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
        self.holds.clear();
        self.flies.clear();
        self.beat_next = 0;
        self.light_z = 0.0;
        self.env = 1.0;
    }

    /// Follows each press on a line until it is let go.
    fn track_holds(&mut self) {
        let holding = self.run.holding && self.run.alive;
        let z = self.run.pz;
        let id = self.run.line_hold;
        if id != 0 && holding && !self.holds.iter().any(|h| h.id == id) {
            self.holds.push(Hold { id, from: z, to: z, live: true });
        }
        for hold in &mut self.holds {
            if !hold.live {
                continue;
            }
            hold.to = hold.to.max(z);
            if !holding {
                hold.live = false;
            }
        }
    }

    /// Whether the run is lit by lanterns. Menus and practice stay fully lit.
    fn dark(&self) -> bool {
        matches!(self.phase, Phase::Play | Phase::Paused | Phase::Dying)
    }

    /// How lit a point on the track is, from `AMBIENT_EDGE` to 1.
    fn light_at(&self, x: f32, z: f32) -> f32 {
        if !self.dark() {
            return 1.0;
        }
        // Darker toward the screen's edges than around the spark.
        let at = self.project(x, z);
        let spark = self.project(self.run.px, self.run.pz);
        let off = ((at[0] - spark[0]).powi(2) + (at[1] - spark[1]).powi(2)).sqrt() / self.view_h;
        let floor = AMBIENT_NEAR + (AMBIENT_EDGE - AMBIENT_NEAR) * smooth(AMBIENT_INNER, AMBIENT_OUTER, off);
        let scene = floor + (1.0 - floor) * self.env;
        let lantern = 1.0 - smooth(LANTERN_NEAR, LANTERN_NEAR_REACH, (z - self.light_z).abs());
        let d = ((x - self.run.px).powi(2) + (z - self.run.pz).powi(2)).sqrt();
        // The spark is a small light: in the dark it shows the next stones, dimly.
        let spark = (1.0 - smooth(SPARK_FULL, SPARK_REACH, d)) * (SPARK_DARK + (1.0 - SPARK_DARK) * self.env);
        scene.max(if self.light_z > 0.0 { lantern } else { 0.0 }).max(spark)
    }

    /// Where the moon hangs, in screen pixels. It drifts a little.
    fn moon_center(&self) -> [f32; 2] {
        let drift = (self.time * 0.05).sin() * 0.006;
        [self.view_w * (0.14 + drift), self.view_h * 0.10]
    }

    /// The spark's glow, a little smaller in the dark so it does not light the stones.
    fn spark_glow(&self) -> f32 {
        if self.dark() { 0.6 + 0.4 * self.env } else { 1.0 }
    }

    /// How lit the sky and hills are, from `SKY_FLOOR` to 1.
    fn sky_light(&self) -> f32 {
        SKY_FLOOR + (1.0 - SKY_FLOOR) * self.env
    }

    fn snap(&mut self) {
        let [x, z] = self.cam_target();
        self.cam_x = x;
        self.cam_z = z;
        self.cam_zoom = self.desired_zoom();
    }

    /// Where the camera aims: the spark, or on a How to play card, halfway
    /// between the spark and what the card shows.
    fn cam_target(&self) -> [f32; 2] {
        let spark = [self.run.px, self.run.pz + 0.25];
        match self.card_focus {
            Some(f) if self.phase == Phase::Tutorial && self.drill.is_empty() => [(spark[0] + f[0]) * 0.5, (spark[1] + f[1]) * 0.5],
            _ => spark,
        }
    }

    fn follow(&mut self, dt: f32) {
        let kx = 1.0 - (-9.0 * dt).exp();
        let kz = 1.0 - (-7.5 * dt).exp();
        let [x, z] = self.cam_target();
        self.cam_x += (x - self.cam_x) * kx;
        self.cam_z += (z - self.cam_z) * kz;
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
        let sky = self.sky_light();
        // The moon is a square picture, so it is round on any screen.
        let moon_at = self.moon_center();
        let side = 2.0 * MOON_RADIUS * self.view_h;
        let moon_tint = dim(act.moon, 0.55 + 0.45 * sky);
        self.sprite(&mut frame.back, TEX_PROPS, false, moon_at, [side, side], self.prop("moon"), moon_tint, 0.0, 0.0, 0.0);
        self.ridges(frame, false, dim(act.far, sky), self.view_h * 0.40, self.view_h - self.view_h * 0.52 - self.view_h * 0.10, 16.0);
        self.ridges(frame, true, dim(act.near, sky), self.view_h * 0.52, self.view_h - self.view_h * 0.52, 30.0);
        // As the dark comes in, the edges of the sky and hills close in
        // around the spark.
        if self.dark() && self.env < 0.999 {
            let center = self.project(self.run.px, self.run.pz);
            let reach = (self.view_h * 0.8).max(self.view_w * 0.6);
            let a = VIGNETTE * (1.0 - self.env);
            self.sprite(&mut frame.back, TEX_PROPS, false, center, [reach * 2.0, reach * 2.0], self.prop("vignette"), [1.0, 1.0, 1.0, a], 0.0, 0.0, 0.0);
        }
        let mist_c = [act.mist[0] * sky, act.mist[1] * sky, act.mist[2] * sky, 0.16];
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
            self.sprite(&mut frame.back, TEX_PROPS, true, [x * self.view_w, y * self.view_h], [sc, sc], self.prop("mote"), [1.0, 0.93, 0.84, a * sky], 0.0, 0.0, 0.0);
        }
    }

    fn ridges(&mut self, frame: &mut Frame, near: bool, tint: [f32; 4], height: f32, y: f32, parallax: f32) {
        let tex_w = 2048.0;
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
        // Lit lanterns stay in view behind the spark, so reach further back.
        // The Points and bonus card counts stones: it shows every stone passed
        // but the starting one, which scores nothing.
        let counting = self.phase == Phase::Tutorial && self.drill.is_empty() && self.card_scene == "start";
        let first = if counting { 1 } else { (self.run.next_index - 16).max(0) };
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
        let mut rims = Vec::new();
        for (i, alt) in stones {
            let draw = {
                let p = self.stone(i, alt);
                StoneDraw { i: p.i, x: p.x, z: p.z, r: p.r, line_id: p.line_id, lantern: p.lantern, bomb: p.bomb, gem_color: p.gem_color, gate_to: p.gate_to }
            };
            let at = self.project(draw.x, draw.z);
            let ahead = draw.z - self.run.pz;
            let mut fade = if counting { 1.0 } else { self.distance_fade(ahead) } * self.sky_band(at[1]);
            if draw.gate_to > 0 && ahead > -0.4 {
                fade = fade.max(0.92);
            }
            // A lantern passed keeps shining until it leaves the screen.
            if draw.lantern && ahead < 0.0 {
                fade = fade.max(self.sky_band(at[1]));
            }
            // A lantern ahead shows before its stone does, so it can be seen coming.
            let beacon = draw.lantern && ahead > 0.0;
            if fade < 0.02 && !beacon {
                continue;
            }
            let light = self.light_at(draw.x, draw.z);
            let hot = self.ignite.get(&draw.i).copied().unwrap_or(0.0);
            let pop = 1.0 + 0.075 * hot;
            let s = 0.25 * draw.r * self.cam_zoom * pop;
            let size = [512.0 * s, 320.0 * s];
            self.sprite(&mut frame.back, TEX_PROPS, false, [at[0], at[1] + 16.0 * self.cam_zoom], [size[0] * 1.25, size[1] * 0.62], self.prop("shadow"), [0.0, 0.0, 0.0, 0.40 * fade * light], 0.0, 0.0, 0.0);
            // Stones lose their shine as the dark comes in.
            let quiet = if self.dark() { (1.0 - light).clamp(0.0, 1.0) } else { 0.0 };
            let mode = if quiet > 0.0 { 1.0 } else { 0.0 };
            self.sprite(&mut frame.back, TEX_TILE, false, at, size, [0.0, 0.0, 1.0, 1.0], [light, light, light, fade], 0.0, quiet, mode);
            // A Tether stone keeps its edge, with smoked glass inside it.
            if draw.line_id != 0 {
                self.sprite(&mut frame.back, TEX_PROPS, false, at, size, self.prop("tether_face"), [light.max(0.4), light.max(0.4), light.max(0.4), fade], 0.0, 0.0, 0.0);
            }
            self.paint_stone_extras(frame, act, &draw, at, size, ahead, fade, hot, light);
            if draw.bomb {
                rims.push((draw.i, at, size, ahead, fade));
            }
        }
        // A Rift's edge glows in its color. It is drawn after every stone, so
        // the stone before it, which is nearer, does not cover half of it.
        let rim = self.prop("stone_rim");
        for (i, at, size, ahead, fade) in rims {
            let passed = i < self.run.next_index;
            let (tint, pulse, bomb_fade) = self.rift_look(i, passed, ahead, at, fade);
            self.sprite(&mut frame.back, TEX_PROPS, false, at, size, rim, [tint[0], tint[1], tint[2], 0.9 * bomb_fade], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, true, at, size, rim, [tint[0] * 0.6 * pulse, tint[1] * 0.6 * pulse, tint[2] * 0.6 * pulse, bomb_fade], 0.0, 0.0, 0.0);
        }
    }

    /// A Rift's color, its pulse, and how visible it is.
    fn rift_look(&self, i: i32, passed: bool, ahead: f32, at: [f32; 2], fade: f32) -> ([f32; 3], f32, f32) {
        let pulse = 0.82 + 0.18 * (self.time * 4.2 + i as f32).sin();
        let bomb_fade = if ahead > 0.0 { self.sky_band(at[1]) } else { fade };
        let tint = if passed { [0.30, 1.0, 0.45] } else { [1.0, 0.30, 0.12] };
        (tint, pulse, bomb_fade)
    }

    fn paint_stone_extras(&mut self, frame: &mut Frame, act: &Act, p: &StoneDraw, at: [f32; 2], size: [f32; 2], ahead: f32, fade: f32, hot: f32, light: f32) {
        let passed = p.i < self.run.next_index;
        if hot > 0.02 {
            let gs = 0.62 * self.cam_zoom * (1.0 + hot * 0.25);
            let col = [act.edge[0], act.edge[1], act.edge[2], (hot * 0.85).min(1.0) * fade * light];
            self.sprite(&mut frame.back, TEX_PROPS, true, [at[0], at[1] - 2.0], [256.0 * gs, 256.0 * gs * 0.72], self.prop("glow"), col, 0.0, 0.0, 0.0);
        }
        if p.bomb {
            // A Rift: a mine set into the stone. Its magma lights itself, so it reads in the dark.
            let (tint, pulse, bomb_fade) = self.rift_look(p.i, passed, ahead, at, fade);
            let lit = light.max(0.5);
            self.sprite(&mut frame.back, TEX_PROPS, false, at, size, self.prop("bomb_rock"), [lit, lit, lit, bomb_fade], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, true, at, size, self.prop("bomb_glow"), [tint[0] * pulse, tint[1] * pulse, tint[2] * pulse, bomb_fade], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, true, at, [size[0] * 1.15, size[1] * 1.15], self.prop("glow"), [tint[0], tint[1], tint[2], 0.15 * pulse * bomb_fade], 0.0, 0.0, 0.0);
        }
        if p.gem_color >= 0 && !passed {
            let tint = GEMS[p.gem_color.clamp(0, 6) as usize];
            let bob = (self.time * 2.6 + p.i as f32).sin() * 2.6;
            let gem_at = [at[0], at[1] - 30.0 * self.cam_zoom + bob];
            let gem_fade = if ahead > 0.0 { self.sky_band(at[1]) } else { fade };
            let shine = light.max(0.4);
            let gscl = 0.40 * self.cam_zoom;
            let rot = (self.time * 0.7 + p.i as f32).sin() * 0.12;
            self.sprite(&mut frame.back, TEX_PROPS, true, gem_at, [256.0 * 0.72 * self.cam_zoom, 256.0 * 0.72 * self.cam_zoom], self.prop("glow"), [tint[0], tint[1], tint[2], 0.62 * gem_fade * shine], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, false, gem_at, [192.0 * gscl, 192.0 * gscl], self.prop("gem"), [tint[0] * shine, tint[1] * shine, tint[2] * shine, gem_fade], rot, 0.0, 0.0);
        }
        if p.lantern && p.gate_to <= 0 {
            let seen = if passed { fade } else { fade.max(self.sky_band(at[1])) };
            self.paint_lantern(frame, p.i, at, seen, None);
        }
    }

    /// A lantern hanging over the center of stone `i`, dark until the spark
    /// passes it. `cord_from` ties it to a screen height, as under a gate.
    fn paint_lantern(&mut self, frame: &mut Frame, i: i32, stone: [f32; 2], fade: f32, cord_from: Option<f32>) {
        let zoom = self.cam_zoom;
        let lit = i < self.run.next_index;
        let bob = (self.time * 1.6 + i as f32).sin() * 1.2 * zoom;
        let size = [72.0 * LANTERN_SCALE * zoom, 128.0 * LANTERN_SCALE * zoom];
        // The picture's footprint sits LANTERN_FOOT below its middle.
        let foot = stone[1] - LANTERN_LIFT * zoom + bob;
        let pos = [stone[0], foot - LANTERN_FOOT * LANTERN_SCALE * zoom];
        // Light on the stone right under it, so it reads as over the center.
        if lit {
            self.sprite(&mut frame.back, TEX_PROPS, true, stone, [96.0 * zoom, 60.0 * zoom], self.prop("glow"), [1.0, 0.84, 0.56, 0.55 * fade], 0.0, 0.0, 0.0);
        } else {
            self.sprite(&mut frame.back, TEX_PROPS, false, stone, [40.0 * zoom, 25.0 * zoom], self.prop("shadow"), [0.0, 0.0, 0.0, 0.35 * fade], 0.0, 0.0, 0.0);
        }
        if let Some(y0) = cord_from {
            let y1 = pos[1] - size[1] * 0.5 + 12.0 * LANTERN_SCALE * zoom;
            if y1 > y0 {
                self.sprite(&mut frame.back, TEX_PROPS, false, [stone[0], (y0 + y1) * 0.5], [1.6 * zoom, y1 - y0], self.prop("white"), [0.85, 0.86, 0.88, fade], 0.0, 0.0, 0.0);
            }
        }
        if lit {
            let flicker = 0.92 + 0.08 * (self.time * 9.0 + i as f32).sin();
            let g = 150.0 * zoom;
            self.sprite(&mut frame.back, TEX_PROPS, true, pos, [g, g], self.prop("glow"), [1.0, 0.84, 0.56, 0.55 * fade * flicker], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, false, pos, size, self.prop("lantern_on"), [1.0, 1.0, 1.0, fade], 0.0, 0.0, 0.0);
        } else {
            // Unlit, it gives a faint white glow that breathes, so it can be seen coming.
            let breath = 0.85 + 0.15 * (self.time * 2.0 + i as f32).sin();
            let g = 130.0 * zoom;
            self.sprite(&mut frame.back, TEX_PROPS, true, pos, [g, g], self.prop("glow"), [0.86, 0.90, 1.0, 0.34 * fade * breath], 0.0, 0.0, 0.0);
            self.sprite(&mut frame.back, TEX_PROPS, false, pos, size, self.prop("lantern_off"), [1.0, 1.0, 1.0, fade], 0.0, 0.0, 0.0);
        }
    }

    fn paint_arches(&mut self, frame: &mut Frame) {
        if self.run.platforms.is_empty() {
            return;
        }
        let first = (self.run.next_index - 16).max(0);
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
            // A gate passed stays, with its lantern, until it leaves the screen.
            let fade = if ahead > 13.5 { (1.0 - (ahead - 13.5) / 2.5).clamp(0.0, 1.0) } else { 1.0 };
            let sc = 0.295 * r * self.cam_zoom;
            // Like the stones, an arch fades out near the top of the screen,
            // where the score or a card's text sits.
            let fade = fade * self.sky_band(at[1] - 300.0 * sc);
            if fade < 0.02 {
                continue;
            }
            let shade = self.light_at(x, z).max(0.35);
            self.sprite(&mut frame.back, TEX_ARCH, false, [at[0], at[1] - 88.0 * sc], [880.0 * sc, 720.0 * sc], [0.0, 0.0, 1.0, 1.0], [shade, shade, shade, fade], 0.0, 0.0, 0.0);
            let number_at = [at[0], at[1] + (252.0 - 448.0) * sc];
            self.text(&mut frame.back, &format!("{}", gate_to + 1), 20, number_at[0], number_at[1] - 12.0, [CREAM[0], CREAM[1], CREAM[2], fade], 1, 1.0);
            // A gate is a lantern too. It hangs under the number.
            self.paint_lantern(frame, i, at, fade, Some(number_at[1] + 12.0));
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
            let mut fade = 0.0;
            for z in zs {
                fade += self.distance_fade(z - self.run.pz);
            }
            fade /= 3.0;
            if fade < 0.05 {
                continue;
            }
            let hold = self.holds.iter().rev().find(|h| h.id == id).map(|h| (h.from, h.to));
            let q = |v: f32| (v * 50.0).round() as i32;
            let key = (id, hold.map(|h| q(h.0)).unwrap_or(-1), hold.map(|h| q(h.1)).unwrap_or(-1), (fade * 40.0).round() as i32);
            if slot < self.marks.len() && self.marks[slot].0 == key {
                frame.plane.extend_from_slice(&self.marks[slot].1);
            } else {
                let mesh = {
                    let refs = [&self.run.platforms[a], &self.run.platforms[b], &self.run.platforms[c]];
                    marks::paint(refs, fade, hold)
                };
                frame.plane.extend_from_slice(&mesh);
                if slot < self.marks.len() {
                    self.marks[slot] = (key, mesh);
                } else {
                    self.marks.push((key, mesh));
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
        self.sprite(&mut frame.front, TEX_PROPS, true, [at[0], at[1] + 2.0], [256.0 * hs, 256.0 * hs], self.prop("glow"), [1.0, 0.52, 0.2, 0.72 * fade * self.spark_glow()], 0.0, 0.0, 0.0);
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
        let flies = self.flies.clone();
        let to = [self.view_w * 0.5, self.safe_top + 40.0];
        for f in &flies {
            let u = f.t.clamp(0.0, 1.0);
            let e = u * u * (3.0 - 2.0 * u);
            let pos = [f.from[0] + (to[0] - f.from[0]) * e, f.from[1] + (to[1] - f.from[1]) * e];
            let a = if u < 0.85 { 1.0 } else { (1.0 - u) / 0.15 };
            self.text(&mut frame.hud, &format!("+{}", f.amount), 32, pos[0], pos[1] - 16.0, [GOLD[0], GOLD[1], GOLD[2], a], 1, 1.0 + 0.2 * (1.0 - e));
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
            let flying: i32 = self.flies.iter().map(|f| f.amount).sum();
            let shown = if self.phase == Phase::Dying { self.final_score } else { self.run.score - flying };
            let ahead = self.best > 0 && self.run.score > self.best && self.phase == Phase::Play;
            let col = if ahead { GOLD } else { CREAM };
            self.text(&mut frame.hud, &shown.to_string(), 64, w * 0.5, top + 8.0, col, 1, self.score_punch);
            if !self.drilling() {
                self.text(&mut frame.hud, &format!("GATE  {}", self.run.gate + 1), 20, w * 0.5, top + 78.0, act.edge, 1, 1.0);
            }
            if self.best > 0 && !self.drilling() {
                self.text(&mut frame.hud, &format!("BEST  {}", self.best), 16, w * 0.5, top + 108.0, [CREAM[0], CREAM[1], CREAM[2], 0.7], 1, 1.0);
            }
            let y = top + if self.best > 0 && !self.drilling() { 132.0 } else { 108.0 };
            self.paint_bonus(frame, w * 0.5, y);
            self.paint_sockets(frame, top + 156.0);
            if !self.drilling() {
                self.button(frame, PAUSE, "II", w - 64.0, top + 8.0, 48.0, 36.0, false);
            }
            self.paint_coach(frame);
            if self.phase == Phase::Play {
                self.paint_bonus_tag(frame);
            }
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
            // The card's scene shows through, with its hints.
            self.dim(frame, 0.25);
            self.paint_coach(frame);
            let page = LESSONS[self.lesson.min(LESSONS.len() - 1)];
            let (title, body, next) = (page.0, page.1, page.2);
            // A long title steps down a size to fit the screen.
            let size = [32u16, 26, 22].into_iter().find(|s| self.measure(title, *s) <= w - 40.0).unwrap_or(22);
            self.text(&mut frame.hud, title, size, w * 0.5, top + 16.0, CREAM, 1, 1.0);
            let used = self.text_block(&mut frame.hud, body, 20, 32.0, top + 72.0, w - 64.0, [CREAM[0], CREAM[1], CREAM[2], 0.92]);
            // The Points and bonus card shows the score and bonus as they look in play.
            if self.card_scene == "start" {
                let y = top + 72.0 + used + 36.0;
                self.text(&mut frame.hud, &self.run.score.to_string(), 64, w * 0.5, y, CREAM, 1, 1.0);
                self.paint_bonus(frame, w * 0.5, y + 74.0);
            }
            let bw = (w - 80.0).min(240.0);
            let x = (w - bw) * 0.5;
            let y = h - bottom - 108.0;
            self.button(frame, NEXT, next, x, y, bw, 52.0, true);
            self.button(frame, BACK, "Back", x, y + 58.0, bw, 44.0, false);
        }
        if self.drilling() {
            self.button(frame, MENU, "Menu", 16.0, top + 8.0, 96.0, 40.0, false);
            let banner = if self.run.drill_passed() {
                "Nice!"
            } else if self.drill_retry > 0.0 {
                "Try again."
            } else {
                match self.drill {
                    "turn" => "Tap when the spark is over the gold circle.",
                    "bomb" => "Tap on the stone just before the Rift.",
                    "line" => "Press on the circle. Let go on the square.",
                    _ => "",
                }
            };
            self.text_block(&mut frame.hud, banner, 20, 24.0, h - bottom - 80.0, w - 48.0, CREAM);
        }
        if self.phase == Phase::Scores {
            self.dim(frame, 0.42);
            self.text(&mut frame.hud, "High Scores", 32, w * 0.5, top + 16.0, CREAM, 1, 1.0);
            // Three lists: by score, by best combo, by gate reached.
            let tabs = [(TAB_SCORE, "Score"), (TAB_COMBO, "Combo"), (TAB_GATE, "Gate")];
            let tw = ((w - 48.0) / 3.0).min(110.0);
            let tx = (w - tw * 3.0 - 16.0) * 0.5;
            for (k, (id, label)) in tabs.iter().enumerate() {
                self.button(frame, *id, label, tx + k as f32 * (tw + 8.0), top + 62.0, tw, 40.0, k as u8 == self.scores_tab);
            }
            if self.scores.is_empty() {
                self.text(&mut frame.hud, "No runs yet", 20, w * 0.5, top + 130.0, [CREAM[0], CREAM[1], CREAM[2], 0.7], 1, 1.0);
            } else {
                let tab = self.scores_tab;
                let dim = [CREAM[0], CREAM[1], CREAM[2], 0.6];
                // Each run: the list's value and the name, then the other two values.
                for (i, e) in ranked(&self.scores, tab).iter().enumerate() {
                    let y = top + 120.0 + i as f32 * 46.0;
                    let (main, rest) = match tab {
                        1 => (format!("×{}", e.combo), format!("{}  ·  Gate {}", e.score, e.gate)),
                        2 => (format!("Gate {}", e.gate), format!("{}  ·  ×{}", e.score, e.combo)),
                        _ => (format!("{}", e.score), format!("×{}  ·  Gate {}", e.combo, e.gate)),
                    };
                    self.text(&mut frame.hud, &main, 20, 32.0, y, GOLD, 0, 1.0);
                    self.text(&mut frame.hud, &e.name, 20, 118.0, y, CREAM, 0, 1.0);
                    self.text(&mut frame.hud, &stamp(e.at), 16, w - 32.0, y + 3.0, dim, 2, 1.0);
                    self.text(&mut frame.hud, &rest, 16, 118.0, y + 24.0, dim, 0, 1.0);
                }
            }
            let bw = (w - 80.0).min(240.0);
            self.button(frame, BACK, "Back", (w - bw) * 0.5, h - bottom - 64.0, bw, 48.0, false);
        }
        if self.phase == Phase::Over {
            self.dim(frame, 0.38);
            let bw = (w - 64.0).min(280.0);
            let x = (w - bw) * 0.5;
            let stack = 52.0 * 2.0 + 14.0;
            let by = h - bottom - stack;
            let y = top + (by - top) * 0.34;
            self.text(&mut frame.hud, self.final_reason.copy(), 26, w * 0.5, y, ROSE, 1, 1.0);
            if self.showed_new {
                self.text(&mut frame.hud, "NEW BEST", 20, w * 0.5, y + 34.0, GOLD, 1, 1.0);
            }
            self.text(&mut frame.hud, &self.final_score.to_string(), 64, w * 0.5, y + 70.0, CREAM, 1, 1.0);
            // The run's best combo and the gate it reached, gold when a record.
            let dim = [CREAM[0], CREAM[1], CREAM[2], 0.65];
            let combo = format!("×{}", self.final_combo);
            let gate = format!("{}", self.final_gate);
            let stats = [(w * 0.32, combo, "BEST COMBO", self.new_combo), (w * 0.68, gate, "GATE", self.new_gate)];
            for (cx, value, label, record) in stats {
                self.text(&mut frame.hud, &value, 32, cx, y + 148.0, if record { GOLD } else { CREAM }, 1, 1.0);
                self.text(&mut frame.hud, label, 16, cx, y + 190.0, dim, 1, 1.0);
            }
            self.button(frame, START, "Retry", x, by, bw, 52.0, true);
            self.button(frame, HOME, "Home", x, by + 66.0, bw, 52.0, false);
        }
        if self.flash_a > 0.01 {
            self.sprite(&mut frame.hud, TEX_PROPS, false, [w * 0.5, h * 0.5], [w + 4.0, h + 4.0], self.prop("white"), [1.0, 0.96, 0.92, self.flash_a], 0.0, 0.0, 0.0);
        }
    }

    /// The bonus still to bank, and the multiplier the next lantern banks it at.
    fn paint_bonus(&mut self, frame: &mut Frame, cx: f32, y: f32) {
        let label = "BONUS";
        let amount = format!("+{}", self.run.bonus);
        let mult = self.run.multiplier();
        let tag = format!("×{mult}");
        let gap = 10.0;
        let wl = self.measure(label, 16);
        let wa = self.measure(&amount, 22);
        let wm = self.measure(&tag, 22);
        let x = cx - (wl + gap + wa + gap + wm) * 0.5;
        self.text(&mut frame.hud, label, 16, x, y + 4.0, [CREAM[0], CREAM[1], CREAM[2], 0.7], 0, 1.0);
        self.text(&mut frame.hud, &amount, 22, x + wl + gap, y, CREAM, 0, 1.0);
        let col = if mult > 0 { GOLD } else { [ROSE[0], ROSE[1], ROSE[2], 0.8] };
        self.text(&mut frame.hud, &tag, 22, x + wl + gap + wa + gap, y, col, 0, 1.0);
    }

    /// The bonus and multiplier, live, over the next lantern, where they will
    /// be banked. While that lantern is still beyond the top of the track, the
    /// tag waits at the top, above where it will appear.
    fn paint_bonus_tag(&mut self, frame: &mut Frame) {
        let start = self.run.next_index.max(0) as usize;
        let Some(p) = self.run.platforms.iter().skip(start).find(|p| p.lantern) else { return };
        let (x, z, r, gate) = (p.x, p.z, p.r, p.gate_to > 0);
        let at = self.project(x, z);
        let zoom = self.cam_zoom;
        let above = if gate {
            // Over the gate's arch.
            448.0 * 0.295 * r * zoom + 22.0
        } else {
            // Over the lantern hanging above its stone.
            (LANTERN_LIFT + LANTERN_FOOT * LANTERN_SCALE + 64.0 * LANTERN_SCALE) * zoom + 22.0
        };
        let ceiling = self.safe_top + 200.0;
        let y = (at[1] - above).max(ceiling);
        let amount = format!("+{}", self.run.bonus);
        let mult = self.run.multiplier();
        let tag = format!("×{mult}");
        let gap = 8.0;
        let wa = self.measure(&amount, 22);
        let wm = self.measure(&tag, 22);
        let width = wa + gap + wm + 20.0;
        let cx = at[0].clamp(width * 0.5 + 8.0, self.view_w - width * 0.5 - 8.0);
        self.round(&mut frame.hud, cx - width * 0.5, y - 16.0, width, 32.0, [0.03, 0.04, 0.07, 0.55], 10.0);
        let x0 = cx - width * 0.5 + 10.0;
        self.text(&mut frame.hud, &amount, 22, x0, y - 14.0, CREAM, 0, 1.0);
        let col = if mult > 0 { GOLD } else { [ROSE[0], ROSE[1], ROSE[2], 0.85] };
        self.text(&mut frame.hud, &tag, 22, x0 + wa + gap, y - 14.0, col, 0, 1.0);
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

    /// Hints on the track, every run: the Perfect zone and TAP on the first
    /// two bends, JUMP on the first Rift, and HOLD and RELEASE on the first
    /// Tether. Practice runs show the hint for their own lesson.
    fn paint_coach(&mut self, frame: &mut Frame) {
        let pz = self.run.pz;
        let next = self.run.next_index;
        let mut hints: Vec<(usize, &'static str)> = Vec::new();
        let mut tether: i32 = 0;
        let card = self.phase == Phase::Tutorial && self.drill.is_empty();
        let lesson = if card { self.card_scene } else { self.drill };
        if (self.drilling() && !self.run.drill_passed()) || card {
            let start = (next - 1).max(0) as usize;
            for (i, p) in self.run.platforms.iter().enumerate().skip(start) {
                let hint = match lesson {
                    "turn" if p.corner => "TAP",
                    "bomb" if p.bomb => "JUMP",
                    "line" if p.line_id != 0 && p.line_at == 0 => "HOLD",
                    _ => continue,
                };
                if hint == "HOLD" {
                    tether = p.line_id;
                }
                hints.push((i, hint));
                break;
            }
        } else if self.phase == Phase::Play {
            let near = |z: f32| z - pz <= 9.0;
            // The first two bends, until each one's window has closed.
            for (i, p) in self.run.platforms.iter().enumerate().filter(|(_, p)| p.corner).take(2) {
                if p.z + p.r * 0.72 >= pz && near(p.z) {
                    hints.push((i, "TAP"));
                    break;
                }
            }
            // The first Rift, until it is hopped.
            if let Some((i, p)) = self.run.platforms.iter().enumerate().find(|(_, p)| p.bomb) {
                if p.i >= next && near(p.z) {
                    hints.push((i, "JUMP"));
                }
            }
            // The first Tether, until it is entered.
            if let Some((i, p)) = self.run.platforms.iter().enumerate().find(|(_, p)| p.line_id != 0 && p.line_at == 0) {
                tether = p.line_id;
                if p.i >= next && near(p.z) {
                    hints.push((i, "HOLD"));
                }
            }
        }
        let pulse = 0.5 + 0.5 * (self.time * 4.4).sin();
        for (i, hint) in hints {
            let (x, z) = {
                let s = &self.run.platforms[i];
                (s.x, s.z)
            };
            let pos = self.project(x, z);
            if hint == "TAP" {
                // The Perfect zone, flat on the stone: turn with the spark over it.
                let fade = self.distance_fade(z - pz);
                frame.plane.extend(marks::zone([x, z], PERFECT_DIST, fade, pulse));
            }
            self.coach_word(frame, hint, pos, pulse);
        }
        // RELEASE on the first Tether's last stone, while it is ahead.
        if tether != 0 {
            let end = self.run.platforms.iter().find(|p| p.line_id == tether && p.line_at == 2).map(|p| (p.x, p.z));
            if let Some((x, z)) = end {
                let ahead = z - pz;
                if (-0.2..=11.0).contains(&ahead) {
                    let pos = self.project(x, z);
                    self.coach_word(frame, "RELEASE", pos, pulse);
                }
            }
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
        Save { best: self.best, scores: self.scores.clone(), last_name: self.last_name.clone() }
    }
}

fn dim(color: [f32; 4], k: f32) -> [f32; 4] {
    [color[0] * k, color[1] * k, color[2] * k, color[3]]
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{} {}", MONTHS[(m as usize).saturating_sub(1).min(11)], d)
}

fn load_save() -> Save {
    parse_save(&read_store())
}

fn store_save(save: &Save) {
    write_store(&format_save(save));
}

fn format_save(save: &Save) -> String {
    let mut out = format!("{SAVE_VERSION}\n{}\n{}\n", save.last_name, save.scores.len());
    for e in &save.scores {
        out.push_str(&format!("{} {} {} {} {}\n", e.score, e.combo, e.gate, e.at, e.name));
    }
    out
}

/// While the game is in development, a save from another version is
/// discarded rather than converted.
const SAVE_VERSION: &str = "5";

fn parse_save(raw: &str) -> Save {
    let mut lines = raw.lines();
    if lines.next() != Some(SAVE_VERSION) {
        lines = "".lines();
    }
    let last_name = clean_name(lines.next().unwrap_or(""));
    let last_name = if last_name == "Player" { String::new() } else { last_name };
    let n: usize = lines.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut scores = Vec::new();
    for _ in 0..n {
        let Some(line) = lines.next() else { break };
        let mut parts = line.splitn(5, ' ');
        let mut num = || parts.next().and_then(|s| s.parse::<u64>().ok());
        let (Some(score), Some(combo), Some(gate), Some(at)) = (num(), num(), num(), num()) else { continue };
        let name = clean_name(parts.next().unwrap_or(""));
        if score > 0 {
            scores.push(Entry { score: score as i32, combo: combo as i32, gate: gate as i32, at, name });
        }
    }
    let best = scores.iter().map(|e| e.score).max().unwrap_or(0);
    Save { best, scores, last_name }
}

/// A name as the game can show it: letters, digits, spaces and the plain
/// punctuation the font has, at most 12 characters. Empty becomes "Player".
fn clean_name(raw: &str) -> String {
    let kept: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " .,'!?-:;/&+()[]".contains(*c))
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(12).collect();
    let name = name.trim().to_string();
    if name.is_empty() { "Player".to_string() } else { name }
}

/// Shows the name box over the game, filled with `prefill`. False when
/// there is no box to show, as in the desktop build.
fn ask_name(prefill: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return false };
        let (Some(boxed), Some(input)) = (doc.get_element_by_id("namebox"), doc.get_element_by_id("name")) else { return false };
        if let Ok(input) = input.dyn_into::<web_sys::HtmlInputElement>() {
            input.set_value(prefill);
        }
        let _ = boxed.remove_attribute("data-done");
        let _ = boxed.remove_attribute("hidden");
        true
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = prefill;
        false
    }
}

/// The name, once the player has pressed Save.
fn take_name() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let doc = web_sys::window().and_then(|w| w.document())?;
        let boxed = doc.get_element_by_id("namebox")?;
        boxed.get_attribute("data-done")?;
        let _ = boxed.remove_attribute("data-done");
        let input = doc.get_element_by_id("name")?.dyn_into::<web_sys::HtmlInputElement>().ok()?;
        Some(input.value())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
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

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(score: i32, combo: i32, gate: i32, at: u64) -> Entry {
        Entry { score, combo, gate, at, name: "Ember Fox".to_string() }
    }

    #[test]
    fn a_save_reads_back_what_was_written() {
        let save = Save { best: 340, scores: vec![entry(120, 5, 2, 10), entry(340, 2, 3, 20)], last_name: "Ember Fox".to_string() };
        let back = parse_save(&format_save(&save));
        assert_eq!(back.best, 340);
        assert_eq!(back.scores.len(), 2);
        assert_eq!((back.scores[1].score, back.scores[1].combo, back.scores[1].gate, back.scores[1].at), (340, 2, 3, 20));
        assert_eq!(back.scores[1].name, "Ember Fox");
        assert_eq!(back.last_name, "Ember Fox");
    }

    #[test]
    fn a_save_from_another_version_is_discarded() {
        let back = parse_save("4\n1\n120 1 1 5\n");
        assert!(back.scores.is_empty());
        assert_eq!(back.best, 0);
    }

    #[test]
    fn every_how_to_play_card_fits_a_small_phone() {
        let art = crate::atlas::load();
        let session = Session::new(&art);
        let (w, h) = (360.0, 640.0);
        for (title, body, _, _, _) in LESSONS {
            let fits = [32u16, 26, 22].into_iter().any(|s| session.measure(title, s) <= w - 40.0);
            assert!(fits, "title too wide: {title}");
            // Lay the body out the way the card does and measure its height.
            let lh = session.heights.get(&20).copied().unwrap_or(24.0);
            let mut height = 0.0;
            for paragraph in body.split('\n') {
                if paragraph.is_empty() {
                    height += lh * 0.55;
                    continue;
                }
                let mut line = String::new();
                let mut lines = 1.0;
                for word in paragraph.split(' ') {
                    let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                    if session.measure(&trial, 20) > w - 64.0 && !line.is_empty() {
                        lines += 1.0;
                        line = word.to_string();
                    } else {
                        line = trial;
                    }
                }
                height += lines * lh;
            }
            // The text starts 72 px down and must end above the buttons.
            assert!(72.0 + height < h - 108.0 - 16.0, "{title} runs into the buttons: {height}");
        }
    }

    #[test]
    fn names_are_cleaned_to_what_the_game_can_show() {
        assert_eq!(clean_name("  Ana  Rita "), "Ana Rita");
        assert_eq!(clean_name("Zoë ✨"), "Zo");
        assert_eq!(clean_name("A very long name indeed"), "A very long");
        assert_eq!(clean_name("   "), "Player");
    }

    #[test]
    fn every_card_scene_shows_its_element_ahead() {
        let art = crate::atlas::load();
        let mut session = Session::new(&art);
        for i in 0..LESSONS.len() {
            session.lesson = i;
            session.show_card_scene();
            let run = &session.run;
            assert!(run.alive, "card {i}: the run should still be going");
            let scene = LESSONS[i].4;
            if scene == "start" {
                continue;
            }
            if scene == "perfect" {
                assert!(session.floaters.iter().any(|f| f.text.starts_with("PERFECT")), "the Perfects card should show a Perfect");
                assert!(session.run.combo >= 2);
                continue;
            }
            let found = run.platforms.iter().flat_map(|p| std::iter::once(p).chain(p.alt.as_deref())).any(|q| {
                let hit = match scene {
                    "turn" => q.corner,
                    "bomb" => q.bomb,
                    "line" => q.line_id != 0 && q.line_at == 0,
                    "lantern" => q.lantern,
                    "gem" => q.gem_color >= 0,
                    _ => false,
                };
                hit && (1.6..=3.2).contains(&(q.z - run.pz))
            });
            assert!(found, "card {i} ({scene}): its element is not just ahead");
        }
    }

    #[test]
    fn each_list_sorts_by_its_own_value() {
        let runs = [entry(120, 5, 2, 10), entry(340, 2, 3, 20), entry(80, 9, 1, 30)];
        let first = |tab: u8| ranked(&runs, tab)[0].at;
        assert_eq!(first(0), 20, "by score");
        assert_eq!(first(1), 30, "by best combo");
        assert_eq!(first(2), 20, "by gate");
    }
}
