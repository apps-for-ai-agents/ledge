extends AnimatableBody2D
## Stone slab that glides back and forth over the spike pit,
## pausing at each end so the player can step on and off.

const SIZE := Vector2(96, 16)
const TRAVEL_TIME := 4.0
const PAUSE_TIME := 1.4

var point_a := Vector2(320, 704)   # top-left corner at the left stop
var point_b := Vector2(672, 704)   # top-left corner at the right stop

## "pause_a", "to_b", "pause_b", "to_a" (read by the autoplay bot)
var state := "pause_a"
var _t := 0.0
var _glow := 0.0


func _ready() -> void:
	sync_to_physics = true
	collision_layer = 1
	collision_mask = 0
	position = point_a
	var cs := CollisionShape2D.new()
	var s := RectangleShape2D.new()
	s.size = SIZE
	cs.shape = s
	cs.position = SIZE / 2
	add_child(cs)


func _physics_process(delta: float) -> void:
	_t += delta
	match state:
		"pause_a":
			position = point_a
			if _t >= PAUSE_TIME:
				_next("to_b")
		"to_b":
			position = point_a.lerp(point_b, smoothstep(0.0, 1.0, minf(_t / TRAVEL_TIME, 1.0)))
			if _t >= TRAVEL_TIME:
				_next("pause_b")
		"pause_b":
			position = point_b
			if _t >= PAUSE_TIME:
				_next("to_a")
		"to_a":
			position = point_b.lerp(point_a, smoothstep(0.0, 1.0, minf(_t / TRAVEL_TIME, 1.0)))
			if _t >= TRAVEL_TIME:
				_next("pause_a")


func _next(s: String) -> void:
	state = s
	_t = 0.0


func _process(delta: float) -> void:
	_glow += delta
	queue_redraw()


func _draw() -> void:
	var w := SIZE.x
	var h := SIZE.y
	draw_rect(Rect2(0, 0, w, h), Color("6e6a7c"))
	draw_rect(Rect2(0, 0, w, 3), Color("a39fb3"))
	draw_rect(Rect2(0, h - 3, w, 3), Color("44404f"))
	draw_rect(Rect2(32, 3, 1, h - 6), Color("44404f"))
	draw_rect(Rect2(64, 3, 1, h - 6), Color("44404f"))
	# glowing rune showing it's magic-powered
	var a := 0.55 + 0.45 * sin(_glow * 3.0)
	var rune := Color(0.4, 0.95, 1.0, a)
	draw_line(Vector2(42, 6), Vector2(48, 11), rune, 2.0)
	draw_line(Vector2(48, 11), Vector2(54, 6), rune, 2.0)
	draw_circle(Vector2(48, 5), 1.5, rune)
	draw_rect(Rect2(8, h, w - 16, 6), Color(0.4, 0.95, 1.0, 0.12 * a))
	draw_rect(Rect2(20, h + 6, w - 40, 6), Color(0.4, 0.95, 1.0, 0.07 * a))
