use super::tiles::{encode_layer_data, encode_tilemap, Cell, Enc};
use super::{GodotLevel, Model};
use ledge_core::level::fmt_num;
use ledge_core::Level;
use std::collections::{BTreeMap, HashSet};

fn terrain(c: u8) -> u8 {
    if matches!(c, b'#' | b'=' | b'^' | b'H') {
        c
    } else {
        b'.'
    }
}

fn object(c: u8) -> Option<u8> {
    if matches!(c, b'@' | b'G' | b'o' | b'k' | b'D' | b'E') {
        Some(c)
    } else {
        None
    }
}

fn gnum(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

struct Edit {
    at: usize,
    end: usize,
    text: String,
}

struct LayerEdit {
    removed: HashSet<usize>,
    replaced: BTreeMap<usize, (u8, (i32, i32))>,
    added: Vec<(u8, (i32, i32), (i32, i32))>,
}

impl LayerEdit {
    fn new() -> LayerEdit {
        LayerEdit { removed: HashSet::new(), replaced: BTreeMap::new(), added: Vec::new() }
    }
}

fn mask(occ: &HashSet<(i32, i32)>, x: i32, y: i32) -> u8 {
    let mut m = 0;
    for (k, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].iter().enumerate() {
        if occ.contains(&(x + dx, y + dy)) {
            m |= 1 << k;
        }
    }
    m
}

fn pick_tile(m: &Model, li: usize, ch: u8, want: u8) -> Option<(i32, i32, i32)> {
    let l = &m.layers[li];
    let occ: HashSet<(i32, i32)> = l.cells.iter().zip(&l.kinds).filter(|(_, k)| k.is_some_and(|k| terrain(k) != b'.')).map(|(c, _)| (c.x, c.y)).collect();
    let mut stats: BTreeMap<(u32, std::cmp::Reverse<usize>, (i32, i32, i32)), ()> = BTreeMap::new();
    let mut counts: BTreeMap<(u8, (i32, i32, i32)), usize> = BTreeMap::new();
    for (c, k) in l.cells.iter().zip(&l.kinds) {
        if *k != Some(ch) {
            continue;
        }
        *counts.entry((mask(&occ, c.x, c.y), (c.src, c.ax, c.ay))).or_insert(0) += 1;
    }
    for ((mk, tile), n) in &counts {
        let dist = (mk ^ want).count_ones();
        stats.insert((dist, std::cmp::Reverse(*n), *tile), ());
    }
    let (_, _, tile) = *stats.keys().next()?;
    Some(tile)
}

fn pick_alt(m: &Model, li: usize, ch: u8, want: u8, tile: (i32, i32, i32)) -> i32 {
    let l = &m.layers[li];
    let occ: HashSet<(i32, i32)> = l.cells.iter().zip(&l.kinds).filter(|(_, k)| k.is_some_and(|k| terrain(k) != b'.')).map(|(c, _)| (c.x, c.y)).collect();
    let mut best: BTreeMap<(u32, std::cmp::Reverse<usize>, i32), ()> = BTreeMap::new();
    let mut counts: BTreeMap<(u8, i32), usize> = BTreeMap::new();
    for (c, k) in l.cells.iter().zip(&l.kinds) {
        if *k == Some(ch) && (c.src, c.ax, c.ay) == tile {
            *counts.entry((mask(&occ, c.x, c.y), c.alt)).or_insert(0) += 1;
        }
    }
    for ((mk, alt), n) in counts {
        best.insert(((mk ^ want).count_ones(), std::cmp::Reverse(n), alt), ());
    }
    best.keys().next().map(|k| k.2).unwrap_or(0)
}

fn layer_cell(m: &Model, li: usize, ledge: (i32, i32)) -> (i32, i32) {
    let l = &m.layers[li];
    let w = (m.origin.0 + (ledge.0 + m.min.0) as f64 * m.cell.0 + m.cell.0 / 2.0, m.origin.1 + (ledge.1 + m.min.1) as f64 * m.cell.1 + m.cell.1 / 2.0);
    let p = l.xf.inverse().apply(w);
    ((p.0 / l.ts.size.0).floor() as i32, (p.1 / l.ts.size.1).floor() as i32)
}

fn subtree_sections(m: &Model, path: &str) -> Vec<usize> {
    let doc = &m.top.doc;
    let mut out = Vec::new();
    for (si, s) in doc.sections.iter().enumerate() {
        if s.tag != "node" {
            continue;
        }
        let name = s.attr_str("name").unwrap_or("");
        let full = match s.attr_str("parent") {
            None => String::new(),
            Some(".") => name.to_string(),
            Some(p) => format!("{p}/{name}"),
        };
        if full == path || full.starts_with(&format!("{path}/")) {
            out.push(si);
        }
    }
    out
}

fn connections_of(m: &Model, path: &str) -> Vec<usize> {
    let doc = &m.top.doc;
    let under = |p: &str| p == path || p.starts_with(&format!("{path}/"));
    doc.sections
        .iter()
        .enumerate()
        .filter(|(_, s)| s.tag == "connection" && (s.attr_str("from").is_some_and(under) || s.attr_str("to").is_some_and(under)))
        .map(|(i, _)| i)
        .collect()
}

fn move_edit(m: &Model, node: usize, d: (f64, f64)) -> Result<(Edit, String), String> {
    let n = &m.tree.nodes[node];
    if n.extra {
        return Err(format!("`{}` comes from {}, not from this scene", n.name, n.file.file_name()));
    }
    let Some(si) = n.top_section else {
        return Err(format!("`{}` sits inside the instanced scene {}; move it there", n.path, n.file.file_name()));
    };
    let parent_xf = n.parent.map(|p| m.tree.nodes[p].xf).filter(|_| n.parent.is_some_and(|p| m.tree.nodes[p].is_2d())).unwrap_or(super::scene::Xf::ID);
    let inv = parent_xf.inverse();
    let o = inv.apply((0.0, 0.0));
    let v = inv.apply(d);
    let ld = (v.0 - o.0, v.1 - o.1);
    let sec = &m.top.doc.sections[si];
    if let Some(p) = sec.prop_full("transform") {
        let f: Vec<f64> = p.val.args("Transform2D").map(|a| a.iter().filter_map(|x| x.num()).collect()).unwrap_or_default();
        if f.len() == 6 {
            let t = format!("Transform2D({}, {}, {}, {}, {}, {})", gnum(f[0]), gnum(f[1]), gnum(f[2]), gnum(f[3]), gnum(f[4] + ld.0), gnum(f[5] + ld.1));
            return Ok((Edit { at: p.span.0, end: p.span.1, text: t }, format!("({}, {})", gnum(f[4] + ld.0), gnum(f[5] + ld.1))));
        }
    }
    match sec.prop_full("position") {
        Some(p) => {
            let (x, y) = p.val.vec2().unwrap_or((0.0, 0.0));
            let t = format!("Vector2({}, {})", gnum(x + ld.0), gnum(y + ld.1));
            Ok((Edit { at: p.span.0, end: p.span.1, text: t.clone() }, t))
        }
        None => {
            let (x, y) = n.val("position").and_then(|v| v.vec2()).unwrap_or((0.0, 0.0));
            let t = format!("Vector2({}, {})", gnum(x + ld.0), gnum(y + ld.1));
            Ok((Edit { at: sec.head_end, end: sec.head_end, text: format!("\nposition = {t}") }, t))
        }
    }
}

pub fn export(gl: &GodotLevel, fixed: &str, keep_uid: bool) -> Result<(String, Vec<String>), String> {
    let m = &gl.model;
    let orig = Level::parse(&gl.imported.text);
    let new = Level::parse(fixed);
    if let Some(e) = new.errors().next() {
        return Err(format!("the fixed level has errors: {}", e.message));
    }
    if new.w != orig.w || new.h != orig.h {
        return Err(format!(
            "the fixed level is {}x{} cells but {} imports as {}x{}; export keeps the scene's size, so edit cells without resizing",
            new.w, new.h, gl.units.scene, orig.w, orig.h
        ));
    }
    let src = &m.top.text;
    let mut notes: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut edits: Vec<Edit> = Vec::new();
    let mut ledits: BTreeMap<usize, LayerEdit> = BTreeMap::new();
    let pick_layer = |ch: u8| -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        for (i, l) in m.layers.iter().enumerate() {
            if !l.editable {
                continue;
            }
            let n = l.kinds.iter().filter(|k| **k == Some(ch)).count();
            let score = n * 2 + usize::from(Some(i) == m.primary);
            if n > 0 && best.is_none_or(|b| score > b.1) {
                best = Some((i, score));
            }
        }
        best.map(|b| b.0)
    };
    let mut tile_changes = 0;
    for y in 0..new.h {
        for x in 0..new.w {
            let (a, b) = (terrain(orig.char_at(x, y)), terrain(new.char_at(x, y)));
            if a == b {
                continue;
            }
            let idx = (y * m.w + x) as usize;
            let from_tiles: Vec<(usize, usize)> = m.contrib.get(&(x, y)).cloned().unwrap_or_default();
            if a != b'.' {
                if m.body_terrain.get(idx).copied().unwrap_or(false) && from_tiles.is_empty() {
                    skipped.push(format!("({x},{y}) `{}` is a body's collision shape, not a tile; not removed", a as char));
                    continue;
                }
                if from_tiles.is_empty() || from_tiles.iter().any(|(li, _)| !m.layers[*li].editable) {
                    skipped.push(format!("({x},{y}) `{}`: its tiles are in a layer this scene does not own; not removed", a as char));
                    continue;
                }
            }
            if b == b'.' {
                for (li, ci) in &from_tiles {
                    ledits.entry(*li).or_insert_with(LayerEdit::new).removed.insert(*ci);
                }
                tile_changes += 1;
                continue;
            }
            let target = pick_layer(b);
            let Some(li) = target else {
                skipped.push(format!("({x},{y}) `{}`: no tile layer of this scene has a `{}` tile to copy; not added", b as char, b as char));
                continue;
            };
            let lc = layer_cell(m, li, (x, y));
            for (ol, ci) in &from_tiles {
                if *ol != li {
                    ledits.entry(*ol).or_insert_with(LayerEdit::new).removed.insert(*ci);
                }
            }
            let le = ledits.entry(li).or_insert_with(LayerEdit::new);
            let existing = m.layers[li].cells.iter().position(|c| (c.x, c.y) == lc);
            match existing {
                Some(ci) => {
                    le.removed.remove(&ci);
                    le.replaced.insert(ci, (b, (x, y)));
                }
                None => le.added.push((b, lc, (x, y))),
            }
            tile_changes += 1;
        }
    }
    let mut tile_notes: Vec<String> = Vec::new();
    for (li, le) in &ledits {
        let l = &m.layers[*li];
        let mut occ: HashSet<(i32, i32)> = HashSet::new();
        for (ci, (c, k)) in l.cells.iter().zip(&l.kinds).enumerate() {
            if k.is_some_and(|k| terrain(k) != b'.') && !le.removed.contains(&ci) {
                occ.insert((c.x, c.y));
            }
        }
        for ci in le.replaced.keys() {
            let c = l.cells[*ci];
            occ.insert((c.x, c.y));
        }
        for (_, lc, _) in &le.added {
            occ.insert(*lc);
        }
        let mut cells: Vec<Cell> = Vec::with_capacity(l.cells.len() + le.added.len());
        for (ci, c) in l.cells.iter().enumerate() {
            if le.removed.contains(&ci) {
                tile_notes.push(format!("removed the tile at Godot cell ({},{}) of `{}`", c.x, c.y, l.name));
                continue;
            }
            if let Some((ch, _)) = le.replaced.get(&ci) {
                let want = mask(&occ, c.x, c.y);
                let Some(t) = pick_tile(m, *li, *ch, want) else { continue };
                let alt = pick_alt(m, *li, *ch, want, t);
                let nc = Cell { x: c.x, y: c.y, src: t.0, ax: t.1, ay: t.2, alt };
                tile_notes.push(format!(
                    "replaced the tile at Godot cell ({},{}) of `{}` with source {} atlas ({},{}){}",
                    c.x,
                    c.y,
                    l.name,
                    t.0,
                    t.1,
                    t.2,
                    if alt != 0 { format!(" alternative {alt}") } else { String::new() }
                ));
                cells.push(nc);
                continue;
            }
            cells.push(*c);
        }
        for (ch, lc, _) in &le.added {
            let want = mask(&occ, lc.0, lc.1);
            let Some(t) = pick_tile(m, *li, *ch, want) else { continue };
            let alt = pick_alt(m, *li, *ch, want, t);
            cells.push(Cell { x: lc.0, y: lc.1, src: t.0, ax: t.1, ay: t.2, alt });
            tile_notes.push(format!(
                "added a `{}` tile at Godot cell ({},{}) of `{}`: source {} atlas ({},{}){}, the tile most used with the same neighbours",
                *ch as char,
                lc.0,
                lc.1,
                l.name,
                t.0,
                t.1,
                t.2,
                if alt != 0 { format!(" alternative {alt}") } else { String::new() }
            ));
        }
        let node = &m.tree.nodes[l.node];
        let Some(si) = node.top_section else {
            skipped.push(format!("`{}` is not saved in this scene; its tiles were not changed", l.name));
            continue;
        };
        let sec = &m.top.doc.sections[si];
        let Some(p) = sec.prop_full(&l.key) else {
            skipped.push(format!("`{}` has no `{}` in this scene; its tiles were not changed", l.name, l.key));
            continue;
        };
        let text = match l.enc {
            Enc::Int32 => encode_tilemap(&cells),
            e => encode_layer_data(&cells, e, l.ver),
        };
        edits.push(Edit { at: p.span.0, end: p.span.1, text });
    }
    notes.extend(tile_notes);

    let mut moved = 0;
    let mut removed_nodes = 0;
    let mut added_nodes = 0;
    let mut inserts: Vec<String> = Vec::new();
    let mut used_names: HashSet<String> = m.tree.nodes.iter().map(|n| n.path.clone()).collect();
    for ch in [b'@', b'G', b'o', b'k', b'D', b'E'] {
        let pos = |l: &Level| -> Vec<(i32, i32)> {
            let mut v = Vec::new();
            for y in 0..l.h {
                for x in 0..l.w {
                    if object(l.char_at(x, y)) == Some(ch) {
                        v.push((x, y));
                    }
                }
            }
            v
        };
        let (o, n) = (pos(&orig), pos(&new));
        let removed: Vec<(i32, i32)> = o.iter().filter(|p| !n.contains(p)).copied().collect();
        let added: Vec<(i32, i32)> = n.iter().filter(|p| !o.contains(p)).copied().collect();
        let mut pairs: Vec<(i64, usize, usize)> = Vec::new();
        for (ri, r) in removed.iter().enumerate() {
            for (ai, a) in added.iter().enumerate() {
                let d = ((r.0 - a.0) as i64).pow(2) + ((r.1 - a.1) as i64).pow(2);
                pairs.push((d, ri, ai));
            }
        }
        pairs.sort();
        let mut rused = vec![false; removed.len()];
        let mut aused = vec![false; added.len()];
        let what = match ch {
            b'@' => "player",
            b'G' => "goal",
            b'o' => "coin",
            b'k' => "key",
            b'D' => "door",
            _ => "enemy",
        };
        for (_, ri, ai) in pairs {
            if rused[ri] || aused[ai] {
                continue;
            }
            rused[ri] = true;
            aused[ai] = true;
            let (r, a) = (removed[ri], added[ai]);
            let Some(obj) = m.objects.iter().find(|ob| ob.cell == r && ob.ch == ch) else {
                skipped.push(format!("the {what} at ({},{}) is not a node of this scene; not moved", r.0, r.1));
                continue;
            };
            if obj.nodes.is_empty() {
                skipped.push(format!("the {what} at ({},{}) was set with --goal on a cell, not a node; not moved", r.0, r.1));
                continue;
            }
            let d = ((a.0 - r.0) as f64 * m.cell.0, (a.1 - r.1) as f64 * m.cell.1);
            for &nd in &obj.nodes {
                match move_edit(m, nd, d) {
                    Ok((e, t)) => {
                        notes.push(format!("moved {what} `{}` from ({},{}) to ({},{}): position = {t}", m.tree.nodes[nd].path, r.0, r.1, a.0, a.1));
                        edits.push(e);
                        moved += 1;
                    }
                    Err(e) => skipped.push(format!("{what} at ({},{}): {e}; not moved", r.0, r.1)),
                }
            }
        }
        for (ri, r) in removed.iter().enumerate() {
            if rused[ri] {
                continue;
            }
            let Some(obj) = m.objects.iter().find(|ob| ob.cell == *r && ob.ch == ch) else { continue };
            for &nd in &obj.nodes {
                let nn = &m.tree.nodes[nd];
                if nn.extra || nn.depth > 0 || nn.top_section.is_none() {
                    skipped.push(format!("{what} `{}` is not saved in this scene; not removed", nn.path));
                    continue;
                }
                for si in subtree_sections(m, &nn.path).into_iter().chain(connections_of(m, &nn.path)) {
                    let s = &m.top.doc.sections[si];
                    edits.push(Edit { at: s.start, end: s.end, text: String::new() });
                }
                notes.push(format!("removed {what} `{}` at ({},{})", nn.path, r.0, r.1));
                removed_nodes += 1;
            }
        }
        for (ai, a) in added.iter().enumerate() {
            if aused[ai] {
                continue;
            }
            let tpl = m
                .objects
                .iter()
                .filter(|ob| ob.ch == ch || (ch == b'G' && ob.ch == b'o'))
                .flat_map(|ob| ob.nodes.iter().map(move |&nd| (ob.cell, nd)))
                .find(|(_, nd)| {
                    let n = &m.tree.nodes[*nd];
                    !n.extra && n.depth == 0 && n.top_section.is_some()
                });
            let Some((tcell, tn)) = tpl else {
                skipped.push(format!("new {what} at ({},{}): the scene has no {what} node to copy; not added", a.0, a.1));
                continue;
            };
            let t = &m.tree.nodes[tn];
            let secs = subtree_sections(m, &t.path);
            let base = t.name.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
            let parent_path = t.path.rsplit_once('/').map(|p| p.0.to_string()).unwrap_or_default();
            let mut k = 2;
            let name = loop {
                let cand = format!("{base}{k}");
                let full = if parent_path.is_empty() { cand.clone() } else { format!("{parent_path}/{cand}") };
                if !used_names.contains(&full) {
                    used_names.insert(full);
                    break cand;
                }
                k += 1;
            };
            let new_path = if parent_path.is_empty() { name.clone() } else { format!("{parent_path}/{name}") };
            let d = ((a.0 - tcell.0) as f64 * m.cell.0, (a.1 - tcell.1) as f64 * m.cell.1);
            let (pe, ptxt) = match move_edit(m, tn, d) {
                Ok(v) => v,
                Err(e) => {
                    skipped.push(format!("new {what} at ({},{}): {e}; not added", a.0, a.1));
                    continue;
                }
            };
            let mut block = String::new();
            for (k, si) in secs.iter().enumerate() {
                let s = &m.top.doc.sections[*si];
                let mut body = if k == 0 && pe.at >= s.start && pe.end <= s.end {
                    let head = &src[s.start..s.head_end];
                    let nh = head.replacen(&format!("name=\"{}\"", t.name), &format!("name=\"{name}\""), 1);
                    format!("{nh}{}{}{}", &src[s.head_end..pe.at], pe.text, &src[pe.end..s.end])
                } else {
                    src[s.start..s.end].replacen(&format!("parent=\"{}", t.path), &format!("parent=\"{new_path}"), 1)
                };
                body = body.trim_end().to_string();
                block.push_str(&body);
                block.push_str("\n\n");
            }
            inserts.push(block);
            notes.push(format!("added {what} `{new_path}` at ({},{}), a copy of `{}` with position = {ptxt}", a.0, a.1, t.path));
            added_nodes += 1;
        }
    }
    if orig.entity_lines.len() != new.entity_lines.len() || orig.entity_lines.iter().zip(&new.entity_lines).any(|(a, b)| a.from != b.from || a.to != b.to || a.width != b.width) {
        skipped.push("moving platform and enemy paths changed; export does not write animations or paths back".into());
    }
    let jn = m.jump_name.clone();
    if (new.params.jump - orig.params.jump).abs() > 1e-9 {
        let rise = (new.params.jump + 0.25) * gl.units.cell.1;
        let v = gl.units.velocity_for(rise);
        let sign = gl.units.jump.as_ref().map(|j| if j.1 < 0.0 { -1.0 } else { 1.0 }).unwrap_or(-1.0);
        skipped.push(format!(
            "`jump: {}` is a player setting, not part of the scene: set {} = {} in {} to rise {} px",
            fmt_num(new.params.jump),
            jn.unwrap_or_else(|| "JUMP_VELOCITY".into()),
            fmt_num(v * sign),
            gl.units.script.clone().unwrap_or_else(|| "the player script".into()),
            fmt_num((rise * 10.0).round() / 10.0)
        ));
    }
    if (new.params.speed - orig.params.speed).abs() > 1e-9 {
        skipped.push(format!(
            "`speed: {}` is a player setting, not part of the scene: set {} = {} in {}",
            fmt_num(new.params.speed),
            gl.units.speed.as_ref().map(|s| s.0.clone()).unwrap_or_else(|| "SPEED".into()),
            fmt_num((new.params.speed * gl.units.cell.0).round()),
            gl.units.script.clone().unwrap_or_else(|| "the player script".into())
        ));
    }
    if !inserts.is_empty() {
        let last_node_end = m.top.doc.sections.iter().filter(|s| s.tag == "node").map(|s| s.end).max().unwrap_or(src.len());
        let mut text = String::new();
        if last_node_end == src.len() {
            if !src.ends_with("\n\n") {
                text.push('\n');
            }
            let joined = inserts.join("");
            text.push_str(joined.trim_end());
            text.push('\n');
        } else {
            text.push_str(&inserts.join(""));
        }
        edits.push(Edit { at: last_node_end, end: last_node_end, text });
    }
    if !keep_uid {
        if let Some(h) = m.top.doc.head() {
            let head = &src[h.start..h.head_end];
            if let Some(p) = head.find(" uid=\"") {
                let q = head[p + 6..].find('"').map(|q| p + 6 + q + 1).unwrap_or(p);
                edits.push(Edit { at: h.start + p, end: h.start + q, text: String::new() });
                notes.push("dropped the scene's uid from the header so the copy does not clash with the original; Godot gives it a new one".into());
            }
        }
    }
    edits.sort_by_key(|e| (e.at, e.end));
    let mut out = String::with_capacity(src.len() + 1024);
    let mut pos = 0;
    for e in &edits {
        if e.at < pos {
            continue;
        }
        out.push_str(&src[pos..e.at]);
        out.push_str(&e.text);
        pos = e.end;
    }
    out.push_str(&src[pos..]);
    let mut head = vec![format!(
        "{} tile cell{} changed, {} node{} moved, {} removed, {} added",
        tile_changes,
        if tile_changes == 1 { "" } else { "s" },
        moved,
        if moved == 1 { "" } else { "s" },
        removed_nodes,
        added_nodes
    )];
    head.extend(notes);
    for s in skipped {
        head.push(format!("not written: {s}"));
    }
    Ok((out, head))
}
