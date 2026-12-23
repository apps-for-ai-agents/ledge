use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ledge")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ledge-cli-test-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(bin()).args(args).current_dir(root()).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into())
}

#[test]
fn check_reports_the_impossible_jump() {
    let (code, out, _) = run(&["check", "demo/sky-v1.lvl"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("needs a 3.8-tile jump, max is 3.0"), "{out}");
    let (code, out, _) = run(&["check", "demo/sky-v2.lvl"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("beatable in"), "{out}");
}

#[test]
fn check_json_is_valid() {
    let (code, out, _) = run(&["check", "demo/sky-v1.lvl", "--json"]);
    assert_eq!(code, 1);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["beatable"], false);
    let d = &v["diagnostics"][0];
    assert_eq!(d["code"], "goal_unreachable");
    assert!(d["needs"].as_f64().unwrap() > 3.0);
}

#[test]
fn capped_search_is_unknown_not_unbeatable() {
    let (code, out, _) = run(&["check", "demo/sky-v1.lvl", "--max-states", "500"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("UNKNOWN (search limit)"), "{out}");
    assert!(out.contains("not reached before the search limit (500 states); this is not proof that it is unreachable"), "{out}");
    assert!(out.contains("--max-states"), "{out}");
    for claim in ["NOT beatable", "3x", "needs a", "walled off"] {
        assert!(!out.contains(claim), "{claim}: {out}");
    }
    let (code, out, _) = run(&["check", "demo/sky-v1.lvl", "--max-states", "500", "--json"]);
    assert_eq!(code, 3);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert!(v["beatable"].is_null(), "{out}");
    assert_eq!(v["verdict"], "unknown");
    assert_eq!(v["capped"], true);
    let (code, out, _) = run(&["solve", "demo/sky-v1.lvl", "--max-states", "500"]);
    assert_eq!(code, 3, "{out}");
    let (code, out, _) = run(&["check", "demo/sky-v1.lvl", "--json"]);
    assert_eq!(code, 1);
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["verdict"], "not_beatable");
    assert_eq!(v["capped"], false);
    let (code, _, err) = run(&["check", "demo/sky-v1.lvl", "--max-states", "0"]);
    assert_eq!(code, 2);
    assert!(err.contains("--max-states"), "{err}");
}

#[test]
fn solve_then_play_wins() {
    let (code, out, _) = run(&["solve", "demo/sky-v2.lvl"]);
    assert_eq!(code, 0);
    let trace = out.trim().to_string();
    let (code, out, _) = run(&["play", "demo/sky-v2.lvl", "--inputs", &trace]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("won at frame"), "{out}");
    let (code, out, _) = run(&["play", "demo/sky-v2.lvl", "--inputs", "R40"]);
    assert_eq!(code, 1);
    assert!(out.contains("inputs ran out"), "{out}");
}

#[test]
fn new_level_is_beatable() {
    for mode in ["platformer", "topdown"] {
        let p = tmp(&format!("new-{mode}.lvl"));
        let _ = std::fs::remove_file(&p);
        let (code, out, err) = run(&["new", "--mode", mode, "-o", p.to_str().unwrap()]);
        assert_eq!(code, 0, "{out}{err}");
        assert!(out.contains("beatable in"), "{mode}: {out}");
        let (code, _, _) = run(&["check", p.to_str().unwrap()]);
        assert_eq!(code, 0);
    }
}

#[test]
fn render_writes_png_and_gif() {
    let png = tmp("sky.png");
    let gif = tmp("sky.gif");
    let (code, out, err) = run(&["render", "demo/sky-v1.lvl", "-o", png.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(&std::fs::read(&png).unwrap()[..8], b"\x89PNG\r\n\x1a\n");
    let (code, out, err) = run(&["render", "demo/sky-v2.lvl", "-o", gif.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(&std::fs::read(&gif).unwrap()[..6], b"GIF89a");
}

#[test]
fn renders_are_byte_identical() {
    let bless = std::env::var("LEDGE_BLESS").is_ok();
    for (level, name) in [("demo/sky-v1.lvl", "sky-v1.png"), ("demo/sky-fixed-by-agent.lvl", "sky-fixed.gif")] {
        let out = tmp(name);
        let (code, o, e) = run(&["render", level, "-o", out.to_str().unwrap()]);
        assert_eq!(code, 0, "{o}{e}");
        let got = std::fs::read(&out).unwrap();
        let want = root().join("tests/render").join(name);
        if bless {
            std::fs::create_dir_all(want.parent().unwrap()).unwrap();
            std::fs::write(&want, &got).unwrap();
        } else {
            let exp = std::fs::read(&want).unwrap();
            assert!(exp == got, "{name}: {} bytes rendered, {} expected", got.len(), exp.len());
        }
    }
}

#[test]
fn stdin_and_bad_input() {
    let mut c = Command::new(bin()).args(["check", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(b"map:\n#####\n#@.G#\n#####\n").unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stdout));
    let (code, out, _) = run(&["check", "crates/ledge/Cargo.toml"]);
    assert_eq!(code, 2, "{out}");
    let (code, _, err) = run(&["frobnicate"]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown command"));
}

#[test]
fn unknown_flags_fail_with_a_suggestion() {
    let cases: &[(&[&str], &str)] = &[
        (&["check", "demo/sky-v1.lvl", "--jsn"], "unknown flag `--jsn`; did you mean `--json`?"),
        (&["solve", "demo/sky-v1.lvl", "--jsno"], "unknown flag `--jsno`; did you mean `--json`?"),
        (&["render", "demo/sky-v1.lvl", "--scal", "3"], "unknown flag `--scal`; did you mean `--scale`?"),
        (&["render", "demo/sky-v1.lvl", "--no-mark"], "unknown flag `--no-mark`; did you mean `--no-marks`?"),
        (&["play", "demo/sky-v1.lvl", "--web", "--no-opn"], "unknown flag `--no-opn`; did you mean `--no-open`?"),
        (&["play", "demo/sky-v1.lvl", "--imputs", "R10"], "unknown flag `--imputs`; did you mean `--inputs`?"),
        (&["new", "--widht", "40"], "unknown flag `--widht`; did you mean `--width`?"),
        (&["import", "x.ldtk", "--levle", "A"], "unknown flag `--levle`; did you mean `--level`?"),
        (&["bench", "demo/sky-v1.lvl", "--run", "2"], "unknown flag `--run`; did you mean `--runs`?"),
        (&["check", "demo/sky-v1.lvl", "--web"], "unknown flag `--web`; `--web` belongs to `ledge play`"),
        (&["mcp", "--verbose"], "unknown flag `--verbose`; `ledge mcp` takes no flags"),
        (&["legend", "--zzz"], "unknown flag `--zzz`; `ledge legend` takes no flags"),
        (&["check", "demo/sky-v1.lvl", "demo/sky-v2.lvl"], "unexpected argument `demo/sky-v2.lvl`; `ledge check` takes one level file"),
        (&["render", "demo/sky-v1.lvl", "-o"], "`-o` needs a value"),
        (&["check", "demo/sky-v1.lvl", "--json=yes"], "`--json` takes no value"),
        (&["chek", "demo/sky-v1.lvl"], "unknown command `chek`; did you mean `check`?"),
    ];
    for (args, want) in cases {
        let (code, out, err) = run(args);
        assert_eq!(code, 2, "{args:?}: {out}{err}");
        assert!(err.contains(want), "{args:?}: wanted `{want}`, got: {err}");
        assert!(out.is_empty(), "{args:?} printed before failing: {out}");
    }
    let (code, out, _) = run(&["check", "demo/sky-v1.lvl", "--json", "--quiet"]);
    assert_eq!(code, 1, "{out}");
    let (code, out, _) = run(&["check", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("usage:"), "{out}");
}

#[cfg(unix)]
#[test]
fn play_web_opens_a_browser_only_on_a_terminal_or_with_open() {
    use std::os::unix::fs::PermissionsExt;
    let bin_dir = tmp("fake-opener");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let marker = bin_dir.join("opened.txt");
    for name in ["open", "xdg-open"] {
        let p = bin_dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\necho \"$1\" >> '{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = format!("{}:{}", bin_dir.display(), std::env::var("PATH").unwrap_or_default());
    let page = tmp("sky-web.html");
    let play = |extra: &[&str]| {
        let mut args = vec!["play", "demo/sky-v1.lvl", "--web", "-o", page.to_str().unwrap()];
        args.extend_from_slice(extra);
        let o = Command::new(bin()).args(&args).current_dir(root()).env("PATH", &path).env("DISPLAY", ":0").env_remove("CI").output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).to_string())
    };
    let wait_for = |secs: u64| {
        let t0 = std::time::Instant::now();
        while t0.elapsed() < std::time::Duration::from_secs(secs) {
            if marker.exists() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        marker.exists()
    };
    let _ = std::fs::remove_file(&marker);
    let (code, out) = play(&[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("pass --open"), "{out}");
    assert!(!wait_for(1), "a piped `ledge play --web` opened a browser");
    let (code, out) = play(&["--open", "--no-open"]);
    assert_eq!(code, 0, "{out}");
    assert!(!wait_for(1), "--no-open opened a browser");
    let (code, out) = play(&["--open"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("opened it in the browser"), "{out}");
    assert!(wait_for(10), "--open did not run the opener");
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(html.contains("id=\"pad\"") && html.contains("Let the agent fix it"), "the page lacks the touch controls");
}

struct Mcp {
    child: std::process::Child,
    out: BufReader<std::process::ChildStdout>,
    id: i64,
}

impl Mcp {
    fn start() -> Mcp {
        let mut child = Command::new(bin()).arg("mcp").current_dir(root()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        Mcp { child, out, id: 0 }
    }
    fn send(&mut self, v: Value) {
        let s = self.child.stdin.as_mut().unwrap();
        writeln!(s, "{v}").unwrap();
        s.flush().unwrap();
    }
    fn req(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.send(json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}));
        let mut line = String::new();
        self.out.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], self.id);
        v
    }
    fn call(&mut self, name: &str, args: Value) -> Value {
        let v = self.req("tools/call", json!({"name": name, "arguments": args}));
        v["result"].clone()
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn text_of(r: &Value) -> String {
    r["content"].as_array().unwrap().iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn mcp_agent_loop() {
    let mut m = Mcp::start();
    let init = m.req("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "ledge");
    m.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    let tools = m.req("tools/list", json!({}));
    let names: Vec<String> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    for n in ["level_guide", "level_new", "level_write", "level_edit", "level_read", "level_check", "level_solve", "level_replay", "level_render", "level_import"] {
        assert!(names.contains(&n.to_string()), "missing {n}");
    }
    let guide = m.call("level_guide", json!({}));
    assert!(text_of(&guide).contains("Map characters"));

    let p = tmp("agent.lvl");
    let broken = std::fs::read_to_string(root().join("demo/sky-v1.lvl")).unwrap();
    let r = m.call("level_write", json!({"path": p, "text": broken}));
    assert_eq!(r["isError"], false);
    assert_eq!(r["structuredContent"]["beatable"], false);
    assert!(text_of(&r).contains("needs a 3.8-tile jump"), "{}", text_of(&r));

    let r = m.call("level_edit", json!({"path": p, "rows": [
        {"y": 3, "text": "#..........................#"},
        {"y": 4, "text": "#..........................#"},
        {"y": 5, "text": "#.....................G....#"},
        {"y": 6, "text": "#..........o.........####..#"}
    ]}));
    assert_eq!(r["isError"], false, "{}", text_of(&r));
    assert_eq!(r["structuredContent"]["beatable"], true, "{}", text_of(&r));

    let r = m.call("level_edit", json!({"path": p, "set": [{"x": 22, "y": 5, "tile": "Q"}]}));
    assert_eq!(r["isError"], true);

    let r = m.call("level_solve", json!({"path": p}));
    let inputs = r["structuredContent"]["inputs"].as_str().unwrap().to_string();
    let r = m.call("level_replay", json!({"path": p, "inputs": inputs}));
    assert_eq!(r["structuredContent"]["won"], true);

    let out = tmp("agent.png");
    let r = m.call("level_render", json!({"path": p, "out": out}));
    assert_eq!(r["isError"], false, "{}", text_of(&r));
    let img = r["content"].as_array().unwrap().iter().find(|c| c["type"] == "image").unwrap();
    assert_eq!(img["mimeType"], "image/png");
    assert!(img["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));

    let r = m.call("level_check", json!({"text": broken, "max_states": 500}));
    assert_eq!(r["isError"], false, "{}", text_of(&r));
    assert!(r["structuredContent"]["beatable"].is_null(), "{}", text_of(&r));
    assert_eq!(r["structuredContent"]["verdict"], "unknown");
    let r = m.call("level_solve", json!({"text": broken, "max_states": 500}));
    assert_eq!(r["structuredContent"]["verdict"], "unknown");
    let r = m.call("level_check", json!({"text": broken, "max_states": -1}));
    assert_eq!(r["isError"], true);

    let r = m.req("tools/call", json!({"name": "nope", "arguments": {}}));
    assert!(r["error"]["code"].as_i64().is_some());
    let r = m.req("no/such", json!({}));
    assert_eq!(r["error"]["code"], -32601);
}
