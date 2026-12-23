use super::text::{parse, Doc, Section, V};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Xf {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Xf {
    pub const ID: Xf = Xf { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    pub fn apply(&self, p: (f64, f64)) -> (f64, f64) {
        (self.a * p.0 + self.c * p.1 + self.tx, self.b * p.0 + self.d * p.1 + self.ty)
    }

    pub fn mul(&self, o: &Xf) -> Xf {
        Xf {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            tx: self.a * o.tx + self.c * o.ty + self.tx,
            ty: self.b * o.tx + self.d * o.ty + self.ty,
        }
    }

    pub fn inverse(&self) -> Xf {
        let det = self.a * self.d - self.b * self.c;
        if det == 0.0 {
            return Xf::ID;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Xf { a, b, c, d, tx: -(a * self.tx + c * self.ty), ty: -(b * self.tx + d * self.ty) }
    }

    pub fn scale_x(&self) -> f64 {
        (self.a * self.a + self.b * self.b).sqrt()
    }

    pub fn scale_y(&self) -> f64 {
        (self.c * self.c + self.d * self.d).sqrt()
    }

    pub fn rotated(&self) -> bool {
        self.b.abs() > 1e-6 || self.c.abs() > 1e-6
    }
}

pub(crate) fn sin_cos(x: f64) -> (f64, f64) {
    let tau = 6.283_185_307_179_586;
    let mut r = x - (x / tau).round() * tau;
    let mut flip = 1.0;
    if r > 1.570_796_326_794_896_6 {
        r = 3.141_592_653_589_793 - r;
        flip = -1.0;
    } else if r < -1.570_796_326_794_896_6 {
        r = -3.141_592_653_589_793 - r;
        flip = -1.0;
    }
    let r2 = r * r;
    let mut s = r;
    let mut term = r;
    let mut c = 1.0;
    let mut cterm = 1.0;
    for k in 1..12 {
        let k = k as f64;
        term *= -r2 / ((2.0 * k) * (2.0 * k + 1.0));
        s += term;
        cterm *= -r2 / ((2.0 * k - 1.0) * (2.0 * k));
        c += cterm;
    }
    (s, c * flip)
}

pub(crate) struct Res {
    pub path: PathBuf,
    pub text: String,
    pub doc: Doc,
}

impl Res {
    pub fn ext_path(&self, id: &str) -> Option<String> {
        self.doc.ext(id).and_then(|s| s.attr_str("path")).map(String::from)
    }

    pub fn file_name(&self) -> String {
        self.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

pub(crate) struct Ctx {
    pub root: Option<PathBuf>,
    pub project: Option<Doc>,
    cache: RefCell<HashMap<PathBuf, Option<Rc<Res>>>>,
    pub missing: RefCell<Vec<String>>,
}

pub(crate) fn find_project(start: &Path) -> Option<PathBuf> {
    let mut d = start.to_path_buf();
    for _ in 0..12 {
        if d.join("project.godot").is_file() {
            return Some(d);
        }
        if !d.pop() {
            break;
        }
    }
    None
}

impl Ctx {
    pub fn new(scene: &Path) -> Ctx {
        let dir = scene.parent().map(Path::to_path_buf).unwrap_or_default();
        let root = find_project(&dir);
        let project = root.as_ref().and_then(|r| std::fs::read_to_string(r.join("project.godot")).ok()).and_then(|t| parse(&t).ok());
        Ctx { root, project, cache: RefCell::new(HashMap::new()), missing: RefCell::new(Vec::new()) }
    }

    pub fn setting(&self, section: &str, key: &str) -> Option<V> {
        self.project.as_ref().and_then(|d| d.setting(section, key)).cloned()
    }

    pub fn resolve(&self, from: &Path, p: &str) -> PathBuf {
        let p = p.replace('\\', "/");
        if let Some(rel) = p.strip_prefix("res://") {
            match &self.root {
                Some(r) => return r.join(rel),
                None => {
                    let base = from.parent().map(Path::to_path_buf).unwrap_or_default();
                    let direct = base.join(rel);
                    if direct.exists() {
                        return direct;
                    }
                    let name = Path::new(rel).file_name().map(|n| n.to_os_string()).unwrap_or_default();
                    return base.join(name);
                }
            }
        }
        from.parent().map(Path::to_path_buf).unwrap_or_default().join(p)
    }

    pub fn res_path(&self, p: &Path) -> String {
        match &self.root {
            Some(r) => match p.strip_prefix(r) {
                Ok(rel) => format!("res://{}", rel.to_string_lossy().replace('\\', "/")),
                Err(_) => p.to_string_lossy().into_owned(),
            },
            None => p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    pub fn load(&self, p: &Path) -> Option<Rc<Res>> {
        if let Some(r) = self.cache.borrow().get(p) {
            return r.clone();
        }
        let r = match std::fs::read_to_string(p) {
            Ok(t) => match parse(&t) {
                Ok(doc) => Some(Rc::new(Res { path: p.to_path_buf(), text: t, doc })),
                Err(e) => {
                    self.missing.borrow_mut().push(format!("{} could not be read: {e}", self.res_path(p)));
                    None
                }
            },
            Err(_) => {
                self.missing.borrow_mut().push(format!("{} is missing", self.res_path(p)));
                None
            }
        };
        self.cache.borrow_mut().insert(p.to_path_buf(), r.clone());
        r
    }

    pub fn load_ref(&self, file: &Rc<Res>, v: &V) -> Option<(Rc<Res>, Option<usize>)> {
        let (ext, id) = v.res()?;
        if ext {
            let path = file.ext_path(id)?;
            let full = self.resolve(&file.path, &path);
            Some((self.load(&full)?, None))
        } else {
            let idx = file.doc.sections.iter().position(|s| s.tag == "sub_resource" && s.attr_str("id") == Some(id))?;
            Some((file.clone(), Some(idx)))
        }
    }

    pub fn resource_section<'r>(&self, r: &'r Res, idx: Option<usize>) -> Option<&'r Section> {
        match idx {
            Some(i) => r.doc.sections.get(i),
            None => r.doc.resource(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct PropRef {
    pub key: String,
    pub val: V,
    pub file: Rc<Res>,
    pub rank: i32,
}

pub(crate) struct GNode {
    pub path: String,
    pub name: String,
    pub ty: String,
    pub props: Vec<PropRef>,
    pub groups: Vec<String>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub file: Rc<Res>,
    pub depth: usize,
    pub instance: Option<PathBuf>,
    pub inst_file: Option<Rc<Res>>,
    pub top_section: Option<usize>,
    pub xf: Xf,
    pub local: Xf,
    pub ui: bool,
    pub extra: bool,
}

impl GNode {
    pub fn prop(&self, k: &str) -> Option<&PropRef> {
        let mut best: Option<&PropRef> = None;
        for p in &self.props {
            if p.key == k && best.is_none_or(|b| p.rank >= b.rank) {
                best = Some(p);
            }
        }
        best
    }

    pub fn val(&self, k: &str) -> Option<&V> {
        self.prop(k).map(|p| &p.val)
    }

    pub fn is_2d(&self) -> bool {
        let t = self.ty.as_str();
        t.is_empty() || t.ends_with("2D") || matches!(t, "TileMapLayer" | "TileMap" | "Parallax2D")
    }

    pub fn script(&self) -> Option<(Rc<Res>, String)> {
        let p = self.prop("script")?;
        let (ext, id) = p.val.res()?;
        if !ext {
            return None;
        }
        Some((p.file.clone(), p.file.ext_path(id)?))
    }
}

pub(crate) struct Tree {
    pub nodes: Vec<GNode>,
    by_path: HashMap<String, usize>,
}

fn join(a: &str, b: &str) -> String {
    if a.is_empty() {
        b.to_string()
    } else if b.is_empty() {
        a.to_string()
    } else {
        format!("{a}/{b}")
    }
}

fn local_xf(n: &GNode) -> Xf {
    if let Some(t) = n.val("transform").and_then(|v| v.args("Transform2D")) {
        let f: Vec<f64> = t.iter().filter_map(|v| v.num()).collect();
        if f.len() == 6 {
            return Xf { a: f[0], b: f[1], c: f[2], d: f[3], tx: f[4], ty: f[5] };
        }
    }
    let (px, py) = n.val("position").and_then(|v| v.vec2()).unwrap_or((0.0, 0.0));
    let rot = n.val("rotation").and_then(|v| v.num()).unwrap_or(0.0);
    let (sx, sy) = n.val("scale").and_then(|v| v.vec2()).unwrap_or((1.0, 1.0));
    let (s, c) = if rot == 0.0 { (0.0, 1.0) } else { sin_cos(rot) };
    Xf { a: c * sx, b: s * sx, c: -s * sy, d: c * sy, tx: px, ty: py }
}

impl Tree {
    pub fn get(&self, path: &str) -> Option<usize> {
        self.by_path.get(path).copied()
    }

    pub fn build(ctx: &Ctx, top: &Rc<Res>) -> Tree {
        let mut t = Tree { nodes: Vec::new(), by_path: HashMap::new() };
        t.expand(ctx, top, None, "", 0, 0);
        t.finish();
        t
    }

    pub fn finish(&mut self) {
        for i in 0..self.nodes.len() {
            let local = local_xf(&self.nodes[i]);
            let (pxf, pui) = match self.nodes[i].parent {
                Some(p) => {
                    let pn = &self.nodes[p];
                    (if pn.is_2d() { pn.xf } else { Xf::ID }, pn.ui || matches!(pn.ty.as_str(), "CanvasLayer" | "ParallaxBackground") || pn.ty.ends_with("Container") || pn.ty == "Control")
                }
                None => (Xf::ID, false),
            };
            let n = &mut self.nodes[i];
            n.local = local;
            n.xf = if n.is_2d() && n.parent.is_some() { pxf.mul(&local) } else { Xf::ID };
            n.ui = pui;
        }
    }

    fn add(&mut self, n: GNode) -> usize {
        let i = self.nodes.len();
        if let Some(p) = n.parent {
            self.nodes[p].children.push(i);
        }
        self.by_path.insert(n.path.clone(), i);
        self.nodes.push(n);
        i
    }

    pub fn expand(&mut self, ctx: &Ctx, file: &Rc<Res>, into: Option<usize>, prefix: &str, depth: usize, rank: i32) -> Option<usize> {
        if depth > 8 {
            return into;
        }
        let mut root_idx = into;
        for (si, sec) in file.doc.sections.iter().enumerate() {
            if sec.tag != "node" {
                continue;
            }
            let name = sec.attr_str("name").unwrap_or("").to_string();
            let parent = sec.attr_str("parent").map(String::from);
            let groups: Vec<String> = sec.attr("groups").map(|g| g.items().iter().filter_map(|v| v.str().map(String::from)).collect()).unwrap_or_default();
            let props: Vec<PropRef> = sec.props.iter().map(|p| PropRef { key: p.key.clone(), val: p.val.clone(), file: file.clone(), rank }).collect();
            let inst = sec.attr("instance").and_then(|v| v.res()).filter(|r| r.0).and_then(|r| file.ext_path(r.1));
            let ty = sec.attr_str("type").unwrap_or("").to_string();
            let idx = match parent {
                None => {
                    match root_idx {
                        Some(r) => {
                            let n = &mut self.nodes[r];
                            if n.ty.is_empty() {
                                n.ty = ty.clone();
                            }
                            n.props.extend(props);
                            n.groups.extend(groups);
                            r
                        }
                        None => {
                            let r = self.add(GNode {
                                path: String::new(),
                                name: name.clone(),
                                ty: ty.clone(),
                                props,
                                groups,
                                parent: None,
                                children: Vec::new(),
                                file: file.clone(),
                                depth,
                                instance: None,
                                inst_file: None,
                                top_section: if depth == 0 { Some(si) } else { None },
                                xf: Xf::ID,
                                local: Xf::ID,
                                ui: false,
                                extra: false,
                            });
                            root_idx = Some(r);
                            r
                        }
                    }
                }
                Some(par) => {
                    let Some(r) = root_idx else { continue };
                    let ppath = if par == "." { prefix.to_string() } else { join(prefix, &par) };
                    let full = join(&ppath, &name);
                    if let Some(existing) = self.by_path.get(&full).copied() {
                        let n = &mut self.nodes[existing];
                        n.props.extend(props);
                        n.groups.extend(groups);
                        if n.ty.is_empty() {
                            n.ty = ty.clone();
                        }
                        if depth == 0 && n.top_section.is_none() {
                            n.top_section = Some(si);
                        }
                        continue;
                    }
                    let p = self.by_path.get(&ppath).copied().unwrap_or(r);
                    self.add(GNode {
                        path: full,
                        name: name.clone(),
                        ty: ty.clone(),
                        props,
                        groups,
                        parent: Some(p),
                        children: Vec::new(),
                        file: file.clone(),
                        depth,
                        instance: None,
                        inst_file: None,
                        top_section: if depth == 0 { Some(si) } else { None },
                        xf: Xf::ID,
                        local: Xf::ID,
                        ui: false,
                        extra: false,
                    })
                }
            };
            if let Some(ip) = inst {
                let full = ctx.resolve(&file.path, &ip);
                self.nodes[idx].instance = Some(full.clone());
                if let Some(sub) = ctx.load(&full) {
                    self.nodes[idx].inst_file = Some(sub.clone());
                    let path = self.nodes[idx].path.clone();
                    self.expand(ctx, &sub, Some(idx), &path, depth + 1, rank - 1);
                }
            }
        }
        root_idx
    }

    pub fn graft(&mut self, ctx: &Ctx, outer: &Rc<Res>, inst_path: &str) -> Vec<usize> {
        let mut added = Vec::new();
        let Some(root) = self.get("") else { return added };
        for sec in outer.doc.sections.iter() {
            if sec.tag != "node" || sec.attr_str("parent") != Some(inst_path) {
                continue;
            }
            let name = sec.attr_str("name").unwrap_or("").to_string();
            if self.by_path.contains_key(&name) {
                continue;
            }
            let props: Vec<PropRef> = sec.props.iter().map(|p| PropRef { key: p.key.clone(), val: p.val.clone(), file: outer.clone(), rank: 1 }).collect();
            let groups: Vec<String> = sec.attr("groups").map(|g| g.items().iter().filter_map(|v| v.str().map(String::from)).collect()).unwrap_or_default();
            let idx = self.add(GNode {
                path: name.clone(),
                name: name.clone(),
                ty: sec.attr_str("type").unwrap_or("").to_string(),
                props,
                groups,
                parent: Some(root),
                children: Vec::new(),
                file: outer.clone(),
                depth: 1,
                instance: None,
                inst_file: None,
                top_section: None,
                xf: Xf::ID,
                local: Xf::ID,
                ui: false,
                extra: true,
            });
            added.push(idx);
            if let Some(ip) = sec.attr("instance").and_then(|v| v.res()).filter(|r| r.0).and_then(|r| outer.ext_path(r.1)) {
                let full = ctx.resolve(&outer.path, &ip);
                self.nodes[idx].instance = Some(full.clone());
                if let Some(sub) = ctx.load(&full) {
                    self.nodes[idx].inst_file = Some(sub.clone());
                    self.expand(ctx, &sub, Some(idx), &name, 2, -2);
                }
            }
        }
        let start = added.first().copied().unwrap_or(self.nodes.len());
        let mut all = added.clone();
        all.extend(start..self.nodes.len());
        all.sort();
        all.dedup();
        all
    }

    pub fn descendants(&self, i: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut st = vec![i];
        while let Some(n) = st.pop() {
            for &c in self.nodes[n].children.iter().rev() {
                out.push(c);
                st.push(c);
            }
        }
        out
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Shape {
    Rect(f64, f64),
    Circle(f64),
    Capsule(f64, f64),
    Poly(Vec<(f64, f64)>),
    Segment((f64, f64), (f64, f64)),
}

#[derive(Clone, Debug)]
pub(crate) struct WorldShape {
    pub poly: Vec<(f64, f64)>,
    pub one_way: bool,
    pub disabled: bool,
}

impl WorldShape {
    pub fn bbox(&self) -> (f64, f64, f64, f64) {
        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &self.poly {
            b.0 = b.0.min(p.0);
            b.1 = b.1.min(p.1);
            b.2 = b.2.max(p.0);
            b.3 = b.3.max(p.1);
        }
        b
    }
}

pub(crate) fn shape_poly(s: &Shape) -> Vec<(f64, f64)> {
    match s {
        Shape::Rect(w, h) => vec![(-w / 2.0, -h / 2.0), (w / 2.0, -h / 2.0), (w / 2.0, h / 2.0), (-w / 2.0, h / 2.0)],
        Shape::Circle(r) => (0..16).map(|k| {
            let (s, c) = sin_cos(k as f64 * 0.392_699_081_698_724_14);
            (c * r, s * r)
        }).collect(),
        Shape::Capsule(r, h) => {
            let hh = (h / 2.0 - r).max(0.0);
            let mut v = Vec::new();
            for k in 0..=8 {
                let (s, c) = sin_cos(3.141_592_653_589_793 + k as f64 * 0.392_699_081_698_724_14);
                v.push((c * r, s * r - hh));
            }
            for k in 0..=8 {
                let (s, c) = sin_cos(k as f64 * 0.392_699_081_698_724_14);
                v.push((c * r, s * r + hh));
            }
            v
        }
        Shape::Poly(p) => p.clone(),
        Shape::Segment(a, b) => vec![*a, *b, (b.0, b.1 + 1.0), (a.0, a.1 + 1.0)],
    }
}

pub(crate) fn read_shape(ctx: &Ctx, file: &Rc<Res>, v: &V) -> Option<Shape> {
    let (r, idx) = ctx.load_ref(file, v)?;
    let sec = ctx.resource_section(&r, idx)?;
    let ty = sec.attr_str("type").map(String::from).or_else(|| r.doc.head().and_then(|h| h.attr_str("type")).map(String::from))?;
    match ty.as_str() {
        "RectangleShape2D" => {
            let (w, h) = sec.prop("size").and_then(|v| v.vec2()).or_else(|| sec.prop("extents").and_then(|v| v.vec2()).map(|e| (e.0 * 2.0, e.1 * 2.0))).unwrap_or((20.0, 20.0));
            Some(Shape::Rect(w, h))
        }
        "CircleShape2D" => Some(Shape::Circle(sec.prop("radius").and_then(|v| v.num()).unwrap_or(10.0))),
        "CapsuleShape2D" => {
            let r = sec.prop("radius").and_then(|v| v.num()).unwrap_or(10.0);
            let h = sec.prop("height").and_then(|v| v.num()).unwrap_or(30.0);
            Some(Shape::Capsule(r, h.max(2.0 * r)))
        }
        "ConvexPolygonShape2D" | "ConcavePolygonShape2D" => {
            let pts = sec.prop("points").or_else(|| sec.prop("segments")).map(|v| v.points()).unwrap_or_default();
            if pts.len() >= 3 {
                Some(Shape::Poly(pts))
            } else {
                None
            }
        }
        "SegmentShape2D" => {
            let a = sec.prop("a").and_then(|v| v.vec2()).unwrap_or((0.0, 0.0));
            let b = sec.prop("b").and_then(|v| v.vec2()).unwrap_or((0.0, 10.0));
            Some(Shape::Segment(a, b))
        }
        "WorldBoundaryShape2D" => None,
        _ => None,
    }
}

impl Tree {
    pub fn shapes(&self, ctx: &Ctx, i: usize, stop_at_bodies: bool) -> Vec<WorldShape> {
        let mut out = Vec::new();
        let mut st: Vec<usize> = self.nodes[i].children.clone();
        while let Some(c) = st.pop() {
            let n = &self.nodes[c];
            let body = n.ty.ends_with("Body2D") || n.ty == "Area2D";
            if stop_at_bodies && body {
                continue;
            }
            let disabled = n.val("disabled").map(|v| v.truthy()).unwrap_or(false);
            let one_way = n.val("one_way_collision").map(|v| v.truthy()).unwrap_or(false);
            if n.ty == "CollisionShape2D" {
                if let Some(p) = n.prop("shape") {
                    if let Some(s) = read_shape(ctx, &p.file, &p.val) {
                        let poly = shape_poly(&s).into_iter().map(|q| n.xf.apply(q)).collect();
                        out.push(WorldShape { poly, one_way, disabled });
                    }
                }
            } else if n.ty == "CollisionPolygon2D" {
                let pts = n.val("polygon").map(|v| v.points()).unwrap_or_default();
                if pts.len() >= 3 {
                    out.push(WorldShape { poly: pts.into_iter().map(|q| n.xf.apply(q)).collect(), one_way, disabled });
                }
            }
            st.extend(n.children.iter().copied());
        }
        out
    }
}

pub(crate) fn inside(poly: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut c = false;
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

pub(crate) fn coverage(poly: &[(f64, f64)], x0: f64, y0: f64, w: f64, h: f64, n: usize) -> usize {
    let mut k = 0;
    for j in 0..n {
        for i in 0..n {
            let p = (x0 + (i as f64 + 0.5) * w / n as f64, y0 + (j as f64 + 0.5) * h / n as f64);
            if inside(poly, p) {
                k += 1;
            }
        }
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trig() {
        for k in -40..40 {
            let x = k as f64 * 0.37;
            let (s, c) = sin_cos(x);
            assert!((s - x.sin()).abs() < 1e-12, "{x}");
            assert!((c - x.cos()).abs() < 1e-12, "{x}");
        }
    }

    #[test]
    fn xf() {
        let a = Xf { a: 2.0, b: 0.0, c: 0.0, d: 2.0, tx: 10.0, ty: 5.0 };
        let p = a.apply((1.0, 1.0));
        assert_eq!(p, (12.0, 7.0));
        assert_eq!(a.inverse().apply(p), (1.0, 1.0));
        assert!(inside(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)], (1.0, 1.0)));
        assert_eq!(coverage(&[(0.0, 2.0), (4.0, 2.0), (4.0, 4.0), (0.0, 4.0)], 0.0, 0.0, 4.0, 4.0, 4), 8);
    }
}
