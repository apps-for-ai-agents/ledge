use crate::cv::{bayer, hash, Cv};
use crate::pal::*;
use ledge_core::level::{Level, Tile};

pub fn solid(lvl: &Level, x: i32, y: i32) -> bool {
    if lvl.w <= 0 || lvl.h <= 0 {
        return false;
    }
    lvl.tile(x.clamp(0, lvl.w - 1), y.clamp(0, lvl.h - 1)) == Tile::Solid
}

fn empty_char(lvl: &Level, x: i32, y: i32) -> bool {
    lvl.in_bounds(x, y) && matches!(lvl.char_at(x, y), b'.' | b' ')
}

#[derive(Clone, Copy)]
struct Mask {
    n: bool,
    e: bool,
    s: bool,
    w: bool,
}

fn mask(lvl: &Level, tx: i32, ty: i32) -> Mask {
    Mask {
        n: !solid(lvl, tx, ty - 1),
        e: !solid(lvl, tx + 1, ty),
        s: !solid(lvl, tx, ty + 1),
        w: !solid(lvl, tx - 1, ty),
    }
}

fn cut(m: Mask, px: i32, py: i32, gx: i32) -> bool {
    let corner = |a: bool, b: bool, cx: i32, cy: i32, r: i32| a && b && cx + cy < r;
    if corner(m.n, m.w, px, py, 1) || corner(m.n, m.e, 15 - px, py, 1) {
        return true;
    }
    if corner(m.s, m.w, px, 15 - py, 2) || corner(m.s, m.e, 15 - px, 15 - py, 2) {
        return true;
    }
    m.s && py == 15 && hash(gx.div_euclid(3), 3, 8) % 3 == 0
}

fn inside(lvl: &Level, gx: i32, gy: i32) -> bool {
    let (tx, ty) = (gx.div_euclid(16), gy.div_euclid(16));
    if !solid(lvl, tx, ty) {
        return false;
    }
    let (px, py) = (gx.rem_euclid(16), gy.rem_euclid(16));
    if px > 1 && px < 14 && py > 1 && py < 14 {
        return true;
    }
    !cut(mask(lvl, tx, ty), px, py, gx)
}

const CELL: i32 = 7;

fn pebble(gx: i32, gy: i32) -> Option<(i32, i32, i32, i32)> {
    let cy = gy.div_euclid(CELL);
    let mut best: Option<(i32, i32, i32, i32, i32)> = None;
    for ncy in cy - 1..=cy + 1 {
        let shift = ncy.rem_euclid(2) * 3;
        let cx = (gx - shift).div_euclid(CELL);
        for ncx in cx - 1..=cx + 1 {
            let h = hash(ncx, ncy, 77);
            let px = ncx * CELL + shift + 2 + (h % 3) as i32;
            let py = ncy * CELL + 2 + ((h >> 3) % 3) as i32;
            let r2 = 4 + ((h >> 6) % 5) as i32;
            let (dx, dy) = (gx - px, gy - py);
            let d2 = dx * dx * 3 / 4 + dy * dy;
            if d2 <= r2 && best.is_none_or(|b| d2 < b.4) {
                best = Some((dx, dy, px, py, d2));
            }
        }
    }
    best.map(|b| (b.0, b.1, b.2, b.3))
}

pub fn earth(cv: &mut Cv, lvl: &Level, tx: i32, ty: i32) {
    let (x0, y0) = (tx * 16, ty * 16);
    if !cv.visible(x0 - 1, y0 - 3, 18, 22) {
        return;
    }
    let m = mask(lvl, tx, ty);
    let mut near = [(0i32, 0i32); 24];
    let mut nn = 0;
    for dy in -2..=2 {
        for dx in -2..=2 {
            if (dx, dy) != (0, 0) && !solid(lvl, tx + dx, ty + dy) {
                near[nn] = (dx, dy);
                nn += 1;
            }
        }
    }
    let depth = |px: i32, py: i32| -> i32 {
        let (px, py) = (px.clamp(0, 15), py.clamp(0, 15));
        let mut d = 40;
        for &(dx, dy) in &near[..nn] {
            let ax = if dx < 0 { px + 16 * (-dx - 1) } else if dx > 0 { 15 - px + 16 * (dx - 1) } else { 0 };
            let ay = if dy < 0 { py + 16 * (-dy - 1) } else if dy > 0 { 15 - py + 16 * (dy - 1) } else { 0 };
            d = d.min(ax.max(ay));
        }
        d
    };
    for py in 0..16 {
        for px in 0..16 {
            let (gx, gy) = (x0 + px, y0 + py);
            if cut(m, px, py, gx) {
                continue;
            }
            let out = |dx: i32, dy: i32| !inside(lvl, gx + dx, gy + dy);
            let border = px <= 1 || px >= 14 || py <= 1 || py >= 14;
            let c = if border && (out(1, 0) || out(-1, 0) || out(0, 1) || out(0, -1)) {
                DT_DD
            } else if border && m.w && px == 1 && !out(-1, 0) && out(-2, 0) {
                DT_L
            } else {
                let band = |d: i32| if d <= 6 { 0 } else if d <= 14 { 1 } else { 2 };
                let ramp = [(DT_D, DT, DT_L, DT_D), (DT_DD, DT_D, DT, DT_DD), (DT_DD, DT_DD, DT_D, DT_DD)];
                match pebble(gx, gy) {
                    Some((dx, dy, cx, cy)) => {
                        let (_, body, light, shade) = ramp[band(depth(cx - x0, cy - y0))];
                        if dx + dy <= -2 {
                            light
                        } else if dx + dy >= 2 || dy >= 2 {
                            shade
                        } else {
                            body
                        }
                    }
                    None => ramp[band(depth(px, py))].0,
                }
            };
            cv.put(gx, gy, c);
        }
    }
    if m.n {
        for px in 0..16 {
            let gx = x0 + px;
            let hc = hash(gx, 1, 2);
            let mut g = 3 + (hash(gx.div_euclid(3), 1, 2) % 3) as i32;
            if (m.w && px < 2) || (m.e && px > 13) {
                g += 2 - if px == 0 || px == 15 { 0 } else { 1 };
            }
            for py in 0..=g {
                if cut(m, px, py, gx) {
                    continue;
                }
                let side = (m.w && px == 0) || (m.e && px == 15);
                let c = if py == g {
                    DT_DD
                } else if side {
                    GR_D
                } else if py == 0 {
                    if hc % 4 == 0 {
                        GR_LL
                    } else {
                        GR_L
                    }
                } else if py == g - 1 {
                    GR_D
                } else if py == 1 && hc % 3 == 0 {
                    GR_L
                } else {
                    GR
                };
                cv.put(gx, y0 + py, c);
            }
            if empty_char(lvl, tx, ty - 1) || !lvl.in_bounds(tx, ty - 1) {
                match hc % 7 {
                    0 => cv.put(gx, y0 - 1, GR),
                    1 => {
                        cv.put(gx, y0 - 1, GR);
                        cv.put(gx, y0 - 2, GR_L);
                    }
                    _ => {}
                }
            }
        }
    }
    if m.s && empty_char(lvl, tx, ty + 1) {
        for k in 0..2 {
            let h = hash(tx, ty, 31 + k);
            if h % 3 != 0 {
                continue;
            }
            let col = x0 + 2 + ((h >> 3) % 12) as i32;
            let len = 2 + ((h >> 7) % 4) as i32;
            for i in 0..len {
                let kink = if i > 1 && (h >> 11) % 2 == 0 { 1 } else { 0 };
                cv.put(col + kink, y0 + 16 + i, if i == len - 1 { DT } else { DT_D });
            }
        }
    }
}

pub fn decor(cv: &mut Cv, lvl: &Level, tx: i32, ty: i32, t: u32) {
    if !solid(lvl, tx, ty) || solid(lvl, tx, ty - 1) || !empty_char(lvl, tx, ty - 1) {
        return;
    }
    let (x0, y0) = (tx * 16, ty * 16);
    if !cv.visible(x0, y0 - 12, 16, 12) {
        return;
    }
    let h = hash(tx, ty, 41);
    let col = x0 + 2 + ((h >> 8) % 11) as i32;
    let sway = (((t / 40) as i32 + (h >> 20) as i32) % 4 == 0) as i32;
    match h % 100 {
        0..=33 => {
            for (i, (dx, ht)) in [(0, 3), (1, 5), (2, 4), (4, 3)].iter().enumerate() {
                if i == 3 && h & 0x100 == 0 {
                    continue;
                }
                for k in 0..*ht {
                    let lean = if k >= ht - 2 { sway } else { 0 };
                    let c = if k == ht - 1 { GR_L } else if k == 0 { GR_D } else { GR };
                    cv.put(col + dx + lean, y0 - 1 - k, c);
                }
            }
        }
        34..=45 => {
            let petal = [PK, AU_L, WHITE, RD_L][((h >> 12) % 4) as usize];
            for k in 0..4 {
                cv.put(col + 1, y0 - 1 - k, if k == 0 { GR_D } else { GR });
            }
            cv.put(col, y0 - 2, GR_L);
            let (fx, fy) = (col + 1 + sway, y0 - 6);
            cv.put(fx, fy - 1, petal);
            cv.put(fx - 1, fy, petal);
            cv.put(fx + 1, fy, petal);
            cv.put(fx, fy + 1, petal);
            cv.put(fx, fy, AU);
        }
        46..=53 => {
            cv.fill(col, y0 - 2, 4, 2, ST);
            cv.fill(col + 1, y0 - 3, 2, 1, ST_L);
            cv.put(col, y0 - 2, ST_L);
            cv.fill(col + 1, y0 - 1, 3, 1, ST_D);
        }
        54..=58 => {
            cv.fill(col + 1, y0 - 3, 2, 3, WD_LL);
            cv.put(col + 2, y0 - 1, WD_L);
            cv.fill(col, y0 - 5, 4, 2, RD);
            cv.fill(col + 1, y0 - 6, 2, 1, RD);
            cv.put(col + 1, y0 - 5, WHITE);
            cv.put(col + 3, y0 - 4, RD_D);
            cv.put(col, y0 - 4, RD_D);
        }
        _ => {}
    }
}

pub fn bridge(cv: &mut Cv, lvl: &Level, tx: i32, ty: i32) {
    let (x, y) = (tx * 16, ty * 16);
    let left_end = lvl.tile(tx - 1, ty) != Tile::OneWay;
    let right_end = lvl.tile(tx + 1, ty) != Tile::OneWay;
    for px in 0..16 {
        let gx = x + px;
        let seam = gx.rem_euclid(8) == 7;
        for py in 0..5 {
            let c = if seam {
                WD_D
            } else if py == 0 {
                WD_L
            } else if py == 4 {
                WD_D
            } else if py == 1 && gx.rem_euclid(8) == 1 {
                ST_L
            } else if hash(gx, py, 5) % 11 == 0 {
                WD_D
            } else {
                WD
            };
            cv.put(gx, y + py, c);
        }
        cv.put(gx, y + 5, INK2);
        let twist = (gx.rem_euclid(4) < 2) as i32;
        cv.put(gx, y + 6 + twist, WD_D);
        cv.put(gx, y + 7 - twist, WD);
    }
    for (end, px) in [(left_end, 1), (right_end, 12)] {
        if !end {
            continue;
        }
        let gx = x + px;
        cv.fill(gx, y - 4, 3, 12, WD);
        cv.fill(gx, y - 4, 1, 12, WD_L);
        cv.fill(gx + 2, y - 4, 1, 12, WD_D);
        cv.fill(gx, y - 5, 3, 1, WD_LL);
        cv.fill(gx - 1, y - 5, 1, 13, INK2);
        cv.fill(gx + 3, y - 5, 1, 13, INK2);
        cv.fill(gx, y - 6, 3, 1, INK2);
        cv.fill(gx, y + 8, 3, 1, INK2);
        cv.fill(gx, y - 1, 3, 1, WD_D);
    }
}

pub fn ladder(cv: &mut Cv, x: i32, y: i32) {
    for py in 0..16 {
        for (px, c) in [(1, INK2), (2, WD_L), (3, WD), (4, INK2), (11, INK2), (12, WD_L), (13, WD), (14, INK2)] {
            cv.put(x + px, y + py, c);
        }
        match py % 5 {
            1 => cv.fill(x + 5, y + py, 6, 1, WD_L),
            2 => cv.fill(x + 5, y + py, 6, 1, WD),
            3 => {
                cv.fill(x + 5, y + py, 6, 1, INK2);
            }
            _ => {}
        }
    }
}

pub const SPIKES: [&str; 10] = [
    "...W.......W....",
    "...Wk......Wk...",
    "..kZzk....kZzk..",
    "..kZzk....kZzk..",
    ".kZSzzk..kZSzzk.",
    ".kZSzzk..kZSzzk.",
    "kZSSszzkkZSSszzk",
    "kSSsszzkkSSsszzk",
    "kmmmmmmmmmmmmmmk",
    "kzzzzzzzzzzzzzzk",
];

pub fn spikes(cv: &mut Cv, x: i32, y: i32) {
    cv.map(x, y + 6, &SPIKES, false);
}

pub const DOOR: [&str; 16] = [
    "...kkkkkkkkkk...",
    "..kSZZZZZZZZSk..",
    ".kSskkkkkkkkszk.",
    ".kSkvwwuvwwuksk.",
    "kSzkvwwuvwwukszk",
    "kSzkmmmmmmmmkszk",
    "kSzkvwwuvwwukszk",
    "kSzkvwwuvyywkszk",
    "kSzkvwwuvygykszk",
    "kSzkvwwuvYKykszk",
    "kSzkvwwuvwKwkszk",
    "kSzkmmmmmmmmkszk",
    "kSzkvwwuvwwukszk",
    "kSzkvwwuvwwukszk",
    "kSzkuuuuuuuukszk",
    "kkkkkkkkkkkkkkkk",
];

pub const DOOR_OPEN: [&str; 16] = [
    "...kkkkkkkkkk...",
    "..kSZZZZZZZZSk..",
    ".kSskkkkkkkkszk.",
    ".kSkKKKKKKKvuks.",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKmmkzk",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKmmkzk",
    "kSzkKKKKKKKvukzk",
    "kSzkKKKKKKKvukzk",
    "kSzkkkkkkkkuukzk",
    "kkkkkkkkkkkkkkkk",
];

pub fn door(cv: &mut Cv, x: i32, y: i32, open: bool) {
    cv.map(x, y, if open { &DOOR_OPEN } else { &DOOR }, false);
}

pub fn floor(cv: &mut Cv, lvl: &Level, tx: i32, ty: i32) {
    let (x0, y0) = (tx * 16, ty * 16);
    let h = hash(tx, ty, 61);
    let quarter = h % 6 == 0;
    for py in 0..16 {
        for px in 0..16 {
            let (sx, sy, sw, sh) = if quarter { ((px / 8) * 8, (py / 8) * 8, 8, 8) } else { (0, 0, 16, 16) };
            let (lx, ly) = (px - sx, py - sy);
            let slab = hash(tx * 4 + sx / 8, ty * 4 + sy / 8, 62);
            let base = [FL, FL, FL, FL_L, FL_D, FL][(slab % 6) as usize];
            let c = if lx == 0 || ly == 0 {
                FL_DD
            } else if lx == 1 || ly == 1 {
                if base == FL_D {
                    FL
                } else {
                    FL_LL
                }
            } else if lx == sw - 1 || ly == sh - 1 {
                DARK[base as usize]
            } else if hash(x0 + px, y0 + py, 63) % 41 == 0 {
                DARK[base as usize]
            } else {
                base
            };
            cv.put(x0 + px, y0 + py, c);
        }
    }
    if h % 9 == 1 {
        let (cx, cy) = (x0 + 4 + ((h >> 4) % 6) as i32, y0 + 4 + ((h >> 8) % 6) as i32);
        for i in 0..5 {
            cv.put(cx + i, cy + i / 2 + (i % 2), FL_DD);
        }
    }
    if h % 13 == 2 {
        let (cx, cy) = (x0 + 5 + ((h >> 5) % 6) as i32, y0 + 6 + ((h >> 9) % 5) as i32);
        cv.fill(cx, cy, 3, 2, ST_L);
        cv.put(cx + 1, cy - 1, ST_LL);
        cv.fill(cx + 1, cy + 2, 3, 1, FL_DD);
    }
    let wall_near = solid(lvl, tx, ty - 1) || solid(lvl, tx - 1, ty) || solid(lvl, tx + 1, ty);
    if wall_near && (h >> 12) % 3 == 0 {
        for k in 0..5 {
            let hk = hash(tx, ty, 70 + k);
            let (mx, my) = (x0 + (hk % 15) as i32, y0 + ((hk >> 5) % 15) as i32);
            cv.put(mx, my, if k % 2 == 0 { GR_D } else { GR });
            if k == 0 {
                cv.put(mx + 1, my, GR_D);
            }
        }
    }
}

pub fn shadows(cv: &mut Cv, lvl: &Level, tx: i32, ty: i32) {
    let (x0, y0) = (tx * 16, ty * 16);
    let up = solid(lvl, tx, ty - 1);
    let left = solid(lvl, tx - 1, ty);
    let corner = solid(lvl, tx - 1, ty - 1);
    for py in 0..16 {
        for px in 0..16 {
            let a = up && (py < 3 || (py == 3 && bayer(px, py) < 8));
            let b = left && (px < 2 || (px == 2 && bayer(px, py) < 8));
            let c = corner && !up && !left && px + py < 3;
            if a || b || c {
                cv.dark(x0 + px, y0 + py);
            }
        }
    }
}

pub fn wall(cv: &mut Cv, lvl: &Level, tx: i32, ty: i32, t: u32) {
    let (x0, y0) = (tx * 16, ty * 16);
    if !cv.visible(x0, y0, 16, 16) {
        return;
    }
    let m = mask(lvl, tx, ty);
    let near = (-1..=1).any(|dy| (-1..=1).any(|dx| !solid(lvl, tx + dx, ty + dy)));
    if !near {
        for py in 0..16 {
            for px in 0..16 {
                let (gx, gy) = (x0 + px, y0 + py);
                let c = if hash(gx.div_euclid(2), gy.div_euclid(2), 65) % 11 == 0 { INK2 } else { BAR };
                cv.put(gx, gy, c);
            }
        }
        return;
    }
    let front = m.s && ty + 1 < lvl.h;
    let face = if front { 8 } else { 16 };
    let void = |dx: i32, dy: i32| {
        let (x, y) = (tx + dx, ty + dy);
        solid(lvl, x, y) && !(-1..=1).any(|a| (-1..=1).any(|b| !solid(lvl, x + a, y + b)))
    };
    for py in 0..16 {
        for px in 0..16 {
            let (gx, gy) = (x0 + px, y0 + py);
            let c = if py < face {
                let rim = (m.n && py == 0) || (m.w && px == 0) || (m.e && px == 15) || (void(0, -1) && py == 0) || (void(-1, 0) && px == 0) || (void(1, 0) && px == 15);
                let lit = (m.n && py == 1) || (m.w && px == 1);
                let joint = gy.rem_euclid(8) == 7 || (gx + gy.div_euclid(8).rem_euclid(2) * 8).rem_euclid(16) == 15;
                if rim {
                    INK2
                } else if lit {
                    WHITE
                } else if joint {
                    FL_L
                } else if hash(gx, gy, 64) % 23 == 0 {
                    FL_L
                } else {
                    FL_LL
                }
            } else if py == face {
                INK2
            } else {
                let fy = py - face - 1;
                let row = fy / 3;
                let joint_y = fy % 3 == 2;
                let joint_x = (gx + row * 4).rem_euclid(8) == 0;
                if (m.w && px == 0) || (m.e && px == 15) || py == 15 {
                    INK2
                } else if joint_y || joint_x {
                    FL_DD
                } else if fy % 3 == 0 {
                    FL
                } else {
                    FL_D
                }
            };
            cv.put(gx, gy, c);
        }
    }
    if front && empty_char(lvl, tx, ty + 1) && hash(tx, ty, 91) % 5 == 0 {
        torch(cv, x0 + 7, y0 + face + 1, t, hash(tx, ty, 92));
    }
    if front && hash(tx, ty, 93) % 4 == 0 {
        let vx = x0 + 2 + (hash(tx, ty, 94) % 12) as i32;
        for k in 0..(3 + (hash(tx, ty, 95) % 4) as i32) {
            cv.put(vx + (k % 3 == 2) as i32, y0 + face - 2 + k, if k % 2 == 0 { GR_D } else { GR });
        }
    }
}

fn torch(cv: &mut Cv, x: i32, y: i32, t: u32, h: u32) {
    cv.fill(x, y + 2, 2, 4, WD_D);
    cv.fill(x - 1, y + 2, 4, 1, INK2);
    let f = (t / 6 + h) % 3;
    let tall = 3 + (f == 1) as i32;
    cv.fill(x, y + 2 - tall, 2, tall, FIRE);
    cv.put(x + (f == 2) as i32, y + 1 - tall, AU_L);
    cv.fill(x, y, 2, 2, AU_L);
    cv.put(x + (f == 0) as i32, y - 1, SUN);
}
