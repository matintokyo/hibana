class_name RunModel
extends RefCounted

## Logical track for Hibana.
## The spark always moves forward in z and sideways in x at the same rate.
## Tap flips the sign of x. Stones are diamonds in that plane (L1 radius).
## A centered flip at each bend stays on the stones; an early or late one falls.

const SPACING := 1.0
const SUPPORT_EPS := 0.03
const MAX_SPEED := 5.15
const BASE_SPEED := 2.22
## Flat speed for each gate. The last entry is the cap.
const GATE_SPEEDS: Array[float] = [2.22, 2.71, 3.20, 3.69, 4.18, 4.66, 5.15]
## Whole bars of 16 stones. Each gate ends on a downbeat. Later gates stay at 16 bars.
const GATE_BARS: Array[int] = [1, 2, 4, 6, 8, 12, 16]
const PERFECT_DIST := 0.34
const NEAR_DIST := 0.52
const GEM_DIST := 0.40
const LOOKAHEAD := 16.0
const SUBSTEP := 0.004

var platforms: Array = []
var px: float = 0.0
var pz: float = 0.0
var lat: float = 1.0
var speed: float = BASE_SPEED
var run_time: float = 0.0
var gate: int = 0
var alive: bool = true
var score: int = 0
var combo: int = 0
var max_combo: int = 0
var perfects: int = 0
var gems: int = 0
var lanterns: int = 0
var cleared: int = 0
var next_index: int = 1
var death_reason: String = ""
var seed_value: int = 0

var _rng := RandomNumberGenerator.new()
var _gx: float = 0.0
var _gz: float = 0.0
var _glat: float = 1.0
var _left: int = 0
var _leg_i: int = 0
var _recent_short: int = 0
var _corner_count: int = 0
var _scripted: Array[int] = [3, 3, 2]
var _flip_x: float = 0.0
var _flip_z: float = 0.0
var _flip_valid: bool = false
var _gate_at_stone: Dictionary = {}


class Platform:
	var i: int = 0
	var x: float = 0.0
	var z: float = 0.0
	var r: float = 1.1
	var corner: bool = false
	var lantern: bool = false
	var gem: bool = false
	var gate_to: int = 0
	var lat: float = 1.0
	var exit: float = 1.0


func setup(new_seed: int) -> void:
	platforms.clear()
	px = 0.0
	pz = 0.0
	lat = 1.0
	speed = BASE_SPEED
	run_time = 0.0
	gate = 0
	alive = true
	score = 0
	combo = 0
	max_combo = 0
	perfects = 0
	gems = 0
	lanterns = 0
	cleared = 0
	next_index = 1
	death_reason = ""
	_gx = 0.0
	_gz = 0.0
	_glat = 1.0
	_left = 0
	_leg_i = 0
	_recent_short = 0
	_corner_count = 0
	_flip_valid = false
	seed_value = new_seed
	_rng.seed = new_seed
	_mark_gates()
	_ensure(12.0)


func flip() -> void:
	if not alive:
		return
	lat = -lat
	_flip_x = px
	_flip_z = pz
	_flip_valid = true


func step(dt: float) -> Array:
	var events: Array = []
	if not alive:
		return events
	var left := dt
	while left > 0.0 and alive:
		var h := minf(left, SUBSTEP)
		_integrate(h, events)
		left -= h
	return events


func next_corner(from_z: float) -> Platform:
	var start := maxi(0, int(floor(from_z)))
	for i in range(start, platforms.size()):
		var p: Platform = platforms[i]
		if p.corner and p.z >= from_z - 0.08:
			return p
	return null


func gate_at(t: float) -> int:
	var left := maxf(t, 0.0)
	var i := 0
	while i < 64:
		var hold := _hold(i)
		if left < hold:
			return i
		left -= hold
		i += 1
	return i


func speed_at(t: float) -> float:
	return _speed_for(gate_at(t))


func bars_for(i: int) -> int:
	if i < GATE_BARS.size():
		return GATE_BARS[i]
	return 16


func _hold(i: int) -> float:
	return float(bars_for(i) * 16) / _speed_for(i)


## Stone index where gate g begins. Gate 1 is the start, so gate_stone(1) is its end.
func gate_stone(g: int) -> int:
	var idx := 0
	for i in range(maxi(g, 0)):
		idx += bars_for(i) * 16
	return idx


func _speed_for(i: int) -> float:
	if i >= GATE_SPEEDS.size():
		return MAX_SPEED
	return GATE_SPEEDS[i]


func _mark_gates() -> void:
	_gate_at_stone.clear()
	var idx := 0
	for g in range(1, 65):
		idx += bars_for(g - 1) * 16
		_gate_at_stone[idx] = g


func _integrate(h: float, events: Array) -> void:
	_ensure(pz + LOOKAHEAD)
	run_time += h
	speed = _speed_for(gate)
	px += lat * speed * h
	pz += speed * h
	if _support_at(px, pz) < 0:
		_die(events)
		return
	while alive and next_index < platforms.size() and (platforms[next_index] as Platform).z <= pz:
		var p: Platform = platforms[next_index]
		var l1 := absf(px - p.x) + absf(pz - p.z)
		if l1 > p.r + SUPPORT_EPS + 0.12:
			_die(events)
			return
		_award(p, events)
		next_index += 1
		cleared = next_index - 1


## One at the start. Each perfect in a row adds one. A miss returns to one.
func multiplier() -> int:
	return combo + 1


func _award(p: Platform, events: Array) -> void:
	events.append({
		"type": "land",
		"index": p.i,
		"x": p.x,
		"z": p.z,
		"corner": p.corner,
		"lantern": p.lantern,
	})
	var gained := 1
	if p.lantern:
		gained += 2
		lanterns += 1
		events.append({"type": "lantern", "x": p.x, "z": p.z})
	if p.gem:
		var dist := Vector2(px - p.x, pz - p.z).length()
		if dist <= GEM_DIST:
			gems += 1
			gained += 1
			events.append({"type": "gem", "x": p.x, "z": p.z})
	if p.corner:
		_score_corner(p, events)
	score += gained * multiplier()
	if p.gate_to > gate:
		gate = p.gate_to
		speed = _speed_for(gate)
		events.append({"type": "gate", "gate": gate + 1, "x": p.x, "z": p.z})


func _score_corner(p: Platform, events: Array) -> void:
	var matched := _flip_valid and absf(_flip_z - p.z) <= p.r * 0.72 and lat * p.exit > 0.0
	if not matched:
		if combo > 0:
			events.append({"type": "break"})
		combo = 0
		return
	var dist := Vector2(_flip_x - p.x, _flip_z - p.z).length()
	_flip_valid = false
	if dist <= PERFECT_DIST:
		combo += 1
		if combo > max_combo:
			max_combo = combo
		perfects += 1
		events.append({"type": "perfect", "combo": combo, "x": p.x, "z": p.z})
		if combo % 5 == 0:
			events.append({"type": "blaze", "combo": combo, "x": p.x, "z": p.z})
	else:
		if dist >= NEAR_DIST:
			events.append({"type": "near", "x": p.x, "z": p.z})
		if combo > 0:
			events.append({"type": "break"})
		combo = 0


func _die(events: Array) -> void:
	if not alive:
		return
	alive = false
	death_reason = _classify()
	events.append({"type": "die", "reason": death_reason})


func _classify() -> String:
	if _flip_valid:
		var fi := clampi(int(round(_flip_z)), 0, platforms.size() - 1)
		var fp: Platform = platforms[fi]
		if not fp.corner:
			var ahead := _next_corner_index(fi)
			if ahead >= 0 and (platforms[ahead] as Platform).z - _flip_z > 0.45:
				return "early"
		elif _flip_z > fp.z + fp.r * 0.40:
			return "late"
		elif _flip_z < fp.z - fp.r * 0.48:
			return "early"
	var corner := _corner_near(pz)
	if corner != null and lat * corner.exit < 0.0 and pz + 0.15 >= corner.z:
		return "late"
	return "edge"


func _corner_near(z: float) -> Platform:
	var i := clampi(int(round(z)), 0, platforms.size() - 1)
	var best: Platform = null
	var best_d := 99.0
	for j in range(maxi(0, i - 4), mini(platforms.size(), i + 5)):
		var p: Platform = platforms[j]
		if not p.corner:
			continue
		var d := absf(p.z - z)
		if d < best_d:
			best_d = d
			best = p
	return best


func _next_corner_index(start_i: int) -> int:
	for i in range(maxi(0, start_i), platforms.size()):
		if (platforms[i] as Platform).corner:
			return i
	return -1


func _support_at(x: float, z: float) -> int:
	if platforms.is_empty():
		return -1
	var i := clampi(int(round(z)), 0, platforms.size() - 1)
	for j in range(maxi(0, i - 3), mini(platforms.size(), i + 4)):
		var p: Platform = platforms[j]
		if absf(x - p.x) + absf(z - p.z) <= p.r + SUPPORT_EPS:
			return j
	return -1


func _ensure(limit_z: float) -> void:
	var guard := 0
	while (platforms.is_empty() or _gz < limit_z) and guard < 80:
		guard += 1
		if _left <= 0:
			if not platforms.is_empty():
				_glat = -_glat
				var prev: Platform = platforms.back()
				if prev.corner:
					prev.exit = _glat
			_left = _roll_leg()
			_leg_i += 1
		if not platforms.is_empty():
			_gx += _glat * SPACING
			_gz += SPACING
		var p := Platform.new()
		p.i = platforms.size()
		p.x = _gx
		p.z = _gz
		p.lat = _glat
		p.exit = _glat
		p.corner = _left == 1
		p.r = _radius_for(p.i)
		if p.corner:
			_corner_count += 1
			if _corner_count % 7 == 0:
				p.lantern = true
				p.r = minf(1.40, p.r + 0.24)
		elif p.i > 4 and _rng.randf() < 0.20:
			p.gem = true
		p.gate_to = int(_gate_at_stone.get(p.i, 0))
		platforms.append(p)
		_left -= 1


func _roll_leg() -> int:
	if _leg_i < _scripted.size():
		_recent_short = 0
		return _scripted[_leg_i]
	var count := platforms.size()
	var opts: Array
	var weights: Array
	if count < 18:
		opts = [2, 3, 4, 5]
		weights = [1, 4, 4, 2]
	elif count < 48:
		opts = [1, 2, 3, 4, 5]
		weights = [2, 4, 4, 3, 1]
	else:
		opts = [1, 2, 3, 4]
		weights = [4, 4, 3, 2]
	var n := _pick(opts, weights)
	if n <= 1 and _recent_short >= 2:
		n = 2
	_recent_short = _recent_short + 1 if n <= 1 else 0
	return n


func _pick(opts: Array, weights: Array) -> int:
	var total := 0
	for w in weights:
		total += int(w)
	var r := _rng.randi_range(1, total)
	var acc := 0
	for i in opts.size():
		acc += int(weights[i])
		if r <= acc:
			return int(opts[i])
	return int(opts.back())


func _radius_for(idx: int) -> float:
	var t := clampf(float(idx) / 90.0, 0.0, 1.0)
	return lerpf(1.14, 1.045, t)
