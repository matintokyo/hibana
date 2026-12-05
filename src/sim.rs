//! The track and its rules. The spark moves forward in z
//! and sideways in x at the same rate. A tap flips the sign of x. Stones are
//! diamonds. A centered flip at a bend stays on the stones.

use std::collections::HashMap;

pub const SPACING: f32 = 1.0;
pub const SUPPORT_EPS: f32 = 0.03;
pub const MAX_SPEED: f32 = 5.15;
pub const BASE_SPEED: f32 = 2.22;
pub const GATE_SPEEDS: [f32; 7] = [2.22, 2.71, 3.20, 3.69, 4.18, 4.66, 5.15];
pub const GATE_BARS: [i32; 7] = [1, 2, 4, 6, 8, 12, 16];
pub const PERFECT_DIST: f32 = 0.26;
pub const NEAR_DIST: f32 = 0.52;
pub const LOOKAHEAD: f32 = 16.0;
pub const SUBSTEP: f32 = 0.004;
/// The game always moves in ticks of this many seconds, on every device, so
/// a run plays out the same at any frame rate.
pub const TICK: f32 = SUBSTEP;
pub const FORK_LEN: i32 = 6;
pub const FORK_GAP: i32 = 32;
pub const FORK_FIRST: i32 = 20;
/// A lantern stands on every bar line, so a lantern stretch is one bar.
pub const BAR: i32 = 16;
pub const GEM_SCORE: i32 = 50;
pub const SET_SCORE: i32 = 1000;
pub const GEM_KINDS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Death {
    Early,
    Late,
    Bomb,
    Line,
    Edge,
}

impl Death {
    pub fn copy(self) -> &'static str {
        match self {
            Death::Early => "Too soon",
            Death::Late => "Too late",
            Death::Bomb => "Into the Rift",
            Death::Line => "Tether broke",
            Death::Edge => "Off the edge",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Land { index: i32, corner: bool },
    Perfect { combo: i32, x: f32, z: f32 },
    Near { x: f32, z: f32 },
    /// A bend off center reset a multiplier above zero.
    Break { x: f32, z: f32 },
    Gem { x: f32, z: f32, color: i32, fresh: bool, set: bool },
    Hop,
    Line,
    /// A lantern banked the bonus: `bonus` times `mult` was added to the score.
    Bank { bonus: i32, mult: i32, x: f32, z: f32 },
    Gate { gate: i32, x: f32, z: f32 },
    Die { reason: Death },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Hop,
    Line,
    Flip,
}

#[derive(Clone, Debug)]
pub struct Platform {
    pub i: i32,
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub corner: bool,
    pub choice: bool,
    pub lantern: bool,
    pub gem_color: i32,
    pub bomb: bool,
    pub line_id: i32,
    pub line_at: i32,
    pub alt: Option<Box<Platform>>,
    pub turn_from: f32,
    pub gate_to: i32,
    pub lat: f32,
    pub exit: f32,
}

impl Platform {
    fn blank(i: i32) -> Self {
        Self {
            i,
            x: 0.0,
            z: 0.0,
            r: 1.1,
            corner: false,
            choice: false,
            lantern: false,
            gem_color: -1,
            bomb: false,
            line_id: 0,
            line_at: 0,
            alt: None,
            turn_from: 0.0,
            gate_to: 0,
            lat: 1.0,
            exit: 1.0,
        }
    }
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self { state: seed | 1 }
    }

    fn u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0xA076_1D64_78BD_642F);
        let t = u128::from(self.state) * u128::from(self.state ^ 0xE703_7ED1_A0B4_28DB);
        ((t >> 64) ^ t) as u32
    }

    fn range_i(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.u32() % (hi - lo + 1) as u32) as i32
    }

    fn f32(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / (1u32 << 24) as f32
    }
}

pub struct Run {
    pub platforms: Vec<Platform>,
    pub px: f32,
    pub pz: f32,
    pub lat: f32,
    pub speed: f32,
    pub run_time: f32,
    pub gate: i32,
    pub alive: bool,
    /// The score: 1 for each stone, straight away, plus each bonus banked at a
    /// lantern. The bonus is lost on death.
    pub score: i32,
    pub bonus: i32,
    pub combo: i32,
    pub perfects: i32,
    /// The most Perfects in a row this run.
    pub max_combo: i32,
    pub gem_filled: [bool; GEM_KINDS],
    pub next_index: i32,
    pub death_reason: Death,
    /// Where the last lantern was lit. The run starts lit.
    pub lit_z: f32,
    pub tutorial: bool,
    pub drill_mark: i32,
    pub hopping: bool,
    pub hop_from_z: f32,
    pub hop_to_z: f32,
    pub hop_bomb_i: i32,
    pub holding: bool,
    pub line_hold: i32,
    pub line_end_z: f32,
    rng: Rng,
    gx: f32,
    gz: f32,
    glat: f32,
    left: i32,
    leg_i: i32,
    recent_short: i32,
    fork_at: i32,
    leg_start: usize,
    line_serial: i32,
    flip_x: f32,
    flip_z: f32,
    flip_valid: bool,
    pending_death: Option<Death>,
    /// A bend the spark has passed the center of without turning yet. It
    /// stays open until the end of its window; a turn in time is judged
    /// against it. The flag is whether missing it counts as a miss (a fork's
    /// split is optional).
    open_bend: Option<(Platform, bool)>,
    /// The last bend judged, so it is not judged twice.
    judged_i: i32,
    /// Events from a turn, which happens between steps; the next step
    /// hands them on.
    queued: Vec<Event>,
    gate_at_stone: HashMap<i32, i32>,
    bot_aim_z: f32,
    bot_aim_exit: f32,
    bot_aim_ok: bool,
}

impl Run {
    pub fn new(seed: u64, drill: &str) -> Self {
        let mut run = Self {
            platforms: Vec::new(),
            px: 0.0,
            pz: 0.0,
            lat: 1.0,
            speed: BASE_SPEED,
            run_time: 0.0,
            gate: 0,
            alive: true,
            score: 0,
            bonus: 0,
            combo: 0,
            perfects: 0,
            max_combo: 0,
            gem_filled: [false; GEM_KINDS],
            next_index: 1,
            death_reason: Death::Edge,
            lit_z: 0.0,
            tutorial: false,
            drill_mark: -1,
            hopping: false,
            hop_from_z: 0.0,
            hop_to_z: 0.0,
            hop_bomb_i: -1,
            holding: false,
            line_hold: 0,
            line_end_z: -1.0,
            rng: Rng::new(seed),
            gx: 0.0,
            gz: 0.0,
            glat: 1.0,
            left: 0,
            leg_i: 0,
            recent_short: 0,
            fork_at: FORK_FIRST,
            leg_start: 0,
            line_serial: 1,
            flip_x: 0.0,
            flip_z: 0.0,
            flip_valid: false,
            pending_death: None,
            open_bend: None,
            judged_i: -1,
            queued: Vec::new(),
            gate_at_stone: HashMap::new(),
            bot_aim_z: 0.0,
            bot_aim_exit: 0.0,
            bot_aim_ok: false,
        };
        run.mark_gates();
        if !drill.is_empty() {
            run.tutorial = true;
            run.build_drill(drill);
        } else {
            run.ensure(12.0);
        }
        run
    }

    /// The multiplier a lantern banks the bonus at: the Perfects in a row.
    pub fn multiplier(&self) -> i32 {
        self.combo
    }

    pub fn gem_kinds_filled(&self) -> i32 {
        self.gem_filled.iter().filter(|h| **h).count() as i32
    }

    pub fn drill_passed(&self) -> bool {
        self.tutorial && self.drill_mark >= 0 && self.next_index > self.drill_mark
    }

    pub fn hop_lift(&self) -> f32 {
        if !self.hopping || self.hop_to_z <= self.hop_from_z {
            return 0.0;
        }
        let u = ((self.pz - self.hop_from_z) / (self.hop_to_z - self.hop_from_z)).clamp(0.0, 1.0);
        (u * std::f32::consts::PI).sin()
    }

    pub fn flip(&mut self) {
        if !self.alive || self.hopping {
            return;
        }
        self.lat = -self.lat;
        self.flip_x = self.px;
        self.flip_z = self.pz;
        self.flip_valid = true;
        self.judge_turn();
    }

    /// Judges a turn the moment it happens, against the bend it belongs to:
    /// a bend just passed and still open, or else the nearest bend ahead
    /// whose window holds the turn. It must head out the bend's way.
    fn judge_turn(&mut self) {
        let mut events = Vec::new();
        if let Some((p, _)) = self.open_bend.clone() {
            if self.turn_fits(&p) {
                self.open_bend = None;
                self.judged_i = p.i;
                self.score_corner(&p, &mut events);
                self.queued.extend(events);
                return;
            }
        }
        let start = self.next_index.max(0) as usize;
        let end = (start + 3).min(self.platforms.len());
        let mut best: Option<(f32, Platform)> = None;
        for j in start..end {
            for alt in [false, true] {
                let Some(p) = self.stone_ref(j, alt) else { continue };
                let bend = p.choice || self.counts_as_corner(p);
                if !bend || p.i == self.judged_i || !self.turn_fits(p) {
                    continue;
                }
                let d = (self.flip_x - p.x).powi(2) + (self.flip_z - p.z).powi(2);
                if best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, p.clone()));
                }
            }
        }
        if let Some((_, p)) = best {
            self.judged_i = p.i;
            self.score_corner(&p, &mut events);
            self.queued.extend(events);
        }
    }

    /// Whether the last turn lies in a bend's window and heads out its way.
    fn turn_fits(&self, p: &Platform) -> bool {
        self.flip_valid && (self.flip_z - p.z).abs() <= p.r * 0.72 && self.lat * p.exit > 0.0
    }

    pub fn cancel_flip(&mut self) {
        self.lat = -self.lat;
        self.flip_valid = false;
    }

    pub fn set_holding(&mut self, down: bool) {
        self.holding = down;
        if down || !self.alive || self.line_hold == 0 {
            return;
        }
        if self.pz < self.line_end_z - 0.50 {
            self.pending_death = Some(Death::Line);
        }
    }

    pub fn press(&mut self) -> Action {
        if !self.alive || self.hopping {
            return Action::None;
        }
        self.ensure(self.pz + 8.0);
        if self.try_hop() {
            return Action::Hop;
        }
        if self.try_line() {
            return Action::Line;
        }
        self.flip();
        Action::Flip
    }

    /// Plays bombs and hold-lines, then flips on the beat. Used by the tutorial
    /// check and by `?bot=1`.
    pub fn bot_tick(&mut self, dt: f32) {
        self.clear_hazards();
        if self.hopping {
            return;
        }
        if !self.bot_aim_ok || self.lat * self.bot_aim_exit > 0.0 {
            if let Some((z, exit)) = self.next_corner(self.pz - 0.25, self.riding_steer()) {
                self.bot_aim_z = z;
                self.bot_aim_exit = exit;
                self.bot_aim_ok = true;
            } else {
                self.bot_aim_ok = false;
            }
        }
        if !self.bot_aim_ok || self.lat * self.bot_aim_exit > 0.0 {
            return;
        }
        let target = self.bot_aim_z;
        if self.pz < target && self.pz + self.speed * dt >= target {
            self.flip();
            self.bot_aim_ok = false;
        }
    }

    pub fn clear_hazards(&mut self) {
        if !self.alive {
            return;
        }
        self.ensure(self.pz + 8.0);
        if self.line_hold != 0 && self.pz >= self.line_end_z - 0.45 {
            self.set_holding(false);
        }
        if self.hopping {
            return;
        }
        if self.bomb_window().is_some() {
            self.press();
            return;
        }
        if self.line_hold == 0 && self.line_window().is_some() {
            self.set_holding(true);
            self.press();
        }
    }

    pub fn step(&mut self, dt: f32) -> Vec<Event> {
        let mut events = std::mem::take(&mut self.queued);
        if !self.alive {
            return events;
        }
        let mut left = dt;
        while left > 0.0 && self.alive {
            let h = left.min(SUBSTEP);
            self.integrate(h, &mut events);
            left -= h;
        }
        events
    }

    pub fn bars_for(i: i32) -> i32 {
        if (i as usize) < GATE_BARS.len() {
            GATE_BARS[i as usize]
        } else {
            16
        }
    }

    pub fn speed_for(i: i32) -> f32 {
        if (i as usize) >= GATE_SPEEDS.len() {
            MAX_SPEED
        } else {
            GATE_SPEEDS[i as usize]
        }
    }

    pub fn gate_stone(g: i32) -> i32 {
        let mut idx = 0;
        for i in 0..g.max(0) {
            idx += Self::bars_for(i) * 16;
        }
        idx
    }

    fn mark_gates(&mut self) {
        self.gate_at_stone.clear();
        let mut idx = 0;
        for g in 1..65 {
            idx += Self::bars_for(g - 1) * 16;
            self.gate_at_stone.insert(idx, g);
        }
    }

    fn build_drill(&mut self, kind: &str) {
        self.gx = 0.0;
        self.gz = 0.0;
        let mut heading = 1.0;
        match kind {
            "turn" => {
                for _ in 0..4 {
                    self.drill_stone(heading, false);
                }
                let bend = self.drill_stone(heading, true);
                self.platforms[bend].exit = -heading;
                heading = -heading;
                for _ in 0..5 {
                    self.drill_stone(heading, false);
                }
                self.drill_mark = bend as i32;
            }
            "bomb" => {
                for _ in 0..4 {
                    self.drill_stone(heading, false);
                }
                let bomb = self.drill_stone(heading, false);
                self.platforms[bomb].bomb = true;
                let land = self.drill_stone(heading, false);
                for _ in 0..4 {
                    self.drill_stone(heading, false);
                }
                self.drill_mark = land as i32;
            }
            "line" => {
                for _ in 0..3 {
                    self.drill_stone(heading, false);
                }
                let mut end_stone = 0;
                for k in 0..3 {
                    let stone = self.drill_stone(heading, false);
                    self.platforms[stone].line_id = 1;
                    self.platforms[stone].line_at = k;
                    end_stone = stone;
                }
                for _ in 0..4 {
                    self.drill_stone(heading, false);
                }
                self.drill_mark = end_stone as i32;
            }
            _ => {}
        }
        self.speed = 1.55;
    }

    fn drill_stone(&mut self, heading: f32, bend: bool) -> usize {
        if !self.platforms.is_empty() {
            self.gx += heading * SPACING;
            self.gz += SPACING;
        }
        let mut stone = Platform::blank(self.platforms.len() as i32);
        stone.x = self.gx;
        stone.z = self.gz;
        stone.lat = heading;
        stone.exit = heading;
        stone.r = 1.14;
        stone.corner = bend;
        self.platforms.push(stone);
        self.platforms.len() - 1
    }

    fn integrate(&mut self, h: f32, events: &mut Vec<Event>) {
        if let Some(why) = self.pending_death.take() {
            self.die(events, why);
            return;
        }
        if self.line_hold != 0 && !self.holding && self.pz < self.line_end_z - 0.50 {
            self.die(events, Death::Line);
            return;
        }
        if !self.tutorial {
            self.ensure(self.pz + LOOKAHEAD);
        }
        self.run_time += h;
        self.speed = if self.tutorial { 1.55 } else { Self::speed_for(self.gate) };
        self.px += self.lat * self.speed * h;
        self.pz += self.speed * h;
        if self.support_at(self.px, self.pz) < 0 {
            self.die(events, self.classify());
            return;
        }
        while self.alive
            && (self.next_index as usize) < self.platforms.len()
            && self.platforms[self.next_index as usize].z <= self.pz
        {
            let idx = self.next_index as usize;
            let chosen = self.stone_here(idx, self.px, self.pz);
            let Some(p_i) = chosen else {
                self.die(events, self.classify());
                return;
            };
            let (bomb, line_id, line_at) = self.stone_bits(idx, p_i);
            if bomb {
                if self.hopping && self.hop_bomb_i == self.stone_index(idx, p_i) {
                    events.push(Event::Hop);
                    self.next_index += 1;
                    continue;
                }
                self.die(events, Death::Bomb);
                return;
            }
            if line_id != 0 && line_at > 0 && self.line_hold != line_id {
                self.die(events, Death::Line);
                return;
            }
            let done = line_id != 0 && line_at == 2 && self.line_hold == line_id;
            self.award(idx, p_i, events);
            if done {
                events.push(Event::Line);
                self.line_hold = 0;
            }
            self.next_index += 1;
        }
        // A bend passed without a turn closes at the end of its window.
        if let Some((p, must)) = self.open_bend.clone() {
            if self.pz > p.z + p.r * 0.72 {
                self.open_bend = None;
                self.judged_i = p.i;
                if must {
                    self.reset_combo(&p, events);
                }
            }
        }
        if self.hopping && self.pz >= self.hop_to_z {
            self.hopping = false;
        }
    }

    fn stone_index(&self, main: usize, which: StonePick) -> i32 {
        match which {
            StonePick::Main => self.platforms[main].i,
            StonePick::Alt => self.platforms[main].alt.as_ref().map(|a| a.i).unwrap_or(self.platforms[main].i),
        }
    }

    fn stone_bits(&self, main: usize, which: StonePick) -> (bool, i32, i32) {
        let p = match which {
            StonePick::Main => &self.platforms[main],
            StonePick::Alt => self.platforms[main].alt.as_ref().unwrap(),
        };
        (p.bomb, p.line_id, p.line_at)
    }

    fn award(&mut self, main: usize, which: StonePick, events: &mut Vec<Event>) {
        let snapshot = match which {
            StonePick::Main => self.platforms[main].clone(),
            StonePick::Alt => (**self.platforms[main].alt.as_ref().unwrap()).clone(),
        };
        events.push(Event::Land { index: snapshot.i, corner: snapshot.corner });
        self.score += 1;
        self.bonus += 1;
        if snapshot.gem_color >= 0 {
            self.bonus += GEM_SCORE;
            let color = snapshot.gem_color as usize;
            let fresh = color < GEM_KINDS && !self.gem_filled[color];
            if fresh {
                self.gem_filled[color] = true;
            }
            let completed = fresh && self.gem_kinds_filled() == GEM_KINDS as i32;
            if completed {
                self.score += SET_SCORE;
                self.gem_filled = [false; GEM_KINDS];
            }
            events.push(Event::Gem {
                x: snapshot.x,
                z: snapshot.z,
                color: snapshot.gem_color,
                fresh,
                set: completed,
            });
        }
        // A bend is judged when its turn happens. Passing its center without
        // a turn leaves it open until the end of its window.
        let bend = snapshot.choice || self.counts_as_corner(&snapshot);
        if bend && snapshot.i != self.judged_i {
            if self.turn_fits(&snapshot) {
                self.judged_i = snapshot.i;
                self.score_corner(&snapshot, events);
            } else {
                self.open_bend = Some((snapshot.clone(), !snapshot.choice));
            }
        }
        if snapshot.lantern {
            let mult = self.multiplier();
            self.score += self.bonus * mult;
            events.push(Event::Bank { bonus: self.bonus, mult, x: snapshot.x, z: snapshot.z });
            self.bonus = 0;
            self.lit_z = snapshot.z;
        }
        if snapshot.gate_to > self.gate {
            self.gate = snapshot.gate_to;
            self.speed = Self::speed_for(self.gate);
            events.push(Event::Gate {
                gate: self.gate + 1,
                x: snapshot.x,
                z: snapshot.z,
            });
        }
    }

    /// Scores a turn already found to fit bend `p`: a Perfect near its center,
    /// otherwise the multiplier is lost.
    fn score_corner(&mut self, p: &Platform, events: &mut Vec<Event>) {
        let dist = ((self.flip_x - p.x).powi(2) + (self.flip_z - p.z).powi(2)).sqrt();
        self.flip_valid = false;
        if dist <= PERFECT_DIST {
            self.combo += 1;
            self.max_combo = self.max_combo.max(self.combo);
            self.perfects += 1;
            events.push(Event::Perfect {
                combo: self.combo,
                x: p.x,
                z: p.z,
            });
        } else {
            if dist >= NEAR_DIST {
                events.push(Event::Near { x: p.x, z: p.z });
            }
            self.reset_combo(p, events);
        }
    }

    fn reset_combo(&mut self, p: &Platform, events: &mut Vec<Event>) {
        if self.combo > 0 {
            events.push(Event::Break { x: p.x, z: p.z });
        }
        self.combo = 0;
    }

    fn die(&mut self, events: &mut Vec<Event>, reason: Death) {
        if !self.alive {
            return;
        }
        self.alive = false;
        self.death_reason = reason;
        events.push(Event::Die { reason });
    }

    fn classify(&self) -> Death {
        if self.flip_valid {
            let near = self.nearest_stone(self.flip_x, self.flip_z);
            let fi = (self.flip_z.round() as i32).clamp(0, self.platforms.len() as i32 - 1) as usize;
            let fp = near.unwrap_or((fi, false));
            let (corner, turn_from, z, r) = self.pick_fields(fp.0, fp.1);
            let arrival_ok = approx0(turn_from) || approx(self.arrival_lat(z, r), turn_from);
            if !corner || !arrival_ok {
                let ahead = self.next_corner_index(fp.0);
                if let Some(a) = ahead {
                    if self.platforms[a].z - self.flip_z > 0.45 {
                        return Death::Early;
                    }
                }
            } else if self.flip_z > z + r * 0.40 {
                return Death::Late;
            } else if self.flip_z < z - r * 0.48 {
                return Death::Early;
            }
        }
        if let Some((z, exit)) = self.corner_near(self.pz) {
            if self.lat * exit < 0.0 && self.pz + 0.15 >= z {
                return Death::Late;
            }
        }
        Death::Edge
    }

    fn pick_fields(&self, main: usize, alt: bool) -> (bool, f32, f32, f32) {
        let p = if alt {
            self.platforms[main].alt.as_ref().unwrap()
        } else {
            &self.platforms[main]
        };
        (p.corner, p.turn_from, p.z, p.r)
    }

    fn arrival_lat(&self, z: f32, r: f32) -> f32 {
        if self.flip_valid && (self.flip_z - z).abs() <= r * 0.72 {
            -self.lat
        } else {
            self.lat
        }
    }

    fn counts_as_corner(&self, p: &Platform) -> bool {
        if !p.corner {
            return false;
        }
        if approx0(p.turn_from) {
            return true;
        }
        approx(self.arrival_lat(p.z, p.r), p.turn_from)
    }

    fn corner_near(&self, z: f32) -> Option<(f32, f32)> {
        if self.platforms.is_empty() {
            return None;
        }
        let i = (z.round() as i32).clamp(0, self.platforms.len() as i32 - 1) as usize;
        let mut best_d = 99.0;
        let mut best: Option<(f32, f32)> = None;
        let from = i.saturating_sub(4);
        let to = (i + 5).min(self.platforms.len());
        for j in from..to {
            for alt in [false, true] {
                let Some(p) = self.stone_ref(j, alt) else { continue };
                if !p.corner {
                    continue;
                }
                let d = (p.z - z).abs() + (p.x - self.px).abs() * 0.15;
                if d < best_d {
                    best_d = d;
                    best = Some((p.z, p.exit));
                }
            }
        }
        best
    }

    fn nearest_stone(&self, x: f32, z: f32) -> Option<(usize, bool)> {
        if self.platforms.is_empty() {
            return None;
        }
        let i = (z.round() as i32).clamp(0, self.platforms.len() as i32 - 1) as usize;
        let mut best_d = 99.0;
        let mut best = None;
        let from = i.saturating_sub(4);
        let to = (i + 5).min(self.platforms.len());
        for j in from..to {
            for alt in [false, true] {
                let Some(p) = self.stone_ref(j, alt) else { continue };
                let d = (x - p.x).abs() + (z - p.z).abs();
                if d < best_d {
                    best_d = d;
                    best = Some((j, alt));
                }
            }
        }
        best
    }

    fn next_corner_index(&self, start_i: usize) -> Option<usize> {
        self.platforms.iter().enumerate().skip(start_i).find(|(_, p)| p.corner).map(|(i, _)| i)
    }

    fn next_corner(&self, from_z: f32, steer: bool) -> Option<(f32, f32)> {
        let start = (from_z.floor() as i32).max(0) as usize;
        for i in start..self.platforms.len() {
            let main = &self.platforms[i];
            if steer {
                if let Some(arm) = &main.alt {
                    if arm.corner && arm.z >= from_z - 0.08 {
                        return Some((arm.z, arm.exit));
                    }
                    continue;
                }
            }
            if main.corner && main.z >= from_z - 0.08 {
                if steer && !approx0(main.turn_from) {
                    continue;
                }
                return Some((main.z, main.exit));
            }
        }
        None
    }

    fn riding_steer(&self) -> bool {
        if self.platforms.is_empty() {
            return false;
        }
        let i = (self.pz.round() as i32).clamp(0, self.platforms.len() as i32 - 1) as usize;
        let from = i.saturating_sub(1);
        let to = (i + 4).min(self.platforms.len());
        for j in from..to {
            let main = &self.platforms[j];
            let Some(arm) = &main.alt else { continue };
            let steer_d = (self.px - arm.x).abs() + (self.pz - arm.z).abs();
            let stay_d = (self.px - main.x).abs() + (self.pz - main.z).abs();
            if steer_d + 0.08 < stay_d {
                return true;
            }
        }
        false
    }

    fn support_at(&self, x: f32, z: f32) -> i32 {
        if self.platforms.is_empty() {
            return -1;
        }
        let i = (z.round() as i32).clamp(0, self.platforms.len() as i32 - 1) as usize;
        let from = i.saturating_sub(3);
        let to = (i + 4).min(self.platforms.len());
        for j in from..to {
            if self.on_stone(&self.platforms[j], x, z) {
                return j as i32;
            }
            if let Some(alt) = &self.platforms[j].alt {
                if self.on_stone(alt, x, z) {
                    return j as i32;
                }
            }
        }
        -1
    }

    fn on_stone(&self, p: &Platform, x: f32, z: f32) -> bool {
        (x - p.x).abs() + (z - p.z).abs() <= p.r + SUPPORT_EPS
    }

    fn stone_here(&self, main: usize, x: f32, z: f32) -> Option<StonePick> {
        let mut best: Option<StonePick> = None;
        let mut best_d = 99.0;
        for alt in [false, true] {
            let Some(p) = self.stone_ref(main, alt) else { continue };
            let d = (x - p.x).abs() + (z - p.z).abs();
            if d <= p.r + SUPPORT_EPS + 0.12 && d < best_d {
                best = Some(if alt { StonePick::Alt } else { StonePick::Main });
                best_d = d;
            }
        }
        best
    }

    fn stone_ref(&self, main: usize, alt: bool) -> Option<&Platform> {
        if alt {
            self.platforms.get(main).and_then(|p| p.alt.as_deref())
        } else {
            self.platforms.get(main)
        }
    }

    fn ensure(&mut self, limit_z: f32) {
        if self.tutorial {
            return;
        }
        let mut guard = 0;
        while (self.platforms.is_empty() || self.gz < limit_z) && guard < 80 {
            guard += 1;
            if !self.platforms.is_empty() && self.platforms.len() == self.fork_at as usize {
                if self.fork_fits(self.platforms.len() as i32) {
                    self.place_fork();
                    continue;
                }
                self.fork_at += 1;
            }
            if self.left <= 0 {
                if !self.platforms.is_empty() {
                    self.glat = -self.glat;
                    let prev = self.platforms.len() - 1;
                    if self.platforms[prev].corner {
                        self.platforms[prev].exit = self.glat;
                    }
                }
                self.left = self.roll_leg();
                self.leg_i += 1;
                self.leg_start = self.platforms.len();
            }
            if !self.platforms.is_empty() {
                self.gx += self.glat * SPACING;
                self.gz += SPACING;
            }
            let mut p = Platform::blank(self.platforms.len() as i32);
            p.x = self.gx;
            p.z = self.gz;
            p.lat = self.glat;
            p.exit = self.glat;
            p.corner = self.left == 1;
            p.r = radius_for(p.i);
            if is_lantern(p.i) {
                p.lantern = true;
                p.r = 1.40_f32.min(p.r + 0.24);
            }
            p.gate_to = self.gate_at_stone.get(&p.i).copied().unwrap_or(0);
            let corner_i = p.i;
            let is_corner = p.corner;
            self.platforms.push(p);
            self.left -= 1;
            if is_corner {
                self.maybe_hazard(corner_i);
            }
        }
    }

    fn fork_fits(&self, start: i32) -> bool {
        if start < FORK_FIRST {
            return false;
        }
        // A fork's arms never hold a lantern, and neither does the stone it splits from.
        !(start - 1..start + FORK_LEN).any(is_lantern)
    }

    fn place_fork(&mut self) {
        let decision = self.platforms.len() - 1;
        let mut h = self.platforms[decision].lat;
        if approx0(h) {
            h = self.glat;
        }
        self.platforms[decision].corner = false;
        self.platforms[decision].choice = true;
        self.platforms[decision].exit = -h;
        let x0 = self.platforms[decision].x;
        let z0 = self.platforms[decision].z;
        let stay_steps = [1, 2, 3, 2, 1, 0];
        let steer_steps = [-1, -2, -3, -2, -1, 0];
        let stay_head = [h, h, h, -h, -h, -h];
        let steer_head = [-h, -h, -h, h, h];
        let gem_on_steer = self.rng.f32() < 0.5;
        let color = self.rng.range_i(0, GEM_KINDS as i32 - 1);
        let start = self.platforms.len() as i32;
        for n in 0..FORK_LEN as usize {
            let mut p = Platform::blank(self.platforms.len() as i32);
            p.x = x0 + stay_steps[n] as f32 * h;
            p.z = z0 + (n as f32 + 1.0);
            p.lat = stay_head[n];
            p.exit = stay_head[n];
            p.r = radius_for(p.i);
            if n == 2 {
                p.corner = true;
                p.exit = -h;
            } else if n == FORK_LEN as usize - 1 {
                p.corner = true;
                p.exit = h;
                p.turn_from = -h;
            }
            if n == 2 && !gem_on_steer {
                p.gem_color = color;
            }
            p.gate_to = self.gate_at_stone.get(&p.i).copied().unwrap_or(0);
            self.platforms.push(p);
            let placed = self.platforms.len() - 1;
            self.gx = self.platforms[placed].x;
            self.gz = self.platforms[placed].z;
            if n >= FORK_LEN as usize - 1 {
                continue;
            }
            let mut arm = Platform::blank(self.platforms[placed].i);
            arm.x = x0 + steer_steps[n] as f32 * h;
            arm.z = self.platforms[placed].z;
            arm.lat = steer_head[n];
            arm.exit = steer_head[n];
            arm.r = self.platforms[placed].r;
            if n == 2 {
                arm.corner = true;
                arm.exit = h;
                if gem_on_steer {
                    arm.gem_color = color;
                }
            }
            self.platforms[placed].alt = Some(Box::new(arm));
        }
        self.glat = h;
        self.left = self.roll_leg();
        self.leg_i += 1;
        self.leg_start = self.platforms.len();
        self.fork_at = start + FORK_GAP;
    }

    fn gate_of_stone(&self, i: i32) -> i32 {
        let mut g = 0;
        while g < 80 && Self::gate_stone(g + 1) <= i {
            g += 1;
        }
        g
    }

    fn hazard_chance(g: i32) -> f32 {
        (0.10 + g as f32 * 0.08).clamp(0.0, 0.60)
    }

    fn maybe_hazard(&mut self, corner_i: i32) {
        let straights = corner_i - self.leg_start as i32;
        if straights < 3 {
            return;
        }
        let mut windows = Vec::new();
        for s in 0..(straights - 2) {
            let a = self.leg_start as i32 + s;
            if self.window_ok(a) {
                windows.push(a);
            }
        }
        if windows.is_empty() {
            return;
        }
        let g = self.gate_of_stone(windows[0] + 1);
        if self.rng.f32() > Self::hazard_chance(g) {
            return;
        }
        let a = windows[self.rng.range_i(0, windows.len() as i32 - 1) as usize];
        if self.rng.f32() < 0.5 {
            self.platforms[(a + 1) as usize].bomb = true;
            return;
        }
        let id = self.line_serial;
        self.line_serial += 1;
        for k in 0..3 {
            let stone = &mut self.platforms[(a + k) as usize];
            stone.line_id = id;
            stone.line_at = k;
        }
    }

    fn window_ok(&self, a: i32) -> bool {
        if self.blocked(a) || self.blocked(a + 1) || self.blocked(a + 2) {
            return false;
        }
        let s0 = &self.platforms[a as usize];
        let s1 = &self.platforms[(a + 1) as usize];
        let s2 = &self.platforms[(a + 2) as usize];
        approx(s0.lat, s1.lat) && approx(s1.lat, s2.lat)
    }

    fn blocked(&self, i: i32) -> bool {
        if i < 0 || i as usize >= self.platforms.len() {
            return true;
        }
        let p = &self.platforms[i as usize];
        if p.corner || p.choice || p.lantern || p.bomb || p.line_id != 0 {
            return true;
        }
        if p.gem_color >= 0 || p.alt.is_some() {
            return true;
        }
        if p.gate_to > 0 || self.gate_at_stone.contains_key(&i) {
            return true;
        }
        if !approx0(p.turn_from) {
            return true;
        }
        if i == self.fork_at - 1 {
            return true;
        }
        if i >= self.fork_at && i < self.fork_at + FORK_LEN {
            return true;
        }
        false
    }

    fn bomb_window(&self) -> Option<i32> {
        if self.platforms.is_empty() {
            return None;
        }
        let i0 = (self.pz.floor() as i32 - 1).max(0) as usize;
        let i1 = (i0 + 6).min(self.platforms.len());
        for j in i0..i1 {
            let p = &self.platforms[j];
            if !p.bomb || p.i <= 0 {
                continue;
            }
            if self.pz >= p.z - 0.02 {
                continue;
            }
            let takeoff = &self.platforms[(p.i - 1) as usize];
            if self.on_stone(takeoff, self.px, self.pz) {
                return Some(p.i);
            }
        }
        None
    }

    fn line_window(&self) -> Option<i32> {
        if self.line_hold != 0 || self.platforms.is_empty() {
            return None;
        }
        let i0 = (self.pz.floor() as i32 - 1).max(0) as usize;
        let i1 = (i0 + 5).min(self.platforms.len());
        for j in i0..i1 {
            let p = &self.platforms[j];
            if p.line_id == 0 || p.line_at != 0 {
                continue;
            }
            if self.next_index > p.i + 1 {
                continue;
            }
            if self.on_stone(p, self.px, self.pz) {
                return Some(p.i);
            }
        }
        None
    }

    fn try_hop(&mut self) -> bool {
        let Some(bomb_i) = self.bomb_window() else { return false };
        if bomb_i + 1 >= self.platforms.len() as i32 {
            return false;
        }
        self.hopping = true;
        self.hop_bomb_i = bomb_i;
        self.hop_from_z = self.pz;
        self.hop_to_z = self.platforms[(bomb_i + 1) as usize].z;
        true
    }

    fn try_line(&mut self) -> bool {
        let Some(start) = self.line_window() else { return false };
        if start + 2 >= self.platforms.len() as i32 {
            return false;
        }
        self.line_hold = self.platforms[start as usize].line_id;
        self.line_end_z = self.platforms[(start + 2) as usize].z;
        true
    }

    fn roll_leg(&mut self) -> i32 {
        const SCRIPTED: [i32; 3] = [3, 3, 2];
        if (self.leg_i as usize) < SCRIPTED.len() {
            self.recent_short = 0;
            return SCRIPTED[self.leg_i as usize];
        }
        let count = self.platforms.len();
        let (opts, weights): (&[i32], &[i32]) = if count < 18 {
            (&[2, 3, 4, 5], &[1, 4, 4, 2])
        } else if count < 48 {
            (&[1, 2, 3, 4, 5], &[2, 4, 4, 3, 1])
        } else {
            (&[1, 2, 3, 4], &[4, 4, 3, 2])
        };
        let mut n = pick(&mut self.rng, opts, weights);
        if n <= 1 && self.recent_short >= 2 {
            n = 2;
        }
        self.recent_short = if n <= 1 { self.recent_short + 1 } else { 0 };
        n
    }
}

#[derive(Clone, Copy)]
enum StonePick {
    Main,
    Alt,
}

fn is_lantern(i: i32) -> bool {
    i > 0 && i % BAR == 0
}

fn radius_for(idx: i32) -> f32 {
    let t = (idx as f32 / 90.0).clamp(0.0, 1.0);
    1.14 + (1.045 - 1.14) * t
}

fn approx0(v: f32) -> bool {
    v.abs() < 1.0e-4
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0e-4
}

fn pick(rng: &mut Rng, opts: &[i32], weights: &[i32]) -> i32 {
    let total: i32 = weights.iter().sum();
    let r = rng.range_i(1, total);
    let mut acc = 0;
    for (i, opt) in opts.iter().enumerate() {
        acc += weights[i];
        if r <= acc {
            return *opt;
        }
    }
    *opts.last().unwrap_or(&2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_for(drill: &str, seconds: f32, bot: bool) -> Run {
        let mut run = Run::new(1, drill);
        let steps = (seconds / (1.0 / 60.0)) as i32;
        for _ in 0..steps {
            if bot && run.alive {
                run.bot_tick(1.0 / 60.0);
            }
            if run.alive {
                let _ = run.step(1.0 / 60.0);
            }
        }
        run
    }

    #[test]
    fn turn_drill_perfect_passes() {
        let run = run_for("turn", 8.0, true);
        assert!(run.drill_passed(), "alive={} reason={:?} idx={}", run.alive, run.death_reason, run.next_index);
        assert!(run.perfects >= 1);
    }

    #[test]
    fn missing_the_bend_falls() {
        let run = run_for("turn", 6.0, false);
        assert!(!run.alive);
    }

    #[test]
    fn bomb_drill_hops() {
        let run = run_for("bomb", 8.0, true);
        assert!(run.drill_passed(), "alive={} reason={:?}", run.alive, run.death_reason);
    }

    #[test]
    fn line_drill_holds() {
        let run = run_for("line", 8.0, true);
        assert!(run.drill_passed(), "alive={} reason={:?} hold={}", run.alive, run.death_reason, run.line_hold);
    }

    #[test]
    fn early_release_breaks_the_line() {
        let mut run = Run::new(1, "line");
        // Reach the chevron, press, then release immediately.
        for _ in 0..400 {
            if !run.alive {
                break;
            }
            if run.line_hold == 0 {
                if run.line_window().is_some() {
                    run.set_holding(true);
                    assert_eq!(run.press(), Action::Line);
                    run.set_holding(false);
                }
            }
            let _ = run.step(1.0 / 60.0);
        }
        assert!(!run.alive);
        assert_eq!(run.death_reason, Death::Line);
    }

    #[test]
    fn a_generated_run_survives_under_the_bot() {
        let run = run_for("", 20.0, true);
        assert!(run.alive, "died {:?} at z {}", run.death_reason, run.pz);
        assert!(run.perfects > 3, "perfects {}", run.perfects);
        assert!(run.score > 10);
    }

    #[test]
    fn a_lantern_stands_on_every_bar_line_and_every_gate() {
        let mut run = Run::new(7, "");
        run.ensure(400.0);
        for p in &run.platforms {
            assert_eq!(p.lantern, p.i > 0 && p.i % BAR == 0, "stone {}", p.i);
            if p.gate_to > 0 {
                assert!(p.lantern, "gate stone {} has no lantern", p.i);
            }
        }
    }

    #[test]
    fn the_multiplier_starts_at_zero() {
        let run = Run::new(1, "");
        assert_eq!(run.multiplier(), 0);
    }

    #[test]
    fn a_lantern_banks_the_bonus_times_the_multiplier() {
        let mut run = Run::new(3, "");
        let mut banks = 0;
        for _ in 0..(40 * 60) {
            run.bot_tick(1.0 / 60.0);
            let score_before = run.score;
            let bonus_before = run.bonus;
            let events = run.step(1.0 / 60.0);
            let stones = events.iter().filter(|e| matches!(e, Event::Land { .. })).count() as i32;
            let sets = events.iter().filter(|e| matches!(e, Event::Gem { set: true, .. })).count() as i32;
            for event in &events {
                if let Event::Bank { bonus, mult, .. } = event {
                    assert!(*bonus >= bonus_before);
                    assert_eq!(run.score - score_before, stones + sets * SET_SCORE + bonus * mult);
                    assert_eq!(run.bonus, 0);
                    banks += 1;
                }
            }
            assert!(run.alive, "the bot died: {:?}", run.death_reason);
        }
        assert!(banks >= 4, "banks {banks}");
        assert!(run.score > 0);
    }

    #[test]
    fn each_stone_scores_one_straight_away() {
        let mut run = Run::new(3, "");
        let mut stones = 0;
        for _ in 0..(5 * 60) {
            run.bot_tick(1.0 / 60.0);
            stones += run.step(1.0 / 60.0).iter().filter(|e| matches!(e, Event::Land { .. })).count() as i32;
        }
        assert!(stones > 5);
        assert_eq!(run.score, stones, "no lantern yet, so only the stones count");
    }

    #[test]
    fn falling_loses_the_bonus_but_keeps_the_stones() {
        let run = run_for("", 10.0, false);
        assert!(!run.alive);
        assert!(run.bonus > 0);
        assert_eq!(run.score, run.bonus, "the stones crossed are scored; the same stones were in the bonus");
    }

    /// Runs the turn drill to `at` stones from the bend's center, turns, and
    /// returns what happened over the next second.
    fn turn_at(at: f32) -> (Run, Vec<Event>) {
        let mut run = Run::new(1, "turn");
        let bend = run.platforms[run.drill_mark as usize].z;
        while run.alive && run.pz < bend + at {
            let _ = run.step(0.002);
        }
        run.flip();
        let mut events = Vec::new();
        for _ in 0..60 {
            events.extend(run.step(1.0 / 60.0));
        }
        (run, events)
    }

    #[test]
    fn a_turn_just_after_the_center_is_a_perfect() {
        let (run, events) = turn_at(0.15);
        assert!(run.alive, "{:?}", run.death_reason);
        assert!(events.iter().any(|e| matches!(e, Event::Perfect { .. })), "{events:?}");
    }

    #[test]
    fn a_turn_just_before_the_center_is_a_perfect() {
        let (run, events) = turn_at(-0.15);
        assert!(run.alive, "{:?}", run.death_reason);
        assert!(events.iter().any(|e| matches!(e, Event::Perfect { .. })), "{events:?}");
    }

    #[test]
    fn a_turn_is_judged_the_moment_it_happens() {
        let mut run = Run::new(1, "turn");
        let bend = run.platforms[run.drill_mark as usize].z;
        while run.pz < bend - 0.1 {
            let _ = run.step(0.002);
        }
        run.flip();
        // The very next step hands on the judgement, before the center.
        let events = run.step(0.001);
        assert!(run.pz < bend);
        assert!(events.iter().any(|e| matches!(e, Event::Perfect { .. })), "{events:?}");
    }

    #[test]
    fn passing_the_center_is_not_yet_a_miss() {
        let mut run = Run::new(1, "turn");
        run.combo = 3;
        let bend = run.platforms[run.drill_mark as usize].z;
        let mut events = Vec::new();
        while run.pz < bend + 0.1 {
            events.extend(run.step(0.002));
        }
        assert!(!events.iter().any(|e| matches!(e, Event::Break { .. })), "judged too soon: {events:?}");
        assert_eq!(run.combo, 3);
    }

    /// Plays `ticks` ticks with the bot, handing time over in frames of
    /// `frame` seconds the way the game does, and reports where the run is.
    fn play_in_frames(frame: f32, ticks: i32) -> (i32, i32, f32, f32) {
        let mut run = Run::new(9, "");
        let (mut bank, mut done) = (0.0f32, 0);
        while done < ticks {
            bank += frame;
            while bank >= TICK && done < ticks {
                run.bot_tick(TICK);
                let _ = run.step(TICK);
                bank -= TICK;
                done += 1;
            }
        }
        (run.score, run.perfects, run.px, run.pz)
    }

    #[test]
    fn a_run_plays_the_same_at_any_frame_rate() {
        let ticks = 12 * 250;
        let at_60 = play_in_frames(1.0 / 60.0, ticks);
        assert_eq!(at_60, play_in_frames(1.0 / 120.0, ticks));
        assert_eq!(at_60, play_in_frames(1.0 / 27.0, ticks));
        assert!(at_60.0 > 20, "the bot should be well into the run: {at_60:?}");
    }

    #[test]
    fn deaths_read_with_the_game_names() {
        assert_eq!(Death::Bomb.copy(), "Into the Rift");
        assert_eq!(Death::Line.copy(), "Tether broke");
    }
}
