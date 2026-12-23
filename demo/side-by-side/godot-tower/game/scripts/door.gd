extends StaticBody2D
## Locked wooden door. Emits `touched` when the player bumps into it;
## the game decides whether to call `open()`.

signal touched

var rect := Rect2(388, 832, 24, 224)
var is_open := false
var player_touching := false

var _shape: CollisionShape2D
var _visual: Node2D
var _shake := 0.0


func _ready() -> void:
	collision_layer = 1
	collision_mask = 0
	position = rect.position
	_shape = CollisionShape2D.new()
	var s := RectangleShape2D.new()
	s.size = rect.size
	_shape.shape = s
	_shape.position = rect.size / 2
	add_child(_shape)

	# Slightly larger sensor so we know when the player pushes against the door.
	var sensor := Area2D.new()
	sensor.collision_layer = 0
	sensor.collision_mask = 2
	sensor.monitorable = false
	var scs := CollisionShape2D.new()
	var ss := RectangleShape2D.new()
	ss.size = rect.size + Vector2(8, -8)
	scs.shape = ss
	scs.position = rect.size / 2
	sensor.add_child(scs)
	add_child(sensor)
	sensor.body_entered.connect(func(b: Node) -> void:
		if b is CharacterBody2D:
			player_touching = true
			touched.emit())
	sensor.body_exited.connect(func(b: Node) -> void:
		if b is CharacterBody2D:
			player_touching = false)

	_visual = Node2D.new()
	add_child(_visual)
	_visual.draw.connect(_draw_door)


func open() -> void:
	if is_open:
		return
	is_open = true
	_shape.set_deferred("disabled", true)
	var tw := create_tween()
	tw.tween_property(self, "_shake", 1.0, 0.15)
	tw.tween_property(_visual, "scale:y", 0.04, 0.9).set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	tw.parallel().tween_property(self, "_shake", 0.0, 0.9)


func _process(_delta: float) -> void:
	_visual.position.x = sin(Time.get_ticks_msec() * 0.08) * 1.5 * _shake
	_visual.queue_redraw()


func _draw_door() -> void:
	var w := rect.size.x
	var h := rect.size.y
	var wood := Color("6b4423")
	var wood_dark := Color("4a2e17")
	var iron := Color("3c3c44")
	var rivet := Color("8a8a96")
	_visual.draw_rect(Rect2(-4, 0, w + 8, h), Color("2a2530"))
	_visual.draw_rect(Rect2(0, 0, w, h), wood)
	for i in 3:
		_visual.draw_line(Vector2(w * (i + 1) / 4.0, 0), Vector2(w * (i + 1) / 4.0, h), wood_dark, 1.0)
	for y in [16.0, h * 0.5 - 6, h - 28]:
		_visual.draw_rect(Rect2(0, y, w, 8), iron)
		_visual.draw_rect(Rect2(3, y + 3, 2, 2), rivet)
		_visual.draw_rect(Rect2(w - 5, y + 3, 2, 2), rivet)
	if not is_open:
		# padlock + keyhole
		var c := Vector2(w / 2, h * 0.5 + 22)
		_visual.draw_arc(c + Vector2(0, -8), 5, PI, TAU, 10, Color("c9a227"), 2.0)
		_visual.draw_rect(Rect2(c.x - 7, c.y - 8, 14, 12), Color("e0b030"))
		_visual.draw_circle(c + Vector2(0, -3), 2, Color(0.1, 0.08, 0.1))
		_visual.draw_rect(Rect2(c.x - 1, c.y - 3, 2, 5), Color(0.1, 0.08, 0.1))
