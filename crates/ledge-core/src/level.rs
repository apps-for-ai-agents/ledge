use std::fmt::Write as _;

pub const TILE: i32 = 4096;
pub const PX: i32 = TILE / 16;
pub const FPS: u32 = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Platformer,
    TopDown,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Platformer => "platformer",
            Mode::TopDown => "topdown",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Tile {
    Empty = 0,
    Solid = 1,
    OneWay = 2,
    Ladder = 3,
    Spike = 4,
    Door = 5,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoverKind {
    Enemy,
    Platform,
}

#[derive(Clone, Debug)]
pub struct Mover {
    pub kind: MoverKind,
    pub tile: (i32, i32),
    pub end_tile: (i32, i32),
    pub start_tile: (i32, i32),
    pub w: i32,
    pub h: i32,
    pub a: (i32, i32),
    pub b: (i32, i32),
    pub period: u32,
    pub offset: u32,
    pub width_tiles: i32,
    pub speed: Option<f64>,
    pub from_grid: bool,
}

impl Mover {
    pub fn pos(&self, t: u32) -> (i32, i32) {
        if self.period < 2 || self.a == self.b {
            return self.a;
        }
        let half = (self.period / 2) as i64;
        let f = ((t + self.offset) % self.period) as i64;
        let along = if f <= half { f } else { self.period as i64 - f };
        let x = self.a.0 as i64 + (self.b.0 - self.a.0) as i64 * along / half;
        let y = self.a.1 as i64 + (self.b.1 - self.a.1) as i64 * along / half;
        (x as i32, y as i32)
    }

    pub fn set_start(&mut self, x: i32, y: i32) {
        let len = self.path_tiles();
        if len <= 0 || self.period < 2 {
            return;
        }
        let along = ((x - self.tile.0).abs()).max((y - self.tile.1).abs()) as i64;
        let half = (self.period / 2) as i64;
        self.offset = (half * along / len as i64) as u32;
        self.start_tile = (x, y);
    }

    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        let x0 = self.a.0.min(self.b.0);
        let y0 = self.a.1.min(self.b.1);
        let x1 = self.a.0.max(self.b.0) + self.w;
        let y1 = self.a.1.max(self.b.1) + self.h;
        (x0, y0, x1, y1)
    }

    pub fn path_tiles(&self) -> i32 {
        let dx = (self.end_tile.0 - self.tile.0).abs();
        let dy = (self.end_tile.1 - self.tile.1).abs();
        dx.max(dy)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Note {
    pub line: usize,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Params {
    pub jump: f64,
    pub speed: f64,
    pub cycle: Option<f64>,
    pub time: f64,
    pub enemy_speed: f64,
    pub platform_speed: f64,
    pub all_coins: bool,
    pub gravity: Option<f64>,
    pub coyote: Option<u8>,
    pub buffer: Option<u8>,
    pub variable_jump: bool,
    pub player: Option<(f64, f64)>,
    pub air_jumps: u8,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            jump: 3.0,
            speed: 6.0,
            cycle: None,
            time: 120.0,
            enemy_speed: 2.0,
            platform_speed: 2.0,
            all_coins: false,
            gravity: None,
            coyote: None,
            buffer: None,
            variable_jump: true,
            player: None,
            air_jumps: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct EntityLine {
    pub kind: MoverKind,
    pub from: (i32, i32),
    pub to: (i32, i32),
    pub width: i32,
    pub speed: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub name: String,
    pub mode: Mode,
    pub w: i32,
    pub h: i32,
    pub chars: Vec<u8>,
    pub tiles: Vec<Tile>,
    pub start: (i32, i32),
    pub goals: Vec<(i32, i32)>,
    pub coins: Vec<(i32, i32)>,
    pub keys: Vec<(i32, i32)>,
    pub doors: Vec<(i32, i32)>,
    pub movers: Vec<Mover>,
    pub entity_lines: Vec<EntityLine>,
    pub params: Params,
    pub extra_header: Vec<(String, String)>,
    pub notes: Vec<Note>,
    pub cell_coin: Vec<i16>,
    pub cell_key: Vec<i16>,
    pub cell_door: Vec<i16>,
    pub cell_goal: Vec<bool>,
    pub cycle_frames: u32,
}

pub const LEGEND: &[(char, &str)] = &[
    ('.', "empty"),
    ('#', "solid block"),
    ('=', "one-way platform: jump up through it, stand on top"),
    ('H', "ladder"),
    ('^', "spikes: touching them kills the player"),
    ('@', "player start (exactly one)"),
    ('G', "goal: touching it wins"),
    ('o', "coin"),
    ('k', "key"),
    ('D', "locked door: solid until the player touches it holding a key; uses the key up"),
    ('E', "enemy: patrols its floor or a track; touching it kills the player"),
    ('M', "moving platform: a run of M is one platform; rides a track or its empty row"),
    ('~', "horizontal track for E or M (empty space)"),
    ('|', "vertical track for E or M (empty space)"),
];

pub fn is_map_char(c: u8) -> bool {
    matches!(
        c,
        b'.' | b' ' | b'#' | b'=' | b'H' | b'^' | b'@' | b'G' | b'o' | b'k' | b'D' | b'E' | b'M' | b'~' | b'|'
    )
}

fn parse_num(v: &str) -> Option<f64> {
    let v = v.trim().trim_end_matches(|c: char| c.is_alphabetic() || c == '/');
    v.trim().parse::<f64>().ok().filter(|x| x.is_finite())
}

fn strip_comment(s: &str) -> &str {
    let mut cut = s.len();
    for pat in [" #", "\t#", "//", ";"] {
        if let Some(i) = s.find(pat) {
            cut = cut.min(i);
        }
    }
    &s[..cut]
}

fn parse_size(s: &str) -> Option<(f64, f64)> {
    let t = s.trim().trim_end_matches("px").trim().to_ascii_lowercase();
    let (a, b) = t.split_once(['x', '*', ','])?;
    let w = a.trim().parse::<f64>().ok().filter(|x| x.is_finite() && (2.0..=64.0).contains(x))?;
    let h = b.trim().trim_end_matches("px").trim().parse::<f64>().ok().filter(|x| x.is_finite() && (2.0..=64.0).contains(x))?;
    Some((w, h))
}

fn parse_xy(s: &str) -> Option<(i32, i32)> {
    let s = s.trim().trim_start_matches('(').trim_end_matches(')');
    let mut it = s.split(',');
    let x = it.next()?.trim().parse::<i32>().ok()?;
    let y = it.next()?.trim().parse::<i32>().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((x, y))
}

impl Level {
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return Tile::Empty;
        }
        self.tiles[(y * self.w + x) as usize]
    }

    pub fn idx(&self, x: i32, y: i32) -> usize {
        (y * self.w + x) as usize
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }

    pub fn char_at(&self, x: i32, y: i32) -> u8 {
        if !self.in_bounds(x, y) {
            return b'.';
        }
        self.chars[self.idx(x, y)]
    }

    pub fn errors(&self) -> impl Iterator<Item = &Note> {
        self.notes.iter().filter(|n| n.severity == Severity::Error)
    }

    pub fn has_errors(&self) -> bool {
        self.errors().next().is_some()
    }

    pub fn parse(text: &str) -> Level {
        let mut name = String::new();
        let mut mode = Mode::Platformer;
        let mut params = Params::default();
        let mut extra_header = Vec::new();
        let mut notes: Vec<Note> = Vec::new();
        let mut rows: Vec<(usize, Vec<u8>)> = Vec::new();
        let mut entity_lines: Vec<EntityLine> = Vec::new();
        #[derive(PartialEq)]
        enum Sec {
            Header,
            Map,
            Entities,
        }
        let mut sec = Sec::Header;
        let mut saw_map_key = false;
        let lines: Vec<&str> = text.lines().collect();
        let has_map_key = lines.iter().any(|l| {
            let t = l.trim().to_ascii_lowercase();
            t == "map:" || t == "map" || t == "[map]" || t == "map =" || t == "map="
        });
        let looks_like_grid = |l: &str| {
            let t = l.trim_end();
            !t.is_empty() && t.bytes().all(is_map_char) && t.bytes().any(|c| c != b' ')
        };
        let mut i = 0;
        while i < lines.len() {
            let raw = lines[i].trim_end_matches('\r');
            let lineno = i + 1;
            i += 1;
            match sec {
                Sec::Header | Sec::Entities => {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') && sec == Sec::Header && (has_map_key || !looks_like_grid(raw)) {
                        continue;
                    }
                    if trimmed.starts_with("//") || trimmed.starts_with(';') {
                        continue;
                    }
                    let lower = trimmed.to_ascii_lowercase();
                    if lower == "map:" || lower == "map" || lower == "[map]" || lower == "map =" || lower == "map=" {
                        sec = Sec::Map;
                        saw_map_key = true;
                        continue;
                    }
                    if lower == "entities:" || lower == "entities" || lower == "[entities]" {
                        sec = Sec::Entities;
                        continue;
                    }
                    if sec == Sec::Header && !saw_map_key && !has_map_key && looks_like_grid(raw) && !raw.contains(':') && !raw.contains('=') {
                        sec = Sec::Map;
                        saw_map_key = true;
                        i -= 1;
                        continue;
                    }
                    if sec == Sec::Entities {
                        if trimmed.starts_with('#') {
                            continue;
                        }
                        match parse_entity_line(strip_comment(trimmed)) {
                            Ok(e) => entity_lines.push(e),
                            Err(m) => notes.push(Note {
                                line: lineno,
                                severity: Severity::Error,
                                code: "bad_entity",
                                message: m,
                            }),
                        }
                        continue;
                    }
                    let body = strip_comment(trimmed);
                    let (k, v) = match body.find(|c| c == ':' || c == '=') {
                        Some(p) => (body[..p].trim(), body[p + 1..].trim()),
                        None => {
                            notes.push(Note {
                                line: lineno,
                                severity: Severity::Error,
                                code: "bad_header",
                                message: format!("line {lineno}: expected `key: value` or `map:`, got `{trimmed}`"),
                            });
                            continue;
                        }
                    };
                    let v = v.trim_matches('"');
                    let key = k.to_ascii_lowercase().replace('-', "_");
                    let mut num = |dst: &mut f64, lo: f64, hi: f64| match parse_num(v) {
                        Some(x) if x >= lo && x <= hi => *dst = x,
                        _ => notes.push(Note {
                            line: lineno,
                            severity: Severity::Error,
                            code: "bad_value",
                            message: format!("line {lineno}: `{k}` must be a number from {lo} to {hi}, got `{v}`"),
                        }),
                    };
                    match key.as_str() {
                        "name" | "title" => name = v.to_string(),
                        "mode" => match v.to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
                            "platformer" | "platform" | "sideview" | "side" => mode = Mode::Platformer,
                            "topdown" | "top" | "overhead" => mode = Mode::TopDown,
                            _ => notes.push(Note {
                                line: lineno,
                                severity: Severity::Error,
                                code: "bad_value",
                                message: format!("line {lineno}: mode must be `platformer` or `topdown`, got `{v}`"),
                            }),
                        },
                        "jump" | "jump_height" => num(&mut params.jump, 0.5, 20.0),
                        "speed" | "run_speed" => num(&mut params.speed, 1.0, 30.0),
                        "cycle" => {
                            let mut c = 4.0;
                            num(&mut c, 0.5, 30.0);
                            params.cycle = Some(c);
                        }
                        "time" | "time_limit" => num(&mut params.time, 1.0, 600.0),
                        "enemy_speed" => num(&mut params.enemy_speed, 0.25, 20.0),
                        "platform_speed" => num(&mut params.platform_speed, 0.25, 20.0),
                        "gravity" => {
                            let mut g = 0.0;
                            num(&mut g, 1.0, 2000.0);
                            if g > 0.0 {
                                params.gravity = Some(g);
                            }
                        }
                        "coyote" => {
                            let mut c = -1.0;
                            num(&mut c, 0.0, 30.0);
                            if c >= 0.0 {
                                params.coyote = Some(c.round() as u8);
                            }
                        }
                        "jump_buffer" => {
                            let mut c = -1.0;
                            num(&mut c, 1.0, 30.0);
                            if c >= 1.0 {
                                params.buffer = Some(c.round() as u8);
                            }
                        }
                        "variable_jump" => match v.to_ascii_lowercase().as_str() {
                            "yes" | "true" | "on" => params.variable_jump = true,
                            "no" | "false" | "off" => params.variable_jump = false,
                            _ => notes.push(Note {
                                line: lineno,
                                severity: Severity::Error,
                                code: "bad_value",
                                message: format!("line {lineno}: `variable_jump` must be yes or no, got `{v}`"),
                            }),
                        },
                        "air_jumps" => {
                            let mut a = -1.0;
                            num(&mut a, 0.0, 3.0);
                            if a >= 0.0 {
                                params.air_jumps = a.round() as u8;
                            }
                        }
                        "player" | "player_size" => match parse_size(v) {
                            Some(wh) => params.player = Some(wh),
                            None => notes.push(Note {
                                line: lineno,
                                severity: Severity::Error,
                                code: "bad_value",
                                message: format!("line {lineno}: `{k}` must be WIDTHxHEIGHT in px of a 16 px tile, each from 2 to 64, like `10x14`, got `{v}`"),
                            }),
                        },
                        "coins" => match v.to_ascii_lowercase().as_str() {
                            "all" | "required" | "need_all" => params.all_coins = true,
                            "any" | "optional" | "bonus" => params.all_coins = false,
                            _ => notes.push(Note {
                                line: lineno,
                                severity: Severity::Error,
                                code: "bad_value",
                                message: format!("line {lineno}: coins must be `optional` or `all`, got `{v}`"),
                            }),
                        },
                        _ => {
                            extra_header.push((k.to_string(), v.to_string()));
                            notes.push(Note {
                                line: lineno,
                                severity: Severity::Warning,
                                code: "unknown_key",
                                message: format!("line {lineno}: unknown key `{k}` ignored"),
                            });
                        }
                    }
                }
                Sec::Map => {
                    let t = raw.trim_end();
                    if t.is_empty() {
                        if rows.is_empty() {
                            continue;
                        }
                        sec = Sec::Header;
                        continue;
                    }
                    let lower = t.trim().to_ascii_lowercase();
                    if lower == "entities:" || lower == "entities" || lower == "[entities]" {
                        sec = Sec::Entities;
                        continue;
                    }
                    if !t.bytes().all(is_map_char) {
                        let bad: Vec<(usize, char)> = t
                            .char_indices()
                            .filter(|(_, c)| !c.is_ascii() || !is_map_char(*c as u8))
                            .collect();
                        if bad.len() > t.len() / 2 || t.contains(':') {
                            sec = Sec::Header;
                            i -= 1;
                            continue;
                        }
                        let (col, ch) = bad[0];
                        notes.push(Note {
                            line: lineno,
                            severity: Severity::Error,
                            code: "bad_char",
                            message: format!(
                                "line {lineno}, column {col}: `{ch}` is not a map character; use one of . # = H ^ @ G o k D E M ~ |"
                            ),
                        });
                        let cleaned: Vec<u8> = t.chars().map(|c| if c.is_ascii() && is_map_char(c as u8) { c as u8 } else { b'.' }).collect();
                        rows.push((lineno, cleaned));
                        continue;
                    }
                    rows.push((lineno, t.bytes().map(|c| if c == b' ' { b'.' } else { c }).collect()));
                }
            }
        }

        let h = rows.len() as i32;
        let w = rows.iter().map(|r| r.1.len()).max().unwrap_or(0) as i32;
        if h == 0 || w == 0 {
            notes.push(Note {
                line: 0,
                severity: Severity::Error,
                code: "no_map",
                message: "no map found: write `map:` followed by rows of tiles".into(),
            });
        }
        let mut chars = vec![b'.'; (w * h).max(0) as usize];
        for (y, (lineno, r)) in rows.iter().enumerate() {
            if (r.len() as i32) < w {
                notes.push(Note {
                    line: *lineno,
                    severity: Severity::Warning,
                    code: "ragged_row",
                    message: format!("line {lineno}: map row {y} is {} wide, padded with `.` to {w}", r.len()),
                });
            }
            for (x, c) in r.iter().enumerate() {
                chars[y * w as usize + x] = *c;
            }
        }
        let mut lvl = Level {
            name,
            mode,
            w,
            h,
            chars,
            tiles: Vec::new(),
            start: (0, 0),
            goals: Vec::new(),
            coins: Vec::new(),
            keys: Vec::new(),
            doors: Vec::new(),
            movers: Vec::new(),
            entity_lines,
            params,
            extra_header,
            notes,
            cell_coin: Vec::new(),
            cell_key: Vec::new(),
            cell_door: Vec::new(),
            cell_goal: Vec::new(),
            cycle_frames: 240,
        };
        let map_line0 = rows.first().map(|r| r.0).unwrap_or(0);
        lvl.rebuild(map_line0);
        lvl
    }

    pub fn rebuild(&mut self, map_line0: usize) {
        self.notes.retain(|n| !matches!(n.code, "no_start" | "many_starts" | "no_goal" | "too_many" | "bad_entity_pos" | "mover_path" | "too_big"));
        let (w, h) = (self.w, self.h);
        let n = (w * h).max(0) as usize;
        self.tiles = vec![Tile::Empty; n];
        self.cell_coin = vec![-1; n];
        self.cell_key = vec![-1; n];
        self.cell_door = vec![-1; n];
        self.cell_goal = vec![false; n];
        self.goals.clear();
        self.coins.clear();
        self.keys.clear();
        self.doors.clear();
        self.movers.clear();
        let mut starts = Vec::new();
        if w > 512 || h > 512 {
            self.notes.push(Note {
                line: 0,
                severity: Severity::Error,
                code: "too_big",
                message: format!("map is {w}x{h}; the limit is 512x512"),
            });
        }
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let c = self.chars[i];
                self.tiles[i] = match c {
                    b'#' => Tile::Solid,
                    b'=' => Tile::OneWay,
                    b'H' => Tile::Ladder,
                    b'^' => Tile::Spike,
                    b'D' => {
                        self.cell_door[i] = self.doors.len() as i16;
                        self.doors.push((x, y));
                        Tile::Door
                    }
                    b'@' => {
                        starts.push((x, y));
                        Tile::Empty
                    }
                    b'G' => {
                        self.cell_goal[i] = true;
                        self.goals.push((x, y));
                        Tile::Empty
                    }
                    b'o' => {
                        self.cell_coin[i] = self.coins.len() as i16;
                        self.coins.push((x, y));
                        Tile::Empty
                    }
                    b'k' => {
                        self.cell_key[i] = self.keys.len() as i16;
                        self.keys.push((x, y));
                        Tile::Empty
                    }
                    _ => Tile::Empty,
                };
            }
        }
        let rowline = |y: i32| map_line0 + y.max(0) as usize;
        match starts.len() {
            0 => self.notes.push(Note {
                line: 0,
                severity: Severity::Error,
                code: "no_start",
                message: "no player start: put one `@` in the map".into(),
            }),
            1 => self.start = starts[0],
            _ => {
                self.start = starts[0];
                self.notes.push(Note {
                    line: rowline(starts[1].1),
                    severity: Severity::Error,
                    code: "many_starts",
                    message: format!(
                        "{} player starts; keep one `@` (found at {})",
                        starts.len(),
                        starts.iter().map(|p| format!("({},{})", p.0, p.1)).collect::<Vec<_>>().join(", ")
                    ),
                });
            }
        }
        if self.goals.is_empty() {
            self.notes.push(Note {
                line: 0,
                severity: Severity::Error,
                code: "no_goal",
                message: "no goal: put a `G` in the map".into(),
            });
        }
        if self.coins.len() > 64 || self.keys.len() > 16 || self.doors.len() > 16 {
            self.notes.push(Note {
                line: 0,
                severity: Severity::Error,
                code: "too_many",
                message: format!(
                    "too many items: {} coins (max 64), {} keys (max 16), {} doors (max 16)",
                    self.coins.len(),
                    self.keys.len(),
                    self.doors.len()
                ),
            });
            self.coins.truncate(64);
            self.keys.truncate(16);
            self.doors.truncate(16);
            for v in self.cell_coin.iter_mut() {
                if *v >= 64 {
                    *v = -1;
                }
            }
            for v in self.cell_key.iter_mut() {
                if *v >= 16 {
                    *v = -1;
                }
            }
            for i in 0..n {
                if self.cell_door[i] >= 16 {
                    self.cell_door[i] = -1;
                    self.tiles[i] = Tile::Solid;
                }
            }
        }
        self.cycle_frames = match self.params.cycle {
            Some(c) => ((c * FPS as f64).round() as u32).max(2) & !1,
            None => 240,
        };
        self.build_movers(map_line0);
        if self.params.cycle.is_none() {
            let longest = self
                .movers
                .iter()
                .map(|m| {
                    let sp = m.speed.unwrap_or(match m.kind {
                        MoverKind::Enemy => self.params.enemy_speed,
                        MoverKind::Platform => self.params.platform_speed,
                    });
                    (2.0 * m.path_tiles() as f64 / sp * FPS as f64).round() as u32
                })
                .max()
                .unwrap_or(0);
            if longest > 240 {
                self.cycle_frames = longest.div_ceil(120) * 120;
                self.build_movers(map_line0);
            }
        }
    }

    fn build_movers(&mut self, map_line0: usize) {
        let (w, h) = (self.w, self.h);
        let mut used = vec![false; (w * h).max(0) as usize];
        let mut movers = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if used[i] {
                    continue;
                }
                let c = self.chars[i];
                if c == b'E' {
                    used[i] = true;
                    let (t0, t1) = self.grid_path(x, y, 1, MoverKind::Enemy);
                    let mut m = self.make_mover(MoverKind::Enemy, t0, t1, 1, None, true);
                    m.set_start(x, y);
                    movers.push(m);
                } else if c == b'M' {
                    let mut x1 = x;
                    while x1 + 1 < w && self.chars[(y * w + x1 + 1) as usize] == b'M' {
                        x1 += 1;
                    }
                    for xx in x..=x1 {
                        used[(y * w + xx) as usize] = true;
                    }
                    let width = x1 - x + 1;
                    let (t0, t1) = self.grid_path(x, y, width, MoverKind::Platform);
                    let mut m = self.make_mover(MoverKind::Platform, t0, t1, width, None, true);
                    m.set_start(x, y);
                    movers.push(m);
                }
            }
        }
        let lines = self.entity_lines.clone();
        for e in &lines {
            let ok = |p: (i32, i32)| p.0 >= 0 && p.1 >= 0 && p.0 < w && p.1 < h;
            if !ok(e.from) || !ok(e.to) || (e.from.0 != e.to.0 && e.from.1 != e.to.1) {
                self.notes.push(Note {
                    line: map_line0,
                    severity: Severity::Error,
                    code: "bad_entity_pos",
                    message: format!(
                        "entity from ({},{}) to ({},{}): both ends must be inside the {w}x{h} map and on one row or one column",
                        e.from.0, e.from.1, e.to.0, e.to.1
                    ),
                });
                continue;
            }
            movers.push(self.make_mover(e.kind, e.from, e.to, e.width.max(1), e.speed, false));
        }
        if movers.len() > 31 {
            self.notes.push(Note {
                line: 0,
                severity: Severity::Error,
                code: "too_many",
                message: format!("{} enemies and moving platforms; the limit is 31", movers.len()),
            });
            movers.truncate(31);
        }
        self.movers = movers;
    }

    fn passable_char(c: u8) -> bool {
        !matches!(c, b'#' | b'D' | b'=' | b'^')
    }

    fn grid_path(&self, x: i32, y: i32, width: i32, kind: MoverKind) -> ((i32, i32), (i32, i32)) {
        let c = |xx: i32, yy: i32| self.char_at(xx, yy);
        let xr = x + width - 1;
        if c(x - 1, y) == b'~' || c(xr + 1, y) == b'~' {
            let mut l = x;
            while c(l - 1, y) == b'~' {
                l -= 1;
            }
            let mut r = xr;
            while c(r + 1, y) == b'~' {
                r += 1;
            }
            return ((l, y), (r - width + 1, y));
        }
        for xx in x..=xr {
            if c(xx, y - 1) == b'|' || c(xx, y + 1) == b'|' {
                let mut t = y;
                while c(xx, t - 1) == b'|' {
                    t -= 1;
                }
                let mut b = y;
                while c(xx, b + 1) == b'|' {
                    b += 1;
                }
                return ((x, t), (x, b));
            }
        }
        let floor_ok = |xx: i32| -> bool {
            if kind == MoverKind::Platform || self.mode == Mode::TopDown {
                return true;
            }
            matches!(c(xx, y + 1), b'#' | b'=' | b'D' | b'H') || y + 1 >= self.h
        };
        let free = |xx: i32| -> bool {
            if xx < 0 || xx >= self.w {
                return false;
            }
            let ch = c(xx, y);
            if kind == MoverKind::Platform {
                matches!(ch, b'.' | b'~' | b'M' | b'o')
            } else {
                Self::passable_char(ch) && ch != b'M' && floor_ok(xx)
            }
        };
        let mut l = x;
        while free(l - 1) {
            l -= 1;
        }
        let mut r = xr;
        while free(r + 1) {
            r += 1;
        }
        ((l, y), (r - width + 1, y))
    }

    fn make_mover(&self, kind: MoverKind, t0: (i32, i32), t1: (i32, i32), width: i32, speed: Option<f64>, from_grid: bool) -> Mover {
        let (w, h, ox, oy) = match kind {
            MoverKind::Enemy => (12 * PX, 12 * PX, 2 * PX, 4 * PX),
            MoverKind::Platform => (width * TILE, 6 * PX, 0, 0),
        };
        let a = (t0.0 * TILE + ox, t0.1 * TILE + oy);
        let b = (t1.0 * TILE + ox, t1.1 * TILE + oy);
        let len = ((t1.0 - t0.0).abs()).max((t1.1 - t0.1).abs()) as f64;
        let sp = speed.unwrap_or(match kind {
            MoverKind::Enemy => self.params.enemy_speed,
            MoverKind::Platform => self.params.platform_speed,
        });
        let cycle = self.cycle_frames;
        let period = if len <= 0.0 {
            0
        } else {
            let natural = (2.0 * len / sp * FPS as f64).max(2.0);
            let mut best = cycle;
            let mut best_err = f64::MAX;
            for k in 1..=cycle / 2 {
                if cycle % k != 0 || (cycle / k) % 2 != 0 {
                    continue;
                }
                let p = cycle / k;
                let err = ((p as f64) - natural).abs();
                if err < best_err {
                    best_err = err;
                    best = p;
                }
            }
            best
        };
        Mover {
            kind,
            tile: t0,
            end_tile: t1,
            start_tile: t0,
            offset: 0,
            w,
            h,
            a,
            b,
            period,
            width_tiles: width,
            speed,
            from_grid,
        }
    }

    pub fn set_char(&mut self, x: i32, y: i32, c: u8) -> Result<(), String> {
        if !self.in_bounds(x, y) {
            return Err(format!("({x},{y}) is outside the {}x{} map", self.w, self.h));
        }
        if !is_map_char(c) {
            return Err(format!("`{}` is not a map character", c as char));
        }
        let i = self.idx(x, y);
        self.chars[i] = if c == b' ' { b'.' } else { c };
        Ok(())
    }

    pub fn resize(&mut self, nw: i32, nh: i32) {
        let mut chars = vec![b'.'; (nw * nh).max(0) as usize];
        for y in 0..nh.min(self.h) {
            for x in 0..nw.min(self.w) {
                chars[(y * nw + x) as usize] = self.chars[(y * self.w + x) as usize];
            }
        }
        self.w = nw;
        self.h = nh;
        self.chars = chars;
    }

    pub fn map_rows(&self) -> Vec<String> {
        (0..self.h)
            .map(|y| {
                let s = &self.chars[(y * self.w) as usize..((y + 1) * self.w) as usize];
                String::from_utf8_lossy(s).into_owned()
            })
            .collect()
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        if !self.name.is_empty() {
            let _ = writeln!(s, "name: {}", self.name);
        }
        let _ = writeln!(s, "mode: {}", self.mode.name());
        let d = Params::default();
        let p = &self.params;
        if p.jump != d.jump {
            let _ = writeln!(s, "jump: {}", fmt_num(p.jump));
        }
        if p.speed != d.speed {
            let _ = writeln!(s, "speed: {}", fmt_num(p.speed));
        }
        if let Some(c) = p.cycle {
            let _ = writeln!(s, "cycle: {}", fmt_num(c));
        }
        if p.time != d.time {
            let _ = writeln!(s, "time: {}", fmt_num(p.time));
        }
        if p.enemy_speed != d.enemy_speed {
            let _ = writeln!(s, "enemy_speed: {}", fmt_num(p.enemy_speed));
        }
        if p.platform_speed != d.platform_speed {
            let _ = writeln!(s, "platform_speed: {}", fmt_num(p.platform_speed));
        }
        if p.all_coins {
            let _ = writeln!(s, "coins: all");
        }
        if let Some(g) = p.gravity {
            let _ = writeln!(s, "gravity: {}", fmt_num(g));
        }
        if let Some(c) = p.coyote {
            let _ = writeln!(s, "coyote: {c}");
        }
        if let Some(b) = p.buffer {
            let _ = writeln!(s, "jump_buffer: {b}");
        }
        if !p.variable_jump {
            let _ = writeln!(s, "variable_jump: no");
        }
        if p.air_jumps > 0 {
            let _ = writeln!(s, "air_jumps: {}", p.air_jumps);
        }
        if let Some((w, h)) = p.player {
            let _ = writeln!(s, "player: {}x{}", fmt_num(w), fmt_num(h));
        }
        for (k, v) in &self.extra_header {
            let _ = writeln!(s, "{k}: {v}");
        }
        s.push_str("map:\n");
        for r in self.map_rows() {
            s.push_str(&r);
            s.push('\n');
        }
        if !self.entity_lines.is_empty() {
            s.push_str("\nentities:\n");
            for e in &self.entity_lines {
                let kind = match e.kind {
                    MoverKind::Enemy => "enemy",
                    MoverKind::Platform => "platform",
                };
                let _ = write!(s, "{kind} {},{} to {},{}", e.from.0, e.from.1, e.to.0, e.to.1);
                if e.kind == MoverKind::Platform && e.width != 1 {
                    let _ = write!(s, " width {}", e.width);
                }
                if let Some(sp) = e.speed {
                    let _ = write!(s, " speed {}", fmt_num(sp));
                }
                s.push('\n');
            }
        }
        s
    }
}

pub fn fmt_num(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        format!("{}", x.round() as i64)
    } else {
        let s = format!("{:.3}", x);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn parse_entity_line(s: &str) -> Result<EntityLine, String> {
    let toks: Vec<&str> = s.split_whitespace().collect();
    if toks.is_empty() {
        return Err("empty entity line".into());
    }
    let kind = match toks[0].to_ascii_lowercase().as_str() {
        "enemy" | "e" => MoverKind::Enemy,
        "platform" | "m" | "mover" => MoverKind::Platform,
        other => return Err(format!("unknown entity `{other}`; use `enemy X,Y to X,Y` or `platform X,Y to X,Y width N`")),
    };
    let mut rest: Vec<String> = Vec::new();
    for t in &toks[1..] {
        for part in t.split("->") {
            if !part.is_empty() {
                rest.push(part.to_string());
            }
        }
    }
    let mut pts = Vec::new();
    let mut width = 1;
    let mut speed = None;
    let mut j = 0;
    while j < rest.len() {
        let t = rest[j].to_ascii_lowercase();
        match t.as_str() {
            "to" | "from" | "-" => {}
            "width" | "w" => {
                j += 1;
                width = rest.get(j).and_then(|v| v.parse::<i32>().ok()).filter(|v| *v >= 1 && *v <= 32).ok_or("width needs a number from 1 to 32")?;
            }
            "speed" => {
                j += 1;
                speed = Some(rest.get(j).and_then(|v| parse_num(v)).filter(|v| *v > 0.0 && *v <= 30.0).ok_or("speed needs a number of tiles per second")?);
            }
            _ => {
                let p = parse_xy(&t).ok_or_else(|| format!("expected a tile position like 5,9 but got `{}`", rest[j]))?;
                pts.push(p);
            }
        }
        j += 1;
    }
    if pts.len() != 2 {
        return Err(format!("entity needs two positions (from and to), got {}", pts.len()));
    }
    Ok(EntityLine {
        kind,
        from: pts[0],
        to: pts[1],
        width,
        speed,
    })
}
