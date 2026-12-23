use crate::cv::{hash, Cv};
use crate::pal::*;
use crate::sprites::glint;
use crate::{Fx, FxKind};

fn puff(cv: &mut Cv, x: i32, y: i32, r: i32, c: u8, shade: u8) {
    match r {
        r if r <= 0 => cv.put(x, y, c),
        1 => {
            cv.fill(x - 1, y, 3, 1, c);
            cv.put(x, y - 1, c);
            cv.put(x, y + 1, shade);
        }
        _ => {
            cv.disc(x, y, r, c);
            cv.fill(x - r + 1, y + r, 2 * r - 1, 1, shade);
        }
    }
}

pub fn draw(cv: &mut Cv, f: &Fx, now: u32) {
    let age = now.wrapping_sub(f.t) as i32;
    if age < 0 {
        return;
    }
    match f.kind {
        FxKind::Jump => {
            if age < 12 {
                for side in [-1, 1] {
                    puff(cv, f.x + side * (3 + age / 2), f.y - 1 - age / 5, 2 - age / 4, WHITE, CL_D);
                }
            }
        }
        FxKind::Land => {
            if age < 16 {
                for side in [-1, 1] {
                    puff(cv, f.x + side * (4 + age * 2 / 3), f.y - 2 - age / 6, 2 - age / 5, WHITE, CL_D);
                    if age > 2 {
                        puff(cv, f.x + side * (2 + age / 3), f.y - 1, 1 - age / 6, CL_S, CL_D);
                    }
                }
            }
        }
        FxKind::Coin | FxKind::Key => {
            let life = if f.kind == FxKind::Coin { 18 } else { 26 };
            if age < life {
                let d = 3 + age * 2 / 3;
                let s = (age / 3) as u32;
                for (i, (dx, dy)) in [(-1, -1), (1, -1), (-1, 1), (1, 1)].iter().enumerate() {
                    glint(cv, f.x + dx * d, f.y + dy * d - age / 4, s + i as u32 % 2);
                }
                if age < 6 {
                    glint(cv, f.x, f.y, 4 - age as u32 / 2);
                }
                if f.kind == FxKind::Key && age < 20 {
                    for k in 0..3 {
                        cv.put(f.x - 4 + k * 4, f.y - 6 - age / 2 - k, if k == 1 { AU_L } else { WHITE });
                    }
                }
            }
        }
        FxKind::Door => {
            if age < 18 {
                for k in 0..4 {
                    puff(cv, f.x - 6 + k * 4, f.y + 7 - age / 4, 2 - age / 6, CL_S, CL_D);
                }
            }
        }
        FxKind::Poof => {
            if age < 32 {
                let shade = if age < 10 { WHITE } else if age < 20 { CL_S } else { CL_D };
                for k in 0..8 {
                    let (dx, dy) = [(4, 0), (3, 3), (0, 4), (-3, 3), (-4, 0), (-3, -3), (0, -4), (3, -3)][k];
                    let d = 2 + age / 3;
                    let r = 3 - age / 9;
                    puff(cv, f.x + dx * d / 4, f.y + dy * d / 4 - age / 6, r, shade, CL_D);
                }
                if age < 14 {
                    for k in 0..4 {
                        let a = hash(k, f.t as i32, 7);
                        glint(cv, f.x - 8 + (a % 17) as i32, f.y - 8 + ((a >> 5) % 13) as i32, (age / 3) as u32);
                    }
                }
            }
        }
        FxKind::Confetti => {
            let cols = [RD, AU_L, BL, OK, PK, TL_L, WHITE, AU];
            for i in 0..44 {
                let h = hash(i, f.t as i32 + f.x, 99);
                let vx = (h % 33) as i32 - 16;
                let vy = -(22 + ((h >> 5) % 22) as i32);
                let vt = 5 + ((h >> 13) % 3) as i32;
                let top = (vt - vy) / 2;
                let p = if age <= top { vy * age + age * age } else { vy * top + top * top + vt * (age - top) };
                let x = f.x + vx * age.min(28) / 6 + if (age / 6 + i) % 4 < 2 { 1 } else { 0 };
                let y = f.y + p / 8;
                let c = cols[((h >> 10) % 8) as usize];
                match (age / 4 + i) % 4 {
                    0 => cv.fill(x, y, 2, 2, c),
                    1 => cv.fill(x, y, 3, 1, c),
                    2 => cv.fill(x, y, 2, 2, c),
                    _ => cv.fill(x + 1, y - 1, 1, 3, c),
                }
            }
        }
    }
}
