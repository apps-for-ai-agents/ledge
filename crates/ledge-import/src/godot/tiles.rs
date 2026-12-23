use super::scene::{coverage, Ctx, Res};
use super::text::{Section, V};
use crate::codec::base64;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub(crate) struct TileData {
    pub polys: Vec<(usize, Vec<(f64, f64)>, bool)>,
    pub custom: Vec<(usize, V)>,
}

#[derive(Clone, Debug)]
pub(crate) enum Source {
    Atlas { name: String, tiles: HashMap<(i32, i32, i32), TileData> },
    Scenes { scenes: HashMap<i32, PathBuf> },
}

#[derive(Clone, Debug)]
pub(crate) struct TileSet {
    pub label: String,
    pub size: (f64, f64),
    pub shape: i64,
    pub phys: Vec<u32>,
    pub custom: Vec<String>,
    pub sources: HashMap<i32, Source>,
}

fn atlas_key(k: &str) -> Option<(i32, i32, i32, &str)> {
    let (xy, rest) = k.split_once('/')?;
    let (x, y) = xy.split_once(':')?;
    let x: i32 = x.parse().ok()?;
    let y: i32 = y.parse().ok()?;
    let (alt, tail) = match rest.split_once('/') {
        Some((a, t)) => (a, t),
        None => (rest, ""),
    };
    let alt: i32 = alt.parse().ok()?;
    Some((x, y, alt, tail))
}

fn source_of(ctx: &Ctx, file: &Rc<Res>, sec: &Section) -> Option<Source> {
    let ty = sec.attr_str("type").unwrap_or("");
    if ty == "TileSetScenesCollectionSource" {
        let mut scenes = HashMap::new();
        for p in &sec.props {
            if let Some(rest) = p.key.strip_prefix("scenes/") {
                if let Some((id, "scene")) = rest.split_once('/') {
                    if let (Ok(id), Some((true, rid))) = (id.parse::<i32>(), p.val.res()) {
                        if let Some(path) = file.ext_path(rid) {
                            scenes.insert(id, ctx.resolve(&file.path, &path));
                        }
                    }
                }
            }
        }
        return Some(Source::Scenes { scenes });
    }
    let mut name = sec.prop("resource_name").and_then(|v| v.str()).unwrap_or("").to_string();
    if name.is_empty() {
        if let Some((true, id)) = sec.prop("texture").and_then(|v| v.res()) {
            if let Some(p) = file.ext_path(id) {
                name = std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            }
        }
    }
    let mut tiles: HashMap<(i32, i32, i32), TileData> = HashMap::new();
    for p in &sec.props {
        let Some((x, y, alt, tail)) = atlas_key(&p.key) else { continue };
        let td = tiles.entry((x, y, alt)).or_default();
        if tail.is_empty() {
            continue;
        }
        let parts: Vec<&str> = tail.split('/').collect();
        if parts.len() >= 3 && parts[0].starts_with("physics_layer_") && parts[1].starts_with("polygon_") {
            let layer: usize = parts[0]["physics_layer_".len()..].parse().unwrap_or(0);
            let pi: usize = parts[1]["polygon_".len()..].parse().unwrap_or(0);
            let slot = layer * 64 + pi;
            let pos = td.polys.iter().position(|q| q.0 == slot);
            let i = match pos {
                Some(i) => i,
                None => {
                    td.polys.push((slot, Vec::new(), false));
                    td.polys.len() - 1
                }
            };
            match parts[2] {
                "points" => td.polys[i].1 = p.val.points(),
                "one_way" => td.polys[i].2 = p.val.truthy(),
                _ => {}
            }
        } else if parts.len() == 1 && parts[0].starts_with("custom_data_") {
            if let Ok(ci) = parts[0]["custom_data_".len()..].parse::<usize>() {
                td.custom.push((ci, p.val.clone()));
            }
        }
    }
    Some(Source::Atlas { name, tiles })
}

pub(crate) fn load(ctx: &Ctx, file: &Rc<Res>, v: &V) -> Option<TileSet> {
    let (r, idx) = ctx.load_ref(file, v)?;
    let sec = ctx.resource_section(&r, idx)?;
    let label = match idx {
        Some(_) => format!("{} (embedded)", sec.attr_str("id").unwrap_or("TileSet")),
        None => ctx.res_path(&r.path),
    };
    let size = sec.prop("tile_size").and_then(|v| v.vec2()).unwrap_or((16.0, 16.0));
    let shape = sec.prop("tile_shape").and_then(|v| v.int()).unwrap_or(0);
    let mut phys = Vec::new();
    let mut custom = Vec::new();
    let mut sources = HashMap::new();
    for p in &sec.props {
        if let Some(rest) = p.key.strip_prefix("physics_layer_") {
            if let Some((n, "collision_layer")) = rest.split_once('/') {
                if let Ok(n) = n.parse::<usize>() {
                    if phys.len() <= n {
                        phys.resize(n + 1, 1);
                    }
                    phys[n] = p.val.int().unwrap_or(1) as u32;
                }
            }
        } else if let Some(rest) = p.key.strip_prefix("custom_data_layer_") {
            if let Some((n, "name")) = rest.split_once('/') {
                if let Ok(n) = n.parse::<usize>() {
                    if custom.len() <= n {
                        custom.resize(n + 1, String::new());
                    }
                    custom[n] = p.val.str().unwrap_or("").to_string();
                }
            }
        } else if let Some(id) = p.key.strip_prefix("sources/") {
            if let Ok(id) = id.parse::<i32>() {
                if let Some((sr, sidx)) = ctx.load_ref(&r, &p.val) {
                    if let Some(ss) = ctx.resource_section(&sr, sidx) {
                        if let Some(s) = source_of(ctx, &sr, ss) {
                            sources.insert(id, s);
                        }
                    }
                }
            }
        }
    }
    for p in &sec.props {
        if p.key.starts_with("physics_layer_") && p.key.ends_with("/collision_mask") {
            if let Some(n) = p.key["physics_layer_".len()..].split('/').next().and_then(|n| n.parse::<usize>().ok()) {
                if phys.len() <= n {
                    phys.resize(n + 1, 1);
                }
            }
        }
    }
    Some(TileSet { label, size, shape, phys, custom, sources })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Cell {
    pub x: i32,
    pub y: i32,
    pub src: i32,
    pub ax: i32,
    pub ay: i32,
    pub alt: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Enc {
    Base64,
    Numbers,
    Int32,
}

pub(crate) fn decode_layer_data(v: &V) -> Result<(Vec<Cell>, Enc, u16), String> {
    let args = v.args("PackedByteArray").ok_or("tile_map_data is not a PackedByteArray")?;
    let (bytes, enc) = match args.first() {
        Some(V::Str(s)) => (base64(s)?, Enc::Base64),
        None => (Vec::new(), Enc::Numbers),
        _ => (args.iter().map(|v| v.int().unwrap_or(0) as u8).collect(), Enc::Numbers),
    };
    if bytes.len() < 2 {
        return Ok((Vec::new(), enc, 0));
    }
    let ver = u16::from_le_bytes([bytes[0], bytes[1]]);
    if (bytes.len() - 2) % 12 != 0 {
        return Err(format!("tile_map_data has {} bytes, which is not 2 + 12 per cell", bytes.len()));
    }
    let rd = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
    let mut out = Vec::with_capacity((bytes.len() - 2) / 12);
    for o in (2..bytes.len()).step_by(12) {
        out.push(Cell {
            x: rd(o) as i16 as i32,
            y: rd(o + 2) as i16 as i32,
            src: rd(o + 4) as i16 as i32,
            ax: rd(o + 6) as i16 as i32,
            ay: rd(o + 8) as i16 as i32,
            alt: rd(o + 10) as i32,
        });
    }
    Ok((out, enc, ver))
}

pub(crate) fn encode_layer_data(cells: &[Cell], enc: Enc, ver: u16) -> String {
    let mut b: Vec<u8> = Vec::with_capacity(2 + cells.len() * 12);
    b.extend_from_slice(&ver.to_le_bytes());
    for c in cells {
        for v in [c.x as i16 as u16, c.y as i16 as u16, c.src as i16 as u16, c.ax as i16 as u16, c.ay as i16 as u16, c.alt as u16] {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    match enc {
        Enc::Base64 => format!("PackedByteArray(\"{}\")", b64(&b)),
        _ => {
            let nums: Vec<String> = b.iter().map(|x| x.to_string()).collect();
            format!("PackedByteArray({})", nums.join(", "))
        }
    }
}

pub(crate) fn decode_tilemap(v: &V) -> Vec<Cell> {
    let f: Vec<i64> = v.items().iter().filter_map(|x| x.int()).collect();
    f.chunks_exact(3)
        .map(|c| {
            let (a, b, d) = (c[0] as u32, c[1] as u32, c[2] as u32);
            Cell {
                x: (a & 0xFFFF) as u16 as i16 as i32,
                y: (a >> 16) as u16 as i16 as i32,
                src: (b & 0xFFFF) as u16 as i16 as i32,
                ax: (b >> 16) as u16 as i16 as i32,
                ay: (d & 0xFFFF) as u16 as i16 as i32,
                alt: (d >> 16) as u16 as i32,
            }
        })
        .collect()
}

pub(crate) fn encode_tilemap(cells: &[Cell]) -> String {
    let mut nums: Vec<String> = Vec::with_capacity(cells.len() * 3);
    for c in cells {
        let a = ((c.y as i16 as u16 as u32) << 16) | (c.x as i16 as u16 as u32);
        let b = ((c.ax as i16 as u16 as u32) << 16) | (c.src as i16 as u16 as u32);
        let d = ((c.alt as u16 as u32) << 16) | (c.ay as i16 as u16 as u32);
        nums.push((a as i32).to_string());
        nums.push((b as i32).to_string());
        nums.push((d as i32).to_string());
    }
    format!("PackedInt32Array({})", nums.join(", "))
}

pub(crate) fn b64(data: &[u8]) -> String {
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Char(u8, String),
    Scene(PathBuf),
    Plain,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Shape {
    Full,
    Inset,
    Partial,
}

pub(crate) struct Classified {
    pub kind: Kind,
    pub shape: Option<Shape>,
}

fn hazard_word(s: &str) -> bool {
    crate::names::words(s).iter().any(|w| {
        matches!(w.as_str(), "damage" | "damaging" | "hurt" | "hurts" | "hazard" | "spike" | "spikes" | "kill" | "kills" | "deadly" | "lethal" | "lava" | "death" | "harm" | "harmful" | "die")
    })
}

fn climb_word(s: &str) -> bool {
    crate::names::words(s).iter().any(|w| matches!(w.as_str(), "ladder" | "ladders" | "climb" | "climbable" | "vine" | "vines" | "rope"))
}

fn transformed(poly: &[(f64, f64)], alt: i32) -> Vec<(f64, f64)> {
    let (fh, fv, tr) = (alt & 0x1000 != 0, alt & 0x2000 != 0, alt & 0x4000 != 0);
    poly.iter()
        .map(|&(x, y)| {
            let (mut x, mut y) = if tr { (y, x) } else { (x, y) };
            if fh {
                x = -x;
            }
            if fv {
                y = -y;
            }
            (x, y)
        })
        .collect()
}

impl TileSet {
    pub fn classify(&self, c: &Cell, mask: u32) -> Classified {
        let Some(src) = self.sources.get(&c.src) else {
            return Classified { kind: Kind::Missing, shape: None };
        };
        match src {
            Source::Scenes { scenes } => match scenes.get(&c.alt) {
                Some(p) => Classified { kind: Kind::Scene(p.clone()), shape: None },
                None => Classified { kind: Kind::Missing, shape: None },
            },
            Source::Atlas { name, tiles } => {
                let base_alt = c.alt & 0x0FFF;
                let td = tiles.get(&(c.ax, c.ay, base_alt)).or_else(|| tiles.get(&(c.ax, c.ay, 0)));
                let Some(td) = td else {
                    return Classified { kind: Kind::Missing, shape: None };
                };
                for (ci, v) in &td.custom {
                    let lname = self.custom.get(*ci).map(String::as_str).unwrap_or("");
                    if lname.eq_ignore_ascii_case("ledge") {
                        if let Some(s) = v.str() {
                            if let Ok((ch, why)) = crate::names::explicit(s, &format!("custom data `{lname}`")) {
                                return Classified { kind: Kind::Char(ch, why), shape: None };
                            }
                        }
                    }
                }
                for (ci, v) in &td.custom {
                    let lname = self.custom.get(*ci).map(String::as_str).unwrap_or("");
                    if v.truthy() && hazard_word(lname) {
                        return Classified { kind: Kind::Char(b'^', format!("custom data `{lname}`")), shape: None };
                    }
                    if v.truthy() && climb_word(lname) {
                        return Classified { kind: Kind::Char(b'H', format!("custom data `{lname}`")), shape: None };
                    }
                    if let Some(s) = v.str() {
                        if hazard_word(s) {
                            return Classified { kind: Kind::Char(b'^', format!("custom data `{lname}` = `{s}`")), shape: None };
                        }
                    }
                }
                if hazard_word(name) {
                    return Classified { kind: Kind::Char(b'^', format!("atlas `{name}`")), shape: None };
                }
                if climb_word(name) {
                    return Classified { kind: Kind::Char(b'H', format!("atlas `{name}`")), shape: None };
                }
                let (tw, th) = self.size;
                let mut solid: Vec<Vec<(f64, f64)>> = Vec::new();
                let mut one_way = false;
                let mut masked = false;
                for (slot, pts, ow) in &td.polys {
                    if pts.len() < 3 {
                        continue;
                    }
                    let layer = slot / 64;
                    let cl = self.phys.get(layer).copied().unwrap_or(1);
                    if cl & mask == 0 {
                        masked = true;
                        continue;
                    }
                    solid.push(transformed(pts, c.alt));
                    one_way |= *ow;
                }
                if !solid.is_empty() {
                    let n = 8;
                    let mut covered = 0;
                    for j in 0..n {
                        for i in 0..n {
                            let p = (-tw / 2.0 + (i as f64 + 0.5) * tw / n as f64, -th / 2.0 + (j as f64 + 0.5) * th / n as f64);
                            if solid.iter().any(|poly| super::scene::inside(poly, p)) {
                                covered += 1;
                            }
                        }
                    }
                    let _ = coverage;
                    let shape = if covered == n * n {
                        Shape::Full
                    } else if covered * 4 >= n * n * 3 {
                        Shape::Inset
                    } else {
                        Shape::Partial
                    };
                    if covered == 0 {
                        return Classified { kind: Kind::Plain, shape: None };
                    }
                    let ch = if one_way { b'=' } else { b'#' };
                    let why = if one_way { "one-way collision polygon".to_string() } else { "collision polygon".to_string() };
                    return Classified { kind: Kind::Char(ch, why), shape: Some(shape) };
                }
                if masked {
                    return Classified { kind: Kind::Plain, shape: None };
                }
                if let Some((ch, w)) = crate::names::guess(name) {
                    if matches!(ch, b'#' | b'=' | b'^' | b'H') {
                        return Classified { kind: Kind::Char(ch, format!("atlas `{name}`, word `{w}`")), shape: None };
                    }
                }
                if crate::names::words(name).iter().any(|w| matches!(w.as_str(), "obstacle" | "obstacles" | "rock" | "rocks" | "tree" | "trees")) {
                    return Classified { kind: Kind::Char(b'#', format!("atlas `{name}`")), shape: None };
                }
                Classified { kind: Kind::Plain, shape: None }
            }
        }
    }

    pub fn has_physics(&self) -> bool {
        self.sources.values().any(|s| match s {
            Source::Atlas { tiles, .. } => tiles.values().any(|t| !t.polys.is_empty()),
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_data_round_trip() {
        let cells = vec![
            Cell { x: -12, y: 0, src: 7, ax: 0, ay: 0, alt: 1 },
            Cell { x: 3, y: -4, src: 0, ax: 2, ay: 1, alt: 0 },
        ];
        let s = encode_layer_data(&cells, Enc::Base64, 0);
        let v = super::super::text::parse(&format!("[a]\nk = {s}\n")).unwrap().sections[0].props[0].val.clone();
        let (back, enc, ver) = decode_layer_data(&v).unwrap();
        assert_eq!((back, enc, ver), (cells.clone(), Enc::Base64, 0));
        let s = encode_layer_data(&cells, Enc::Numbers, 0);
        let v = super::super::text::parse(&format!("[a]\nk = {s}\n")).unwrap().sections[0].props[0].val.clone();
        assert_eq!(decode_layer_data(&v).unwrap().0, cells);
        let s = encode_tilemap(&cells);
        assert!(s.starts_with("PackedInt32Array(65524, 7, 65536, "), "{s}");
        let v = super::super::text::parse(&format!("[a]\nk = {s}\n")).unwrap().sections[0].props[0].val.clone();
        assert_eq!(decode_tilemap(&v), cells);
    }
}
