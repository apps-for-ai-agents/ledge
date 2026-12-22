use ledge_core::level::{Level, Severity, FPS};
use ledge_core::physics::World;
use ledge_core::{check, Replay, Report};
use ledge_render::{Mark, MarkKind, Overlay};

pub fn with_ms(json: &str, ms: f64) -> String {
    format!("{{\"check_ms\":{},{}", ledge_core::json::num(ms, 1), &json[1..])
}

pub fn label_for(code: &str, needs: Option<f64>, max: Option<f64>) -> String {
    match code {
        "unreachable" | "goal_unreachable" => match (needs, max) {
            (Some(n), Some(m)) => format!("NEEDS {:.1}, MAX {:.1}", n, m),
            _ => "UNREACHABLE".into(),
        },
        "softlock" | "coin_softlock" => "SOFTLOCK".into(),
        "goal_blocked_by_spikes" | "blocked_by_spikes" => "SPIKES BLOCK".into(),
        "goal_blocked_by_enemy" | "blocked_by_enemy" => "ENEMY BLOCKS".into(),
        "goal_blocked_by_ceiling" | "blocked_by_ceiling" => "LOW CEILING".into(),
        "goal_behind_locked_door" | "behind_locked_door" => "NO KEY".into(),
        "door_never_opens" => "NEVER OPENS".into(),
        "coin_route" => "SKIPPED".into(),
        _ => code.to_ascii_uppercase().replace('_', " "),
    }
}

pub fn marks(r: &Report) -> Vec<Mark> {
    let mut v: Vec<Mark> = Vec::new();
    for d in &r.diags {
        let Some(at) = d.at else { continue };
        let kind = match d.severity {
            Severity::Error => MarkKind::Error,
            Severity::Warning => MarkKind::Warning,
            Severity::Info => MarkKind::Ok,
        };
        if v.iter().any(|m| m.tile == at) {
            continue;
        }
        v.push(Mark { tile: at, kind, label: Some(label_for(d.code, d.needs, d.max)) });
    }
    v
}

pub fn trail(lvl: &Level, inputs: &[u8]) -> Vec<(i32, i32)> {
    let w = World::new(lvl);
    let mut s = w.spawn();
    let mut out = Vec::new();
    for (i, &b) in inputs.iter().enumerate() {
        w.step(&mut s, b);
        if i % 3 == 0 {
            out.push((s.x + w.phys.pw / 2, s.y + w.phys.ph / 2));
        }
        if s.over() {
            break;
        }
    }
    out
}

pub fn banner(lvl: &Level, r: &Report) -> String {
    let name = if lvl.name.is_empty() { "LEVEL".to_string() } else { lvl.name.clone() };
    format!("{}: {}", name, r.headline())
}

pub fn first_problem(r: &Report) -> Option<String> {
    r.diags.iter().find(|d| d.severity == Severity::Error).map(|d| match d.message.find(" (from (") {
        Some(i) if d.message.ends_with(')') => d.message[..i].to_string(),
        _ => d.message.clone(),
    })
}

pub fn render_png(lvl: &Level, r: &Report, scale: usize, with_marks: bool) -> Vec<u8> {
    let world = World::new(lvl);
    let ov = Overlay {
        marks: if with_marks { marks(r) } else { Vec::new() },
        trail: if r.beatable { trail(lvl, &r.solution) } else { Vec::new() },
        banner: Some(banner(lvl, r)),
        status: if with_marks { first_problem(r) } else { None },
    };
    let f = ledge_render::draw(lvl, &world.spawn(), &world.phys, &ov);
    ledge_render::encode_png(&ledge_render::scale(&f, scale))
}

pub fn render_gif(lvl: &Level, r: &Report, inputs: &[u8], scale: usize, every: usize) -> Vec<u8> {
    let rp = ledge_core::replay(lvl, inputs);
    let status = if rp.won {
        format!("WON IN {:.1} S, {} OF {} COINS", rp.frames as f64 / FPS as f64, rp.coins, lvl.coins.len())
    } else {
        rp.cause.to_ascii_uppercase()
    };
    let ov = Overlay {
        marks: Vec::new(),
        trail: Vec::new(),
        banner: Some(banner(lvl, r)),
        status: Some(status),
    };
    let frames: Vec<ledge_render::Frame> = ledge_render::render_run(lvl, inputs, every, &ov).iter().map(|f| ledge_render::scale(f, scale)).collect();
    let delay = ((every as f64 * 100.0 / FPS as f64).round() as u16).max(2);
    ledge_render::encode_gif(&frames, delay)
}

pub fn render_file(lvl: &Level, out: &str, scale: usize, every: usize, inputs: Option<Vec<u8>>, with_marks: bool) -> Result<String, String> {
    let r = check(lvl);
    let lower = out.to_ascii_lowercase();
    let bytes = if lower.ends_with(".gif") {
        let inputs = match inputs {
            Some(i) => i,
            None if r.beatable => r.solution.clone(),
            None => {
                let png = render_png(lvl, &r, scale, with_marks);
                let alt = format!("{}.png", out.trim_end_matches(".gif").trim_end_matches(".GIF"));
                std::fs::write(&alt, png).map_err(|e| format!("{alt}: {e}"))?;
                return Err(format!("level is not beatable, so there is no run to animate; wrote the diagnostics picture to {alt}"));
            }
        };
        render_gif(lvl, &r, &inputs, scale, every)
    } else if lower.ends_with(".png") {
        render_png(lvl, &r, scale, with_marks)
    } else {
        return Err(format!("{out}: use a .png or .gif file name"));
    };
    std::fs::write(out, &bytes).map_err(|e| format!("{out}: {e}"))?;
    Ok(format!("wrote {out} ({} bytes): {}", bytes.len(), r.headline()))
}

pub fn replay_line(lvl: &Level, rp: &Replay) -> String {
    let w = World::new(lvl);
    let (x, y) = w.feet_tile(&rp.end);
    let secs = rp.frames as f64 / FPS as f64;
    if rp.won {
        format!("won at frame {} ({:.1} s), {} of {} coins", rp.frames, secs, rp.coins, lvl.coins.len())
    } else if rp.dead {
        format!("{} at ({x},{y}) on frame {} ({:.1} s), {} of {} coins", rp.cause, rp.frames, secs, rp.coins, lvl.coins.len())
    } else {
        format!("inputs ran out at ({x},{y}) after {} frames ({:.1} s); the goal was not reached", rp.frames, secs)
    }
}

pub fn template(mode: &str, w: i32, h: i32) -> Result<String, String> {
    let td = match mode.to_ascii_lowercase().as_str() {
        "platformer" | "platform" | "side" => false,
        "topdown" | "top-down" | "top" => true,
        m => return Err(format!("mode must be platformer or topdown, got `{m}`")),
    };
    if !(12..=200).contains(&w) || !(7..=100).contains(&h) {
        return Err("width must be 12..200 and height 7..100".into());
    }
    let mut g = vec![vec![b'.'; w as usize]; h as usize];
    for x in 0..w as usize {
        g[0][x] = b'#';
        g[h as usize - 1][x] = b'#';
    }
    for row in g.iter_mut() {
        row[0] = b'#';
        row[w as usize - 1] = b'#';
    }
    let (wu, hu) = (w as usize, h as usize);
    if td {
        g[1][1] = b'@';
        g[hu - 2][wu - 2] = b'G';
        let mid = wu / 2;
        for row in g.iter_mut().take(hu - 1).skip(1) {
            row[mid] = b'#';
        }
        g[hu / 2][mid] = b'.';
        g[hu - 2][mid / 2] = b'o';
        g[1][mid + (wu - mid) / 2] = b'o';
    } else {
        g[hu - 2][2] = b'@';
        g[hu - 2][wu - 3] = b'G';
        let c = wu / 2;
        for x in c - 2..c + 2 {
            g[hu - 4][x] = b'#';
        }
        g[hu - 5][c] = b'o';
        g[hu - 2][wu / 4] = b'o';
        g[hu - 3][3 * wu / 4] = b'o';
    }
    let mut s = format!("name: New level\nmode: {}\nmap:\n", if td { "topdown" } else { "platformer" });
    for row in g {
        s.push_str(std::str::from_utf8(&row).unwrap());
        s.push('\n');
    }
    Ok(s)
}

pub fn bench(p: &str, text: &str, runs: usize) -> Result<String, String> {
    let lvl = Level::parse(text);
    if lvl.has_errors() {
        return Err(format!("{p}: level has errors"));
    }
    let mut times = Vec::new();
    let mut r = check(&lvl);
    for _ in 0..runs {
        let t0 = std::time::Instant::now();
        r = check(&lvl);
        times.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = times[times.len() / 2];
    let mut line = format!("{p}: check {:.1} ms median of {runs} ({} states), {}", med, r.states, r.headline());
    if r.beatable {
        let w = World::new(&lvl);
        let t0 = std::time::Instant::now();
        let mut n = 0u64;
        let mut frames = 0u64;
        while t0.elapsed().as_secs_f64() < 1.0 {
            for _ in 0..50 {
                let (s, f) = w.run(&r.solution);
                if !s.won() {
                    return Err(format!("{p}: replay failed"));
                }
                frames += f as u64;
                n += 1;
            }
        }
        let secs = t0.elapsed().as_secs_f64();
        line.push_str(&format!(
            "; {:.0} headless playthroughs/s ({:.1} M frames/s, {:.0}x real time)",
            n as f64 / secs,
            frames as f64 / secs / 1e6,
            frames as f64 / secs / FPS as f64
        ));
    }
    Ok(line)
}

pub fn ruler(lvl: &Level) -> String {
    let mut s = String::new();
    let w = lvl.w as usize;
    let pad = 5;
    if w > 10 {
        s.push_str(&" ".repeat(pad));
        for x in 0..w {
            s.push(if x % 10 == 0 { char::from(b'0' + ((x / 10) % 10) as u8) } else { ' ' });
        }
        s.push('\n');
    }
    s.push_str(&" ".repeat(pad));
    for x in 0..w {
        s.push(char::from(b'0' + (x % 10) as u8));
    }
    s.push('\n');
    for (y, row) in lvl.map_rows().iter().enumerate() {
        s.push_str(&format!("{:>3}  {}\n", y, row));
    }
    s
}
