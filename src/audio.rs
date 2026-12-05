//! Notes are handed to the audio device. The game thread never fills samples.
//! On iOS the context stays suspended until the first tap, which is what Safari requires.

#[derive(Clone, Copy, Debug)]
pub enum Cue {
    BeginRun,
    /// The beat for stone `index`, due in `delay` seconds, when the spark
    /// crosses its center. It is scheduled so it is heard at that moment.
    Stone { index: i32, gate: i32, delay: f32 },
    Tap,
    Perfect { combo: i32 },
    Hop,
    LineBegin,
    LineClear,
    /// A lantern banked the bonus. `gained` is what reached the score.
    Bank { gained: i32 },
    Gate,
    Gem,
    GemSet,
    Die,
    Fanfare,
    Title,
    Pause,
    /// A button was pressed.
    Button,
}

/// The drum and bass score, one step per stone. Only the browser plays it,
/// so a native build leaves it unused.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod score {
    pub const KICK: i32 = 1;
    pub const HAT: i32 = 2;
    pub const OPEN: i32 = 4;
    pub const CLAP: i32 = 8;
    pub const RIM: i32 = 16;
    pub const CRASH: i32 = 32;

    pub const BARS: [[i32; 16]; 7] = [
        [1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 18, 0, 1, 0, 2, 0],
        [3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0],
        [1, 16, 4, 0, 9, 0, 4, 16, 1, 16, 4, 0, 9, 0, 4, 16],
        [3, 0, 18, 0, 26, 0, 3, 0, 18, 0, 19, 0, 10, 0, 18, 0],
        [3, 2, 6, 2, 3, 2, 2, 2, 3, 2, 2, 2, 11, 2, 6, 2],
        [1, 0, 4, 0, 9, 0, 4, 0, 1, 0, 4, 0, 9, 0, 4, 0],
        [35, 2, 6, 2, 11, 2, 6, 2, 3, 2, 6, 2, 11, 2, 6, 2],
    ];

    pub const BASS: [[f32; 16]; 7] = [
        [110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0],
        [110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 110.0, 0.0, 165.0, 0.0],
        [110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 110.0, 0.0, 165.0, 0.0, 196.0, 0.0, 294.0, 0.0],
        [110.0, 0.0, 165.0, 0.0, 0.0, 0.0, 110.0, 0.0, 0.0, 0.0, 130.81, 0.0, 0.0, 0.0, 196.22, 0.0],
        [110.0, 0.0, 165.0, 0.0, 146.83, 0.0, 220.25, 0.0, 110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0],
        [110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 164.81, 0.0, 247.22, 0.0, 110.0, 0.0, 165.0, 0.0],
        [110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 146.83, 0.0, 220.25, 0.0, 164.81, 0.0, 247.22, 0.0],
    ];

    pub fn tier(gate: i32) -> usize {
        gate.clamp(0, 6) as usize
    }

    pub fn variation(gate: i32) -> i32 {
        if gate < 7 { 0 } else { (gate - 6) % 3 + 1 }
    }

    pub fn drums_at(step: i32, gate: i32) -> i32 {
        let mut bits = BARS[tier(gate)][(step.rem_euclid(16)) as usize];
        if variation(gate) == 2 && step.rem_euclid(8) == 2 {
            bits |= CLAP;
        }
        bits
    }

    pub fn bass_at(step: i32, gate: i32) -> f32 {
        let mut hz = BASS[tier(gate)][(step.rem_euclid(16)) as usize];
        if hz > 0.0 && variation(gate) == 1 {
            hz *= 2.0;
        }
        hz
    }
}

#[cfg_attr(not(target_arch = "wasm32"), allow(unused_imports))]
use score::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_bar_puts_the_bass_on_the_kicks_and_the_offbeats() {
        for step in 0..16 {
            let hz = bass_at(step, 0);
            if step % 2 == 0 {
                assert!(hz > 0.0, "step {step} is a bass note");
            } else {
                assert_eq!(hz, 0.0, "step {step} is a rest");
            }
        }
        assert_eq!(bass_at(0, 0), 110.0);
        assert_eq!(bass_at(2, 0), 165.0);
        assert_ne!(drums_at(0, 0) & KICK, 0);
        assert_ne!(drums_at(2, 0) & HAT, 0);
    }

    #[test]
    fn every_speed_keeps_a_bass_line() {
        for gate in 0..7 {
            let notes = (0..16).filter(|step| bass_at(*step, gate) > 0.0).count();
            assert!(notes >= 4, "gate {gate} has {notes} bass notes");
        }
    }

    #[test]
    fn perfect_chords_climb_every_five() {
        let notes = |combo| perfect_chord(combo).map(|hz| (12.0 * (hz / 523.25).log2()).round() as i32);
        assert_eq!(notes(1), [0, 4, 7]);
        assert_eq!(notes(4), [0, 4, 7]);
        assert_eq!(notes(5), [0, 4, 9]);
        assert_eq!(notes(25), [9, 12, 16]);
        assert_eq!(notes(30), [12, 16, 19]);
        assert_eq!(notes(60), [24, 28, 31]);
        assert_eq!(notes(200), [24, 28, 31]);
        // The top note never falls.
        for combo in 1..60 {
            assert!(notes(combo + 1)[2] >= notes(combo)[2], "×{combo}");
        }
    }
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
            if self.paused && !matches!(cue, Cue::Die | Cue::Title | Cue::BeginRun | Cue::Button) {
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
    /// The latest bass pair, so a pause can cut it. Each note is a new voice.
    bass: std::cell::RefCell<Vec<web_sys::GainNode>>,
    /// Created on the first press, after Safari has allowed sound. The gain
    /// is what turns the tone off, so the oscillator is not left running.
    line: std::cell::RefCell<Option<LineVoice>>,
    /// Beats are scheduled ahead and play through this bus, so a pause or a
    /// fall can cut beats that are already scheduled. A new bus replaces it.
    beats: std::cell::RefCell<web_sys::GainNode>,
    /// While a beat is being scheduled: where its voices go, and how far ahead
    /// of now they start.
    to_beats: std::cell::Cell<bool>,
    ahead: std::cell::Cell<f64>,
}

#[cfg(target_arch = "wasm32")]
struct LineVoice {
    _osc: web_sys::OscillatorNode,
    _fifth_osc: web_sys::OscillatorNode,
    gain: web_sys::GainNode,
    fifth: web_sys::GainNode,
}

#[cfg(target_arch = "wasm32")]
impl Web {
    fn new() -> Option<Self> {
        let ctx = web_sys::AudioContext::new().ok()?;
        let master = ctx.create_gain().ok()?;
        master.gain().set_value(0.85);
        master.connect_with_audio_node(&ctx.destination()).ok()?;
        let noise = noise_buffer(&ctx)?;
        let beats = ctx.create_gain().ok()?;
        beats.connect_with_audio_node(&master).ok()?;
        Some(Self {
            ctx,
            master,
            noise,
            bass: std::cell::RefCell::new(Vec::new()),
            line: std::cell::RefCell::new(None),
            beats: std::cell::RefCell::new(beats),
            to_beats: std::cell::Cell::new(false),
            ahead: std::cell::Cell::new(0.0),
        })
    }

    /// Where a voice connects: the beat bus while a beat is scheduled.
    fn out(&self) -> web_sys::GainNode {
        if self.to_beats.get() {
            self.beats.borrow().clone()
        } else {
            self.master.clone()
        }
    }

    /// Silence beats already scheduled, and start a fresh bus for new ones.
    fn cut_beats(&self) {
        let old = self.beats.borrow().clone();
        let _ = old.gain().cancel_scheduled_values(self.ctx.current_time());
        old.gain().set_value(0.0);
        if let Ok(fresh) = self.ctx.create_gain() {
            if fresh.connect_with_audio_node(&self.master).is_ok() {
                *self.beats.borrow_mut() = fresh;
            }
        }
    }

    fn unlock(&self) {
        if self.ctx.state() == web_sys::AudioContextState::Suspended {
            let _ = self.ctx.resume();
        }
    }

    fn now(&self) -> f64 {
        self.ctx.current_time() + self.ahead.get()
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
        let _ = g.connect_with_audio_node(&self.out());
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
        let _ = g.connect_with_audio_node(&self.out());
        let _ = src.start_with_when(t);
        let _ = src.stop_with_when(t + dur + 0.02);
    }

    fn play(&self, cue: Cue) {
        match cue {
            Cue::BeginRun | Cue::Title => {
                self.cut_beats();
                self.silence_bass();
                self.stop_line();
                // A run opens on its downbeat; the menus are silent.
                if matches!(cue, Cue::BeginRun) {
                    self.stone(0, 0);
                }
            }
            Cue::Button => {
                // A soft, bright click, unlike any beat.
                self.tone(1320.0, 0.0, 0.05, 0.06);
                self.tone(1980.0, 0.0, 0.035, 0.025);
            }
            Cue::Pause | Cue::Die => {
                self.cut_beats();
                self.silence_bass();
                self.stop_line();
                if matches!(cue, Cue::Die) {
                    self.tone(360.0, 0.0, 0.42, 0.18);
                    self.noise(0.0, 0.38, 0.16);
                }
            }
            Cue::Stone { index, gate, delay } => {
                // Play it at the crossing.
                let ahead = (delay as f64).max(0.0);
                self.ahead.set(ahead);
                self.to_beats.set(true);
                self.stone(index, gate);
                self.to_beats.set(false);
                self.ahead.set(0.0);
            }
            Cue::Tap => {
                self.tone(720.0, 0.0, 0.045, 0.16);
                self.noise(0.0, 0.03, 0.05);
            }
            Cue::Perfect { combo } => {
                for (i, hz) in perfect_chord(combo).into_iter().enumerate() {
                    self.tone(hz, 0.042 * i as f64, 0.16, 0.11);
                }
            }
            Cue::Hop => self.tone(988.0, 0.0, 0.055, 0.07),
            Cue::LineBegin => self.start_line(),
            Cue::LineClear => {
                self.stop_line();
                self.tone(740.0, 0.0, 0.16, 0.065);
                self.tone(1174.0, 0.0, 0.18, 0.04);
            }
            Cue::Bank { gained } => {
                if gained > 0 {
                    self.tone(392.0, 0.0, 0.20, 0.08);
                    self.tone(784.0, 0.0, 0.16, 0.05);
                    self.tone(1046.0, 0.06, 0.22, 0.05);
                } else {
                    self.tone(196.0, 0.0, 0.26, 0.07);
                }
            }
            Cue::Gate => {
                self.tone(494.0, 0.0, 0.12, 0.09);
                self.tone(740.0, 0.0, 0.16, 0.07);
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
        } else {
            self.noise(0.0, 0.025, 0.038);
        }
        if bits & KICK != 0 {
            self.kick();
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
            self.bass_note(hz);
        }
        if variation(gate) == 3 && step == 0 {
            self.tone(523.0, 0.0, 0.09, 0.07);
        }
    }

    fn bass_note(&self, hz: f32) {
        // A new voice per note. An oscillator started while the page is still
        // silent stays silent on Safari after the context resumes, which is
        // why a standing bass never came through. The phase also starts at
        // zero, matching the original score.
        let mut live = Vec::new();
        if let Some(gain) = self.pulse(hz, 0.10) {
            live.push(gain);
        }
        if let Some(gain) = self.pulse(hz * 2.0, 0.032) {
            live.push(gain);
        }
        *self.bass.borrow_mut() = live;
    }

    fn pulse(&self, hz: f32, level: f32) -> Option<web_sys::GainNode> {
        let osc = self.ctx.create_oscillator().ok()?;
        let gain = self.ctx.create_gain().ok()?;
        osc.set_type(web_sys::OscillatorType::Sine);
        osc.frequency().set_value(hz);
        let t = self.now();
        gain.gain().set_value(0.0);
        let _ = gain.gain().set_value_at_time(level, t);
        let _ = gain.gain().set_target_at_time(0.0, t, 1.0 / 12.0);
        osc.connect_with_audio_node(&gain).ok()?;
        gain.connect_with_audio_node(&self.out()).ok()?;
        osc.start_with_when(t).ok()?;
        let _ = osc.stop_with_when(t + 0.5);
        Some(gain)
    }

    fn silence_bass(&self) {
        for gain in self.bass.borrow().iter() {
            let param = gain.gain();
            let _ = param.cancel_scheduled_values(self.now());
            param.set_value(0.0);
        }
        self.bass.borrow_mut().clear();
    }

    fn kick(&self) {
        let Ok(osc) = self.ctx.create_oscillator() else { return };
        let Ok(g) = self.ctx.create_gain() else { return };
        osc.set_type(web_sys::OscillatorType::Sine);
        let t = self.now();
        let _ = osc.frequency().set_value_at_time(156.0, t);
        let _ = osc.frequency().linear_ramp_to_value_at_time(36.0, t + 0.10);
        let _ = g.gain().set_value_at_time(0.20, t);
        let _ = g.gain().linear_ramp_to_value_at_time(0.0001, t + 0.10);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&self.out());
        let _ = osc.start_with_when(t);
        let _ = osc.stop_with_when(t + 0.12);
    }

    fn start_line(&self) {
        if self.line.borrow().is_none() {
            let Some(voice) = self.line_voice() else { return };
            *self.line.borrow_mut() = Some(voice);
        }
        let (gain, fifth) = {
            let voice = self.line.borrow();
            let Some(voice) = voice.as_ref() else { return };
            (voice.gain.clone(), voice.fifth.clone())
        };
        self.rise(&gain, 0.062);
        self.rise(&fifth, 0.028);
    }

    fn line_voice(&self) -> Option<LineVoice> {
        let (osc, gain) = self.standing(659.25)?;
        let (fifth_osc, fifth) = self.standing(988.0)?;
        Some(LineVoice { _osc: osc, _fifth_osc: fifth_osc, gain, fifth })
    }

    fn standing(&self, hz: f32) -> Option<(web_sys::OscillatorNode, web_sys::GainNode)> {
        let osc = self.ctx.create_oscillator().ok()?;
        osc.set_type(web_sys::OscillatorType::Sine);
        osc.frequency().set_value(hz);
        let gain = self.ctx.create_gain().ok()?;
        gain.gain().set_value(0.0);
        osc.connect_with_audio_node(&gain).ok()?;
        gain.connect_with_audio_node(&self.master).ok()?;
        osc.start().ok()?;
        Some((osc, gain))
    }

    fn rise(&self, gain: &web_sys::GainNode, level: f32) {
        let t = self.now();
        let param = gain.gain();
        let _ = param.cancel_scheduled_values(t);
        param.set_value(0.0001);
        let _ = param.set_target_at_time(level, t, 0.03);
    }

    fn stop_line(&self) {
        let voice = self.line.borrow();
        let Some(voice) = voice.as_ref() else { return };
        for gain in [&voice.gain, &voice.fifth] {
            let param = gain.gain();
            let _ = param.cancel_scheduled_values(self.now());
            param.set_value(0.0);
        }
    }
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

/// The notes of a Perfect's chord, low to high, played as a rising arpeggio.
/// The track is in A minor at every gate, so the chords keep to its notes
/// without F: C, Am, G, C, G, Am, one step up every five in the combo, the top
/// note climbing the scale. Then the same again an octave higher, up to ×60,
/// where it stays.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn perfect_chord(combo: i32) -> [f32; 3] {
    // Semitones above C5.
    const VOICINGS: [[i32; 3]; 6] = [[0, 4, 7], [0, 4, 9], [2, 7, 11], [4, 7, 12], [7, 11, 14], [9, 12, 16]];
    let tier = (combo.clamp(1, 60) / 5) as usize;
    let lift = 12 * (tier / 6) as i32;
    VOICINGS[tier % 6].map(|semis| 523.25 * 2f32.powf((semis + lift) as f32 / 12.0))
}

