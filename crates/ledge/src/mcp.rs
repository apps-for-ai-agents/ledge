use crate::{gd, ops};
use ledge_core::level::{is_map_char, Level};
use ledge_import::GodotLevel;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const GUIDE: &str = include_str!("../../../AGENTS.md");
const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn src_props() -> Value {
    json!({
        "path": {"type": "string", "description": "Level file: .lvl text, or a Godot 4 scene (.tscn), which is imported first and reported in Godot px and cells as well. Either path or text."},
        "text": {"type": "string", "description": "Level text, instead of a file."},
        "goal": {"type": "string", "description": "Godot scenes only: the node name or path, or an x,y cell, to use as the goal when the scene has no Goal/Exit/Flag node."},
        "mode": {"type": "string", "enum": ["platformer", "topdown"], "description": "Godot scenes only: override the detected mode."}
    })
}

fn max_states_prop() -> Value {
    json!({"type": "integer", "minimum": 1, "description": "Most states each search may visit before it gives up (default 12,000,000, up to about 3 GB of memory). Raise it when the verdict is `unknown`."})
}

fn max_states(args: &Value) -> Result<usize, String> {
    match args.get("max_states") {
        None | Some(Value::Null) => Ok(ledge_core::DEFAULT_MAX_STATES),
        Some(v) => v.as_u64().filter(|n| *n > 0).map(|n| n as usize).ok_or_else(|| "max_states must be a positive integer".into()),
    }
}

fn tools() -> Value {
    let mut check_props = src_props();
    check_props["max_states"] = max_states_prop();
    let mut solve_props = src_props();
    solve_props["max_states"] = max_states_prop();
    check_props["json"] = json!({"type": "boolean", "description": "Also return the full JSON report as text (it is always in structuredContent)."});
    let mut render_props = src_props();
    render_props["max_states"] = max_states_prop();
    render_props["out"] = json!({"type": "string", "description": "Output file: .png (level with diagnostics and the solver's path) or .gif (animation of the solver's run). Default: next to the level."});
    render_props["inputs"] = json!({"type": "string", "description": "Optional input sequence to animate instead of the solver's run, e.g. \"R30 RJ14 R20\"."});
    render_props["scale"] = json!({"type": "integer", "minimum": 1, "maximum": 8, "description": "Pixel scale, default 2."});
    let mut replay_props = src_props();
    replay_props["inputs"] = json!({"type": "string", "description": "Inputs: tokens of buttons + frame count. Buttons L R U D J, `.` for none. 60 frames = 1 second. Example: \"R30 RJ14 R20 .10\"."});
    json!([
        {
            "name": "level_guide",
            "title": "Level format guide",
            "description": "Returns the level text format: map characters, header keys, physics limits and how to read diagnostics. Read this before writing a level.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "level_new",
            "title": "New level",
            "description": "Create a small beatable starter level (platformer or topdown). Writes it to `path` if given and returns the text with a coordinate ruler.",
            "inputSchema": {"type": "object", "properties": {
                "path": {"type": "string"},
                "mode": {"type": "string", "enum": ["platformer", "topdown"]},
                "width": {"type": "integer", "minimum": 12, "maximum": 200},
                "height": {"type": "integer", "minimum": 7, "maximum": 100},
                "overwrite": {"type": "boolean"}
            }}
        },
        {
            "name": "level_write",
            "title": "Write level",
            "description": "Write a whole level file and immediately play it headless. Returns the diagnostics (unreachable items with the jump needed, softlocks, blockers) and whether it is beatable. Verdict `unknown` (beatable: null) means the search hit its limit: nothing is proven, raise max_states.",
            "inputSchema": {"type": "object", "required": ["path", "text"], "properties": {
                "path": {"type": "string"},
                "text": {"type": "string", "description": "Full level text: optional `key: value` header lines, then `map:` and rows of map characters."},
                "max_states": max_states_prop()
            }}
        },
        {
            "name": "level_edit",
            "title": "Edit level",
            "description": "Edit a level file in place and re-check it. Coordinates are (x=column, y=row) from the top-left tile, starting at 0. Edits apply in this order: resize, header, rows, fill, set. On a Godot scene (.tscn) the edit is written back into the scene: changed cells become tiles (the atlas tile used most with the same neighbours), moved or removed objects move or delete their nodes, and the rest of the file stays byte for byte; resize is refused and header keys are reported, not written. Verdict `unknown` means the search hit its limit (raise max_states).",
            "inputSchema": {"type": "object", "required": ["path"], "properties": {
                "path": {"type": "string", "description": "A .lvl file or a Godot 4 scene (.tscn)."},
                "goal": {"type": "string", "description": "Godot scenes only: same as for level_check."},
                "max_states": max_states_prop(),
                "set": {"type": "array", "description": "Single tiles.", "items": {"type": "object", "required": ["x", "y", "tile"], "properties": {
                    "x": {"type": "integer"}, "y": {"type": "integer"}, "tile": {"type": "string", "description": "One map character, e.g. \"#\" or \".\"."}
                }}},
                "fill": {"type": "array", "description": "Rectangles, inclusive corners.", "items": {"type": "object", "required": ["x0", "y0", "x1", "y1", "tile"], "properties": {
                    "x0": {"type": "integer"}, "y0": {"type": "integer"}, "x1": {"type": "integer"}, "y1": {"type": "integer"}, "tile": {"type": "string"}
                }}},
                "rows": {"type": "array", "description": "Replace whole rows.", "items": {"type": "object", "required": ["y", "text"], "properties": {
                    "y": {"type": "integer"}, "text": {"type": "string"}
                }}},
                "header": {"type": "object", "description": "Header keys to set, e.g. {\"jump\": \"3.5\", \"name\": \"Cave\"}.", "additionalProperties": {"type": "string"}},
                "resize": {"type": "object", "properties": {"width": {"type": "integer"}, "height": {"type": "integer"}}}
            }}
        },
        {
            "name": "level_read",
            "title": "Read level",
            "description": "Read a level file with a column ruler and row numbers, so coordinates in diagnostics can be matched to the map. A Godot scene (.tscn) is shown as the level it imports to, with the import notes.",
            "inputSchema": {"type": "object", "required": ["path"], "properties": src_props()},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "level_check",
            "title": "Check level",
            "description": "Play the level headless with the real physics and report: beatable or not, the time and coins of a winning run, and every problem with coordinates and numbers (e.g. \"unreachable: coin at (14,3) needs a 4.2-tile jump, max is 3.0\", softlocks, spikes or enemies that block the only path). Takes a Godot scene (.tscn) too: then each problem also names the node, its Godot cell and px position, and the jump in px and JUMP_VELOCITY that would reach it. The verdict is `beatable`, `not_beatable` or `unknown`; `unknown` (beatable: null, capped: true) means the search hit its limit and nothing is proven unreachable: raise max_states, do not edit the level on that basis.",
            "inputSchema": {"type": "object", "properties": check_props},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "level_solve",
            "title": "Solve level",
            "description": "Return a winning input sequence found by the solver (replayable with level_replay or `ledge play --inputs`). Verdict `unknown` means the search hit its limit (raise max_states).",
            "inputSchema": {"type": "object", "properties": solve_props},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "level_replay",
            "title": "Replay inputs",
            "description": "Run an input sequence through the physics and report whether it wins, dies (where and how) or runs out.",
            "inputSchema": {"type": "object", "required": ["inputs"], "properties": replay_props},
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "level_render",
            "title": "Render level",
            "description": "Render the level to a PNG (with diagnostic marks and the solver's path; the image is returned inline) or a GIF of the solver's run.",
            "inputSchema": {"type": "object", "properties": render_props}
        },
        {
            "name": "level_import",
            "title": "Import Godot, LDtk or Tiled map",
            "description": "Convert a Godot 4 scene (.tscn: TileMapLayer or TileMap tiles with their TileSet collision, player script physics, coins, goal, moving platforms), an LDtk (.ldtk) or a Tiled (.tmj, .json, .tmx) map into level text, optionally writing it to `out`. The notes say how each part was read.",
            "inputSchema": {"type": "object", "required": ["path"], "properties": {
                "path": {"type": "string"}, "level": {"type": "string", "description": "LDtk level identifier or index."}, "out": {"type": "string"},
                "goal": {"type": "string", "description": "Godot scenes only: the node or x,y cell to use as the goal."},
                "mode": {"type": "string", "enum": ["platformer", "topdown"], "description": "Godot scenes only: override the detected mode."},
                "max_states": max_states_prop()
            }}
        }
    ])
}

fn text_content(s: String) -> Value {
    json!({"type": "text", "text": s})
}

fn sarg(args: &Value, k: &str) -> Option<String> {
    args.get(k).and_then(|v| v.as_str()).map(String::from)
}

fn open_scene(p: &str, args: &Value) -> Result<GodotLevel, String> {
    gd::open(p, sarg(args, "goal"), sarg(args, "mode"))
}

fn load_g(args: &Value) -> Result<(String, String, Option<GodotLevel>), String> {
    if let Some(t) = args.get("text").and_then(|v| v.as_str()) {
        return Ok((t.to_string(), "level".into(), None));
    }
    if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
        if gd::is_scene(p) {
            let g = open_scene(p, args)?;
            return Ok((g.imported.text.clone(), p.to_string(), Some(g)));
        }
        let t = std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))?;
        return Ok((t, p.to_string(), None));
    }
    Err("give `path` (a level file or Godot scene) or `text` (level text)".into())
}

fn load(args: &Value) -> Result<(String, String), String> {
    load_g(args).map(|(t, l, _)| (t, l))
}

fn report_result(label: &str, text: &str, g: Option<&GodotLevel>, limit: usize) -> (Vec<Value>, Value) {
    let lvl = Level::parse(text);
    let t0 = std::time::Instant::now();
    let r = ledge_core::check_with(&lvl, limit);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    let raw = ops::with_ms(&r.to_json(), ms);
    let (t, j) = match g {
        Some(g) => (gd::text(&r.to_text(label), &r, g), gd::json(&raw, &r, g)),
        None => (r.to_text(label), raw),
    };
    let js: Value = serde_json::from_str(&j).unwrap_or(Value::Null);
    (vec![text_content(t)], js)
}

fn one_char(v: &Value) -> Result<u8, String> {
    let s = v.as_str().ok_or("tile must be a one-character string")?;
    let b = s.as_bytes();
    if b.len() != 1 || !is_map_char(b[0]) {
        return Err(format!("`{s}` is not a map character; use one of . # = H ^ @ G o k D E M ~ |"));
    }
    Ok(b[0])
}

fn int(v: &Value, k: &str) -> Result<i32, String> {
    v.get(k).and_then(|x| x.as_i64()).map(|x| x as i32).ok_or_else(|| format!("missing integer `{k}`"))
}

struct Edited {
    text: String,
    path: String,
    scene: Option<GodotLevel>,
    notes: Vec<String>,
}

fn edit(args: &Value) -> Result<Edited, String> {
    let path = args.get("path").and_then(|v| v.as_str()).ok_or("missing `path`")?;
    let scene = if gd::is_scene(path) { Some(open_scene(path, args)?) } else { None };
    let text = match &scene {
        Some(g) => g.imported.text.clone(),
        None => std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
    };
    let mut lvl = Level::parse(&text);
    let mut changes = 0;
    if scene.is_some() && args.get("resize").is_some() {
        return Err("resize: a Godot scene keeps its size; edit cells inside it instead".into());
    }
    if let Some(r) = args.get("resize") {
        let w = r.get("width").and_then(|v| v.as_i64()).unwrap_or(lvl.w as i64) as i32;
        let h = r.get("height").and_then(|v| v.as_i64()).unwrap_or(lvl.h as i64) as i32;
        if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
            return Err("resize: width and height must be 1..512".into());
        }
        lvl.resize(w, h);
        changes += 1;
    }
    let mut header_lines: Vec<(String, String)> = Vec::new();
    if let Some(h) = args.get("header").and_then(|v| v.as_object()) {
        for (k, v) in h {
            let val = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            header_lines.push((k.clone(), val));
            changes += 1;
        }
    }
    if let Some(rows) = args.get("rows").and_then(|v| v.as_array()) {
        for r in rows {
            let y = int(r, "y")?;
            let t = r.get("text").and_then(|v| v.as_str()).ok_or("rows: missing `text`")?;
            if y < 0 || y >= lvl.h {
                return Err(format!("rows: y={y} is outside the map (0..{})", lvl.h - 1));
            }
            for x in 0..lvl.w {
                let c = t.as_bytes().get(x as usize).copied().unwrap_or(b'.');
                lvl.set_char(x, y, c)?;
            }
            changes += 1;
        }
    }
    if let Some(fills) = args.get("fill").and_then(|v| v.as_array()) {
        for f in fills {
            let (x0, y0, x1, y1) = (int(f, "x0")?, int(f, "y0")?, int(f, "x1")?, int(f, "y1")?);
            let c = one_char(f.get("tile").unwrap_or(&Value::Null))?;
            for y in y0.min(y1)..=y0.max(y1) {
                for x in x0.min(x1)..=x0.max(x1) {
                    lvl.set_char(x, y, c)?;
                }
            }
            changes += 1;
        }
    }
    if let Some(sets) = args.get("set").and_then(|v| v.as_array()) {
        for st in sets {
            let c = one_char(st.get("tile").unwrap_or(&Value::Null))?;
            lvl.set_char(int(st, "x")?, int(st, "y")?, c)?;
            changes += 1;
        }
    }
    if changes == 0 {
        return Err("nothing to change: give set, fill, rows, header or resize".into());
    }
    let mut out = lvl.to_text();
    if !header_lines.is_empty() {
        let mut head = String::new();
        let mut body = String::new();
        let mut in_map = false;
        for line in out.lines() {
            if line.trim() == "map:" {
                in_map = true;
            }
            if in_map {
                body.push_str(line);
                body.push('\n');
                continue;
            }
            let key = line.split(':').next().unwrap_or("").trim();
            if header_lines.iter().any(|(k, _)| k == key) {
                continue;
            }
            head.push_str(line);
            head.push('\n');
        }
        for (k, v) in &header_lines {
            head.push_str(&format!("{k}: {v}\n"));
        }
        out = head + &body;
    }
    if let Some(g) = scene {
        let (written, notes) = ledge_import::export_godot(&g, &out, true)?;
        std::fs::write(path, &written).map_err(|e| format!("{path}: {e}"))?;
        let back = open_scene(path, args)?;
        return Ok(Edited { text: back.imported.text.clone(), path: path.to_string(), scene: Some(back), notes });
    }
    std::fs::write(path, &out).map_err(|e| format!("{path}: {e}"))?;
    Ok(Edited { text: out, path: path.to_string(), scene: None, notes: Vec::new() })
}

pub fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

fn call(name: &str, args: &Value) -> Result<(Vec<Value>, Option<Value>), String> {
    match name {
        "level_guide" => Ok((vec![text_content(GUIDE.to_string())], None)),
        "level_new" => {
            let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("platformer");
            let w = args.get("width").and_then(|v| v.as_i64()).unwrap_or(32) as i32;
            let h = args.get("height").and_then(|v| v.as_i64()).unwrap_or(12) as i32;
            let text = ops::template(mode, w, h)?;
            let mut msg = String::new();
            if let Some(p) = args.get("path").and_then(|v| v.as_str()) {
                let over = args.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(false);
                if std::path::Path::new(p).exists() && !over {
                    return Err(format!("{p} exists; pass overwrite: true to replace it"));
                }
                std::fs::write(p, &text).map_err(|e| format!("{p}: {e}"))?;
                msg = format!("wrote {p}\n");
            }
            let lvl = Level::parse(&text);
            Ok((vec![text_content(format!("{msg}{text}\nwith coordinates:\n{}", ops::ruler(&lvl)))], None))
        }
        "level_write" => {
            let p = args.get("path").and_then(|v| v.as_str()).ok_or("missing `path`")?;
            let t = args.get("text").and_then(|v| v.as_str()).ok_or("missing `text`")?;
            if gd::is_scene(p) {
                return Err("level_write writes .lvl text; to change a Godot scene use level_edit on it".into());
            }
            let limit = max_states(args)?;
            std::fs::write(p, t).map_err(|e| format!("{p}: {e}"))?;
            let (c, js) = report_result(p, t, None, limit);
            Ok((c, Some(js)))
        }
        "level_edit" => {
            let limit = max_states(args)?;
            let ed = edit(args)?;
            let (mut c, js) = report_result(&ed.path, &ed.text, ed.scene.as_ref(), limit);
            if !ed.notes.is_empty() {
                c.insert(0, text_content(format!("written to {}:\n{}", ed.path, ed.notes.iter().map(|n| format!("  {n}")).collect::<Vec<_>>().join("\n"))));
            }
            let lvl = Level::parse(&ed.text);
            c.push(text_content(format!("map after the edit:\n{}", ops::ruler(&lvl))));
            Ok((c, Some(js)))
        }
        "level_read" => {
            let (text, _, g) = load_g(args)?;
            let lvl = Level::parse(&text);
            let notes = match &g {
                Some(g) => format!("\n{}\nimport notes:\n{}\n", ledge_import::godot_units_line(&g.units), g.imported.notes.iter().map(|n| format!("  {n}")).collect::<Vec<_>>().join("\n")),
                None => String::new(),
            };
            Ok((vec![text_content(format!("{text}\nwith coordinates:\n{}{notes}", ops::ruler(&lvl)))], None))
        }
        "level_check" => {
            let (text, label, g) = load_g(args)?;
            let (mut c, js) = report_result(&label, &text, g.as_ref(), max_states(args)?);
            if args.get("json").and_then(|v| v.as_bool()).unwrap_or(false) {
                c.push(text_content(js.to_string()));
            }
            Ok((c, Some(js)))
        }
        "level_solve" => {
            let (text, label, g) = load_g(args)?;
            let lvl = Level::parse(&text);
            let r = ledge_core::check_with(&lvl, max_states(args)?);
            if !r.beatable {
                let t = match &g {
                    Some(g) => gd::text(&r.to_text(&label), &r, g),
                    None => r.to_text(&label),
                };
                let beatable = if r.unknown() { Value::Null } else { Value::Bool(false) };
                return Ok((vec![text_content(t)], Some(json!({"beatable": beatable, "verdict": r.verdict(), "capped": r.capped}))));
            }
            let tr = ledge_core::trace::encode(&r.solution);
            Ok((
                vec![text_content(format!("{}\ninputs: {tr}", r.headline()))],
                Some(json!({"beatable": true, "verdict": r.verdict(), "capped": r.capped, "inputs": tr, "frames": r.frames, "time_s": r.seconds(), "coins": r.coins_got, "coins_total": r.coins_total})),
            ))
        }
        "level_replay" => {
            let (text, _) = load(args)?;
            let inputs = args.get("inputs").and_then(|v| v.as_str()).ok_or("missing `inputs`")?;
            let seq = ledge_core::trace::decode(inputs)?;
            let lvl = Level::parse(&text);
            if lvl.has_errors() {
                return Err(ledge_core::check(&lvl).to_text("level"));
            }
            let rp = ledge_core::replay(&lvl, &seq);
            let line = ops::replay_line(&lvl, &rp);
            Ok((vec![text_content(line.clone())], Some(json!({"won": rp.won, "dead": rp.dead, "frames": rp.frames, "coins": rp.coins, "result": line}))))
        }
        "level_render" => {
            let (text, label, g) = load_g(args)?;
            let lvl = Level::parse(&text);
            if lvl.has_errors() {
                return Err(ledge_core::check(&lvl).to_text(&label));
            }
            let scale = args.get("scale").and_then(|v| v.as_i64()).unwrap_or(2).clamp(1, 8) as usize;
            let default_out = if label == "level" { "level.png".to_string() } else { format!("{}.png", label.trim_end_matches(".lvl").trim_end_matches(".tscn")) };
            let out = args.get("out").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or(default_out);
            let inputs = match args.get("inputs").and_then(|v| v.as_str()) {
                Some(s) => Some(ledge_core::trace::decode(s)?),
                None => None,
            };
            let msg = ops::render_file_sized(&lvl, &out, Some(scale), None, 3, inputs, true, g.as_ref().map(|g| &g.units), max_states(args)?)?;
            let mut content = vec![text_content(msg)];
            if out.to_ascii_lowercase().ends_with(".png") {
                if let Ok(bytes) = std::fs::read(&out) {
                    content.push(json!({"type": "image", "data": b64(&bytes), "mimeType": "image/png"}));
                }
            }
            Ok((content, None))
        }
        "level_import" => {
            let p = args.get("path").and_then(|v| v.as_str()).ok_or("missing `path`")?;
            let lv = args.get("level").and_then(|v| v.as_str());
            let limit = max_states(args)?;
            let im = if gd::is_scene(p) { open_scene(p, args)?.imported } else { ledge_import::import_path(std::path::Path::new(p), lv)? };
            let mut msg = String::new();
            for n in &im.notes {
                msg.push_str(&format!("note: {n}\n"));
            }
            if let Some(o) = args.get("out").and_then(|v| v.as_str()) {
                std::fs::write(o, &im.text).map_err(|e| format!("{o}: {e}"))?;
                msg.push_str(&format!("wrote {o}\n"));
            }
            let (mut c, js) = report_result(args.get("out").and_then(|v| v.as_str()).unwrap_or(p), &im.text, None, limit);
            c.insert(0, text_content(format!("{msg}{}", im.text)));
            Ok((c, Some(js)))
        }
        other => Err(format!("unknown tool `{other}`")),
    }
}

fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let id = id?;
    let result: Result<Value, (i64, String)> = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(|v| v.as_str()).unwrap_or(VERSIONS[1]);
            let ver = if VERSIONS.contains(&asked) { asked } else { VERSIONS[1] };
            Ok(json!({
                "protocolVersion": ver,
                "capabilities": {"tools": {"listChanged": false}},
                "serverInfo": {"name": "ledge", "title": "Ledge 2D game engine", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Ledge plays 2D levels headless with deterministic physics and explains why a level can't be finished. Call level_guide once to learn the text format, write a level with level_write, then fix what level_check reports until it says beatable. A verdict of unknown means the search hit its limit: raise max_states before changing the level."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call(name, &args) {
                Ok((content, structured)) => {
                    let mut r = json!({"content": content, "isError": false});
                    if let Some(s) = structured {
                        r["structuredContent"] = s;
                    }
                    Ok(r)
                }
                Err(e) if name.is_empty() || !tools().as_array().unwrap().iter().any(|t| t["name"] == name) => Err((-32602, e)),
                Err(e) => Ok(json!({"content": [text_content(e)], "isError": true})),
            }
        }
        "resources/list" => Ok(json!({"resources": []})),
        "prompts/list" => Ok(json!({"prompts": []})),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    Some(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
        Err((code, m)) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": m}}),
    })
}

pub fn serve() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let parsed: Result<Value, _> = serde_json::from_str(&line);
        let replies: Vec<Value> = match parsed {
            Ok(Value::Array(items)) => items.iter().filter_map(handle).collect(),
            Ok(v) => handle(&v).into_iter().collect(),
            Err(e) => vec![json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}})],
        };
        for r in replies {
            writeln!(out, "{}", r)?;
            out.flush()?;
        }
    }
    Ok(())
}
