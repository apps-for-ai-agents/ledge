extends Area2D


func _ready() -> void:
	body_entered.connect(_on_body_entered)


func _on_body_entered(body: Node2D) -> void:
	if body.name != "Player":
		return
	var layer := CanvasLayer.new()
	var label := Label.new()
	label.text = "You made it!"
	label.add_theme_font_size_override("font_size", 48)
	label.add_theme_color_override("font_color", Color.WHITE)
	label.add_theme_color_override("font_outline_color", Color(0.1, 0.1, 0.15))
	label.add_theme_constant_override("outline_size", 10)
	label.position = Vector2(330, 40)
	layer.add_child(label)
	get_tree().current_scene.add_child(layer)
