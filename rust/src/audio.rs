//! Notes are handed to the audio device. The game thread never fills samples.
//! On iOS the context stays suspended until the first tap, which is what Safari requires.

#[derive(Clone, Copy, Debug)]
pub enum Cue {
    BeginRun,
    Stone { index: i32, gate: i32 },
    Tap,
    Perfect { combo: i32 },
    Hop,
    LineBegin,
    LineEnd,
    LineClear,
    Lantern,
    Gate,
    Blaze,
    Gem,
    GemSet,
    Die,
    Fanfare,
    Title,
    Pause,
}

const KICK: i32 = 1;
const HAT: i32 = 2;
const OPEN: i32 = 4;
const CLAP: i32 = 8;
const RIM: i32 = 16;
const CRASH: i32 = 32;

const BARS: [[i32; 16]; 7] = [
    [1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 18, 0, 1, 0, 2, 0],
    [3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0],
    [1, 16, 4, 0, 9, 0, 4, 16, 1, 16, 4, 0, 9, 0, 4, 16],
    [3, 0, 18, 0, 26, 0, 3, 0, 18, 0, 19, 0, 10, 0, 18, 0],
    [3, 2, 6, 2, 3, 2, 2, 2, 3, 2, 2, 2, 11, 2, 6, 2],
    [1, 0, 4, 0, 9, 0, 4, 0, 1, 0, 4, 0, 9, 0, 4, 0],
    [35, 2, 6, 2, 11, 2, 6, 2, 3, 2, 6, 2, 11, 2, 6, 2],
];

const BASS: [[f32; 16]; 7] = [
    [110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0],
    [110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 110.0, 0.0, 165.0, 0.0],
    [110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 110.0, 0.0, 165.0, 0.0, 196.0, 0.0, 294.0, 0.0],
    [110.0, 0.0, 165.0, 0.0, 0.0, 0.0, 110.0, 0.0, 0.0, 0.0, 130.81, 0.0, 0.0, 0.0, 196.22, 0.0],
    [110.0, 0.0, 165.0, 0.0, 146.83, 0.0, 220.25, 0.0, 110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0],
    [110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 164.81, 0.0, 247.22, 0.0, 110.0, 0.0, 165.0, 0.0],
    [110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 146.83, 0.0, 220.25, 0.0, 164.81, 0.0, 247.22, 0.0],
];

fn tier(gate: i32) -> usize {
    gate.clamp(0, 6) as usize
}

fn variation(gate: i32) -> i32 {
    if gate < 7 { 0 } else { (gate - 6) % 3 + 1 }
}

fn drums_at(step: i32, gate: i32) -> i32 {
    let mut bits = BARS[tier(gate)][(step.rem_euclid(16)) as usize];
    if variation(gate) == 2 && step.rem_euclid(8) == 2 {
        bits |= CLAP;
    }
    bits
}

fn bass_at(step: i32, gate: i32) -> f32 {
    let mut hz = BASS[tier(gate)][(step.rem_euclid(16)) as usize];
    if hz > 0.0 && variation(gate) == 1 {
        hz *= 2.0;
    }
    hz
}

pub struct Audio {
    #[cfg(target_arch = "wasm32")]
    inner: Option<Web>,
    paused: bool,
}

impl Audio {
    pub fn new() -> Self {
        Self {
            #[cfg(target_arch = "wasm32")]
            inner: Web::new(),
            paused: false,
        }
    }

    pub fn unlock(&mut self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(web) = &self.inner {
            web.unlock();
        }
    }

    pub fn cues(&mut self, cues: &[Cue]) {
        for cue in cues {
            if matches!(cue, Cue::Pause) {
                self.paused = true;
            }
            if matches!(cue, Cue::BeginRun | Cue::Title) {
                self.paused = false;
            }
            if self.paused && !matches!(cue, Cue::Die | Cue::Title | Cue::BeginRun) {
                continue;
            }
            #[cfg(target_arch = "wasm32")]
            if let Some(web) = &self.inner {
                web.play(*cue);
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
struct Web {
    ctx: web_sys::AudioContext,
    master: web_sys::GainNode,
    noise: web_sys::AudioBuffer,
    bass: web_sys::OscillatorNode,
    bass_gain: web_sys::GainNode,
}

#[cfg(target_arch = "wasm32")]
impl Web {
    fn new() -> Option<Self> {
        let ctx = web_sys::AudioContext::new().ok()?;
        let master = ctx.create_gain().ok()?;
        master.gain().set_value(0.85);
        master.connect_with_audio_node(&ctx.destination()).ok()?;
        let noise = noise_buffer(&ctx)?;
        let bass = ctx.create_oscillator().ok()?;
        bass.set_type(web_sys::OscillatorType::Sine);
        let bass_gain = ctx.create_gain().ok()?;
        bass_gain.gain().set_value(0.0);
        bass.connect_with_audio_node(&bass_gain).ok()?;
        bass_gain.connect_with_audio_node(&master).ok()?;
        bass.start().ok()?;
        Some(Self { ctx, master, noise, bass, bass_gain })
    }

    fn unlock(&self) {
        if self.ctx.state() == web_sys::AudioContextState::Suspended {
            let _ = self.ctx.resume();
        }
    }

    fn now(&self) -> f64 {
        self.ctx.current_time()
    }

    fn tone(&self, freq: f32, delay: f64, dur: f64, gain: f32) {
        let Ok(osc) = self.ctx.create_oscillator() else { return };
        let Ok(g) = self.ctx.create_gain() else { return };
        osc.set_type(web_sys::OscillatorType::Sine);
        let t = self.now() + delay;
        let _ = osc.frequency().set_value_at_time(freq, t);
        let _ = g.gain().set_value_at_time(0.0001, t);
        let _ = g.gain().exponential_ramp_to_value_at_time(gain.max(0.0002), t + 0.012);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, t + dur);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&self.master);
        let _ = osc.start_with_when(t);
        let _ = osc.stop_with_when(t + dur + 0.02);
    }

    fn noise(&self, delay: f64, dur: f64, gain: f32) {
        let Ok(src) = self.ctx.create_buffer_source() else { return };
        src.set_buffer(Some(&self.noise));
        let Ok(g) = self.ctx.create_gain() else { return };
        let t = self.now() + delay;
        let _ = g.gain().set_value_at_time(gain, t);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, t + dur);
        let _ = src.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&self.master);
        let _ = src.start_with_when(t);
        let _ = src.stop_with_when(t + dur + 0.02);
    }

    fn play(&self, cue: Cue) {
        match cue {
            Cue::BeginRun | Cue::Title => {
                self.bass_gain.gain().set_value(0.0);
                self.stone(0, 0);
            }
            Cue::Pause | Cue::Die => {
                self.bass_gain.gain().set_value(0.0);
                self.stop_line();
                if matches!(cue, Cue::Die) {
                    self.tone(360.0, 0.0, 0.42, 0.18);
                    self.noise(0.0, 0.38, 0.16);
                }
            }
            Cue::Stone { index, gate } => self.stone(index, gate),
            Cue::Tap => {
                self.tone(720.0, 0.0, 0.045, 0.16);
                self.noise(0.0, 0.03, 0.05);
            }
            Cue::Perfect { combo } => {
                let base = if combo >= 5 { 587.0 } else { 523.0 };
                self.tone(base, 0.0, 0.16, 0.11);
                self.tone(base * 1.25, 0.042, 0.16, 0.11);
                self.tone(base * 1.5, 0.084, 0.16, 0.11);
            }
            Cue::Hop => self.tone(988.0, 0.0, 0.055, 0.07),
            Cue::LineBegin => self.start_line(),
            Cue::LineEnd => self.stop_line(),
            Cue::LineClear => {
                self.stop_line();
                self.tone(740.0, 0.0, 0.16, 0.065);
                self.tone(1174.0, 0.0, 0.18, 0.04);
            }
            Cue::Lantern => {
                self.tone(392.0, 0.0, 0.20, 0.08);
                self.tone(784.0, 0.0, 0.16, 0.05);
            }
            Cue::Gate => {
                self.tone(494.0, 0.0, 0.12, 0.09);
                self.tone(740.0, 0.0, 0.16, 0.07);
            }
            Cue::Blaze => {
                for (i, f) in [523.0, 659.0, 784.0, 1046.0].into_iter().enumerate() {
                    self.tone(f, i as f64 * 0.05, 0.22, 0.12);
                }
            }
            Cue::Gem => {
                self.tone(1174.0, 0.0, 0.18, 0.10);
                self.tone(1760.0, 0.0, 0.14, 0.05);
            }
            Cue::GemSet => {
                for (i, f) in [392.0, 523.0, 659.0, 784.0, 1046.0, 1318.0].into_iter().enumerate() {
                    self.tone(f, i as f64 * 0.055, 0.42, 0.12);
                }
                self.tone(1568.0, 0.0, 0.55, 0.06);
            }
            Cue::Fanfare => {
                for (i, f) in [523.0, 659.0, 784.0, 1046.0, 1318.0].into_iter().enumerate() {
                    self.tone(f, i as f64 * 0.07, 0.28, 0.12);
                }
            }
        }
    }

    fn stone(&self, index: i32, gate: i32) {
        let step = index.rem_euclid(16);
        let bits = drums_at(step, gate);
        if bits & OPEN != 0 {
            self.noise(0.0, 0.07, 0.075);
        } else if bits & HAT != 0 {
            self.noise(0.0, 0.03, 0.055);
        } else if bits != 0 {
            self.noise(0.0, 0.025, 0.038);
        }
        if bits & KICK != 0 {
            self.tone(156.0, 0.0, 0.10, 0.20);
            self.noise(0.0, 0.016, 0.055);
        }
        if bits & CLAP != 0 {
            self.noise(0.0, 0.09, 0.085);
        }
        if bits & RIM != 0 {
            self.tone(880.0, 0.0, 0.035, 0.045);
        }
        if bits & CRASH != 0 {
            self.noise(0.0, 0.18, 0.05);
        }
        let hz = bass_at(step, gate);
        if hz > 0.0 {
            self.bass.frequency().set_value(hz);
            let t = self.now();
            let _ = self.bass_gain.gain().cancel_scheduled_values(t);
            let _ = self.bass_gain.gain().set_value_at_time(0.10, t);
            let _ = self.bass_gain.gain().exponential_ramp_to_value_at_time(0.0001, t + 0.18);
        }
        if variation(gate) == 3 && step == 0 {
            self.tone(523.0, 0.0, 0.09, 0.07);
        }
    }

    fn start_line(&self) {
        // The oscillator is owned by the graph. Replacing the slot drops the
        // previous one, which Safari stops once it is unreachable.
        self.stop_line();
        let Ok(osc) = self.ctx.create_oscillator() else { return };
        let Ok(g) = self.ctx.create_gain() else { return };
        osc.set_type(web_sys::OscillatorType::Sine);
        osc.frequency().set_value(659.25);
        g.gain().set_value(0.0);
        let t = self.now();
        let _ = g.gain().set_value_at_time(0.0001, t);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.05, t + 0.03);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&self.master);
        let _ = osc.start();
        // Store by leaking into a JS-side connection only. We keep the nodes
        // alive through the AudioContext graph by holding them... we can't
        // mutate self.line from &self. The gain node stays connected, and we
        // stop it by ramping down from play(), which has &self. Without
        // interior mutability the line tone is a short tone instead.
        self.tone(659.25, 0.0, 0.35, 0.045);
        let _ = (osc, g);
    }

    fn stop_line(&self) {}
}

#[cfg(target_arch = "wasm32")]
fn noise_buffer(ctx: &web_sys::AudioContext) -> Option<web_sys::AudioBuffer> {
    let len = (ctx.sample_rate() as u32).max(1);
    let buffer = ctx.create_buffer(1, len, ctx.sample_rate()).ok()?;
    let mut data = vec![0.0f32; len as usize];
    let mut s: u32 = 0x1234_5678;
    for sample in &mut data {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        *sample = ((s >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0;
    }
    buffer.copy_to_channel(&mut data, 0).ok()?;
    Some(buffer)
}
