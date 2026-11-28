class_name AudioDirector
extends Node

## Electro-trance score. Each stone is one 16th. Four stones are one beat.
## The harmony walks Am, F, C, G, one chord per bar, for the whole run.
## Layers come in with the gates: arp, then pad and lead, then the full stack.

const KICK := 1
const HAT := 2
const OPEN := 4
const CLAP := 8
const RIM := 16
const CRASH := 32

## One drum bar per gate. Order: intro, clap, open hat, rim, lift, drive, peak.
const BARS: Array = [
	[1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 2, 0, 1, 0, 2, 0],
	[3, 0, 2, 0, 11, 0, 2, 0, 3, 0, 2, 0, 11, 0, 2, 0],
	[3, 0, 4, 0, 11, 0, 4, 0, 3, 0, 4, 0, 11, 0, 4, 0],
	[3, 0, 4, 16, 11, 0, 4, 16, 3, 0, 4, 16, 11, 0, 4, 16],
	[3, 2, 4, 16, 11, 2, 4, 16, 3, 2, 4, 16, 11, 2, 4, 16],
	[3, 2, 4, 18, 11, 2, 4, 18, 3, 2, 4, 18, 11, 2, 4, 18],
	[35, 2, 4, 18, 11, 2, 4, 18, 3, 2, 4, 18, 11, 2, 4, 18],
]

## MIDI note numbers. A minor: Am, F, C, G.
const CHORD_ROOT := [45, 41, 48, 43]
const CHORD_THIRD := [48, 45, 52, 47]
const CHORD_FIFTH := [52, 48, 55, 50]
## Lead on the offbeats, four notes per bar, in the chord of that bar.
const LEAD := [
	[76, 74, 72, 76],
	[72, 69, 65, 69],
	[67, 76, 74, 72],
	[71, 74, 79, 74],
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
var _pad_hz: Array = [220.0, 261.63, 329.63]
var _pad_phase: Array = [0.0, 0.0, 0.0]
var _pad_det: Array = [0.0, 0.0, 0.0]
var _pad_amp := 0.0
var _pad_target := 0.0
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
	var harm: float = 0.0


func bar_count() -> int:
	return BARS.size()


func bar_length() -> int:
	return 16


func tier_for(gate: int) -> int:
	return mini(maxi(gate, 0), BARS.size() - 1)


## 0 none, 1 lead up an octave, 2 an extra clap, 3 a downbeat stab. After the last speed.
func variation_for(gate: int) -> int:
	if gate < BARS.size():
		return 0
	return (gate - (BARS.size() - 1)) % 3 + 1


func drums_at(step: int, gate: int) -> int:
	var bits: int = int(BARS[tier_for(gate)][step % 16])
	if variation_for(gate) == 2 and step % 8 == 2:
		bits |= CLAP
	return bits


func bass_at(step: int, gate: int, bar: int = 0) -> float:
	var chord := posmod(bar, 4)
	var root := _hz(CHORD_ROOT[chord])
	var s := step % 16
	if s == 2 or s == 6 or s == 10 or s == 14:
		return root
	if gate >= 1 and s == 7:
		return _hz(CHORD_FIFTH[chord])
	if gate >= 3 and s == 15:
		return root * 2.0
	return 0.0


func arp_at(step: int, gate: int, bar: int = 0) -> float:
	var s := step % 16
	if s % 4 != 0:
		return 0.0
	var chord := posmod(bar, 4)
	var degree := int(s / 4)
	if gate >= 4:
		var leap: Array = [12, 19, 24, 19]
		return _hz(CHORD_ROOT[chord] + int(leap[degree]))
	var shape: Array = [12, 12, 12, 12]
	shape[1] = CHORD_THIRD[chord] - CHORD_ROOT[chord] + 12
	shape[2] = CHORD_FIFTH[chord] - CHORD_ROOT[chord] + 12
	shape[3] = shape[1]
	return _hz(CHORD_ROOT[chord] + int(shape[degree]))


func lead_at(step: int, gate: int, bar: int = 0) -> float:
	if gate < 1:
		return 0.0
	var s := step % 16
	if s % 4 != 2:
		return 0.0
	var chord := posmod(bar, 4)
	var note := int(LEAD[chord][int(s / 4)])
	if variation_for(gate) == 1:
		note += 12
	return _hz(note)


func grace_at(step: int, gate: int, bar: int = 0) -> float:
	if gate < 6:
		return 0.0
	var s := step % 16
	if s % 4 != 1:
		return 0.0
	return lead_at(s + 1, gate, bar)


func stab_at(step: int, gate: int) -> bool:
	if gate < 2:
		return false
	var s := step % 16
	if s == 4 or s == 12:
		return true
	return variation_for(gate) == 3 and s == 0


func pad_gain(gate: int) -> float:
	if gate < 1:
		return 0.0
	if gate == 1:
		return 0.020
	if gate == 2:
		return 0.028
	return 0.034


func _hz(midi: int) -> float:
	return 440.0 * pow(2.0, (float(midi) - 69.0) / 12.0)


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
	_pad_amp = 0.0
	_pad_target = 0.0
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
		_pad_target = 0.0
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
		# Nothing is reaching the speakers. Let the notes finish in
		# silence instead of attacking together when playback resumes.
		_age_voices(dt)
		_bass_amp *= exp(-10.0 * dt)
		var follow := 1.0 - exp(-2.4 * dt)
		_pad_amp += (_pad_target - _pad_amp) * follow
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
			_tone(item.f, item.dur, item.g, item.slide, item.harm, item.curve)
			_pending.remove_at(i)
		else:
			i += 1


func _age_voices(dt: float) -> void:
	for v in _voices:
		var voice: Voice = v
		voice.t += dt
	_cull_voices()


func _run_title(dt: float) -> void:
	# The menu plays four bars of the theme at the first gate's tempo.
	if not _title_live:
		_title_live = true
		_title_clock = 0.0
		_title_step = 0
		on_stone(0, 4)
		_title_step = 1
		return
	if not enabled:
		return
	_title_clock += dt
	var hop := 1.0 / RunModel.GATE_SPEEDS[0]
	if _title_clock < hop:
		return
	# One step. A hitch must not dump the beats it skipped.
	_title_clock = fmod(_title_clock, hop)
	on_stone(_title_step, 4)
	_title_step = (_title_step + 1) % 64


func on_stone(index: int, gate: int) -> void:
	if not enabled or mood == "die" or mood == "pause":
		return
	var step := index % 16
	var bar := int(index / 16.0)
	var chord := posmod(bar, 4)
	_pad_hz[0] = _hz(CHORD_ROOT[chord] + 12)
	_pad_hz[1] = _hz(CHORD_THIRD[chord] + 12)
	_pad_hz[2] = _hz(CHORD_FIFTH[chord] + 12)
	_pad_target = pad_gain(gate)
	# The menu plays a later arrangement at the first gate's tempo.
	var pace := 0 if mood == "title" else gate
	var hold := _step_secs(pace)
	var bits := drums_at(step, gate)
	if bits & OPEN:
		_noise(0.08, 0.07)
	elif bits & HAT:
		_noise(0.028, 0.05)
	if bits & KICK:
		_tone(156.0, 0.10, 0.20, -1200.0)
		_noise(0.016, 0.055)
		if gate >= 1:
			_tone(1680.0, 0.018, 0.04, -6000.0, 0.0, 4.0)
	if bits & CLAP:
		_noise(0.09, 0.08)
	if bits & RIM:
		_tone(740.0, 0.04, 0.05, -500.0, 0.4, 3.0)
	if bits & CRASH:
		_noise(0.22, 0.06)
	var hz := bass_at(step, gate, bar)
	if hz > 0.0:
		_bass_hz = hz
		_bass_amp = 0.11
		_bass_phase = 0.0
	var arp := arp_at(step, gate, bar)
	if arp > 0.0:
		_tone(arp, hold * 1.6, 0.05, -40.0, 0.55, 2.4)
	var lead := lead_at(step, gate, bar)
	if lead > 0.0:
		_tone(lead, hold * 3.2, 0.055, -6.0, 0.22, 1.15)
		if gate >= 4:
			_tone(lead * 0.5, hold * 3.2, 0.028, -6.0, 0.1, 1.15)
	var grace := grace_at(step, gate, bar)
	if grace > 0.0:
		_tone(grace, hold * 0.8, 0.03, 80.0, 0.3, 2.2)
	if stab_at(step, gate):
		_tone(_hz(CHORD_FIFTH[chord] + 12), 0.13, 0.045, -80.0, 0.4, 2.8)
		_tone(_hz(CHORD_ROOT[chord] + 24), 0.16, 0.035, -40.0, 0.25, 2.4)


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


func blaze() -> void:
	_schedule([523.0, 659.0, 784.0, 1046.0], 0.05, 0.22, 0.12, -60.0)


func gate() -> void:
	_tone(494.0, 0.12, 0.09, 40.0)
	_tone(740.0, 0.16, 0.07, 20.0)


func lantern() -> void:
	_tone(392.0, 0.20, 0.08, -30.0)
	_tone(784.0, 0.16, 0.05, -20.0)


func die() -> void:
	_bass_amp = 0.0
	_pad_target = 0.0
	_pad_amp = 0.0
	_tone(360.0, 0.42, 0.18, -700.0)
	_noise(0.38, 0.16)


func fanfare() -> void:
	_schedule([523.0, 659.0, 784.0, 1046.0, 1318.0], 0.07, 0.28, 0.12, -40.0)


func _step_secs(gate: int) -> float:
	var i := mini(maxi(gate, 0), RunModel.GATE_SPEEDS.size() - 1)
	return 1.0 / RunModel.GATE_SPEEDS[i]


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
			"harm": 0.15,
			"curve": 1.4,
		})


func _tone(freq: float, dur: float, gain: float, slide: float, harm: float = 0.0, curve: float = 1.6) -> void:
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
	v.curve = curve
	v.harm = harm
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
	_bass_amp *= exp(-10.0 * dt)
	var follow := 1.0 - exp(-2.4 * dt)
	_pad_amp += (_pad_target - _pad_amp) * follow
	var w := TAU * _bass_hz * step
	var amp := _bass_amp
	var pad := _pad_amp
	var voiced := not _voices.is_empty()
	var pad_on := pad > 0.001
	for _i in frames:
		_bass_phase += w
		var s := sin(_bass_phase) * amp + sin(_bass_phase * 2.0) * amp * 0.28
		if pad_on:
			s += _pad_sample(step) * pad
		if voiced:
			s += _voice_sample(step)
		s = tanh(s * 1.35)
		_playback.push_frame(Vector2(s, s))
	_cull_voices()


func _pad_sample(step: float) -> float:
	var s := 0.0
	for k in 3:
		_pad_phase[k] = float(_pad_phase[k]) + TAU * float(_pad_hz[k]) * step
		_pad_det[k] = float(_pad_det[k]) + TAU * float(_pad_hz[k]) * 1.008 * step
		s += sin(_pad_phase[k]) + sin(_pad_det[k]) * 0.65
	return s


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
			if voice.harm > 0.0:
				s += sin(voice.phase * 2.0) * env * voice.g * voice.harm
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
