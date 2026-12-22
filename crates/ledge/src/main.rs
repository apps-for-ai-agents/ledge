mod mcp;
mod ops;
mod web;

use std::io::Read;
use std::process::ExitCode;

const USAGE: &str = "ledge: a 1 MB 2D game engine that plays your level headless and says why nobody can finish it

usage:
  ledge check  <level|->  [--json]                 play the level headless and list what is wrong
  ledge solve  <level|->  [--json] [-o trace.txt]  print a winning input sequence
  ledge render <level|->  -o out.png|out.gif [--inputs \"R20 RJ12\" | --trace file] [--scale N]
  ledge play   <level|->  [--inputs ... | --trace file]   replay inputs headless and report the result
  ledge play   <level|->  --web [-o page.html] [--no-open] write a browser build with the level and open it
  ledge new    [-o file] [--mode platformer|topdown] [--width W] [--height H]
  ledge import <map.ldtk|map.tmj|map.tmx> [--level NAME] [-o out.lvl]
  ledge mcp                                        MCP server on stdin/stdout
  ledge bench  <level>...                          check time and headless playthroughs per second
  ledge legend                                     the map characters

coordinates are (column,row) from the top-left tile, starting at 0.
exit code: 0 = beatable with no errors, 1 = errors found, 2 = bad input.";

struct Args {
    pos: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(v: &[String]) -> Args {
        let takes = ["-o", "--out", "--inputs", "--trace", "--scale", "--mode", "--width", "--height", "--level", "--every", "--runs"];
        let mut pos = Vec::new();
        let mut flags = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let a = &v[i];
            if a.starts_with('-') && a != "-" {
                if let Some((k, val)) = a.split_once('=') {
                    flags.push((k.to_string(), Some(val.to_string())));
                } else if takes.contains(&a.as_str()) && i + 1 < v.len() {
                    flags.push((a.clone(), Some(v[i + 1].clone())));
                    i += 1;
                } else {
                    flags.push((a.clone(), None));
                }
            } else {
                pos.push(a.clone());
            }
            i += 1;
        }
        Args { pos, flags }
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

fn run(argv: Vec<String>) -> Result<u8, String> {
    let cmd = argv.get(1).cloned().unwrap_or_default();
    let a = Args::parse(&argv[2.min(argv.len())..]);
    let level_arg = || a.pos.first().cloned().ok_or_else(|| format!("`ledge {cmd}` needs a level file (or - for stdin)"));
    match cmd.as_str() {
        "check" => {
            let p = level_arg()?;
            let text = read_source(&p)?;
            let t0 = std::time::Instant::now();
            let lvl = ledge_core::Level::parse(&text);
            let r = ledge_core::check(&lvl);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            if a.has("--json") {
                println!("{}", ops::with_ms(&r.to_json(), ms));
            } else {
                print!("{}", r.to_text(&p));
                if !a.has("--quiet") {
                    println!("  checked {} states in {:.0} ms", r.states, ms);
                }
            }
            Ok(if r.parsed && r.errors() == 0 && r.beatable { 0 } else if r.parsed { 1 } else { 2 })
        }
        "solve" => {
            let p = level_arg()?;
            let text = read_source(&p)?;
            let lvl = ledge_core::Level::parse(&text);
            let r = ledge_core::check(&lvl);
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
                print!("{}", r.to_text(&p));
            }
            Ok(if r.beatable { 0 } else if r.parsed { 1 } else { 2 })
        }
        "render" => {
            let p = level_arg()?;
            let text = read_source(&p)?;
            let lvl = ledge_core::Level::parse(&text);
            if lvl.has_errors() {
                let r = ledge_core::check(&lvl);
                print!("{}", r.to_text(&p));
                return Ok(2);
            }
            let out = a.get(&["-o", "--out"]).unwrap_or_else(|| "level.png".into());
            let scale = a.num(&["--scale"], 2)?.clamp(1, 8) as usize;
            let every = a.num(&["--every"], 3)?.clamp(1, 30) as usize;
            let inputs = inputs_from(&a)?;
            let msg = ops::render_file(&lvl, &out, scale, every, inputs, !a.has("--no-marks"))?;
            println!("{msg}");
            Ok(0)
        }
        "play" => {
            let p = level_arg()?;
            let text = read_source(&p)?;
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
                println!("wrote {out}: arrows or WASD to move, Space/Z to jump, R to restart, P to watch the solver");
                if !a.has("--no-open") {
                    web::open(&out);
                }
                return Ok(0);
            }
            let inputs = match inputs {
                Some(i) => i,
                None => {
                    let r = ledge_core::check(&lvl);
                    if !r.beatable {
                        print!("{}", r.to_text(&p));
                        return Ok(1);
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
            let im = ledge_import::import_path(std::path::Path::new(&p), a.get(&["--level"]).as_deref())?;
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
