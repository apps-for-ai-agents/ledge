use crate::cv::{bayer, hash, Cv};
use crate::pal::*;

pub struct Sky {
    pub vx: i32,
    pub vy: i32,
    pub vw: i32,
    pub vh: i32,
    pub lh: i32,
    pub t: u32,
}

pub fn sky(cv: &mut Cv, s: &Sky) {
    let bands = [SKY0, SKY1, SKY2, SKY3, SKY4];
    let h = s.vh.max(1);
    for y in 0..s.vh {
        let v = y * 80 / h;
        let (b, frac) = ((v / 16) as usize, v % 16);
        for x in 0..s.vw {
            let up = b < 4 && frac >= 12 && bayer(x, y) < (frac - 11) * 3;
            cv.put(s.vx + x, s.vy + y, bands[if up { b + 1 } else { b }]);
        }
    }
    sun(cv, s);
    clouds(cv, s);
    mountains(cv, s);
    hills(cv, s);
}

fn sun(cv: &mut Cv, s: &Sky) {
    let (cx, cy) = (s.vx + s.vw / 5, s.vy + (s.vh / 6).clamp(26, 70));
    for dy in -13..=13 {
        for dx in -13..=13 {
            let d2 = dx * dx + dy * dy;
            let b = bayer(cx + dx, cy + dy);
            let c = if d2 <= 52 {
                Some(if dx + dy > 5 && d2 > 20 { AU_L } else { SUN })
            } else if d2 <= 85 || (d2 <= 125 && b < 8) || (d2 <= 170 && b < 3) {
                Some(HALO)
            } else {
                None
            };
            if let Some(c) = c {
                cv.put(cx + dx, cy + dy, c);
            }
        }
    }
}

fn clouds(cv: &mut Cv, s: &Sky) {
    let period = (s.vw + 200).max(520);
    let n = (period / 130).max(3);
    let drift = (s.t / 20) as i32;
    for k in 0..n {
        let hk = hash(k, 17, 3);
        let size = 1 + (hk % 3) as i32;
        let base = k * period / n + (hk >> 4) as i32 % 60;
        let x = (base + drift - s.vx / 8).rem_euclid(period) - 100;
        let y = s.vh * (10 + (hk >> 9) as i32 % 26) / 100 + 8;
        cloud(cv, s.vx + x, s.vy + y, size, hk);
    }
}

fn cloud(cv: &mut Cv, x: i32, base: i32, size: i32, hk: u32) {
    let puffs = 2 + size;
    let mut circles = [(0i32, 0i32, 0i32); 6];
    let mut cx = x;
    for (i, c) in circles.iter_mut().enumerate().take(puffs as usize) {
        let r = 5 + size * 2 + ((hk >> (i * 3)) % 4) as i32 - if i == 0 || i as i32 == puffs - 1 { 3 } else { 0 };
        *c = (cx + r, base - r / 2 - (i as i32 % 2) * 2, r);
        cx += r + 3 + ((hk >> (i * 2 + 7)) % 4) as i32;
    }
    let (x1, top) = (cx + 12, base - 30);
    for py in top..=base {
        for px in x - 2..x1 {
            let mut inside = false;
            let mut low = false;
            for &(ccx, ccy, r) in circles.iter().take(puffs as usize) {
                let (dx, dy) = (px - ccx, py - ccy);
                if dx * dx + dy * dy <= r * r {
                    inside = true;
                    let (ex, ey) = (dx, dy + 3);
                    if ex * ex + ey * ey > r * r {
                        low = true;
                    }
                }
            }
            if !inside {
                continue;
            }
            let c = if py >= base - 1 {
                CL_D
            } else if py >= base - 4 || low {
                CL_S
            } else {
                WHITE
            };
            cv.put(px, py, c);
        }
    }
}

fn knot(i: i32) -> i32 {
    let h = hash(i, 5, 9);
    if i.rem_euclid(2) == 0 {
        62 + (h % 46) as i32
    } else {
        26 + (h % 24) as i32
    }
}

fn ridge(lx: i32) -> (i32, bool) {
    let seg = 44;
    let i = lx.div_euclid(seg);
    let f = lx.rem_euclid(seg);
    let (a, b) = (knot(i), knot(i + 1));
    (a + (b - a) * f / seg, b < a)
}

fn mountains(cv: &mut Cv, s: &Sky) {
    let lift = ((s.lh - (s.vy + s.vh)) / 6).max(0);
    let bottom = s.vy + s.vh + lift;
    for x in 0..s.vw {
        let lx = x + s.vx / 6 + 4000;
        let (h, down) = ridge(lx);
        let top = bottom - h;
        let snow = if h > 94 { (h - 90) / 2 + (hash(lx / 2, 3, 1) % 3) as i32 } else { 0 };
        for y in top..bottom.min(s.vy + s.vh) {
            let depth = y - top;
            let c = if depth < snow {
                if down {
                    CL_S
                } else {
                    WHITE
                }
            } else if !down && depth < h * 3 / 4 {
                MT_L
            } else if depth > h - 16 && bayer(x, y) < (depth - (h - 16)) {
                MT_D
            } else {
                MT
            };
            cv.put(s.vx + x, y, c);
        }
    }
}

fn hill_height(lx: i32) -> i32 {
    let span = 150;
    let i = lx.div_euclid(span);
    let mut best = 0;
    for k in i - 1..=i + 1 {
        let hk = hash(k, 11, 4);
        let c = k * span + (hk % 70) as i32;
        let r = 70 + ((hk >> 8) % 50) as i32;
        let top = 22 + ((hk >> 16) % 26) as i32;
        let dx = lx - c;
        if dx.abs() < r {
            best = best.max(top - top * dx * dx / (r * r));
        }
    }
    best
}

fn hills(cv: &mut Cv, s: &Sky) {
    let lift = ((s.lh - (s.vy + s.vh)) / 3).max(0);
    let bottom = s.vy + s.vh + lift;
    let ybot = bottom.min(s.vy + s.vh);
    for x in 0..s.vw {
        let lx = x + s.vx / 3 + 9000;
        let h = hill_height(lx);
        if h <= 0 {
            continue;
        }
        let top = bottom - h;
        for y in top..ybot {
            let d = y - top;
            let c = if d == 0 {
                HL_L
            } else if d < 3 && bayer(x, y) < 8 {
                HL_L
            } else if d > 18 && bayer(x, y) < (d - 18).min(14) {
                HL_D
            } else {
                HL
            };
            cv.put(s.vx + x, y, c);
        }
    }
    let first = (s.vx / 3 + 9000).div_euclid(19) - 1;
    let last = (s.vx / 3 + 9000 + s.vw).div_euclid(19) + 1;
    for k in first..=last {
        let hk = hash(k, 23, 6);
        if hk % 5 > 1 {
            continue;
        }
        let lx = k * 19 + (hk >> 4) as i32 % 12;
        let h = hill_height(lx);
        if h < 12 {
            continue;
        }
        let sx = s.vx + lx - (s.vx / 3 + 9000);
        let ground = bottom - h + 2;
        let r = 4 + ((hk >> 10) % 3) as i32;
        tree(cv, sx, ground, r, hk);
    }
}

fn tree(cv: &mut Cv, x: i32, ground: i32, r: i32, hk: u32) {
    cv.fill(x, ground - r - 3, 2, r + 3, HL_D);
    let cy = ground - r - 4;
    for dy in -r..=r {
        for dx in -r - 1..=r + 1 {
            let d2 = dx * dx * 4 / 5 + dy * dy;
            if d2 > r * r + 1 {
                continue;
            }
            let light = dx + dy < -r / 2 && (dx + dy) * 2 < -(r + (hk % 2) as i32);
            let shade = dx + dy > r - 1;
            let c = if light {
                HL
            } else if shade {
                TREE
            } else {
                HL_D
            };
            cv.put(x + dx, cy + dy, c);
        }
    }
}
