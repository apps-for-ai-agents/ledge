use crate::codec::{bytes_gids, csv_gids, mask};
use crate::grid::{path_line, settings, span, Canvas, Line, MAX_SIDE};
use crate::names::{decorative, explicit, guess};
use crate::xml::{self, El};
use crate::Imported;
use ledge_core::level::fmt_num;
use serde_json::Value;
use std::collections::HashMap;

type Props = Vec<(String, String)>;
type Loader<'a> = &'a dyn Fn(&str) -> Option<String>;

fn prop<'a>(p: &'a Props, k: &str) -> Option<&'a str> {
    p.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str())
}

#[derive(Clone, Default)]
struct TileInfo {
    class: String,
    props: Props,
}

#[derive(Clone, Default)]
struct Tileset {
    firstgid: u32,
    source: Option<String>,
    props: Props,
    tiles: HashMap<u32, TileInfo>,
    tw: f64,
    th: f64,
}

struct Chunk {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    gids: Vec<u32>,
}

#[derive(Clone)]
enum Shape {
    Point,
    Ellipse,
    Polygon(Vec<(f64, f64)>),
    Polyline(Vec<(f64, f64)>),
    Text,
}

#[derive(Clone, Default)]
struct Obj {
    id: i64,
    name: Option<String>,
    class: Option<String>,
    props: Props,
    x: f64,
    y: f64,
    w: Option<f64>,
    h: Option<f64>,
    gid: Option<u32>,
    shape: Option<Shape>,
    rotation: f64,
    template: Option<String>,
}

enum Kind {
    Tiles(Vec<Chunk>),
    Objects(Vec<Obj>),
    Image,
    Group(Vec<Layer>),
    Other(String),
}

struct Layer {
    name: String,
    class: String,
    props: Props,
    dx: f64,
    dy: f64,
    kind: Kind,
}

struct Map {
    w: i32,
    h: i32,
    tw: f64,
    th: f64,
    infinite: bool,
    props: Props,
    layers: Vec<Layer>,
    tilesets: Vec<Tileset>,
}

enum TsRef {
    Source(String),
    Inline(Tileset),
}

struct Reader<'a> {
    loader: Loader<'a>,
    tilesets: Vec<Tileset>,
    notes: Vec<String>,
    templates: HashMap<String, Option<Obj>>,
    synthetic: u32,
}

fn normalize(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut out: Vec<&str> = Vec::new();
    for seg in p.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|l| *l != "..") {
                    out.pop();
                } else {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let joined = out.join("/");
    if p.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}

fn join(base_file: &str, rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    if rel.starts_with('/') {
        return normalize(&rel);
    }
    let base = base_file.replace('\\', "/");
    let dir = base.rfind('/').map(|i| &base[..=i]).unwrap_or("");
    normalize(&format!("{dir}{rel}"))
}

fn js<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn jn(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

fn ji(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)))
}

fn ja<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn jstr(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn props_json(v: Option<&Value>) -> Props {
    match v {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|p| Some((js(p, "name")?.to_string(), jstr(p.get("value").unwrap_or(&Value::Null)))))
            .collect(),
        Some(Value::Object(m)) => m.iter().map(|(k, v)| (k.clone(), jstr(v))).collect(),
        _ => Vec::new(),
    }
}

fn props_el(e: &El) -> Props {
    let Some(ps) = e.child("properties") else {
        return Vec::new();
    };
    ps.all("property")
        .map(|p| {
            (
                p.attr("name").unwrap_or("").to_string(),
                p.attr("value").map(String::from).unwrap_or_else(|| p.text.clone()),
            )
        })
        .collect()
}

fn fattr(e: &El, k: &str) -> Option<f64> {
    e.attr(k).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite())
}

fn iattr(e: &El, k: &str) -> Option<i64> {
    e.attr(k).and_then(|v| v.trim().parse::<i64>().ok())
}

fn nonempty(s: Option<&str>) -> Option<String> {
    s.filter(|v| !v.trim().is_empty()).map(String::from)
}

fn points_text(s: &str) -> Vec<(f64, f64)> {
    s.split_whitespace()
        .filter_map(|p| {
            let (a, b) = p.split_once(',')?;
            Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
        })
        .collect()
}

fn points_json(v: &[Value]) -> Vec<(f64, f64)> {
    v.iter().filter_map(|p| Some((jn(p, "x")?, jn(p, "y")?))).collect()
}

fn tileset_el(e: &El) -> Tileset {
    let mut tiles = HashMap::new();
    for t in e.all("tile") {
        let Some(id) = t.attr("id").and_then(|v| v.trim().parse::<u32>().ok()) else {
            continue;
        };
        let class = t.attr("type").filter(|v| !v.is_empty()).or_else(|| t.attr("class")).unwrap_or("").to_string();
        tiles.insert(id, TileInfo { class, props: props_el(t) });
    }
    Tileset {
        firstgid: 0,
        source: None,
        props: props_el(e),
        tiles,
        tw: fattr(e, "tilewidth").unwrap_or(0.0),
        th: fattr(e, "tileheight").unwrap_or(0.0),
    }
}

fn tileset_json(v: &Value) -> Tileset {
    let mut tiles: HashMap<u32, TileInfo> = HashMap::new();
    let info = |t: &Value| TileInfo {
        class: js(t, "type").filter(|v| !v.is_empty()).or_else(|| js(t, "class")).unwrap_or("").to_string(),
        props: props_json(t.get("properties")),
    };
    match v.get("tiles") {
        Some(Value::Array(arr)) => {
            for t in arr {
                if let Some(id) = ji(t, "id").and_then(|i| u32::try_from(i).ok()) {
                    tiles.insert(id, info(t));
                }
            }
        }
        Some(Value::Object(m)) => {
            for (k, t) in m {
                if let Ok(id) = k.parse::<u32>() {
                    tiles.insert(id, info(t));
                }
            }
        }
        _ => {}
    }
    if let Some(Value::Object(m)) = v.get("tileproperties") {
        for (k, p) in m {
            if let Ok(id) = k.parse::<u32>() {
                tiles.entry(id).or_default().props.extend(props_json(Some(p)));
            }
        }
    }
    Tileset {
        firstgid: 0,
        source: None,
        props: props_json(v.get("properties")),
        tiles,
        tw: jn(v, "tilewidth").unwrap_or(0.0),
        th: jn(v, "tileheight").unwrap_or(0.0),
    }
}

fn obj_el(e: &El) -> Obj {
    let mut shape = None;
    for k in &e.kids {
        shape = match k.name.as_str() {
            "point" => Some(Shape::Point),
            "ellipse" => Some(Shape::Ellipse),
            "polygon" => Some(Shape::Polygon(points_text(k.attr("points").unwrap_or("")))),
            "polyline" => Some(Shape::Polyline(points_text(k.attr("points").unwrap_or("")))),
            "text" => Some(Shape::Text),
            _ => continue,
        };
    }
    Obj {
        id: iattr(e, "id").unwrap_or(0),
        name: nonempty(e.attr("name")),
        class: nonempty(e.attr("type")).or_else(|| nonempty(e.attr("class"))),
        props: props_el(e),
        x: fattr(e, "x").unwrap_or(0.0),
        y: fattr(e, "y").unwrap_or(0.0),
        w: fattr(e, "width"),
        h: fattr(e, "height"),
        gid: e.attr("gid").and_then(|v| v.trim().parse::<u64>().ok()).map(mask),
        shape,
        rotation: fattr(e, "rotation").unwrap_or(0.0),
        template: nonempty(e.attr("template")),
    }
}

fn obj_json(v: &Value) -> Obj {
    let shape = if v.get("point") == Some(&Value::Bool(true)) {
        Some(Shape::Point)
    } else if v.get("ellipse") == Some(&Value::Bool(true)) {
        Some(Shape::Ellipse)
    } else if let Some(p) = v.get("polygon").and_then(Value::as_array) {
        Some(Shape::Polygon(points_json(p)))
    } else if let Some(p) = v.get("polyline").and_then(Value::as_array) {
        Some(Shape::Polyline(points_json(p)))
    } else if v.get("text").is_some() {
        Some(Shape::Text)
    } else {
        None
    };
    Obj {
        id: ji(v, "id").unwrap_or(0),
        name: nonempty(js(v, "name")),
        class: nonempty(js(v, "type")).or_else(|| nonempty(js(v, "class"))),
        props: props_json(v.get("properties")),
        x: jn(v, "x").unwrap_or(0.0),
        y: jn(v, "y").unwrap_or(0.0),
        w: jn(v, "width"),
        h: jn(v, "height"),
        gid: v.get("gid").and_then(Value::as_u64).map(mask),
        shape,
        rotation: jn(v, "rotation").unwrap_or(0.0),
        template: nonempty(js(v, "template")),
    }
}

fn dims(w: i64, h: i64, what: &str) -> Result<(i32, i32), String> {
    if !(0..=4096).contains(&w) || !(0..=4096).contains(&h) || w * h > 1 << 22 {
        return Err(format!("{what} is {w}x{h} tiles, too large to import"));
    }
    Ok((w as i32, h as i32))
}

fn check_len(g: Vec<u32>, n: usize, layer: &str) -> Result<Vec<u32>, String> {
    if g.len() != n {
        return Err(format!("tile layer `{layer}` has {} tiles of data, expected {n}", g.len()));
    }
    Ok(g)
}

fn gids_json(d: Option<&Value>, comp: &str, n: usize, layer: &str) -> Result<Vec<u32>, String> {
    let g = match d {
        Some(Value::Array(arr)) => arr.iter().map(|x| mask(x.as_u64().unwrap_or(0))).collect(),
        Some(Value::String(t)) => bytes_gids(t, comp, n).map_err(|e| format!("tile layer `{layer}`: {e}"))?,
        _ => return Err(format!("tile layer `{layer}` has no `data`")),
    };
    check_len(g, n, layer)
}

fn gids_el(el: &El, enc: &str, comp: &str, n: usize, layer: &str) -> Result<Vec<u32>, String> {
    let g = match enc {
        "csv" => csv_gids(&el.text).map_err(|e| format!("tile layer `{layer}`: {e}"))?,
        "base64" => bytes_gids(&el.text, comp, n).map_err(|e| format!("tile layer `{layer}`: {e}"))?,
        "" => el
            .all("tile")
            .map(|t| mask(t.attr("gid").and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0)))
            .collect(),
        other => return Err(format!("tile layer `{layer}`: unknown data encoding `{other}`")),
    };
    check_len(g, n, layer)
}

impl<'a> Reader<'a> {
    fn new(loader: Loader<'a>) -> Self {
        Reader {
            loader,
            tilesets: Vec::new(),
            notes: Vec::new(),
            templates: HashMap::new(),
            synthetic: 0,
        }
    }

    fn parse_tileset(text: &str) -> Result<Tileset, String> {
        if text.trim_start().starts_with('<') {
            let el = xml::parse(text)?;
            if el.name != "tileset" {
                return Err(format!("root element is `<{}>`, not `<tileset>`", el.name));
            }
            Ok(tileset_el(&el))
        } else {
            let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
            Ok(tileset_json(&v))
        }
    }

    fn load_tileset(&mut self, firstgid: u32, source: &str) -> Tileset {
        let mut ts = match (self.loader)(source) {
            Some(text) => match Self::parse_tileset(&text) {
                Ok(ts) => {
                    self.notes
                        .push(format!("tileset `{source}` read ({} tiles with a class or properties)", ts.tiles.len()));
                    ts
                }
                Err(e) => {
                    self.notes.push(format!(
                        "tileset `{source}` could not be parsed ({e}); its tiles are mapped by layer and object names only"
                    ));
                    Tileset::default()
                }
            },
            None => {
                self.notes.push(format!(
                    "tileset `{source}` could not be read; its tiles are mapped by layer and object names only"
                ));
                Tileset::default()
            }
        };
        ts.firstgid = firstgid;
        ts.source = Some(source.to_string());
        ts
    }

    fn next_synthetic(&mut self) -> u32 {
        let g = 0x0800_0000 + 0x0001_0000 * self.synthetic;
        self.synthetic += 1;
        g
    }

    fn map_gid(&mut self, template: &str, first: u32, ts: TsRef, g: u32) -> u32 {
        let local = g.saturating_sub(first);
        match ts {
            TsRef::Source(src) => {
                let full = join(template, &src);
                if let Some(t) = self
                    .tilesets
                    .iter()
                    .find(|t| t.source.as_deref().map(normalize).as_deref() == Some(full.as_str()))
                {
                    return t.firstgid + local;
                }
                let base = self.next_synthetic();
                let t = self.load_tileset(base, &full);
                self.tilesets.push(t);
                base + local
            }
            TsRef::Inline(mut t) => {
                let base = self.next_synthetic();
                t.firstgid = base;
                self.tilesets.push(t);
                base + local
            }
        }
    }

    fn load_template(&mut self, path: &str) -> Option<Obj> {
        let text = (self.loader)(path)?;
        let (mut obj, ts) = if text.trim_start().starts_with('<') {
            let root = xml::parse(&text).ok()?;
            if root.name != "template" {
                return None;
            }
            let obj = obj_el(root.child("object")?);
            let ts = root.child("tileset").map(|t| {
                let first = iattr(t, "firstgid").and_then(|v| u32::try_from(v).ok()).unwrap_or(1);
                match t.attr("source") {
                    Some(src) => (first, TsRef::Source(src.to_string())),
                    None => (first, TsRef::Inline(tileset_el(t))),
                }
            });
            (obj, ts)
        } else {
            let v: Value = serde_json::from_str(&text).ok()?;
            let obj = obj_json(v.get("object")?);
            let ts = v.get("tileset").map(|t| {
                let first = ji(t, "firstgid").and_then(|v| u32::try_from(v).ok()).unwrap_or(1);
                match js(t, "source") {
                    Some(src) => (first, TsRef::Source(src.to_string())),
                    None => (first, TsRef::Inline(tileset_json(t))),
                }
            });
            (obj, ts)
        };
        if let (Some(g), Some((first, tsr))) = (obj.gid, ts) {
            obj.gid = Some(self.map_gid(path, first, tsr, g));
        }
        Some(obj)
    }

    fn template(&mut self, path: &str) -> Option<Obj> {
        if let Some(t) = self.templates.get(path) {
            return t.clone();
        }
        let r = self.load_template(path);
        match &r {
            Some(_) => self.notes.push(format!("template `{path}` read")),
            None => self
                .notes
                .push(format!("template `{path}` could not be read; objects using it keep only their own fields")),
        }
        self.templates.insert(path.to_string(), r.clone());
        r
    }

    fn with_template(&mut self, o: Obj) -> Obj {
        let Some(path) = o.template.clone() else {
            return o;
        };
        let Some(t) = self.template(&path) else {
            return o;
        };
        let mut props = t.props.clone();
        for (k, v) in o.props {
            match props.iter_mut().find(|p| p.0 == k) {
                Some(p) => p.1 = v,
                None => props.push((k, v)),
            }
        }
        Obj {
            id: o.id,
            name: o.name.or(t.name),
            class: o.class.or(t.class),
            props,
            x: o.x,
            y: o.y,
            w: o.w.or(t.w),
            h: o.h.or(t.h),
            gid: o.gid.or(t.gid),
            shape: o.shape.or(t.shape),
            rotation: if o.rotation != 0.0 { o.rotation } else { t.rotation },
            template: Some(path),
        }
    }

    fn map_json(&mut self, v: &Value) -> Result<Map, String> {
        check_orientation(js(v, "orientation").unwrap_or("orthogonal"))?;
        let infinite = v.get("infinite").is_some_and(|x| x.as_bool().unwrap_or(false) || x.as_i64() == Some(1));
        let (w, h) = dims(ji(v, "width").unwrap_or(0), ji(v, "height").unwrap_or(0), "the map")?;
        if !infinite && (w > MAX_SIDE || h > MAX_SIDE) {
            return Err(too_big(w, h));
        }
        for ts in ja(v, "tilesets") {
            let first = ji(ts, "firstgid").and_then(|v| u32::try_from(v).ok()).unwrap_or(1);
            let t = match js(ts, "source") {
                Some(src) => self.load_tileset(first, src),
                None => {
                    let mut t = tileset_json(ts);
                    t.firstgid = first;
                    t
                }
            };
            self.tilesets.push(t);
        }
        let layers = ja(v, "layers").iter().map(|l| self.layer_json(l, w, h, 0)).collect::<Result<Vec<_>, _>>()?;
        Ok(Map {
            w,
            h,
            tw: jn(v, "tilewidth").unwrap_or(0.0),
            th: jn(v, "tileheight").unwrap_or(0.0),
            infinite,
            props: props_json(v.get("properties")),
            layers,
            tilesets: std::mem::take(&mut self.tilesets),
        })
    }

    fn layer_json(&mut self, v: &Value, mw: i32, mh: i32, depth: usize) -> Result<Layer, String> {
        if depth > 64 {
            return Err("group layers are nested too deeply".into());
        }
        let name = js(v, "name").unwrap_or("").to_string();
        let kind = match js(v, "type").unwrap_or("") {
            "tilelayer" => {
                let comp = js(v, "compression").unwrap_or("");
                match v.get("chunks").and_then(Value::as_array) {
                    Some(chs) => {
                        let mut out = Vec::new();
                        for ch in chs {
                            let (cw, chh) = dims(ji(ch, "width").unwrap_or(0), ji(ch, "height").unwrap_or(0), "a chunk")?;
                            out.push(Chunk {
                                x: ji(ch, "x").unwrap_or(0).clamp(-(1 << 24), 1 << 24) as i32,
                                y: ji(ch, "y").unwrap_or(0).clamp(-(1 << 24), 1 << 24) as i32,
                                w: cw,
                                h: chh,
                                gids: gids_json(ch.get("data"), comp, (cw * chh) as usize, &name)?,
                            });
                        }
                        Kind::Tiles(out)
                    }
                    None => {
                        let (lw, lh) = dims(ji(v, "width").unwrap_or(mw as i64), ji(v, "height").unwrap_or(mh as i64), "a layer")?;
                        let gids = gids_json(v.get("data"), comp, (lw * lh) as usize, &name)?;
                        Kind::Tiles(vec![Chunk {
                            x: 0,
                            y: 0,
                            w: lw,
                            h: lh,
                            gids,
                        }])
                    }
                }
            }
            "objectgroup" => Kind::Objects(ja(v, "objects").iter().map(|o| self.with_template(obj_json(o))).collect()),
            "imagelayer" => Kind::Image,
            "group" => Kind::Group(
                ja(v, "layers")
                    .iter()
                    .map(|l| self.layer_json(l, mw, mh, depth + 1))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            other => Kind::Other(other.to_string()),
        };
        Ok(Layer {
            name,
            class: js(v, "class").unwrap_or("").to_string(),
            props: props_json(v.get("properties")),
            dx: jn(v, "offsetx").unwrap_or(0.0),
            dy: jn(v, "offsety").unwrap_or(0.0),
            kind,
        })
    }

    fn map_tmx(&mut self, root: &El) -> Result<Map, String> {
        match root.name.as_str() {
            "map" => {}
            "tileset" => return Err("this is a Tiled tileset (.tsx), not a map; import the .tmx map that uses it".into()),
            "template" => return Err("this is a Tiled object template (.tx), not a map".into()),
            other => return Err(format!("not a TMX map: the root element is `<{other}>`")),
        }
        check_orientation(root.attr("orientation").unwrap_or("orthogonal"))?;
        let infinite = root.attr("infinite").is_some_and(|v| v.trim() == "1" || v.trim() == "true");
        let (w, h) = dims(iattr(root, "width").unwrap_or(0), iattr(root, "height").unwrap_or(0), "the map")?;
        if !infinite && (w > MAX_SIDE || h > MAX_SIDE) {
            return Err(too_big(w, h));
        }
        for ts in root.all("tileset") {
            let first = iattr(ts, "firstgid").and_then(|v| u32::try_from(v).ok()).unwrap_or(1);
            let t = match ts.attr("source") {
                Some(src) => self.load_tileset(first, src),
                None => {
                    let mut t = tileset_el(ts);
                    t.firstgid = first;
                    t
                }
            };
            self.tilesets.push(t);
        }
        let layers = self.layers_tmx(root, w, h, 0)?;
        Ok(Map {
            w,
            h,
            tw: fattr(root, "tilewidth").unwrap_or(0.0),
            th: fattr(root, "tileheight").unwrap_or(0.0),
            infinite,
            props: props_el(root),
            layers,
            tilesets: std::mem::take(&mut self.tilesets),
        })
    }

    fn layers_tmx(&mut self, parent: &El, mw: i32, mh: i32, depth: usize) -> Result<Vec<Layer>, String> {
        if depth > 64 {
            return Err("group layers are nested too deeply".into());
        }
        let mut out = Vec::new();
        for e in &parent.kids {
            let name = e.attr("name").unwrap_or("").to_string();
            let kind = match e.name.as_str() {
                "layer" => Kind::Tiles(tmx_tiles(e, mw, mh, &name)?),
                "objectgroup" => Kind::Objects(e.all("object").map(|o| self.with_template(obj_el(o))).collect()),
                "imagelayer" => Kind::Image,
                "group" => Kind::Group(self.layers_tmx(e, mw, mh, depth + 1)?),
                _ => continue,
            };
            out.push(Layer {
                name,
                class: e.attr("class").unwrap_or("").to_string(),
                props: props_el(e),
                dx: fattr(e, "offsetx").unwrap_or(0.0),
                dy: fattr(e, "offsety").unwrap_or(0.0),
                kind,
            });
        }
        Ok(out)
    }
}

fn tmx_tiles(e: &El, mw: i32, mh: i32, name: &str) -> Result<Vec<Chunk>, String> {
    let (w, h) = dims(iattr(e, "width").unwrap_or(mw as i64), iattr(e, "height").unwrap_or(mh as i64), "a layer")?;
    let Some(d) = e.child("data") else {
        return Ok(Vec::new());
    };
    let enc = d.attr("encoding").unwrap_or("").trim();
    let comp = d.attr("compression").unwrap_or("").trim();
    let chunks: Vec<&El> = d.all("chunk").collect();
    if chunks.is_empty() {
        return Ok(vec![Chunk {
            x: 0,
            y: 0,
            w,
            h,
            gids: gids_el(d, enc, comp, (w * h) as usize, name)?,
        }]);
    }
    let mut out = Vec::new();
    for ch in chunks {
        let (cw, chh) = dims(iattr(ch, "width").unwrap_or(0), iattr(ch, "height").unwrap_or(0), "a chunk")?;
        out.push(Chunk {
            x: iattr(ch, "x").unwrap_or(0).clamp(-(1 << 24), 1 << 24) as i32,
            y: iattr(ch, "y").unwrap_or(0).clamp(-(1 << 24), 1 << 24) as i32,
            w: cw,
            h: chh,
            gids: gids_el(ch, enc, comp, (cw * chh) as usize, name)?,
        });
    }
    Ok(out)
}

fn check_orientation(o: &str) -> Result<(), String> {
    if o.eq_ignore_ascii_case("orthogonal") {
        Ok(())
    } else {
        Err(format!(
            "the Tiled map is `{o}`; Ledge imports orthogonal maps only (square grid seen from the side or from above)"
        ))
    }
}

fn too_big(w: i32, h: i32) -> String {
    format!("the map is {w}x{h} tiles; Ledge levels are at most {MAX_SIDE}x{MAX_SIDE} tiles, so split the map into smaller levels")
}

struct Flat<'a> {
    layer: &'a Layer,
    label: String,
    ledge: Option<String>,
    decor: Option<String>,
    names: Vec<String>,
    guess: Option<(u8, String, String)>,
    dx: f64,
    dy: f64,
}

fn flatten<'a>(layers: &'a [Layer], parent: Option<&Flat<'a>>, out: &mut Vec<Flat<'a>>) {
    for l in layers {
        let label = match parent {
            Some(p) if !p.label.is_empty() => format!("{}/{}", p.label, l.name),
            _ => l.name.clone(),
        };
        let ledge = prop(&l.props, "ledge").map(String::from).or_else(|| parent.and_then(|p| p.ledge.clone()));
        let decor = if ledge.is_some() {
            None
        } else {
            decorative(&l.name)
                .or_else(|| decorative(&l.class))
                .or_else(|| parent.and_then(|p| p.decor.clone()))
        };
        let mut names = vec![l.name.clone()];
        if !l.class.is_empty() {
            names.push(l.class.clone());
        }
        if let Some(p) = parent {
            names.extend(p.names.iter().cloned());
        }
        let guess = names.iter().find_map(|n| guess(n).map(|(c, w)| (c, w, n.clone())));
        let f = Flat {
            layer: l,
            label,
            ledge,
            decor,
            names,
            guess,
            dx: parent.map_or(0.0, |p| p.dx) + l.dx,
            dy: parent.map_or(0.0, |p| p.dy) + l.dy,
        };
        match &l.kind {
            Kind::Group(kids) => flatten(kids, Some(&f), out),
            _ => out.push(f),
        }
    }
}

fn lookup(map: &Map, gid: u32) -> (Option<&Tileset>, Option<&TileInfo>) {
    match map.tilesets.iter().rev().find(|t| t.firstgid > 0 && t.firstgid <= gid) {
        Some(t) => (Some(t), t.tiles.get(&(gid - t.firstgid))),
        None => (None, None),
    }
}

fn explicit_chain(c: &mut Canvas, tries: &[(Option<&str>, &str)]) -> Option<(u8, String)> {
    for (v, src) in tries {
        if let Some(v) = v {
            match explicit(v, src) {
                Ok(r) => return Some(r),
                Err(m) => c.count(format!("{m}: x{{n}}"), 1),
            }
        }
    }
    None
}

fn resolve_tile(c: &mut Canvas, map: &Map, f: &Flat, gid: u32) -> Option<(u8, String, bool)> {
    let (ts, tile) = lookup(map, gid);
    let tries = [
        (tile.and_then(|t| prop(&t.props, "ledge")), "tile"),
        (ts.and_then(|t| prop(&t.props, "ledge")), "tileset"),
        (f.ledge.as_deref(), "layer"),
    ];
    if let Some((ch, why)) = explicit_chain(c, &tries) {
        return Some((ch, why, false));
    }
    if let Some(t) = tile.filter(|t| !t.class.is_empty()) {
        if let Some((ch, w)) = guess(&t.class) {
            return Some((ch, format!("tiles of class `{}` (word `{w}`)", t.class), false));
        }
    }
    f.guess.as_ref().map(|(ch, w, n)| (*ch, format!("tiles (layer name `{n}`, word `{w}`)"), true))
}

fn resolve_obj(c: &mut Canvas, map: &Map, f: &Flat, o: &Obj) -> Option<(u8, String)> {
    let (ts, tile) = o.gid.map(|g| lookup(map, g)).unwrap_or((None, None));
    let tries = [
        (prop(&o.props, "ledge"), "object"),
        (tile.and_then(|t| prop(&t.props, "ledge")), "tile"),
        (ts.and_then(|t| prop(&t.props, "ledge")), "tileset"),
        (f.ledge.as_deref(), "layer"),
    ];
    if let Some(r) = explicit_chain(c, &tries) {
        return Some(r);
    }
    let tile_class = tile.map(|t| t.class.as_str()).filter(|s| !s.is_empty());
    for (v, src) in [(o.name.as_deref(), "name"), (o.class.as_deref(), "class"), (tile_class, "tile class")] {
        if let Some(v) = v {
            if let Some((ch, w)) = guess(v) {
                return Some((ch, format!("{src} `{v}`, word `{w}`")));
            }
        }
    }
    f.guess.as_ref().map(|(ch, w, n)| (*ch, format!("layer name `{n}`, word `{w}`")))
}

fn tile_layer(c: &mut Canvas, map: &Map, f: &Flat, chunks: &[Chunk], org: (i32, i32), unknown: &mut Vec<(String, Vec<(i32, i32)>)>) {
    if let Some(d) = &f.decor {
        c.note(format!("tile layer `{}` ignored: decorative name (`{d}`)", f.label));
        return;
    }
    let sx = ((f.dx / map.tw).round() as i32).clamp(-(1 << 24), 1 << 24);
    let sy = ((f.dy / map.th).round() as i32).clamp(-(1 << 24), 1 << 24);
    if (f.dx != 0.0 || f.dy != 0.0) && (f.dx % map.tw != 0.0 || f.dy % map.th != 0.0) {
        c.note(format!(
            "tile layer `{}` is offset by {},{} px; rounded to whole tiles",
            f.label,
            fmt_num(f.dx),
            fmt_num(f.dy)
        ));
    }
    let mut cache: HashMap<u32, Option<usize>> = HashMap::new();
    let mut kinds: Vec<(u8, String, usize, bool)> = Vec::new();
    let mut cells: Vec<(i32, i32, usize)> = Vec::new();
    let mut unk = Vec::new();
    for ch in chunks {
        for j in 0..ch.h {
            for i in 0..ch.w {
                let gid = ch.gids.get((j * ch.w + i) as usize).copied().unwrap_or(0);
                if gid == 0 {
                    continue;
                }
                let (x, y) = (ch.x + i + sx - org.0, ch.y + j + sy - org.1);
                let k = match cache.get(&gid) {
                    Some(k) => *k,
                    None => {
                        let k = resolve_tile(c, map, f, gid).map(|(cc, why, by_name)| match kinds.iter().position(|e| e.0 == cc && e.1 == why) {
                            Some(p) => p,
                            None => {
                                kinds.push((cc, why, 0, by_name));
                                kinds.len() - 1
                            }
                        });
                        cache.insert(gid, k);
                        k
                    }
                };
                match k {
                    Some(p) => {
                        kinds[p].2 += 1;
                        cells.push((x, y, p));
                    }
                    None => unk.push((x, y)),
                }
            }
        }
    }
    let by_name: usize = kinds.iter().filter(|k| k.3 && k.0 == b'#').map(|k| k.2).sum();
    let floor = by_name > 0 && c.covers_most(by_name);
    for (x, y, p) in cells {
        let k = &kinds[p];
        if k.0 != b'.' && !(floor && k.3 && k.0 == b'#') {
            c.put(x, y, k.0);
        }
    }
    for (ch, why, n, named) in kinds {
        if ch == b'.' {
            c.count(format!("tile layer `{}`: {why}: {{n}} tile{{s}} left empty", f.label), n);
        } else if floor && named && ch == b'#' {
            c.note(format!(
                "tile layer `{}`: {why} would be `#`, but its {n} tiles cover nearly the whole map, so the layer reads as floor and was left empty; mark it with `ledge` = # if it really is solid",
                f.label
            ));
        } else {
            c.count(format!("tile layer `{}`: {why} -> `{}`: {{n}} tile{{s}}", f.label, ch as char), n);
        }
    }
    if !unk.is_empty() {
        c.note(format!(
            "tile layer `{}`: {} tiles ignored: no `ledge` property, no known tile class, and the layer name says nothing",
            f.label,
            unk.len()
        ));
        unknown.push((format!("tile layer `{}`", f.label), unk));
    }
}

fn inside_poly(p: (f64, f64), poly: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn place_obj(c: &mut Canvas, map: &Map, f: &Flat, o: &Obj, ch: u8, org: (i32, i32)) -> Result<String, String> {
    let (tw, th) = (map.tw, map.th);
    let ts = o.gid.and_then(|g| lookup(map, g).0);
    let mut ow = o.w.unwrap_or(0.0).max(0.0);
    let mut oh = o.h.unwrap_or(0.0).max(0.0);
    if o.gid.is_some() {
        if ow <= 0.0 {
            ow = ts.map(|t| t.tw).filter(|v| *v > 0.0).unwrap_or(tw);
        }
        if oh <= 0.0 {
            oh = ts.map(|t| t.th).filter(|v| *v > 0.0).unwrap_or(th);
        }
    }
    let x = o.x + f.dx;
    let y = o.y + f.dy;
    let top = if o.gid.is_some() { y - oh } else { y };
    let cell = |px: f64, py: f64| {
        (
            ((px / tw).floor() as i32).saturating_sub(org.0),
            ((py / th).floor() as i32).saturating_sub(org.1),
        )
    };
    let pts: Vec<(f64, f64)> = match &o.shape {
        Some(Shape::Polygon(p)) | Some(Shape::Polyline(p)) => p.iter().map(|(a, b)| (x + a, y + b)).collect(),
        _ => Vec::new(),
    };
    let bbox = if pts.is_empty() {
        (x, top, x + ow, top + oh)
    } else {
        pts.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
            (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1))
        })
    };
    let (cx, cy) = if matches!(o.shape, Some(Shape::Point)) {
        (x, y)
    } else {
        ((bbox.0 + bbox.2) / 2.0, (bbox.1 + bbox.3) / 2.0)
    };
    let centre = cell(cx, cy);
    let xs = span(bbox.0, bbox.2, tw);
    let ys = span(bbox.1, bbox.3, th);
    let (xs, ys) = (
        (xs.0.saturating_sub(org.0), xs.1.saturating_sub(org.0)),
        (ys.0.saturating_sub(org.1), ys.1.saturating_sub(org.1)),
    );
    let area = |c: &Canvas| ((xs.0.max(0), xs.1.min(c.w)), (ys.0.max(0), ys.1.min(c.h)));
    match ch {
        b'E' | b'M' => {
            if let (Some(Shape::Polyline(_)), true) = (&o.shape, pts.len() >= 2) {
                let tiles: Vec<(i32, i32)> = pts.iter().map(|p| cell(p.0, p.1)).collect();
                match path_line(tiles[0], &tiles[1..]) {
                    Ok((from, to, moved)) => {
                        c.lines.push(Line {
                            enemy: ch == b'E',
                            from,
                            to,
                            width: 1,
                            speed: None,
                        });
                        return Ok(format!(", moves along its polyline{}", if moved { " (starting at one end)" } else { "" }));
                    }
                    Err(m) => {
                        c.put(centre.0, centre.1, ch);
                        return Err(format!("polyline not used as a path ({m}); placed as `{}` on the grid", ch as char));
                    }
                }
            }
            if ch == b'M' {
                let width = ((ow / tw).round() as i32).clamp(1, 32);
                for i in 0..width {
                    c.put(xs.0.saturating_add(i), centre.1, b'M');
                }
            } else {
                c.put(centre.0, centre.1, b'E');
            }
            Ok(String::new())
        }
        b'#' | b'=' | b'H' | b'^' | b'~' | b'|' => {
            let mut placed = 0usize;
            match &o.shape {
                Some(Shape::Point) => {
                    c.put(centre.0, centre.1, ch);
                    placed = 1;
                }
                Some(Shape::Polyline(_)) => {
                    let step = tw.min(th) / 4.0;
                    for seg in pts.windows(2) {
                        let (p, q) = (seg[0], seg[1]);
                        let len = ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt();
                        let n = ((len / step).ceil() as usize).clamp(1, 1 << 16);
                        for k in 0..=n {
                            let t = k as f64 / n as f64;
                            let (tx, ty) = cell(p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                            if tx >= 0 && ty >= 0 && tx < c.w && ty < c.h {
                                c.put(tx, ty, ch);
                                placed += 1;
                            }
                        }
                    }
                }
                Some(Shape::Polygon(_)) | Some(Shape::Ellipse) => {
                    let ((x0, x1), (y0, y1)) = area(c);
                    let (rx, ry) = (ow / 2.0, oh / 2.0);
                    let (ex, ey) = (x + rx, top + ry);
                    for ty in y0..y1 {
                        for tx in x0..x1 {
                            let p = ((tx + org.0) as f64 * tw + tw / 2.0, (ty + org.1) as f64 * th + th / 2.0);
                            let hit = match &o.shape {
                                Some(Shape::Polygon(_)) => inside_poly(p, &pts),
                                _ => rx > 0.0 && ry > 0.0 && ((p.0 - ex) / rx).powi(2) + ((p.1 - ey) / ry).powi(2) <= 1.0,
                            };
                            if hit {
                                c.put(tx, ty, ch);
                                placed += 1;
                            }
                        }
                    }
                }
                _ => placed = c.fill(xs, ys, ch),
            }
            if placed == 0 {
                c.put(centre.0, centre.1, ch);
            }
            Ok(", fills its shape".into())
        }
        _ => {
            c.put(centre.0, centre.1, ch);
            Ok(String::new())
        }
    }
}

fn object_layer(c: &mut Canvas, map: &Map, f: &Flat, objs: &[Obj], org: (i32, i32)) {
    if let Some(d) = &f.decor {
        c.note(format!("object layer `{}` ignored: decorative name (`{d}`)", f.label));
        return;
    }
    for o in objs {
        let label = o
            .name
            .clone()
            .or_else(|| o.class.clone())
            .map(|n| format!("`{n}`"))
            .unwrap_or_else(|| "unnamed objects".to_string());
        if o.template.is_some() && o.name.is_none() && o.class.is_none() && o.gid.is_none() && prop(&o.props, "ledge").is_none() {
            c.count(
                format!(
                    "object layer `{}`: object from template `{}` has nothing to map: x{{n}}",
                    f.label,
                    o.template.as_deref().unwrap_or("")
                ),
                1,
            );
        }
        let Some((ch, why)) = resolve_obj(c, map, f, o) else {
            c.count(
                format!(
                    "object layer `{}`: {label} ignored: no `ledge` property, and name, class and layer say nothing: x{{n}}",
                    f.label
                ),
                1,
            );
            continue;
        };
        if ch == b'.' {
            c.count(format!("object layer `{}`: {label} left out ({why}): x{{n}}", f.label), 1);
            continue;
        }
        if o.rotation != 0.0 {
            c.count(format!("object layer `{}`: {label} is rotated; rotation ignored: x{{n}}", f.label), 1);
        }
        match place_obj(c, map, f, o, ch, org) {
            Ok(how) => c.count(format!("object layer `{}`: {label} -> `{}` ({why}){how}: x{{n}}", f.label, ch as char), 1),
            Err(m) => c.note(format!("object layer `{}`: {label} #{} -> `{}` ({why}): {m}", f.label, o.id, ch as char)),
        }
    }
}

fn bounds(layers: &[Layer], b: &mut Option<(i32, i32, i32, i32)>) {
    for l in layers {
        match &l.kind {
            Kind::Tiles(chunks) => {
                for ch in chunks.iter().filter(|ch| ch.gids.iter().any(|g| *g != 0)) {
                    let r = (ch.x, ch.y, ch.x + ch.w, ch.y + ch.h);
                    *b = Some(match *b {
                        Some(o) => (o.0.min(r.0), o.1.min(r.1), o.2.max(r.2), o.3.max(r.3)),
                        None => r,
                    });
                }
            }
            Kind::Group(kids) => bounds(kids, b),
            _ => {}
        }
    }
}

fn convert(mut map: Map, pre: Vec<String>, stem: Option<&str>) -> Result<Imported, String> {
    if !(map.tw >= 1.0 && map.th >= 1.0) {
        return Err(format!(
            "the map's tile size is {}x{} px; expected positive `tilewidth` and `tileheight`",
            map.tw, map.th
        ));
    }
    map.tilesets.sort_by_key(|t| t.firstgid);
    let (org, w, h) = if map.infinite {
        let mut b = None;
        bounds(&map.layers, &mut b);
        let Some((x0, y0, x1, y1)) = b else {
            return Err("the infinite Tiled map has no tiles, so its size is unknown".into());
        };
        ((x0, y0), x1 - x0, y1 - y0)
    } else {
        ((0, 0), map.w, map.h)
    };
    let mut c = Canvas::new(w, h)?;
    let mut front = vec![format!(
        "Tiled map: {w}x{h} tiles of {}x{} px{}",
        fmt_num(map.tw),
        fmt_num(map.th),
        if map.infinite {
            format!(
                " (infinite map: the used chunks span tiles {},{} to {},{})",
                org.0,
                org.1,
                org.0 + w - 1,
                org.1 + h - 1
            )
        } else {
            String::new()
        }
    )];
    if map.tw != map.th {
        front.push("tiles are not square; each Tiled tile became one Ledge tile".into());
    }
    front.extend(pre);
    let mut flats = Vec::new();
    flatten(&map.layers, None, &mut flats);
    let mut unknown = Vec::new();
    for f in &flats {
        match &f.layer.kind {
            Kind::Tiles(chunks) => tile_layer(&mut c, &map, f, chunks, org, &mut unknown),
            Kind::Objects(objs) => object_layer(&mut c, &map, f, objs, org),
            Kind::Image => c.note(format!("image layer `{}` ignored", f.label)),
            Kind::Other(t) => c.note(format!("layer `{}` of type `{t}` ignored", f.label)),
            Kind::Group(_) => {}
        }
    }
    c.guess_solid(unknown);
    let props = map.props.clone();
    let get = move |k: &str| prop(&props, k).map(String::from);
    let mode = settings(&mut c, &get, "map property");
    let name = prop(&map.props, "name")
        .map(String::from)
        .filter(|n| !n.trim().is_empty())
        .or_else(|| stem.map(String::from));
    c.finish(name, mode, front)
}

pub(crate) fn import_json(text: &str, loader: Loader, stem: Option<&str>) -> Result<Imported, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    match js(&v, "type") {
        Some("tileset") => return Err("this is a Tiled tileset, not a map; import the map that uses it".into()),
        Some("template") => return Err("this is a Tiled object template, not a map".into()),
        _ => {}
    }
    if v.get("layers").is_none() || v.get("tilewidth").is_none() {
        return Err("not a Tiled JSON map: expected `layers` and `tilewidth`".into());
    }
    let mut r = Reader::new(loader);
    let map = r.map_json(&v)?;
    convert(map, r.notes, stem)
}

pub(crate) fn import_tmx(text: &str, loader: Loader, stem: Option<&str>) -> Result<Imported, String> {
    let root = xml::parse(text)?;
    let mut r = Reader::new(loader);
    let map = r.map_tmx(&root)?;
    convert(map, r.notes, stem)
}
