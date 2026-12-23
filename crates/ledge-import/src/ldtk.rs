use crate::grid::{path_line, settings, span, Canvas, Line};
use crate::names::{decorative, explicit, guess};
use crate::Imported;
use ledge_core::level::{fmt_num, is_map_char};
use serde_json::Value;
use std::collections::HashMap;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn n(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn a<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn pair(v: Option<&Value>) -> Option<(f64, f64)> {
    let arr = v?.as_array()?;
    Some((arr.first()?.as_f64()?, arr.get(1)?.as_f64()?))
}

fn val_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn by_uid(list: &[Value]) -> HashMap<i64, &Value> {
    list.iter().filter_map(|d| Some((d.get("uid")?.as_i64()?, d))).collect()
}

fn root(json: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("not valid JSON: {e}"))?;
    if !v.is_object() || v.get("defs").is_none() || (v.get("levels").is_none() && v.get("worlds").is_none()) {
        return Err("not an LDtk project: expected `defs` and `levels`".into());
    }
    Ok(v)
}

fn levels(v: &Value) -> Vec<&Value> {
    let mut out: Vec<&Value> = a(v, "levels").iter().collect();
    for w in a(v, "worlds") {
        out.extend(a(w, "levels").iter());
    }
    out
}

fn level_names(ls: &[&Value]) -> Vec<String> {
    ls.iter()
        .enumerate()
        .map(|(i, l)| s(l, "identifier").map(String::from).unwrap_or_else(|| format!("level{i}")))
        .collect()
}

pub(crate) fn list(json: &str) -> Result<Vec<String>, String> {
    let v = root(json)?;
    Ok(level_names(&levels(&v)))
}

fn pick(names: &[String], sel: Option<&str>) -> Result<usize, String> {
    if names.is_empty() {
        return Err("the LDtk project has no levels".into());
    }
    let Some(t) = sel.map(str::trim) else {
        return Ok(0);
    };
    if let Some(i) = names.iter().position(|n| n == t) {
        return Ok(i);
    }
    if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(t)) {
        return Ok(i);
    }
    if let Ok(i) = t.parse::<usize>() {
        if i < names.len() {
            return Ok(i);
        }
    }
    let shown: Vec<String> = names.iter().take(20).enumerate().map(|(i, n)| format!("{i}: {n}")).collect();
    let more = if names.len() > 20 {
        format!(" and {} more", names.len() - 20)
    } else {
        String::new()
    };
    Err(format!(
        "level `{t}` not found; the project has {} level{}: {}{more}",
        names.len(),
        if names.len() == 1 { "" } else { "s" },
        shown.join(", ")
    ))
}

struct Lay<'a> {
    id: &'a str,
    gs: f64,
    ox: f64,
    oy: f64,
    cw: usize,
    t: f64,
}

impl Lay<'_> {
    fn aligned(&self) -> bool {
        self.gs == self.t && self.ox % self.t == 0.0 && self.oy % self.t == 0.0
    }

    fn cell(&self, cx: f64, cy: f64) -> (i32, i32) {
        if self.aligned() {
            ((cx + self.ox / self.t) as i32, (cy + self.oy / self.t) as i32)
        } else {
            (
                ((cx * self.gs + self.gs / 2.0 + self.ox) / self.t).floor() as i32,
                ((cy * self.gs + self.gs / 2.0 + self.oy) / self.t).floor() as i32,
            )
        }
    }

    fn rect(&self, c: &mut Canvas, x: f64, y: f64, w: f64, h: f64, ch: u8) {
        c.fill(span(x, x + w, self.t), span(y, y + h, self.t), ch);
    }
}

pub(crate) fn import(json: &str, sel: Option<&str>, loader: &dyn Fn(&str) -> Option<String>) -> Result<Imported, String> {
    let root = root(json)?;
    let ls = levels(&root);
    let names = level_names(&ls);
    let idx = pick(&names, sel)?;
    let ident = names[idx].clone();
    let mut lv: &Value = ls[idx];
    let ext: Value;
    if lv.get("layerInstances").is_none_or(Value::is_null) {
        let Some(p) = s(lv, "externalRelPath") else {
            return Err(format!("level `{ident}` has no layer data"));
        };
        let text = loader(p).ok_or_else(|| {
            format!("level `{ident}` is saved in a separate file `{p}` that could not be read; import the .ldtk file by its path so the files next to it can be loaded")
        })?;
        ext = serde_json::from_str(&text).map_err(|e| format!("{p}: not valid JSON: {e}"))?;
        lv = &ext;
    }
    let defs = root.get("defs").unwrap_or(&Value::Null);
    let layer_defs = by_uid(a(defs, "layers"));
    let tilesets = by_uid(a(defs, "tilesets"));
    let entity_defs = by_uid(a(defs, "entities"));
    let lis = a(lv, "layerInstances");
    let gs_of = |li: &Value| n(li, "__gridSize").filter(|g| *g >= 1.0);
    let filled = |li: &Value| a(li, "intGridCsv").iter().any(|c| c.as_i64().unwrap_or(0) != 0);
    let mut t = lis
        .iter()
        .filter(|li| s(li, "__type") == Some("IntGrid") && filled(li))
        .filter_map(gs_of)
        .fold(0.0, f64::max);
    if t <= 0.0 {
        t = lis
            .iter()
            .find_map(gs_of)
            .or_else(|| n(&root, "defaultGridSize"))
            .filter(|g| *g >= 1.0)
            .unwrap_or(16.0);
    }
    let (w, h) = match (n(lv, "pxWid"), n(lv, "pxHei")) {
        (Some(pw), Some(ph)) => ((pw / t).ceil(), (ph / t).ceil()),
        _ => lis.iter().fold((0.0, 0.0), |acc, li| {
            let g = gs_of(li).unwrap_or(t);
            (
                f64::max(acc.0, (n(li, "__cWid").unwrap_or(0.0) * g / t).ceil()),
                f64::max(acc.1, (n(li, "__cHei").unwrap_or(0.0) * g / t).ceil()),
            )
        }),
    };
    let (w, h) = (w.min(1e6) as i32, h.min(1e6) as i32);
    let mut c = Canvas::new(w, h)?;
    let others = if names.len() > 1 {
        let rest: Vec<&str> = names.iter().enumerate().filter(|(i, _)| *i != idx).take(10).map(|(_, n)| n.as_str()).collect();
        format!("; other levels: {}{}", rest.join(", "), if names.len() > 11 { ", ..." } else { "" })
    } else {
        String::new()
    };
    let front = vec![format!(
        "LDtk {}: level `{ident}` (index {idx} of {}{others}), {} px grid, {w}x{h} tiles",
        s(&root, "jsonVersion").map(|v| format!("project {v}")).unwrap_or_else(|| "project".into()),
        names.len(),
        fmt_num(t)
    )];
    let mut unknown: Vec<(String, Vec<(i32, i32)>)> = Vec::new();
    for li in lis.iter().rev() {
        let id = s(li, "__identifier").unwrap_or("?");
        let ty = s(li, "__type").unwrap_or("");
        let gs = gs_of(li).unwrap_or(t);
        let lay = Lay {
            id,
            gs,
            ox: n(li, "__pxTotalOffsetX").unwrap_or(0.0),
            oy: n(li, "__pxTotalOffsetY").unwrap_or(0.0),
            cw: n(li, "__cWid").unwrap_or(1.0).max(1.0) as usize,
            t,
        };
        let def = li.get("layerDefUid").and_then(Value::as_i64).and_then(|u| layer_defs.get(&u)).copied();
        let ts = li
            .get("overrideTilesetUid")
            .and_then(Value::as_i64)
            .or_else(|| li.get("__tilesetDefUid").and_then(Value::as_i64))
            .and_then(|u| tilesets.get(&u))
            .copied();
        let decor = decorative(id);
        if gs != t && ty != "AutoLayer" {
            c.note(format!(
                "layer `{id}` uses a {} px grid; its cells were mapped onto the {} px grid",
                fmt_num(gs),
                fmt_num(t)
            ));
        }
        match ty {
            "Entities" => entities(&mut c, li, &lay, &entity_defs),
            "IntGrid" | "Tiles" | "AutoLayer" if decor.is_some() => {
                let kind = if ty == "AutoLayer" {
                    "AutoLayer"
                } else if ty == "IntGrid" {
                    "IntGrid layer"
                } else {
                    "Tiles layer"
                };
                c.note(format!("{kind} `{id}` ignored: decorative name (`{}`)", decor.unwrap_or_default()));
            }
            "IntGrid" => {
                intgrid(&mut c, li, &lay, def);
                if !a(li, "autoLayerTiles").is_empty() {
                    c.note(format!(
                        "IntGrid layer `{id}`: its auto-tiles are drawn from the grid values, so only the values were used"
                    ));
                }
            }
            "Tiles" => tiles(&mut c, a(li, "gridTiles"), &lay, ts, "Tiles layer", &mut unknown),
            "AutoLayer" => {
                let src = def.and_then(|d| d.get("autoSourceLayerDefUid")).and_then(Value::as_i64);
                match src {
                    Some(u) => {
                        let from = layer_defs.get(&u).and_then(|d| s(d, "identifier")).unwrap_or("?");
                        c.note(format!(
                            "AutoLayer `{id}` skipped: it is drawn from IntGrid layer `{from}`, which is imported directly"
                        ));
                    }
                    None => tiles(&mut c, a(li, "autoLayerTiles"), &lay, ts, "AutoLayer", &mut unknown),
                }
            }
            other => c.note(format!("layer `{id}` of type `{other}` ignored")),
        }
    }
    c.guess_solid(unknown);
    let fields = a(lv, "fieldInstances");
    let get = |k: &str| -> Option<String> {
        fields
            .iter()
            .find(|f| s(f, "__identifier").is_some_and(|i| i.eq_ignore_ascii_case(k)))
            .and_then(|f| f.get("__value"))
            .and_then(val_str)
    };
    let mode = settings(&mut c, &get, "level field");
    c.finish(Some(ident), mode, front)
}

fn intgrid_value(def: Option<&Value>, layer: &str, v: i64) -> (u8, String) {
    let vd = def.and_then(|d| a(d, "intGridValues").iter().find(|x| x.get("value").and_then(Value::as_i64) == Some(v)));
    let ident = vd.and_then(|x| s(x, "identifier")).unwrap_or("");
    if ident.len() == 1 && ident != "." && is_map_char(ident.as_bytes()[0]) {
        return (ident.as_bytes()[0], format!("`{ident}` (the identifier is a map character)"));
    }
    if let Some((ch, w)) = guess(ident) {
        return (ch, format!("`{ident}` (word `{w}`)"));
    }
    let label = if ident.is_empty() {
        "(no identifier)".to_string()
    } else {
        format!("`{ident}`")
    };
    let group = vd
        .and_then(|x| x.get("groupUid"))
        .and_then(Value::as_i64)
        .and_then(|g| def.and_then(|d| a(d, "intGridValuesGroups").iter().find(|x| x.get("uid").and_then(Value::as_i64) == Some(g))))
        .and_then(|x| s(x, "identifier"));
    if let Some(gname) = group {
        if let Some((ch, w)) = guess(gname) {
            return (ch, format!("{label} (group `{gname}`, word `{w}`)"));
        }
    }
    if let Some((ch, w)) = guess(layer) {
        return (ch, format!("{label} (layer name, word `{w}`)"));
    }
    (b'#', format!("{label} (no known meaning; non-empty IntGrid cells are solid)"))
}

fn intgrid(c: &mut Canvas, li: &Value, l: &Lay, def: Option<&Value>) {
    let mut kinds: Vec<(i64, u8, String, usize)> = Vec::new();
    for (k, v) in a(li, "intGridCsv").iter().enumerate() {
        let v = v.as_i64().unwrap_or(0);
        if v == 0 {
            continue;
        }
        let pos = match kinds.iter().position(|e| e.0 == v) {
            Some(p) => p,
            None => {
                let (ch, why) = intgrid_value(def, l.id, v);
                kinds.push((v, ch, why, 0));
                kinds.len() - 1
            }
        };
        kinds[pos].3 += 1;
        let ch = kinds[pos].1;
        let (cx, cy) = ((k % l.cw) as f64, (k / l.cw) as f64);
        if l.aligned() {
            let (x, y) = l.cell(cx, cy);
            c.put(x, y, ch);
        } else {
            l.rect(c, cx * l.gs + l.ox, cy * l.gs + l.oy, l.gs, l.gs, ch);
        }
    }
    if kinds.is_empty() {
        c.note(format!("IntGrid layer `{}` is empty", l.id));
    }
    for (v, ch, why, cnt) in kinds {
        c.count(format!("IntGrid layer `{}`: value {v} {why} -> `{}`: {{n}} tile{{s}}", l.id, ch as char), cnt);
    }
}

fn tile_meaning(ts: Option<&Value>, tid: i64) -> Option<(u8, String)> {
    let ts = ts?;
    for cd in a(ts, "customData") {
        if cd.get("tileId").and_then(Value::as_i64) != Some(tid) {
            continue;
        }
        let data = s(cd, "data").unwrap_or("");
        let t = data.trim();
        if t.len() == 1 && is_map_char(t.as_bytes()[0]) {
            if let Ok(r) = explicit(t, "tile custom data") {
                return Some(r);
            }
        }
        for line in data.lines() {
            let l = line.trim();
            if let Some(v) = l.get(..5).filter(|k| k.eq_ignore_ascii_case("ledge")).and_then(|_| l.get(5..)) {
                let v = v.trim_start().trim_start_matches([':', '=']).trim();
                if let Ok(r) = explicit(v, "tile custom data") {
                    return Some(r);
                }
            }
        }
    }
    for et in a(ts, "enumTags") {
        if a(et, "tileIds").iter().any(|x| x.as_i64() == Some(tid)) {
            if let Some(id) = s(et, "enumValueId") {
                if let Some((ch, w)) = guess(id) {
                    return Some((ch, format!("tiles tagged `{id}` (word `{w}`)")));
                }
            }
        }
    }
    None
}

fn tiles(c: &mut Canvas, list: &[Value], l: &Lay, ts: Option<&Value>, kind: &str, unknown: &mut Vec<(String, Vec<(i32, i32)>)>) {
    if list.is_empty() {
        return;
    }
    let lname = guess(l.id);
    let mut cache: HashMap<i64, Option<usize>> = HashMap::new();
    let mut kinds: Vec<(u8, String, usize, bool)> = Vec::new();
    let mut cells: Vec<(f64, f64, usize)> = Vec::new();
    let mut unk = Vec::new();
    for tile in list {
        let tid = tile.get("t").and_then(Value::as_i64).unwrap_or(-1);
        let (px, py) = pair(tile.get("px")).unwrap_or((0.0, 0.0));
        let k = *cache.entry(tid).or_insert_with(|| {
            let m = tile_meaning(ts, tid)
                .map(|(ch, why)| (ch, why, false))
                .or_else(|| lname.as_ref().map(|(ch, w)| (*ch, format!("tiles (layer name, word `{w}`)"), true)));
            m.map(|(ch, why, named)| match kinds.iter().position(|e| e.0 == ch && e.1 == why) {
                Some(p) => p,
                None => {
                    kinds.push((ch, why, 0, named));
                    kinds.len() - 1
                }
            })
        });
        let (x, y) = (px + l.ox, py + l.oy);
        match k {
            Some(i) => {
                kinds[i].2 += 1;
                cells.push((x, y, i));
            }
            None => unk.push((((x + l.gs / 2.0) / l.t).floor() as i32, ((y + l.gs / 2.0) / l.t).floor() as i32)),
        }
    }
    let by_name: usize = kinds.iter().filter(|k| k.3 && k.0 == b'#').map(|k| k.2).sum();
    let floor = by_name > 0 && c.covers_most(by_name);
    for (x, y, i) in cells {
        let k = &kinds[i];
        if k.0 != b'.' && !(floor && k.3 && k.0 == b'#') {
            l.rect(c, x, y, l.gs, l.gs, k.0);
        }
    }
    for (ch, why, cnt, named) in kinds {
        if ch == b'.' {
            c.count(format!("{kind} `{}`: {why}: {{n}} tile{{s}} left empty", l.id), cnt);
        } else if floor && named && ch == b'#' {
            c.note(format!(
                "{kind} `{}`: {why} would be `#`, but its {cnt} tiles cover nearly the whole map, so the layer reads as floor and was left empty",
                l.id
            ));
        } else {
            c.count(format!("{kind} `{}`: {why} -> `{}`: {{n}} tile{{s}}", l.id, ch as char), cnt);
        }
    }
    if !unk.is_empty() {
        c.note(format!(
            "{kind} `{}`: {} tiles ignored: no tileset enum tag or custom data says what they are, and the layer name says nothing",
            l.id,
            unk.len()
        ));
        unknown.push((format!("{kind} `{}`", l.id), unk));
    }
}

fn entity_meaning(c: &mut Canvas, e: &Value, id: &str, fields: &[Value], edefs: &HashMap<i64, &Value>) -> Option<(u8, String)> {
    if let Some(f) = fields.iter().find(|f| s(f, "__identifier").is_some_and(|i| i.eq_ignore_ascii_case("ledge"))) {
        if let Some(v) = f.get("__value").and_then(val_str) {
            match explicit(&v, "field") {
                Ok(r) => return Some(r),
                Err(m) => c.count(format!("entity `{id}`: {m}: x{{n}}"), 1),
            }
        }
    }
    if let Some((ch, w)) = guess(id) {
        return Some((ch, format!("name, word `{w}`")));
    }
    let mut tags: Vec<&str> = a(e, "__tags").iter().filter_map(Value::as_str).collect();
    if tags.is_empty() {
        if let Some(d) = e.get("defUid").and_then(Value::as_i64).and_then(|u| edefs.get(&u)) {
            tags = a(d, "tags").iter().filter_map(Value::as_str).collect();
        }
    }
    for tg in tags {
        if let Some((ch, w)) = guess(tg) {
            return Some((ch, format!("tag `{tg}`, word `{w}`")));
        }
    }
    None
}

fn patrol(fields: &[Value]) -> Option<(String, Vec<(f64, f64)>)> {
    let pt = |v: &Value| Some((n(v, "cx")?, n(v, "cy")?));
    for f in fields {
        let ty = s(f, "__type").unwrap_or("");
        let name = s(f, "__identifier").unwrap_or("?").to_string();
        let val = f.get("__value").unwrap_or(&Value::Null);
        let pts: Vec<(f64, f64)> = match ty {
            "Point" => pt(val).into_iter().collect(),
            "Array<Point>" => val.as_array().map(|arr| arr.iter().filter_map(pt).collect()).unwrap_or_default(),
            _ => continue,
        };
        if !pts.is_empty() {
            return Some((name, pts));
        }
    }
    None
}

fn entities(c: &mut Canvas, li: &Value, l: &Lay, edefs: &HashMap<i64, &Value>) {
    let t = l.t;
    for e in a(li, "entityInstances") {
        let id = s(e, "__identifier").unwrap_or("?");
        let fields = a(e, "fieldInstances");
        let Some((ch, why)) = entity_meaning(c, e, id, fields, edefs) else {
            c.count(format!("entity `{id}` ignored: no `ledge` field and its name says nothing: x{{n}}"), 1);
            continue;
        };
        if ch == b'.' {
            c.count(format!("entity `{id}` left out ({why}): x{{n}}"), 1);
            continue;
        }
        if ch == b'D' {
            let open = fields.iter().any(|f| {
                s(f, "__identifier").is_some_and(|i| matches!(i.to_ascii_lowercase().as_str(), "locked" | "is_locked" | "islocked"))
                    && f.get("__value") == Some(&Value::Bool(false))
            });
            if open {
                c.count(
                    format!("entity `{id}` with `locked` = false skipped: an open door is not a Ledge door: x{{n}}"),
                    1,
                );
                continue;
            }
        }
        let ew = n(e, "width").filter(|v| *v > 0.0).unwrap_or(l.gs);
        let eh = n(e, "height").filter(|v| *v > 0.0).unwrap_or(l.gs);
        let piv = pair(e.get("__pivot")).unwrap_or((0.0, 0.0));
        let grid = pair(e.get("__grid"));
        let (px, py) = pair(e.get("px")).or_else(|| grid.map(|g| (g.0 * l.gs, g.1 * l.gs))).unwrap_or((0.0, 0.0));
        let left = px - piv.0 * ew + l.ox;
        let top = py - piv.1 * eh + l.oy;
        let cell = match grid {
            Some((gx, gy)) if l.aligned() => l.cell(gx, gy),
            _ => (((left + ew / 2.0) / t).floor() as i32, ((top + eh / 2.0) / t).floor() as i32),
        };
        let how = match ch {
            b'#' | b'=' | b'H' | b'^' | b'~' | b'|' => {
                l.rect(c, left, top, ew, eh, ch);
                ", fills its box".to_string()
            }
            b'E' | b'M' => {
                let width = if ch == b'M' { ((ew / t).round() as i32).clamp(1, 32) } else { 1 };
                let x0 = if ch == b'M' { span(left, left + ew, t).0 } else { cell.0 };
                let start = (x0, cell.1);
                let grid_place = |c: &mut Canvas| {
                    for i in 0..width {
                        c.put(x0.saturating_add(i), cell.1, ch);
                    }
                };
                match patrol(fields) {
                    Some((fname, raw)) => {
                        let pts: Vec<(i32, i32)> = raw
                            .iter()
                            .map(|p| l.cell(p.0, p.1))
                            .map(|p| (p.0.saturating_sub(cell.0.saturating_sub(x0)), p.1))
                            .collect();
                        match path_line(start, &pts) {
                            Ok((from, to, moved)) => {
                                c.lines.push(Line {
                                    enemy: ch == b'E',
                                    from,
                                    to,
                                    width,
                                    speed: None,
                                });
                                format!(", moves along its `{fname}` field{}", if moved { " (starting at one end)" } else { "" })
                            }
                            Err(m) => {
                                grid_place(c);
                                c.note(format!(
                                    "entity `{id}` at {},{}: field `{fname}` not used as a path ({m}); placed as `{}` on the grid",
                                    cell.0, cell.1, ch as char
                                ));
                                String::new()
                            }
                        }
                    }
                    None => {
                        grid_place(c);
                        String::new()
                    }
                }
            }
            _ => {
                c.put(cell.0, cell.1, ch);
                String::new()
            }
        };
        c.count(format!("entity `{id}` -> `{}` ({why}){how}: x{{n}}", ch as char), 1);
    }
}
