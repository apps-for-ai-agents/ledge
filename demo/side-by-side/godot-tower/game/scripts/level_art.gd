extends Node2D
## Draws the crumbling stone blocks and broken ledges of the tower.

var solids: Array[Rect2] = []
var ledges: Array[Rect2] = []
var tile := 32

var _solid_cells := {}


func _ready() -> void:
	for r in solids:
		for cx in range(int(r.position.x) / tile, int(r.end.x) / tile):
			for cy in range(int(r.position.y) / tile, int(r.end.y) / tile):
				_solid_cells[Vector2i(cx, cy)] = true
	queue_redraw()


func _h(v: Vector2i, salt: int = 0) -> float:
	# Deterministic 0..1 pseudo-random number for a cell.
	var n := hash(Vector3i(v.x, v.y, salt))
	return float(n % 10007) / 10007.0


func _draw() -> void:
	for cell in _solid_cells:
		_draw_block(cell)
	for cell in _solid_cells:
		if not _solid_cells.has(cell + Vector2i(0, -1)):
			_draw_moss(cell)
	for r in ledges:
		_draw_ledge(r)


func _draw_block(cell: Vector2i) -> void:
	var p := Vector2(cell * tile)
	var shade := 0.85 + _h(cell) * 0.3
	var base := Color(0.36, 0.34, 0.40) * shade
	base.a = 1.0
	draw_rect(Rect2(p, Vector2(tile, tile)), base.darkened(0.45))   # mortar
	# Staggered bricks: one long + two halves, alternating per cell
	var half := tile / 2.0
	var long_row := 0.0 if (cell.x + cell.y) % 2 == 0 else half
	var split_row := half - long_row
	draw_rect(Rect2(p.x + 1, p.y + long_row + 1, tile - 2, half - 2), base)
	draw_rect(Rect2(p.x + 1, p.y + split_row + 1, half - 2, half - 2), base.darkened(0.07))
	draw_rect(Rect2(p.x + half + 1, p.y + split_row + 1, half - 2, half - 2), base.lightened(0.04))
	# highlights / shading
	draw_rect(Rect2(p.x, p.y + 1, tile, 1), Color(1, 1, 1, 0.07))
	# cracks on some blocks
	if _h(cell, 1) < 0.18:
		var a := p + Vector2(6 + _h(cell, 2) * 18, 3)
		var b := a + Vector2(-4 + _h(cell, 3) * 8, 9)
		var c := b + Vector2(-5 + _h(cell, 4) * 10, 10)
		draw_polyline(PackedVector2Array([a, b, c]), Color(0.08, 0.07, 0.1, 0.8), 1.0)
	# chipped corners for a ruined look
	if _h(cell, 5) < 0.12 and not _solid_cells.has(cell + Vector2i(0, -1)):
		draw_colored_polygon(PackedVector2Array([p, p + Vector2(7, 0), p + Vector2(0, 6)]), Color(0.05, 0.04, 0.08))


func _draw_moss(cell: Vector2i) -> void:
	var p := Vector2(cell * tile)
	var moss := Color("4f7a3a")
	var moss_light := Color("78a852")
	draw_rect(Rect2(p.x, p.y, tile, 3), moss)
	for i in 4:
		var x := p.x + i * 8 + _h(cell, 10 + i) * 4
		draw_rect(Rect2(x, p.y - 2, 2, 2), moss_light)
	# hanging vines on some edges
	if _h(cell, 20) < 0.15 and not _solid_cells.has(cell + Vector2i(0, 1)):
		var x := p.x + 6 + _h(cell, 21) * 20
		var length := 10 + _h(cell, 22) * 28
		draw_line(Vector2(x, p.y + tile), Vector2(x, p.y + tile + length), moss, 2.0)
		draw_rect(Rect2(x - 2, p.y + tile + length * 0.5, 3, 3), moss_light)


func _draw_ledge(r: Rect2) -> void:
	var stone := Color("7b7468")
	var dark := Color("4a443d")
	var light := Color("a59d8d")
	# jagged broken ends
	var poly := PackedVector2Array([
		r.position + Vector2(0, 2),
		r.position + Vector2(3, 0),
		Vector2(r.end.x - 3, r.position.y),
		Vector2(r.end.x, r.position.y + 3),
		Vector2(r.end.x - 2, r.position.y + 9),
		Vector2(r.end.x - 5, r.end.y),
		Vector2(r.position.x + 6, r.end.y),
		Vector2(r.position.x + 2, r.position.y + 10),
	])
	draw_colored_polygon(poly, stone)
	draw_rect(Rect2(r.position.x + 3, r.position.y, r.size.x - 6, 3), light)
	draw_rect(Rect2(r.position.x + 6, r.end.y - 3, r.size.x - 11, 3), dark)
	# seams between slabs
	var x := r.position.x + 32
	while x < r.end.x - 4:
		draw_line(Vector2(x, r.position.y + 3), Vector2(x, r.end.y - 2), dark, 1.0)
		x += 32
	# little support brackets underneath
	for bx in [r.position.x + 10, r.end.x - 18]:
		draw_colored_polygon(PackedVector2Array([
			Vector2(bx, r.end.y), Vector2(bx + 8, r.end.y), Vector2(bx + 4, r.end.y + 7)
		]), dark)
	# moss tufts
	var mx := r.position.x + 5
	while mx < r.end.x - 6:
		if (int(mx) / 7 + int(r.position.y)) % 3 == 0:
			draw_rect(Rect2(mx, r.position.y - 2, 3, 2), Color("78a852"))
		mx += 7
