mod gd;
mod mcp;
mod ops;
mod web;

use std::io::Read;
use std::process::ExitCode;

const USAGE: &str = "ledge: plays a 2D level or a Godot 4 scene headless and says why nobody can finish it

usage:
  ledge check  <level|->  [--json] [--max-states N]  play the level headless and list what is wrong
  ledge solve  <level|->  [--json] [-o trace.txt] [--max-states N]  print a winning input sequence
  ledge render <level|->  -o out.png|out.gif [--inputs \"R20 RJ12\" | --trace file] [--scale N]
                          [--follow] [--size 1200x675]     camera that follows the player, fixed output size
  ledge play   <level|->  [--inputs ... | --trace file]   replay inputs headless and report the result
  ledge play   <level|->  --web [-o page.html] [--open | --no-open]  write a browser build with the level
  ledge new    [-o file] [--mode platformer|topdown] [--width W] [--height H]
  ledge import <scene.tscn|map.ldtk|map.tmj|map.tmx> [--level NAME] [-o out.lvl]
  ledge export <fixed.lvl> --into scene.tscn [-o fixed.tscn]   write a fixed level back into the Godot scene
  ledge mcp                                        MCP server on stdin/stdout
  ledge bench  <level>...                          check time and headless playthroughs per second
  ledge legend                                     the map characters

check, solve, render and play also take a Godot 4 scene (.tscn); --goal NODE and --mode topdown adjust its import.
coordinates are (column,row) from the top-left tile, starting at 0.
exit code: 0 = beatable with no errors, 1 = errors found, 2 = bad input, 3 = unknown, the search hit its limit.
--max-states N sets how many states each search may visit before it gives up (default 12,000,000).";

const TAKES: &[&str] = &["-o", "--out", "--inputs", "--trace", "--scale", "--mode", "--width", "--height", "--level", "--every", "--runs", "--goal", "--into", "--size", "--max-states"];

const COMMANDS: &[(&str, &[&str], usize, usize)] = &[
    ("check", &["--json", "--quiet", "--goal", "--mode", "--max-states"], 1, 1),
    ("solve", &["--json", "-o", "--out", "--goal", "--mode", "--max-states"], 1, 1),
    ("render", &["-o", "--out", "--scale", "--every", "--inputs", "--trace", "--no-marks", "--follow", "--size", "--goal", "--mode", "--max-states"], 1, 1),
    ("play", &["--inputs", "--trace", "--web", "-o", "--out", "--open", "--no-open", "--goal", "--mode", "--max-states"], 1, 1),
    ("new", &["-o", "--out", "--mode", "--width", "--height", "--force"], 0, 1),
    ("import", &["--level", "-o", "--out", "--goal", "--mode"], 1, 1),
    ("export", &["--into", "-o", "--out", "--goal", "--mode"], 1, 1),
    ("mcp", &[], 0, 0),
    ("bench", &["--runs"], 1, usize::MAX),
    ("legend", &[], 0, 0),
    ("version", &[], 0, 0),
    ("help", &[], 0, 0),
];

fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

fn closest<'a>(word: &str, options: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let core = |s: &str| s.trim_start_matches('-').to_ascii_lowercase();
    let w = core(word);
    let mut best: Option<(usize, &str)> = None;
    for o in options {
        let c = core(o);
        let d = if !w.is_empty() && c.starts_with(&w) && w.len() >= 2 { 1 } else { distance(&w, &c) };
        let longest = c.chars().count().max(w.chars().count());
        let limit = if longest <= 2 { 0 } else { (longest / 3).max(1) };
        if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, o));
        }
    }
    best.map(|b| b.1)
}

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(v: &[String]) -> Result<Args, String> {
        let mut pos = Vec::new();
        let mut flags = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let a = &v[i];
            if a.starts_with('-') && a != "-" && a.len() > 1 {
                if let Some((k, val)) = a.split_once('=') {
                    flags.push((k.to_string(), Some(val.to_string())));
                } else if TAKES.contains(&a.as_str()) {
                    let val = v.get(i + 1).ok_or_else(|| format!("`{a}` needs a value"))?;
                    flags.push((a.clone(), Some(val.clone())));
                    i += 1;
                } else {
                    flags.push((a.clone(), None));
                }
            } else {
                pos.push(a.clone());
            }
            i += 1;
        }
        Ok(Args { pos, flags })
    }

    fn validate(&self, cmd: &str) -> Result<(), String> {
        let Some(&(_, known, min, max)) = COMMANDS.iter().find(|c| c.0 == cmd) else {
            return Ok(());
        };
        for (k, v) in &self.flags {
            if k == "--help" || k == "-h" {
                continue;
            }
            if !known.contains(&k.as_str()) {
                let mut msg = format!("unknown flag `{k}`");
                if let Some(s) = closest(k, known.iter().copied()) {
                    msg.push_str(&format!("; did you mean `{s}`?"));
                } else if let Some((other, _, _, _)) = COMMANDS.iter().find(|c| c.1.contains(&k.as_str())) {
                    msg.push_str(&format!("; `{k}` belongs to `ledge {other}`"));
                } else if known.is_empty() {
                    msg.push_str(&format!("; `ledge {cmd}` takes no flags"));
                } else {
                    msg.push_str(&format!("; `ledge {cmd}` takes {}", known.join(", ")));
                }
                return Err(msg);
            }
            if v.is_some() && !TAKES.contains(&k.as_str()) {
                return Err(format!("`{k}` takes no value"));
            }
        }
        if self.pos.len() > max {
            let extra = &self.pos[max];
            return Err(match max {
                0 => format!("unexpected argument `{extra}`; `ledge {cmd}` takes none"),
                1 if min == 1 => format!("unexpected argument `{extra}`; `ledge {cmd}` takes one level file"),
                _ => format!("unexpected argument `{extra}`"),
            });
        }
        Ok(())
    }

    fn help(&self) -> bool {
        self.has("--help") || self.has("-h")
    }
    fn has(&self, k: &str) -> bool {
        self.flags.iter().any(|f| f.0 == k)
    }
    fn get(&self, ks: &[&str]) -> Option<String> {
        self.flags.iter().rev().find(|f| ks.contains(&f.0.as_str())).and_then(|f| f.1.clone())
    }
    fn num(&self, ks: &[&str], d: i64) -> Result<i64, String> {
        match self.get(ks) {
            None => Ok(d),
            Some(v) => v.parse().map_err(|_| format!("{} needs a number, got `{v}`", ks[0])),
        }
    }
}

fn read_source(p: &str) -> Result<String, String> {
    if p == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| format!("stdin: {e}"))?;
        Ok(s)
    } else {
        std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"))
    }
}

fn load_level(p: &str, a: &Args) -> Result<(String, Option<ledge_import::GodotLevel>), String> {
    if gd::is_scene(p) {
        let g = gd::open(p, a.get(&["--goal"]), a.get(&["--mode"]))?;
        return Ok((g.imported.text.clone(), Some(g)));
    }
    Ok((read_source(p)?, None))
}

fn report_text(r: &ledge_core::Report, p: &str, g: &Option<ledge_import::GodotLevel>) -> String {
    let t = r.to_text(p);
    match g {
        Some(g) => gd::text(&t, r, g),
        None => t,
    }
}

fn inputs_from(a: &Args) -> Result<Option<Vec<u8>>, String> {
    if let Some(s) = a.get(&["--inputs"]) {
        return ledge_core::trace::decode(&s).map(Some);
    }
    if let Some(f) = a.get(&["--trace"]) {
        let t = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
        return ledge_core::trace::decode(&t).map(Some);
    }
    Ok(None)
}

fn max_states(a: &Args) -> Result<usize, String> {
    let n = a.num(&["--max-states"], ledge_core::DEFAULT_MAX_STATES as i64)?;
    if a.has("--max-states") && a.get(&["--max-states"]).is_none() || n < 1 {
        return Err("--max-states needs a positive number".into());
    }
    Ok(n as usize)
}

fn exit_code(r: &ledge_core::Report, ok: bool) -> u8 {
    if !r.parsed {
        2
    } else if r.unknown() {
        3
    } else if ok {
        0
    } else {
        1
    }
}

fn run(argv: Vec<String>) -> Result<u8, String> {
    let cmd = argv.get(1).cloned().unwrap_or_default();
    let known = COMMANDS.iter().any(|c| c.0 == cmd) || ["", "--version", "-V", "--help", "-h"].contains(&cmd.as_str());
    if !known {
        let hint = closest(&cmd, COMMANDS.iter().map(|c| c.0)).map(|c| format!("; did you mean `{c}`?")).unwrap_or_default();
        return Err(format!("unknown command `{cmd}`{hint}\n\n{USAGE}"));
    }
    let a = Args::parse(&argv[2.min(argv.len())..])?;
    if a.help() {
        println!("{USAGE}");
        return Ok(0);
    }
    a.validate(&cmd)?;
    let level_arg = || a.pos.first().cloned().ok_or_else(|| format!("`ledge {cmd}` needs a level file (or - for stdin)"));
    match cmd.as_str() {
        "check" => {
            let p = level_arg()?;
            let limit = max_states(&a)?;
            let (text, g) = load_level(&p, &a)?;
            let t0 = std::time::Instant::now();
            let lvl = ledge_core::Level::parse(&text);
            let r = ledge_core::check_with(&lvl, limit);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if a.has("--json") {
                let j = ops::with_ms(&r.to_json(), ms);
                println!("{}", match &g {
                    Some(g) => gd::json(&j, &r, g),
                    None => j,
                });
            } else {
                print!("{}", report_text(&r, &p, &g));
                if !a.has("--quiet") {
                    println!("  checked {} states in {:.0} ms", r.states, ms);
                }
            }
            Ok(exit_code(&r, r.errors() == 0 && r.beatable))
        }
        "solve" => {
            let p = level_arg()?;
            let limit = max_states(&a)?;
            let (text, g) = load_level(&p, &a)?;
            let lvl = ledge_core::Level::parse(&text);
            let r = ledge_core::check_with(&lvl, limit);
            if a.has("--json") {
                println!("{}", r.to_json());
            } else if r.beatable {
                let tr = ledge_core::trace::encode(&r.solution);
                println!("{tr}");
                eprintln!("{}: {}", p, r.headline());
                if let Some(o) = a.get(&["-o", "--out"]) {
                    std::fs::write(&o, format!("{tr}\n")).map_err(|e| format!("{o}: {e}"))?;
                    eprintln!("wrote {o}");
                }
            } else {
                print!("{}", report_text(&r, &p, &g));
            }
            Ok(exit_code(&r, r.beatable))
        }
        "render" => {
            let p = level_arg()?;
            let (text, g) = load_level(&p, &a)?;
            let lvl = ledge_core::Level::parse(&text);
            if lvl.has_errors() {
                let r = ledge_core::check(&lvl);
                print!("{}", r.to_text(&p));
                return Ok(2);
            }
            let out = a.get(&["-o", "--out"]).unwrap_or_else(|| "level.png".into());
            let size = match a.get(&["--size"]) {
                Some(s) => Some(ops::parse_size(&s)?),
                None if a.has("--follow") => Some((1200, 675)),
                None => None,
            };
            let scale = match a.get(&["--scale"]) {
                Some(_) => Some(a.num(&["--scale"], 2)?.clamp(1, 8) as usize),
                None if size.is_some() => None,
                None => Some(2),
            };
            let every = a.num(&["--every"], 3)?.clamp(1, 30) as usize;
            let inputs = inputs_from(&a)?;
            let msg = ops::render_file_sized(&lvl, &out, scale, size, every, inputs, !a.has("--no-marks"), g.as_ref().map(|g| &g.units), max_states(&a)?)?;
            println!("{msg}");
            Ok(0)
        }
        "play" => {
            let p = level_arg()?;
            let (text, _) = load_level(&p, &a)?;
            let lvl = ledge_core::Level::parse(&text);
            if lvl.has_errors() {
                print!("{}", ledge_core::check(&lvl).to_text(&p));
                return Ok(2);
            }
            let inputs = inputs_from(&a)?;
            if a.has("--web") {
                let out = a.get(&["-o", "--out"]).unwrap_or_else(|| {
                    let stem = std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "level".into());
                    format!("{stem}.html")
                });
                let html = web::page(&text, inputs.as_deref())?;
                std::fs::write(&out, html).map_err(|e| format!("{out}: {e}"))?;
                let opened = web::should_open(a.has("--open"), a.has("--no-open")) && web::open(&out);
                let how = "arrows or WASD to move, Space/Z to jump, R to restart, P to watch the solver; on-screen buttons on a phone";
                if opened {
                    println!("wrote {out} and opened it in the browser: {how}");
                } else {
                    println!("wrote {out}: open it in a browser ({how}); pass --open to open it from here");
                }
                return Ok(0);
            }
            let inputs = match inputs {
                Some(i) => i,
                None => {
                    let r = ledge_core::check_with(&lvl, max_states(&a)?);
                    if !r.beatable {
                        print!("{}", r.to_text(&p));
                        return Ok(exit_code(&r, false));
                    }
                    r.solution
                }
            };
            let rp = ledge_core::replay(&lvl, &inputs);
            println!("{}", ops::replay_line(&lvl, &rp));
            Ok(if rp.won { 0 } else { 1 })
        }
        "new" => {
            let mode = a.get(&["--mode"]).unwrap_or_else(|| "platformer".into());
            let w = a.num(&["--width"], 32)?;
            let h = a.num(&["--height"], 12)?;
            let text = ops::template(&mode, w as i32, h as i32)?;
            match a.get(&["-o", "--out"]).or_else(|| a.pos.first().cloned()) {
                Some(o) => {
                    if std::path::Path::new(&o).exists() && !a.has("--force") {
                        return Err(format!("{o} exists; pass --force to overwrite"));
                    }
                    std::fs::write(&o, &text).map_err(|e| format!("{o}: {e}"))?;
                    let r = ledge_core::check_text(&text);
                    println!("wrote {o}: {}", r.headline());
                }
                None => print!("{text}"),
            }
            Ok(0)
        }
        "import" => {
            let p = level_arg()?;
            let im = if gd::is_scene(&p) {
                gd::open(&p, a.get(&["--goal"]), a.get(&["--mode"]))?.imported
            } else {
                ledge_import::import_path(std::path::Path::new(&p), a.get(&["--level"]).as_deref())?
            };
            for n in &im.notes {
                eprintln!("note: {n}");
            }
            match a.get(&["-o", "--out"]) {
                Some(o) => {
                    std::fs::write(&o, &im.text).map_err(|e| format!("{o}: {e}"))?;
                    let r = ledge_core::check_text(&im.text);
                    println!("wrote {o}: {}", r.headline());
                }
                None => print!("{}", im.text),
            }
            Ok(0)
        }
        "export" => {
            let p = level_arg()?;
            let into = a.get(&["--into"]).ok_or("`ledge export` needs --into scene.tscn, the Godot scene the level was imported from")?;
            if !gd::is_scene(&into) {
                return Err(format!("--into {into}: export writes Godot scenes (.tscn) only"));
            }
            let fixed = read_source(&p)?;
            let g = gd::open(&into, a.get(&["--goal"]), a.get(&["--mode"]))?;
            let out = a.get(&["-o", "--out"]);
            let keep_uid = out.as_deref().is_some_and(|o| gd::same_file(o, &into));
            let (scene, notes) = ledge_import::export_godot(&g, &fixed, keep_uid)?;
            for n in &notes {
                eprintln!("note: {n}");
            }
            match out {
                Some(o) => {
                    std::fs::write(&o, &scene).map_err(|e| format!("{o}: {e}"))?;
                    let back = gd::open(&o, a.get(&["--goal"]), a.get(&["--mode"]))?;
                    let r = ledge_core::check_text(&back.imported.text);
                    println!("wrote {o}: {}", r.headline());
                }
                None => print!("{scene}"),
            }
            Ok(0)
        }
        "mcp" => {
            mcp::serve().map_err(|e| e.to_string())?;
            Ok(0)
        }
        "bench" => {
            if a.pos.is_empty() {
                return Err("`ledge bench` needs level files".into());
            }
            let runs = a.num(&["--runs"], 5)?.clamp(1, 100) as usize;
            for p in &a.pos {
                let text = read_source(p)?;
                println!("{}", ops::bench(p, &text, runs)?);
            }
            Ok(0)
        }
        "legend" => {
            for (c, d) in ledge_core::level::LEGEND {
                println!("  {c}  {d}");
            }
            Ok(0)
        }
        "version" | "--version" | "-V" => {
            println!("ledge {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        "" | "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(0)
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    match run(argv) {
        Ok(c) => ExitCode::from(c),
        Err(e) => {
            eprintln!("ledge: {e}");
            ExitCode::from(2)
        }
    }
}
