extends Area2D
## A brazier that lights up when the player passes; it becomes the respawn point.

var label := ""
var spawn := Vector2.ZERO
var trigger := Rect2()
var active := false
var _t := 0.0


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2
	monitorable = false
	var cs := CollisionShape2D.new()
	var s := RectangleShape2D.new()
	s.size = trigger.size
	cs.shape = s
	cs.position = trigger.get_center()
	add_child(cs)


func set_active(on: bool) -> void:
	active = on


func _process(delta: float) -> void:
	_t += delta
	queue_redraw()


func _draw() -> void:
	# brazier sits at the side of the trigger area that is closest to a wall
	var base := Vector2(trigger.end.x - 16 if spawn.x > 480 else trigger.position.x + 16, trigger.end.y)
	draw_rect(Rect2(base.x - 2, base.y - 14, 4, 14), Color("4a4450"))
	draw_colored_polygon(PackedVector2Array([
		base + Vector2(-9, -20), base + Vector2(9, -20), base + Vector2(6, -13), base + Vector2(-6, -13)
	]), Color("5f5868"))
	if active:
		var f := 1.0 + 0.15 * sin(_t * 11.0)
		draw_circle(base + Vector2(0, -26), 26 * f, Color(0.3, 0.8, 1.0, 0.08))
		draw_colored_polygon(PackedVector2Array([
			base + Vector2(-6, -20), base + Vector2(0, -20 - 14 * f), base + Vector2(6, -20)
		]), Color("4fd0ff"))
		draw_colored_polygon(PackedVector2Array([
			base + Vector2(-3, -20), base + Vector2(0, -20 - 8 * f), base + Vector2(3, -20)
		]), Color("d8f6ff"))
	else:
		draw_rect(Rect2(base.x - 5, base.y - 22, 10, 2), Color("2a2a30"))
