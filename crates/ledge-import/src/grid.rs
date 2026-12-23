use crate::names::mode_value;
use crate::Imported;
use ledge_core::level::{fmt_num, Level, Severity};

pub(crate) const MAX_SIDE: i32 = 512;

pub(crate) struct Line {
    pub enemy: bool,
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub width: i32,
    pub speed: Option<f64>,
}

type Clash = (u8, u8, usize, Vec<(i32, i32)>);
type Path = ((i32, i32), (i32, i32), bool);

pub(crate) struct Canvas {
    pub w: i32,
    pub h: i32,
    cells: Vec<u8>,
    seq: Vec<u32>,
    next: u32,
    log: Vec<(String, usize)>,
    clashes: Vec<Clash>,
    outside: usize,
    pub lines: Vec<Line>,
    pub header: Vec<(String, String)>,
}

fn rank(c: u8) -> u8 {
    match c {
        b'@' | b'G' => 9,
        b'D' | b'k' => 8,
        b'o' => 7,
        b'E' | b'M' => 6,
        b'^' => 5,
        b'H' => 4,
        b'=' => 3,
        b'#' => 2,
        b'~' | b'|' => 1,
        _ => 0,
    }
}

fn blocked(c: u8) -> bool {
    matches!(c, b'#' | b'D' | b'=')
}

pub(crate) fn span(a: f64, b: f64, t: f64) -> (i32, i32) {
    let lo = ((a - t / 2.0) / t).ceil();
    let hi = ((b - t / 2.0) / t).ceil();
    if hi > lo {
        (lo as i32, hi as i32)
    } else {
        let m = ((a + b) / 2.0 / t).floor() as i32;
        (m, m.saturating_add(1))
    }
}

pub(crate) fn path_line(start: (i32, i32), pts: &[(i32, i32)]) -> Result<Path, String> {
    let all: Vec<(i32, i32)> = std::iter::once(start).chain(pts.iter().copied()).collect();
    if all.iter().all(|p| *p == start) {
        return Err("the path does not move".into());
    }
    if all.iter().all(|p| p.1 == start.1) {
        let lo = all.iter().map(|p| p.0).min().unwrap_or(start.0);
        let hi = all.iter().map(|p| p.0).max().unwrap_or(start.0);
        let y = start.1;
        return Ok(if start.0 == hi {
            (start, (lo, y), false)
        } else if start.0 == lo {
            (start, (hi, y), false)
        } else {
            ((lo, y), (hi, y), true)
        });
    }
    if all.iter().all(|p| p.0 == start.0) {
        let lo = all.iter().map(|p| p.1).min().unwrap_or(start.1);
        let hi = all.iter().map(|p| p.1).max().unwrap_or(start.1);
        let x = start.0;
        return Ok(if start.1 == hi {
            (start, (x, lo), false)
        } else if start.1 == lo {
            (start, (x, hi), false)
        } else {
            ((x, lo), (x, hi), true)
        });
    }
    Err("the path is not one straight horizontal or vertical line".into())
}

fn clean_name(n: &str) -> String {
    let mut s: String = n.chars().map(|c| if c.is_control() || c == '#' || c == ';' { ' ' } else { c }).collect();
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const NUMS: &[(&str, f64, f64)] = &[
    ("jump", 0.5, 20.0),
    ("speed", 1.0, 30.0),
    ("cycle", 0.5, 30.0),
    ("time", 1.0, 600.0),
    ("enemy_speed", 0.25, 20.0),
    ("platform_speed", 0.25, 20.0),
];

pub(crate) fn settings(c: &mut Canvas, get: &dyn Fn(&str) -> Option<String>, src: &str) -> &'static str {
    let mode = match get("mode") {
        Some(v) => match mode_value(&v) {
            Some(m) => {
                c.note(format!("mode: {m} (from the {src} `mode`)"));
                m
            }
            None => {
                c.note(format!("mode: the {src} `mode` = `{v}` is neither platformer nor topdown; using platformer"));
                "platformer"
            }
        },
        None => {
            c.note(format!(
                "mode: no {src} `mode`; using platformer (set a {src} `mode` = topdown for a top-down map)"
            ));
            "platformer"
        }
    };
    for (k, lo, hi) in NUMS {
        if let Some(v) = get(k) {
            match v.trim().parse::<f64>() {
                Ok(x) if x.is_finite() && x >= *lo && x <= *hi => {
                    c.header.push((k.to_string(), fmt_num(x)));
                    c.note(format!("{k}: {} (from the {src} `{k}`)", fmt_num(x)));
                }
                _ => c.note(format!("the {src} `{k}` = `{v}` ignored: Ledge's `{k}` is a number from {lo} to {hi}")),
            }
        }
    }
    if let Some(v) = get("coins") {
        match v.trim().to_ascii_lowercase().as_str() {
            "all" | "required" | "need_all" => {
                c.header.push(("coins".into(), "all".into()));
                c.note(format!("coins: all (from the {src} `coins`)"));
            }
            "any" | "optional" | "bonus" => {}
            _ => c.note(format!("the {src} `coins` = `{v}` ignored: use `all` or `optional`")),
        }
    }
    mode
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Result<Canvas, String> {
        if w <= 0 || h <= 0 {
            return Err(format!("the map is {w}x{h} tiles; there is nothing to import"));
        }
        if w > MAX_SIDE || h > MAX_SIDE {
            return Err(format!(
                "the map is {w}x{h} tiles; Ledge levels are at most {MAX_SIDE}x{MAX_SIDE} tiles, so split the map into smaller levels"
            ));
        }
        let n = (w * h) as usize;
        Ok(Canvas {
            w,
            h,
            cells: vec![b'.'; n],
            seq: vec![0; n],
            next: 0,
            log: Vec::new(),
            clashes: Vec::new(),
            outside: 0,
            lines: Vec::new(),
            header: Vec::new(),
        })
    }

    pub fn note(&mut self, s: impl Into<String>) {
        self.log.push((s.into(), 0));
    }

    pub fn count(&mut self, key: String, n: usize) {
        if n == 0 {
            return;
        }
        match self.log.iter_mut().find(|e| e.1 > 0 && e.0 == key) {
            Some(e) => e.1 += n,
            None => self.log.push((key, n)),
        }
    }

    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return b'.';
        }
        self.cells[(y * self.w + x) as usize]
    }

    pub fn has(&self, c: u8) -> bool {
        self.cells.contains(&c)
    }

    pub fn covers_most(&self, n: usize) -> bool {
        n * 10 >= self.cells.len() * 9
    }

    pub fn put(&mut self, x: i32, y: i32, c: u8) -> bool {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            self.outside += 1;
            return false;
        }
        let i = (y * self.w + x) as usize;
        let old = self.cells[i];
        if old == c {
            return true;
        }
        if old != b'.' {
            if rank(old) >= rank(c) {
                self.clash(old, c, x, y);
                return false;
            }
            self.clash(c, old, x, y);
        }
        self.cells[i] = c;
        if c == b'@' {
            self.seq[i] = self.next;
            self.next += 1;
        }
        true
    }

    pub fn force(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.cells[(y * self.w + x) as usize] = c;
        }
    }

    pub fn fill(&mut self, xs: (i32, i32), ys: (i32, i32), c: u8) -> usize {
        let (x0, x1) = (xs.0.max(0), xs.1.min(self.w));
        let (y0, y1) = (ys.0.max(0), ys.1.min(self.h));
        if x0 >= x1 || y0 >= y1 {
            self.outside += 1;
            return 0;
        }
        for y in y0..y1 {
            for x in x0..x1 {
                self.put(x, y, c);
            }
        }
        ((x1 - x0) * (y1 - y0)) as usize
    }

    fn clash(&mut self, win: u8, lose: u8, x: i32, y: i32) {
        match self.clashes.iter_mut().find(|e| e.0 == win && e.1 == lose) {
            Some(e) => {
                e.2 += 1;
                if e.3.len() < 5 {
                    e.3.push((x, y));
                }
            }
            None => self.clashes.push((win, lose, 1, vec![(x, y)])),
        }
    }

    pub fn guess_solid(&mut self, unknown: Vec<(String, Vec<(i32, i32)>)>) {
        if unknown.is_empty() || self.has(b'#') {
            return;
        }
        if unknown.len() == 1 && self.covers_most(unknown[0].1.len()) {
            self.note(format!(
                "nothing is solid: {} covers nearly the whole map, so it reads as floor; name the collision layer Ground, Walls or Collision (or mark it with `ledge` = #)",
                unknown[0].0
            ));
        } else if unknown.len() == 1 {
            let (label, cells) = &unknown[0];
            for &(x, y) in cells {
                self.put(x, y, b'#');
            }
            self.note(format!(
                "guess: nothing else is solid, so the {} unexplained tiles of {label} became `#`; name that layer Ground, Walls or Collision (or mark it with `ledge` = #) to make this explicit",
                cells.len()
            ));
        } else {
            let names: Vec<&str> = unknown.iter().map(|u| u.0.as_str()).collect();
            self.note(format!(
                "nothing is solid: {} have tiles with no known meaning; name the collision layer Ground, Walls or Collision (or mark it with `ledge` = #)",
                names.join(", ")
            ));
        }
    }

    fn fix_lines(&mut self, tail: &mut Vec<String>) {
        let (w, h) = (self.w, self.h);
        let lines = std::mem::take(&mut self.lines);
        for mut l in lines {
            let kind = if l.enemy { "enemy" } else { "platform" };
            let ch = if l.enemy { b'E' } else { b'M' };
            let clamp = |p: (i32, i32)| (p.0.clamp(0, w - 1), p.1.clamp(0, h - 1));
            let (f, t) = (clamp(l.from), clamp(l.to));
            if (f, t) != (l.from, l.to) {
                tail.push(format!(
                    "{kind} path {},{} to {},{} reached outside the map; clamped to {},{} to {},{}",
                    l.from.0, l.from.1, l.to.0, l.to.1, f.0, f.1, t.0, t.1
                ));
                l.from = f;
                l.to = t;
            }
            let y = l.from.1;
            if l.enemy
                && y == l.to.1
                && y > 0
                && blocked(self.get(l.from.0, y))
                && blocked(self.get(l.to.0, y))
                && !blocked(self.get(l.from.0, y - 1))
                && !blocked(self.get(l.to.0, y - 1))
            {
                l.from.1 -= 1;
                l.to.1 -= 1;
                tail.push(format!(
                    "enemy path {},{} to {},{} ran inside solid tiles (drawn at its feet); moved up one row",
                    l.from.0, y, l.to.0, y
                ));
            }
            if l.width > 32 {
                tail.push(format!("platform at {},{} is {} tiles wide; Ledge allows 32", l.from.0, l.from.1, l.width));
                l.width = 32;
            }
            if l.from == l.to {
                for i in 0..l.width.max(1) {
                    self.put(l.from.0 + i, l.from.1, ch);
                }
                tail.push(format!("{kind} path at {},{} has no length; placed as `{}`", l.from.0, l.from.1, ch as char));
                continue;
            }
            self.lines.push(l);
        }
    }

    fn fix_starts(&mut self, tail: &mut Vec<String>) {
        let mut starts: Vec<(u32, i32, i32)> = Vec::new();
        for (i, c) in self.cells.iter().enumerate() {
            if *c == b'@' {
                starts.push((self.seq[i], i as i32 % self.w, i as i32 / self.w));
            }
        }
        starts.sort();
        if starts.len() > 1 {
            for &(_, x, y) in &starts[1..] {
                self.cells[(y * self.w + x) as usize] = b'.';
            }
            let rest: Vec<String> = starts[1..].iter().take(8).map(|s| format!("{},{}", s.1, s.2)).collect();
            tail.push(format!(
                "{} player starts found; kept the first one placed, at {},{}, and removed {}",
                starts.len(),
                starts[0].1,
                starts[0].2,
                rest.join(" ")
            ));
        }
    }

    fn cap(&mut self, c: u8, max: usize, repl: u8, what: &str, tail: &mut Vec<String>) {
        let idx: Vec<usize> = (0..self.cells.len()).filter(|&i| self.cells[i] == c).collect();
        if idx.len() > max {
            for &i in &idx[max..] {
                self.cells[i] = repl;
            }
            tail.push(format!(
                "{} {what}; Ledge allows {max}, so the last {} (row by row) became `{}`",
                idx.len(),
                idx.len() - max,
                repl as char
            ));
        }
    }

    fn cap_movers(&mut self, tail: &mut Vec<String>) {
        let w = self.w as usize;
        let mut units: Vec<Vec<usize>> = Vec::new();
        for row in 0..self.h as usize {
            let mut x = 0;
            while x < w {
                let i = row * w + x;
                match self.cells[i] {
                    b'E' => {
                        units.push(vec![i]);
                        x += 1;
                    }
                    b'M' => {
                        let mut run = Vec::new();
                        while x < w && self.cells[row * w + x] == b'M' {
                            run.push(row * w + x);
                            x += 1;
                        }
                        units.push(run);
                    }
                    _ => x += 1,
                }
            }
        }
        let total = units.len() + self.lines.len();
        if total > 31 {
            let mut excess = total - 31;
            while excess > 0 {
                match units.pop() {
                    Some(u) => {
                        for i in u {
                            self.cells[i] = b'.';
                        }
                    }
                    None => {
                        self.lines.pop();
                    }
                }
                excess -= 1;
            }
            tail.push(format!(
                "{total} enemies and moving platforms; Ledge allows 31, so {} were removed (the last ones on the map first)",
                total - 31
            ));
        }
    }

    fn text(&self, name: Option<&str>, mode: &str) -> String {
        let mut s = String::new();
        if let Some(n) = name.map(clean_name).filter(|n| !n.is_empty()) {
            s.push_str(&format!("name: {n}\n"));
        }
        s.push_str(&format!("mode: {mode}\n"));
        for (k, v) in &self.header {
            s.push_str(&format!("{k}: {v}\n"));
        }
        s.push_str("map:\n");
        for row in self.cells.chunks(self.w as usize) {
            s.extend(row.iter().map(|&b| b as char));
            s.push('\n');
        }
        if !self.lines.is_empty() {
            s.push_str("\nentities:\n");
            for l in &self.lines {
                if l.enemy {
                    s.push_str(&format!("enemy {},{} to {},{}", l.from.0, l.from.1, l.to.0, l.to.1));
                } else if l.width > 1 {
                    s.push_str(&format!("platform {},{} to {},{} width {}", l.from.0, l.from.1, l.to.0, l.to.1, l.width));
                } else {
                    s.push_str(&format!("platform {},{} to {},{}", l.from.0, l.from.1, l.to.0, l.to.1));
                }
                if let Some(sp) = l.speed {
                    s.push_str(&format!(" speed {}", fmt_num(sp)));
                }
                s.push('\n');
            }
        }
        s
    }

    pub fn finish(mut self, name: Option<String>, mode: &str, front: Vec<String>) -> Result<Imported, String> {
        let mut tail = Vec::new();
        self.fix_lines(&mut tail);
        for (win, lose, n, at) in &self.clashes {
            let pos: Vec<String> = at.iter().map(|p| format!("{},{}", p.0, p.1)).collect();
            let more = if *n > at.len() {
                format!(" and {} more", n - at.len())
            } else {
                String::new()
            };
            tail.push(format!(
                "{n} tile{} had two things on it: kept `{}` over `{}` at {}{more}",
                if *n == 1 { "" } else { "s" },
                *win as char,
                *lose as char,
                pos.join(" ")
            ));
        }
        if self.outside > 0 {
            tail.push(format!(
                "{} placement{} fell outside the {}x{} map and were dropped",
                self.outside,
                if self.outside == 1 { "" } else { "s" },
                self.w,
                self.h
            ));
        }
        self.fix_starts(&mut tail);
        self.cap(b'o', 64, b'.', "coins", &mut tail);
        self.cap(b'k', 16, b'.', "keys", &mut tail);
        self.cap(b'D', 16, b'#', "doors", &mut tail);
        self.cap_movers(&mut tail);
        let text = self.text(name.as_deref(), mode);
        let lvl = Level::parse(&text);
        let bad: Vec<String> = lvl
            .notes
            .iter()
            .filter(|n| n.severity == Severity::Error && !matches!(n.code, "no_start" | "no_goal"))
            .map(|n| n.message.clone())
            .collect();
        if !bad.is_empty() {
            return Err(format!("the converted level does not parse: {}", bad.join("; ")));
        }
        if lvl.notes.iter().any(|n| n.code == "no_start") {
            tail.push(
                "no player start: nothing was recognised as the player; add `@` to the map, or name an entity/object Player, Start or Spawn, or give it `ledge` = @"
                    .into(),
            );
        }
        if lvl.notes.iter().any(|n| n.code == "no_goal") {
            tail.push(
                "no goal: nothing was recognised as the goal; add `G` to the map, or name an entity/object Goal, Exit, Finish or Flag, or give it `ledge` = G"
                    .into(),
            );
        }
        let mut notes = front;
        for (k, n) in &self.log {
            if *n == 0 {
                notes.push(k.clone());
            } else {
                notes.push(k.replace("{n}", &n.to_string()).replace("{s}", if *n == 1 { "" } else { "s" }));
            }
        }
        notes.extend(tail);
        Ok(Imported { text, notes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans() {
        assert_eq!(span(32.0, 48.0, 16.0), (2, 3));
        assert_eq!(span(30.0, 50.0, 16.0), (2, 3));
        assert_eq!(span(0.0, 48.0, 16.0), (0, 3));
        assert_eq!(span(20.0, 22.0, 16.0), (1, 2));
    }

    #[test]
    fn paths() {
        assert_eq!(path_line((3, 4), &[(9, 4)]), Ok(((3, 4), (9, 4), false)));
        assert_eq!(path_line((9, 4), &[(3, 4)]), Ok(((9, 4), (3, 4), false)));
        assert_eq!(path_line((5, 4), &[(3, 4), (9, 4)]), Ok(((3, 4), (9, 4), true)));
        assert_eq!(path_line((5, 2), &[(5, 8)]), Ok(((5, 2), (5, 8), false)));
        assert!(path_line((5, 2), &[(6, 8)]).is_err());
        assert!(path_line((5, 2), &[(5, 2)]).is_err());
    }

    #[test]
    fn priority() {
        let mut c = Canvas::new(3, 1).unwrap();
        c.put(0, 0, b'#');
        c.put(0, 0, b'@');
        c.put(1, 0, b'o');
        c.put(1, 0, b'#');
        assert_eq!(c.get(0, 0), b'@');
        assert_eq!(c.get(1, 0), b'o');
        assert_eq!(c.clashes.len(), 2);
    }
}
