use crate::cv::Cv;
use crate::pal::*;

pub const HEAD: [&str; 8] = [
    "...KKKKKK...",
    "..KHHHHHhK..",
    ".KHHhhhhhhK.",
    ".KhhhhffffK.",
    ".KhhhfffKfK.",
    ".KhhhfffKfK.",
    ".KhhFffffRK.",
    "..KKffffFK..",
];

pub const BLINK_HEAD: [&str; 8] = [
    "...KKKKKK...",
    "..KHHHHHhK..",
    ".KHHhhhhhhK.",
    ".KhhhhffffK.",
    ".KhhhfffffK.",
    ".KhhhfffKfK.",
    ".KhhFffffRK.",
    "..KKffffFK..",
];

pub const HAPPY_HEAD: [&str; 8] = [
    "...KKKKKK...",
    "..KHHHHHhK..",
    ".KHHhhhhhhK.",
    ".KhhhhffffK.",
    ".KhhhfffKfK.",
    ".KhhhffKfKK.",
    ".KhhFfffxRK.",
    "..KKffffFK..",
];

pub const DEAD_HEAD: [&str; 8] = [
    "...KKKKKK...",
    "..KHHHHHhK..",
    ".KHHhhhhhhK.",
    ".KhhhhfKfKK.",
    ".KhhhfffKfK.",
    ".KhhhffKfKK.",
    ".KhhFffffRK.",
    "..KKffffFK..",
];

pub const HEAD_BACK: [&str; 8] = [
    "...KKKKKK...",
    "..KHHHHHhK..",
    ".KHHhhhhhhK.",
    ".KhHhhhhhhK.",
    ".KhhhhhhhhK.",
    ".KhhhhhhhhK.",
    ".KFhhhhhhFK.",
    "..KKffffKK..",
];

pub const TORSO: [&str; 4] = ["..KRrrrrrK..", "..KtTTttdK..", "..KtTttfdK..", "..KddddddK.."];
pub const TORSO_FWD: [&str; 4] = ["..KRrrrrrK..", "..KtTTtTtK..", "..KtTtttTfK.", "..KddddddK.."];
pub const TORSO_BACK: [&str; 4] = ["..KRrrrrrK..", ".KTtTTttdK..", "KfKtTtttdK..", "..KddddddK.."];
pub const TORSO_UP: [&str; 4] = ["KfKRrrrrKfK.", ".KKtTTttKK..", "..KtTtttdK..", "..KddddddK.."];
pub const TORSO_CLIMB: [&str; 4] = ["..KrrrrrrK..", "..KtdddtdK..", "..KtttttdK..", "..KddddddK.."];

pub const LEGS: [&str; 4] = ["..KBBBBBBK..", "..KbBKBBBK..", "..KkkKhhhhK.", "..KKKKKKKKK."];
pub const LEGS_A: [&str; 4] = ["..KBBBBBBK..", ".KbbKKKBBBK.", "KkkK...KhhhK", "KKK....KKKKK"];
pub const LEGS_P: [&str; 4] = ["..KBBBBBK...", "...KBBBBK...", "...KhhhhhK..", "...KKKKKKK.."];
pub const LEGS_B: [&str; 4] = ["..KBBBBBBK..", ".KBBKKKbbbK.", "KhhK...KkkkK", "KKK....KKKKK"];
pub const LEGS_TUCK: [&str; 4] = ["..KBBBBBBK..", "..KbBBBBBBK.", "...KkkKhhhK.", "...KKKKKKK.."];
pub const LEGS_FALL: [&str; 4] = ["..KBBBBBBK..", "..KbbKKBBK..", "..KkkK.KhhK.", "..KKK..KKK.."];
pub const LEGS_CLIMB: [&str; 4] = ["..KBBBBBBK..", "..KBBKKBBK..", "..KhhK.KBBK.", "..KKK..KhhK."];

pub const SLIME: [&str; 12] = [
    "....KKKKKK....",
    "..KKpPPpppKK..",
    ".KpPPpppppppK.",
    ".KpPpppppppqK.",
    "KpPpWWppWWppqK",
    "KppWWKppWWKpqK",
    "KppWWKppWWKpqK",
    "KpppppppppppqK",
    "KppppqqqqpppqK",
    "KqpppppppppqqK",
    ".KqqqqqqqqqqK.",
    "..KKKKKKKKKK..",
];

pub const SLIME_SQUASH: [&str; 11] = [
    "...KKKKKKKK...",
    ".KKpPPpppppKK.",
    "KpPPpppppppppK",
    "KpPpWWppWWppqK",
    "KppWWKppWWKpqK",
    "KppWWKppWWKpqK",
    "KpppppppppppqK",
    "KppppqqqqpppqK",
    "KqpppppppppqqK",
    "KqqqqqqqqqqqqK",
    ".KKKKKKKKKKKK.",
];

pub const KEY: [&str; 7] = [
    ".KKKK........",
    "KYYYyK.......",
    "KYKKyKKKKKKKK",
    "KyKKyYYYYYYyK",
    "KygggKKKyKyKK",
    ".KgggK..KgKgK",
    "..KKK....K.K.",
];

pub type Buf = [[u8; 12]; 16];

pub fn compose(parts: &[(&[&str], i32)]) -> Buf {
    let mut b = [[CLEAR; 12]; 16];
    for &(rows, y0) in parts {
        for (r, row) in rows.iter().enumerate() {
            let y = y0 + r as i32;
            if !(0..16).contains(&y) {
                continue;
            }
            for (c, ch) in row.bytes().enumerate().take(12) {
                if let Some(p) = ink(ch) {
                    b[y as usize][c] = p;
                }
            }
        }
    }
    b
}

pub fn blit(cv: &mut Cv, x: i32, y: i32, b: &Buf, flip: bool, rot: bool, re: &dyn Fn(u8) -> u8) {
    for (r, row) in b.iter().enumerate() {
        for (c, &p) in row.iter().enumerate() {
            if p == CLEAR {
                continue;
            }
            let (r, c) = (r as i32, c as i32);
            let (dx, dy) = if rot { (if flip { r } else { 15 - r }, c) } else { (if flip { 11 - c } else { c }, r) };
            cv.put(x + dx, y + dy, re(p));
        }
    }
}

pub fn coin(cv: &mut Cv, x: i32, y: i32, phase: u32) {
    let hw = [4, 4, 4, 3, 2, 1, 2, 3][(phase % 8) as usize];
    let inside = |px: i32, py: i32| -> bool {
        if px < 0 || py < 0 || px >= 2 * hw || py >= 10 {
            return false;
        }
        let xx = 2 * px - (2 * hw - 1);
        let yy = 2 * py - 9;
        xx * xx * 100 + yy * yy * 4 * hw * hw <= 400 * hw * hw + hw * 40
    };
    let x0 = x + 4 - hw;
    for py in 0..10 {
        for px in 0..2 * hw {
            if !inside(px, py) {
                continue;
            }
            let edge = !inside(px - 1, py) || !inside(px + 1, py) || !inside(px, py - 1) || !inside(px, py + 1);
            let c = if edge {
                INK
            } else if hw == 1 {
                AU
            } else if px == 1 || (py == 1 && px < hw) {
                AU_L
            } else if px == 2 * hw - 2 || py == 8 {
                AU_D
            } else if hw >= 3 && px == hw && (3..7).contains(&py) {
                AU_D
            } else if hw >= 3 && px == hw - 1 && (3..7).contains(&py) {
                AU_L
            } else {
                AU
            };
            cv.put(x0 + px, y + py, c);
        }
    }
    if hw == 1 {
        cv.fill(x0, y + 1, 2, 8, AU);
        cv.fill(x0, y + 1, 1, 8, AU_L);
        cv.put(x0, y, INK);
        cv.put(x0 + 1, y, INK);
        cv.put(x0, y + 9, INK);
        cv.put(x0 + 1, y + 9, INK);
        cv.fill(x0 - 1, y + 1, 1, 8, INK);
        cv.fill(x0 + 2, y + 1, 1, 8, INK);
    }
}

pub fn glint(cv: &mut Cv, x: i32, y: i32, age: u32) {
    let r = [1, 2, 3, 2, 1][(age as usize).min(4)];
    cv.put(x, y, WHITE);
    for k in 1..=r {
        let c = if k == r { SUN } else { WHITE };
        cv.put(x - k, y, c);
        cv.put(x + k, y, c);
        cv.put(x, y - k, c);
        cv.put(x, y + k, c);
    }
}

pub fn flag(cv: &mut Cv, x: i32, y: i32, t: u32, seed: u32) {
    cv.fill(x + 1, y + 13, 7, 3, INK2);
    cv.fill(x + 2, y + 13, 5, 1, ST_L);
    cv.fill(x + 2, y + 14, 5, 1, ST);
    cv.fill(x + 3, y + 2, 3, 12, INK2);
    cv.fill(x + 4, y + 2, 1, 11, ST_LL);
    cv.fill(x + 2, y, 4, 3, INK);
    cv.fill(x + 3, y, 2, 2, AU);
    cv.put(x + 3, y, AU_L);
    let phase = (t / 5 + seed) as i32;
    let wave = [0, 0, 1, 1, 1, 0, 0, -1];
    let len = 10;
    for c in 0..len {
        let off = wave[((c - phase).rem_euclid(8)) as usize] * (c + 2) / 6;
        let slope = wave[((c + 1 - phase).rem_euclid(8)) as usize] - wave[((c - phase).rem_euclid(8)) as usize];
        let taper = c / 4;
        let top = y + 2 + off + taper / 2;
        let bot = y + 9 + off - taper / 2;
        for yy in top..bot {
            let c2 = if yy == top || yy == bot - 1 || c == len - 1 {
                INK
            } else if slope > 0 {
                RD_D
            } else if yy == top + 1 || slope < 0 {
                RD_L
            } else {
                RD
            };
            cv.put(x + 6 + c, yy, c2);
        }
        if (1..4).contains(&c) {
            let mid = y + 5 + off;
            cv.put(x + 6 + c, mid, WHITE);
            if c == 2 {
                cv.put(x + 6 + c, mid - 1, WHITE);
                cv.put(x + 6 + c, mid + 1, WHITE);
            }
        }
    }
}

pub fn lift(cv: &mut Cv, x: i32, y: i32, w: i32, roll: i32) {
    cv.fill(x, y, w, 6, INK2);
    cv.fill(x + 1, y + 1, w - 2, 1, ST_LL);
    cv.fill(x + 1, y + 2, w - 2, 2, ST_L);
    cv.fill(x + 1, y + 4, w - 2, 1, ST);
    for rx in (6..w - 6).step_by(8) {
        cv.put(x + rx, y + 2, ST);
        cv.put(x + rx, y + 3, ST_D);
    }
    for (ex, dir) in [(1i32, 1i32), (w - 5, -1)] {
        for k in 0..4i32 {
            for r in 0..3i32 {
                let stripe = ((k * dir) + r).rem_euclid(4) < 2;
                cv.put(x + ex + k, y + 2 + r, if stripe { AU } else { INK });
            }
        }
    }
    for gx in [x + 4, x + w - 5] {
        gear(cv, gx, y + 8, roll);
    }
}

fn gear(cv: &mut Cv, cx: i32, cy: i32, roll: i32) {
    for dy in -3..=3i32 {
        for dx in -3..=3i32 {
            let d2 = dx * dx + dy * dy;
            if d2 <= 10 {
                cv.put(cx + dx, cy + dy, if d2 >= 7 { INK2 } else { ST_D });
            }
        }
    }
    let spokes = [(0, -2), (2, 0), (0, 2), (-2, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
    let p = roll.rem_euclid(2) as usize;
    for k in 0..4 {
        let (dx, dy) = spokes[p * 4 + k];
        cv.put(cx + dx, cy + dy, ST_L);
    }
    cv.put(cx, cy, ST_LL);
}
