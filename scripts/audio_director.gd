class_name AudioDirector
extends Node

## Small procedural score. A drone follows the run, and every stone is a tick
## so the tempo climbs with the spark.

var enabled: bool = true
var intensity: float = 0.0
var mood: String = "title"

var _player: AudioStreamPlayer
var _playback: AudioStreamGeneratorPlayback
var _mix_rate := 11025.0
var _voices: Array = []
var _drone := 0.0
var _drone_target := 0.35
var _p1 := 0.0
var _p2 := 0.0
var _p3 := 0.0
var _trem := 0.0
var _noise_state := 123456789
var _pending: Array = []


class Voice:
	var kind: String = "tone"
	var f: float = 440.0
	var phase: float = 0.0
	var g: float = 0.1
	var dur: float = 0.2
	var t: float = 0.0
	var slide: float = 0.0
	var curve: float = 2.0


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


func _process(dt: float) -> void:
	match mood:
		"play":
			_drone_target = 0.85
		"die":
			_drone_target = 0.12
		"pause":
			_drone_target = 0.28
		_:
			_drone_target = 0.42
	var i := 0
	while i < _pending.size():
		_pending[i].wait -= dt
		if _pending[i].wait <= 0.0:
			var item: Dictionary = _pending[i]
			_tone(item.f, item.dur, item.g, item.slide)
			_pending.remove_at(i)
		else:
			i += 1
	var mute := not enabled
	if _player.stream_paused != mute:
		_player.stream_paused = mute
	if not mute:
		_fill()


func tap() -> void:
	_tone(720.0, 0.045, 0.16, -1400.0)
	_noise(0.03, 0.05)


func land(combo: int) -> void:
	_tone(210.0 + float(mini(combo, 8)) * 14.0, 0.055, 0.045, -200.0)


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
	var v := Voice.new()
	v.kind = "noise"
	v.dur = dur
	v.g = gain
	v.curve = 1.2
	_voices.append(v)


func _fill() -> void:
	if _playback == null:
		return
	# A stalled frame must not turn into thousands of scripted samples.
	var frames := mini(_playback.get_frames_available(), 420)
	if frames <= 0:
		return
	var step := 1.0 / _mix_rate
	_drone = lerpf(_drone, _drone_target, 1.0 - exp(-3.0 * step * float(frames)))
	var f1 := 108.0 + intensity * 22.0
	var w1 := TAU * f1 * step
	var w2 := w1 * 1.5
	var w3 := w1 * 2.003
	var wt := TAU * 0.09 * step
	var a1 := 0.028 * _drone
	var a2 := 0.016 * _drone
	var a3 := 0.010 * _drone * (0.25 + intensity)
	var voiced := not _voices.is_empty()
	for _i in frames:
		_p1 += w1
		_p2 += w2
		_p3 += w3
		_trem += wt
		var s := sin(_p1) * a1 + sin(_p2) * a2 + sin(_p3) * a3
		s *= 0.88 + 0.12 * sin(_trem)
		if voiced:
			s += _voice_sample(step)
		s = tanh(s * 1.4)
		_playback.push_frame(Vector2(s, s))
	_cull_voices()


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
