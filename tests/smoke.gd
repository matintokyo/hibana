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
	_expect(clean.gems > 0, "gems collected (%d)" % clean.gems)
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
	_expect(is_equal_approx(pace.speed_at(1.0), pace.speed_at(9.5)), "speed holds inside a gate")
	_expect(pace.speed_at(10.2) > pace.speed_at(9.5) + 0.2, "speed steps up at a gate")
	_expect(pace.gate_at(9.5) == 0 and pace.gate_at(10.2) == 1, "gates advance on a clock")
	_expect(pace.gate_at(10.0 + 14.0 + 1.0) == 2, "second gate lasts longer")
	_music()
	print("SMOKE OK" if _ok else "SMOKE FAILED")
	quit(0 if _ok else 1)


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


func _bot(seed: int, n: int, bias: float, do_flip: bool):
	var m = Model.new()
	m.setup(seed)
	var aim = null
	var guard := 0
	while m.alive and m.cleared < n and guard < 300000:
		guard += 1
		if do_flip:
			if aim == null or m.lat * aim.exit > 0.0:
				aim = m.next_corner(m.pz - 0.2)
			if aim != null and m.lat * aim.exit < 0.0:
				var target: float = aim.z + bias
				if m.pz < target and m.pz + m.speed * 0.004 >= target:
					m.flip()
		m.step(0.004)
	return m


func _music() -> void:
	var a = Audio.new()
	_expect(a.bar_count() == 7 and a.bar_length() == 16, "seven bars of 16 steps")
	_expect(a.drums_at(0, 0) != a.drums_at(0, 1), "gate 1 and gate 2 differ")
	# Minimal bar, step 0 is the kick. The with-clap bar puts a clap on step 4.
	_expect((a.drums_at(0, 0) & 1) != 0, "first stone of gate 1 is a kick")
	_expect((a.drums_at(4, 2) & 1) != 0 and (a.drums_at(4, 2) & 8) != 0, "clap bar step 4 is kick and clap")
	_expect(a.bass_at(0, 0) > 0.0 and a.bass_at(2, 0) > a.bass_at(0, 0), "bass sits on the kick and higher on the offbeat")
	_expect(a.bass_at(0, 1) != a.bass_at(8, 1), "second gate's bass moves")
	_expect(a.variation_for(6) == 0 and a.variation_for(7) != 0, "the pattern changes again after the last speed")


func _expect(cond: bool, msg: String) -> void:
	if cond:
		print("ok  ", msg)
	else:
		_ok = false
		push_error("FAIL " + msg)
		print("FAIL ", msg)
