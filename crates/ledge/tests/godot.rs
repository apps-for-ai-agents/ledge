use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ledge")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(bin()).args(args).current_dir(dir).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn project_copy(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ledge-godot-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(root().join("demo/godot/sky-climb")).unwrap() {
        let e = e.unwrap();
        std::fs::copy(e.path(), d.join(e.file_name())).unwrap();
    }
    d
}

#[test]
fn sky_climb_names_the_flag_in_godot_pixels() {
    let d = root().join("demo/godot/sky-climb");
    let (code, out) = run(&d, &["check", "level.tscn"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("JUMP_VELOCITY -400 rises 85 px, SPEED 300 px/s"), "{out}");
    assert!(out.contains("`Flag` at Godot cell (26,3), (848,112) px"), "{out}");
    assert!(out.contains("needs a jump rising 97.6 px; JUMP_VELOCITY -400 rises 85 px, JUMP_VELOCITY -430 would do it"), "{out}");
    let (_, out) = run(&d, &["import", "level.tscn"]);
    assert!(out.contains("jump_buffer: 1"), "{out}");
    assert!(out.contains("variable_jump: no"), "{out}");
    assert!(out.contains("name: Sky Climb"), "{out}");
}

#[test]
fn sky_climb_fixed_by_the_agent_wins_with_the_run_godot_replayed() {
    let d = project_copy("fixed");
    std::fs::copy(root().join("tests/godot/sky-climb-fixed-by-agent.tscn"), d.join("level.tscn")).unwrap();
    let (code, out) = run(&d, &["check", "level.tscn", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["beatable"], true);
    assert_eq!(v["coins"]["collected"], 4);
    assert_eq!(v["solution"], "R1 RJ1 R37 RJ1 R37 RJ1 R37 RJ1 R33");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_jump_too_small_for_ledge_is_clamped_not_replaced() {
    let d = project_copy("weak");
    let gd = std::fs::read_to_string(d.join("player.gd")).unwrap().replace("JUMP_VELOCITY = -400.0", "JUMP_VELOCITY = -150.0");
    std::fs::write(d.join("player.gd"), gd).unwrap();
    let (code, out) = run(&d, &["check", "level.tscn"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("below Ledge's smallest jump of 0.5 tiles; 0.5 is used"), "{out}");
    assert!(out.contains("jump 0.5 tiles"), "{out}");
    assert!(out.contains("NOT beatable"), "{out}");
    let _ = std::fs::remove_dir_all(&d);
}
