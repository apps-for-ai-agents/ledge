extends CharacterBody2D
## The little explorer. The origin is at the feet.

signal jumped

const SPEED := 180.0
const GROUND_ACCEL := 1400.0
const GROUND_FRICTION := 1600.0
const AIR_ACCEL := 1000.0
const AIR_DRAG := 500.0
const GRAVITY := 1200.0
const JUMP_VELOCITY := -540.0   # ~121 px (almost 4 tiles) jump at full hold
const JUMP_CUT_GRAVITY := 1.6   # extra gravity while rising with jump released
const MAX_FALL := 720.0
const COYOTE_TIME := 0.1
const JUMP_BUFFER := 0.12
const SIZE := Vector2(18, 28)

var controls_enabled := true
var dead := false
var facing := 1
var coyote_t := 0.0
var buffer_t := 0.0
var jump_was_down := false
var anim_t := 0.0
var land_squash := 0.0


func _ready() -> void:
	collision_layer = 2   # player layer (pickups/hazards look for this)
	collision_mask = 1    # world
	floor_snap_length = 6.0
	floor_max_angle = deg_to_rad(50)
	var shape := RectangleShape2D.new()
	shape.size = SIZE
	var cs := CollisionShape2D.new()
	cs.shape = shape
	cs.position = Vector2(0, -SIZE.y / 2)
	add_child(cs)


func _physics_process(delta: float) -> void:
	if dead:
		return

	var dir := 0.0
	var jump_down := false
	if controls_enabled:
		dir = Input.get_axis("move_left", "move_right")
		jump_down = Input.is_action_pressed("jump")
	var jump_pressed := jump_down and not jump_was_down
	jump_was_down = jump_down

	var on_floor := is_on_floor()
	coyote_t = COYOTE_TIME if on_floor else coyote_t - delta
	buffer_t = JUMP_BUFFER if jump_pressed else buffer_t - delta

	# Gravity (with a shorter hop if the jump button is released early)
	var g := GRAVITY
	if velocity.y < 0.0 and not jump_down:
		g *= JUMP_CUT_GRAVITY
	velocity.y = minf(velocity.y + g * delta, MAX_FALL)

	if buffer_t > 0.0 and coyote_t > 0.0:
		velocity.y = JUMP_VELOCITY
		buffer_t = 0.0
		coyote_t = 0.0
		jumped.emit()

	var target := dir * SPEED
	var rate: float
	if on_floor:
		rate = GROUND_ACCEL if dir != 0.0 else GROUND_FRICTION
	else:
		rate = AIR_ACCEL if dir != 0.0 else AIR_DRAG
	velocity.x = move_toward(velocity.x, target, rate * delta)
	if dir != 0.0:
		facing = 1 if dir > 0.0 else -1

	var was_on_floor := on_floor
	var fall_speed := velocity.y
	move_and_slide()
	if is_on_floor() and not was_on_floor and fall_speed > 250.0:
		land_squash = 1.0

	anim_t += delta * (abs(velocity.x) / SPEED) * 12.0
	land_squash = move_toward(land_squash, 0.0, delta * 6.0)
	queue_redraw()


func die() -> void:
	dead = true
	velocity = Vector2.ZERO
	var tw := create_tween()
	tw.tween_property(self, "modulate", Color(1, 0.2, 0.2, 1), 0.08)
	tw.tween_property(self, "modulate", Color(1, 0.2, 0.2, 0), 0.4)


func respawn(at: Vector2) -> void:
	global_position = at
	velocity = Vector2.ZERO
	jump_was_down = true   # don't jump instantly if the button is still held
	buffer_t = 0.0
	dead = false
	modulate = Color(1, 1, 1, 0)
	var tw := create_tween()
	tw.tween_property(self, "modulate", Color.WHITE, 0.25)
	for c in get_children():
		if c is Camera2D:
			c.reset_smoothing()


# ---------------------------------------------------------------- drawing

func _r(x: float, y: float, w: float, h: float, c: Color) -> void:
	# Draw a rectangle mirrored by facing direction.
	if facing < 0:
		x = -x - w
	draw_rect(Rect2(x, y, w, h), c)


func _draw() -> void:
	var sq := land_squash * 0.25
	draw_set_transform(Vector2.ZERO, 0.0, Vector2(1.0 + sq, 1.0 - sq))

	var skin := Color("f2c49b")
	var shirt := Color("c9a45c")
	var shirt_dark := Color("a3803f")
	var pants := Color("5b4632")
	var boots := Color("3a2a1d")
	var helmet := Color("e8dcb5")
	var helmet_band := Color("8a6a3a")
	var pack := Color("7a4e2a")
	var scarf := Color("d9483b")

	var airborne := not is_on_floor()
	var step := sin(anim_t)
	var la := 0.0
	var lb := 0.0
	if airborne:
		la = -2.0
		lb = 2.0
	elif abs(velocity.x) > 10.0:
		la = step * 3.0
		lb = -step * 3.0

	# shadow
	if not airborne:
		draw_ellipse_shadow()
	# legs + boots
	_r(-5 + la, -10, 4, 7, pants)
	_r(1 + lb, -10, 4, 7, pants)
	_r(-6 + la, -4, 6, 4, boots)
	_r(0 + lb, -4, 6, 4, boots)
	# backpack
	_r(-10, -21, 5, 10, pack)
	_r(-10, -21, 5, 2, Color("94643a"))
	# torso
	_r(-6, -21, 12, 11, shirt)
	_r(-6, -12, 12, 2, shirt_dark)    # belt line
	_r(-1, -12, 3, 2, Color("e0c060")) # buckle
	# arm (swings when walking)
	var arm := 0.0 if airborne else -step * 2.0
	if airborne:
		_r(3, -26, 3, 7, shirt_dark)
		_r(3, -28, 3, 3, skin)
	else:
		_r(2 + arm, -20, 3, 8, shirt_dark)
		_r(2 + arm, -13, 3, 3, skin)
	# scarf
	_r(-6, -22, 12, 2, scarf)
	_r(-8, -22, 3, 4, scarf)
	# head
	_r(-5, -29, 10, 8, skin)
	_r(2, -26, 2, 2, Color("2b1d14"))   # eye
	_r(4, -24, 1, 1, Color("d99a7a"))   # cheek
	# pith helmet
	_r(-8, -30, 16, 2, helmet)
	_r(-5, -34, 10, 4, helmet)
	_r(-5, -31, 10, 1, helmet_band)
	_r(-3, -35, 6, 1, helmet)
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)


func draw_ellipse_shadow() -> void:
	draw_rect(Rect2(-8, -1, 16, 2), Color(0, 0, 0, 0.25))
