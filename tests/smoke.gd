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
	_expect(is_equal_approx(pace.speed_at(1.0), pace.speed_at(6.8)), "speed holds inside a gate")
	_expect(pace.speed_at(7.5) > pace.speed_at(6.8) + 0.2, "speed steps up at a gate")
	_expect(pace.gate_at(6.8) == 0 and pace.gate_at(7.5) == 1, "gates advance on a clock")
	_expect(pace.gate_at(16.0 / 2.22 + 32.0 / 2.71 + 0.2) == 2, "third gate starts after two phrases")
	var downbeats := [16, 48, 112, 208, 336, 528, 784]
	for i in downbeats.size():
		_expect(pace.gate_stone(i + 1) == downbeats[i], "gate %d opens on a downbeat" % [i + 1])
	_expect(pace.gate_stone(8) == 784 + 256, "later gates stay sixteen bars")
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


func _multiplier_resets() -> void:
	var m = Model.new()
	m.setup(3)
	var aim = null
	var guard := 0
	while m.alive and m.combo < 3 and guard < 80000:
		guard += 1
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
	_expect((a.drums_at(0, 0) & 1) != 0, "first stone of gate 1 is a kick")
	_expect((a.drums_at(4, 2) & 1) != 0 and (a.drums_at(4, 2) & 8) != 0, "third gate backbeat is kick and clap")
	_expect(a.bass_at(0, 0) == 0.0 and a.bass_at(2, 0) > 0.0, "bass pumps on the offbeat")
	_expect(a.bass_at(2, 1, 0) != a.bass_at(7, 1, 0), "the bass answers with the fifth")
	_expect(a.bass_at(2, 0, 0) != a.bass_at(2, 0, 1), "the chord changes on the next bar")
	_expect(a.arp_at(0, 0, 0) > 0.0 and a.arp_at(2, 0, 0) == 0.0, "arp sits on the beat")
	_expect(a.lead_at(2, 0) == 0.0 and a.lead_at(2, 1, 0) > 0.0, "lead enters on the second gate")
	_expect(a.lead_at(2, 1, 0) != a.lead_at(2, 1, 1), "lead follows the chord")
	_expect(a.pad_gain(0) == 0.0 and a.pad_gain(1) > 0.0, "pad swells in after the intro")
	_expect(not a.stab_at(4, 1) and a.stab_at(4, 2), "chord stab arrives with the third gate")
	_expect(a.variation_for(6) == 0 and a.variation_for(7) != 0, "the pattern changes again after the last speed")
	a.mood = "title"
	a.enabled = true
	a._run_title(1.0)
	var first_step: int = a._title_step
	a._run_title(1.0)
	_expect(a._title_step == first_step + 1, "a long frame does not dump extra beats")
	a._bass_amp = 0.4
	a._pad_amp = 0.2
	a._pending.append({"wait": 1.0, "f": 100.0, "dur": 0.1, "g": 0.1, "slide": 0.0, "harm": 0.0, "curve": 1.0})
	a.begin_run()
	_expect(a.mood == "play" and a._pending.is_empty(), "the run cuts the menu notes")
	_expect(a._pad_amp == 0.0 and a._bass_amp == 0.0 and not a._title_live, "the menu tone is gone at the downbeat")
	var kick := false
	for v in a._voices:
		if str(v.kind) == "tone" and absf(float(v.f) - 156.0) < 1.0:
			kick = true
	_expect(kick, "the run opens on the kick")


func _expect(cond: bool, msg: String) -> void:
	if cond:
		print("ok  ", msg)
	else:
		_ok = false
		push_error("FAIL " + msg)
		print("FAIL ", msg)
