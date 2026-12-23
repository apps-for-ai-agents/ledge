extends Node2D
## Builds the ruined tower level and runs the game rules
## (coins, key + locked door, spike pit, checkpoints, win flag).

const T := 32
const TOWER_W := 30
const TOWER_H := 50

const PlayerScript := preload("res://scripts/player.gd")
const LevelArt := preload("res://scripts/level_art.gd")
const BackgroundArt := preload("res://scripts/background.gd")
const PickupScript := preload("res://scripts/pickup.gd")
const DoorScript := preload("res://scripts/door.gd")
const SpikesScript := preload("res://scripts/spikes.gd")
const PlatformScript := preload("res://scripts/moving_platform.gd")
const FlagScript := preload("res://scripts/flag.gd")
const CheckpointScript := preload("res://scripts/checkpoint.gd")
const HudScript := preload("res://scripts/hud.gd")
const BotScript := preload("res://scripts/bot.gd")

# Level layout, in tiles: [x, y, w, h]. y grows downward; the tower top is row 0.
const SOLIDS := [
	[0, 0, 1, 50],    # left wall
	[29, 0, 1, 50],   # right wall
	[1, 0, 28, 1],    # roof
	[1, 48, 28, 2],   # ground floor
	[1, 33, 22, 1],   # 2nd floor (the key room), open on the right to climb in
	[5, 25, 24, 1],   # 3rd floor (ceiling of the key room / bottom of the spike pit)
	[5, 22, 5, 3],    # left bank of the spike pit
	[24, 22, 5, 3],   # right bank of the spike pit
]

# One-way ledges you can jump up through, in tiles: [x, y, w]
const LEDGES := [
	[4, 45, 6], [11, 42, 6], [17, 39, 6], [23, 36, 6],   # zig-zag up from the ground
	[16, 30, 5],                                         # key ledge
	[1, 30, 4], [1, 27, 4], [1, 24, 4],                  # shaft behind the locked door
	[25, 19, 4], [19, 16, 5], [12, 13, 5], [5, 10, 5], [12, 7, 6],  # upper climb
	[20, 4, 9],                                          # summit
]

# Coin cells (tile coordinates; a coin floats in the middle of the cell).
const COINS := [
	[10, 47], [14, 47], [18, 47],
	[6, 44], [8, 44], [13, 41], [15, 41], [19, 38], [21, 38], [26, 35],
	[8, 32], [15, 32], [20, 32],
	[2, 29], [3, 26],
	[14, 21], [17, 21], [20, 21],
	[27, 18], [21, 15], [14, 12], [7, 9], [14, 6], [16, 6], [22, 3],
]

const START := Vector2(64, 1536)
const KEY_POS := Vector2(592, 942)
const DOOR_RECT := Rect2(388, 832, 24, 224)
const PIT_RECT := Rect2(320, 784, 448, 16)
const PLATFORM_LEFT := Vector2(320, 704)
const PLATFORM_RIGHT := Vector2(672, 704)
const FLAG_POS := Vector2(880, 128)

# name, spawn point, trigger rect
const CHECKPOINTS := [
	["Key Room", Vector2(690, 1056), Rect2(600, 990, 136, 66)],
	["Spike Pit", Vector2(230, 704), Rect2(160, 640, 160, 64)],
	["Upper Tower", Vector2(850, 704), Rect2(768, 640, 160, 64)],
]

var player: CharacterBody2D
var hud: CanvasLayer
var platform: AnimatableBody2D
var door: StaticBody2D

var coins := 0
var coins_total := 0
var has_key := false
var deaths := 0
var won := false
var elapsed := 0.0
var respawn_point := START
var checkpoint_nodes: Array = []


func _enter_tree() -> void:
	_setup_input()


func _ready() -> void:
	var bg := Node2D.new()
	bg.set_script(BackgroundArt)
	bg.name = "Background"
	bg.z_index = -10
	bg.tower_size = Vector2(TOWER_W * T, TOWER_H * T)
	add_child(bg)

	_build_geometry()
	_build_hazards_and_props()
	_build_pickups()
	_build_player()

	hud = CanvasLayer.new()
	hud.set_script(HudScript)
	hud.name = "HUD"
	add_child(hud)
	hud.set_coins(coins, coins_total)
	hud.show_message("Climb the ruined tower!  Arrows / WASD to move, Space to jump.", 5.0)

	var args := OS.get_cmdline_user_args()
	if "--autoplay" in args or "--autoplay-hazard" in args:
		var bot := Node.new()
		bot.set_script(BotScript)
		bot.name = "Bot"
		bot.main = self
		bot.test_hazard = "--autoplay-hazard" in args
		add_child(bot)


func _process(delta: float) -> void:
	if not won:
		elapsed += delta
		hud.set_time(elapsed)
	# Also open the door if the player is already leaning on it when the key arrives.
	if has_key and not door.is_open and door.player_touching:
		_on_door_touched()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("restart"):
		get_tree().reload_current_scene()


# ---------------------------------------------------------------- building

func _build_geometry() -> void:
	var solids_px: Array[Rect2] = []
	var body := StaticBody2D.new()
	body.name = "Solids"
	add_child(body)
	for r in SOLIDS:
		var rect := Rect2(r[0] * T, r[1] * T, r[2] * T, r[3] * T)
		solids_px.append(rect)
		var cs := CollisionShape2D.new()
		var shape := RectangleShape2D.new()
		shape.size = rect.size
		cs.shape = shape
		cs.position = rect.get_center()
		body.add_child(cs)

	var ledges_px: Array[Rect2] = []
	for l in LEDGES:
		var rect := Rect2(l[0] * T, l[1] * T, l[2] * T, 16)
		ledges_px.append(rect)
		var ledge := StaticBody2D.new()
		ledge.name = "Ledge"
		var cs := CollisionShape2D.new()
		var shape := RectangleShape2D.new()
		shape.size = rect.size
		cs.shape = shape
		cs.position = rect.get_center()
		cs.one_way_collision = true
		cs.one_way_collision_margin = 4.0
		ledge.add_child(cs)
		add_child(ledge)

	var art := Node2D.new()
	art.set_script(LevelArt)
	art.name = "LevelArt"
	art.solids = solids_px
	art.ledges = ledges_px
	art.tile = T
	add_child(art)


func _build_hazards_and_props() -> void:
	var spikes := Area2D.new()
	spikes.set_script(SpikesScript)
	spikes.name = "Spikes"
	spikes.rect = PIT_RECT
	add_child(spikes)
	spikes.body_entered.connect(func(b: Node) -> void:
		if b == player:
			kill_player())

	platform = AnimatableBody2D.new()
	platform.set_script(PlatformScript)
	platform.name = "MovingPlatform"
	platform.point_a = PLATFORM_LEFT
	platform.point_b = PLATFORM_RIGHT
	add_child(platform)

	door = StaticBody2D.new()
	door.set_script(DoorScript)
	door.name = "Door"
	door.rect = DOOR_RECT
	add_child(door)
	door.touched.connect(_on_door_touched)

	for cp in CHECKPOINTS:
		var c := Area2D.new()
		c.set_script(CheckpointScript)
		c.name = "Checkpoint"
		c.label = cp[0]
		c.spawn = cp[1]
		c.trigger = cp[2]
		add_child(c)
		c.body_entered.connect(func(b: Node) -> void:
			if b == player:
				_activate_checkpoint(c))
		checkpoint_nodes.append(c)

	var flag := Area2D.new()
	flag.set_script(FlagScript)
	flag.name = "Flag"
	flag.position = FLAG_POS
	add_child(flag)
	flag.body_entered.connect(func(b: Node) -> void:
		if b == player:
			_win(flag))


func _build_pickups() -> void:
	for c in COINS:
		var coin := Area2D.new()
		coin.set_script(PickupScript)
		coin.name = "Coin"
		coin.kind = "coin"
		coin.position = Vector2(c[0] * T + T / 2, c[1] * T + T / 2)
		add_child(coin)
		coin.collected.connect(_on_pickup)
		coins_total += 1

	var key := Area2D.new()
	key.set_script(PickupScript)
	key.name = "Key"
	key.kind = "key"
	key.position = KEY_POS
	add_child(key)
	key.collected.connect(_on_pickup)


func _build_player() -> void:
	player = CharacterBody2D.new()
	player.set_script(PlayerScript)
	player.name = "Player"
	player.position = START
	add_child(player)

	var cam := Camera2D.new()
	cam.limit_left = 0
	cam.limit_top = 0
	cam.limit_right = TOWER_W * T
	cam.limit_bottom = TOWER_H * T
	cam.position = Vector2(0, -40)
	cam.position_smoothing_enabled = true
	cam.position_smoothing_speed = 7.0
	player.add_child(cam)
	cam.make_current()


# ---------------------------------------------------------------- rules

func _on_pickup(kind: String, node: Node) -> void:
	if kind == "coin":
		coins += 1
		hud.set_coins(coins, coins_total)
	elif kind == "key":
		has_key = true
		hud.set_key(true)
		hud.show_message("You found the key! The locked door is on the left.", 3.0)


func _on_door_touched() -> void:
	if door.is_open:
		return
	if has_key:
		door.open()
		has_key = false
		hud.set_key(false)
		hud.show_message("The door creaks open...", 2.0)
	else:
		hud.show_message("Locked. There must be a key somewhere in this room.", 2.0)


func _activate_checkpoint(c: Node) -> void:
	if c.active:
		return
	for other in checkpoint_nodes:
		other.set_active(other == c)
	respawn_point = c.spawn
	hud.show_message("Checkpoint: " + c.label, 1.5)


func kill_player() -> void:
	if player.dead or won:
		return
	deaths += 1
	hud.set_deaths(deaths)
	player.die()
	await get_tree().create_timer(0.8).timeout
	player.respawn(respawn_point)


func _win(flag: Node) -> void:
	if won or player.dead:
		return
	won = true
	player.controls_enabled = false
	flag.raise_flag()
	hud.show_win(coins, coins_total, elapsed, deaths)


# ---------------------------------------------------------------- input

static func _setup_input() -> void:
	if InputMap.has_action("jump"):
		return  # already set up (e.g. after a restart)
	var keys := {
		"move_left": [KEY_A, KEY_LEFT],
		"move_right": [KEY_D, KEY_RIGHT],
		"jump": [KEY_SPACE, KEY_W, KEY_UP, KEY_Z],
		"restart": [KEY_R],
	}
	for action in keys:
		InputMap.add_action(action)
		for k in keys[action]:
			var ev := InputEventKey.new()
			ev.physical_keycode = k
			InputMap.action_add_event(action, ev)
	# Gamepad support
	_add_joy_button("jump", JOY_BUTTON_A)
	_add_joy_button("move_left", JOY_BUTTON_DPAD_LEFT)
	_add_joy_button("move_right", JOY_BUTTON_DPAD_RIGHT)
	_add_joy_button("restart", JOY_BUTTON_START)
	_add_joy_axis("move_left", -1.0)
	_add_joy_axis("move_right", 1.0)


static func _add_joy_button(action: String, button: JoyButton) -> void:
	var ev := InputEventJoypadButton.new()
	ev.button_index = button
	InputMap.action_add_event(action, ev)


static func _add_joy_axis(action: String, value: float) -> void:
	var ev := InputEventJoypadMotion.new()
	ev.axis = JOY_AXIS_LEFT_X
	ev.axis_value = value
	InputMap.action_add_event(action, ev)
