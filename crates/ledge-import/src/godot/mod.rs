mod export;
mod report;
mod scene;
mod script;
mod text;
mod tiles;

pub use export::export;
pub use report::{label, report_json, report_text, status, units_line};

use crate::grid::{Canvas, Line};
use crate::names::{explicit, guess, mode_value, words};
use crate::Imported;
use ledge_core::level::fmt_num;
use scene::{coverage, Ctx, Res, Tree, WorldShape, Xf};
use script::{rise_px, Script};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use text::V;
use tiles::{Cell, Enc, Kind, TileSet};

#[derive(Clone, Debug, Default)]
pub struct GodotOptions {
    pub mode: Option<String>,
    pub goal: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct GodotUnits {
    pub scene: String,
    pub cell: (f64, f64),
    pub origin: (f64, f64),
    pub layer: Option<String>,
    pub layer_cell: Option<(i32, i32)>,
    pub ticks: f64,
    pub gravity: f64,
    pub gravity_from: String,
    pub jump: Option<(String, f64)>,
    pub speed: Option<(String, f64)>,
    pub script: Option<String>,
    pub first_full: bool,
    pub rise: Option<f64>,
    pub air_jumps: u8,
    pub mode: String,
    pub objects: Vec<((i32, i32), String)>,
}

impl GodotUnits {
    pub fn px(&self, c: (i32, i32)) -> (f64, f64) {
        (self.origin.0 + (c.0 as f64 + 0.5) * self.cell.0, self.origin.1 + (c.1 as f64 + 0.5) * self.cell.1)
    }

    pub fn floor_px(&self, c: (i32, i32)) -> (f64, f64) {
        (self.origin.0 + (c.0 as f64 + 0.5) * self.cell.0, self.origin.1 + (c.1 as f64 + 1.0) * self.cell.1)
    }

    pub fn node_at(&self, c: (i32, i32)) -> Option<&str> {
        self.objects.iter().find(|o| o.0 == c).map(|o| o.1.as_str())
    }

    pub fn godot_cell(&self, c: (i32, i32)) -> Option<(i32, i32)> {
        self.layer_cell.map(|o| (o.0 + c.0, o.1 + c.1))
    }

    pub fn rise_for(&self, v: f64) -> f64 {
        rise_px(v.abs(), self.gravity, self.ticks, self.first_full)
    }

    pub fn velocity_for(&self, rise: f64) -> f64 {
        script::velocity_for(rise, self.gravity, self.ticks, self.first_full)
    }
}

pub struct GodotLevel {
    pub imported: Imported,
    pub units: GodotUnits,
    pub(crate) model: Model,
}

pub(crate) struct LayerInfo {
    pub name: String,
    pub node: usize,
    pub key: String,
    pub cells: Vec<Cell>,
    pub enc: Enc,
    pub ver: u16,
    pub ts: Rc<TileSet>,
    pub xf: Xf,
    pub kinds: Vec<Option<u8>>,
    pub editable: bool,
}

pub(crate) struct ObjInfo {
    pub ch: u8,
    pub cell: (i32, i32),
    pub nodes: Vec<usize>,
}

pub(crate) struct Model {
    pub tree: Tree,
    pub top: Rc<Res>,
    pub w: i32,
    pub min: (i32, i32),
    pub origin: (f64, f64),
    pub cell: (f64, f64),
    pub layers: Vec<LayerInfo>,
    pub primary: Option<usize>,
    pub body_terrain: Vec<bool>,
    pub contrib: HashMap<(i32, i32), Vec<(usize, usize)>>,
    pub objects: Vec<ObjInfo>,
    pub jump_name: Option<String>,
}

struct Ph {
    speed: Option<(String, f64)>,
    jump: Option<(String, f64)>,
    gravity: f64,
    gravity_from: String,
    ticks: f64,
    first_full: bool,
    air: u8,
    coyote: u8,
    buffer: u8,
    variable: bool,
    topdown: Option<(bool, String)>,
    script: Option<String>,
}

struct Scripts {
    cache: HashMap<PathBuf, Option<Rc<Script>>>,
}

impl Scripts {
    fn get(&mut self, ctx: &Ctx, from: &Rc<Res>, rel: &str) -> Option<Rc<Script>> {
        let p = ctx.resolve(&from.path, rel);
        if let Some(s) = self.cache.get(&p) {
            return s.clone();
        }
        let s = std::fs::read_to_string(&p).ok().map(|t| Rc::new(Script::parse(&ctx.res_path(&p), &t)));
        self.cache.insert(p, s.clone());
        s
    }

    fn of(&mut self, ctx: &Ctx, tree: &Tree, i: usize) -> Option<Rc<Script>> {
        let (f, rel) = tree.nodes[i].script()?;
        self.get(ctx, &f, &rel)
    }
}

fn reads_input(s: &Script) -> bool {
    s.has_word(&["input.", "_unhandled_input", "func _input", "is_action_pressed", "is_action_just_pressed", "get_axis(", "get_vector("])
}

fn hurts(s: &Script) -> bool {
    let low = s.text.to_ascii_lowercase();
    ["die(", "death", "kill", "hurt", "damage", "health", "lives", "game_over", "gameover", "respawn", "reload_current_scene", "change_scene", "take_hit", "on_hit"]
        .iter()
        .any(|w| low.contains(w))
}

fn same_path(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn is_container(t: &str) -> bool {
    matches!(t, "Node" | "Node2D" | "CanvasGroup" | "")
}

fn never_object(t: &str) -> bool {
    matches!(
        t,
        "CollisionShape2D"
            | "CollisionPolygon2D"
            | "Camera2D"
            | "AnimationPlayer"
            | "AnimationTree"
            | "Timer"
            | "AudioStreamPlayer"
            | "AudioStreamPlayer2D"
            | "PointLight2D"
            | "DirectionalLight2D"
            | "LightOccluder2D"
            | "GPUParticles2D"
            | "CPUParticles2D"
            | "RayCast2D"
            | "ShapeCast2D"
            | "VisibleOnScreenNotifier2D"
            | "VisibleOnScreenEnabler2D"
            | "Line2D"
            | "Polygon2D"
            | "NavigationRegion2D"
            | "NavigationAgent2D"
            | "NavigationObstacle2D"
            | "TileMap"
            | "TileMapLayer"
            | "CanvasLayer"
            | "ParallaxBackground"
            | "ParallaxLayer"
            | "Parallax2D"
            | "RemoteTransform2D"
            | "Skeleton2D"
            | "Bone2D"
            | "BackBufferCopy"
            | "WorldEnvironment"
            | "Label"
            | "Control"
            | "Marker3D"
            | "MeshInstance2D"
            | "MultiMeshInstance2D"
            | "Joint2D"
            | "PinJoint2D"
            | "DampedSpringJoint2D"
            | "GrooveJoint2D"
            | "TouchScreenButton"
            | "PhysicalBone2D"
            | "CanvasModulate"
            | "Path2D"
    )
}

fn body(t: &str) -> bool {
    t.ends_with("Body2D") || t == "Area2D"
}

struct Found {
    ch: u8,
    why: String,
}

struct Importer<'a> {
    ctx: &'a Ctx,
    tree: Tree,
    scripts: Scripts,
    notes: Vec<String>,
}

impl Importer<'_> {
    fn sources(&mut self, i: usize) -> Vec<(String, String)> {
        let n = &self.tree.nodes[i];
        let mut v = vec![(format!("name `{}`", n.name), n.name.clone())];
        for g in &n.groups {
            v.push((format!("group `{g}`"), g.clone()));
        }
        if let Some(p) = &n.instance {
            v.push((format!("scene `{}`", p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()), stem(p)));
            if let Some(f) = &n.inst_file {
                if let Some(r) = f.doc.find("node").next() {
                    if let Some(rn) = r.attr_str("name") {
                        v.push((format!("scene root `{rn}`"), rn.to_string()));
                    }
                }
            }
        }
        let tree = &self.tree;
        if let Some(sc) = self.scripts.of(self.ctx, tree, i) {
            if let Some(cn) = sc.class_name() {
                v.push((format!("class_name `{cn}`"), cn));
            }
            v.push((format!("script `{}`", sc.name.rsplit('/').next().unwrap_or("")), stem(Path::new(&sc.name))));
        }
        v
    }

    fn explicit(&self, i: usize) -> Option<Found> {
        let n = &self.tree.nodes[i];
        let v = n.val("metadata/ledge")?.str()?.to_string();
        match explicit(&v, "metadata") {
            Ok((ch, why)) => Some(Found { ch, why }),
            Err(_) => None,
        }
    }

    fn guess_actor(&mut self, i: usize, allow: &[u8]) -> Option<Found> {
        for (label, text) in self.sources(i) {
            if let Some((ch, w)) = guess(&text) {
                if allow.contains(&ch) {
                    return Some(Found { ch, why: format!("{label}, word `{w}`") });
                }
            }
        }
        None
    }

    fn classify(&mut self, i: usize) -> Option<Found> {
        let n = &self.tree.nodes[i];
        if n.ui || n.path.is_empty() {
            return None;
        }
        let ty = n.ty.clone();
        if never_object(&ty) {
            return None;
        }
        if let Some(f) = self.explicit(i) {
            return Some(f);
        }
        let actors = [b'@', b'G', b'o', b'k', b'D', b'E'];
        if body(&ty) || (ty.is_empty() && self.tree.nodes[i].instance.is_some()) {
            let all = [b'@', b'G', b'o', b'k', b'D', b'E', b'^', b'H', b'M'];
            if let Some(f) = self.guess_actor(i, &all) {
                return Some(f);
            }
            if ty == "CharacterBody2D" || ty == "RigidBody2D" || ty.is_empty() {
                if let Some(sc) = self.scripts.of(self.ctx, &self.tree, i) {
                    if reads_input(&sc) && ty != "RigidBody2D" {
                        return Some(Found { ch: b'@', why: format!("{ty} whose script {} reads input", sc.name) });
                    }
                }
            }
            if ty == "StaticBody2D" || ty == "AnimatableBody2D" {
                return Some(Found { ch: b'#', why: format!("{ty} collision") });
            }
            return None;
        }
        if is_container(&ty) && self.tree.nodes[i].instance.is_none() && !self.tree.nodes[i].children.is_empty() {
            let desc = self.tree.descendants(i);
            let busy = desc.iter().any(|&d| {
                let dn = &self.tree.nodes[d];
                !never_object(&dn.ty) && (body(&dn.ty) || dn.instance.is_some() || guess(&dn.name).is_some_and(|g| actors.contains(&g.0)))
            });
            if busy {
                return None;
            }
        }
        if matches!(ty.as_str(), "Node2D" | "Marker2D" | "Sprite2D" | "AnimatedSprite2D" | "Node" | "") {
            return self.guess_actor(i, &actors);
        }
        None
    }
}

fn first_line(sc: &Script, f: &dyn Fn(&str) -> bool) -> Option<usize> {
    sc.line_of(f)
}

fn enclosing_func(sc: &Script, line: usize) -> Option<String> {
    let lines: Vec<&str> = sc.text.lines().collect();
    for l in lines[..=line.min(lines.len().saturating_sub(1))].iter().rev() {
        let t = l.trim_start();
        if !l.starts_with(' ') && !l.starts_with('\t') {
            if let Some(r) = t.strip_prefix("func ").or_else(|| t.strip_prefix("static func ")) {
                return Some(r.split('(').next().unwrap_or("").trim().to_string());
            }
        }
    }
    None
}

fn physics(ctx: &Ctx, sc: Option<&Script>, node_props: &[(String, f64)], opts: &GodotOptions, motion_floating: bool, notes: &mut Vec<String>) -> Ph {
    let gravity_proj = ctx.setting("physics", "2d/default_gravity").and_then(|v| v.num()).unwrap_or(980.0);
    let gvec = ctx.setting("physics", "2d/default_gravity_vector").and_then(|v| v.vec2()).unwrap_or((0.0, 1.0));
    let ticks = ctx.setting("physics", "common/physics_ticks_per_second").and_then(|v| v.num()).filter(|t| *t > 0.0).unwrap_or(60.0);
    let mut env: HashMap<String, f64> = HashMap::new();
    env.insert("physics/2d/default_gravity".into(), gravity_proj * gvec.1);
    env.insert("physics/common/physics_ticks_per_second".into(), ticks);
    let mut ph = Ph {
        speed: None,
        jump: None,
        gravity: gravity_proj * gvec.1,
        gravity_from: if ctx.setting("physics", "2d/default_gravity").is_some() { "project.godot physics/2d/default_gravity".into() } else { "Godot's default gravity".into() },
        ticks,
        first_full: true,
        air: 0,
        coyote: 0,
        buffer: 1,
        variable: false,
        topdown: None,
        script: sc.map(|s| s.name.clone()),
    };
    if let Some(m) = &opts.mode {
        if let Some(mv) = mode_value(m) {
            ph.topdown = Some((mv == "topdown", "--mode".into()));
        }
    }
    let Some(sc) = sc else {
        if ph.topdown.is_none() && motion_floating {
            ph.topdown = Some((true, "the player's motion_mode is Floating".into()));
        }
        return ph;
    };
    for (k, v) in node_props {
        env.insert(k.clone(), *v);
    }
    let speed_names = ["SPEED", "WALK_SPEED", "RUN_SPEED", "MOVE_SPEED", "MAX_SPEED", "MAX_WALK_SPEED", "WALK_MAX_SPEED", "PLAYER_SPEED", "MOVEMENT_SPEED", "HORIZONTAL_SPEED", "VELOCITY", "MAX_VELOCITY"];
    let jump_names = ["JUMP_VELOCITY", "JUMP_SPEED", "JUMP_FORCE", "JUMP_POWER", "JUMP_IMPULSE", "JUMP_STRENGTH", "JUMP"];
    let pick = |names: &[&str], env: &HashMap<String, f64>| -> Option<(String, f64)> {
        for n in names {
            if let Some((k, v)) = node_props.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)) {
                return Some((k.clone(), *v));
            }
        }
        sc.find(names, env)
    };
    ph.speed = pick(&speed_names, &env).filter(|s| s.1.abs() > 0.0);
    ph.jump = pick(&jump_names, &env).filter(|s| s.1.abs() > 0.0);
    if ph.jump.is_none() {
        let h = sc.find(&["jump_height", "JUMP_HEIGHT", "max_jump_height"], &env);
        let t = sc.find(&["jump_time_to_peak", "time_to_peak", "JUMP_TIME_TO_PEAK", "jump_peak_time", "time_to_apex"], &env);
        if let (Some(h), Some(t)) = (h, t) {
            if t.1 > 0.0 {
                let v = 2.0 * h.1 / t.1;
                ph.jump = Some((format!("2*{}/{}", h.0, t.0), -v));
                ph.gravity = 2.0 * h.1 / (t.1 * t.1);
                ph.gravity_from = format!("{} and {} in {}", h.0, t.0, sc.name);
            }
        }
    }
    let uses_project_gravity = sc.has_word(&["get_gravity()", "default_gravity"]);
    if !uses_project_gravity && !ph.gravity_from.contains(" and ") {
        if let Some((k, g)) = sc.find(&["GRAVITY", "gravity", "jump_gravity", "GRAVITY_FORCE", "FALL_GRAVITY"], &env) {
            if g > 0.0 {
                ph.gravity = g;
                ph.gravity_from = format!("{k} in {}", sc.name);
            }
        }
    }
    if let Some((k, s)) = sc.find(&["gravity_scale", "GRAVITY_SCALE", "gravity_multiplier"], &env) {
        if s > 0.0 && s != 1.0 && uses_project_gravity {
            ph.gravity *= s;
            ph.gravity_from = format!("{} x {k} {}", ph.gravity_from, fmt_num(s));
        }
    }
    if sc.has_word(&["double_jump", "air_jump", "jump_count", "jumps_left", "max_jumps", "extra_jump", "jumps_remaining", "can_double", "jumps_made"]) {
        let n = sc.find(&["MAX_JUMPS", "max_jumps", "JUMP_COUNT", "MAX_JUMP_COUNT", "jump_count_max", "TOTAL_JUMPS"], &env).map(|v| v.1).filter(|v| *v >= 2.0 && *v <= 4.0);
        ph.air = n.map(|n| (n - 1.0) as u8).unwrap_or(1);
    }
    if sc.has_word(&["buffer"]) {
        ph.buffer = sc
            .find(&["JUMP_BUFFER", "jump_buffer", "JUMP_BUFFER_TIME", "jump_buffer_time", "BUFFER_TIME", "buffer_time", "JUMP_BUFFER_FRAMES", "jump_buffer_frames"], &env)
            .map(|(k, v)| if k.to_ascii_lowercase().contains("frame") { v.round() } else { (v * 60.0).round() })
            .filter(|v| *v >= 1.0 && *v <= 30.0)
            .map(|v| v as u8)
            .unwrap_or(6);
    }
    ph.variable = sc.has_word(&["is_action_just_released", "is_action_released", "jump_cut", "JUMP_CUT", "variable_jump", "short_hop", "jump_release"]);
    if sc.has_word(&["coyote"]) {
        ph.coyote = sc
            .find(&["COYOTE_TIME", "coyote_time", "COYOTE_FRAMES", "coyote_frames", "coyote_duration"], &env)
            .map(|(k, v)| if k.to_ascii_lowercase().contains("frame") { v.round() } else { (v * 60.0).round() })
            .filter(|v| *v >= 0.0 && *v <= 30.0)
            .map(|v| v as u8)
            .unwrap_or(6);
    }
    if let Some((jn, _)) = &ph.jump {
        let jn = jn.clone();
        let jl = first_line(sc, &|l: &str| l.contains("velocity.y =") && l.contains(jn.as_str()) || l.contains("velocity.y=") && l.contains(jn.as_str()));
        let gl = first_line(sc, &|l: &str| {
            (l.contains("velocity.y +=") || l.contains("velocity +=") || l.contains("velocity.y+=") || ((l.contains("velocity.y =") || l.contains("velocity.y=")) && (l.contains("gravity") || l.contains("delta"))))
                && !l.contains(jn.as_str())
        });
        if let (Some(mut jl), Some(gl)) = (jl, gl) {
            if let Some(f) = enclosing_func(sc, jl) {
                if f != "_physics_process" && f != "_process" {
                    let call = format!("{f}(");
                    if let Some(c) = first_line(sc, &|l: &str| l.contains(call.as_str()) && !l.trim_start().starts_with("func ")) {
                        jl = c;
                    }
                }
            }
            ph.first_full = gl < jl;
        }
    }
    if ph.topdown.is_none() {
        if motion_floating {
            ph.topdown = Some((true, "the player's motion_mode is Floating".into()));
        } else if ph.jump.is_some() || sc.has_word(&["jump", "gravity", "is_on_floor"]) {
            ph.topdown = Some((false, format!("{} jumps or falls", sc.name)));
        } else if sc.has_word(&["get_vector(", "ui_up", "move_up", "\"up\"", "ui_down", "move_down", "\"down\""]) {
            ph.topdown = Some((true, format!("{} moves in four directions with no gravity or jump", sc.name)));
        }
    }
    if ph.topdown.is_none() && ph.gravity == 0.0 {
        ph.topdown = Some((true, "the project's gravity is 0".into()));
    }
    let _ = notes;
    ph
}

fn grid_of(origin: (f64, f64), cell: (f64, f64), p: (f64, f64)) -> (i32, i32) {
    (((p.0 - origin.0) / cell.0).floor() as i32, ((p.1 - origin.1) / cell.1).floor() as i32)
}

fn fill_cells(origin: (f64, f64), cell: (f64, f64), shapes: &[WorldShape]) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    for s in shapes {
        if s.disabled || s.poly.len() < 3 {
            continue;
        }
        let (x0, y0, x1, y1) = s.bbox();
        let (gx0, gy0) = grid_of(origin, cell, (x0, y0));
        let (gx1, gy1) = grid_of(origin, cell, (x1, y1));
        if (gx1 - gx0) > 600 || (gy1 - gy0) > 600 {
            continue;
        }
        let mut any = false;
        for gy in gy0..=gy1 {
            for gx in gx0..=gx1 {
                let cx = origin.0 + gx as f64 * cell.0;
                let cy = origin.1 + gy as f64 * cell.1;
                if coverage(&s.poly, cx, cy, cell.0, cell.1, 4) >= 4 {
                    out.push((gx, gy));
                    any = true;
                }
            }
        }
        if !any {
            out.push(grid_of(origin, cell, ((x0 + x1) / 2.0, (y0 + y1) / 2.0)));
        }
    }
    out.sort();
    out.dedup();
    out
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn px(v: f64) -> String {
    fmt_num((v * 10.0).round() / 10.0)
}

struct Track {
    from: (f64, f64),
    to: (f64, f64),
    speed: Option<f64>,
    how: String,
}

fn anim_track(ctx: &Ctx, tree: &Tree, body: usize) -> Option<Track> {
    for (ai, an) in tree.nodes.iter().enumerate() {
        if an.ty != "AnimationPlayer" {
            continue;
        }
        let root_rel = an.val("root_node").and_then(|v| v.str()).unwrap_or("..").to_string();
        let ap_parent = an.parent?;
        let root = if root_rel == ".." { ap_parent } else if root_rel == "." { ai } else {
            let base = &tree.nodes[ap_parent].path;
            let p = if base.is_empty() { root_rel.trim_start_matches("../").to_string() } else { format!("{base}/{}", root_rel.trim_start_matches("../")) };
            tree.get(&p).unwrap_or(ap_parent)
        };
        let autoplay = an.val("autoplay").and_then(|v| v.str()).map(String::from);
        let mut libs: Vec<(Rc<Res>, V)> = Vec::new();
        for p in &an.props {
            if p.key == "libraries/" || p.key.starts_with("libraries/") {
                libs.push((p.file.clone(), p.val.clone()));
            } else if p.key == "libraries" {
                if let V::Dict(d) = &p.val {
                    for (_, v) in d {
                        libs.push((p.file.clone(), v.clone()));
                    }
                }
            }
        }
        let mut anims: Vec<(String, Rc<Res>, usize)> = Vec::new();
        for (f, v) in &libs {
            let Some((lr, li)) = ctx.load_ref(f, v) else { continue };
            let Some(lsec) = ctx.resource_section(&lr, li) else { continue };
            let Some(V::Dict(d)) = lsec.prop("_data") else { continue };
            for (k, av) in d {
                let name = k.str().unwrap_or("").to_string();
                if let Some((ar, Some(aidx))) = ctx.load_ref(&lr, av) {
                    anims.push((name, ar, aidx));
                }
            }
        }
        anims.sort_by_key(|a| if Some(&a.0) == autoplay.as_ref() { 0 } else { 1 });
        for (name, ar, aidx) in anims {
            let sec = &ar.doc.sections[aidx];
            let length = sec.prop("length").and_then(|v| v.num()).unwrap_or(1.0);
            let mut t = 0;
            while let Some(path) = sec.prop(&format!("tracks/{t}/path")).and_then(|v| v.str()) {
                let (node_part, prop) = path.split_once(':').unwrap_or((path, ""));
                let target = if node_part == "." || node_part.is_empty() {
                    Some(root)
                } else {
                    let base = &tree.nodes[root].path;
                    tree.get(&if base.is_empty() { node_part.to_string() } else { format!("{base}/{node_part}") })
                };
                if target == Some(body) && (prop == "position" || prop == "global_position") {
                    let keys = sec.prop(&format!("tracks/{t}/keys"))?;
                    let times = keys.get("times").map(|v| v.floats()).unwrap_or_default();
                    let vals: Vec<(f64, f64)> = keys.get("values").map(|v| v.items().iter().filter_map(|x| x.vec2()).collect()).unwrap_or_default();
                    if vals.len() < 2 || times.len() != vals.len() {
                        t += 1;
                        continue;
                    }
                    let mut pts: Vec<(f64, (f64, f64))> = Vec::new();
                    for k in 0..vals.len() {
                        let next = times.get(k + 1).copied().unwrap_or(f64::MAX);
                        if next - times[k] < 0.05 {
                            continue;
                        }
                        pts.push((times[k], vals[k]));
                    }
                    if pts.len() < 2 {
                        t += 1;
                        continue;
                    }
                    let parent_xf = tree.nodes[body].parent.map(|p| if tree.nodes[p].is_2d() { tree.nodes[p].xf } else { Xf::ID }).unwrap_or(Xf::ID);
                    let world: Vec<(f64, f64)> = pts.iter().map(|p| parent_xf.apply(p.1)).collect();
                    let mut dist = 0.0;
                    for w in world.windows(2) {
                        dist += ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt();
                    }
                    let span_t = (pts.last().unwrap().0 - pts[0].0).max(length.min(pts.last().unwrap().0).max(0.001));
                    let (mut lo, mut hi) = (world[0], world[0]);
                    for w in &world {
                        if (w.0 - world[0].0).abs() + (w.1 - world[0].1).abs() > (hi.0 - world[0].0).abs() + (hi.1 - world[0].1).abs() {
                            hi = *w;
                        }
                        lo = world[0];
                    }
                    return Some(Track {
                        from: lo,
                        to: hi,
                        speed: if dist > 0.0 { Some(dist / span_t) } else { None },
                        how: format!("animation `{name}` of {}", tree.nodes[ai].path),
                    });
                }
                t += 1;
            }
        }
    }
    let mut p = tree.nodes[body].parent;
    while let Some(pi) = p {
        let pn = &tree.nodes[pi];
        if pn.ty == "PathFollow2D" {
            let path2d = pn.parent?;
            let pd = &tree.nodes[path2d];
            let cp = pd.prop("curve")?;
            let (cr, ci) = ctx.load_ref(&cp.file, &cp.val)?;
            let cs = ctx.resource_section(&cr, ci)?;
            let pts = cs.prop("_data").and_then(|d| d.get("points")).map(|v| v.points()).unwrap_or_default();
            let pos: Vec<(f64, f64)> = pts.iter().skip(2).step_by(3).map(|q| pd.xf.apply(*q)).collect();
            if pos.len() >= 2 {
                return Some(Track { from: pos[0], to: *pos.last().unwrap(), speed: None, how: format!("path {}", pd.path) });
            }
        }
        p = pn.parent;
    }
    None
}

fn outer_scenes(ctx: &Ctx, scene: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Some(root) = &ctx.root else { return out };
    if let Some(m) = ctx.setting("application", "run/main_scene").and_then(|v| v.str().map(String::from)) {
        out.push(ctx.resolve(scene, &m));
    }
    let mut stack = vec![root.clone()];
    let mut files = Vec::new();
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut ents: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
        ents.sort();
        for e in ents {
            let name = e.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if name.starts_with('.') || name == "addons" {
                continue;
            }
            if e.is_dir() {
                stack.push(e);
            } else if name.ends_with(".tscn") && files.len() < 400 {
                files.push(e);
            }
        }
    }
    files.sort();
    out.extend(files);
    out.retain(|p| p != scene);
    out.dedup();
    out
}

fn find_outer_player(ctx: &Ctx, scene: &Path) -> Option<(Rc<Res>, String)> {
    let target = ctx.res_path(scene);
    for p in outer_scenes(ctx, scene) {
        let Ok(meta) = std::fs::metadata(&p) else { continue };
        if meta.len() > 4_000_000 {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(&p) else { continue };
        if !t.contains(target.trim_start_matches("res://")) {
            continue;
        }
        let Some(r) = ctx.load(&p) else { continue };
        let ids: Vec<String> = r.doc.find("ext_resource").filter(|s| s.attr_str("path").map(|q| ctx.resolve(&r.path, q)) == Some(scene.to_path_buf())).filter_map(|s| s.attr_str("id").map(String::from)).collect();
        for sec in r.doc.find("node") {
            let Some((true, id)) = sec.attr("instance").and_then(|v| v.res()) else { continue };
            if !ids.iter().any(|i| i == id) {
                continue;
            }
            let name = sec.attr_str("name").unwrap_or("");
            let path = match sec.attr_str("parent") {
                None => ".".to_string(),
                Some(".") => name.to_string(),
                Some(par) => format!("{par}/{name}"),
            };
            let has_child = r.doc.find("node").any(|s| s.attr_str("parent") == Some(path.as_str()) && words(s.attr_str("name").unwrap_or("")).iter().any(|w| w == "player" || w == "hero"));
            if has_child {
                return Some((r.clone(), path));
            }
        }
    }
    None
}

fn find_player_script(ctx: &Ctx, scene: &Path) -> Option<PathBuf> {
    let base = ctx.root.clone().or_else(|| scene.parent().map(Path::to_path_buf))?;
    let mut found: Vec<PathBuf> = Vec::new();
    let mut stack = vec![base];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut ents: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
        ents.sort();
        for e in ents {
            let name = e.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if name.starts_with('.') || name == "addons" {
                continue;
            }
            if e.is_dir() {
                stack.push(e);
            } else if name.ends_with(".gd") && seen < 400 {
                seen += 1;
                if let Ok(t) = std::fs::read_to_string(&e) {
                    let s = Script::parse(&name, &t);
                    if t.contains("CharacterBody2D") && reads_input(&s) {
                        found.push(e);
                    }
                }
            }
        }
    }
    found.sort_by_key(|p| (!stem(p).to_ascii_lowercase().contains("player"), p.clone()));
    found.into_iter().next()
}

pub fn import(path: &Path, opts: &GodotOptions) -> Result<GodotLevel, String> {
    let ctx = Ctx::new(path);
    let top = match ctx.load(path) {
        Some(t) => t,
        None => return Err(ctx.missing.borrow().first().cloned().unwrap_or_else(|| format!("{} could not be read", path.display()))),
    };
    match top.doc.head().map(|h| (h.tag.as_str(), h)) {
        Some(("gd_scene", h)) => {
            let f = h.attr("format").and_then(|v| v.int()).unwrap_or(3);
            if f < 3 {
                return Err(format!("this is a Godot 3 scene (format={f}); open it in Godot 4 and save it once, then import it"));
            }
        }
        Some(("gd_resource", h)) => {
            return Err(format!(
                "this is a Godot resource ({}), not a scene; import the .tscn scene that uses it",
                h.attr_str("type").unwrap_or("unknown type")
            ))
        }
        _ => return Err("not a Godot text scene: the file does not start with `[gd_scene ...]`".into()),
    }
    let tree = Tree::build(&ctx, &top);
    let mut im = Importer { ctx: &ctx, tree, scripts: Scripts { cache: HashMap::new() }, notes: Vec::new() };
    let mut front: Vec<String> = Vec::new();
    let format = top.doc.head().and_then(|h| h.attr("format")).and_then(|v| v.int()).unwrap_or(3);
    front.push(format!(
        "scene: {} (Godot text scene, format {format}){}",
        ctx.res_path(path),
        match &ctx.root {
            Some(_) => String::from(", project.godot found"),
            None => String::from("; no project.godot above it, so res:// paths are looked up next to the scene and project settings use Godot's defaults"),
        }
    ));

    let mut classes: Vec<Option<Found>> = Vec::with_capacity(im.tree.nodes.len());
    for i in 0..im.tree.nodes.len() {
        let f = im.classify(i);
        classes.push(f);
    }
    let mut player = (0..classes.len()).find(|&i| classes[i].as_ref().is_some_and(|f| f.ch == b'@'));
    if player.is_none() {
        if let Some((outer, inst_path)) = find_outer_player(&ctx, path) {
            let added = im.tree.graft(&ctx, &outer, &inst_path);
            im.tree.finish();
            for i in classes.len()..im.tree.nodes.len() {
                let f = if added.contains(&i) { im.classify(i) } else { None };
                classes.push(f);
            }
            player = (0..classes.len()).find(|&i| classes[i].as_ref().is_some_and(|f| f.ch == b'@'));
            if let Some(p) = player {
                let pos = im.tree.nodes[p].val("position").and_then(|v| v.vec2()).unwrap_or((0.0, 0.0));
                front.push(format!(
                    "player: not in this scene; {} instances it and adds `{}` at ({},{}) px, which is used",
                    ctx.res_path(&outer.path),
                    im.tree.nodes[p].name,
                    px(pos.0),
                    px(pos.1)
                ));
            }
        }
    }
    let mut player_script: Option<Rc<Script>> = player.and_then(|p| im.scripts.of(&ctx, &im.tree, p));
    if player.is_some() && player_script.is_none() {
        if let Some(sp) = find_player_script(&ctx, path) {
            let rel = sp.to_string_lossy().into_owned();
            if let Ok(t) = std::fs::read_to_string(&sp) {
                let s = Rc::new(Script::parse(&ctx.res_path(&sp), &t));
                front.push(format!(
                    "player script: {} is not readable from the scene (its scene file is missing), so {} is used: it is the CharacterBody2D script in the project that reads input",
                    im.tree.nodes[player.unwrap()].instance.as_ref().map(|p| ctx.res_path(p)).unwrap_or_else(|| "the player's script".into()),
                    s.name
                ));
                let _ = rel;
                player_script = Some(s);
            }
        }
    }
    let player_mask: u32 = player.and_then(|p| im.tree.nodes[p].val("collision_mask")).and_then(|v| v.int()).map(|m| m as u32).unwrap_or(1);

    let mut layers: Vec<LayerInfo> = Vec::new();
    let mut tilesets: Vec<(String, Rc<TileSet>)> = Vec::new();
    for i in 0..im.tree.nodes.len() {
        let n = &im.tree.nodes[i];
        if n.ui || (n.ty != "TileMapLayer" && n.ty != "TileMap") {
            continue;
        }
        let Some(tsp) = n.prop("tile_set") else {
            im.notes.push(format!("{} `{}` has no tile_set; skipped", n.ty, n.path));
            continue;
        };
        let key = format!("{:?}", tsp.val);
        let ts = match tilesets.iter().find(|t| t.0 == key) {
            Some(t) => t.1.clone(),
            None => match tiles::load(&ctx, &tsp.file, &tsp.val) {
                Some(t) => {
                    let t = Rc::new(t);
                    tilesets.push((key, t.clone()));
                    t
                }
                None => {
                    im.notes.push(format!("{} `{}`: its TileSet could not be read; skipped", n.ty, n.path));
                    continue;
                }
            },
        };
        if ts.shape != 0 {
            return Err(format!(
                "{} `{}` uses {} tiles; Ledge reads square tile maps only",
                n.ty,
                n.path,
                match ts.shape {
                    1 => "isometric",
                    2 => "half-offset square",
                    3 => "hexagonal",
                    _ => "non-square",
                }
            ));
        }
        let editable = n.depth == 0 && n.top_section.is_some();
        if n.ty == "TileMapLayer" {
            let enabled = n.val("enabled").map(|v| v.truthy()).unwrap_or(true) && n.val("collision_enabled").map(|v| v.truthy()).unwrap_or(true);
            let Some(data) = n.val("tile_map_data") else { continue };
            let (cells, enc, ver) = tiles::decode_layer_data(data).map_err(|e| format!("{} `{}`: {e}", n.ty, n.path))?;
            if !enabled {
                im.notes.push(format!("TileMapLayer `{}` has collision or the layer disabled; its {} tiles only set the map size", n.path, cells.len()));
            }
            layers.push(LayerInfo { name: n.path.clone(), node: i, key: "tile_map_data".into(), kinds: vec![None; cells.len()], cells, enc, ver, ts: ts.clone(), xf: n.xf, editable: editable && enabled });
            if !enabled {
                let l = layers.last_mut().unwrap();
                l.kinds = vec![Some(b'.'); l.cells.len()];
            }
        } else {
            let fmt = n.val("format").and_then(|v| v.int()).unwrap_or(1);
            if fmt < 2 {
                im.notes.push(format!("TileMap `{}` uses the Godot 3 tile data format; open the scene in Godot 4 and save it once", n.path));
                continue;
            }
            let mut li = 0;
            loop {
                let k = format!("layer_{li}/tile_data");
                let Some(data) = n.val(&k) else {
                    if li == 0 {
                        li += 1;
                        continue;
                    }
                    break;
                };
                let name = n.val(&format!("layer_{li}/name")).and_then(|v| v.str()).map(String::from).unwrap_or_else(|| format!("layer {li}"));
                let enabled = n.val(&format!("layer_{li}/enabled")).map(|v| v.truthy()).unwrap_or(true);
                let cells = tiles::decode_tilemap(data);
                let mut kinds = vec![None; cells.len()];
                if !enabled {
                    kinds = vec![Some(b'.'); cells.len()];
                }
                layers.push(LayerInfo { name: format!("{}/{name}", n.path), node: i, key: k, cells, enc: Enc::Int32, ver: 0, ts: ts.clone(), xf: n.xf, kinds, editable: editable && enabled });
                li += 1;
            }
        }
    }

    let mut scene_tiles: Vec<(usize, usize, PathBuf)> = Vec::new();
    let mut kind_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut shape_counts: BTreeMap<(String, tiles::Shape), (usize, (i32, i32))> = BTreeMap::new();
    let mut unknown_layers: Vec<(usize, usize)> = Vec::new();
    for (li, l) in layers.iter_mut().enumerate() {
        let mut plain = 0;
        for (ci, c) in l.cells.iter().enumerate() {
            if l.kinds[ci].is_some() {
                continue;
            }
            let cl = l.ts.classify(c, player_mask);
            l.kinds[ci] = Some(match cl.kind {
                Kind::Char(ch, why) => {
                    *kind_counts.entry(format!("`{}` from {why} in `{}`", ch as char, l.name)).or_insert(0) += 1;
                    if let Some(sh) = cl.shape {
                        let e = shape_counts.entry((l.name.clone(), sh)).or_insert((0, (c.x, c.y)));
                        e.0 += 1;
                    }
                    ch
                }
                Kind::Scene(p) => {
                    scene_tiles.push((li, ci, p));
                    b'.'
                }
                Kind::Plain => {
                    plain += 1;
                    b'.'
                }
                Kind::Missing => b'.',
            });
        }
        if plain > 0 && plain == l.cells.len() {
            unknown_layers.push((li, plain));
        }
    }
    let solid_count = |l: &LayerInfo| l.kinds.iter().filter(|k| matches!(k, Some(b'#' | b'='))).count();
    let primary = (0..layers.len()).max_by_key(|&i| (solid_count(&layers[i]), layers[i].cells.len(), std::cmp::Reverse(i)));
    let mut guessed_solid: Option<(usize, usize)> = None;
    if !layers.is_empty() && layers.iter().all(|l| solid_count(l) == 0 && !l.kinds.iter().any(|k| matches!(k, Some(b'^' | b'H')))) && !layers.iter().any(|l| l.ts.has_physics()) {
        let cands: Vec<usize> = (0..layers.len()).filter(|&i| !crate::names::decorative(&layers[i].name).is_some() && !layers[i].cells.is_empty()).collect();
        if cands.len() == 1 || (cands.len() > 1 && cands.iter().any(|&i| guess(&layers[i].name).is_some_and(|g| g.0 == b'#'))) {
            let pick = cands.iter().copied().find(|&i| guess(&layers[i].name).is_some_and(|g| g.0 == b'#')).unwrap_or(cands[0]);
            let n = layers[pick].cells.len();
            for k in layers[pick].kinds.iter_mut() {
                *k = Some(b'#');
            }
            guessed_solid = Some((pick, n));
        }
    }
    let primary = guessed_solid.map(|g| g.0).or(primary);
    let (origin, cell) = match primary {
        Some(p) => {
            let l = &layers[p];
            let (sx, sy) = (l.xf.scale_x(), l.xf.scale_y());
            if l.xf.rotated() {
                im.notes.push(format!("TileMapLayer `{}` is rotated; Ledge reads it as if it were not", l.name));
            }
            (l.xf.apply((0.0, 0.0)), (l.ts.size.0 * sx, l.ts.size.1 * sy))
        }
        None => (
            (0.0, 0.0),
            {
                let s = ctx.setting("rendering", "2d/snap/snap_2d_transforms_to_pixel").map(|_| 16.0).unwrap_or(16.0);
                (s, s)
            },
        ),
    };
    if primary.is_none() {
        front.push("tiles: the scene has no TileMapLayer or TileMap, so the grid is 16 px cells from the scene origin".into());
    }

    let mut terrain: Vec<((i32, i32), u8)> = Vec::new();
    let mut contrib: HashMap<(i32, i32), Vec<(usize, usize)>> = HashMap::new();
    let mut extent: Vec<(i32, i32)> = Vec::new();
    for (li, l) in layers.iter().enumerate() {
        let decor = crate::names::decorative(&l.name).is_some() && !l.kinds.iter().any(|k| matches!(k, Some(b'#' | b'=' | b'^' | b'H')));
        let (tw, th) = l.ts.size;
        for (ci, c) in l.cells.iter().enumerate() {
            let w = l.xf.apply(((c.x as f64 + 0.5) * tw, (c.y as f64 + 0.5) * th));
            let g = grid_of(origin, cell, w);
            if !decor {
                extent.push(g);
            }
            if let Some(ch) = l.kinds[ci] {
                if ch != b'.' {
                    terrain.push((g, ch));
                    contrib.entry(g).or_default().push((li, ci));
                }
            }
        }
    }

    struct Placed {
        ch: u8,
        cells: Vec<(i32, i32)>,
        node: usize,
        why: String,
        track: Option<Track>,
        width: i32,
    }
    let tmap: HashMap<(i32, i32), u8> = terrain.iter().map(|t| (t.0, t.1)).collect();
    let mut placed: Vec<Placed> = Vec::new();
    let mut ignored: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut skip_sub = vec![false; im.tree.nodes.len()];
    let mut player_box: Option<(f64, f64, f64, f64)> = None;
    let mut enemy_scripts: Vec<Rc<Script>> = Vec::new();
    for i in 0..im.tree.nodes.len() {
        if let Some(p) = im.tree.nodes[i].parent {
            if skip_sub[p] {
                skip_sub[i] = true;
                continue;
            }
        }
        let Some(found) = classes.get(i).and_then(|c| c.as_ref()) else {
            let n = &im.tree.nodes[i];
            if (n.ty == "RigidBody2D" || n.ty == "CharacterBody2D") && !n.ui {
                ignored.entry(format!("{} (moving bodies Ledge does not simulate)", n.ty)).or_default().push(n.path.clone());
                skip_sub[i] = true;
            } else if n.ty == "Area2D" && !n.ui {
                ignored.entry("Area2D with no known role".into()).or_default().push(n.path.clone());
                skip_sub[i] = true;
            }
            continue;
        };
        if Some(i) != player && found.ch == b'@' {
            ignored.entry("extra player nodes".into()).or_default().push(im.tree.nodes[i].path.clone());
            skip_sub[i] = true;
            continue;
        }
        skip_sub[i] = true;
        let n = &im.tree.nodes[i];
        let shapes = im.tree.shapes(&ctx, i, true);
        let live: Vec<WorldShape> = shapes.iter().filter(|s| !s.disabled).cloned().collect();
        let bbox = if live.is_empty() {
            None
        } else {
            let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for s in &live {
                let q = s.bbox();
                b = (b.0.min(q.0), b.1.min(q.1), b.2.max(q.2), b.3.max(q.3));
            }
            Some(b)
        };
        let origin_pt = n.xf.apply((0.0, 0.0));
        let ch = found.ch;
        let why = found.why.clone();
        match ch {
            b'@' | b'E' => {
                let (cx, bottom) = match bbox {
                    Some(b) => ((b.0 + b.2) / 2.0, b.3),
                    None => (origin_pt.0, origin_pt.1 + cell.1 * 0.5),
                };
                if ch == b'@' {
                    player_box = bbox;
                }
                let mut g = grid_of(origin, cell, (cx, bottom - 0.01 * cell.1));
                let solid = |q: (i32, i32)| tmap.get(&q).is_some_and(|c| matches!(c, b'#' | b'='));
                if solid(g) && !solid((g.0, g.1 - 1)) {
                    g.1 -= 1;
                }
                if ch == b'E' {
                    if let Some(sc) = im.scripts.of(&ctx, &im.tree, i) {
                        enemy_scripts.push(sc);
                    }
                }
                placed.push(Placed { ch, cells: vec![g], node: i, why, track: None, width: 1 });
            }
            b'#' | b'=' | b'^' | b'H' => {
                let tr = if n.ty == "AnimatableBody2D" || n.ty == "StaticBody2D" || n.ty == "CharacterBody2D" { anim_track(&ctx, &im.tree, i) } else { None };
                if let (Some(tr), Some(b)) = (tr, bbox) {
                    let w = ((b.2 - b.0) / cell.0).round().max(1.0) as i32;
                    placed.push(Placed { ch: b'M', cells: vec![grid_of(origin, cell, (b.0 + cell.0 * 0.25, b.1 + 0.01))], node: i, why: format!("{why}, moved by {}", tr.how), track: Some(tr), width: w });
                    continue;
                }
                let mut c2 = ch;
                if ch == b'#' && !live.is_empty() && live.iter().all(|s| s.one_way) {
                    c2 = b'=';
                }
                let cells = if live.is_empty() { vec![grid_of(origin, cell, origin_pt)] } else { fill_cells(origin, cell, &live) };
                placed.push(Placed { ch: c2, cells, node: i, why, track: None, width: 1 });
            }
            b'M' => {
                let tr = anim_track(&ctx, &im.tree, i);
                let b = bbox.unwrap_or((origin_pt.0 - cell.0 / 2.0, origin_pt.1, origin_pt.0 + cell.0 / 2.0, origin_pt.1 + 4.0));
                let w = ((b.2 - b.0) / cell.0).round().max(1.0) as i32;
                placed.push(Placed { ch: b'M', cells: vec![grid_of(origin, cell, (b.0 + cell.0 * 0.25, b.1 + 0.01))], node: i, why, track: tr, width: w });
            }
            _ => {
                let c = match bbox {
                    Some(b) => ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0),
                    None => origin_pt,
                };
                placed.push(Placed { ch, cells: vec![grid_of(origin, cell, c)], node: i, why, track: None, width: 1 });
            }
        }
    }
    for (li, ci, p) in &scene_tiles {
        let l = &layers[*li];
        let c = l.cells[*ci];
        let w = l.xf.apply(((c.x as f64 + 0.5) * l.ts.size.0, (c.y as f64 + 0.5) * l.ts.size.1));
        if let Some((ch, word)) = guess(&stem(p)) {
            placed.push(Placed { ch, cells: vec![grid_of(origin, cell, w)], node: l.node, why: format!("scene tile `{}`, word `{word}`", stem(p)), track: None, width: 1 });
        } else {
            ignored.entry("scene tiles with no known role".into()).or_default().push(format!("{} in `{}`", stem(p), l.name));
        }
    }

    let enemies_harmless = {
        let any_enemy = placed.iter().any(|p| p.ch == b'E');
        any_enemy && !player_script.as_ref().is_some_and(|s| hurts(s)) && !enemy_scripts.iter().any(|s| hurts(s)) && !enemy_scripts.is_empty()
    };
    if enemies_harmless {
        let names: Vec<String> = placed.iter().filter(|p| p.ch == b'E').map(|p| im.tree.nodes[p.node].path.clone()).collect();
        let es: Vec<String> = enemy_scripts.iter().map(|s| s.name.rsplit('/').next().unwrap_or("").to_string()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        front.push(format!(
            "enemies: {} and {} have no code that hurts the player (no die, damage, health, kill or scene reload), so {} {} left out; Ledge's `E` kills on touch",
            es.join(", "),
            player_script.as_ref().map(|s| s.name.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_else(|| "the player".into()),
            plural(names.len(), "enemy", "enemies"),
            if names.len() == 1 { "is" } else { "are" }
        ));
        placed.retain(|p| p.ch != b'E');
    }

    let node_props: Vec<(String, f64)> = player
        .map(|p| {
            let mut v: Vec<(String, f64)> = Vec::new();
            for pr in &im.tree.nodes[p].props {
                if pr.rank < 0 && pr.file.path.extension().is_some_and(|e| e == "tscn") && player_script.is_none() {
                    continue;
                }
                if let Some(x) = pr.val.num() {
                    if !pr.key.contains('/') && !matches!(pr.key.as_str(), "z_index" | "collision_mask" | "collision_layer" | "rotation" | "motion_mode" | "platform_on_leave" | "floor_max_angle" | "safe_margin" | "process_mode" | "unique_id" | "wall_min_slide_angle" | "floor_snap_length") {
                        v.push((pr.key.clone(), x));
                    }
                }
            }
            v
        })
        .unwrap_or_default();
    let floating = player.and_then(|p| im.tree.nodes[p].val("motion_mode")).and_then(|v| v.int()) == Some(1);
    let ph = physics(&ctx, player_script.as_deref(), &node_props, opts, floating, &mut front);
    let topdown = ph.topdown.as_ref().map(|t| t.0).unwrap_or(false);

    let mut gxs: Vec<(i32, i32)> = extent.clone();
    gxs.extend(terrain.iter().map(|t| t.0));
    for p in &placed {
        gxs.extend(p.cells.iter().copied());
        if let Some(tr) = &p.track {
            gxs.push(grid_of(origin, cell, tr.from));
            gxs.push(grid_of(origin, cell, tr.to));
        }
    }
    if gxs.is_empty() {
        return Err("the scene has no tiles and no recognised objects; there is nothing to import".into());
    }
    let minx = gxs.iter().map(|g| g.0).min().unwrap();
    let maxx = gxs.iter().map(|g| g.0).max().unwrap();
    let miny = gxs.iter().map(|g| g.1).min().unwrap();
    let maxy = gxs.iter().map(|g| g.1).max().unwrap();
    let (w, h) = (maxx - minx + 1, maxy - miny + 1);
    let mut canvas = Canvas::new(w, h)?;
    let at = |g: (i32, i32)| (g.0 - minx, g.1 - miny);

    let mut body_terrain = vec![false; (w * h) as usize];
    for (g, ch) in &terrain {
        let (x, y) = at(*g);
        canvas.put(x, y, *ch);
    }
    let mut objects: Vec<ObjInfo> = Vec::new();
    let mut unit_objects: Vec<((i32, i32), String)> = Vec::new();
    let mut obj_counts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut lines_added = 0;
    for p in &placed {
        let path = im.tree.nodes[p.node].path.clone();
        let label = group_key(p.ch, &p.why);
        match (&p.track, p.ch) {
            (Some(tr), b'M') => {
                let (fx, fy) = at(grid_of(origin, cell, (tr.from.0 - (p.width as f64 - 1.0) * cell.0 / 2.0 + cell.0 * 0.01, tr.from.1)));
                let (tx, ty) = at(grid_of(origin, cell, (tr.to.0 - (p.width as f64 - 1.0) * cell.0 / 2.0 + cell.0 * 0.01, tr.to.1)));
                let (sx, sy) = at(p.cells[0]);
                let (dx, dy) = (sx - fx, sy - fy);
                let (fx, fy, tx, ty) = (fx + dx, fy + dy, tx + dx, ty + dy);
                let (from, to) = if (fx - tx).abs() >= (fy - ty).abs() { ((fx, fy), (tx, fy)) } else { ((fx, fy), (fx, ty)) };
                let speed = tr.speed.map(|s| (s / cell.0).clamp(0.25, 20.0));
                canvas.lines.push(Line { enemy: false, from, to, width: p.width, speed: speed.map(|s| (s * 100.0).round() / 100.0) });
                lines_added += 1;
                unit_objects.push((from, path.clone()));
                obj_counts.entry(format!("moving platform `M` from {}", p.why)).or_default().push(format!(
                    "{path} ({},{})-({},{}){}",
                    from.0,
                    from.1,
                    to.0,
                    to.1,
                    tr.speed.map(|s| format!(" at {} px/s", px(s))).unwrap_or_default()
                ));
            }
            _ => {
                let mut cells = Vec::new();
                for g in &p.cells {
                    let (x, y) = at(*g);
                    canvas.put(x, y, p.ch);
                    cells.push((x, y));
                    if matches!(p.ch, b'#' | b'=' | b'^' | b'H') {
                        let i = (y * w + x) as usize;
                        body_terrain[i] = true;
                    }
                }
                if !matches!(p.ch, b'#' | b'=' | b'^' | b'H') {
                    let c = cells[0];
                    match objects.iter_mut().find(|o| o.ch == p.ch && o.cell == c) {
                        Some(o) => o.nodes.push(p.node),
                        None => objects.push(ObjInfo { ch: p.ch, cell: c, nodes: vec![p.node] }),
                    }
                    unit_objects.push((c, path.clone()));
                }
                let key = label;
                obj_counts.entry(key).or_default().push(if cells.len() == 1 { format!("{path} ({},{})", cells[0].0, cells[0].1) } else { format!("{path} ({} cells)", cells.len()) });
            }
        }
    }
    let _ = lines_added;

    let has_goal = objects.iter().any(|o| o.ch == b'G');
    let start_cell = objects.iter().find(|o| o.ch == b'@').map(|o| o.cell);
    let mut goal_note: Option<String> = None;
    if let Some(g) = &opts.goal {
        let gl = g.trim();
        let by_cell = gl.split_once(',').and_then(|(a, b)| Some((a.trim().parse::<i32>().ok()?, b.trim().parse::<i32>().ok()?)));
        let target = match by_cell {
            Some(c) => Some((c, format!("cell ({},{})", c.0, c.1))),
            None => {
                let low = gl.to_ascii_lowercase();
                objects.iter().find_map(|o| {
                    o.nodes.iter().find(|&&n| {
                        let p = im.tree.nodes[n].path.to_ascii_lowercase();
                        p == low || p.ends_with(&format!("/{low}")) || im.tree.nodes[n].name.to_ascii_lowercase() == low
                    }).map(|&n| (o.cell, im.tree.nodes[n].path.clone()))
                })
            }
        };
        match target {
            Some((c, what)) => {
                for o in objects.iter_mut() {
                    if o.ch == b'G' {
                        o.ch = b'.';
                        canvas.put(o.cell.0, o.cell.1, b'.');
                    }
                }
                canvas_force(&mut canvas, c, b'G');
                if let Some(o) = objects.iter_mut().find(|o| o.cell == c && o.ch != b'@') {
                    o.ch = b'G';
                } else {
                    objects.push(ObjInfo { ch: b'G', cell: c, nodes: Vec::new() });
                }
                objects.retain(|o| o.ch != b'.');
                goal_note = Some(format!("goal: {what} at ({},{}), chosen with --goal", c.0, c.1));
            }
            None => return Err(format!("--goal `{g}`: no object node or `x,y` cell by that name; objects are {}", objects.iter().flat_map(|o| o.nodes.iter().map(|&n| im.tree.nodes[n].path.clone())).take(12).collect::<Vec<_>>().join(", "))),
        }
    } else if !has_goal {
        if let Some(s) = start_cell {
            let far = objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.ch == b'o' || o.ch == b'k')
                .max_by_key(|(i, o)| (((o.cell.0 - s.0).pow(2) + (o.cell.1 - s.1).pow(2)), std::cmp::Reverse(*i)))
                .map(|(i, _)| i);
            if let Some(fi) = far {
                let c = objects[fi].cell;
                let node = objects[fi].nodes.first().map(|&n| im.tree.nodes[n].path.clone()).unwrap_or_default();
                let kind = if objects[fi].ch == b'o' { "coin" } else { "key" };
                objects[fi].ch = b'G';
                canvas_force(&mut canvas, c, b'G');
                let pxy = (origin.0 + (c.0 + minx) as f64 * cell.0 + cell.0 / 2.0, origin.1 + (c.1 + miny) as f64 * cell.1 + cell.1 / 2.0);
                goal_note = Some(format!(
                    "goal: the scene has no goal (no node named Goal, Exit, Finish or Flag), so the {kind} farthest from the player, {node} at ({},{}) px, cell ({},{}), is the goal; pick another with --goal NODE",
                    px(pxy.0),
                    px(pxy.1),
                    c.0,
                    c.1
                ));
            }
        }
    }

    let mut header: Vec<(String, String)> = Vec::new();
    let mut physics_notes: Vec<String> = Vec::new();
    let mode = if topdown { "topdown" } else { "platformer" };
    match &ph.topdown {
        Some((td, why)) => physics_notes.push(format!("mode: {} ({why})", if *td { "topdown" } else { "platformer" })),
        None => physics_notes.push("mode: platformer (nothing says otherwise; pass --mode topdown for a top-down scene)".into()),
    }
    let cw = cell.0;
    let ch_px = cell.1;
    let sname = ph.script.clone().unwrap_or_else(|| "the player script".into());
    let mut rise: Option<f64> = None;
    if !topdown {
        match &ph.jump {
            Some((jn, jv)) => {
                let r = rise_px(jv.abs(), ph.gravity, ph.ticks, ph.first_full);
                rise = Some(r);
                let jt = r / ch_px - 0.25;
                let used = jt.clamp(0.5, 20.0);
                header.push(("jump".into(), fmt_num((used * 1000.0).round() / 1000.0)));
                if jt < 0.5 {
                    physics_notes.push(format!("jump: {} px is {} tiles, below Ledge's smallest jump of 0.5 tiles; 0.5 is used, so the check is a little more generous than the game, and no full cell can be jumped onto either way", px(r), fmt_num((jt * 100.0).round() / 100.0)));
                } else if jt > 20.0 {
                    physics_notes.push(format!("jump: {} px is {} tiles, above Ledge's largest jump of 20 tiles; 20 is used, so anything the check calls unreachable may be reachable", px(r), fmt_num((jt * 100.0).round() / 100.0)));
                }
                physics_notes.push(format!(
                    "jump: {jn} {} with gravity {} ({}) at {} ticks/s rises {} px = {} cells of {} px{}",
                    fmt_num(*jv),
                    fmt_num(ph.gravity),
                    ph.gravity_from,
                    fmt_num(ph.ticks),
                    px(r),
                    fmt_num(((r / ch_px) * 100.0).round() / 100.0),
                    fmt_num(ch_px),
                    if ph.first_full { "" } else { " (gravity acts on the jump frame, as the script orders it)" }
                ));
                header.push(("gravity".into(), fmt_num(((ph.gravity / ch_px) * 1000.0).round() / 1000.0)));
            }
            None => physics_notes.push(format!("jump: no JUMP_VELOCITY (or JUMP_SPEED, JUMP_FORCE, jump_height with time_to_peak) in {sname}; Ledge's default jump of 3 cells is used")),
        }
        if ph.air > 0 {
            header.push(("air_jumps".into(), ph.air.to_string()));
            physics_notes.push(format!("air jumps: {} (the script has a double jump); each air jump uses the same {}", ph.air, ph.jump.as_ref().map(|j| j.0.clone()).unwrap_or_else(|| "jump".into())));
        }
        header.push(("coyote".into(), ph.coyote.to_string()));
        if ph.coyote == 0 {
            physics_notes.push("coyote time: none in the script, so a jump only works while on the floor".into());
        }
        header.push(("jump_buffer".into(), ph.buffer.to_string()));
        if ph.buffer <= 1 {
            physics_notes.push("jump buffer: none in the script, so a press counts only on the frame it happens".into());
        }
        if !ph.variable {
            header.push(("variable_jump".into(), "no".into()));
            physics_notes.push("jump height: the script does not cut the jump when the button is released, so every jump rises the full height".into());
        }
    }
    match &ph.speed {
        Some((sn, sv)) => {
            let st = sv.abs() / cw;
            let used = st.clamp(1.0, 30.0);
            header.push(("speed".into(), fmt_num((used * 1000.0).round() / 1000.0)));
            if used == st {
                physics_notes.push(format!("speed: {sn} {} px/s = {} cells/s", fmt_num(sv.abs()), fmt_num((st * 100.0).round() / 100.0)));
            } else {
                physics_notes.push(format!("speed: {sn} {} px/s is {} cells/s, outside Ledge's 1-30; {} is used, the nearest Ledge allows", fmt_num(sv.abs()), fmt_num((st * 100.0).round() / 100.0), fmt_num(used)));
            }
        }
        None => physics_notes.push(format!("speed: no SPEED (or WALK_SPEED, MAX_SPEED, speed) in {sname}; Ledge's default 6 cells/s is used")),
    }
    match player_box {
        Some(b) => {
            let pw = ((b.2 - b.0) / cw * 16.0).clamp(2.0, 64.0);
            let phh = ((b.3 - b.1) / ch_px * 16.0).clamp(2.0, 64.0);
            header.push(("player".into(), format!("{}x{}", fmt_num((pw * 100.0).round() / 100.0), fmt_num((phh * 100.0).round() / 100.0))));
            physics_notes.push(format!("player size: collision box {}x{} px", px(b.2 - b.0), px(b.3 - b.1)));
        }
        None if player.is_some() => physics_notes.push(format!(
            "player size: no collision shape found, so Ledge's default {} box is used ({}x{} px here)",
            if topdown { "10x10" } else { "10x14" },
            px(10.0 * cw / 16.0),
            px(if topdown { 10.0 } else { 14.0 } * ch_px / 16.0)
        )),
        None => {}
    }
    if !enemies_harmless {
        let mut es: Option<(String, f64)> = None;
        for s in &enemy_scripts {
            let mut env = HashMap::new();
            env.insert("physics/2d/default_gravity".to_string(), ph.gravity);
            if let Some(v) = s.find(&["WALK_SPEED", "SPEED", "speed", "walk_speed", "MOVE_SPEED", "move_speed", "patrol_speed"], &env) {
                es = Some((format!("{} in {}", v.0, s.name), v.1.abs()));
                break;
            }
        }
        if let Some((k, v)) = es {
            let t = (v / cw).clamp(0.25, 20.0);
            header.push(("enemy_speed".into(), fmt_num((t * 100.0).round() / 100.0)));
            physics_notes.push(format!("enemy speed: {k} {} px/s = {} cells/s", fmt_num(v), fmt_num((t * 100.0).round() / 100.0)));
        }
    }
    physics_notes.push(
        "not modelled: acceleration, slopes, the double jump's speed boost and Godot's floor snapping; Ledge moves at full speed at once on its grid".into(),
    );
    canvas.header = header;

    let mut notes = front;
    if let Some(p) = primary {
        let l = &layers[p];
        notes.push(format!(
            "grid: one Ledge cell is one {}x{} px tile of `{}` (TileSet {}); Ledge cell (0,0) is Godot cell ({},{}) at ({},{}) px",
            px(cell.0),
            px(cell.1),
            l.name,
            l.ts.label,
            minx,
            miny,
            px(origin.0 + minx as f64 * cell.0),
            px(origin.1 + miny as f64 * cell.1)
        ));
    }
    for (li, n) in &unknown_layers {
        if guessed_solid.map(|g| g.0) != Some(*li) {
            notes.push(format!("`{}`: {} tiles with no collision and no known name; they only set the map size", layers[*li].name, n));
        }
    }
    if let Some((li, n)) = guessed_solid {
        notes.push(format!("guess: the TileSet has no collision polygons, so the {n} tiles of `{}` became walls `#`; give the tiles a physics polygon (or a custom data layer `ledge` = #) to make this explicit", layers[li].name));
    }
    for (k, n) in &kind_counts {
        notes.push(format!("{} {k}", plural(*n, "tile", "tiles")));
    }
    for ((lname, sh), (n, at_cell)) in &shape_counts {
        let what = match sh {
            tiles::Shape::Full => continue,
            tiles::Shape::Inset => "cover most of the cell (the polygon leaves a strip open, e.g. a grass edge)",
            tiles::Shape::Partial => "cover part of the cell (slopes or half tiles)",
        };
        notes.push(format!(
            "{} in `{lname}` {what}; Ledge has full blocks only, so they count as whole cells (first at Godot cell {},{})",
            plural(*n, "tile", "tiles"),
            at_cell.0,
            at_cell.1
        ));
    }
    for (k, v) in &obj_counts {
        let list: Vec<String> = v.iter().take(6).cloned().collect();
        let more = if v.len() > 6 { format!(" and {} more", v.len() - 6) } else { String::new() };
        notes.push(format!("{} {k}: {}{more}", plural(v.len(), "node", "nodes"), list.join(", ")));
    }
    for (k, v) in &ignored {
        let list: Vec<String> = v.iter().take(5).cloned().collect();
        let more = if v.len() > 5 { format!(" and {} more", v.len() - 5) } else { String::new() };
        notes.push(format!("ignored {}: {}{more}", k, list.join(", ")));
    }
    if let Some(g) = &goal_note {
        notes.push(g.clone());
    }
    notes.extend(physics_notes);
    notes.extend(im.notes.drain(..));
    for m in ctx.missing.borrow().iter() {
        notes.push(format!("missing: {m}"));
    }
    let top_open = (0..w).any(|x| canvas.get(x, 0) == b'.');
    if top_open && !topdown {
        notes.push("the scene is open above the top row; Ledge's map edge is a ceiling there".into());
    }
    let is_main = ctx
        .setting("application", "run/main_scene")
        .and_then(|v| v.str().map(String::from))
        .is_some_and(|m| same_path(&ctx.resolve(path, &m), path));
    let name = match ctx.setting("application", "config/name").and_then(|v| v.str().map(String::from)) {
        Some(n) if is_main && !n.trim().is_empty() => n.trim().replace('\n', " "),
        _ => stem(path),
    };
    let mut imported = canvas.finish(Some(name), mode, notes)?;
    for n in imported.notes.iter_mut() {
        if n.starts_with("no goal: nothing was recognised") {
            *n = "no goal: the scene has no node named Goal, Exit, Finish or Flag and no coin to use instead; pick one with --goal NODE or --goal x,y (the MCP tools take `goal`)".into();
        } else if n.starts_with("no player start: nothing was recognised") {
            *n = "no player start: no body whose script reads input was found here or in a scene that instances this one; name the player node Player".into();
        }
    }
    let units = GodotUnits {
        scene: path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        cell,
        origin: (origin.0 + minx as f64 * cell.0, origin.1 + miny as f64 * cell.1),
        layer: primary.map(|p| layers[p].name.clone()),
        layer_cell: primary.map(|_| (minx, miny)),
        ticks: ph.ticks,
        gravity: ph.gravity,
        gravity_from: ph.gravity_from.clone(),
        jump: ph.jump.clone(),
        speed: ph.speed.clone(),
        script: ph.script.clone(),
        first_full: ph.first_full,
        rise,
        air_jumps: ph.air,
        mode: mode.into(),
        objects: unit_objects,
    };
    let jump_name = ph.jump.as_ref().map(|j| j.0.clone());
    let model = Model {
        tree: im.tree,
        top,
        w,
        min: (minx, miny),
        origin,
        cell,
        layers,
        primary,
        body_terrain,
        contrib: contrib.into_iter().map(|(k, v)| ((k.0 - minx, k.1 - miny), v)).collect(),
        objects,
        jump_name,
    };
    Ok(GodotLevel { imported, units, model })
}

fn group_key(ch: u8, why: &str) -> String {
    let c = ch as char;
    if let Some((src, w)) = why.split_once(", word `") {
        let kind = match src.split([' ', '`']).next().unwrap_or("") {
            "name" => "node name",
            "group" => "group",
            "scene" => "scene file",
            "class_name" => "class_name",
            "script" => "script name",
            other => other,
        };
        return format!("`{c}` (the {kind} has the word `{w})");
    }
    if matches!(ch, b'#' | b'=' | b'^' | b'H') {
        return format!("`{c}` cells from {why}");
    }
    format!("`{c}` from {why}")
}

fn canvas_force(c: &mut Canvas, at: (i32, i32), ch: u8) {
    c.force(at.0, at.1, ch);
}
