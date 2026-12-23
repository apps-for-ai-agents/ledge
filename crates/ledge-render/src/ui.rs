use crate::cv::Cv;
use crate::font::{text, text_width_at};
use crate::pal::*;
use crate::{Mark, MarkKind};

fn kind_colour(k: MarkKind) -> u8 {
    match k {
        MarkKind::Error => RD,
        MarkKind::Warning => AU,
        MarkKind::Ok => OK,
    }
}

pub fn trail(cv: &mut Cv, pts: &[(i32, i32)]) {
    let mut kept: Vec<(i32, i32)> = Vec::with_capacity(pts.len());
    for &(x, y) in pts {
        if kept.last().is_none_or(|&(lx, ly)| (x - lx).abs().max((y - ly).abs()) >= 6) {
            kept.push((x, y));
        }
    }
    for &(x, y) in &kept {
        cv.fill(x - 2, y - 1, 4, 2, INK);
        cv.fill(x - 1, y - 2, 2, 4, INK);
    }
    for &(x, y) in &kept {
        cv.fill(x - 1, y - 1, 2, 2, SUN);
    }
}

pub fn mark(cv: &mut Cv, m: &Mark) {
    let (x, y) = (m.tile.0.clamp(-64, 1 << 20) * 16, m.tile.1.clamp(-64, 1 << 20) * 16);
    let c = kind_colour(m.kind);
    cv.outline(x - 3, y - 3, 22, 22, INK);
    cv.outline(x - 2, y - 2, 20, 20, c);
    cv.outline(x - 1, y - 1, 18, 18, c);
    cv.outline(x, y, 16, 16, INK);
    if m.kind == MarkKind::Error {
        cv.fill(x + 11, y - 6, 11, 11, INK);
        cv.fill(x + 12, y - 5, 9, 9, c);
        for i in 0..5 {
            for (px, py) in [(x + 14 + i, y - 3 + i), (x + 18 - i, y - 3 + i)] {
                cv.put(px, py, WHITE);
            }
        }
    } else if m.kind == MarkKind::Ok {
        cv.fill(x + 11, y - 6, 11, 11, INK);
        cv.fill(x + 12, y - 5, 9, 9, c);
        for (px, py) in [(x + 14, y - 1), (x + 15, y), (x + 16, y + 1), (x + 17, y), (x + 18, y - 1), (x + 19, y - 2)] {
            cv.put(px, py, WHITE);
            cv.put(px, py - 1, WHITE);
        }
    }
}

pub fn label(cv: &mut Cv, m: &Mark, all: &[Mark], scale: i32) {
    let Some(label) = &m.label else { return };
    let (x, y) = (m.tile.0.clamp(-64, 1 << 20) * 16, m.tile.1.clamp(-64, 1 << 20) * 16);
    let c = kind_colour(m.kind);
    let (vx, vy, vw, vh) = (cv.ox, cv.oy, cv.w, cv.h);
    let mut s = scale.max(1);
    while s > 1 && text_width_at(label, s) + 6 * s > vw - 4 {
        s -= 1;
    }
    let max_chars = ((vw - 8) / (6 * s)).max(0) as usize;
    let txt: String = label.chars().take(max_chars).collect();
    if txt.is_empty() {
        return;
    }
    let pad = 2 * s;
    let pw = text_width_at(&txt, s) + 2 * pad + 2;
    let ph = 7 * s + 2 * pad + 2;
    let boxes: Vec<(i32, i32, i32, i32)> = all.iter().map(|o| (o.tile.0 * 16 - 4, o.tile.1 * 16 - 7, 27, 27)).collect();
    let fits = |lx: i32, ly: i32| lx >= vx + 2 && lx + pw <= vx + vw - 2 && ly >= vy + 2 && ly + ph <= vy + vh - 2;
    let clear = |lx: i32, ly: i32| boxes.iter().all(|&(bx, by, bw, bh)| lx + pw <= bx || bx + bw <= lx || ly + ph <= by || by + bh <= ly);
    let mid = y + 8 - ph / 2;
    let cx = (x + 8 - pw / 2).clamp(vx + 2, (vx + vw - pw - 2).max(vx + 2));
    let cands = [(x + 24, mid), (x - 8 - pw, mid), (cx, y - 10 - ph), (cx, y + 22)];
    let pick = cands.iter().copied().find(|&(a, b)| fits(a, b) && clear(a, b)).or_else(|| cands.iter().copied().find(|&(a, b)| fits(a, b))).unwrap_or(cands[0]);
    let lx = pick.0.clamp(vx + 2, (vx + vw - pw - 2).max(vx + 2));
    let ly = pick.1.clamp(vy + 2, (vy + vh - ph - 2).max(vy + 2));
    cv.fill(lx - 1, ly - 1, pw + 2, ph + 2, INK);
    cv.fill(lx, ly, pw, ph, c);
    cv.fill(lx + 1, ly + 1, pw - 2, ph - 2, BAR);
    cv.fill(lx + 1, ly + 1, 2 * s.min(2), ph - 2, c);
    text(cv, lx + 1 + pad + s.min(2), ly + 1 + pad, &txt, &|_| WHITE, s);
}

pub fn bar_height(scale: i32) -> i32 {
    11 * scale
}

pub fn bar(cv: &mut Cv, y: i32, s: &str, scale: i32) {
    let w = cv.w;
    let h = bar_height(scale);
    let (ox, oy) = (cv.ox, cv.oy);
    cv.fill(ox, y, w, h, BAR);
    cv.fill(ox, y + if y == oy { h - 1 } else { 0 }, w, 1, INK);
    let n = ((w - 5 * scale).max(0) / (6 * scale)) as usize;
    let txt: String = s.chars().take(n).collect();
    let up = txt.to_ascii_uppercase();
    let mut colours = vec![WHITE; txt.chars().count()];
    for (word, c) in [
        ("BEATABLE", OK),
        ("WON", OK),
        ("NOT BEATABLE", RD_L),
        ("UNREACHABLE", RD_L),
        ("DIED", RD_L),
        ("SOFTLOCK", RD_L),
        ("UNKNOWN", AU_L),
        ("SEARCH LIMIT", AU_L),
    ] {
        let mut from = 0;
        while let Some(i) = up[from..].find(word) {
            let at = from + i;
            let start = up[..at].chars().count();
            for k in start..(start + word.len()).min(colours.len()) {
                colours[k] = c;
            }
            from = at + word.len();
        }
    }
    text(cv, ox + 3 * scale, y + 2 * scale, &txt, &|i| colours.get(i).copied().unwrap_or(WHITE), scale);
}
