use ledge_core::Report;
use ledge_import::{GodotLevel, GodotOptions};
use std::path::Path;

pub fn is_scene(p: &str) -> bool {
    ledge_import::is_godot_scene(Path::new(p))
}

pub fn open(p: &str, goal: Option<String>, mode: Option<String>) -> Result<GodotLevel, String> {
    ledge_import::import_godot(Path::new(p), &GodotOptions { goal, mode })
}

const SHOWN: &[&str] = &["goal:", "enemies:", "player:", "player script:", "missing:", "guess:", "no player start", "no goal"];

pub fn key_notes(g: &GodotLevel) -> Vec<String> {
    g.imported
        .notes
        .iter()
        .filter(|n| SHOWN.iter().any(|p| n.starts_with(p)) || ((n.starts_with("jump:") || n.starts_with("speed:")) && n.contains("Ledge's")))
        .cloned()
        .collect()
}

pub fn text(t: &str, r: &Report, g: &GodotLevel) -> String {
    let body = ledge_import::godot_report_text(t, r, &g.units);
    let mut lines: Vec<&str> = body.lines().collect();
    let notes: Vec<String> = key_notes(g).iter().map(|n| format!("  note    {n}")).collect();
    let at = 2.min(lines.len());
    let tail = lines.split_off(at);
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    out.extend(notes);
    out.extend(tail.iter().map(|s| s.to_string()));
    let mut s = out.join("\n");
    s.push('\n');
    s
}

pub fn json(j: &str, r: &Report, g: &GodotLevel) -> String {
    ledge_import::godot_report_json(j, r, &g.units)
}

pub fn same_file(a: &str, b: &str) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}
