use ledge_core::level::{Level, TILE};
use ledge_core::physics::{State, World, EV_COIN, EV_JUMP, EV_WIN};
use ledge_import::{GodotLevel, GodotOptions};
use ledge_render::{draw, events, Frame, Fx, Overlay, PALETTE};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::exit;

const FX_LIFE: u32 = 400;
const TRY_TAIL: usize = 24;
const FIX_FRAMES: usize = 120;
const WIN_TAIL: usize = 96;

struct Sprite {
    w: usize,
    h: usize,
    px: Vec<Option<u8>>,
}

struct Atlas {
    sprites: Vec<Sprite>,
    index: HashMap<(usize, usize, Vec<Option<u8>>), usize>,
}

impl Atlas {
    fn add(&mut self, s: Sprite) -> usize {
        let key = (s.w, s.h, s.px.clone());
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        self.sprites.push(s);
        self.index.insert(key, self.sprites.len() - 1);
        self.sprites.len() - 1
    }
}

fn fail(msg: String) -> ! {
    eprintln!("site_hero: {msg}");
    exit(1)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn import(dir: &Path) -> GodotLevel {
    ledge_import::import_godot(&dir.join("level.tscn"), &GodotOptions::default()).unwrap_or_else(|e| fail(e))
}

fn report(g: &GodotLevel) -> (ledge_core::Report, Value) {
    let lvl = Level::parse(&g.imported.text);
    let r = ledge_core::check(&lvl);
    let j = ledge_import::godot_report_json(&r.to_json(), &r, &g.units);
    let v: Value = serde_json::from_str(&j).unwrap_or_else(|e| fail(e.to_string()));
    (r, v)
}

fn rows(text: &str) -> (Vec<String>, Vec<Vec<u8>>) {
    let mut head = Vec::new();
    let mut map = Vec::new();
    let mut in_map = false;
    for line in text.lines() {
        if in_map {
            if line.trim().is_empty() {
                break;
            }
            map.push(line.as_bytes().to_vec());
        } else {
            head.push(line.to_string());
            if line.trim() == "map:" {
                in_map = true;
            }
        }
    }
    (head, map)
}

fn join(head: &[String], map: &[Vec<u8>]) -> String {
    let mut s = head.join("\n");
    for r in map {
        s.push('\n');
        s.push_str(std::str::from_utf8(r).unwrap());
    }
    s.push('\n');
    s
}

fn hidden(world: &World, t: u32) -> State {
    let mut s = world.spawn();
    s.x = -64 * TILE;
    s.y = -64 * TILE;
    s.t = t;
    s.coins = u64::MAX;
    s
}

fn no_goal(mut lvl: Level) -> Level {
    lvl.cell_goal.iter_mut().for_each(|g| *g = false);
    lvl
}

fn only_goal(mut lvl: Level, keep: bool) -> Level {
    if !keep {
        lvl.cell_goal.iter_mut().for_each(|g| *g = false);
    }
    lvl
}

fn diff(full: &Frame, base: &Frame, region: (i32, i32, i32, i32)) -> Option<(i32, i32, Sprite)> {
    let (rx0, ry0, rx1, ry1) = (region.0.max(0), region.1.max(0), region.2.min(full.w as i32), region.3.min(full.h as i32));
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in ry0..ry1 {
        for x in rx0..rx1 {
            let i = y as usize * full.w + x as usize;
            if full.px[i] != base.px[i] {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x0 > x1 {
        return None;
    }
    let (w, h) = ((x1 - x0 + 1) as usize, (y1 - y0 + 1) as usize);
    let mut px = Vec::with_capacity(w * h);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let i = y as usize * full.w + x as usize;
            px.push(if full.px[i] != base.px[i] { Some(full.px[i]) } else { None });
        }
    }
    Some((x0, y0, Sprite { w, h, px }))
}

fn whole(f: &Frame) -> (i32, i32, i32, i32) {
    (0, 0, f.w as i32, f.h as i32)
}

fn around(tile: (i32, i32), pad: i32) -> (i32, i32, i32, i32) {
    (tile.0 * 16 - pad, tile.1 * 16 - pad, tile.0 * 16 + 16 + pad, tile.1 * 16 + 16 + pad)
}

fn opaque(f: &Frame) -> Sprite {
    Sprite { w: f.w, h: f.h, px: f.px.iter().map(|&p| Some(p)).collect() }
}

fn write_rgba(path: &Path, w: usize, h: usize, px: &[Option<u8>]) {
    let mut out = Vec::with_capacity(w * h * 4);
    for p in px {
        match p {
            Some(c) => {
                let [r, g, b] = PALETTE[(*c & 63) as usize];
                out.extend_from_slice(&[r, g, b, 255]);
            }
            None => out.extend_from_slice(&[0, 0, 0, 0]),
        }
    }
    std::fs::write(path, out).unwrap_or_else(|e| fail(format!("{}: {e}", path.display())));
}

struct Scene<'a> {
    lvl: &'a Level,
    world: World<'a>,
    goal: (i32, i32),
}

impl<'a> Scene<'a> {
    fn new(lvl: &'a Level) -> Scene<'a> {
        let world = World::new(lvl);
        let goal = lvl.goals[0];
        Scene { lvl, world, goal }
    }
}

fn coin_sprite(atlas: &mut Atlas, sc: &Scene, i: usize, t: u32) -> Value {
    let lvl = no_goal(sc.lvl.clone());
    let mut st = hidden(&sc.world, t);
    let base = draw(&lvl, &st, &sc.world.phys, &Overlay::default());
    st.coins = !(1u64 << i);
    let full = draw(&lvl, &st, &sc.world.phys, &Overlay::default());
    match diff(&full, &base, around(sc.lvl.coins[i], 6)) {
        Some((x, y, s)) => json!([atlas.add(s), x, y]),
        None => Value::Null,
    }
}

fn flag_sprite(atlas: &mut Atlas, sc: &Scene, t: u32) -> Value {
    let st = hidden(&sc.world, t);
    let base = draw(&only_goal(sc.lvl.clone(), false), &st, &sc.world.phys, &Overlay::default());
    let full = draw(&only_goal(sc.lvl.clone(), true), &st, &sc.world.phys, &Overlay::default());
    match diff(&full, &base, (sc.goal.0 * 16 - 8, sc.goal.1 * 16 - 8, sc.goal.0 * 16 + 32, sc.goal.1 * 16 + 18)) {
        Some((x, y, s)) => json!([atlas.add(s), x, y]),
        None => Value::Null,
    }
}

fn player_sprite(atlas: &mut Atlas, sc: &Scene, st: &State, ov: &Overlay) -> Value {
    let lvl = no_goal(sc.lvl.clone());
    let mut shown = st.clone();
    shown.coins = u64::MAX;
    let full = draw(&lvl, &shown, &sc.world.phys, ov);
    let base = draw(&lvl, &hidden(&sc.world, st.t), &sc.world.phys, &Overlay::default());
    match diff(&full, &base, whole(&full)) {
        Some((x, y, s)) => json!([atlas.add(s), x, y]),
        None => Value::Null,
    }
}

struct Run {
    frames: Vec<Value>,
    jumps: Vec<usize>,
    coins: Vec<usize>,
    won: Option<usize>,
}

fn record(atlas: &mut Atlas, sc: &Scene, states: &[(State, Overlay)], clock0: usize) -> Run {
    let mut run = Run { frames: Vec::new(), jumps: Vec::new(), coins: Vec::new(), won: None };
    let phys = sc.world.phys;
    for (k, (st, ov)) in states.iter().enumerate() {
        let t = (clock0 + k) as u32;
        let coins: Vec<Value> = (0..sc.lvl.coins.len())
            .map(|i| if st.coins & (1u64 << i) != 0 { Value::Null } else { coin_sprite(atlas, sc, i, t) })
            .collect();
        let cx = (st.x + phys.pw / 2) as f64 / (TILE / 16) as f64;
        let cy = (st.y + phys.ph / 2) as f64 / (TILE / 16) as f64;
        if st.event & EV_JUMP != 0 && k > 0 {
            run.jumps.push(k);
        }
        if st.event & EV_COIN != 0 {
            run.coins.push(k);
        }
        if st.event & EV_WIN != 0 && run.won.is_none() {
            run.won = Some(k);
        }
        run.frames.push(json!({
            "p": player_sprite(atlas, sc, st, ov),
            "c": coins,
            "f": flag_sprite(atlas, sc, t),
            "x": (cx * 100.0).round() / 100.0,
            "y": (cy * 100.0).round() / 100.0,
            "g": st.grounded() as u8,
        }));
    }
    run
}

fn play(sc: &Scene, inputs: &[u8], tail: usize, settle: bool) -> Vec<(State, Overlay)> {
    let w = &sc.world;
    let mut st = w.spawn();
    let mut ov = Overlay::default();
    let mut out = vec![(st.clone(), ov.clone())];
    let mut fx: Vec<Fx> = Vec::new();
    let mut i = 0usize;
    let mut after = 0usize;
    let mut landed = false;
    loop {
        if st.over() {
            if after >= tail {
                break;
            }
            st.t += 1;
            after += 1;
            ov.motion = (0, 0);
            ov.fx.retain(|f| st.t.wrapping_sub(f.t) < FX_LIFE);
            out.push((st.clone(), ov.clone()));
            continue;
        }
        let b = if i < inputs.len() { inputs[i] } else { 0 };
        if i >= inputs.len() {
            if !settle {
                break;
            }
            if st.grounded() {
                landed = true;
            }
            if landed {
                after += 1;
                if after > tail {
                    break;
                }
            }
        }
        let prev = st.clone();
        w.step(&mut st, b);
        fx.extend(events(sc.lvl, &w.phys, &prev, &st));
        fx.retain(|f| st.t.wrapping_sub(f.t) < FX_LIFE);
        ov.fx = fx.clone();
        ov.motion = (st.x - prev.x, st.y - prev.y);
        out.push((st.clone(), ov.clone()));
        i += 1;
        if i > inputs.len() + 600 {
            fail("the player never settled".into());
        }
    }
    out
}

fn main() {
    let out = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| fail("usage: site_hero <out-dir>".into()));
    std::fs::create_dir_all(&out).unwrap_or_else(|e| fail(e.to_string()));
    let demo = root().join("demo/godot/sky-climb");
    let tmp = std::env::temp_dir().join(format!("ledge-site-hero-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap_or_else(|e| fail(e.to_string()));
    for e in std::fs::read_dir(&demo).unwrap_or_else(|e| fail(e.to_string())) {
        let e = e.unwrap();
        std::fs::copy(e.path(), tmp.join(e.file_name())).unwrap_or_else(|e| fail(e.to_string()));
    }
    std::fs::copy(root().join("tests/godot/sky-climb-fixed-by-agent.tscn"), tmp.join("level.tscn")).unwrap_or_else(|e| fail(e.to_string()));
    let gb = import(&demo);
    let gf = import(&tmp);
    let _ = std::fs::remove_dir_all(&tmp);
    let (rb, jb) = report(&gb);
    let (rf, jf) = report(&gf);
    if rb.beatable || !rf.beatable {
        fail("expected the scene NOT beatable and the agent's fix beatable".into());
    }
    let inputs = rf.solution.clone();
    let solution = ledge_core::trace::encode(&inputs);
    let diag = jb["diagnostics"].as_array().and_then(|d| d.iter().find(|d| d["code"] == "goal_unreachable")).cloned().unwrap_or_else(|| fail("no goal_unreachable diagnostic".into()));
    let gd = diag["godot"].clone();

    let (head, mb) = rows(&gb.imported.text);
    let (_, mf) = rows(&gf.imported.text);
    let mut bare = mb.clone();
    let mut moved = Vec::new();
    for y in 0..mb.len() {
        for x in 0..mb[y].len() {
            if mb[y][x] != mf[y][x] {
                moved.push((x as i32, y as i32));
                bare[y][x] = b'.';
            }
        }
    }
    let broken = Level::parse(&gb.imported.text);
    let fixed = Level::parse(&gf.imported.text);
    let plate_lvl = no_goal(Level::parse(&join(&head, &bare)));
    let sb = Scene::new(&broken);
    let sf = Scene::new(&fixed);
    let ov0 = Overlay::default();

    let plate = draw(&plate_lvl, &hidden(&sb.world, 0), &sb.world.phys, &ov0);
    let mut atlas = Atlas { sprites: Vec::new(), index: HashMap::new() };
    let plat = |lvl: &Level, atlas: &mut Atlas| {
        let f = draw(&no_goal(lvl.clone()), &hidden(&sb.world, 0), &sb.world.phys, &ov0);
        let (x, y, s) = diff(&f, &plate, whole(&f)).unwrap_or_else(|| fail("the platform did not move".into()));
        json!([atlas.add(s), x, y])
    };
    let plat_b = plat(&broken, &mut atlas);
    let plat_f = plat(&fixed, &mut atlas);

    let try_states = play(&sb, &inputs, TRY_TAIL, true);
    let mut fix_states = Vec::new();
    let last = try_states.last().unwrap().0.clone();
    for k in 1..=FIX_FRAMES {
        let mut s = last.clone();
        s.t += k as u32;
        let mut ov = Overlay::default();
        ov.fx = try_states.last().unwrap().1.fx.clone();
        ov.fx.retain(|f| s.t.wrapping_sub(f.t) < FX_LIFE);
        fix_states.push((s, ov));
    }
    let win_states = play(&sf, &inputs, WIN_TAIL, false);

    let a = record(&mut atlas, &sb, &try_states, 0);
    let b = record(&mut atlas, &sb, &fix_states, try_states.len());
    let c = record(&mut atlas, &sf, &win_states, try_states.len() + fix_states.len());
    let won = c.won.unwrap_or_else(|| fail("the fixed run did not win".into()));

    let pad = 1usize;
    let width = 512usize;
    let (mut x, mut y, mut row) = (0usize, 0usize, 0usize);
    let mut rects = Vec::new();
    for s in &atlas.sprites {
        if x + s.w + pad > width {
            x = 0;
            y += row + pad;
            row = 0;
        }
        rects.push((x, y, s.w, s.h));
        x += s.w + pad;
        row = row.max(s.h);
    }
    let height = y + row;
    let mut sheet = vec![None; width * height];
    for (s, &(sx, sy, w, h)) in atlas.sprites.iter().zip(&rects) {
        for yy in 0..h {
            for xx in 0..w {
                sheet[(sy + yy) * width + sx + xx] = s.px[yy * w + xx];
            }
        }
    }
    write_rgba(&out.join("atlas.rgba"), width, height, &sheet);
    write_rgba(&out.join("plate.rgba"), plate.w, plate.h, &opaque(&plate).px);
    let poster = draw(&broken, &sb.world.spawn(), &sb.world.phys, &ov0);
    write_rgba(&out.join("poster.rgba"), poster.w, poster.h, &opaque(&poster).px);
    let end = {
        let (st, ov) = win_states.last().unwrap();
        draw(&fixed, st, &sf.world.phys, ov)
    };
    write_rgba(&out.join("end.rgba"), end.w, end.h, &opaque(&end).px);

    let cell = |c: (i32, i32)| json!([c.0, c.1]);
    let data = json!({
        "scene": "demo/godot/sky-climb/level.tscn",
        "fixed_scene": "tests/godot/sky-climb-fixed-by-agent.tscn",
        "w": plate.w,
        "h": plate.h,
        "godot_px": gb.units.cell.0 / 16.0,
        "solution": solution,
        "frames_to_win": won,
        "before": {
            "summary": jb["summary"],
            "message": gd["message"],
            "needs_rise_px": gd["needs_rise_px"],
            "rise_px": gd["rise_px"],
            "from_px": gd["from_px"],
            "at_px": gd["at_px"],
            "jump_velocity": gd["jump_velocity"],
            "node": gd["node"],
        },
        "after": {
            "summary": jf["summary"],
            "time_s": jf["time_s"],
            "frames": jf["frames"],
        },
        "moved": moved.iter().map(|&c| cell(c)).collect::<Vec<_>>(),
        "coins_b": broken.coins.iter().map(|&c| cell(c)).collect::<Vec<_>>(),
        "coins_f": fixed.coins.iter().map(|&c| cell(c)).collect::<Vec<_>>(),
        "goal_b": cell(sb.goal),
        "goal_f": cell(sf.goal),
        "plat_b": plat_b,
        "plat_f": plat_f,
        "atlas": rects.iter().map(|r| json!([r.0, r.1, r.2, r.3])).collect::<Vec<_>>(),
        "atlas_size": [width, height],
        "try": { "frames": a.frames, "jumps": a.jumps, "coins": a.coins },
        "fix": { "frames": b.frames },
        "win": { "frames": c.frames, "jumps": c.jumps, "coins": c.coins, "won": won },
    });
    std::fs::write(out.join("hero.json"), serde_json::to_string(&data).unwrap()).unwrap_or_else(|e| fail(e.to_string()));
    println!(
        "site_hero: {} sprites in a {width}x{height} atlas, frames {}+{}+{}, solution {solution}, {} -> {}",
        atlas.sprites.len(),
        try_states.len(),
        fix_states.len(),
        win_states.len(),
        jb["summary"],
        jf["summary"]
    );
}
