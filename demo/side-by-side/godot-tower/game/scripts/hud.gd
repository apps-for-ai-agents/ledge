extends CanvasLayer
## Coins, key, timer, deaths, on-screen messages and the victory panel.

var _root: Control
var _coin_label: Label
var _time_label: Label
var _death_label: Label
var _key_icon: Control
var _msg: Label
var _msg_time := 0.0
var _win_panel: Control
var _has_key := false
var _coin_pulse := 0.0
var _coin_icon: Control


func _ready() -> void:
	layer = 10
	_root = Control.new()
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)

	var bar := ColorRect.new()
	bar.color = Color(0, 0, 0, 0.45)
	bar.position = Vector2(8, 8)
	bar.size = Vector2(300, 34)
	_root.add_child(bar)

	var coin_icon := Control.new()
	_coin_icon = coin_icon
	coin_icon.position = Vector2(26, 25)
	coin_icon.draw.connect(func() -> void:
		var s := 1.0 + _coin_pulse * 0.4
		coin_icon.draw_circle(Vector2.ZERO, 8 * s, Color("b8860b"))
		coin_icon.draw_circle(Vector2.ZERO, 7 * s, Color("ffd34d"))
		coin_icon.draw_rect(Rect2(-1, -4, 2, 8), Color("e0a820")))
	_root.add_child(coin_icon)
	_coin_label = _make_label(Vector2(40, 12), 18)

	_key_icon = Control.new()
	_key_icon.position = Vector2(132, 25)
	_key_icon.draw.connect(_draw_key_icon)
	_root.add_child(_key_icon)

	_time_label = _make_label(Vector2(168, 12), 18)
	_death_label = _make_label(Vector2(250, 12), 18)
	_death_label.modulate = Color(1, 0.6, 0.6)

	_msg = Label.new()
	_msg.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_msg.set_anchors_preset(Control.PRESET_CENTER_BOTTOM)
	_msg.position = Vector2(0, 470)
	_msg.size = Vector2(960, 30)
	_msg.add_theme_font_size_override("font_size", 20)
	_msg.add_theme_color_override("font_outline_color", Color.BLACK)
	_msg.add_theme_constant_override("outline_size", 6)
	_root.add_child(_msg)

	set_deaths(0)


func _make_label(pos: Vector2, size: int) -> Label:
	var l := Label.new()
	l.position = pos
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_outline_color", Color.BLACK)
	l.add_theme_constant_override("outline_size", 4)
	_root.add_child(l)
	return l


func _draw_key_icon() -> void:
	var c := Color("ffcc33") if _has_key else Color(1, 1, 1, 0.18)
	_key_icon.draw_circle(Vector2(-6, 0), 5, c)
	_key_icon.draw_circle(Vector2(-6, 0), 2, Color(0, 0, 0, 0.6))
	_key_icon.draw_rect(Rect2(-2, -1.5, 14, 3), c)
	_key_icon.draw_rect(Rect2(7, 1, 2, 4), c)
	_key_icon.draw_rect(Rect2(10, 1, 2, 3), c)


func _process(delta: float) -> void:
	if _msg_time > 0.0:
		_msg_time -= delta
		_msg.modulate.a = clampf(_msg_time * 2.0, 0.0, 1.0)
	_coin_pulse = move_toward(_coin_pulse, 0.0, delta * 4.0)
	_coin_icon.queue_redraw()


func set_coins(n: int, total: int) -> void:
	_coin_label.text = "%d / %d" % [n, total]
	_coin_pulse = 1.0


func set_key(on: bool) -> void:
	_has_key = on
	_key_icon.queue_redraw()


func set_time(t: float) -> void:
	_time_label.text = "%d:%04.1f" % [int(t) / 60, fmod(t, 60.0)]


func set_deaths(n: int) -> void:
	_death_label.text = "x%d" % n
	_death_label.visible = n > 0


func show_message(text: String, seconds: float) -> void:
	_msg.text = text
	_msg_time = seconds
	_msg.modulate.a = 1.0


func show_win(coins: int, total: int, t: float, deaths: int) -> void:
	_msg_time = 0.0
	_msg.modulate.a = 0.0
	_win_panel = ColorRect.new()
	(_win_panel as ColorRect).color = Color(0.03, 0.02, 0.06, 0.75)
	_win_panel.set_anchors_preset(Control.PRESET_FULL_RECT)
	_win_panel.modulate.a = 0.0
	_root.add_child(_win_panel)

	var center := CenterContainer.new()
	center.set_anchors_preset(Control.PRESET_FULL_RECT)
	_win_panel.add_child(center)
	var box := VBoxContainer.new()
	box.alignment = BoxContainer.ALIGNMENT_CENTER
	box.add_theme_constant_override("separation", 12)
	center.add_child(box)

	var lines := [
		["You reached the top!", 40, Color("ffd34d")],
		["Coins: %d / %d%s" % [coins, total, "   - all found!" if coins == total else ""], 22, Color.WHITE],
		["Time: %d:%04.1f" % [int(t) / 60, fmod(t, 60.0)], 22, Color.WHITE],
		["Falls: %d" % deaths, 22, Color.WHITE],
		["Press R to climb again", 18, Color(0.8, 0.8, 0.9)],
	]
	for line in lines:
		var l := Label.new()
		l.text = line[0]
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		l.add_theme_font_size_override("font_size", line[1])
		l.add_theme_color_override("font_color", line[2])
		l.add_theme_color_override("font_outline_color", Color.BLACK)
		l.add_theme_constant_override("outline_size", 6)
		box.add_child(l)
	create_tween().tween_property(_win_panel, "modulate:a", 1.0, 0.6)
