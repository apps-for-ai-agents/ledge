#![allow(clippy::missing_safety_doc)]

use ledge_core::level::{PX, TILE};
use ledge_core::physics::{Phys, State, World};
use ledge_core::Level;
use ledge_render::{Fx, Mark, MarkKind, Overlay};
use std::cell::RefCell;

struct Spot {
    kind: MarkKind,
    at: (i32, i32),
    from: Option<(i32, i32)>,
    label: String,
}

struct App {
    lvl: Level,
    phys: Phys,
    st: State,
    ok: bool,
    json: Vec<u8>,
    solution: Vec<u8>,
    inputs: Vec<u8>,
    spots: Vec<Option<Spot>>,
    trail: Vec<(i32, i32)>,
    focus: i32,
    fx: Vec<Fx>,
    motion: (i32, i32),
    after: u32,
    rgba: Vec<u8>,
    fw: u32,
    fh: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<R>(none: R, f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|cell| match cell.borrow_mut().as_mut() {
        Some(app) => f(app),
        None => none,
    })
}

fn bits(s: &State) -> u32 {
    s.won() as u32 | (s.dead() as u32) << 1 | (s.event as u32) << 8
}

fn trail_of(lvl: &Level, phys: Phys, inputs: &[u8]) -> Vec<(i32, i32)> {
    if inputs.is_empty() {
        return Vec::new();
    }
    let world = World::with_phys(lvl, phys);
    let centre = |s: &State| (s.x + phys.pw / 2, s.y + phys.ph / 2);
    let mut s = world.spawn();
    let mut out = vec![centre(&s)];
    for (i, &b) in inputs.iter().enumerate() {
        world.step(&mut s, b);
        let n = i + 1;
        if n % 3 == 0 || s.over() || n == inputs.len() {
            out.push(centre(&s));
        }
        if s.over() {
            break;
        }
    }
    out
}

fn kind_of(severity: &str) -> MarkKind {
    match severity {
        "error" => MarkKind::Error,
        "warning" => MarkKind::Warning,
        _ => MarkKind::Ok,
    }
}

fn spot_of(line: &str) -> Option<Spot> {
    let f: Vec<&str> = line.split_whitespace().collect();
    if f.len() < 6 {
        return None;
    }
    let n = |s: &str| s.parse::<i32>().ok();
    Some(Spot {
        kind: kind_of(f[0]),
        at: (n(f[1])?, n(f[2])?),
        from: n(f[3]).zip(n(f[4])),
        label: f[5..].join(" ").replace('_', " "),
    })
}

unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(ptr, len)
    }
}

impl App {
    fn new(lvl: Level) -> App {
        let phys = Phys::new(&lvl, 1.0, 1.0);
        let ok = !lvl.has_errors() && lvl.w > 0 && lvl.h > 0;
        let mut app = App {
            lvl,
            phys,
            st: State::default(),
            ok,
            json: Vec::new(),
            solution: Vec::new(),
            inputs: Vec::new(),
            spots: Vec::new(),
            trail: Vec::new(),
            focus: -1,
            fx: Vec::new(),
            motion: (0, 0),
            after: 0,
            rgba: Vec::new(),
            fw: 0,
            fh: 0,
        };
        app.reset();
        app
    }

    fn reset(&mut self) {
        self.fx.clear();
        self.motion = (0, 0);
        self.after = 0;
        self.st = World::with_phys(&self.lvl, self.phys).spawn();
        let (x, y) = self.lvl.start;
        if self.lvl.char_at(x, y) != b'@' {
            self.st.y = -64 * TILE;
        }
    }

    fn retrail(&mut self) {
        let plan = if self.inputs.is_empty() { &self.solution } else { &self.inputs };
        self.trail = trail_of(&self.lvl, self.phys, plan);
    }

    fn marks(&self) -> Vec<Mark> {
        let mut out = Vec::new();
        if self.focus >= 0 {
            if let Some(Some(s)) = self.spots.get(self.focus as usize) {
                if let Some(f) = s.from {
                    out.push(Mark { tile: f, kind: MarkKind::Ok, label: None });
                }
                out.push(Mark { tile: s.at, kind: s.kind, label: Some(s.label.clone()) });
            }
            return out;
        }
        for s in self.spots.iter().flatten() {
            if s.kind != MarkKind::Ok {
                out.push(Mark { tile: s.at, kind: s.kind, label: None });
            }
        }
        out
    }
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

#[no_mangle]
pub unsafe extern "C" fn load(ptr: *const u8, len: usize) -> i32 {
    let text = String::from_utf8_lossy(bytes(ptr, len));
    let app = App::new(Level::parse(&text));
    let code = if app.ok { 0 } else { 1 };
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    code
}

#[no_mangle]
pub extern "C" fn reset() {
    with((), |a| a.reset())
}

#[no_mangle]
pub extern "C" fn step(buttons: u32) -> u32 {
    with(0, |a| {
        if a.ok {
            let prev = a.st.clone();
            World::with_phys(&a.lvl, a.phys).step(&mut a.st, buttons as u8);
            a.fx.extend(ledge_render::events(&a.lvl, &a.phys, &prev, &a.st));
            let now = a.st.t;
            a.fx.retain(|f| now.wrapping_sub(f.t) < 400);
            a.motion = (a.st.x - prev.x, a.st.y - prev.y);
        }
        bits(&a.st)
    })
}

#[no_mangle]
pub extern "C" fn idle() {
    with((), |a| {
        a.after = a.after.saturating_add(1);
        a.motion = (0, 0);
    })
}

#[no_mangle]
pub extern "C" fn state_bits() -> u32 {
    with(0, |a| bits(&a.st))
}

#[no_mangle]
pub extern "C" fn frame_t() -> u32 {
    with(0, |a| a.st.t)
}

#[no_mangle]
pub extern "C" fn coins() -> u32 {
    with(0, |a| a.st.coins.count_ones())
}

#[no_mangle]
pub extern "C" fn coins_total() -> u32 {
    with(0, |a| a.lvl.coins.len() as u32)
}

#[no_mangle]
pub extern "C" fn render(with_marks: u32) -> *const u8 {
    with(std::ptr::null(), |a| {
        let mut ov = Overlay::default();
        if with_marks != 0 {
            ov.marks = a.marks();
            if with_marks == 1 {
                ov.trail = a.trail.clone();
            }
        }
        ov.fx = a.fx.clone();
        ov.motion = a.motion;
        let mut st = a.st.clone();
        st.t = st.t.saturating_add(a.after);
        let f = ledge_render::draw(&a.lvl, &st, &a.phys, &ov);
        a.fw = f.w as u32;
        a.fh = f.h as u32;
        a.rgba = ledge_render::to_rgba(&f);
        a.rgba.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn frame_w() -> u32 {
    with(0, |a| a.fw)
}

#[no_mangle]
pub extern "C" fn frame_h() -> u32 {
    with(0, |a| a.fh)
}

#[no_mangle]
pub extern "C" fn focus(index: i32) {
    with((), |a| a.focus = index)
}

#[no_mangle]
pub extern "C" fn check() -> u32 {
    with(0, |a| {
        let rep = ledge_core::check(&a.lvl);
        a.json = rep.to_json().into_bytes();
        a.spots = rep
            .diags
            .iter()
            .map(|d| {
                d.at.map(|at| Spot {
                    kind: kind_of(d.severity.name()),
                    at,
                    from: d.from,
                    label: d.code.replace('_', " "),
                })
            })
            .collect();
        a.solution = rep.solution;
        a.focus = -1;
        a.retrail();
        a.json.len() as u32
    })
}

#[no_mangle]
pub extern "C" fn json_ptr() -> *const u8 {
    with(std::ptr::null(), |a| a.json.as_ptr())
}

#[no_mangle]
pub extern "C" fn solution_len() -> u32 {
    with(0, |a| a.solution.len() as u32)
}

#[no_mangle]
pub extern "C" fn solution_ptr() -> *const u8 {
    with(std::ptr::null(), |a| a.solution.as_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn inputs(ptr: *const u8, len: usize) -> i32 {
    let text = String::from_utf8_lossy(bytes(ptr, len));
    let Ok(v) = ledge_core::trace::decode(&text) else {
        return -1;
    };
    with(-1, |a| {
        a.inputs = v;
        a.retrail();
        a.inputs.len() as i32
    })
}

#[no_mangle]
pub extern "C" fn inputs_ptr() -> *const u8 {
    with(std::ptr::null(), |a| a.inputs.as_ptr())
}

#[no_mangle]
pub unsafe extern "C" fn adopt(sol: *const u8, sol_len: usize, spots: *const u8, spots_len: usize) {
    let sol = bytes(sol, sol_len).to_vec();
    let text = String::from_utf8_lossy(bytes(spots, spots_len)).into_owned();
    with((), |a| {
        a.spots = text.lines().map(spot_of).collect();
        a.solution = sol;
        a.focus = -1;
        a.retrail();
    })
}

#[no_mangle]
pub extern "C" fn player_x() -> i32 {
    with(0, |a| (a.st.x + a.phys.pw / 2).div_euclid(PX))
}

#[no_mangle]
pub extern "C" fn player_y() -> i32 {
    with(0, |a| (a.st.y + a.phys.ph / 2).div_euclid(PX))
}

#[no_mangle]
pub extern "C" fn level_w() -> u32 {
    with(0, |a| a.lvl.w.max(0) as u32)
}

#[no_mangle]
pub extern "C" fn level_h() -> u32 {
    with(0, |a| a.lvl.h.max(0) as u32)
}
