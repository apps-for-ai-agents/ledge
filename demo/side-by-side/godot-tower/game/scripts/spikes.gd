extends Area2D
## A row of rusty spikes lining the bottom of the pit.

var rect := Rect2(320, 784, 448, 16)


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2
	monitorable = false
	var cs := CollisionShape2D.new()
	var s := RectangleShape2D.new()
	# Hitbox a bit shorter than the art so grazing a tip isn't instant death.
	s.size = Vector2(rect.size.x, rect.size.y - 4)
	cs.shape = s
	cs.position = rect.get_center() + Vector2(0, 2)
	add_child(cs)
	queue_redraw()


func _draw() -> void:
	# dark pit floor glow
	draw_rect(Rect2(rect.position.x, rect.position.y - 70, rect.size.x, 86), Color(0.5, 0.05, 0.05, 0.08))
	draw_rect(Rect2(rect.position.x, rect.position.y - 30, rect.size.x, 46), Color(0.5, 0.05, 0.05, 0.08))
	var x := rect.position.x
	var base_y := rect.end.y
	var i := 0
	while x < rect.end.x:
		var h := 16.0 if i % 2 == 0 else 12.0
		var pts := PackedVector2Array([Vector2(x, base_y), Vector2(x + 8, base_y - h), Vector2(x + 16, base_y)])
		draw_colored_polygon(pts, Color("8d8f99"))
		draw_colored_polygon(PackedVector2Array([Vector2(x + 8, base_y - h), Vector2(x + 16, base_y), Vector2(x + 10, base_y)]), Color("5a5c66"))
		draw_line(Vector2(x + 8, base_y - h), Vector2(x + 8, base_y - h + 4), Color("d0d2dc"), 1.0)
		if i % 5 == 2:
			draw_rect(Rect2(x + 6, base_y - 6, 3, 3), Color("8a3a20"))   # rust
		x += 16
		i += 1
