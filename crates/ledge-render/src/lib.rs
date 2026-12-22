use ledge_core::level::{Level, Mode, MoverKind, Tile, PX};
use ledge_core::physics::{Phys, State, World};

mod enc;
mod font;
#[cfg(test)]
mod tests;

pub use enc::encode_gif;
#[cfg(feature = "png")]
pub use enc::encode_png;
pub use font::{draw_text, text_width};

pub const TILE_PX: usize = 16;
const BAR_PX: usize = 11;

pub const PALETTE: [[u8; 3]; 32] = [
    [146, 196, 228],
    [124, 178, 220],
    [176, 216, 236],
    [22, 22, 34],
    [252, 252, 246],
    [64, 66, 86],
    [100, 104, 128],
    [142, 148, 170],
    [196, 202, 216],
    [92, 52, 40],
    [148, 90, 54],
    [200, 140, 84],
    [178, 112, 20],
    [246, 198, 52],
    [255, 244, 170],
    [136, 28, 48],
    [222, 62, 62],
    [128, 64, 168],
    [190, 132, 222],
    [36, 120, 64],
    [96, 196, 96],
    [72, 36, 104],
    [56, 104, 206],
    [34, 60, 130],
    [248, 200, 160],
    [206, 196, 160],
    [192, 182, 146],
    [30, 32, 46],
    [236, 236, 228],
    [255, 250, 210],
    [104, 148, 184],
    [204, 208, 220],
];

const SKY: u8 = 0;
const SKY_HI: u8 = 1;
const SKY_LO: u8 = 2;
const INK: u8 = 3;
const WHITE: u8 = 4;
const ST_D: u8 = 5;
const ST: u8 = 6;
const ST_L: u8 = 7;
const ST_LIT: u8 = 8;
const WD_D: u8 = 9;
const WD: u8 = 10;
const WD_L: u8 = 11;
const AU_D: u8 = 12;
const AU: u8 = 13;
const AU_L: u8 = 14;
const RD_D: u8 = 15;
const RD: u8 = 16;
const PU: u8 = 17;
const PU_L: u8 = 18;
const GR_D: u8 = 19;
const GR: u8 = 20;
const PU_D: u8 = 21;
const BL: u8 = 22;
const BL_D: u8 = 23;
const SKIN: u8 = 24;
const FL_A: u8 = 25;
const FL_B: u8 = 26;
const BAR: u8 = 27;
const TXT: u8 = 28;
const TRAIL: u8 = 29;
const TRACK: u8 = 30;
const METAL: u8 = 31;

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

#[derive(Clone, Default, Debug)]
pub struct Overlay {
    pub marks: Vec<Mark>,
    pub trail: Vec<(i32, i32)>,
    pub banner: Option<String>,
    pub status: Option<String>,
}

const STAND: [&str; 14] = [
    "...hhhh...",
    "..hhhhhhh.",
    "..hhffff..",
    "..hfffKf..",
    "..hffffff.",
    "...ffff...",
    "..eEEEEe..",
    ".eEEEEEEe.",
    ".fEEEEEEf.",
    "..EEEEEE..",
    "..UUUUUU..",
    "..UU..UU..",
    "..UU..UU..",
    "..KK..KKK.",
];

const JUMP: [&str; 14] = [
    "...hhhh...",
    "..hhhhhhh.",
    "..hhffff..",
    "..hfffKf.f",
    "..hffffffE",
    "...ffff.eE",
    "..eEEEEEE.",
    ".eEEEEEE..",
    "fEEEEEEE..",
    "..EEEEEE..",
    "..UUUUUUU.",
    "..UU..UUUU",
    "..UU....KK",
    "..KK......",
];

const CLIMB: [&str; 14] = [
    "f..hhhh...",
    "E.hhhhhh..",
    "E.hhhhhh..",
    "E.hhhhhh..",
    "Ee.hhhh..f",
    ".eEEEEEEeE",
    "..EEEEEE.E",
    "..EEEEEE..",
    "..EEEEEE..",
    "..eEEEEe..",
    "..UUUUUU..",
    "..UU..UU..",
    "..UU..UU..",
    "..KK..KK..",
];

const TOP: [&str; 10] = [
    "..hhhhh...",
    ".hhhhhhh..",
    ".hhhfffff.",
    ".hhfffKfK.",
    "..hffffff.",
    "..eEEEEe..",
    ".fEEEEEEf.",
    "..EEEEEE..",
    "..UU..UU..",
    "..KK..KK..",
];

const BLOB: [&str; 12] = [
    "....KKKK....",
    "..KKpPPpKK..",
    ".KpPPppppqK.",
    "KpPppppppqqK",
    "KpPWWppWWpqK",
    "KppWKppWKpqK",
    "KppWKppWKpqK",
    "KppppppppqqK",
    "KpppRRRRpqqK",
    "KqpppppppqqK",
    ".KqqqqqqqqK.",
    "..KKKKKKKK..",
];

const FLAG: [&str; 14] = [
    "RR........",
    "RRRRR.....",
    "RRRRRRRR..",
    "RRRRRRRRRR",
    "rrrrrrrr..",
    "rrrrr.....",
    "rr........",
    "RR........",
    "RRRRR.....",
    "RRRRRRR...",
    "RRRRRRRRR.",
    "rrrrrrrrrr",
    "rrrrr.....",
    "rr........",
];

const COIN: [&str; 8] = [
    "..gggg..", ".gYYyyg.", "gYyyyyyg", "gYyygyyg", "gyyygyyg", "gyyygyyg", ".gyyyyg.", "..gggg..",
];

const KEY: [&str; 6] = [
    ".YYyy........",
    "YYyyyg.......",
    "Yy..yYYYYYYYY",
    "yg..ygggggggg",
    "yggggg...g.gg",
    ".gggg....g.gg",
];

fn ink(c: u8) -> Option<u8> {
    Some(match c {
        b'K' => INK,
        b'W' => WHITE,
        b'h' => WD_D,
        b'g' => AU_D,
        b'y' => AU,
        b'Y' => AU_L,
        b'R' => RD,
        b'r' => RD_D,
        b'p' => PU,
        b'P' => PU_L,
        b'q' => PU_D,
        b'e' => GR_D,
        b'E' => GR,
        b'U' => BL_D,
        b'f' => SKIN,
        _ => return None,
    })
}

pub(crate) fn put(f: &mut Frame, x: i32, y: i32, c: u8) {
    if x >= 0 && y >= 0 && (x as usize) < f.w && (y as usize) < f.h {
        f.px[y as usize * f.w + x as usize] = c;
    }
}

fn fill(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: u8) {
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w).min(f.w as i32), (y + h).min(f.h as i32));
    for yy in y0..y1 {
        for xx in x0..x1 {
            f.px[yy as usize * f.w + xx as usize] = c;
        }
    }
}

fn outline(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: u8) {
    fill(f, x, y, w, 1, c);
    fill(f, x, y + h - 1, w, 1, c);
    fill(f, x, y, 1, h, c);
    fill(f, x + w - 1, y, 1, h, c);
}

fn sprite(f: &mut Frame, x: i32, y: i32, rows: &[&str], flip: bool, rot: bool, re: &dyn Fn(u8) -> u8) {
    let h = rows.len() as i32;
    for (r, row) in rows.iter().enumerate() {
        let w = row.len() as i32;
        for (c, ch) in row.bytes().enumerate() {
            if let Some(p) = ink(ch) {
                let (r, c) = (r as i32, c as i32);
                let (mut dx, dy, ww) = if rot { (r, w - 1 - c, h) } else { (c, r, w) };
                if flip {
                    dx = ww - 1 - dx;
                }
                put(f, x + dx, y + dy, re(p));
            }
        }
    }
}

fn plain(f: &mut Frame, x: i32, y: i32, rows: &[&str], flip: bool) {
    sprite(f, x, y, rows, flip, false, &|c| c);
}

fn background(f: &mut Frame, mode: Mode) {
    let h = f.h.max(1);
    for y in 0..f.h {
        let b = (y * 3 / h).min(2);
        let edge = (b + 1) * h / 3;
        for x in 0..f.w {
            f.px[y * f.w + x] = if mode == Mode::TopDown {
                if (x / TILE_PX + y / TILE_PX).is_multiple_of(2) {
                    FL_A
                } else {
                    FL_B
                }
            } else {
                let bands = [SKY_HI, SKY, SKY_LO];
                let d = edge.saturating_sub(y);
                let mix = b < 2 && ((d <= 2 && (x + y) % 2 == 0) || (d > 2 && d <= 4 && (x + 2 * (y % 2)) % 4 == 0));
                bands[if mix { b + 1 } else { b }]
            };
        }
    }
}

fn dots(f: &mut Frame, x0: i32, y0: i32, x1: i32, y1: i32) {
    if y0 == y1 {
        for x in x0..x1 {
            if x.rem_euclid(3) == 0 {
                put(f, x, y0, TRACK);
            }
        }
    } else {
        for y in y0..y1 {
            if y.rem_euclid(3) == 0 {
                put(f, x0, y, TRACK);
            }
        }
    }
}

fn tracks(f: &mut Frame, lvl: &Level) {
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
            dots(f, bx0 / PX, y, bx1 / PX, y);
        } else {
            let x = (bx0 + m.w / 2) / PX;
            dots(f, x, by0 / PX, x, by1 / PX);
        }
    }
    for ty in 0..lvl.h {
        for tx in 0..lvl.w {
            let (x, y) = (tx * 16, ty * 16);
            if done[lvl.idx(tx, ty)] {
                continue;
            }
            match lvl.char_at(tx, ty) {
                b'~' => dots(f, x, y + 8, x + 16, y + 8),
                b'|' => dots(f, x + 8, y, x + 8, y + 16),
                _ => {}
            }
        }
    }
}

fn stone(f: &mut Frame, lvl: &Level, tx: i32, ty: i32) {
    let lit = ty > 0 && lvl.tile(tx, ty - 1) != Tile::Solid;
    let shade = ty + 1 < lvl.h && lvl.tile(tx, ty + 1) != Tile::Solid;
    for py in 0..16 {
        for px in 0..16 {
            let (gx, gy) = (tx * 16 + px, ty * 16 + py);
            let row = gy.rem_euclid(8);
            let jx = (gx + if gy.rem_euclid(16) >= 8 { 6 } else { 0 }).rem_euclid(12);
            let n = (gx.wrapping_mul(73) ^ gy.wrapping_mul(151)).rem_euclid(23);
            let mut c = if row == 7 || jx == 11 {
                ST_D
            } else if row == 0 || jx == 0 {
                ST_L
            } else if n == 0 {
                ST_D
            } else if n == 1 {
                ST_L
            } else {
                ST
            };
            if lit && py < 2 {
                c = if py == 0 { ST_LIT } else { ST_L };
            }
            if shade && py == 15 {
                c = ST_D;
            }
            put(f, gx, gy, c);
        }
    }
}

fn plank(f: &mut Frame, x: i32, y: i32) {
    fill(f, x, y, 16, 1, WD_L);
    fill(f, x, y + 1, 16, 2, WD);
    fill(f, x, y + 3, 16, 1, WD_D);
    put(f, x + 7, y + 1, WD_D);
    put(f, x + 7, y + 2, WD_D);
    for bx in [2, 13] {
        fill(f, x + bx, y + 4, 1, 2, WD_D);
    }
}

fn ladder(f: &mut Frame, x: i32, y: i32) {
    for py in 0..16 {
        for (px, c) in [(2, WD_L), (3, WD), (12, WD_L), (13, WD_D)] {
            put(f, x + px, y + py, c);
        }
        let c = match py % 4 {
            1 => WD_L,
            2 => WD_D,
            _ => continue,
        };
        fill(f, x + 4, y + py, 8, 1, c);
    }
}

fn spikes(f: &mut Frame, x: i32, y: i32) {
    for cx in [x + 4, x + 12] {
        for r in 0..8 {
            let hw = (r + 2) / 2;
            for c in cx - hw..cx + hw {
                let col = if c == cx - hw || c == cx + hw - 1 {
                    ST_D
                } else if c < cx {
                    METAL
                } else {
                    ST_L
                };
                put(f, c, y + 6 + r, col);
            }
        }
        put(f, cx - 1, y + 6, WHITE);
    }
    fill(f, x, y + 14, 16, 1, ST_D);
    fill(f, x, y + 15, 16, 1, ST);
}

fn door(f: &mut Frame, x: i32, y: i32, open: bool) {
    if open {
        fill(f, x + 1, y + 1, 14, 15, INK);
        fill(f, x + 2, y + 2, 12, 13, BAR);
    } else {
        for px in 1..15 {
            let c = if px == 1 {
                WD_L
            } else if px % 4 == 0 {
                WD_D
            } else {
                WD
            };
            fill(f, x + px, y + 1, 1, 15, c);
        }
        for by in [3, 12] {
            fill(f, x + 1, y + by, 14, 1, ST_D);
            put(f, x + 3, y + by, ST_LIT);
            put(f, x + 12, y + by, ST_LIT);
        }
        fill(f, x + 9, y + 6, 4, 5, AU);
        put(f, x + 9, y + 6, AU_L);
        put(f, x + 10, y + 7, INK);
        put(f, x + 11, y + 7, INK);
        fill(f, x + 10, y + 8, 2, 2, INK);
    }
    fill(f, x, y, 16, 1, WD_D);
    fill(f, x, y, 1, 16, WD_D);
    fill(f, x + 15, y, 1, 16, WD_D);
}

fn goal(f: &mut Frame, x: i32, y: i32, t: u32) {
    fill(f, x + 3, y + 2, 1, 13, METAL);
    fill(f, x + 4, y + 2, 1, 13, ST_L);
    fill(f, x + 3, y, 2, 2, AU);
    put(f, x + 3, y, AU_L);
    fill(f, x + 1, y + 14, 6, 2, ST_D);
    fill(f, x + 2, y + 14, 4, 1, ST);
    let rows = if (t / 15).is_multiple_of(2) { &FLAG[..7] } else { &FLAG[7..] };
    plain(f, x + 5, y + 2, rows, false);
}

fn cell(f: &mut Frame, lvl: &Level, st: &State, tx: i32, ty: i32) {
    let (x, y) = (tx * 16, ty * 16);
    let i = lvl.idx(tx, ty);
    match lvl.tile(tx, ty) {
        Tile::Solid => stone(f, lvl, tx, ty),
        Tile::OneWay => plank(f, x, y),
        Tile::Ladder => ladder(f, x, y),
        Tile::Spike => spikes(f, x, y),
        Tile::Door => {
            let d = lvl.cell_door[i];
            door(f, x, y, d >= 0 && st.doors & (1 << d) != 0)
        }
        Tile::Empty => {}
    }
    let c = lvl.cell_coin[i];
    if c >= 0 && st.coins & (1u64 << c) == 0 {
        plain(f, x + 4, y + 4, &COIN, false);
    }
    let k = lvl.cell_key[i];
    if k >= 0 && st.got_keys & (1u16 << k) == 0 {
        sprite(f, x + 2, y + 6, &KEY, false, false, &|_| ST_D);
        plain(f, x + 1, y + 5, &KEY, false);
    }
    if lvl.cell_goal[i] {
        goal(f, x, y, st.t);
    }
}

fn movers(f: &mut Frame, lvl: &Level, t: u32) {
    for kind in [MoverKind::Platform, MoverKind::Enemy] {
        for m in lvl.movers.iter().filter(|m| m.kind == kind) {
            let (ux, uy) = m.pos(t);
            let (x, y) = (ux.div_euclid(PX), uy.div_euclid(PX));
            if kind == MoverKind::Platform {
                let w = (m.w / PX).max(2);
                fill(f, x, y, w, 1, METAL);
                fill(f, x, y + 1, w, 3, BL);
                fill(f, x, y + 4, w, 1, BL_D);
                fill(f, x + 1, y + 5, w - 2, 1, INK);
                for rx in (3..w - 2).step_by(6) {
                    put(f, x + rx, y + 2, METAL);
                }
                fill(f, x, y, 1, 5, BL_D);
                fill(f, x + w - 1, y, 1, 5, BL_D);
            } else {
                let nx = m.pos(t.saturating_add(1)).0;
                let left = nx < ux || (nx == ux && m.pos(t.saturating_sub(1)).0 > ux);
                let bob = (t / 12) % 2 == 1;
                let rows: Vec<&str> = if bob {
                    BLOB.iter().enumerate().filter(|(r, _)| *r != 3).map(|(_, s)| *s).collect()
                } else {
                    BLOB.to_vec()
                };
                plain(f, x, y + bob as i32, &rows, left);
            }
        }
    }
}

fn player(f: &mut Frame, lvl: &Level, st: &State, phys: &Phys) {
    let (bx, by) = (st.x.div_euclid(PX), st.y.div_euclid(PX));
    let (bw, bh) = (phys.pw / PX, phys.ph / PX);
    let flip = st.face < 0;
    let top = lvl.mode == Mode::TopDown;
    let rows: &[&str] = if top {
        &TOP
    } else if st.climbing() {
        &CLIMB
    } else if !st.grounded() && !st.dead() && st.t > 0 {
        &JUMP
    } else {
        &STAND
    };
    let (sw, sh) = (10, rows.len() as i32);
    let (sx, sy) = (bx + (bw - sw) / 2, by + bh - sh);
    if st.dead() {
        let red = |c: u8| match c {
            GR => RD,
            GR_D | BL_D => RD_D,
            other => other,
        };
        let (hx, hy) = if top {
            sprite(f, sx, sy, rows, flip, false, &red);
            (sx + 5, sy - 2)
        } else {
            sprite(f, sx - 2, by + bh - 10, rows, flip, true, &red);
            (if flip { sx + 9 } else { sx + 1 }, by + bh - 12)
        };
        for (dx, dy) in [(-3, 0), (0, -2), (3, 0)] {
            put(f, hx + dx, hy + dy, AU_L);
        }
        return;
    }
    let flip = if st.climbing() { st.y.div_euclid(5 * PX) % 2 == 0 } else { flip };
    plain(f, sx, sy, rows, flip);
    if st.won() {
        let tw = (st.t / 6).is_multiple_of(2);
        for (i, (dx, dy)) in [(-4, -3), (11, 0), (4, -7)].iter().enumerate() {
            let (cx, cy) = (sx + dx, sy + dy);
            let c = if (i % 2 == 0) == tw { AU_L } else { WHITE };
            put(f, cx, cy, c);
            put(f, cx - 1, cy, c);
            put(f, cx + 1, cy, c);
            put(f, cx, cy - 1, c);
            put(f, cx, cy + 1, c);
        }
    }
}

fn mark(f: &mut Frame, m: &Mark) {
    let (x, y) = (m.tile.0.clamp(-64, 1 << 20) * 16, m.tile.1.clamp(-64, 1 << 20) * 16);
    let c = [RD, AU, GR][m.kind as usize];
    outline(f, x - 3, y - 3, 22, 22, INK);
    outline(f, x - 2, y - 2, 20, 20, c);
    outline(f, x - 1, y - 1, 18, 18, c);
    outline(f, x, y, 16, 16, INK);
    if m.kind == MarkKind::Error {
        fill(f, x + 12, y - 5, 9, 9, INK);
        fill(f, x + 13, y - 4, 7, 7, c);
        for i in 0..5 {
            put(f, x + 14 + i, y - 3 + i, WHITE);
            put(f, x + 18 - i, y - 3 + i, WHITE);
        }
    }
}

fn label(f: &mut Frame, m: &Mark) {
    let (x, y) = (m.tile.0.clamp(-64, 1 << 20) * 16, m.tile.1.clamp(-64, 1 << 20) * 16);
    let c = [RD, AU, GR][m.kind as usize];
    if let Some(label) = &m.label {
        let (fw, fh) = (f.w as i32, f.h as i32);
        let max_chars = ((fw - 4) / 6).max(0) as usize;
        let text: String = label.chars().take(max_chars).collect();
        if text.is_empty() {
            return;
        }
        let pw = text_width(&text) as i32 + 4;
        let mut lx = x + 20;
        if lx + pw > fw {
            lx = x - 4 - pw;
        }
        let lx = lx.clamp(0, (fw - pw).max(0));
        let ly = (y + 3).clamp(0, (fh - 11).max(0));
        fill(f, lx, ly, pw, 11, BAR);
        outline(f, lx, ly, pw, 11, c);
        draw_text(f, lx + 2, ly + 2, &text, TXT);
    }
}

fn scene(f: &mut Frame, lvl: &Level, st: &State, phys: &Phys, ov: &Overlay) {
    background(f, lvl.mode);
    tracks(f, lvl);
    for ty in 0..lvl.h {
        for tx in 0..lvl.w {
            cell(f, lvl, st, tx, ty);
        }
    }
    movers(f, lvl, st.t);
    for &(x, y) in &ov.trail {
        fill(f, x.div_euclid(PX) - 1, y.div_euclid(PX) - 1, 2, 2, TRAIL);
    }
    for m in &ov.marks {
        mark(f, m);
    }
    player(f, lvl, st, phys);
    for m in &ov.marks {
        label(f, m);
    }
}

fn bar(f: &mut Frame, y: usize, s: &str) {
    fill(f, 0, y as i32, f.w as i32, BAR_PX as i32, BAR);
    let n = (f.w.saturating_sub(5)) / 6;
    let text: String = s.chars().take(n).collect();
    draw_text(f, 3, y as i32 + 2, &text, TXT);
}

pub fn draw(lvl: &Level, st: &State, phys: &Phys, ov: &Overlay) -> Frame {
    let lw = lvl.w.max(1) as usize * TILE_PX;
    let lh = lvl.h.max(1) as usize * TILE_PX;
    let top = if ov.banner.is_some() { BAR_PX } else { 0 };
    let bot = if ov.status.is_some() { BAR_PX } else { 0 };
    let mut f = Frame {
        w: lw,
        h: lh,
        px: vec![SKY; lw * lh],
    };
    scene(&mut f, lvl, st, phys, ov);
    if top + bot == 0 {
        return f;
    }
    let mut out = Frame {
        w: lw,
        h: lh + top + bot,
        px: vec![BAR; lw * (lh + top + bot)],
    };
    out.px[top * lw..(top + lh) * lw].copy_from_slice(&f.px);
    if let Some(s) = &ov.banner {
        bar(&mut out, 0, s);
    }
    if let Some(s) = &ov.status {
        bar(&mut out, top + lh, s);
    }
    out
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
        let [r, g, b] = PALETTE[(p & 31) as usize];
        out.extend_from_slice(&[r, g, b, 255]);
    }
    out
}

pub fn render_run(lvl: &Level, inputs: &[u8], every: usize, ov: &Overlay) -> Vec<Frame> {
    let world = World::new(lvl);
    let phys = world.phys;
    let every = every.max(1);
    let centre = |s: &State| (s.x + phys.pw / 2, s.y + phys.ph / 2);
    let mut st = world.spawn();
    let mut ov = ov.clone();
    ov.trail.push(centre(&st));
    let mut frames = vec![draw(lvl, &st, &phys, &ov)];
    for (i, &b) in inputs.iter().enumerate() {
        world.step(&mut st, b);
        let n = i + 1;
        let end = st.over() || n == inputs.len();
        if n % 3 == 0 || end {
            ov.trail.push(centre(&st));
        }
        if n % every == 0 || end {
            frames.push(draw(lvl, &st, &phys, &ov));
        }
        if st.over() {
            break;
        }
    }
    let last = frames[frames.len() - 1].clone();
    for _ in 0..60usize.div_ceil(every) {
        frames.push(last.clone());
    }
    frames
}
