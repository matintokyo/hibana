extends Node2D

## Hibana. One tap veers the spark. Stay on the stones, outrun your best.

const PIX_X := 64.0
const PIX_Z := 40.0
const CREAM := Color("F6F1E7")
const GOLD := Color("F0D69C")
const MUTED := Color("B7C0D0")
const ROSE := Color("FFB089")
const CYAN := Color("B8F4FF")
## Pearl, gold, rose, tide, violet, ember, jade. White crystal, tinted.
const GEM_COLORS: Array[Color] = [
	Color("F6F1E7"),
	Color("F0D69C"),
	Color("FFB089"),
	Color("9EE7E0"),
	Color("D7B6F5"),
	Color("FF9A62"),
	Color("8FCB9B"),
]

const ACTS := [
	{
		"sky_top": Color("0B1224"),
		"sky_bottom": Color("06070E"),
		"moon": Color("F4EEE2"),
		"glow": Color("7896D6"),
		"edge": Color("F0D69C"),
		"ridge_far": Color("243656"),
		"ridge_near": Color("101624"),
		"mist": Color("9AADD0"),
	},
	{
		"sky_top": Color("071820"),
		"sky_bottom": Color("050E12"),
		"moon": Color("D9F6F0"),
		"glow": Color("4EC8C0"),
		"edge": Color("B8F0E4"),
		"ridge_far": Color("12343A"),
		"ridge_near": Color("081416"),
		"mist": Color("8ED0C8"),
	},
	{
		"sky_top": Color("140C22"),
		"sky_bottom": Color("090610"),
		"moon": Color("F0E2FF"),
		"glow": Color("A878DC"),
		"edge": Color("E4C8FF"),
		"ridge_far": Color("2A1844"),
		"ridge_near": Color("120818"),
		"mist": Color("C0A8E0"),
	},
	{
		"sky_top": Color("1C0C0E"),
		"sky_bottom": Color("0C0708"),
		"moon": Color("FFE2CC"),
		"glow": Color("FF7840"),
		"edge": Color("FFC090"),
		"ridge_far": Color("3A1814"),
		"ridge_near": Color("160A0A"),
		"mist": Color("E0A090"),
	},
]

enum Phase { TITLE, PLAY, DYING, OVER, PAUSED, TUTORIAL, SCORES }

const LESSONS: Array[Dictionary] = [
	{
		"title": "The spark",
		"body": "The spark runs along the stones. One tap veers it to the other side.\n\nStay on the stones. Fall off and the run ends.",
		"next": "Next",
	},
	{
		"title": "Bends",
		"body": "Tap when the spark is at the middle of the bend.\n\nToo early and it falls off. Too late and it misses the turn.",
		"next": "Next",
	},
	{
		"title": "Score",
		"body": "Each stone scores 1 × your multiplier. The multiplier starts at ×1.\n\nA Perfect is a tap when the spark is at the middle of a bend. It adds 1 to the multiplier. Five Perfects in a row is a Blaze.\n\nA tap too early or too late, or a bend you miss, sets the multiplier back to ×1.",
		"next": "Next",
	},
	{
		"title": "Bonuses",
		"body": "A lantern bend scores 3 × the multiplier. A gem scores 50, and that 50 is not multiplied. All seven colors score 1000 more, then the set clears.\n\nA gate makes the track faster. It does not add points.",
		"next": "Next",
	},
	{
		"title": "Bombs",
		"body": "A red seal is a bomb. Tap on the stone before it and the spark hops over.\n\nLand on the bomb and the run ends.",
		"next": "Next",
	},
	{
		"title": "Hold & Release",
		"body": "A Hold & Release line is a chevron, a shaft, and a ring, cut into three stones.\n\nPress on the chevron and keep holding through the shaft. Release on the ring.\n\nLet go early, or pass the chevron without holding, and the line breaks.",
		"next": "Practice",
	},
]

const MONTHS: PackedStringArray = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]

var state := Phase.TITLE
var model: RunModel
var audio: AudioDirector

var time := 0.0
var cam_x := 0.0
var cam_z := 0.0
var cam_zoom := 0.75
var anchor_y := 0.72
var trauma := 0.0
var shake := Vector2.ZERO
var flash_a := 0.0
var dim_a := 0.0
var score_punch := 1.0
var spark_stretch := 0.0
var spark_draw := Vector2.ZERO
var spark_vel := Vector2.ZERO
var dying_t := 0.0
var flip_lock := 0.0
var tap_frame := -1

var best := 0
var taught := false
var taught_jump := false
var taught_hold := false
var runs := 0
var scores: Array = []
var drill := ""
var lesson := 0
var lesson_done := false
var drill_wait := 0.0
var drill_retry := 0.0
var away := false
var final_score := 0
var final_reason := ""
var final_perfects := 0
var final_gate := 1
var set_left := 0.0
var socket_glint: Array[float] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
var socket_at: Array[Vector2] = []
var catches: Array = []
var showed_new := false

var ignite := {}
var trail_world: Array[Vector2] = []
var trail_clock := 0.0
var bits: Array = []
var waves: Array = []
var pool: Array = []
var engrave_grooves: Array[EngravePlate] = []
var engrave_inlays: Array[EngravePlate] = []
var engrave_mul: CanvasItemMaterial
var motes: Array = []
var next_corner_id := -1
var act_now: Dictionary = {}

var shot := false
var shot_frame := 0
var shot_dir := "/tmp/hibana-shots"
var _aim: RunModel.Platform = null

var stone_shader: Shader
var font_bold: Font
var font_med: Font
var font_title: Font
var tile_tex: Array[Texture2D] = []
var spark_tex: Texture2D
var glow_tex: Texture2D
var gem_tex: Texture2D
var bomb_tex: Texture2D
var bomb_clear_tex: Texture2D
var mote_tex: Texture2D
var ring_tex: Texture2D
var arch_tex: Array[Texture2D] = []
var shadow_tex: Texture2D
var ridge_far_tex: Texture2D
var ridge_near_tex: Texture2D
var mist_tex: Texture2D
var kanji_tex: Texture2D

var sky_rect: ColorRect
var sky_mat: ShaderMaterial
var world_view: SubViewport
var world_picture: TextureRect
var far_ridges: Array[Sprite2D] = []
var near_ridges: Array[Sprite2D] = []
var mist: Sprite2D
var tiles_root: Node2D
var arches_root: Node2D
var arches: Array[Node2D] = []
var trail: Line2D
var trail_core: Line2D
var spark: Sprite2D
var halo: Sprite2D
var coach_ring: Sprite2D
var bit_sprites: Array[Sprite2D] = []
var wave_sprites: Array[Sprite2D] = []

var hud: Control
var flash: ColorRect
var dimmer: ColorRect
var title_label: Label
var kanji: TextureRect
var title_hint: Label
var start_button: Button
var tutorial_button: Button
var scores_button: Button
var card_panel: Panel
var card_title: Label
var card_body: Label
var card_next: Button
var card_back: Button
var lesson_banner: Label
var lesson_menu: Button
var score_panel: Panel
var score_title: Label
var score_list: Label
var score_back: Button
var title_best: Label
var hud_score: Label
var hud_gate: Label
var hud_best: Label
var hud_combo: Label
var coach_label: Label
var coach_release: Label
var over_reason: Label
var over_new: Label
var over_score: Label
var over_best: Label
var over_meta: Label
var over_hint: Label
var socket_rings: Array[TextureRect] = []
var socket_gems: Array[TextureRect] = []
var catch_root: Node2D
var pause_label: Label
var pause_hint: Label
var floaters: Array = []
var floater_labels: Array[Label] = []
var _web_safe := Vector4.ZERO
var _web_dpr := 1.0
var _web_safe_frame := -1


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg == "--shot":
			shot = true
	var env_dir := OS.get_environment("HIBANA_SHOT_DIR")
	if env_dir != "":
		shot_dir = env_dir
	_load_textures()
	_build_world_view()
	_build_sky()
	_build_world()
	_warm_stone_shader()
	_build_hud()
	audio = AudioDirector.new()
	add_child(audio)
	_load_save()
	# The picture is the small design buffer. Labels stay on this viewport, so type stays sharp.
	if OS.has_feature("web"):
		Engine.max_fps = 60
	model = RunModel.new()
	model.setup(1)
	_snap_camera()


func _process(dt: float) -> void:
	_fit_world_view()
	dt = minf(dt, 0.034)
	time += dt
	flip_lock = maxf(0.0, flip_lock - dt)
	_update_anchor(dt)
	_update_shake(dt)
	if shot and state == Phase.PLAY:
		_assist(dt)
	if (state == Phase.PLAY or _drilling()) and not away:
		var events := model.step(dt)
		_consume(events)
		_trace(dt)
		if _drilling():
			_advance_drill(dt)
	elif state == Phase.DYING:
		_advance_death(dt)
	if state != Phase.DYING:
		_follow_camera(dt)
	act_now = _act()
	_apply_act()
	_update_backdrop()
	_update_tiles()
	_update_hold_marks()
	_update_arches()
	_update_spark(dt)
	_update_trail()
	_update_fx(dt)
	_update_floaters(dt)
	_update_hud(dt)
	_sync_audio()
	if shot:
		_shot_tick()


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		var key := event as InputEventKey
		if key.keycode == KEY_ESCAPE:
			if state == Phase.TUTORIAL or state == Phase.SCORES:
				_show_title()
			elif state == Phase.PLAY:
				state = Phase.PAUSED
			elif state == Phase.PAUSED:
				state = Phase.PLAY
			return
	var edge := _hold_edge(event)
	if edge < 0:
		return
	get_viewport().set_input_as_handled()
	if edge == 0:
		if (state == Phase.PLAY or _drilling()) and model != null:
			model.set_holding(false)
		return
	if tap_frame == Engine.get_process_frames():
		return
	tap_frame = Engine.get_process_frames()
	_on_press()


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT:
		if state == Phase.PLAY:
			state = Phase.PAUSED
		elif _drilling():
			away = true
	elif what == NOTIFICATION_APPLICATION_FOCUS_IN:
		away = false


## 1 on the press, 0 on the release, -1 for anything else.
func _hold_edge(event: InputEvent) -> int:
	if event is InputEventMouseButton:
		var mouse := event as InputEventMouseButton
		if mouse.button_index != MOUSE_BUTTON_LEFT:
			return -1
		return 1 if mouse.pressed else 0
	if event is InputEventScreenTouch:
		return 1 if (event as InputEventScreenTouch).pressed else 0
	if event is InputEventKey:
		var key := event as InputEventKey
		if key.echo:
			return -1
		if key.keycode != KEY_SPACE and key.keycode != KEY_ENTER and key.keycode != KEY_UP and key.keycode != KEY_W:
			return -1
		return 1 if key.pressed else 0
	return -1


func _on_press() -> void:
	match state:
		Phase.OVER:
			_start_run()
		Phase.PAUSED:
			state = Phase.PLAY
		Phase.PLAY:
			_try_action()
		Phase.TUTORIAL:
			if drill != "":
				_try_action()
			else:
				_on_card_next()
		Phase.DYING, Phase.TITLE, Phase.SCORES:
			pass


func _try_action() -> void:
	model.set_holding(true)
	var kind := model.press()
	if kind == "flip":
		if flip_lock > 0.0:
			model.cancel_flip()
			return
		flip_lock = 0.055
		audio.tap()
		spark_stretch = 0.1
	elif kind == "hop":
		spark_stretch = 0.18
	elif kind == "line":
		spark_stretch = 0.08
		audio.line_begin()


func _start_run() -> void:
	if model.tutorial:
		model.setup(_fresh_seed())
		_clear_trail()
		ignite.clear()
		_clear_floaters()
		_snap_camera()
	drill = ""
	lesson_done = false
	state = Phase.PLAY
	runs += 1
	flash_a = maxf(flash_a, 0.12)
	# Cut the menu phrase. The stone you are standing on is the downbeat.
	audio.begin_run()
	_write_save()


func _consume(events: Array) -> void:
	for event in events:
		var kind: String = event["type"]
		match kind:
			"land":
				audio.on_stone(int(event["index"]), model.gate)
				ignite[event["index"]] = 1.0
				spark_stretch = maxf(spark_stretch, 0.12)
				score_punch = maxf(score_punch, 1.06)
				if bool(event["corner"]) and not taught:
					taught = true
					_write_save()
			"perfect":
				audio.perfect(int(event["combo"]))
				score_punch = maxf(score_punch, 1.18)
				trauma = maxf(trauma, 0.16)
				flash_a = maxf(flash_a, 0.06)
				_floater("PERFECT", _project(event["x"], event["z"]) + Vector2(0, -34), GOLD, 26)
				_burst(_project(event["x"], event["z"]), 8, GOLD, 110.0)
				_wave(_project(event["x"], event["z"]), GOLD)
			"near":
				trauma = maxf(trauma, 0.34)
				_floater("CLOSE", _project(event["x"], event["z"]) + Vector2(0, -28), ROSE, 22)
			"gem":
				var color_i := int(event["color"])
				var tint: Color = GEM_COLORS[color_i]
				var at := _project(float(event["x"]), float(event["z"]))
				audio.gem()
				score_punch = maxf(score_punch, 1.12)
				_floater("+50", at + Vector2(0, -42), tint, 24)
				_burst(at, 7, tint, 90.0)
				if bool(event["fresh"]):
					_catch_gem(at, color_i)
				else:
					socket_glint[color_i] = 1.0
				if bool(event["set"]):
					audio.gem_set()
					set_left = 1.15
					score_punch = maxf(score_punch, 1.28)
					flash_a = maxf(flash_a, 0.22)
					trauma = maxf(trauma, 0.2)
					_floater("+1000", at + Vector2(0, -78), GOLD, 34)
					for i in GEM_COLORS.size():
						_burst(at, 3, GEM_COLORS[i], 140.0)
			"hop":
				audio.hop()
				spark_stretch = maxf(spark_stretch, 0.16)
				if not taught_jump:
					taught_jump = true
					_write_save()
			"line":
				audio.line_clear()
				score_punch = maxf(score_punch, 1.08)
				if not taught_hold:
					taught_hold = true
					_write_save()
			"lantern":
				audio.lantern()
				score_punch = maxf(score_punch, 1.14)
				_floater("+2", _project(event["x"], event["z"]) + Vector2(0, -18), GOLD, 24)
			"gate":
				var n := int(event["gate"])
				var edge: Color = ACTS[model.gate % ACTS.size()]["edge"]
				flash_a = maxf(flash_a, 0.14)
				score_punch = maxf(score_punch, 1.1)
				audio.gate()
				_floater("GATE %d" % n, _project(float(event.get("x", model.px)), float(event.get("z", model.pz))) + Vector2(0, -78), edge, 28)
			"blaze":
				audio.blaze()
				score_punch = maxf(score_punch, 1.26)
				flash_a = maxf(flash_a, 0.18)
				trauma = maxf(trauma, 0.26)
				_floater("BLAZE", _project(event["x"], event["z"]) + Vector2(0, -54), Color("FFE1B0"), 32)
			"die":
				_begin_death()


func _begin_death() -> void:
	if _drilling():
		if model.drill_passed():
			_next_drill()
		else:
			_fail_drill()
		return
	if state == Phase.DYING or state == Phase.OVER:
		return
	state = Phase.DYING
	dying_t = 0.0
	final_score = model.score
	final_reason = model.death_reason
	final_perfects = model.perfects
	final_gate = model.gate + 1
	spark_draw = spark.position
	var dir := Vector2(model.lat * PIX_X, -PIX_Z).normalized()
	spark_vel = dir * 80.0
	trauma = 0.92
	flash_a = 0.62
	audio.mood = "die"
	audio.die()
	_burst(spark.position, 26, Color("FFB060"), 220.0)
	_burst(spark.position, 10, CREAM, 90.0)


func _advance_death(dt: float) -> void:
	dying_t += dt
	if dying_t > 0.06:
		spark_vel.y += 980.0 * dt
		spark_draw += spark_vel * dt
	if dying_t >= 0.70:
		_reveal()


func _reveal() -> void:
	var previous := best
	if final_score > 0:
		_record_score(final_score)
	showed_new = final_score > previous and final_score > 0
	_write_save()
	if showed_new:
		audio.fanfare()
	model.setup(_fresh_seed())
	_clear_trail()
	ignite.clear()
	_aim = null
	anchor_y = 0.46
	_snap_camera()
	state = Phase.OVER
	flash_a = maxf(flash_a, 0.22)


func _assist(dt: float) -> void:
	model.clear_hazards()
	if model.hopping:
		return
	if _aim == null or model.lat * _aim.exit > 0.0:
		_aim = model.next_corner(model.pz - 0.25)
	if _aim == null or model.lat * _aim.exit > 0.0:
		return
	var target := _aim.z
	if model.pz < target and model.pz + model.speed * maxf(dt, 0.012) >= target:
		model.flip()


func _shot_tick() -> void:
	shot_frame += 1
	if shot_frame == 24:
		_grab("title")
		_start_run()
	elif shot_frame == 360:
		_grab("play")
	elif shot_frame == 364 and state == Phase.PLAY:
		model.death_reason = "late"
		_begin_death()
	elif shot_frame == 620:
		_grab("over")
		get_tree().quit()


func _grab(which: String) -> void:
	var image := get_viewport().get_texture().get_image()
	DirAccess.make_dir_recursive_absolute(shot_dir)
	var path := "%s/shot_%s.png" % [shot_dir, which]
	var err := image.save_png(path)
	print("shot ", path, " err=", err, " size=", image.get_size())


func _update_shake(dt: float) -> void:
	trauma = maxf(0.0, trauma - dt * 1.65)
	var mag := trauma * trauma * 18.0
	shake = Vector2(randf_range(-1.0, 1.0), randf_range(-1.0, 1.0)) * mag


func _update_anchor(dt: float) -> void:
	if state == Phase.DYING:
		return
	var target := 0.62
	if state == Phase.TITLE:
		target = 0.64
	elif state == Phase.TUTORIAL and drill == "":
		target = 0.70
	elif state == Phase.OVER or state == Phase.SCORES:
		target = 0.46
	anchor_y = lerpf(anchor_y, target, 1.0 - exp(-5.0 * dt))


func _follow_camera(dt: float) -> void:
	var kx := 1.0 - exp(-9.0 * dt)
	var kz := 1.0 - exp(-7.5 * dt)
	cam_x = lerpf(cam_x, model.px, kx)
	cam_z = lerpf(cam_z, model.pz + 0.25, kz)
	var target := _desired_zoom()
	# Pull back quickly enough to keep a wide bend on screen, then return slowly.
	var rate := 2.4 if target < cam_zoom else 0.7
	cam_zoom = lerpf(cam_zoom, target, 1.0 - exp(-rate * dt))


func _snap_camera() -> void:
	cam_x = model.px
	cam_z = model.pz + 0.25
	cam_zoom = _desired_zoom()


func _desired_zoom() -> float:
	var fit := _zoom_to_fit()
	if fit >= 0.71:
		return 0.75
	return maxf(fit, 0.60)


func _zoom_to_fit() -> float:
	var vp := get_viewport_rect().size
	var half := vp.x * 0.5 - 28.0
	var max_dx := 1.2
	var last := mini(model.platforms.size() - 1, model.next_index + 8)
	for i in range(maxi(0, model.next_index - 1), last + 1):
		var p: RunModel.Platform = model.platforms[i]
		max_dx = maxf(max_dx, absf(p.x - model.px))
		if p.alt != null:
			max_dx = maxf(max_dx, absf((p.alt as RunModel.Platform).x - model.px))
	var need := max_dx * PIX_X + 80.0
	return half / maxf(need, 1.0)


func _project(x: float, z: float) -> Vector2:
	var vp := get_viewport_rect().size
	var anchor := Vector2(vp.x * 0.5, vp.y * anchor_y)
	return Vector2(
		(x - cam_x) * PIX_X * cam_zoom + anchor.x + shake.x,
		-(z - cam_z) * PIX_Z * cam_zoom + anchor.y + shake.y
	)


func _sky_cutoff() -> float:
	if state == Phase.TITLE or state == Phase.SCORES or (state == Phase.TUTORIAL and drill == ""):
		return 0.30
	if state == Phase.PLAY or state == Phase.PAUSED or state == Phase.DYING or _drilling():
		return 0.15
	return 0.04


func _act() -> Dictionary:
	return ACTS[model.gate % ACTS.size()]


func _apply_act() -> void:
	var act := act_now
	sky_mat.set_shader_parameter("sky_top", act["sky_top"])
	sky_mat.set_shader_parameter("sky_bottom", act["sky_bottom"])
	sky_mat.set_shader_parameter("moon_color", act["moon"])
	sky_mat.set_shader_parameter("glow_color", act["glow"])
	var drift := 0.86 + sin(time * 0.05) * 0.008
	sky_mat.set_shader_parameter("moon_center", Vector2(drift, 0.072))
	sky_mat.set_shader_parameter("moon_radius", 0.019)
	sky_mat.set_shader_parameter("grain_amt", 0.008)


func _update_backdrop() -> void:
	var vp := get_viewport_rect().size
	var act := act_now
	sky_rect.size = vp
	var near_h := vp.y * 0.52
	var far_h := vp.y * 0.40
	_place_ridges(near_ridges, ridge_near_tex, vp.y - near_h, 30.0, act["ridge_near"], near_h)
	_place_ridges(far_ridges, ridge_far_tex, vp.y - near_h - vp.y * 0.10, 16.0, act["ridge_far"], far_h)
	mist.position = Vector2(vp.x * 0.5 + sin(time * 0.15) * 12.0, vp.y * 0.82)
	var mw := vp.x / maxf(1.0, mist_tex.get_width()) * 1.35
	mist.scale = Vector2(mw, 0.62)
	var mist_c: Color = act["mist"]
	mist.modulate = Color(mist_c.r, mist_c.g, mist_c.b, 0.16)
	for mote in motes:
		var x := float(mote["x"]) + float(mote["sp"]) * get_process_delta_time()
		if x > 1.0:
			x -= 1.0
		mote["x"] = x
		var sprite: Sprite2D = mote["sprite"]
		var y := float(mote["y"]) + sin(time * 0.6 + float(mote["ph"])) * 0.008
		sprite.position = Vector2(x * vp.x, y * vp.y)
		sprite.scale = Vector2.ONE * float(mote["sc"])
		var tw := 0.65 + 0.35 * sin(time * 1.4 + float(mote["ph"]))
		sprite.modulate = Color(1.0, 0.93, 0.84, float(mote["a"]) * tw)


func _place_ridges(sprites: Array[Sprite2D], tex: Texture2D, y: float, parallax: float, tint: Color, height: float) -> void:
	var scale_y := height / maxf(1.0, tex.get_height())
	var width := tex.get_width() * scale_y
	var span := width - 8.0
	var scroll := fmod(cam_x * parallax, span)
	if scroll < 0.0:
		scroll += span
	for i in sprites.size():
		var sprite := sprites[i]
		sprite.scale = Vector2(scale_y, scale_y)
		sprite.modulate = tint
		sprite.position = Vector2(-scroll + span * float(i) - 24.0, y)


func _update_tiles() -> void:
	var act := act_now
	var base_i := model.gate % tile_tex.size()
	var blend := 0.0
	var corner := model.next_corner(model.pz - 0.05)
	next_corner_id = corner.i if corner != null else -1
	var first := maxi(0, model.next_index - 5)
	var last := mini(model.platforms.size() - 1, model.next_index + 13)
	var slot := 0
	for i in range(first, last + 1):
		if slot >= pool.size():
			break
		var stone: RunModel.Platform = model.platforms[i]
		_bind_tile(pool[slot], stone, act, base_i, blend)
		slot += 1
		if stone.alt != null and slot < pool.size():
			_bind_tile(pool[slot], stone.alt, act, base_i, blend)
			slot += 1
	for j in range(slot, pool.size()):
		(pool[j]["root"] as Node2D).visible = false
	var stale: Array = []
	for key in ignite.keys():
		ignite[key] = maxf(0.0, float(ignite[key]) - get_process_delta_time() * 2.6)
		if float(ignite[key]) <= 0.0:
			stale.append(key)
	for key in stale:
		ignite.erase(key)


func _bind_tile(view: Dictionary, p: RunModel.Platform, act: Dictionary, base_i: int, blend: float) -> void:
	var root: Node2D = view["root"]
	root.visible = true
	root.position = _project(p.x, p.z)
	var ahead := p.z - model.pz
	var screen_y := root.position.y
	var fade := _distance_fade(ahead) * _sky_band(screen_y)
	if p.gate_to > 0 and ahead > -0.4:
		fade = maxf(fade, 0.92)
	var pop := 1.0 + 0.075 * float(ignite.get(p.i, 0.0))
	var s := 0.25 * p.r * cam_zoom * pop
	var base: Sprite2D = view["base"]
	var top: Sprite2D = view["top"]
	base.texture = tile_tex[base_i]
	top.texture = tile_tex[(base_i + 1) % tile_tex.size()]
	base.scale = Vector2(s, s)
	top.scale = Vector2(s, s)
	base.modulate = Color(1, 1, 1, fade)
	top.modulate = Color(1, 1, 1, fade * blend)
	# Any stone that carries a hold line loses the white reflection.
	var line_mat: Material = view["stone_mat"] if p.line_id != 0 else null
	if base.material != line_mat:
		base.material = line_mat
	var shadow: Sprite2D = view["shadow"]
	shadow.scale = Vector2(s * 1.25, s * 0.62)
	shadow.position = Vector2(0, 16.0 * cam_zoom)
	shadow.modulate = Color(0, 0, 0, 0.40 * fade)
	var glow: Sprite2D = view["glow"]
	var telegraph := 0.0
	if p.i == next_corner_id:
		telegraph = 0.42 + 0.38 * (0.5 + 0.5 * sin(time * 5.0))
	elif p.corner and p.i > model.next_index and p.i < model.next_index + 8:
		telegraph = 0.16
	if p.lantern:
		telegraph = maxf(telegraph, 0.55 + 0.25 * sin(time * 3.2))
	var bomb_live := p.bomb and p.i >= model.next_index
	var bomb_done := p.bomb and p.i < model.next_index
	if bomb_live:
		telegraph = maxf(telegraph, 0.82 + 0.18 * sin(time * 4.2 + float(p.i)))
	elif bomb_done:
		telegraph = maxf(telegraph, 0.62 + 0.16 * sin(time * 3.4 + float(p.i)))
	var hot := float(ignite.get(p.i, 0.0))
	var glow_a := clampf(telegraph + hot * 0.85, 0.0, 1.0) * fade
	if bomb_live and ahead > 0.0:
		glow_a = maxf(glow_a, telegraph * _sky_band(screen_y))
	glow.visible = glow_a > 0.04
	var edge: Color = act["edge"]
	if p.lantern:
		edge = Color("FFD0A4")
	if bomb_live:
		edge = Color("FF3B2A")
	elif bomb_done:
		edge = Color("3DDC7A")
	glow.modulate = Color(edge.r, edge.g, edge.b, glow_a)
	var glow_scale := 0.62
	if p.lantern:
		glow_scale = 0.85
	if bomb_live:
		glow_scale = 0.95
	elif bomb_done:
		glow_scale = 0.9
	var gs := glow_scale * cam_zoom * (1.0 + hot * 0.25)
	glow.scale = Vector2(gs, gs * 0.72)
	glow.position = Vector2(0, -2.0)
	var gem: Sprite2D = view["gem"]
	var gem_glow: Sprite2D = view["gem_glow"]
	var show_gem := p.gem_color >= 0 and p.i >= model.next_index
	gem.visible = show_gem
	gem_glow.visible = show_gem
	if show_gem:
		var tint: Color = GEM_COLORS[p.gem_color]
		var bob := sin(time * 2.6 + float(p.i)) * 2.6
		var gem_at := Vector2(0, -30.0 * cam_zoom + bob)
		var gscl := 0.40 * cam_zoom
		gem.scale = Vector2(gscl, gscl)
		gem.position = gem_at
		gem.rotation = sin(time * 0.7 + float(p.i)) * 0.12
		# Ahead of the spark, the gem stays solid so the arm can be read.
		var gem_fade := _sky_band(screen_y) if ahead > 0.0 else fade
		gem.modulate = Color(tint.r, tint.g, tint.b, gem_fade)
		gem_glow.position = gem_at
		gem_glow.scale = Vector2.ONE * 0.72 * cam_zoom
		gem_glow.modulate = Color(tint.r, tint.g, tint.b, 0.62 * gem_fade)
	var bomb: Sprite2D = view["bomb"]
	var bomb_glow: Sprite2D = view["bomb_glow"]
	var show_bomb := p.bomb
	bomb.visible = show_bomb
	bomb_glow.visible = show_bomb
	if show_bomb:
		var pulse := 0.82 + 0.18 * sin(time * 4.2 + float(p.i))
		bomb.position = Vector2.ZERO
		bomb.scale = Vector2.ONE * 0.52 * cam_zoom
		bomb_glow.position = Vector2(0, -2.0)
		bomb_glow.scale = Vector2(1.55, 1.15) * cam_zoom * pulse
		var bomb_fade := _sky_band(screen_y) if ahead > 0.0 else fade
		var seal := bomb_clear_tex if bomb_done else bomb_tex
		if bomb.texture != seal:
			bomb.texture = seal
		bomb.modulate = Color(1, 1, 1, bomb_fade)
		if bomb_done:
			bomb_glow.scale = Vector2(1.75, 1.3) * cam_zoom * pulse
			bomb_glow.modulate = Color(0.15, 1.0, 0.35, bomb_fade)
		else:
			bomb_glow.modulate = Color(1.0, 0.16, 0.05, bomb_fade)


func _update_arches() -> void:
	var shown := 0
	var first := maxi(0, model.next_index - 3)
	var last := mini(model.platforms.size() - 1, model.next_index + 16)
	for i in range(first, last + 1):
		var p: RunModel.Platform = model.platforms[i]
		if p.gate_to <= 0 or shown >= arches.size():
			continue
		_place_arch(arches[shown], p)
		shown += 1
	for j in range(shown, arches.size()):
		arches[j].visible = false


func _place_arch(node: Node2D, p: RunModel.Platform) -> void:
	node.visible = true
	var at := _project(p.x, p.z)
	var ahead := p.z - model.pz
	var fade := 1.0
	if ahead > 13.5:
		fade = clampf(1.0 - (ahead - 13.5) / 2.5, 0.0, 1.0)
	elif ahead < -1.2:
		fade = clampf((ahead + 2.4) / 1.2, 0.0, 1.0)
	var sprite: Sprite2D = node.get_node("sprite")
	var label: Label = node.get_node("label")
	# arch_*.png is 880 by 720. The stone center is authored at (440, 448)
	# and the numeral at (440, 252). Scale tracks the stone so the feet
	# stay on its side points. See ARCH_SCALE in tools/generate_art.py.
	var sc := 0.295 * p.r * cam_zoom
	sprite.texture = arch_tex[p.gate_to % arch_tex.size()]
	sprite.position = at + Vector2(0, -88.0 * sc)
	sprite.scale = Vector2(sc, sc)
	sprite.modulate = Color(1, 1, 1, fade)
	label.text = str(p.gate_to + 1)
	var number_at := at + Vector2(0, (252.0 - 448.0) * sc)
	label.position = number_at + Vector2(-36, -16)
	label.size = Vector2(72, 32)
	label.modulate = Color(1, 1, 1, fade)


func _make_arch() -> Node2D:
	var node := Node2D.new()
	node.visible = false
	arches_root.add_child(node)
	var sprite := Sprite2D.new()
	sprite.name = "sprite"
	sprite.texture = arch_tex[0]
	sprite.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	node.add_child(sprite)
	var label := Label.new()
	label.name = "label"
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	var settings := LabelSettings.new()
	settings.font = font_bold
	settings.font_size = 18
	settings.font_color = CREAM
	settings.outline_size = 0
	settings.shadow_size = 6
	settings.shadow_color = Color(0.02, 0.03, 0.06, 0.62)
	settings.shadow_offset = Vector2(0, 1)
	label.label_settings = settings
	node.add_child(label)
	return node


func _update_spark(dt: float) -> void:
	spark_stretch = lerpf(spark_stretch, 0.0, 1.0 - exp(-9.0 * dt))
	if state == Phase.DYING:
		var fade := clampf(1.0 - maxf(0.0, dying_t - 0.08) / 0.55, 0.0, 1.0)
		var sc := 0.27 * cam_zoom * fade
		spark.scale = Vector2(sc * (1.0 + spark_stretch), sc)
		spark.rotation += dt * 7.0
		spark.modulate.a = fade
		halo.modulate = Color(1.0, 0.48, 0.18, 0.55 * fade)
	else:
		var bob := sin(time * 5.0) * 3.0 * cam_zoom
		var lift := model.hop_lift() * 52.0 * cam_zoom
		spark_draw = _project(model.px, model.pz) + Vector2(0, -14.0 * cam_zoom + bob - lift)
		var sc := 0.27 * cam_zoom
		spark.scale = Vector2(sc * (1.0 + spark_stretch), sc * (1.0 - spark_stretch * 0.65))
		spark.rotation = lerpf(spark.rotation, sin(time * 1.4) * 0.08, 1.0 - exp(-6.0 * dt))
		spark.modulate.a = 1.0
		halo.modulate = Color(1.0, 0.52, 0.2, 0.72)
	spark.position = spark_draw
	halo.position = spark_draw + Vector2(0, 2.0)
	var hs := 0.62 * cam_zoom * (1.0 + spark_stretch)
	halo.scale = Vector2(hs, hs)
	_update_coach()


func _update_coach() -> void:
	var mark := ""
	var stone: RunModel.Platform = null
	var start := maxi(0, model.next_index - 1)
	if _drilling() and not model.drill_passed():
		if drill == "turn":
			for i in range(start, model.platforms.size()):
				var corner: RunModel.Platform = model.platforms[i]
				if corner.corner:
					stone = corner
					mark = "TAP"
					break
		elif drill == "bomb":
			for i in range(start, model.platforms.size()):
				var bomb: RunModel.Platform = model.platforms[i]
				if bomb.bomb:
					stone = bomb
					mark = "JUMP"
					break
		elif drill == "line":
			for i in range(start, model.platforms.size()):
				var line: RunModel.Platform = model.platforms[i]
				if line.line_id != 0 and line.line_at == 0:
					stone = line
					mark = "HOLD"
					break
	elif not taught and state == Phase.PLAY:
		for i in range(start, model.platforms.size()):
			var corner: RunModel.Platform = model.platforms[i]
			if corner.corner:
				stone = corner
				mark = "TAP"
				break
	elif state == Phase.PLAY:
		var best := 9999.0
		if not taught_jump:
			for i in range(start, model.platforms.size()):
				var bomb: RunModel.Platform = model.platforms[i]
				if not bomb.bomb or bomb.i < 1:
					continue
				var ahead := bomb.z - model.pz
				if ahead < -0.2 or ahead > 9.0 or ahead >= best:
					continue
				best = ahead
				stone = bomb
				mark = "JUMP"
		if not taught_hold:
			for i in range(start, model.platforms.size()):
				var line: RunModel.Platform = model.platforms[i]
				if line.line_id == 0 or line.line_at != 0:
					continue
				var ahead := line.z - model.pz
				if ahead < -0.2 or ahead > 9.0 or ahead >= best:
					continue
				best = ahead
				stone = line
				mark = "HOLD"
	var show := stone != null
	# The bomb and the light line mark themselves. A ring beside them reads as another target.
	coach_ring.visible = show and mark == "TAP"
	coach_label.visible = show
	if show:
		if coach_label.text != mark:
			coach_label.text = mark
		var pos := _project(stone.x, stone.z)
		var pulse := 0.5 + 0.5 * sin(time * 4.4)
		coach_ring.position = pos
		coach_ring.scale = Vector2.ONE * cam_zoom * (0.34 + pulse * 0.04)
		coach_ring.modulate = Color(1.0, 0.9, 0.7, 0.28 + pulse * 0.35)
		_place_coach_word(coach_label, pos, pulse)
	_update_release_mark(mark, stone)


func _update_release_mark(mark: String, hold_stone: RunModel.Platform) -> void:
	var line_id := 0
	var teaching := (_drilling() and drill == "line" and not model.drill_passed()) or (state == Phase.PLAY and not taught_hold)
	if teaching:
		if model.line_hold != 0:
			line_id = model.line_hold
		elif mark == "HOLD" and hold_stone != null:
			line_id = hold_stone.line_id
	var end: RunModel.Platform = _line_stone(line_id, 2) if line_id != 0 else null
	if end == null:
		coach_release.visible = false
		return
	var ahead := end.z - model.pz
	if ahead < -0.2 or ahead > 11.0:
		coach_release.visible = false
		return
	coach_release.visible = true
	if coach_release.text != "RELEASE":
		coach_release.text = "RELEASE"
	var pos := _project(end.x, end.z)
	var pulse := 0.5 + 0.5 * sin(time * 4.4)
	_place_coach_word(coach_release, pos, pulse)


func _place_coach_word(label: Label, pos: Vector2, pulse: float) -> void:
	var settings := label.label_settings
	var width := 120.0
	if settings != null and settings.font != null and label.text != "":
		width = settings.font.get_string_size(label.text, HORIZONTAL_ALIGNMENT_LEFT, -1, settings.font_size).x + 28.0
	var vp_x := get_viewport_rect().size.x
	var x := clampf(pos.x - width * 0.5, 8.0, maxf(8.0, vp_x - width - 8.0))
	label.position = Vector2(x, pos.y - 92.0 * cam_zoom)
	label.size = Vector2(width, 32.0)
	label.modulate.a = 0.45 + pulse * 0.55


func _line_stone(line_id: int, at: int) -> RunModel.Platform:
	for i in model.platforms.size():
		var stone: RunModel.Platform = model.platforms[i]
		if stone.line_id == line_id and stone.line_at == at:
			return stone
	return null


func _update_hold_marks() -> void:
	var groups := {}
	var first := maxi(0, model.next_index - 8)
	var last := mini(model.platforms.size() - 1, model.next_index + 20)
	for i in range(first, last + 1):
		var p: RunModel.Platform = model.platforms[i]
		if p.line_id == 0:
			continue
		if not groups.has(p.line_id):
			groups[p.line_id] = [null, null, null]
		(groups[p.line_id] as Array)[p.line_at] = p
	var used := 0
	for id in groups.keys():
		if used >= engrave_grooves.size():
			break
		var slots: Array = groups[id]
		if slots[0] == null or slots[1] == null or slots[2] == null:
			continue
		var fade := 0.0
		for slot in slots:
			var stone: RunModel.Platform = slot
			fade += _stone_fade(stone.z)
		fade /= 3.0
		if fade < 0.05:
			continue
		var held := model.line_hold == int(id)
		var end_stone: RunModel.Platform = slots[2]
		var cleared := end_stone.i < model.next_index
		HoldMark.paint(engrave_grooves[used], engrave_inlays[used], slots, fade, held, cleared, _project, engrave_mul)
		used += 1
	for j in range(used, engrave_grooves.size()):
		engrave_grooves[j].visible = false
		engrave_inlays[j].visible = false



func _distance_fade(ahead: float) -> float:
	if ahead > 7.2:
		return clampf(1.0 - (ahead - 7.2) / 3.4, 0.0, 1.0)
	if ahead < -1.5:
		return clampf((ahead + 3.1) / 1.6, 0.0, 1.0)
	return 1.0


func _sky_band(screen_y: float) -> float:
	var limit := get_viewport_rect().size.y * _sky_cutoff()
	if screen_y >= limit + 54.0:
		return 1.0
	return clampf((screen_y - limit) / 54.0, 0.0, 1.0)


func _stone_fade(z: float) -> float:
	return _distance_fade(z - model.pz)


func _trace(dt: float) -> void:
	trail_clock += dt
	if trail_world.is_empty() or trail_clock >= 0.012:
		trail_clock = 0.0
		trail_world.append(Vector2(model.px, model.pz))
		if trail_world.size() > 20:
			trail_world.pop_front()


func _clear_trail() -> void:
	trail_world.clear()
	trail.clear_points()
	trail_core.clear_points()


func _clear_floaters() -> void:
	floaters.clear()
	for label in floater_labels:
		label.visible = false


func _update_trail() -> void:
	if state == Phase.PLAY:
		trail.modulate.a = 1.0
		trail_core.modulate.a = 1.0
	else:
		var fade := trail.modulate.a
		fade = move_toward(fade, 0.0, get_process_delta_time() * 1.6)
		trail.modulate.a = fade
		trail_core.modulate.a = fade
	var pts := PackedVector2Array()
	for point in trail_world:
		pts.append(_project(point.x, point.y))
	if state != Phase.DYING:
		pts.append(spark.position)
	trail.points = pts
	trail_core.points = pts
	trail.width = 16.0 * cam_zoom
	trail_core.width = 3.4 * cam_zoom


func _update_fx(dt: float) -> void:
	var kept: Array = []
	var used := 0
	for bit in bits:
		var life := float(bit["life"]) - dt
		var vel: Vector2 = bit["v"]
		vel.y += float(bit["g"]) * dt
		var pos: Vector2 = bit["p"] + vel * dt
		bit["v"] = vel
		bit["p"] = pos
		bit["life"] = life
		if life > 0.0 and used < bit_sprites.size():
			var sprite := bit_sprites[used]
			sprite.visible = true
			sprite.position = pos
			var u := life / float(bit["max"])
			sprite.scale = Vector2.ONE * float(bit["s"]) * u
			var c: Color = bit["c"]
			sprite.modulate = Color(c.r, c.g, c.b, u)
			used += 1
			kept.append(bit)
	for i in range(used, bit_sprites.size()):
		bit_sprites[i].visible = false
	bits = kept
	var wkept: Array = []
	var wu := 0
	for wave in waves:
		var life := float(wave["life"]) - dt
		wave["life"] = life
		if life > 0.0 and wu < wave_sprites.size():
			var sprite := wave_sprites[wu]
			sprite.visible = true
			sprite.position = wave["pos"]
			var u := 1.0 - life / float(wave["max"])
			sprite.scale = Vector2.ONE * lerpf(0.18, 1.15, u) * cam_zoom
			var c: Color = wave["c"]
			sprite.modulate = Color(c.r, c.g, c.b, life / float(wave["max"]))
			wu += 1
			wkept.append(wave)
	for i in range(wu, wave_sprites.size()):
		wave_sprites[i].visible = false
	waves = wkept


func _burst(pos: Vector2, count: int, color: Color, speed: float) -> void:
	for _i in count:
		var ang := randf() * TAU
		var sp := randf_range(speed * 0.25, speed)
		bits.append({
			"p": pos,
			"v": Vector2(cos(ang), sin(ang)) * sp,
			"life": randf_range(0.28, 0.62),
			"max": 0.62,
			"s": randf_range(0.12, 0.34),
			"c": color,
			"g": randf_range(20.0, 260.0),
		})


func _wave(pos: Vector2, color: Color) -> void:
	waves.append({"pos": pos, "life": 0.36, "max": 0.36, "c": color})


func _floater(text: String, pos: Vector2, color: Color, size: int) -> void:
	floaters.append({
		"text": text,
		"pos": pos,
		"life": 0.72,
		"max": 0.72,
		"color": color,
		"size": size,
	})


func _update_floaters(dt: float) -> void:
	var kept: Array = []
	for item in floaters:
		var life := float(item["life"]) - dt
		var pos: Vector2 = item["pos"]
		pos.y -= 42.0 * dt
		item["pos"] = pos
		item["life"] = life
		if life > 0.0:
			kept.append(item)
	floaters = kept
	for i in floater_labels.size():
		var label := floater_labels[i]
		if i >= floaters.size():
			label.visible = false
			continue
		var item: Dictionary = floaters[i]
		label.visible = true
		label.text = item["text"]
		label.position = item["pos"] - Vector2(80, 16)
		label.size = Vector2(160, 36)
		var c: Color = item["color"]
		var a := clampf(float(item["life"]) / float(item["max"]), 0.0, 1.0)
		label.label_settings.font_color = Color(c.r, c.g, c.b, 1.0)
		label.label_settings.font_size = int(item["size"])
		label.modulate.a = a


func _update_hud(dt: float) -> void:
	var vp := get_viewport_rect().size
	var top := _safe_top()
	var bottom := _safe_bottom()
	score_punch = lerpf(score_punch, 1.0, 1.0 - exp(-12.0 * dt))
	var menu := state == Phase.TITLE
	title_label.visible = menu
	kanji.visible = menu
	title_hint.visible = menu
	title_best.visible = menu and best > 0
	start_button.visible = menu
	tutorial_button.visible = menu
	scores_button.visible = menu
	var card := state == Phase.TUTORIAL and drill == ""
	card_panel.visible = card
	card_title.visible = card
	card_body.visible = card
	card_next.visible = card
	card_back.visible = card and not lesson_done
	var drilling := _drilling()
	lesson_banner.visible = drilling
	lesson_menu.visible = drilling
	if drilling:
		var banner := _drill_banner()
		if lesson_banner.text != banner:
			lesson_banner.text = banner
	var board := state == Phase.SCORES
	score_panel.visible = board
	score_title.visible = board
	score_list.visible = board
	score_back.visible = board
	var playing := state == Phase.PLAY or state == Phase.DYING or state == Phase.PAUSED or drilling
	hud_score.visible = playing
	hud_gate.visible = playing and not drilling
	hud_best.visible = playing and best > 0 and not drilling
	hud_combo.visible = playing and model.multiplier() > 1
	var over := state == Phase.OVER
	over_reason.visible = over
	over_new.visible = over and showed_new
	over_score.visible = over
	over_best.visible = over and best > 0 and not showed_new
	over_meta.visible = over and over_meta.text != ""
	over_hint.visible = over
	pause_label.visible = state == Phase.PAUSED
	pause_hint.visible = state == Phase.PAUSED
	var dim_target := 0.0
	if state == Phase.OVER:
		dim_target = 0.38
	elif state == Phase.PAUSED:
		dim_target = 0.28
	elif state == Phase.SCORES or (state == Phase.TUTORIAL and drill == ""):
		dim_target = 0.42
	dim_a = lerpf(dim_a, dim_target, 1.0 - exp(-8.0 * dt))
	dimmer.color = Color(0, 0, 0, dim_a)
	dimmer.size = vp
	flash.color = Color(1.0, 0.96, 0.92, flash_a)
	flash.size = vp
	flash_a = maxf(0.0, flash_a - dt * 2.4)
	_place(title_label, 0.0, vp.y * 0.09, vp.x, 84.0)
	kanji.position = Vector2((vp.x - 132.0) * 0.5, vp.y * 0.09 + 78.0)
	kanji.size = Vector2(132, 64)
	title_hint.modulate.a = 0.55 + 0.45 * (0.5 + 0.5 * sin(time * 2.4))
	_place(title_hint, 0.0, vp.y * 0.09 + 150.0, vp.x, 36.0)
	var best_text := "BEST  %d" % best
	if title_best.text != best_text:
		title_best.text = best_text
	_place_menu(vp, bottom)
	_place(hud_score, 0.0, top + 6.0, vp.x, 96.0)
	var shown := final_score if state == Phase.DYING or state == Phase.OVER else model.score
	var shown_text := str(shown)
	if hud_score.text != shown_text:
		hud_score.text = shown_text
	hud_score.pivot_offset = hud_score.size * 0.5
	hud_score.scale = Vector2.ONE * score_punch
	var ahead := best > 0 and model.score > best and state == Phase.PLAY
	var score_color := GOLD if ahead else CREAM
	if hud_score.label_settings.font_color != score_color:
		hud_score.label_settings.font_color = score_color
	var gate_text := "GATE  %d" % (model.gate + 1 if state != Phase.OVER else final_gate)
	if hud_gate.text != gate_text:
		hud_gate.text = gate_text
	var gate_color: Color = act_now["edge"] if not act_now.is_empty() else GOLD
	if hud_gate.label_settings.font_color != gate_color:
		hud_gate.label_settings.font_color = gate_color
	_place(hud_gate, 0.0, top + 96.0, vp.x, 26.0)
	if state != Phase.OVER:
		_layout_sockets(top + 126.0, vp.x)
	if hud_best.text != best_text:
		hud_best.text = best_text
	_place(hud_best, 0.0, top + 160.0, vp.x, 28.0)
	var combo_text := "×%d" % model.multiplier()
	if hud_combo.text != combo_text:
		hud_combo.text = combo_text
	_place(hud_combo, 0.0, top + (190.0 if best > 0 else 160.0), vp.x, 30.0)
	_update_catches(dt)
	var y := vp.y * 0.60
	over_reason.text = _reason_copy(final_reason)
	_place(over_reason, 0.0, y, vp.x, 32.0)
	y += 30.0
	over_new.text = "NEW BEST"
	_place(over_new, 0.0, y, vp.x, 28.0)
	if showed_new:
		y += 28.0
	over_score.text = str(final_score)
	_place(over_score, 0.0, y, vp.x, 110.0)
	y += 108.0
	over_best.text = "BEST  %d" % best
	_place(over_best, 0.0, y, vp.x, 28.0)
	if over_best.visible:
		y += 30.0
	over_meta.text = _meta_line()
	_place(over_meta, 0.0, y, vp.x, 28.0)
	if state == Phase.OVER:
		_layout_sockets(y + 36.0, vp.x)
	over_hint.modulate.a = 0.5 + 0.5 * (0.5 + 0.5 * sin(time * 2.6))
	_place(over_hint, 0.0, vp.y - bottom - 72.0, vp.x, 36.0)
	_place(pause_label, 0.0, vp.y * 0.40, vp.x, 60.0)
	_place(pause_hint, 0.0, vp.y * 0.40 + 58.0, vp.x, 32.0)
	if card:
		_place_card(vp, top, bottom)
	if drilling:
		_place_drill(vp, top, bottom)
	if board:
		_place_scores(vp, top, bottom)


func _meta_line() -> String:
	var parts: PackedStringArray = []
	parts.append("Gate %d" % final_gate)
	if final_perfects > 0:
		parts.append("%d perfect" % final_perfects)
	return "  ·  ".join(parts)


func _reason_copy(reason: String) -> String:
	match reason:
		"early":
			return "Too soon"
		"late":
			return "Too late"
		"bomb":
			return "The bomb"
		"line":
			return "Hold & Release"
		_:
			return "Off the edge"


func _socket_lit(i: int) -> bool:
	if set_left > 0.0:
		var age := 1.15 - set_left
		return age < 0.42 + float(i) * 0.07
	return model.gem_filled[i]


func _layout_sockets(y: float, vp_x: float) -> void:
	if socket_rings.is_empty():
		return
	set_left = maxf(0.0, set_left - get_process_delta_time())
	var show := state == Phase.PLAY or state == Phase.DYING or state == Phase.PAUSED or state == Phase.OVER
	var side := 26.0
	var gap := 7.0
	var row := side * 7.0 + gap * 6.0
	var x := (vp_x - row) * 0.5
	for i in 7:
		var at := Vector2(x + float(i) * (side + gap), y)
		socket_at[i] = at + Vector2(side * 0.5, side * 0.5)
		var lit := show and _socket_lit(i)
		var pulse := 1.0 + 0.2 * socket_glint[i]
		if set_left > 0.35:
			pulse = 1.0 + 0.16 * (0.5 + 0.5 * sin(time * 16.0 + float(i)))
		var ring := socket_rings[i]
		ring.visible = show
		ring.position = at
		ring.size = Vector2(side, side)
		var tint: Color = GEM_COLORS[i]
		ring.modulate = Color(tint.r, tint.g, tint.b, 0.9 if lit else 0.32)
		var gem := socket_gems[i]
		gem.visible = lit
		gem.position = at + Vector2(side, side) * (1.0 - pulse) * 0.5
		gem.size = Vector2(side, side) * pulse
		gem.modulate = tint
		socket_glint[i] = maxf(0.0, socket_glint[i] - get_process_delta_time() * 2.2)


func _catch_gem(from: Vector2, color_i: int) -> void:
	var sprite := Sprite2D.new()
	sprite.texture = gem_tex
	sprite.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	sprite.modulate = GEM_COLORS[color_i]
	sprite.position = from
	catch_root.add_child(sprite)
	catches.append({"sprite": sprite, "from": from, "color": color_i, "t": 0.0})


func _update_catches(dt: float) -> void:
	var kept: Array = []
	for item in catches:
		item["t"] = float(item["t"]) + dt / 0.46
		var u := clampf(float(item["t"]), 0.0, 1.0)
		var e := u * u * (3.0 - 2.0 * u)
		var color_i := int(item["color"])
		var target: Vector2 = socket_at[color_i] if socket_at.size() == 7 else item["from"]
		var sprite: Sprite2D = item["sprite"]
		sprite.position = (item["from"] as Vector2).lerp(target, e)
		var sc := lerpf(0.36, 0.15, e) * cam_zoom
		sprite.scale = Vector2(sc, sc)
		sprite.modulate.a = 1.0 if u < 0.86 else (1.0 - u) / 0.14
		if u < 1.0:
			kept.append(item)
		else:
			socket_glint[color_i] = 1.0
			sprite.queue_free()
	catches = kept


func _place(label: Label, x: float, y: float, w: float, h: float) -> void:
	label.position = Vector2(x, y)
	label.size = Vector2(w, h)


func _sync_audio() -> void:
	match state:
		Phase.PLAY:
			audio.mood = "play"
			audio.intensity = clampf(model.speed / RunModel.MAX_SPEED, 0.0, 1.0)
		Phase.TUTORIAL:
			if drill != "":
				audio.mood = "play"
				audio.intensity = 0.35
			else:
				audio.mood = "title"
				audio.intensity = 0.05
		Phase.DYING:
			audio.mood = "die"
			audio.intensity = 0.2
		Phase.PAUSED:
			audio.mood = "pause"
			audio.intensity = 0.0
		_:
			audio.mood = "title"
			audio.intensity = 0.05


func _safe_top() -> float:
	return _inset(true)


func _safe_bottom() -> float:
	return _inset(false)


func _inset(top: bool) -> float:
	var vp := get_viewport_rect().size
	var win := Vector2(DisplayServer.window_get_size())
	if OS.has_feature("web"):
		_read_web_safe()
		var css := _web_safe.x if top else _web_safe.z
		if win.y > 1.0 and _web_dpr > 0.0:
			return maxf(16.0, css * _web_dpr * (vp.y / win.y))
		return 16.0
	var screen := DisplayServer.get_display_safe_area()
	if win.y <= 1.0:
		return 26.0
	var cut := float(screen.position.y) if top else float(win.y - (screen.position.y + screen.size.y))
	return maxf(22.0, cut * (vp.y / win.y))


func _read_web_safe() -> void:
	if not OS.has_feature("web"):
		return
	var frame := Engine.get_process_frames()
	if frame == _web_safe_frame:
		return
	_web_safe_frame = frame
	var raw: Variant = JavaScriptBridge.eval("""
		(function () {
			var el = document.getElementById('hibana-safe');
			var dpr = window.devicePixelRatio || 1;
			if (!el) return '0,0,0,0,' + dpr;
			var s = getComputedStyle(el);
			var n = function (v) { var x = parseFloat(v); return isNaN(x) ? 0 : x; };
			return [n(s.paddingTop), n(s.paddingRight), n(s.paddingBottom), n(s.paddingLeft), dpr].join(',');
		})()
	""", true)
	if typeof(raw) != TYPE_STRING:
		return
	var parts := String(raw).split(",")
	if parts.size() < 5:
		return
	_web_safe = Vector4(float(parts[0]), float(parts[1]), float(parts[2]), float(parts[3]))
	_web_dpr = maxf(0.5, float(parts[4]))


func _load_save() -> void:
	var cfg := ConfigFile.new()
	if cfg.load("user://hibana.cfg") != OK:
		return
	best = int(cfg.get_value("save", "best", 0))
	taught = bool(cfg.get_value("save", "taught", false))
	taught_jump = bool(cfg.get_value("save", "taught_jump", false))
	taught_hold = bool(cfg.get_value("save", "taught_hold", false))
	runs = int(cfg.get_value("save", "runs", 0))
	scores.clear()
	var packed: PackedStringArray = cfg.get_value("save", "scores", PackedStringArray())
	for row in packed:
		var parts := row.split(",", false, 1)
		if parts.size() != 2:
			continue
		scores.append({"n": int(parts[0]), "at": int(parts[1])})
	if scores.is_empty() and best > 0:
		scores.append({"n": best, "at": 0})
	elif not scores.is_empty():
		_sort_scores()
		best = maxi(best, int((scores[0] as Dictionary)["n"]))


func _write_save() -> void:
	var cfg := ConfigFile.new()
	cfg.set_value("save", "best", best)
	cfg.set_value("save", "taught", taught)
	cfg.set_value("save", "taught_jump", taught_jump)
	cfg.set_value("save", "taught_hold", taught_hold)
	cfg.set_value("save", "runs", runs)
	var packed := PackedStringArray()
	for row in scores:
		var item: Dictionary = row
		packed.append("%d,%d" % [int(item["n"]), int(item["at"])])
	cfg.set_value("save", "scores", packed)
	cfg.save("user://hibana.cfg")


func _fresh_seed() -> int:
	return int(Time.get_ticks_usec() & 0x7fffffff) | 1


func _load_textures() -> void:
	for name in ["night", "tide", "storm", "ember"]:
		tile_tex.append(load("res://assets/sprites/tile_%s.png" % name))
	spark_tex = load("res://assets/sprites/spark.png")
	glow_tex = load("res://assets/sprites/glow.png")
	stone_shader = load("res://shaders/stone.gdshader")
	gem_tex = load("res://assets/sprites/gem.png")
	bomb_tex = load("res://assets/sprites/bomb.png")
	bomb_clear_tex = load("res://assets/sprites/bomb_clear.png")
	mote_tex = load("res://assets/sprites/mote.png")
	ring_tex = load("res://assets/sprites/ring.png")
	for name in ["night", "tide", "storm", "ember"]:
		arch_tex.append(load("res://assets/sprites/arch_%s.png" % name))
	shadow_tex = load("res://assets/sprites/shadow.png")
	ridge_far_tex = load("res://assets/sprites/ridge_far.png")
	ridge_near_tex = load("res://assets/sprites/ridge_near.png")
	mist_tex = load("res://assets/sprites/mist.png")
	kanji_tex = load("res://assets/sprites/kanji.png")
	font_bold = load("res://assets/fonts/Inter-Bold.ttf")
	font_med = load("res://assets/fonts/Inter-Medium.ttf")
	var tracked := FontVariation.new()
	tracked.base_font = font_bold
	tracked.set_spacing(TextServer.SPACING_GLYPH, 6)
	font_title = tracked


## Compile the hold-stone shader during the title, not the first time a line appears.
func _warm_stone_shader() -> void:
	var mark := Sprite2D.new()
	mark.texture = tile_tex[0]
	mark.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var mat := ShaderMaterial.new()
	mat.shader = stone_shader
	mat.set_shader_parameter("quiet", 1.0)
	mark.material = mat
	mark.position = Vector2(12, 12)
	mark.scale = Vector2(0.04, 0.04)
	var layer := sky_rect.get_parent()
	layer.add_child(mark)
	layer.move_child(mark, 0)


func _build_world_view() -> void:
	world_view = SubViewport.new()
	world_view.name = "World"
	world_view.disable_3d = true
	world_view.transparent_bg = false
	world_view.handle_input_locally = false
	world_view.gui_disable_input = true
	world_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	world_view.canvas_item_default_texture_filter = Viewport.DEFAULT_CANVAS_ITEM_TEXTURE_FILTER_LINEAR
	add_child(world_view)
	var layer := CanvasLayer.new()
	layer.layer = -20
	add_child(layer)
	world_picture = TextureRect.new()
	world_picture.mouse_filter = Control.MOUSE_FILTER_IGNORE
	world_picture.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	world_picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	world_picture.stretch_mode = TextureRect.STRETCH_SCALE
	layer.add_child(world_picture)
	_fit_world_view()
	world_picture.texture = world_view.get_texture()


func _fit_world_view() -> void:
	if world_view == null:
		return
	var logical := get_viewport_rect().size
	# Web stays one design pixel per picture pixel. A phone draws the same
	# layout at its real pixels, and never more than 3x that layout.
	var scale := 1.0
	if OS.has_feature("android") or OS.has_feature("ios"):
		var win := Vector2(DisplayServer.window_get_size())
		if logical.x > 1.0 and logical.y > 1.0 and win.x > 1.0 and win.y > 1.0:
			scale = minf(3.0, minf(win.x / logical.x, win.y / logical.y))
	var pixels := Vector2i(maxi(2, ceili(logical.x * scale)), maxi(2, ceili(logical.y * scale)))
	var sharp := scale > 1.01
	var override := Vector2i(maxi(2, ceili(logical.x)), maxi(2, ceili(logical.y))) if sharp else Vector2i.ZERO
	if world_view.size != pixels:
		world_view.size = pixels
	if world_view.size_2d_override != override:
		world_view.size_2d_override = override
	if world_view.size_2d_override_stretch != sharp:
		world_view.size_2d_override_stretch = sharp
	if world_picture != null:
		world_picture.position = Vector2.ZERO
		world_picture.size = logical


func _build_sky() -> void:
	var layer := CanvasLayer.new()
	layer.layer = -10
	world_view.add_child(layer)
	sky_rect = ColorRect.new()
	sky_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sky_rect.color = Color("07080E")
	sky_mat = ShaderMaterial.new()
	sky_mat.shader = load("res://shaders/sky.gdshader")
	sky_rect.material = sky_mat
	layer.add_child(sky_rect)
	var world := Node2D.new()
	layer.add_child(world)
	for _i in 4:
		var far := Sprite2D.new()
		far.texture = ridge_far_tex
		far.centered = false
		far.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		world.add_child(far)
		far_ridges.append(far)
		var near := Sprite2D.new()
		near.texture = ridge_near_tex
		near.centered = false
		near.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		world.add_child(near)
		near_ridges.append(near)
	mist = Sprite2D.new()
	mist.texture = mist_tex
	mist.centered = true
	mist.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	world.add_child(mist)
	for _i in 18:
		var sprite := Sprite2D.new()
		sprite.texture = mote_tex
		sprite.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		var mat := CanvasItemMaterial.new()
		mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
		sprite.material = mat
		world.add_child(sprite)
		motes.append({
			"sprite": sprite,
			"x": randf(),
			"y": randf() * 0.62,
			"sp": randf_range(0.006, 0.018),
			"sc": randf_range(0.08, 0.22),
			"a": randf_range(0.12, 0.38),
			"ph": randf() * TAU,
		})


func _build_world() -> void:
	tiles_root = Node2D.new()
	tiles_root.y_sort_enabled = true
	world_view.add_child(tiles_root)
	for _i in 36:
		pool.append(_make_tile())
	arches_root = Node2D.new()
	world_view.add_child(arches_root)
	for _i in 3:
		arches.append(_make_arch())
	trail = _make_line(Color(1, 0.55, 0.22, 0.0), Color(1, 0.78, 0.45, 0.55), Color(1, 0.95, 0.85, 0.0))
	world_view.add_child(trail)
	trail_core = _make_line(Color(1, 1, 1, 0.0), Color(1, 0.97, 0.92, 0.0), Color(1, 1, 1, 0.95))
	world_view.add_child(trail_core)
	engrave_mul = CanvasItemMaterial.new()
	engrave_mul.blend_mode = CanvasItemMaterial.BLEND_MODE_MUL
	for _i in 4:
		var groove := EngravePlate.new()
		var inlay := EngravePlate.new()
		groove.material = engrave_mul
		world_view.add_child(groove)
		world_view.add_child(inlay)
		engrave_grooves.append(groove)
		engrave_inlays.append(inlay)
	for _i in 4:
		var ring := Sprite2D.new()
		ring.texture = ring_tex
		ring.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		ring.visible = false
		var mat := CanvasItemMaterial.new()
		mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
		ring.material = mat
		world_view.add_child(ring)
		wave_sprites.append(ring)
	coach_ring = Sprite2D.new()
	coach_ring.texture = ring_tex
	coach_ring.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	coach_ring.visible = false
	var coach_mat := CanvasItemMaterial.new()
	coach_mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
	coach_ring.material = coach_mat
	world_view.add_child(coach_ring)
	halo = Sprite2D.new()
	halo.texture = glow_tex
	halo.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var halo_mat := CanvasItemMaterial.new()
	halo_mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
	halo.material = halo_mat
	world_view.add_child(halo)
	spark = Sprite2D.new()
	spark.texture = spark_tex
	spark.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	world_view.add_child(spark)
	for _i in 40:
		var mote := Sprite2D.new()
		mote.texture = mote_tex
		mote.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
		mote.visible = false
		var mat := CanvasItemMaterial.new()
		mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
		mote.material = mat
		world_view.add_child(mote)
		bit_sprites.append(mote)


func _make_tile() -> Dictionary:
	var root := Node2D.new()
	tiles_root.add_child(root)
	var shadow := Sprite2D.new()
	shadow.texture = shadow_tex
	shadow.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	root.add_child(shadow)
	var base := Sprite2D.new()
	base.texture = tile_tex[0]
	base.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var stone_mat := ShaderMaterial.new()
	stone_mat.shader = stone_shader
	stone_mat.set_shader_parameter("quiet", 1.0)
	root.add_child(base)
	var top := Sprite2D.new()
	top.texture = tile_tex[1]
	top.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	root.add_child(top)
	var glow := Sprite2D.new()
	glow.texture = glow_tex
	glow.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var mat := CanvasItemMaterial.new()
	mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
	glow.material = mat
	root.add_child(glow)
	var gem_glow := Sprite2D.new()
	gem_glow.texture = glow_tex
	gem_glow.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var gem_mat := CanvasItemMaterial.new()
	gem_mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
	gem_glow.material = gem_mat
	gem_glow.visible = false
	root.add_child(gem_glow)
	var gem := Sprite2D.new()
	gem.texture = gem_tex
	gem.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	gem.visible = false
	root.add_child(gem)
	var bomb_glow := Sprite2D.new()
	bomb_glow.texture = glow_tex
	bomb_glow.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	var bomb_mat := CanvasItemMaterial.new()
	bomb_mat.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
	bomb_glow.material = bomb_mat
	bomb_glow.visible = false
	root.add_child(bomb_glow)
	var bomb := Sprite2D.new()
	bomb.texture = bomb_tex
	bomb.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	bomb.visible = false
	root.add_child(bomb)
	root.visible = false
	return {"root": root, "shadow": shadow, "base": base, "top": top, "glow": glow, "gem_glow": gem_glow, "gem": gem, "bomb_glow": bomb_glow, "bomb": bomb, "stone_mat": stone_mat}


func _make_line(tail: Color, mid: Color, head: Color) -> Line2D:
	var line := Line2D.new()
	line.joint_mode = Line2D.LINE_JOINT_ROUND
	line.begin_cap_mode = Line2D.LINE_CAP_ROUND
	line.end_cap_mode = Line2D.LINE_CAP_ROUND
	line.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR
	line.width = 12.0
	var grad := Gradient.new()
	grad.set_color(0, tail)
	grad.set_color(1, head)
	grad.add_point(0.42, mid)
	line.gradient = grad
	return line


func _drilling() -> bool:
	return state == Phase.TUTORIAL and drill != ""


func _open_tutorial() -> void:
	state = Phase.TUTORIAL
	lesson = 0
	lesson_done = false
	drill = ""
	_show_lesson()


func _show_lesson() -> void:
	var page: Dictionary = LESSONS[lesson]
	card_title.text = page["title"]
	card_body.text = page["body"]
	card_next.text = page["next"]


func _on_card_next() -> void:
	if lesson_done:
		_show_title()
		return
	if lesson < LESSONS.size() - 1:
		lesson += 1
		_show_lesson()
		return
	_begin_drill("turn")


func _on_card_back() -> void:
	if lesson > 0 and not lesson_done:
		lesson -= 1
		_show_lesson()
		return
	_show_title()


func _show_done() -> void:
	lesson_done = true
	drill = ""
	card_title.text = "That's the run"
	card_body.text = "You can turn, hop a bomb, and clear a Hold & Release line."
	card_next.text = "Done"


func _begin_drill(kind: String) -> void:
	drill = kind
	drill_wait = 0.0
	drill_retry = 0.0
	model.setup(1, kind)
	_clear_trail()
	ignite.clear()
	_clear_floaters()
	_snap_camera()
	audio.begin_run()


func _advance_drill(dt: float) -> void:
	drill_retry = maxf(0.0, drill_retry - dt)
	if not model.drill_passed():
		return
	drill_wait += dt
	if drill_wait >= 0.65:
		_next_drill()


func _next_drill() -> void:
	if drill == "turn":
		_begin_drill("bomb")
	elif drill == "bomb":
		_begin_drill("line")
	else:
		_show_done()


func _fail_drill() -> void:
	model.setup(1, drill)
	_clear_trail()
	ignite.clear()
	_clear_floaters()
	_snap_camera()
	drill_wait = 0.0
	drill_retry = 1.6
	audio.begin_run()
	trauma = 0.35
	flash_a = maxf(flash_a, 0.28)


func _drill_banner() -> String:
	if model.drill_passed():
		return "Nice."
	if drill_retry > 0.0:
		return "Try again."
	match drill:
		"turn":
			return "Tap when the spark is at the middle of the bend."
		"bomb":
			return "Tap the stone before the bomb."
		"line":
			return "Hold from the chevron. Release on the ring."
	return ""


func _show_title() -> void:
	var was_tutorial := model.tutorial
	state = Phase.TITLE
	drill = ""
	lesson = 0
	lesson_done = false
	drill_wait = 0.0
	drill_retry = 0.0
	if was_tutorial:
		model.setup(_fresh_seed())
		_clear_trail()
		ignite.clear()
		_clear_floaters()
		_snap_camera()
	audio.mood = "title"


func _open_scores() -> void:
	state = Phase.SCORES
	_refresh_score_list()


func _record_score(n: int) -> void:
	if n <= 0:
		return
	scores.append({"n": n, "at": int(Time.get_unix_time_from_system())})
	_sort_scores()
	if scores.size() > 10:
		scores.resize(10)
	best = int((scores[0] as Dictionary)["n"])


func _sort_scores() -> void:
	scores.sort_custom(func(a: Dictionary, b: Dictionary) -> bool:
		if int(a["n"]) != int(b["n"]):
			return int(a["n"]) > int(b["n"])
		return int(a["at"]) > int(b["at"])
	)


func _refresh_score_list() -> void:
	if scores.is_empty():
		score_list.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		score_list.text = "No runs yet."
		return
	score_list.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT
	var lines: PackedStringArray = []
	for i in scores.size():
		var row: Dictionary = scores[i]
		lines.append("%d  %d  %s" % [i + 1, int(row["n"]), _when(int(row["at"]))])
	score_list.text = "\n".join(lines)


func _when(at: int) -> String:
	if at <= 0:
		return "—"
	var d := Time.get_datetime_dict_from_unix_time(at)
	return "%d %s %d  %02d:%02d" % [int(d["day"]), MONTHS[int(d["month"]) - 1], int(d["year"]), int(d["hour"]), int(d["minute"])]


func _place_menu(vp: Vector2, bottom: float) -> void:
	var w := minf(280.0, vp.x - 64.0)
	var x := (vp.x - w) * 0.5
	var stack := 52.0 * 3.0 + 14.0 * 2.0
	var y := vp.y - bottom - stack
	_place(title_best, 0.0, y - 34.0, vp.x, 28.0)
	var h := 52.0
	var gap := 14.0
	_place_button(start_button, x, y, w, h)
	_place_button(tutorial_button, x, y + h + gap, w, h)
	_place_button(scores_button, x, y + (h + gap) * 2.0, w, h)


func _place_card(vp: Vector2, top: float, bottom: float) -> void:
	_place_heading(card_title, top + 8.0, vp.x)
	var body_top := top + 72.0
	var buttons_top := vp.y - bottom - 108.0
	var width := vp.x - 64.0
	card_body.position = Vector2(32.0, body_top)
	card_body.size = Vector2(width, 1.0)
	var text_h := maxf(_block_height(card_body, width), 48.0)
	var room := maxf(48.0, buttons_top - body_top - 20.0)
	var body_h := minf(text_h, room)
	card_body.size = Vector2(width, body_h)
	card_panel.position = Vector2(16.0, top + 6.0)
	card_panel.size = Vector2(vp.x - 32.0, body_top + body_h - (top + 6.0) + 8.0)
	var w := minf(240.0, vp.x - 80.0)
	var x := (vp.x - w) * 0.5
	_place_button(card_next, x, buttons_top, w, 52.0)
	_place_button(card_back, x, buttons_top + 58.0, w, 44.0)


func _place_drill(vp: Vector2, top: float, bottom: float) -> void:
	_place_button(lesson_menu, 16.0, top, 96.0, 40.0)
	_place(lesson_banner, 24.0, vp.y - bottom - 80.0, vp.x - 48.0, 56.0)


func _place_scores(vp: Vector2, top: float, bottom: float) -> void:
	_place_heading(score_title, top + 8.0, vp.x)
	var list_top := top + 78.0
	var width := vp.x - 64.0
	score_list.position = Vector2(32.0, list_top)
	score_list.size = Vector2(width, 1.0)
	var text_h := maxf(_block_height(score_list, width), 40.0)
	var back_y := vp.y - bottom - 52.0
	var room := maxf(40.0, back_y - list_top - 24.0)
	var list_h := minf(text_h, room)
	score_list.size = Vector2(width, list_h)
	score_panel.position = Vector2(16.0, top + 6.0)
	score_panel.size = Vector2(vp.x - 32.0, list_top + list_h - (top + 6.0) + 10.0)
	var w := minf(240.0, vp.x - 80.0)
	_place_button(score_back, (vp.x - w) * 0.5, back_y, w, 52.0)


func _block_height(label: Label, width: float) -> float:
	var settings := label.label_settings
	if settings == null or settings.font == null or label.text == "":
		return 40.0
	var spacing := float(label.get_theme_constant("line_spacing"))
	var raw := settings.font.get_multiline_string_size(label.text, HORIZONTAL_ALIGNMENT_LEFT, width, settings.font_size)
	var line_h := settings.font.get_height(settings.font_size)
	if line_h <= 1.0:
		return raw.y
	var lines := maxi(1, int(round(raw.y / line_h)))
	return raw.y + spacing * float(lines - 1)


func _place_heading(label: Label, y: float, vp_x: float) -> void:
	var side := 24.0
	var width := vp_x - side * 2.0
	if label.label_settings != null:
		label.label_settings.font_size = 36
	_place(label, side, y, width, 56.0)


func _place_button(button: Button, x: float, y: float, w: float, h: float) -> void:
	button.position = Vector2(x, y)
	button.size = Vector2(w, h)


func _build_hud() -> void:
	var layer := CanvasLayer.new()
	layer.layer = 20
	add_child(layer)
	hud = Control.new()
	hud.mouse_filter = Control.MOUSE_FILTER_IGNORE
	layer.add_child(hud)
	hud.set_anchors_preset(Control.PRESET_FULL_RECT)
	dimmer = ColorRect.new()
	dimmer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	dimmer.color = Color(0, 0, 0, 0)
	hud.add_child(dimmer)
	flash = ColorRect.new()
	flash.mouse_filter = Control.MOUSE_FILTER_IGNORE
	flash.color = Color(1, 1, 1, 0)
	hud.add_child(flash)
	title_label = _label("HIBANA", font_title, 68, CREAM, 0)
	kanji = TextureRect.new()
	kanji.texture = kanji_tex
	kanji.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	kanji.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	kanji.mouse_filter = Control.MOUSE_FILTER_IGNORE
	kanji.modulate = Color("F6ECD6")
	hud.add_child(kanji)
	title_hint = _label("Tap to veer", font_med, 22, CREAM, 0)
	title_best = _label("", font_med, 16, MUTED, 0)
	hud_score = _label("0", font_bold, 84, CREAM, 10)
	hud_gate = _label("GATE  1", font_bold, 18, GOLD, 0)
	hud_best = _label("", font_med, 16, MUTED, 0)
	hud_combo = _label("", font_bold, 22, GOLD, 0)
	coach_label = _label("TAP", font_bold, 20, GOLD, 6)
	coach_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	coach_release = _label("RELEASE", font_bold, 20, GOLD, 6)
	coach_release.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	coach_release.visible = false
	over_reason = _label("", font_med, 20, ROSE, 0)
	over_new = _label("NEW BEST", font_bold, 16, GOLD, 0)
	over_score = _label("0", font_bold, 96, CREAM, 12)
	over_best = _label("", font_med, 16, MUTED, 0)
	over_meta = _label("", font_med, 16, MUTED, 0)
	over_hint = _label("Tap to retry", font_med, 22, CREAM, 0)
	pause_label = _label("Paused", font_bold, 42, CREAM, 8)
	pause_hint = _label("Tap to resume", font_med, 18, MUTED, 0)
	for _i in 8:
		var floater := _label("", font_bold, 24, CREAM, 6)
		floater.visible = false
		floater_labels.append(floater)
	start_button = _menu_button("Start", true)
	start_button.pressed.connect(_start_run)
	tutorial_button = _menu_button("Tutorial", false)
	tutorial_button.pressed.connect(_open_tutorial)
	scores_button = _menu_button("High scores", false)
	scores_button.pressed.connect(_open_scores)
	card_panel = Panel.new()
	card_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	card_panel.visible = false
	var plate := StyleBoxFlat.new()
	plate.bg_color = Color(0.03, 0.04, 0.08, 0.88)
	plate.set_corner_radius_all(14)
	card_panel.add_theme_stylebox_override("panel", plate)
	hud.add_child(card_panel)
	card_title = _label("", font_bold, 36, CREAM, 8)
	card_body = _label("", font_med, 24, CREAM, 6)
	card_body.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	card_body.vertical_alignment = VERTICAL_ALIGNMENT_TOP
	card_next = _menu_button("Next", true)
	card_next.pressed.connect(_on_card_next)
	card_back = _menu_button("Back", false)
	card_back.pressed.connect(_on_card_back)
	lesson_banner = _label("", font_med, 24, CREAM, 6)
	lesson_banner.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	lesson_menu = _menu_button("Menu", false)
	lesson_menu.pressed.connect(_show_title)
	score_panel = Panel.new()
	score_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	score_panel.visible = false
	var score_plate := StyleBoxFlat.new()
	score_plate.bg_color = Color(0.03, 0.04, 0.08, 0.88)
	score_plate.set_corner_radius_all(14)
	score_panel.add_theme_stylebox_override("panel", score_plate)
	hud.add_child(score_panel)
	score_title = _label("High scores", font_bold, 36, CREAM, 8)
	score_list = _label("", font_med, 22, CREAM, 5)
	score_list.vertical_alignment = VERTICAL_ALIGNMENT_TOP
	score_list.add_theme_constant_override("line_spacing", 10)
	score_list.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	score_back = _menu_button("Back", false)
	score_back.pressed.connect(_show_title)
	socket_at.resize(7)
	for i in 7:
		var ring := TextureRect.new()
		ring.texture = ring_tex
		ring.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		ring.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		ring.mouse_filter = Control.MOUSE_FILTER_IGNORE
		ring.visible = false
		hud.add_child(ring)
		socket_rings.append(ring)
		var sock := TextureRect.new()
		sock.texture = gem_tex
		sock.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		sock.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		sock.mouse_filter = Control.MOUSE_FILTER_IGNORE
		sock.visible = false
		sock.modulate = GEM_COLORS[i]
		hud.add_child(sock)
		socket_gems.append(sock)
	catch_root = Node2D.new()
	layer.add_child(catch_root)


func _label(text: String, font: Font, size: int, color: Color, outline: int) -> Label:
	var label := Label.new()
	label.text = text
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	var settings := LabelSettings.new()
	settings.font = font
	settings.font_size = size
	settings.font_color = color
	if outline > 0:
		settings.outline_size = outline
		settings.outline_color = Color(0, 0, 0, 0.55)
	label.label_settings = settings
	hud.add_child(label)
	return label


func _menu_button(text: String, gold: bool) -> Button:
	var button := Button.new()
	button.text = text
	button.focus_mode = Control.FOCUS_NONE
	button.mouse_filter = Control.MOUSE_FILTER_STOP
	button.visible = false
	var normal := StyleBoxFlat.new()
	normal.bg_color = Color(0.16, 0.11, 0.05, 0.94) if gold else Color(0.06, 0.07, 0.10, 0.88)
	normal.border_color = Color("E8C36A") if gold else CREAM
	normal.set_border_width_all(2)
	normal.set_corner_radius_all(8)
	var hover := normal.duplicate() as StyleBoxFlat
	hover.bg_color = Color(0.12, 0.13, 0.18, 0.94)
	var pressed := normal.duplicate() as StyleBoxFlat
	pressed.bg_color = Color(0.18, 0.14, 0.10, 0.96)
	button.add_theme_stylebox_override("normal", normal)
	button.add_theme_stylebox_override("hover", hover)
	button.add_theme_stylebox_override("pressed", pressed)
	button.add_theme_stylebox_override("focus", normal)
	button.add_theme_font_override("font", font_med)
	button.add_theme_font_size_override("font_size", 20)
	button.add_theme_color_override("font_color", CREAM)
	button.add_theme_color_override("font_hover_color", GOLD)
	button.add_theme_color_override("font_pressed_color", GOLD)
	hud.add_child(button)
	return button

