use super::GodotUnits;
use ledge_core::check::{Diag, Report};
use ledge_core::level::fmt_num;

fn r1(v: f64) -> String {
    fmt_num((v * 10.0).round() / 10.0)
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

pub fn units_line(u: &GodotUnits) -> String {
    let mut s = format!("1 cell = {}x{} px", r1(u.cell.0), r1(u.cell.1));
    if let (Some(l), Some(c)) = (&u.layer, u.layer_cell) {
        s.push_str(&format!(" of `{l}`, Ledge (0,0) = Godot cell ({},{})", c.0, c.1));
    }
    if u.mode == "platformer" {
        match (&u.jump, u.rise) {
            (Some((n, v)), Some(r)) => s.push_str(&format!("; {n} {} rises {} px", fmt_num(*v), r1(r))),
            _ => s.push_str("; no jump velocity in the player script, Ledge's default jump"),
        }
        if u.air_jumps > 0 {
            s.push_str(&format!(" (+{} air jump{})", u.air_jumps, if u.air_jumps == 1 { "" } else { "s" }));
        }
    }
    if let Some((n, v)) = &u.speed {
        s.push_str(&format!(", {n} {} px/s", fmt_num(v.abs())));
    }
    s
}

enum Need {
    Jump(f64, f64),
    Gap(f64, f64),
    None,
}

fn need_of(d: &Diag) -> Need {
    match (d.needs, d.max) {
        (Some(n), Some(m)) if d.message.contains("-tile gap jump") => Need::Gap(n, m),
        (Some(n), Some(m)) if d.message.contains("-tile jump") => Need::Jump(n, m),
        _ => Need::None,
    }
}

struct G {
    text: Vec<String>,
    json: Vec<String>,
}

fn diag(d: &Diag, u: &GodotUnits) -> G {
    let mut text = Vec::new();
    let mut json = Vec::new();
    if let Some(at) = d.at {
        let p = u.px(at);
        let mut t = String::new();
        if let Some(n) = u.node_at(at) {
            t.push_str(&format!("`{n}` "));
            json.push(format!("\"node\":\"{}\"", esc(n)));
        }
        match u.godot_cell(at) {
            Some(g) => {
                t.push_str(&format!("at Godot cell ({},{}), ({},{}) px", g.0, g.1, r1(p.0), r1(p.1)));
                json.push(format!("\"at_cell\":[{},{}]", g.0, g.1));
            }
            None => t.push_str(&format!("at ({},{}) px", r1(p.0), r1(p.1))),
        }
        json.push(format!("\"at_px\":[{},{}]", r1(p.0), r1(p.1)));
        if let Some(f) = d.from {
            let q = u.floor_px(f);
            t.push_str(&format!(", jumping from ({},{}) px", r1(q.0), r1(q.1)));
            json.push(format!("\"from_px\":[{},{}]", r1(q.0), r1(q.1)));
        }
        text.push(t);
    }
    match need_of(d) {
        Need::Jump(n, m) => {
            let need_px = (n + 0.25) * u.cell.1;
            let have_px = u.rise.unwrap_or((m + 0.25) * u.cell.1);
            json.push(format!("\"needs_rise_px\":{}", r1(need_px)));
            json.push(format!("\"rise_px\":{}", r1(have_px)));
            match &u.jump {
                Some((name, v)) => {
                    let want = u.velocity_for(need_px);
                    let sign = if *v < 0.0 { -1.0 } else { 1.0 };
                    text.push(format!(
                        "needs a jump rising {} px; {name} {} rises {} px, {name} {} would do it",
                        r1(need_px),
                        fmt_num(*v),
                        r1(have_px),
                        fmt_num(want * sign)
                    ));
                    json.push(format!("\"jump_velocity\":{}", fmt_num(*v)));
                    json.push(format!("\"jump_velocity_needed\":{}", fmt_num(want * sign)));
                }
                None => text.push(format!("needs a jump rising {} px; the player jumps {} px", r1(need_px), r1(have_px))),
            }
        }
        Need::Gap(n, m) => {
            let need_px = n * u.cell.0;
            let have_px = m * u.cell.0;
            json.push(format!("\"needs_gap_px\":{}", r1(need_px)));
            json.push(format!("\"gap_px\":{}", r1(have_px)));
            match &u.speed {
                Some((name, v)) => text.push(format!("needs a {} px running jump; at {name} {} px/s the longest is {} px", r1(need_px), fmt_num(v.abs()), r1(have_px))),
                None => text.push(format!("needs a {} px running jump; the longest is {} px", r1(need_px), r1(have_px))),
            }
        }
        Need::None => {}
    }
    let joined = text.join("; ");
    if !joined.is_empty() {
        json.push(format!("\"message\":\"{}\"", esc(&joined)));
    }
    G { text: if joined.is_empty() { Vec::new() } else { vec![joined] }, json }
}

pub fn label(d: &Diag, u: &GodotUnits) -> Option<String> {
    match need_of(d) {
        Need::Jump(n, m) => {
            let need_px = (n + 0.25) * u.cell.1;
            let have_px = u.rise.unwrap_or((m + 0.25) * u.cell.1);
            Some(format!("NEEDS {} PX, JUMP IS {}", need_px.round(), have_px.round()))
        }
        Need::Gap(n, m) => Some(format!("GAP {} PX, MAX {}", (n * u.cell.0).round(), (m * u.cell.0).round())),
        Need::None => None,
    }
}

pub fn status(d: &Diag, u: &GodotUnits) -> Option<String> {
    let who = d.at.and_then(|a| u.node_at(a)).map(String::from).unwrap_or_else(|| "the goal".into());
    match need_of(d) {
        Need::Jump(n, m) => {
            let need_px = (n + 0.25) * u.cell.1;
            let have_px = u.rise.unwrap_or((m + 0.25) * u.cell.1);
            Some(match &u.jump {
                Some((name, v)) => format!("unreachable: {who} needs a {} px jump, {name} {} rises {} px", need_px.round(), fmt_num(*v), have_px.round()),
                None => format!("unreachable: {who} needs a {} px jump, the player jumps {} px", need_px.round(), have_px.round()),
            })
        }
        Need::Gap(n, m) => Some(format!("unreachable: {who} needs a {} px running jump, the longest is {} px", (n * u.cell.0).round(), (m * u.cell.0).round())),
        Need::None => None,
    }
}

pub fn report_text(text: &str, r: &Report, u: &GodotUnits) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + r.diags.len() + 1);
    let mut di = 0;
    let mut i = 0;
    if !lines.is_empty() {
        out.push(lines.remove(0));
        out.push(format!("  godot   {}", units_line(u)));
    }
    while i < lines.len() {
        let l = &lines[i];
        out.push(l.clone());
        i += 1;
        if di < r.diags.len() && l.ends_with(&r.diags[di].message) && l.starts_with("  ") {
            while i < lines.len() && lines[i].starts_with("          ") {
                out.push(lines[i].clone());
                i += 1;
            }
            for t in diag(&r.diags[di], u).text {
                out.push(format!("          godot: {t}"));
            }
            di += 1;
        }
    }
    let mut s = out.join("\n");
    if text.ends_with('\n') {
        s.push('\n');
    }
    s
}

pub fn report_json(json: &str, r: &Report, u: &GodotUnits) -> String {
    let mut head = format!(
        "\"godot\":{{\"scene\":\"{}\",\"cell_px\":[{},{}],\"origin_px\":[{},{}],",
        esc(&u.scene),
        r1(u.cell.0),
        r1(u.cell.1),
        r1(u.origin.0),
        r1(u.origin.1)
    );
    if let (Some(l), Some(c)) = (&u.layer, u.layer_cell) {
        head.push_str(&format!("\"layer\":\"{}\",\"layer_cell\":[{},{}],", esc(l), c.0, c.1));
    }
    head.push_str(&format!("\"ticks_per_s\":{},\"gravity\":{},", fmt_num(u.ticks), r1(u.gravity)));
    if let Some((n, v)) = &u.jump {
        head.push_str(&format!("\"jump\":{{\"name\":\"{}\",\"value\":{}}},", esc(n), fmt_num(*v)));
    }
    if let Some(rp) = u.rise {
        head.push_str(&format!("\"rise_px\":{},", r1(rp)));
    }
    if let Some((n, v)) = &u.speed {
        head.push_str(&format!("\"speed\":{{\"name\":\"{}\",\"value\":{}}},", esc(n), fmt_num(v.abs())));
    }
    head.push_str(&format!("\"air_jumps\":{},\"summary\":\"{}\"}},", u.air_jumps, esc(&units_line(u))));
    let mut s = String::with_capacity(json.len() + head.len() + 256);
    let Some(rest) = json.strip_prefix('{') else { return json.to_string() };
    s.push('{');
    s.push_str(&head);
    let marker = "{\"severity\":";
    let mut cur = rest;
    let mut di = 0;
    let start = cur.find("\"diagnostics\":[").map(|p| p + 15).unwrap_or(cur.len());
    s.push_str(&cur[..start]);
    cur = &cur[start..];
    while let Some(p) = cur.find(marker) {
        s.push_str(&cur[..p + 1]);
        if let Some(d) = r.diags.get(di) {
            let g = diag(d, u);
            if !g.json.is_empty() {
                s.push_str(&format!("\"godot\":{{{}}},", g.json.join(",")));
            }
        }
        di += 1;
        cur = &cur[p + 1..];
    }
    s.push_str(cur);
    s
}
