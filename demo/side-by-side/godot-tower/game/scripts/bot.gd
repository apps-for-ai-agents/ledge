extends Node
## Autoplay bot: proves the tower can be finished by playing it with the same
## input actions a human uses (move_left / move_right / jump). It never
## teleports the player.
##
##   godot --path . -- --autoplay           (watch it play)
##   godot --headless --path . -- --autoplay
##   godot --headless --path . -- --autoplay-hazard   (also dies in the pit once
##                                                      to check respawning)
## Exits with code 0 on success, 1 on failure.

var main: Node
var test_hazard := false

var player: CharacterBody2D
var _failed := false
var _step := ""

const STOP_DECEL := 1600.0   # player GROUND_FRICTION
const AIR_DECEL := 500.0     # player AIR_DRAG


func _ready() -> void:
	player = main.player
	_run.call_deferred()


func _tick() -> void:
	await get_tree().physics_frame


func _fail(msg: String) -> void:
	if _failed:
		return
	_failed = true
	_release()
	print("AUTOPLAY FAIL at step '%s': %s  (player at %s, coins %d/%d, deaths %d)" % [
		_step, msg, player.global_position, main.coins, main.coins_total, main.deaths])
	get_tree().quit(1)


func _release() -> void:
	for a in ["move_left", "move_right", "jump"]:
		Input.action_release(a)


func _steer(target_x: float, on_floor: bool) -> bool:
	## Holds left/right toward target_x, letting go early enough to coast to a stop.
	## Returns true once we're there and (nearly) stopped.
	var px := player.global_position.x
	var vx := player.velocity.x
	var dx := target_x - px
	var decel := STOP_DECEL if on_floor else AIR_DECEL
	var stop_dist := vx * vx / (2.0 * decel)
	var moving_toward := signf(vx) == signf(dx) and absf(vx) > 1.0
	if absf(dx) <= 3.0 and absf(vx) < 8.0:
		Input.action_release("move_left")
		Input.action_release("move_right")
		return true
	if moving_toward and stop_dist >= absf(dx) - 2.0:
		Input.action_release("move_left")
		Input.action_release("move_right")
	elif dx > 0:
		Input.action_release("move_left")
		Input.action_press("move_right")
	else:
		Input.action_release("move_right")
		Input.action_press("move_left")
	return false


func walk_to(x: float, max_frames := 600) -> bool:
	var f := 0
	while true:
		if _failed:
			return false
		if _steer(x, player.is_on_floor()) and player.is_on_floor():
			break
		await _tick()
		f += 1
		if f > max_frames:
			return false
	_release()
	await _tick()
	return true


func must_walk_to(x: float) -> void:
	if not await walk_to(x):
		_fail("could not walk to x=%.0f" % x)


func jump_to(target_x: float, expect_floor_y: float, delay_frames := 0) -> void:
	## Press jump (held for full height), steer toward target_x after
	## `delay_frames`, and wait until we land. Checks the landing height.
	_release()
	await _tick()
	var start_y := player.global_position.y
	Input.action_press("jump")
	var f := 0
	var left_ground := false
	while true:
		await _tick()
		if _failed:
			return
		f += 1
		if f > delay_frames:
			_steer(target_x, false)
		if not player.is_on_floor():
			left_ground = true
		if left_ground and player.is_on_floor():
			break
		if f > 300 or main.deaths > _expected_deaths:
			_fail("jump toward x=%.0f never landed" % target_x)
			return
	_release()
	await _tick()
	# settle horizontally on the new floor
	await walk_to(target_x, 120)
	var y := player.global_position.y
	if absf(y - expect_floor_y) > 2.0:
		_fail("jump from y=%.0f should land at y=%.0f but landed at y=%.0f" % [start_y, expect_floor_y, y])


func wait_until(cond: Callable, max_frames: int, what: String) -> void:
	var f := 0
	while not cond.call():
		await _tick()
		f += 1
		if f > max_frames:
			_fail("timed out waiting for " + what)
			return


var _expected_deaths := 0


func _check(cond: bool, msg: String) -> void:
	if not cond:
		_fail(msg)


func _run() -> void:
	await _tick()
	await _tick()
	var platform: AnimatableBody2D = main.platform
	var t0 := Time.get_ticks_msec()

	_step = "ground floor coins"
	await must_walk_to(600)

	_step = "zig-zag ledges"
	await must_walk_to(208)
	await jump_to(208, 1440)          # up through ledge 1
	await must_walk_to(272)
	await jump_to(432, 1344)          # ledge 2
	await must_walk_to(500)
	await jump_to(624, 1248)          # ledge 3
	await must_walk_to(700)
	await jump_to(848, 1152)          # ledge 4
	await must_walk_to(752)
	await jump_to(690, 1056, 16)      # onto the key-room floor (jump up, then steer left)
	if _failed: return
	_check(main.respawn_point == Vector2(690, 1056), "key-room checkpoint not activated")

	_step = "locked door blocks the way"
	var reached := await walk_to(300, 240)
	_check(not reached and player.global_position.x > 412.0, "walked through the locked door without a key!")
	_check(not main.door.is_open, "door opened without a key")
	print("  ok: locked door blocked the player at x=%.0f" % player.global_position.x)

	_step = "grab the key"
	await must_walk_to(592)
	await jump_to(592, 960)
	if _failed: return
	_check(main.has_key, "key not collected")
	print("  ok: key collected")

	_step = "open the door"
	await must_walk_to(470)           # walk off the key ledge
	await must_walk_to(272)           # door opens on contact, keep walking
	if _failed: return
	_check(main.door.is_open, "door did not open")
	print("  ok: door opened, player at x=%.0f" % player.global_position.x)

	_step = "shaft behind the door"
	await must_walk_to(80)
	await jump_to(80, 960)
	await jump_to(112, 864)
	await jump_to(112, 768)
	await must_walk_to(140)
	await jump_to(230, 704, 12)       # onto the left bank of the spike pit
	if _failed: return
	_check(main.respawn_point == Vector2(230, 704), "spike-pit checkpoint not activated")

	if test_hazard:
		_step = "hazard test: fall into the spikes"
		await wait_until(func() -> bool: return platform.state == "pause_b", 1200, "platform to leave")
		await must_walk_to(300)
		_expected_deaths = 1
		Input.action_press("move_right")
		await wait_until(func() -> bool: return main.deaths == 1, 240, "spike death")
		_release()
		await wait_until(func() -> bool: return not player.dead, 240, "respawn")
		await _tick()
		_check(player.global_position.distance_to(Vector2(230, 704)) < 4.0, "respawned at wrong place: %s" % player.global_position)
		print("  ok: spikes killed the player and they respawned at the pit checkpoint")

	_step = "ride the moving platform"
	await must_walk_to(300)
	# Wait for the platform to *arrive* at the left stop so we get the whole pause.
	await wait_until(func() -> bool: return platform.state != "pause_a", 900, "platform to be away")
	await wait_until(func() -> bool: return platform.state == "pause_a", 900, "platform at left stop")
	await must_walk_to(368)
	_check(player.is_on_floor() and absf(player.global_position.y - 704) < 2.0, "not standing on the platform")
	await wait_until(func() -> bool: return platform.state == "to_b", 300, "platform to depart")
	var ride_start := player.global_position.x
	await wait_until(func() -> bool: return platform.state == "pause_b", 600, "platform at right stop")
	_check(player.global_position.x - ride_start > 300.0, "player was not carried by the platform (moved %.0f px)" % (player.global_position.x - ride_start))
	print("  ok: rode the platform %.0f px over the spikes" % (player.global_position.x - ride_start))
	await must_walk_to(850)
	if _failed: return
	_check(main.respawn_point == Vector2(850, 704), "upper checkpoint not activated")

	_step = "upper tower"
	await must_walk_to(880)
	await jump_to(880, 608)
	await must_walk_to(815)
	await jump_to(688, 512)
	await must_walk_to(625)
	await jump_to(464, 416)
	await must_walk_to(400)
	await jump_to(240, 320)
	await must_walk_to(300)
	await jump_to(464, 224)
	await must_walk_to(560)
	await jump_to(720, 128)

	_step = "reach the flag"
	Input.action_press("move_right")   # walk into the flag; controls lock on win
	await wait_until(func() -> bool: return main.won, 300, "win")
	_release()
	if _failed: return

	_check(main.coins == main.coins_total, "only %d/%d coins collected" % [main.coins, main.coins_total])
	_check(main.deaths == _expected_deaths, "unexpected deaths: %d" % main.deaths)
	if _failed: return
	print("AUTOPLAY RESULT: WIN  coins=%d/%d  deaths=%d  game_time=%.1fs  wall=%.1fs" % [
		main.coins, main.coins_total, main.deaths, main.elapsed, (Time.get_ticks_msec() - t0) / 1000.0])
	await get_tree().create_timer(1.5).timeout
	get_tree().quit(0)
