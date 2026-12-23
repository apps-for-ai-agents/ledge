use ledge_core::level::{Level, Mode, MoverKind, Tile, PX};
use ledge_core::physics::{Phys, State, World, EV_JUMP};

mod bg;
mod cv;
mod enc;
mod font;
mod fx;
mod pal;
mod sprites;
#[cfg(test)]
mod tests;
mod tiles;
mod ui;

use cv::{hash, Cv};
pub use enc::encode_gif;
#[cfg(feature = "png")]
pub use enc::encode_png;
pub use font::{draw_text, text_width};
pub use pal::PALETTE;
use pal::*;

pub const TILE_PX: usize = 16;

#[derive(Clone, PartialEq, Debug)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MarkKind {
    Error,
    Warning,
    Ok,
}

#[derive(Clone, Debug)]
pub struct Mark {
    pub tile: (i32, i32),
    pub kind: MarkKind,
    pub label: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FxKind {
    Jump,
    Land,
    Coin,
    Key,
    Door,
    Poof,
    Confetti,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fx {
    pub kind: FxKind,
    pub x: i32,
    pub y: i32,
    pub t: u32,
}

#[derive(Clone, Default, Debug)]
pub struct Overlay {
    pub marks: Vec<Mark>,
    pub trail: Vec<(i32, i32)>,
    pub banner: Option<String>,
    pub status: Option<String>,
    pub fx: Vec<Fx>,
    pub motion: (i32, i32),
    pub text_scale: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl View {
    pub fn level(lvl: &Level) -> View {
        View { x: 0, y: 0, w: lvl.w.max(1) * 16, h: lvl.h.max(1) * 16 }
    }

    pub fn around(lvl: &Level, cx: i32, cy: i32, w: i32, h: i32) -> View {
        let (lw, lh) = (lvl.w.max(1) * 16, lvl.h.max(1) * 16);
        let (w, h) = (w.max(16), h.max(16));
        let x = if lw <= w { (lw - w) / 2 } else { (cx - w / 2).clamp(0, lw - w) };
        let y = if lh <= h { (lh - h) / 2 } else { (cy - h / 2).clamp(0, lh - h) };
        View { x, y, w, h }
    }
}

const FX_LIFE: u32 = 400;

pub fn events(lvl: &Level, phys: &Phys, prev: &State, cur: &State) -> Vec<Fx> {
    let mut v = Vec::new();
    if cur.t == prev.t {
        return v;
    }
    let (x, y) = ((cur.x + phys.pw / 2).div_euclid(PX), (cur.y + phys.ph).div_euclid(PX));
    let centre = |(tx, ty): (i32, i32)| (tx * 16 + 8, ty * 16 + 8);
    let mut push = |kind, (x, y): (i32, i32)| v.push(Fx { kind, x, y, t: cur.t });
    if lvl.mode == Mode::Platformer {
        if cur.event & EV_JUMP != 0 {
            let px = (prev.x + phys.pw / 2).div_euclid(PX);
            push(FxKind::Jump, (px, (prev.y + phys.ph).div_euclid(PX)));
        }
        if cur.grounded() && !prev.grounded() && !prev.climbing() && prev.vy > phys.v0 / 3 {
            push(FxKind::Land, (x, y));
        }
    }
    let got = cur.coins & !prev.coins;
    for (i, &c) in lvl.coins.iter().enumerate().take(64) {
        if got & (1u64 << i) != 0 {
            push(FxKind::Coin, centre(c));
        }
    }
    for (i, &k) in lvl.keys.iter().enumerate().take(16) {
        if (cur.got_keys & !prev.got_keys) & (1u16 << i) != 0 {
            push(FxKind::Key, centre(k));
        }
    }
    for (i, &d) in lvl.doors.iter().enumerate().take(16) {
        if (cur.doors & !prev.doors) & (1u16 << i) != 0 {
            push(FxKind::Door, centre(d));
        }
    }
    let body = ((cur.x + phys.pw / 2).div_euclid(PX), (cur.y + phys.ph / 2).div_euclid(PX));
    if cur.dead() && !prev.dead() {
        let (lw, lh) = (lvl.w * 16, lvl.h * 16);
        push(FxKind::Poof, (body.0.clamp(4, (lw - 4).max(4)), body.1.clamp(4, (lh - 6).max(4))));
    }
    if cur.won() && !prev.won() {
        push(FxKind::Confetti, (body.0, body.1 - 4));
    }
    v
}

fn tracks(cv: &mut Cv, lvl: &Level) {
    let mut done = vec![false; lvl.chars.len()];
    for m in &lvl.movers {
        let (x0, x1) = (m.tile.0.min(m.end_tile.0), m.tile.0.max(m.end_tile.0) + m.width_tiles - 1);
        let (y0, y1) = (m.tile.1.min(m.end_tile.1), m.tile.1.max(m.end_tile.1));
        let cells: Vec<(i32, i32)> = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).collect();
        if m.a == m.b || (m.from_grid && !cells.iter().any(|&(x, y)| matches!(lvl.char_at(x, y), b'~' | b'|'))) {
            continue;
        }
        for &(x, y) in &cells {
            if lvl.in_bounds(x, y) {
                done[lvl.idx(x, y)] = true;
            }
        }
        let (bx0, by0, bx1, by1) = m.bounds();
        if m.a.1 == m.b.1 {
            let y = (by0 + m.h / 2) / PX;
            rail(cv, bx0 / PX, y, bx1 / PX, y);
        } else {
            let x = (bx0 + m.w / 2) / PX;
            rail(cv, x, by0 / PX, x, by1 / PX);
        }
    }
    for ty in 0..lvl.h {
        for tx in 0..lvl.w {
            if done[lvl.idx(tx, ty)] {
                continue;
            }
            let (x, y) = (tx * 16, ty * 16);
            match lvl.char_at(tx, ty) {
                b'~' => rail(cv, x, y + 8, x + 16, y + 8),
                b'|' => rail(cv, x + 8, y, x + 8, y + 16),
                _ => {}
            }
        }
    }
}

fn rail(cv: &mut Cv, x0: i32, y0: i32, x1: i32, y1: i32) {
    if y0 == y1 {
        cv.fill(x0, y0 - 1, x1 - x0, 1, INK2);
        cv.fill(x0, y0, x1 - x0, 1, ST);
        cv.fill(x0, y0 + 1, x1 - x0, 1, INK2);
        for x in x0..x1 {
            if x.rem_euclid(8) == 4 {
                cv.fill(x, y0 - 2, 1, 5, INK2);
            }
        }
        for x in [x0, x1 - 3] {
            cv.fill(x, y0 - 2, 3, 5, INK2);
            cv.fill(x + 1, y0 - 1, 1, 3, ST_L);
        }
    } else {
        cv.fill(x0 - 1, y0, 1, y1 - y0, INK2);
        cv.fill(x0, y0, 1, y1 - y0, ST);
        cv.fill(x0 + 1, y0, 1, y1 - y0, INK2);
        for y in y0..y1 {
            if y.rem_euclid(8) == 4 {
                cv.fill(x0 - 2, y, 5, 1, INK2);
            }
        }
        for y in [y0, y1 - 3] {
            cv.fill(x0 - 2, y, 5, 3, INK2);
            cv.fill(x0 - 1, y + 1, 3, 1, ST_L);
        }
    }
}

fn items(cv: &mut Cv, lvl: &Level, st: &State, tx: i32, ty: i32) {
    let (x, y) = (tx * 16, ty * 16);
    let i = lvl.idx(tx, ty);
    let t = st.t;
    let top = lvl.mode == Mode::TopDown;
    let c = lvl.cell_coin[i];
    if c >= 0 && st.coins & (1u64 << c) == 0 {
        let seed = hash(tx, ty, 5) % 3;
        if top {
            shadow(cv, x + 4, y + 13, 8);
        }
        sprites::coin(cv, x + 4, y + 3, (t / 6 + seed) as u32);
        let g = (t + hash(tx, ty, 6) % 150) % 150;
        if g < 10 {
            sprites::glint(cv, x + 4, y + 4, g / 2);
        }
    }
    let k = lvl.cell_key[i];
    if k >= 0 && st.got_keys & (1u16 << k) == 0 {
        let bob = [0, 0, 1, 1, 1, 0, 0, -1][((t / 8) % 8) as usize];
        if top {
            shadow(cv, x + 3, y + 13, 10);
        }
        cv.map(x + 1, y + 5 + bob, &sprites::KEY, false);
        let g = (t + 40) % 120;
        if g < 10 {
            sprites::glint(cv, x + 3, y + 6 + bob, g / 2);
        }
    }
    if lvl.cell_goal[i] {
        sprites::flag(cv, x, y, t, hash(tx, ty, 3) % 8);
    }
}

fn shadow(cv: &mut Cv, x: i32, y: i32, w: i32) {
    for dx in 1..w - 1 {
        cv.dark(x + dx, y);
        cv.dark(x + dx, y + 1);
    }
    cv.dark(x, y);
    cv.dark(x + w - 1, y);
}

fn movers(cv: &mut Cv, lvl: &Level, t: u32) {
    for kind in [MoverKind::Platform, MoverKind::Enemy] {
        for m in lvl.movers.iter().filter(|m| m.kind == kind) {
            let (ux, uy) = m.pos(t);
            let (x, y) = (ux.div_euclid(PX), uy.div_euclid(PX));
            if kind == MoverKind::Platform {
                let w = (m.w / PX).max(10);
                sprites::lift(cv, x, y, w, (ux + uy).div_euclid(3 * PX));
            } else {
                let nx = m.pos(t.saturating_add(1)).0;
                let left = nx < ux || (nx == ux && m.pos(t.saturating_sub(1)).0 > ux);
                if lvl.mode == Mode::TopDown {
                    shadow(cv, x, y + 11, 12);
                }
                let squash = (t / 10) % 2 == 1;
                if squash {
                    cv.map(x - 1, y + 1, &sprites::SLIME_SQUASH, left);
                } else {
                    cv.map(x - 1, y, &sprites::SLIME, left);
                }
            }
        }
    }
}

fn player(cv: &mut Cv, lvl: &Level, st: &State, phys: &Phys, motion: (i32, i32)) {
    use sprites::*;
    let (bx, by) = (st.x.div_euclid(PX), st.y.div_euclid(PX));
    let (bw, bh) = (phys.pw / PX, phys.ph / PX);
    let flip = st.face < 0;
    let top = lvl.mode == Mode::TopDown;
    let sx = bx + (bw - 12) / 2;
    let sy = by + bh - 16;
    let t = st.t;
    let moving = motion.0 != 0 || (top && motion.1 != 0);
    if top {
        shadow(cv, bx, by + bh - 1, bw);
    }
    if st.dead() {
        let b = compose(&[(&LEGS, 12), (&TORSO, 8), (&DEAD_HEAD, 0)]);
        let red = |c: u8| match c {
            TL => RD,
            TL_L => RD_L,
            TL_D => RD_D,
            other => other,
        };
        if top {
            blit(cv, sx, sy, &b, flip, false, &red);
        } else {
            blit(cv, sx - 2, by + bh - 12, &b, flip, true, &red);
        }
        let s = (t / 8) % 3;
        for k in 0..3u32 {
            let a = (k * 3 + s) as i32 % 9;
            let (dx, dy) = [(-4, 0), (-3, -2), (0, -3), (3, -2), (4, 0), (3, 2), (0, 3), (-3, 2), (-4, 1)][a as usize];
            cv.put(bx + bw / 2 + dx, by + bh - 16 + dy, AU_L);
        }
        return;
    }
    if st.won() {
        let hop = [0, -1, -2, -2, -1, 0, 0, 0][((t / 4) % 8) as usize];
        let b = compose(&[(&LEGS, 12), (&TORSO_UP, 8), (&HAPPY_HEAD, 0)]);
        blit(cv, sx, sy + hop, &b, flip, false, &|c| c);
        return;
    }
    let blink = (t + 30) % 170 < 6;
    let head: &[&str] = if blink { &BLINK_HEAD } else { &HEAD };
    let scarf_y;
    let b = if st.climbing() {
        let a = (st.y.div_euclid(4 * PX)) % 2 == 0;
        let legs: &[&str] = &LEGS_CLIMB;
        let mut b = compose(&[(legs, 12), (&TORSO_CLIMB, 8), (&HEAD_BACK, 0)]);
        if a {
            b.iter_mut().for_each(|r| r.reverse());
        }
        let hand = if a { (1usize, 2usize) } else { (10, 2) };
        b[hand.1][hand.0] = SK;
        b[hand.1 - 1][hand.0] = INK;
        blit(cv, sx, sy, &b, false, false, &|c| c);
        return;
    } else if !top && !st.grounded() && st.t > 0 {
        scarf_y = 8;
        if st.vy < 0 {
            compose(&[(&LEGS_TUCK, 12), (&TORSO_UP, 8), (head, 0)])
        } else {
            compose(&[(&LEGS_FALL, 12), (&TORSO_UP, 7), (head, -1)])
        }
    } else if moving {
        let dist = if top { st.x + st.y } else { st.x };
        let f = (dist.div_euclid(5 * PX)).rem_euclid(4);
        let up = (f % 2 == 1) as i32;
        scarf_y = 8 - up;
        let (legs, torso): (&[&str], &[&str]) = match f {
            0 => (&LEGS_A, &TORSO_BACK),
            1 => (&LEGS_P, &TORSO),
            2 => (&LEGS_B, &TORSO_FWD),
            _ => (&LEGS_P, &TORSO),
        };
        compose(&[(legs, 12), (torso, 8 - up), (head, -up)])
    } else {
        let breathe = ((t / 32) % 2) as i32;
        scarf_y = 8 + breathe;
        compose(&[(&LEGS, 12), (&TORSO, 8 + breathe), (head, breathe)])
    };
    blit(cv, sx, sy, &b, flip, false, &|c| c);
    let dir = if flip { 1 } else { -1 };
    let base_x = if flip { sx + 9 } else { sx + 2 };
    let wave = ((t / 4) % 4) as i32;
    let airborne = !top && !st.grounded();
    let len = if moving || airborne { 4 } else { 2 };
    for k in 0..len {
        let (dx, dy) = if moving || airborne {
            (dir * (k + 1), [0, 1, 1, 0][((k + wave) % 4) as usize] - (airborne && st.vy > 0) as i32 * k / 2)
        } else {
            (dir * (k / 2), 1 + k)
        };
        let c = if k == len - 1 { RD_D } else { RD };
        cv.put(base_x + dx, sy + scarf_y + dy, c);
        cv.put(base_x + dx, sy + scarf_y + dy + 1, if moving || airborne { RD_D } else { RD });
    }
}

pub fn text_scales(view_w: i32, forced: i32) -> (i32, i32) {
    if forced > 0 {
        return (forced, forced + 1);
    }
    let bar = ((view_w + 579) / 580).clamp(1, 4);
    let label = ((view_w + 359) / 360).clamp(1, 6);
    (bar, label)
}

fn scene(cv: &mut Cv, lvl: &Level, st: &State, phys: &Phys, ov: &Overlay, view: View) {
    let t = st.t;
    let top = lvl.mode == Mode::TopDown;
    let (tx0, ty0) = (view.x.div_euclid(16) - 1, view.y.div_euclid(16) - 1);
    let (tx1, ty1) = ((view.x + view.w).div_euclid(16) + 1, (view.y + view.h).div_euclid(16) + 1);
    let lh = lvl.h.max(1) * 16;
    if top {
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                if !tiles::solid(lvl, tx, ty) {
                    tiles::floor(cv, lvl, tx, ty);
                }
            }
        }
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                if !tiles::solid(lvl, tx, ty) {
                    tiles::shadows(cv, lvl, tx, ty);
                }
            }
        }
    } else {
        bg::sky(cv, &bg::Sky { vx: view.x, vy: view.y, vw: view.w, vh: view.h, lh, t });
    }
    tracks(cv, lvl);
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            if tiles::solid(lvl, tx, ty) {
                if top {
                    tiles::wall(cv, lvl, tx, ty, t);
                } else {
                    tiles::earth(cv, lvl, tx, ty);
                }
            }
        }
    }
    for ty in ty0.max(0)..=ty1.min(lvl.h - 1) {
        for tx in tx0.max(0)..=tx1.min(lvl.w - 1) {
            let (x, y) = (tx * 16, ty * 16);
            match lvl.tile(tx, ty) {
                Tile::OneWay => tiles::bridge(cv, lvl, tx, ty),
                Tile::Ladder => tiles::ladder(cv, x, y),
                Tile::Spike => tiles::spikes(cv, x, y),
                Tile::Door => {
                    let d = lvl.cell_door[lvl.idx(tx, ty)];
                    tiles::door(cv, x, y, d >= 0 && st.doors & (1 << d) != 0)
                }
                _ => {}
            }
            if !top {
                tiles::decor(cv, lvl, tx, ty + 1, t);
            }
        }
    }
    for ty in ty0.max(0)..=ty1.min(lvl.h - 1) {
        for tx in tx0.max(0)..=tx1.min(lvl.w - 1) {
            items(cv, lvl, st, tx, ty);
        }
    }
    movers(cv, lvl, t);
    ui::trail(cv, &ov.trail.iter().map(|&(x, y)| (x.div_euclid(PX), y.div_euclid(PX))).collect::<Vec<_>>());
    for m in &ov.marks {
        ui::mark(cv, m);
    }
    player(cv, lvl, st, phys, ov.motion);
    for f in &ov.fx {
        if t.wrapping_sub(f.t) < FX_LIFE {
            fx::draw(cv, f, t);
        }
    }
    let (_, ls) = text_scales(view.w, ov.text_scale);
    for m in &ov.marks {
        ui::label(cv, m, &ov.marks, ls);
    }
}

pub fn draw(lvl: &Level, st: &State, phys: &Phys, ov: &Overlay) -> Frame {
    draw_view(lvl, st, phys, ov, View::level(lvl))
}

pub fn draw_view(lvl: &Level, st: &State, phys: &Phys, ov: &Overlay, view: View) -> Frame {
    let (bs, _) = text_scales(view.w, ov.text_scale);
    let bh = ui::bar_height(bs);
    let top = if ov.banner.is_some() { bh } else { 0 };
    let bot = if ov.status.is_some() { bh } else { 0 };
    let (w, h) = (view.w.max(1), view.h.max(1));
    let mut f = Frame { w: w as usize, h: (h + top + bot) as usize, px: vec![BAR; (w * (h + top + bot)) as usize] };
    {
        let mut cv = Cv { px: &mut f.px[(top * w) as usize..((top + h) * w) as usize], w, h, ox: view.x, oy: view.y };
        scene(&mut cv, lvl, st, phys, ov, view);
    }
    let fh = f.h as i32;
    let mut cv = Cv { px: &mut f.px, w, h: fh, ox: 0, oy: 0 };
    if let Some(s) = &ov.banner {
        ui::bar(&mut cv, 0, s, bs);
    }
    if let Some(s) = &ov.status {
        ui::bar(&mut cv, top + h, s, bs);
    }
    f
}

pub fn bars_height(ov: &Overlay, view_w: i32) -> i32 {
    let h = ui::bar_height(text_scales(view_w, ov.text_scale).0);
    h * (ov.banner.is_some() as i32 + ov.status.is_some() as i32)
}

pub fn crop(f: &Frame, w: usize, h: usize) -> Frame {
    let (w, h) = (w.min(f.w), h.min(f.h));
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        px.extend_from_slice(&f.px[y * f.w..y * f.w + w]);
    }
    Frame { w, h, px }
}

pub fn scale(f: &Frame, k: usize) -> Frame {
    let k = k.max(1);
    let (w, h) = (f.w * k, f.h * k);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..f.h {
        let row = &f.px[y * f.w..(y + 1) * f.w];
        let start = px.len();
        for &p in row {
            px.extend(std::iter::repeat_n(p, k));
        }
        for _ in 1..k {
            px.extend_from_within(start..start + w);
        }
    }
    Frame { w, h, px }
}

pub fn to_rgba(f: &Frame) -> Vec<u8> {
    let mut out = Vec::with_capacity(f.px.len() * 4);
    for &p in &f.px {
        let [r, g, b] = PALETTE[(p & 63) as usize];
        out.extend_from_slice(&[r, g, b, 255]);
    }
    out
}

struct Cam {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    rest: i32,
}

impl Cam {
    fn aim(&self, lvl: &Level, st: &State, phys: &Phys) -> (i32, i32) {
        let cx = (st.x + phys.pw / 2).div_euclid(PX) + st.face as i32 * self.w / 10;
        let cy = self.rest - self.h / 10;
        let v = View::around(lvl, cx, cy, self.w, self.h);
        (v.x * 16, v.y * 16)
    }

    fn new(lvl: &Level, st: &State, phys: &Phys, w: i32, h: i32) -> Cam {
        let mut c = Cam { x: 0, y: 0, w, h, rest: (st.y + phys.ph / 2).div_euclid(PX) };
        let (x, y) = c.aim(lvl, st, phys);
        c.x = x;
        c.y = y;
        c
    }

    fn step(&mut self, lvl: &Level, st: &State, phys: &Phys) {
        let cy = (st.y + phys.ph / 2).div_euclid(PX);
        if lvl.mode == Mode::TopDown || st.grounded() || st.climbing() || cy > self.rest || cy < self.rest - self.h * 3 / 10 {
            self.rest = if cy < self.rest - self.h * 3 / 10 { cy + self.h * 3 / 10 } else { cy };
        }
        let (tx, ty) = self.aim(lvl, st, phys);
        self.x += (tx - self.x) / 10;
        self.y += (ty - self.y) / 8;
    }

    fn view(&self) -> View {
        View { x: self.x.div_euclid(16), y: self.y.div_euclid(16), w: self.w, h: self.h }
    }
}

pub fn render_run(lvl: &Level, inputs: &[u8], every: usize, ov: &Overlay) -> Vec<Frame> {
    render_run_view(lvl, inputs, every, ov, None)
}

pub fn render_run_view(lvl: &Level, inputs: &[u8], every: usize, ov: &Overlay, size: Option<(i32, i32)>) -> Vec<Frame> {
    let world = World::new(lvl);
    let phys = world.phys;
    let every = every.max(1);
    let centre = |s: &State| (s.x + phys.pw / 2, s.y + phys.ph / 2);
    let mut st = world.spawn();
    let mut ov = ov.clone();
    ov.trail.push(centre(&st));
    let mut cam = size.map(|(w, h)| Cam::new(lvl, &st, &phys, w, h));
    let view_of = |cam: &Option<Cam>| cam.as_ref().map_or(View::level(lvl), |c| c.view());
    let mut frames = vec![draw_view(lvl, &st, &phys, &ov, view_of(&cam))];
    for (i, &b) in inputs.iter().enumerate() {
        let prev = st.clone();
        world.step(&mut st, b);
        ov.fx.extend(events(lvl, &phys, &prev, &st));
        ov.fx.retain(|f| st.t.wrapping_sub(f.t) < FX_LIFE);
        ov.motion = (st.x - prev.x, st.y - prev.y);
        if let Some(c) = cam.as_mut() {
            c.step(lvl, &st, &phys);
        }
        let n = i + 1;
        let end = st.over() || n == inputs.len();
        if n % 3 == 0 || end {
            ov.trail.push(centre(&st));
        }
        if n % every == 0 || end {
            frames.push(draw_view(lvl, &st, &phys, &ov, view_of(&cam)));
        }
        if st.over() {
            break;
        }
    }
    ov.motion = (0, 0);
    for k in 1..=60usize.div_ceil(every) {
        let mut s = st.clone();
        s.t += (k * every) as u32;
        frames.push(draw_view(lvl, &s, &phys, &ov, view_of(&cam)));
    }
    frames
}
