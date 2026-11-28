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
const LOOKAHEAD := 16.0
const SUBSTEP := 0.004
## A fork is six beats, the same on both arms, so the gate still ends on the downbeat.
const FORK_LEN := 6
const FORK_GAP := 32
const FORK_FIRST := 20
const GEM_SCORE := 50
const SET_SCORE := 1000
const GEM_KINDS := 7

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
var lanterns: int = 0
## One flag per gem color. A full set pays out and clears these.
var gem_filled: Array[bool] = [false, false, false, false, false, false, false]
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
var _fork_at: int = FORK_FIRST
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
	## An optional turn. Staying is legal. Steering is judged like any other turn.
	var choice: bool = false
	var lantern: bool = false
	var gem: bool = false
	var gem_color: int = -1
	## The other arm at this same beat. Null on the shared stones and on the join.
	var alt = null
	## When set, this corner only counts if you arrived facing this way.
	## The other arm rides the join straight and keeps its streak.
	var turn_from: float = 0.0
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
	gem_filled = [false, false, false, false, false, false, false]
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
	_fork_at = FORK_FIRST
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
	return next_corner_on(from_z, _riding_steer())


## The next turn on the arm the spark is actually riding.
func next_corner_on(from_z: float, steer: bool) -> Platform:
	var start := maxi(0, int(floor(from_z)))
	for i in range(start, platforms.size()):
		var main: Platform = platforms[i]
		if steer and main.alt != null:
			var arm: Platform = main.alt
			if arm.corner and arm.z >= from_z - 0.08:
				return arm
			continue
		if main.corner and main.z >= from_z - 0.08:
			if steer and not is_zero_approx(main.turn_from):
				continue
			return main
	return null


func gem_kinds_filled() -> int:
	var n := 0
	for have in gem_filled:
		if have:
			n += 1
	return n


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
		var main: Platform = platforms[next_index]
		var p := _stone_here(main, px, pz)
		if p == null:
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
	var bonus := 0
	if p.gem_color >= 0:
		bonus += GEM_SCORE
		var fresh := not gem_filled[p.gem_color]
		if fresh:
			gem_filled[p.gem_color] = true
		var completed := fresh and gem_kinds_filled() == GEM_KINDS
		if completed:
			bonus += SET_SCORE
			for k in GEM_KINDS:
				gem_filled[k] = false
		events.append({
			"type": "gem",
			"x": p.x,
			"z": p.z,
			"color": p.gem_color,
			"fresh": fresh,
			"set": completed,
		})
	# Every chosen turn, including the tap onto a fork, is a perfect only
	# when the flip lands near the center of that stone.
	if (p.choice and _turned_here(p)) or _counts_as_corner(p):
		_score_corner(p, events)
	# The gem and the set are flat. The perfect streak still multiplies the stone.
	score += gained * multiplier() + bonus
	if p.gate_to > gate:
		gate = p.gate_to
		speed = _speed_for(gate)
		events.append({"type": "gate", "gate": gate + 1, "x": p.x, "z": p.z})


func _turned_here(p: Platform) -> bool:
	return _flip_valid and absf(_flip_z - p.z) <= p.r * 0.72 and lat * p.exit > 0.0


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
		var near := _nearest_stone(_flip_x, _flip_z)
		var fi := clampi(int(round(_flip_z)), 0, platforms.size() - 1)
		var fp: Platform = near if near != null else platforms[fi]
		if not fp.corner or (not is_zero_approx(fp.turn_from) and not is_equal_approx(_arrival_lat(fp), fp.turn_from)):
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
		var main: Platform = platforms[j]
		var stones: Array = [main]
		if main.alt != null:
			stones.append(main.alt)
		for stone in stones:
			var p: Platform = stone
			if not p.corner:
				continue
			var d := absf(p.z - z) + absf(p.x - px) * 0.15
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
		var main: Platform = platforms[j]
		if _on_stone(main, x, z) or (main.alt != null and _on_stone(main.alt, x, z)):
			return j
	return -1


func _on_stone(p: Platform, x: float, z: float) -> bool:
	return absf(x - p.x) + absf(z - p.z) <= p.r + SUPPORT_EPS


func _stone_here(main: Platform, x: float, z: float) -> Platform:
	var best: Platform = null
	var best_d := 99.0
	var stones: Array = [main]
	if main.alt != null:
		stones.append(main.alt)
	for stone in stones:
		var p: Platform = stone
		var d := absf(x - p.x) + absf(z - p.z)
		if d <= p.r + SUPPORT_EPS + 0.12 and d < best_d:
			best = p
			best_d = d
	return best


func _nearest_stone(x: float, z: float) -> Platform:
	if platforms.is_empty():
		return null
	var i := clampi(int(round(z)), 0, platforms.size() - 1)
	var best: Platform = null
	var best_d := 99.0
	for j in range(maxi(0, i - 4), mini(platforms.size(), i + 5)):
		var main: Platform = platforms[j]
		var stones: Array = [main]
		if main.alt != null:
			stones.append(main.alt)
		for stone in stones:
			var p: Platform = stone
			var d := absf(x - p.x) + absf(z - p.z)
			if d < best_d:
				best = p
				best_d = d
	return best


func _arrival_lat(p: Platform) -> float:
	if _flip_valid and absf(_flip_z - p.z) <= p.r * 0.72:
		return -lat
	return lat


func _counts_as_corner(p: Platform) -> bool:
	if not p.corner:
		return false
	if is_zero_approx(p.turn_from):
		return true
	return is_equal_approx(_arrival_lat(p), p.turn_from)


func _riding_steer() -> bool:
	if platforms.is_empty():
		return false
	var i := clampi(int(round(pz)), 0, platforms.size() - 1)
	for j in range(maxi(0, i - 1), mini(platforms.size(), i + 4)):
		var main: Platform = platforms[j]
		if main.alt == null:
			continue
		var arm: Platform = main.alt
		var steer_d := absf(px - arm.x) + absf(pz - arm.z)
		var stay_d := absf(px - main.x) + absf(pz - main.z)
		if steer_d + 0.08 < stay_d:
			return true
	return false


func _ensure(limit_z: float) -> void:
	var guard := 0
	while (platforms.is_empty() or _gz < limit_z) and guard < 80:
		guard += 1
		if not platforms.is_empty() and platforms.size() == _fork_at:
			if _fork_fits(platforms.size()):
				_place_fork()
				continue
			_fork_at += 1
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
		p.gate_to = int(_gate_at_stone.get(p.i, 0))
		platforms.append(p)
		_left -= 1


func _fork_fits(start: int) -> bool:
	if start < FORK_FIRST:
		return false
	if _gate_at_stone.has(start - 1):
		return false
	for k in FORK_LEN:
		if _gate_at_stone.has(start + k):
			return false
	return true


## Six beats. The stay arm continues the heading you already have.
## The steer arm is the mirror, hung off those beats. Both meet on the last stone.
func _place_fork() -> void:
	var decision: Platform = platforms.back()
	var h := decision.lat
	if is_zero_approx(h):
		h = _glat
	# Staying is not a turn. Steering is, and it is judged from this stone's center.
	decision.corner = false
	decision.choice = true
	decision.exit = -h
	var x0 := decision.x
	var z0 := decision.z
	var stay_steps := [1, 2, 3, 2, 1, 0]
	var steer_steps := [-1, -2, -3, -2, -1, 0]
	var stay_head := [h, h, h, -h, -h, -h]
	var steer_head := [-h, -h, -h, h, h]
	var gem_on_steer := _rng.randf() < 0.5
	var color := _rng.randi_range(0, GEM_KINDS - 1)
	var start := platforms.size()
	for n in FORK_LEN:
		var p := Platform.new()
		p.i = platforms.size()
		p.x = x0 + float(stay_steps[n]) * h
		p.z = z0 + float(n + 1)
		p.lat = stay_head[n]
		p.exit = stay_head[n]
		p.r = _radius_for(p.i)
		if n == 2:
			p.corner = true
			p.exit = -h
		elif n == FORK_LEN - 1:
			p.corner = true
			p.exit = h
			p.turn_from = -h
		if n == 2 and not gem_on_steer:
			p.gem = true
			p.gem_color = color
		p.gate_to = int(_gate_at_stone.get(p.i, 0))
		platforms.append(p)
		_gx = p.x
		_gz = p.z
		if n >= FORK_LEN - 1:
			continue
		var arm := Platform.new()
		arm.i = p.i
		arm.x = x0 + float(steer_steps[n]) * h
		arm.z = p.z
		arm.lat = steer_head[n]
		arm.exit = steer_head[n]
		arm.r = p.r
		if n == 2:
			arm.corner = true
			arm.exit = h
			arm.gem = gem_on_steer
			if gem_on_steer:
				arm.gem_color = color
		p.alt = arm
	_glat = h
	_left = _roll_leg()
	_leg_i += 1
	_fork_at = start + FORK_GAP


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
