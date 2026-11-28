class_name EngravePlate
extends Node2D

## One filled stroke of a hold mark. The fringe draws under the core so joints stay clean.

var fringes: Array[Batch] = []
var cores: Array[Batch] = []


func _draw() -> void:
	var item := get_canvas_item()
	for batch in fringes:
		RenderingServer.canvas_item_add_triangle_array(item, batch.indices, batch.points, batch.colors)
	for batch in cores:
		RenderingServer.canvas_item_add_triangle_array(item, batch.indices, batch.points, batch.colors)


class Batch:
	var indices: PackedInt32Array
	var points: PackedVector2Array
	var colors: PackedColorArray

	func _init(indices: PackedInt32Array, points: PackedVector2Array, colors: PackedColorArray) -> void:
		self.indices = indices
		self.points = points
		self.colors = colors
