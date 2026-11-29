extends SceneTree

const Model = preload("res://scripts/run_model.gd")
const Audio = preload("res://scripts/audio_director.gd")

var _ok := true


func _initialize() -> void:
	_scripted_path()
	_stable_seed()
	_idle_is_late()
	_instant_flip_is_early()
	for s in [1, 3, 8]:
		var lived = _bot(s, 120, 0.0, true)
		_expect(lived.alive and lived.cleared >= 120, "seed %d lives (alive=%s cleared=%d reason=%s)" % [s, lived.alive, lived.cleared, lived.death_reason])
	var clean = _bot(3, 160, 0.0, true)
	_expect(clean.alive, "long perfect run")
	_expect(clean.max_combo >= 5, "combo builds (%d)" % clean.max_combo)
	_expect(clean.perfects > 20, "perfects counted (%d)" % clean.perfects)
	_expect(clean.score > clean.cleared, "style scores above distance (%d > %d)" % [clean.score, clean.cleared])
	_expect(clean.multiplier() == clean.combo + 1, "perfects raise the multiplier (×%d)" % clean.multiplier())
	_multiplier_resets()
	_forks()
	_hazards()
	_expect(clean.lanterns > 0, "lanterns appear (%d)" % clean.lanterns)
	_expect(clean.gate >= 3, "gates are passed on the path (%d)" % clean.gate)
	_expect(clean.speed <= Model.MAX_SPEED + 0.001, "speed capped")
	var edge = _bot(4, 80, 0.30, true)
	_expect(edge.alive and edge.cleared >= 80, "late-but-legal line lives (cleared=%d reason=%s)" % [edge.cleared, edge.death_reason])
	var late = _bot(4, 40, 0.92, true)
	_expect(not late.alive and late.cleared < 14, "very late tap dies (cleared=%d)" % late.cleared)
	var fast = _bot(6, 650, 0.0, true)
	_expect(fast.alive and fast.speed > 5.0, "run reaches top speed (%s)" % fast.speed)
	var pace = Model.new()
	pace.setup(1)
	_expect(is_equal_approx(pace.speed_at(1.0), pace.speed_at(6.8)), "speed holds inside a gate")
	_expect(pace.speed_at(7.5) > pace.speed_at(6.8) + 0.2, "speed steps up at a gate")
	_expect(pace.gate_at(6.8) == 0 and pace.gate_at(7.5) == 1, "gates advance on a clock")
	_expect(pace.gate_at(16.0 / 2.22 + 32.0 / 2.71 + 0.2) == 2, "third gate starts after two phrases")
	var downbeats := [16, 48, 112, 208, 336, 528, 784]
	for i in downbeats.size():
		_expect(pace.gate_stone(i + 1) == downbeats[i], "gate %d opens on a downbeat" % [i + 1])
	_expect(pace.gate_stone(8) == 784 + 256, "later gates stay sixteen bars")
	_music()
	_drills()
	print("SMOKE OK" if _ok else "SMOKE FAILED")
	quit(0 if _ok else 1)


func _drills() -> void:
	var plain = Model.new()
	plain.setup(1)
	_expect(not plain.tutorial and plain.drill_mark < 0, "a normal run is not a drill")
	for kind in ["turn", "bomb", "line"]:
		var m = Model.new()
		m.setup(1, kind)
		var aim = null
		var guard := 0
		while m.alive and not m.drill_passed() and guard < 80000:
			guard += 1
			m.clear_hazards()
			if not m.hopping:
				if aim == null or m.lat * aim.exit > 0.0:
					aim = m.next_corner(m.pz - 0.2)
				if aim != null and m.lat * aim.exit < 0.0:
					var target: float = aim.z
					if m.pz < target and m.pz + m.speed * 0.004 >= target:
						m.flip()
			m.step(0.004)
		_expect(m.alive and m.drill_passed(), "drill %s clears (alive=%s reason=%s)" % [kind, m.alive, m.death_reason])


func _scripted_path() -> void:
	var m = Model.new()
	m.setup(1)
	var expect := [0.0, 1.0, 2.0, 1.0, 0.0, -1.0, 0.0, 1.0]
	for i in expect.size():
		var p = m.platforms[i]
		_expect(is_equal_approx(p.x, expect[i]) and is_equal_approx(p.z, float(i)), "stone %d at (%s, %s)" % [i, p.x, p.z])
	_expect(m.platforms[2].corner and m.platforms[5].corner and m.platforms[7].corner, "scripted bends")
	_expect(not m.platforms[0].corner, "start is not a bend")


func _stable_seed() -> void:
	var a = Model.new()
	var b = Model.new()
	a.setup(42)
	b.setup(42)
	var same := true
	for i in mini(a.platforms.size(), 12):
		if not is_equal_approx(a.platforms[i].x, b.platforms[i].x):
			same = false
	_expect(same, "same seed, same stones")


func _idle_is_late() -> void:
	var m = Model.new()
	m.setup(1)
	var guard := 0
	while m.alive and guard < 20000:
		guard += 1
		m.step(0.004)
	_expect(not m.alive and m.cleared < 6, "standing still falls quickly (cleared=%d)" % m.cleared)
	_expect(m.death_reason == "late", "no tap reads as too late (%s)" % m.death_reason)


func _instant_flip_is_early() -> void:
	var m = Model.new()
	m.setup(1)
	m.flip()
	var guard := 0
	while m.alive and guard < 20000:
		guard += 1
		m.step(0.004)
	_expect(not m.alive and m.cleared < 4, "opening flip falls (cleared=%d)" % m.cleared)
	_expect(m.death_reason == "early", "opening flip reads as too soon (%s)" % m.death_reason)


func _multiplier_resets() -> void:
	var m = Model.new()
	m.setup(3)
	var aim = null
	var guard := 0
	while m.alive and m.combo < 3 and guard < 80000:
		guard += 1
		m.clear_hazards()
		if not m.hopping:
			if aim == null or m.lat * aim.exit > 0.0:
				aim = m.next_corner(m.pz - 0.2)
			if aim != null and m.lat * aim.exit < 0.0:
				var target: float = aim.z
				if m.pz < target and m.pz + m.speed * 0.004 >= target:
					m.flip()
		m.step(0.004)
	_expect(m.alive and m.multiplier() >= 4, "three perfects reach ×4 (×%d)" % m.multiplier())
	aim = null
	var streak: int = m.combo
	guard = 0
	while m.alive and m.combo == streak and guard < 80000:
		guard += 1
		m.clear_hazards()
		if not m.hopping:
			if aim == null or m.lat * aim.exit > 0.0:
				aim = m.next_corner(m.pz - 0.2)
			if aim != null and m.lat * aim.exit < 0.0:
				var late: float = aim.z + 0.55
				if m.pz < late and m.pz + m.speed * 0.004 >= late:
					m.flip()
		m.step(0.004)
	_expect(m.alive and m.multiplier() == 1, "a missed perfect resets to ×1 (alive=%s ×%d)" % [m.alive, m.multiplier()])


func _bot(seed: int, n: int, bias: float, do_flip: bool):
	var m = Model.new()
	m.setup(seed)
	var aim = null
	var guard := 0
	while m.alive and m.cleared < n and guard < 300000:
		guard += 1
		m.clear_hazards()
		if do_flip and not m.hopping:
			if aim == null or m.lat * aim.exit > 0.0:
				aim = m.next_corner(m.pz - 0.2)
			if aim != null and m.lat * aim.exit < 0.0:
				var target: float = aim.z + bias
				if m.pz < target and m.pz + m.speed * 0.004 >= target:
					m.flip()
		m.step(0.004)
	return m


func _forks() -> void:
	var m = Model.new()
	m.setup(1)
	m._ensure(400.0)
	var forks := 0
	var gate_hit := false
	for p in m.platforms:
		if p.alt == null:
			continue
		forks += 1
		var arm = p.alt
		_expect(is_equal_approx(arm.z, p.z), "the other arm shares the beat")
		if p.gate_to > 0 or arm.gate_to > 0:
			gate_hit = true
	_expect(forks > 4, "forks show up along the run (%d)" % forks)
	_expect(not gate_hit, "a gate stone is never on an arm")
	# The join is the beat after the last arm stone of a fork. Both arms end on it.
	var joined := 0
	for i in range(1, m.platforms.size()):
		var prev = m.platforms[i - 1]
		var here = m.platforms[i]
		if prev.alt != null and here.alt == null and here.turn_from != 0.0:
			var arm = prev.alt
			var stay_step := Vector2(here.x - prev.x, here.z - prev.z)
			var steer_step := Vector2(here.x - arm.x, here.z - arm.z)
			_expect(is_equal_approx(stay_step.y, 1.0) and is_equal_approx(steer_step.y, 1.0), "both arms step onto the join")
			_expect(is_equal_approx(absf(stay_step.x), 1.0) and is_equal_approx(absf(steer_step.x), 1.0), "both arms meet from opposite sides")
			joined += 1
	_expect(joined > 0, "the arms meet (%d)" % joined)
	_gem_score()
	_choice_perfect()
	_ride_gem()


func _gem_stone(color: int):
	var p = Model.Platform.new()
	p.gem = true
	p.gem_color = color
	p.r = 1.1
	return p


func _gem_score() -> void:
	var m = Model.new()
	m.setup(2)
	var base: int = m.score
	m._award(_gem_stone(0), [])
	_expect(m.score == base + Model.GEM_SCORE + 1, "a gem is a flat +50 (%d)" % m.score)
	_expect(m.gem_kinds_filled() == 1, "the first color fills a socket")
	base = m.score
	m._award(_gem_stone(0), [])
	_expect(m.score == base + Model.GEM_SCORE + 1, "the same color pays +50 again")
	_expect(m.gem_kinds_filled() == 1, "the same color does not fill a second socket")
	for c in range(1, Model.GEM_KINDS - 1):
		m._award(_gem_stone(c), [])
	_expect(m.gem_kinds_filled() == Model.GEM_KINDS - 1, "six colors sit in the row")
	base = m.score
	m._award(_gem_stone(Model.GEM_KINDS - 1), [])
	_expect(m.score == base + Model.GEM_SCORE + Model.SET_SCORE + 1, "a full set pays +1000 (%d)" % (m.score - base))
	_expect(m.gem_kinds_filled() == 0, "the set empties the row")


func _fork_decision(m) -> RunModel.Platform:
	for i in range(1, m.platforms.size()):
		if m.platforms[i].alt != null:
			return m.platforms[i - 1]
	return null


func _choice_perfect() -> void:
	var m = Model.new()
	m.setup(4)
	m._ensure(80.0)
	var decision: RunModel.Platform = _fork_decision(m)
	m.px = decision.x
	m.pz = decision.z
	m.lat = decision.lat
	m.flip()
	var events: Array = []
	m._award(decision, events)
	var perfect := false
	for event in events:
		if str(event["type"]) == "perfect":
			perfect = true
	_expect(perfect and m.perfects == 1, "a centered steer is a perfect")
	var wide = Model.new()
	wide.setup(4)
	wide._ensure(80.0)
	var again: RunModel.Platform = _fork_decision(wide)
	wide.px = again.x + 0.62
	wide.pz = again.z
	wide.lat = again.lat
	wide.combo = 4
	wide.flip()
	wide._award(again, [])
	_expect(wide.perfects == 0 and wide.combo == 0, "a wide steer is not a perfect")
	var stay = Model.new()
	stay.setup(4)
	stay._ensure(80.0)
	var held: RunModel.Platform = _fork_decision(stay)
	stay.px = held.x
	stay.pz = held.z
	stay.lat = held.lat
	stay.combo = 4
	stay._award(held, [])
	_expect(stay.perfects == 0 and stay.combo == 4, "staying straight keeps the streak")


func _ride_gem() -> void:
	var m = Model.new()
	m.setup(4)
	m._ensure(80.0)
	var steer := false
	var decision := -1.0
	var color := -1
	for p in m.platforms:
		if p.alt != null and (p.gem or p.alt.gem):
			decision = p.z - 1.0
			steer = p.alt.gem
			color = p.gem_color if p.gem else p.alt.gem_color
			break
	_expect(decision > 0.0 and color >= 0, "a gem sits on one arm")
	var took := false
	var aim = null
	var guard := 0
	var gained := 0
	while m.alive and m.pz < decision + 12.0 and guard < 80000:
		guard += 1
		m.clear_hazards()
		if m.hopping:
			pass
		elif steer and not took and m.pz < decision and m.pz + m.speed * 0.004 >= decision:
			m.flip()
			took = true
		else:
			var on_steer: bool = steer and (took or m.pz >= decision)
			if aim == null or m.lat * aim.exit > 0.0:
				aim = m.next_corner_on(m.pz - 0.2, on_steer)
			if aim != null and m.lat * aim.exit < 0.0:
				var target: float = aim.z
				if m.pz < target and m.pz + m.speed * 0.004 >= target:
					m.flip()
		var before: int = m.score
		m.step(0.004)
		if m.score - before >= Model.GEM_SCORE:
			gained += m.score - before
	_expect(m.alive, "the gem arm can be ridden (reason=%s z=%.1f)" % [m.death_reason, m.pz])
	_expect(gained >= Model.GEM_SCORE, "riding the gem arm pays +50 (%d)" % gained)


func _steer(m, limit_z: float, hop: bool, hold: bool) -> void:
	var aim = null
	var guard := 0
	while m.alive and m.pz < limit_z and guard < 200000:
		guard += 1
		m.clear_hazards(hop, hold)
		if not m.hopping:
			if aim == null or m.lat * aim.exit > 0.0:
				aim = m.next_corner(m.pz - 0.2)
			if aim != null and m.lat * aim.exit < 0.0:
				var target: float = aim.z
				if m.pz < target and m.pz + m.speed * 0.004 >= target:
					m.flip()
		m.step(0.004)


func _hazards() -> void:
	var early := 0
	var late := 0
	var bombs := 0
	var lines := 0
	var sample_seed := 0
	var sample_bomb := -1
	var sample_bomb_z := 0.0
	var sample_line_z := 0.0
	for s in range(1, 41):
		var m = Model.new()
		m.setup(s)
		while m.platforms.size() < 560:
			m._ensure(float(m.platforms.size()) + 40.0)
		var bad := false
		var local_bomb := -1
		var local_line := -1
		for i in m.platforms.size():
			var p = m.platforms[i]
			if p.bomb:
				bombs += 1
				if p.corner or p.choice or p.gem_color >= 0 or p.gate_to > 0 or p.alt != null:
					bad = true
				if i == 0 or i + 1 >= m.platforms.size():
					bad = true
				else:
					var takeoff = m.platforms[i - 1]
					var landing = m.platforms[i + 1]
					if takeoff.corner or takeoff.choice or landing.corner or landing.bomb or takeoff.bomb:
						bad = true
					if not is_equal_approx(takeoff.lat, p.lat) or not is_equal_approx(p.lat, landing.lat):
						bad = true
				if local_bomb < 0:
					local_bomb = i
			if p.line_id != 0 and p.line_at == 0:
				lines += 1
				if i + 2 >= m.platforms.size():
					bad = true
				else:
					var mid = m.platforms[i + 1]
					var end = m.platforms[i + 2]
					if mid.line_id != p.line_id or end.line_id != p.line_id or mid.line_at != 1 or end.line_at != 2:
						bad = true
					if p.bomb or mid.bomb or end.bomb or p.corner or mid.corner or end.corner:
						bad = true
					if p.choice or mid.choice or end.choice or p.alt != null or mid.alt != null:
						bad = true
					if p.gate_to > 0 or mid.gate_to > 0 or end.gate_to > 0:
						bad = true
					if not is_equal_approx(p.lat, mid.lat) or not is_equal_approx(mid.lat, end.lat):
						bad = true
				if local_line < 0:
					local_line = i
			if p.i < 16 and (p.bomb or (p.line_id != 0 and p.line_at == 0)):
				early += 1
			if p.i >= 528 and p.i < 544 and (p.bomb or (p.line_id != 0 and p.line_at == 0)):
				late += 1
		if sample_bomb < 0 and local_bomb >= 0 and local_line >= 0:
			sample_seed = s
			sample_bomb = local_bomb
			sample_bomb_z = m.platforms[local_bomb].z
			sample_line_z = m.platforms[local_line].z
		_expect(not bad, "seed %d places hazards where they can be cleared" % s)
	_expect(bombs > 0 and lines > 0, "both hazards appear (%d bombs, %d lines)" % [bombs, lines])
	_expect(late > early, "later gates carry more hazards (%d early, %d late)" % [early, late])
	_expect(sample_bomb >= 0, "a run has both a bomb and a light line")
	var missed = Model.new()
	missed.setup(sample_seed)
	var bomb_z := sample_bomb_z
	_steer(missed, bomb_z + 0.4, false, true)
	_expect(not missed.alive and missed.death_reason == "bomb", "missing a bomb ends the run (%s z=%.1f)" % [missed.death_reason, missed.pz])
	var hopped = Model.new()
	hopped.setup(sample_seed)
	var heading := 0.0
	var armed := false
	var guard := 0
	while hopped.alive and not armed and hopped.pz < bomb_z and guard < 200000:
		guard += 1
		hopped.clear_hazards(false, true)
		if hopped._bomb_window() != null:
			heading = hopped.lat
			armed = hopped.press() == "hop"
			break
		if not hopped.hopping:
			var aim = hopped.next_corner(hopped.pz - 0.2)
			if aim != null and hopped.lat * aim.exit < 0.0:
				var target: float = aim.z
				if hopped.pz < target and hopped.pz + hopped.speed * 0.004 >= target:
					hopped.flip()
		hopped.step(0.004)
	_expect(armed and hopped.hopping and is_equal_approx(hopped.lat, heading), "a hop does not change heading")
	_steer(hopped, bomb_z + 2.0, true, true)
	_expect(hopped.alive and is_equal_approx(hopped.lat, heading), "the hop lands on the far stone (reason=%s)" % hopped.death_reason)
	var released = Model.new()
	released.setup(sample_seed)
	while released.platforms.size() < 560:
		released._ensure(float(released.platforms.size()) + 40.0)
	var line_i := -1
	for i in released.platforms.size():
		var stone = released.platforms[i]
		if stone.line_id != 0 and stone.line_at == 0:
			line_i = i
			break
	_expect(line_i >= 0, "the sample run has a light line")
	if line_i < 0:
		return
	var line_z := sample_line_z
	released = Model.new()
	released.setup(sample_seed)
	guard = 0
	while released.alive and released.line_hold == 0 and released.pz < line_z + 1.5 and guard < 200000:
		guard += 1
		released.clear_hazards(true, true)
		if not released.hopping:
			var aim2 = released.next_corner(released.pz - 0.2)
			if aim2 != null and released.lat * aim2.exit < 0.0:
				var target2: float = aim2.z
				if released.pz < target2 and released.pz + released.speed * 0.004 >= target2:
					released.flip()
		released.step(0.004)
	_expect(released.alive and released.line_hold != 0 and released.pz < released.line_end_z - 0.7, "the line is held from its first stone")
	released.set_holding(false)
	released.step(0.004)
	_expect(not released.alive and released.death_reason == "line", "letting go early ends the run (%s)" % released.death_reason)
	var skipped = Model.new()
	skipped.setup(sample_seed)
	_steer(skipped, line_z + 2.2, true, false)
	_expect(not skipped.alive and skipped.death_reason == "line", "riding a line without holding ends the run (%s)" % skipped.death_reason)


func _music() -> void:
	var a = Audio.new()
	_expect(a.bar_count() == 7 and a.bar_length() == 16, "seven bars of 16 steps")
	_expect(a.drums_at(0, 0) != a.drums_at(0, 1), "gate 1 and gate 2 differ")
	_expect((a.drums_at(0, 0) & 1) != 0, "first stone of gate 1 is a kick")
	_expect((a.drums_at(4, 2) & 1) != 0 and (a.drums_at(4, 2) & 8) != 0, "clap bar step 4 is kick and clap")
	_expect(a.bass_at(0, 0) > 0.0 and a.bass_at(2, 0) > a.bass_at(0, 0), "bass sits on the kick and higher on the offbeat")
	_expect(a.bass_at(0, 1) != a.bass_at(8, 1), "second gate's bass moves")
	_expect(a.variation_for(6) == 0 and a.variation_for(7) != 0, "the pattern changes again after the last speed")
	a.mood = "title"
	a.enabled = true
	a._run_title(1.0)
	var first_step: int = a._title_step
	a._run_title(1.0)
	_expect(a._title_step == first_step + 1, "a long frame does not dump extra beats")
	a._bass_amp = 0.4
	a._pending.append({"wait": 1.0, "f": 100.0, "dur": 0.1, "g": 0.1, "slide": 0.0})
	a.begin_run()
	_expect(a.mood == "play" and a._pending.is_empty(), "the run cuts the menu notes")
	_expect(not a._title_live and is_equal_approx(a._bass_amp, 0.10), "the run opens on the downbeat bass")
	var kick := false
	for v in a._voices:
		if str(v.kind) == "tone" and absf(float(v.f) - 156.0) < 1.0:
			kick = true
	_expect(kick, "the run opens on the kick")
	a.line_begin()
	_expect(a._line_on, "a hold line starts its tone")
	a.line_clear()
	_expect(not a._line_on, "the clear note ends the hold tone")
	var clear := false
	for v2 in a._voices:
		if str(v2.kind) == "tone" and absf(float(v2.f) - 740.0) < 1.0:
			clear = true
	_expect(clear, "the line ends on its success note")
	a.line_begin()
	a.die()
	_expect(not a._line_on, "dying cuts the hold tone")


func _expect(cond: bool, msg: String) -> void:
	if cond:
		print("ok  ", msg)
	else:
		_ok = false
		push_error("FAIL " + msg)
		print("FAIL ", msg)
