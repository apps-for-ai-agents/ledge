extends Area2D
## A coin or the door key. Emits `collected(kind, self)` when the player touches it.

signal collected(kind: String, node: Node)

var kind := "coin"
var _t := 0.0
var _taken := false
var _base_y := 0.0


func _ready() -> void:
	collision_layer = 0
	collision_mask = 2   # player
	monitorable = false
	_t = position.x * 0.05   # desync animations
	_base_y = position.y
	var cs := CollisionShape2D.new()
	var shape := CircleShape2D.new()
	shape.radius = 9.0 if kind == "coin" else 12.0
	cs.shape = shape
	add_child(cs)
	body_entered.connect(_on_body_entered)


func _on_body_entered(body: Node) -> void:
	if _taken or not body is CharacterBody2D:
		return
	_taken = true
	collected.emit(kind, self)
	set_deferred("monitoring", false)
	var tw := create_tween().set_parallel(true)
	tw.tween_property(self, "position:y", position.y - 24, 0.35).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_QUAD)
	tw.tween_property(self, "modulate:a", 0.0, 0.35)
	tw.chain().tween_callback(queue_free)


func _process(delta: float) -> void:
	_t += delta
	if not _taken:
		position.y = _base_y + sin(_t * 3.0) * 2.0
	queue_redraw()


func _draw() -> void:
	if kind == "coin":
		var w := absf(cos(_t * 3.5))
		draw_circle(Vector2.ZERO, 11, Color(1, 0.85, 0.3, 0.12))
		draw_set_transform(Vector2.ZERO, 0.0, Vector2(maxf(w, 0.15), 1.0))
		draw_circle(Vector2.ZERO, 7, Color("b8860b"))
		draw_circle(Vector2.ZERO, 6, Color("ffd34d"))
		draw_rect(Rect2(-1, -4, 2, 8), Color("e0a820"))
		draw_circle(Vector2(-2, -3), 1.5, Color("fff3b0"))
		draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
	else:
		var glow := 0.5 + 0.5 * sin(_t * 4.0)
		draw_circle(Vector2.ZERO, 16 + glow * 3, Color(1, 0.85, 0.3, 0.12))
		draw_circle(Vector2.ZERO, 11, Color(1, 0.85, 0.3, 0.1))
		var gold := Color("ffcc33")
		var dark := Color("a87a10")
		draw_set_transform(Vector2.ZERO, -0.5, Vector2.ONE)
		# ring
		draw_circle(Vector2(-7, 0), 6, dark)
		draw_circle(Vector2(-7, 0), 5, gold)
		draw_circle(Vector2(-7, 0), 2.5, Color(0.1, 0.08, 0.14))
		# shaft and teeth
		draw_rect(Rect2(-2, -1.5, 13, 3), gold)
		draw_rect(Rect2(6, 1, 2, 4), gold)
		draw_rect(Rect2(9, 1, 2, 3), gold)
		draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
		# sparkle
		var s := Vector2(8, -9)
		var a := glow
		draw_line(s + Vector2(-3, 0), s + Vector2(3, 0), Color(1, 1, 0.8, a), 1.0)
		draw_line(s + Vector2(0, -3), s + Vector2(0, 3), Color(1, 1, 0.8, a), 1.0)
