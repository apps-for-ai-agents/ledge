extends Node2D
## Back wall of the tower: dark bricks, broken windows to the night sky,
## cracks, roots and a few torches.

var tower_size := Vector2(960, 1600)

const WINDOWS := [
	Rect2(96, 1380, 48, 72), Rect2(800, 1200, 48, 72), Rect2(160, 880, 48, 72),
	Rect2(560, 560, 64, 96), Rect2(160, 160, 48, 72), Rect2(448, 40, 48, 64),
]
const HOLES := [Rect2(600, 1260, 70, 40), Rect2(250, 420, 90, 50), Rect2(820, 300, 60, 40)]
const TORCHES := [Vector2(256, 1460), Vector2(864, 1280), Vector2(544, 980), Vector2(96, 820),
		Vector2(448, 640), Vector2(736, 380), Vector2(256, 260)]

var _t := 0.0
var _lights: Node2D


func _ready() -> void:
	# Static wall is drawn once; only the torch light layer redraws each frame.
	_lights = Node2D.new()
	_lights.name = "TorchLights"
	add_child(_lights)
	_lights.draw.connect(_draw_torches)


func _process(delta: float) -> void:
	_t += delta
	_lights.queue_redraw()


func _draw_torches() -> void:
	for t in TORCHES:
		var flick := 0.85 + 0.15 * sin(_t * 9.0 + t.x) * sin(_t * 5.3 + t.y)
		for r in [70.0, 46.0, 26.0]:
			_lights.draw_circle(t + Vector2(0, -8), r * flick, Color(1.0, 0.6, 0.2, 0.05))
		_lights.draw_rect(Rect2(t.x - 2, t.y - 4, 4, 12), Color("5a3b22"))
		_lights.draw_rect(Rect2(t.x - 4, t.y - 6, 8, 3), Color("3a3a40"))
		_lights.draw_circle(t + Vector2(0, -10), 4.0 * flick, Color("ff9a2e"))
		_lights.draw_circle(t + Vector2(0, -11), 2.0 * flick, Color("ffe27a"))


func _draw() -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 1234
	draw_rect(Rect2(Vector2.ZERO, tower_size), Color("1d1a26"))
	# bricks
	var bw := 32.0
	var bh := 16.0
	var y := 0.0
	var row := 0
	while y < tower_size.y:
		var x := -16.0 if row % 2 == 1 else 0.0
		while x < tower_size.x:
			var v := rng.randf_range(0.8, 1.15)
			var depth := 1.0 - y / tower_size.y * 0.25   # a little lighter higher up
			var c := Color(0.17 * v * (1.2 - depth * 0.2), 0.155 * v, 0.21 * v)
			draw_rect(Rect2(x + 1, y + 1, bw - 2, bh - 2), c)
			if rng.randf() < 0.04:
				draw_rect(Rect2(x + 1, y + 1, bw - 2, bh - 2), Color(0.09, 0.08, 0.12))
			x += bw
		y += bh
		row += 1

	# crumbling holes in the back wall
	for h in HOLES:
		_draw_sky(h, rng)
		draw_rect(h, Color(0.1, 0.08, 0.14, 0.4), false, 2.0)

	# arched windows
	for w in WINDOWS:
		_draw_window(w, rng)

	# large cracks
	for i in 14:
		var p := Vector2(rng.randf_range(40, tower_size.x - 40), rng.randf_range(40, tower_size.y - 40))
		var pts := PackedVector2Array([p])
		for j in 5:
			p += Vector2(rng.randf_range(-12, 12), rng.randf_range(8, 18))
			pts.append(p)
		draw_polyline(pts, Color(0.06, 0.05, 0.08), 1.5)

	# hanging roots
	for i in 18:
		var x := rng.randf_range(40, tower_size.x - 40)
		var top := rng.randf_range(32, tower_size.y - 200)
		var length := rng.randf_range(30, 90)
		draw_line(Vector2(x, top), Vector2(x + rng.randf_range(-6, 6), top + length), Color("2f4a2a"), 2.0)

	# darken the bottom (deep in the tower) and vignette the sides
	for i in 8:
		draw_rect(Rect2(0, tower_size.y - 40 * (i + 1), tower_size.x, 40), Color(0, 0, 0, 0.03))


func _draw_sky(r: Rect2, rng: RandomNumberGenerator) -> void:
	var top := Color("1b2350")
	var bottom := Color("40306a")
	var steps := 8
	for i in steps:
		var c := top.lerp(bottom, float(i) / steps)
		draw_rect(Rect2(r.position.x, r.position.y + r.size.y * i / steps, r.size.x, r.size.y / steps + 1), c)
	for i in 3:
		var s := Vector2(rng.randf_range(r.position.x + 3, r.end.x - 3), rng.randf_range(r.position.y + 3, r.end.y - 3))
		draw_rect(Rect2(s, Vector2(2, 2)), Color(1, 1, 0.9, rng.randf_range(0.5, 1.0)))


func _draw_window(r: Rect2, rng: RandomNumberGenerator) -> void:
	var frame := Color("4b4556")
	draw_rect(r.grow(5), frame)
	draw_circle(Vector2(r.get_center().x, r.position.y), r.size.x / 2 + 5, frame)
	draw_circle(Vector2(r.get_center().x, r.position.y), r.size.x / 2, Color("1b2350"))
	_draw_sky(r, rng)
	if r.position.y < 100:
		# moon in the top window
		draw_circle(Vector2(r.position.x + 30, r.position.y + 14), 9, Color("f3eac0"))
		draw_circle(Vector2(r.position.x + 34, r.position.y + 11), 8, Color("1b2350"))
	# broken sill
	draw_rect(Rect2(r.position.x - 8, r.end.y + 2, r.size.x + 16, 6), Color("5a5366"))
