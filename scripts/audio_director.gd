class_name AudioDirector
extends Node

## Electro score. Each stone is one step of a bar. The spark's speed is the tempo.
## Drum grids are the techno and electro bars from plastic.audio/midi-drum-patterns,
## quantized to 16 steps. The bass is written on those kicks.

const KICK := 1
const HAT := 2
const OPEN := 4
const CLAP := 8
const RIM := 16
const CRASH := 32

## One bar per speed. Order: minimal, basic, clap, electro, rolling, hard, peak.
const BARS: Array = [
	[1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 18, 0, 1, 0, 2, 0],
	[3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0, 3, 0, 6, 0],
	[1, 16, 4, 0, 9, 0, 4, 16, 1, 16, 4, 0, 9, 0, 4, 16],
	[3, 0, 18, 0, 26, 0, 3, 0, 18, 0, 19, 0, 10, 0, 18, 0],
	[3, 2, 6, 2, 3, 2, 2, 2, 3, 2, 2, 2, 11, 2, 6, 2],
	[1, 0, 4, 0, 9, 0, 4, 0, 1, 0, 4, 0, 9, 0, 4, 0],
	[35, 2, 6, 2, 11, 2, 6, 2, 3, 2, 6, 2, 11, 2, 6, 2],
]

## Hz. A note on each kick, a fifth above it on the offbeats. 0 is a rest.
const BASS: Array = [
	[110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0],
	[110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 110.0, 0.0, 165.0, 0.0],
	[110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 110.0, 0.0, 165.0, 0.0, 196.0, 0.0, 294.0, 0.0],
	[110.0, 0.0, 165.0, 0.0, 0.0, 0.0, 110.0, 0.0, 0.0, 0.0, 130.81, 0.0, 0.0, 0.0, 196.22, 0.0],
	[110.0, 0.0, 165.0, 0.0, 146.83, 0.0, 220.25, 0.0, 110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0],
	[110.0, 0.0, 165.0, 0.0, 110.0, 0.0, 165.0, 0.0, 164.81, 0.0, 247.22, 0.0, 110.0, 0.0, 165.0, 0.0],
	[110.0, 0.0, 165.0, 0.0, 130.81, 0.0, 196.22, 0.0, 146.83, 0.0, 220.25, 0.0, 164.81, 0.0, 247.22, 0.0],
]

var enabled: bool = true
var intensity: float = 0.0
var mood: String = "title"

var _player: AudioStreamPlayer
var _playback: AudioStreamGeneratorPlayback
var _mix_rate := 11025.0
var _voices: Array = []
var _noise_state := 123456789
var _pending: Array = []
var _bass_hz := 110.0
var _bass_amp := 0.0
var _bass_phase := 0.0
## A glass tone that stays up for the whole light line, then yields to line_clear.
var _line_on := false
var _line_amp := 0.0
var _line_phase := 0.0
var _line_fifth := 0.0
var _line_trem := 0.0
var _title_clock := 0.0
var _title_step := 0
var _title_live := false


class Voice:
	var kind: String = "tone"
	var f: float = 440.0
	var phase: float = 0.0
	var g: float = 0.1
	var dur: float = 0.2
	var t: float = 0.0
	var slide: float = 0.0
	var curve: float = 2.0


func bar_count() -> int:
	return BARS.size()


func bar_length() -> int:
	return 16


func tier_for(gate: int) -> int:
	return mini(maxi(gate, 0), BARS.size() - 1)


## 0 none, 1 bass up an octave, 2 an extra clap, 3 a stab. Only after the last speed.
func variation_for(gate: int) -> int:
	if gate < BARS.size():
		return 0
	return (gate - (BARS.size() - 1)) % 3 + 1


func drums_at(step: int, gate: int) -> int:
	var tier := tier_for(gate)
	var bits: int = int(BARS[tier][step % 16])
	if variation_for(gate) == 2 and step % 8 == 2:
		bits |= CLAP
	return bits


func bass_at(step: int, gate: int) -> float:
	var hz: float = float(BASS[tier_for(gate)][step % 16])
	if hz > 0.0 and variation_for(gate) == 1:
		hz *= 2.0
	return hz


func _ready() -> void:
	_player = AudioStreamPlayer.new()
	_player.volume_db = -2.0
	# A generator has no fixed recording. The web export plays sounds as
	# samples by default, which leaves this silent.
	_player.playback_type = AudioServer.PLAYBACK_TYPE_STREAM
	add_child(_player)
	var stream := AudioStreamGenerator.new()
	stream.mix_rate = _mix_rate
	stream.buffer_length = 0.05
	_player.stream = stream
	_player.play()
	_playback = _player.get_stream_playback() as AudioStreamGeneratorPlayback


## Drop the menu phrase and open the run on stone 0, the downbeat.
func begin_run() -> void:
	mood = "play"
	_cut()
	_restart_stream()
	on_stone(0, 0)


func _cut() -> void:
	_voices.clear()
	_pending.clear()
	_bass_amp = 0.0
	_line_on = false
	_line_amp = 0.0
	_title_live = false
	_title_clock = 0.0
	_title_step = 0


func _restart_stream() -> void:
	if _player == null or _player.stream == null:
		return
	# The menu may already be sitting in the playback buffer. Starting
	# again drops it, so the downbeat is the first thing that plays.
	_player.stop()
	_player.play()
	_playback = _player.get_stream_playback() as AudioStreamGeneratorPlayback


func _stalled() -> bool:
	return _playback != null and _playback.get_frames_available() <= 0


func _process(dt: float) -> void:
	if mood == "die" or mood == "pause":
		_bass_amp = 0.0
		_title_live = false
	# While the browser is holding the buffer, notes would pile up and
	# then all speak at once. Hold the clock until it can be heard.
	var stalled := _stalled()
	if mood == "title" and not stalled:
		_run_title(dt)
	elif mood != "title":
		_title_live = false
	_release_pending(dt)
	if stalled:
		_age_voices(dt)
		_bass_amp *= exp(-12.0 * dt)
	elif enabled:
		_fill(dt)
	var mute := not enabled
	if _player != null and _player.stream_paused != mute:
		_player.stream_paused = mute


func _release_pending(dt: float) -> void:
	var i := 0
	while i < _pending.size():
		_pending[i].wait -= dt
		if _pending[i].wait <= 0.0:
			var item: Dictionary = _pending[i]
			_tone(item.f, item.dur, item.g, item.slide)
			_pending.remove_at(i)
		else:
			i += 1


func _age_voices(dt: float) -> void:
	for v in _voices:
		var voice: Voice = v
		voice.t += dt
	_cull_voices()


func _run_title(dt: float) -> void:
	# Gate 1 moves at 2.22 stones a second. The title loops that bar.
	if not _title_live:
		_title_live = true
		_title_clock = 0.0
		_title_step = 0
		on_stone(0, 0)
		_title_step = 1
		return
	if not enabled:
		return
	_title_clock += dt
	var hop := 1.0 / 2.22
	if _title_clock < hop:
		return
	# One step. A hitch must not dump the beats it skipped.
	_title_clock = fmod(_title_clock, hop)
	on_stone(_title_step, 0)
	_title_step = (_title_step + 1) % 16


func on_stone(index: int, gate: int) -> void:
	if not enabled or mood == "die" or mood == "pause":
		return
	var step := index % 16
	var bits := drums_at(step, gate)
	if bits & OPEN:
		_noise(0.07, 0.075)
	elif bits & HAT:
		_noise(0.03, 0.055)
	else:
		_noise(0.025, 0.038)
	if bits & KICK:
		_tone(156.0, 0.10, 0.20, -1200.0)
		_noise(0.016, 0.055)
	if bits & CLAP:
		_noise(0.09, 0.085)
	if bits & RIM:
		_tone(880.0, 0.035, 0.045, -400.0)
	if bits & CRASH:
		_noise(0.18, 0.05)
	var hz := bass_at(step, gate)
	if hz > 0.0:
		_bass_hz = hz
		_bass_amp = 0.10
		_bass_phase = 0.0
	if variation_for(gate) == 3 and step == 0:
		_tone(523.0, 0.09, 0.07, -60.0)


func tap() -> void:
	_tone(720.0, 0.045, 0.16, -1400.0)
	_noise(0.03, 0.05)


func perfect(combo: int) -> void:
	var base := 523.0
	if combo >= 5:
		base = 587.0
	_schedule([base, base * 1.25, base * 1.5], 0.042, 0.16, 0.11, -80.0)


func gem() -> void:
	_tone(1174.0, 0.18, 0.10, -90.0)
	_tone(1760.0, 0.14, 0.05, -40.0)


func gem_set() -> void:
	_schedule([392.0, 523.0, 659.0, 784.0, 1046.0, 1318.0], 0.055, 0.42, 0.12, -24.0)
	_tone(1568.0, 0.55, 0.06, -12.0)


func blaze() -> void:
	_schedule([523.0, 659.0, 784.0, 1046.0], 0.05, 0.22, 0.12, -60.0)


func gate() -> void:
	_tone(494.0, 0.12, 0.09, 40.0)
	_tone(740.0, 0.16, 0.07, 20.0)


func hop() -> void:
	_tone(988.0, 0.055, 0.07, 240.0)


## The light line. A tone holds from the press until the line resolves or breaks.
func line_begin() -> void:
	_line_on = true


func line_end() -> void:
	_line_on = false


func line_clear() -> void:
	line_end()
	_tone(740.0, 0.16, 0.065, -28.0)
	_tone(1174.0, 0.18, 0.04, -14.0)


func lantern() -> void:
	_tone(392.0, 0.20, 0.08, -30.0)
	_tone(784.0, 0.16, 0.05, -20.0)


func die() -> void:
	_bass_amp = 0.0
	line_end()
	_tone(360.0, 0.42, 0.18, -700.0)
	_noise(0.38, 0.16)


func fanfare() -> void:
	_schedule([523.0, 659.0, 784.0, 1046.0, 1318.0], 0.07, 0.28, 0.12, -40.0)


func _schedule(freqs: Array, gap: float, dur: float, gain: float, slide: float) -> void:
	if not enabled:
		return
	for i in freqs.size():
		_pending.append({
			"wait": gap * float(i),
			"f": float(freqs[i]),
			"dur": dur,
			"g": gain,
			"slide": slide,
		})


func _tone(freq: float, dur: float, gain: float, slide: float) -> void:
	if not enabled:
		return
	if _voices.size() > 16:
		return
	var v := Voice.new()
	v.kind = "tone"
	v.f = freq
	v.dur = dur
	v.g = gain
	v.slide = slide
	v.curve = 1.6
	_voices.append(v)


func _noise(dur: float, gain: float) -> void:
	if not enabled:
		return
	if _voices.size() > 16:
		return
	var v := Voice.new()
	v.kind = "noise"
	v.dur = dur
	v.g = gain
	v.curve = 1.2
	_voices.append(v)


func _fill(dt: float) -> void:
	if _playback == null:
		return
	var frames := mini(_playback.get_frames_available(), 420)
	if frames <= 0:
		return
	var step := 1.0 / _mix_rate
	_bass_amp *= exp(-12.0 * dt)
	var w := TAU * _bass_hz * step
	var amp := _bass_amp
	var voiced := not _voices.is_empty()
	# About 30 ms in, 20 ms out, so the success notes take the ending.
	var line_target := 1.0 if (_line_on and mood == "play") else 0.0
	var line_glide := exp(-34.0 * step)
	for _i in frames:
		_bass_phase += w
		var s := sin(_bass_phase) * amp + sin(_bass_phase * 2.0) * amp * 0.32
		_line_amp = line_target + (_line_amp - line_target) * line_glide
		if _line_amp > 0.001:
			s += _line_sample(step)
		if voiced:
			s += _voice_sample(step)
		s = tanh(s * 1.35)
		_playback.push_frame(Vector2(s, s))
	_cull_voices()


func _line_sample(step: float) -> float:
	_line_trem += TAU * 5.5 * step
	_line_phase += TAU * 659.25 * step
	_line_fifth += TAU * 988.0 * step
	var trem := 0.8 + 0.2 * sin(_line_trem)
	var g := _line_amp * trem
	return sin(_line_phase) * g * 0.062 + sin(_line_fifth) * g * 0.028


func _voice_sample(step: float) -> float:
	var s := 0.0
	for v in _voices:
		var voice: Voice = v
		if voice.t >= voice.dur:
			continue
		var u := voice.t / voice.dur
		var env := pow(1.0 - u, voice.curve)
		if voice.kind == "noise":
			s += _noise_sample() * env * voice.g
		else:
			voice.phase += TAU * voice.f * step
			s += sin(voice.phase) * env * voice.g
			voice.f = maxf(40.0, voice.f + voice.slide * step)
		voice.t += step
	return s


func _cull_voices() -> void:
	var alive := 0
	for v in _voices:
		var voice: Voice = v
		if voice.t < voice.dur:
			alive += 1
	if alive == _voices.size():
		return
	var kept: Array = []
	for v in _voices:
		var voice: Voice = v
		if voice.t < voice.dur:
			kept.append(voice)
	_voices = kept


func _noise_sample() -> float:
	_noise_state = int((_noise_state * 1103515245 + 12345) & 0x7fffffff)
	return float(_noise_state) / 1073741823.5 - 1.0
