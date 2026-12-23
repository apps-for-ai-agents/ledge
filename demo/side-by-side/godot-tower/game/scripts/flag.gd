extends Area2D
## Goal flag at the top of the tower. Origin = bottom of the pole.

var _t := 0.0
var _raised := 0.0   # 0 = half-mast, 1 = fully raised (after win)
var _won := false


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2
	monitorable = false
	var cs := CollisionShape2D.new()
	var s := RectangleShape2D.new()
	s.size = Vector2(28, 80)
	cs.shape = s
	cs.position = Vector2(0, -40)
	add_child(cs)


func raise_flag() -> void:
	_won = true
	create_tween().tween_property(self, "_raised", 1.0, 0.8).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)


func _process(delta: float) -> void:
	_t += delta
	queue_redraw()


func _draw() -> void:
	var pole_h := 84.0
	# glow
	draw_circle(Vector2(0, -50), 40 + 4 * sin(_t * 2.0), Color(1, 0.9, 0.4, 0.06))
	# base stones
	draw_rect(Rect2(-10, -6, 20, 6), Color("5d5866"))
	draw_rect(Rect2(-7, -10, 14, 4), Color("736d7d"))
	# pole
	draw_rect(Rect2(-2, -pole_h, 3, pole_h - 6), Color("c8b88a"))
	draw_circle(Vector2(0, -pole_h), 3, Color("ffd34d"))
	# waving cloth
	var top := -pole_h + 4 + (1.0 - _raised) * 26.0
	var pts := PackedVector2Array()
	var steps := 8
	var length := 34.0
	var height := 22.0
	for i in steps + 1:
		var x := 1.0 + length * i / steps
		pts.append(Vector2(x, top + sin(_t * 6.0 - i * 0.7) * (i / float(steps)) * 3.0))
	for i in range(steps, -1, -1):
		var x := 1.0 + length * i / steps
		pts.append(Vector2(x, top + height + sin(_t * 6.0 - i * 0.7) * (i / float(steps)) * 3.0))
	var col := Color("e0453a") if not _won else Color("3ad17a")
	draw_colored_polygon(pts, col)
	# emblem
	draw_circle(Vector2(16, top + height / 2 + sin(_t * 6.0 - 3.0) * 1.5), 4, Color(1, 1, 1, 0.85))
