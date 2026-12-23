use ledge_core::{check, replay, Level};
use std::path::PathBuf;

fn expectation(stem: &str) -> (&'static str, Option<&'static str>) {
    match stem {
        s if s.starts_with("beatable_") => ("beatable", None),
        "topdown_maze" | "door_key" | "topdown_crypt" => ("beatable", None),
        "impossible_jump" | "impossible_ledge4" | "gap_too_wide" => ("unbeatable", Some("goal_unreachable")),
        "coin_unreachable" => ("beatable_with_errors", Some("unreachable")),
        "coins_skipped" => ("beatable_with_errors", Some("softlock")),
        s if s.starts_with("softlock") => ("beatable_with_errors", Some("softlock")),
        "spikes_block" => ("unbeatable", Some("goal_blocked_by_spikes")),
        "door_no_key" => ("unbeatable", Some("goal_behind_locked_door")),
        "low_ceiling" => ("unbeatable", Some("goal_blocked_by_ceiling")),
        "topdown_walled" => ("unbeatable", Some("goal_unreachable")),
        "enemy_blocks" | "topdown_two_guards" => ("unbeatable", Some("goal_blocked_by_enemy")),
        "no_floor" => ("unbeatable", Some("no_floor")),
        _ => ("any", None),
    }
}

#[test]
fn golden_levels() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/levels");
    let bless = std::env::var("LEDGE_BLESS").is_ok();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().map(|e| e == "lvl").unwrap_or(false))
        .collect();
    paths.sort();
    assert!(paths.len() >= 10, "expected golden levels in {}", dir.display());
    let mut failures = Vec::new();
    for p in &paths {
        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(p).unwrap();
        let lvl = Level::parse(&text);
        let r = check(&lvl);
        let mut out = r.to_text(&format!("{stem}.lvl"));
        if r.beatable {
            let rp = replay(&lvl, &r.solution);
            assert!(rp.won, "{stem}: solution does not replay to a win: {}", rp.cause);
            assert_eq!(rp.coins as usize, r.coins_got, "{stem}: coin count differs on replay");
            out.push_str(&format!("  replay  won at frame {}, {} coins\n", rp.frames, rp.coins));
            out.push_str(&format!("  inputs  {}\n", ledge_core::trace::encode(&r.solution)));
        }
        out.push_str(&format!("  search  {} states in {} searches\n", r.states, r.searches));
        let (kind, code) = expectation(&stem);
        if out.contains("walled off") && stem != "topdown_walled" {
            failures.push(format!("{stem}: a target is called walled off\n{out}"));
        }
        match kind {
            "beatable" => {
                if !r.beatable || r.errors() > 0 {
                    failures.push(format!("{stem}: expected clean beatable level\n{out}"));
                }
            }
            "beatable_with_errors" => {
                if !r.beatable || r.errors() == 0 {
                    failures.push(format!("{stem}: expected beatable level with errors\n{out}"));
                }
            }
            "unbeatable" => {
                if r.beatable || r.unknown() {
                    failures.push(format!("{stem}: expected NOT beatable\n{out}"));
                }
            }
            _ => {}
        }
        if let Some(c) = code {
            if !r.diags.iter().any(|d| d.code == c) {
                failures.push(format!("{stem}: expected a `{c}` diagnostic\n{out}"));
            }
        }
        let exp = p.with_extension("expect");
        if bless {
            std::fs::write(&exp, &out).unwrap();
        } else {
            match std::fs::read(&exp) {
                Ok(e) if e == out.as_bytes() => {}
                Ok(e) => failures.push(format!("{stem}: output changed\n--- expected\n{}--- got\n{out}", String::from_utf8_lossy(&e))),
                Err(_) => failures.push(format!("{stem}: missing {} (run with LEDGE_BLESS=1)", exp.display())),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
