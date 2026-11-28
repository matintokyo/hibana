class_name HoldMark
extends RefCounted

## A hold drawn as one cut in the stone plane: chevron, shaft, then a ring.
## Width is measured on that plane, then projected, so the mark foreshortens with the stones.


static func paint(groove: EngravePlate, inlay: EngravePlate, slots: Array, fade: float, held: bool, cleared: bool, project: Callable, groove_material: Material) -> void:
	var s0: RunModel.Platform = slots[0]
	var s1: RunModel.Platform = slots[1]
	var s2: RunModel.Platform = slots[2]
	var p0 := Vector2(s0.x, s0.z)
	var p2 := Vector2(s2.x, s2.z)
	var span := p2 - p0
	if span.length_squared() < 0.01:
		return
	var d := span.normalized()
	var n := Vector2(-d.y, d.x)
	var rad := minf(s0.r, minf(s1.r, s2.r))
	var scale := rad / 1.10
	var half_g := 0.18 * scale
	var half_i := 0.10 * scale
	var fringe := 0.03 * scale
	var ring_r := 0.44 * scale
	var back := 0.36 * scale
	var spread := 0.26 * scale
	var point := 0.32 * scale
	var gcol := Color(0.20, 0.48, 0.28, 0.94 * fade) if cleared else Color(0.58, 0.30, 0.24, fade)
	var icol := Color(0.50, 0.96, 0.64, fade) if cleared else (Color(1.0, 0.34, 0.12, fade) if held else Color(0.84, 0.16, 0.07, fade))
	var origin := p0 + d * point
	var tip_l := p0 - d * back + n * spread
	var tip_r := p0 - d * back - n * spread
	var shaft_end := p2 - d * (ring_r - half_i * 0.45)
	var stones: Array[RunModel.Platform] = [s0, s1, s2]
	groove.fringes.clear()
	groove.cores.clear()
	inlay.fringes.clear()
	inlay.cores.clear()
	_stroke(groove, inlay, tip_l, _past(tip_l, origin, half_g), half_g, half_i, fringe, gcol, icol, stones, project)
	_stroke(groove, inlay, tip_r, _past(tip_r, origin, half_g), half_g, half_i, fringe, gcol, icol, stones, project)
	_stroke(groove, inlay, origin - d * half_g, shaft_end, half_g, half_i, fringe, gcol, icol, stones, project)
	var ring_g: Array = _ring(p2, ring_r, half_g, fringe, gcol, project)
	var ring_i: Array = _ring(p2, ring_r, half_i, fringe, icol, project)
	groove.fringes.append(ring_g[0])
	groove.cores.append(ring_g[1])
	inlay.fringes.append(ring_i[0])
	inlay.cores.append(ring_i[1])
	groove.material = null if cleared else groove_material
	groove.visible = true
	inlay.visible = true
	groove.queue_redraw()
	inlay.queue_redraw()


static func _past(a: Vector2, b: Vector2, extra: float) -> Vector2:
	return b + (b - a).normalized() * extra


static func _stroke(groove: EngravePlate, inlay: EngravePlate, a: Vector2, b: Vector2, half_g: float, half_i: float, fringe: float, gcol: Color, icol: Color, stones: Array[RunModel.Platform], project: Callable) -> void:
	for stone in stones:
		var clipped := _clip_segment(a, b, Vector2(stone.x, stone.z), stone.r * 0.98)
		if clipped.size() < 2:
			continue
		var g: Array = _strip(clipped[0], clipped[1], half_g, fringe, gcol, project)
		var i: Array = _strip(clipped[0], clipped[1], half_i, fringe, icol, project)
		if g.is_empty():
			continue
		groove.fringes.append(g[0])
		groove.cores.append(g[1])
		inlay.fringes.append(i[0])
		inlay.cores.append(i[1])


static func _clip_segment(a: Vector2, b: Vector2, c: Vector2, rad: float) -> PackedVector2Array:
	var pts := PackedVector2Array([a, b])
	var planes: Array = [
		[1.0, 1.0, rad + c.x + c.y],
		[-1.0, 1.0, rad - c.x + c.y],
		[1.0, -1.0, rad + c.x - c.y],
		[-1.0, -1.0, rad - c.x - c.y],
	]
	for plane in planes:
		if pts.size() < 2:
			return PackedVector2Array()
		pts = _clip_half(pts[0], pts[1], plane[0], plane[1], plane[2])
	return pts


static func _clip_half(a: Vector2, b: Vector2, nx: float, nz: float, limit: float) -> PackedVector2Array:
	var da := nx * a.x + nz * a.y - limit
	var db := nx * b.x + nz * b.y - limit
	var ain := da <= 0.0001
	var bin := db <= 0.0001
	if ain and bin:
		return PackedVector2Array([a, b])
	if not ain and not bin:
		return PackedVector2Array()
	var hit := a.lerp(b, clampf(da / (da - db), 0.0, 1.0))
	if ain:
		return PackedVector2Array([a, hit])
	return PackedVector2Array([hit, b])


static func _strip(a: Vector2, b: Vector2, half_w: float, fringe: float, col: Color, project: Callable) -> Array:
	var dir := b - a
	var length := dir.length()
	if length < 0.02:
		return []
	dir /= length
	var nrm := Vector2(-dir.y, dir.x)
	var pts := PackedVector2Array()
	var cols := PackedColorArray()
	var clear := Color(col.r, col.g, col.b, 0.0)
	for p in [a, b]:
		pts.append(project.call(p.x + nrm.x * (half_w + fringe), p.y + nrm.y * (half_w + fringe)))
		pts.append(project.call(p.x + nrm.x * half_w, p.y + nrm.y * half_w))
		pts.append(project.call(p.x - nrm.x * half_w, p.y - nrm.y * half_w))
		pts.append(project.call(p.x - nrm.x * (half_w + fringe), p.y - nrm.y * (half_w + fringe)))
		cols.append(clear)
		cols.append(col)
		cols.append(col)
		cols.append(clear)
	var fringe_idx := PackedInt32Array([0, 4, 5, 0, 5, 1, 3, 2, 6, 3, 6, 7])
	var core_idx := PackedInt32Array([1, 5, 6, 1, 6, 2])
	return [EngravePlate.Batch.new(fringe_idx, pts, cols), EngravePlate.Batch.new(core_idx, pts, cols)]


static func _ring(c: Vector2, radius: float, half_w: float, fringe: float, col: Color, project: Callable) -> Array:
	var steps := 40
	var pts := PackedVector2Array()
	var cols := PackedColorArray()
	var clear := Color(col.r, col.g, col.b, 0.0)
	var inner_fringe := maxf(radius - half_w - fringe, 0.02)
	for i in steps:
		var ang := TAU * float(i) / float(steps)
		var dir := Vector2(cos(ang), sin(ang))
		pts.append(project.call(c.x + dir.x * (radius + half_w + fringe), c.y + dir.y * (radius + half_w + fringe)))
		pts.append(project.call(c.x + dir.x * (radius + half_w), c.y + dir.y * (radius + half_w)))
		pts.append(project.call(c.x + dir.x * (radius - half_w), c.y + dir.y * (radius - half_w)))
		pts.append(project.call(c.x + dir.x * inner_fringe, c.y + dir.y * inner_fringe))
		cols.append(clear)
		cols.append(col)
		cols.append(col)
		cols.append(clear)
	var fringe_idx := PackedInt32Array()
	var core_idx := PackedInt32Array()
	for i in steps:
		var a := i * 4
		var b := ((i + 1) % steps) * 4
		fringe_idx.append_array([a, b, b + 1, a, b + 1, a + 1])
		fringe_idx.append_array([a + 3, a + 2, b + 2, a + 3, b + 2, b + 3])
		core_idx.append_array([a + 1, b + 1, b + 2, a + 1, b + 2, a + 2])
	return [EngravePlate.Batch.new(fringe_idx, pts, cols), EngravePlate.Batch.new(core_idx, pts, cols)]
