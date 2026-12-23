use crate::level::{Level, Mode, MoverKind, Tile, FPS, PX, TILE};

pub const BTN_L: u8 = 1;
pub const BTN_R: u8 = 2;
pub const BTN_U: u8 = 4;
pub const BTN_D: u8 = 8;
pub const BTN_J: u8 = 16;

pub const F_GROUND: u8 = 1;
pub const F_CLIMB: u8 = 2;
pub const F_PREVJ: u8 = 4;
pub const F_DEAD: u8 = 8;
pub const F_WON: u8 = 16;
pub const F_AIR_SHIFT: u8 = 5;
pub const F_AIR: u8 = 96;

pub const EV_COIN: u8 = 1;
pub const EV_KEY: u8 = 2;
pub const EV_DOOR: u8 = 4;
pub const EV_DIE_SPIKE: u8 = 8;
pub const EV_DIE_ENEMY: u8 = 16;
pub const EV_DIE_FALL: u8 = 32;
pub const EV_WIN: u8 = 64;
pub const EV_JUMP: u8 = 128;

pub const APEX_FRAMES: f64 = 23.0;
pub const LEDGE_MARGIN: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct State {
    pub t: u32,
    pub x: i32,
    pub y: i32,
    pub vy: i32,
    pub flags: u8,
    pub coyote: u8,
    pub buffer: u8,
    pub riding: i8,
    pub face: i8,
    pub keys: u8,
    pub event: u8,
    pub hit: u16,
    pub bump: u32,
    pub got_keys: u16,
    pub doors: u16,
    pub coins: u64,
}

impl State {
    pub fn dead(&self) -> bool {
        self.flags & F_DEAD != 0
    }
    pub fn won(&self) -> bool {
        self.flags & F_WON != 0
    }
    pub fn grounded(&self) -> bool {
        self.flags & F_GROUND != 0
    }
    pub fn climbing(&self) -> bool {
        self.flags & F_CLIMB != 0
    }
    pub fn over(&self) -> bool {
        self.flags & (F_DEAD | F_WON) != 0
    }
    pub fn air_used(&self) -> u8 {
        (self.flags & F_AIR) >> F_AIR_SHIFT
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phys {
    pub run: i32,
    pub v0: i32,
    pub g: i32,
    pub cut: i32,
    pub max_fall: i32,
    pub climb: i32,
    pub coyote: u8,
    pub buffer: u8,
    pub pw: i32,
    pub ph: i32,
    pub air: u8,
    pub jump_scale: f64,
    pub speed_scale: f64,
}

pub fn rise_of(v0: i32, g: i32) -> i64 {
    let mut vy = -(v0 as i64);
    let mut total = 0i64;
    loop {
        vy += g as i64;
        if vy >= 0 {
            break;
        }
        total += -vy;
    }
    total
}

impl Phys {
    pub fn new(lvl: &Level, jump_scale: f64, speed_scale: f64) -> Phys {
        let p = &lvl.params;
        let run = ((p.speed * speed_scale * TILE as f64) / FPS as f64).round().max(1.0) as i32;
        let rise = ((p.jump + LEDGE_MARGIN) * jump_scale * TILE as f64).round().max(PX as f64);
        let g = match p.gravity {
            Some(gr) => ((gr * TILE as f64) / (FPS * FPS) as f64).round().max(1.0) as i32,
            None => ((2.0 * rise) / (APEX_FRAMES * APEX_FRAMES)).round().max(1.0) as i32,
        };
        let mut v0 = ((2.0 * rise * g as f64).sqrt()) as i32;
        while rise_of(v0, g) < rise as i64 {
            v0 += 1;
        }
        while v0 > g && rise_of(v0 - 1, g) >= rise as i64 {
            v0 -= 1;
        }
        let max_fall = v0.min(TILE - PX).max(g);
        let (pw, ph) = match (p.player, lvl.mode) {
            (Some((w, h)), _) => (((w * PX as f64).round() as i32).max(2), ((h * PX as f64).round() as i32).max(2)),
            (None, Mode::Platformer) => (10 * PX, 14 * PX),
            (None, Mode::TopDown) => (10 * PX, 10 * PX),
        };
        Phys {
            run,
            v0,
            g,
            cut: if p.variable_jump { (v0 / 4).max(1) } else { v0 + 1 },
            max_fall,
            climb: ((4.0 * TILE as f64) / FPS as f64).round() as i32,
            coyote: p.coyote.unwrap_or(6),
            buffer: p.buffer.unwrap_or(6).max(1),
            pw,
            ph,
            air: p.air_jumps,
            jump_scale,
            speed_scale,
        }
    }

    pub fn max_rise_units(&self) -> i64 {
        rise_of(self.v0, self.g)
    }

    pub fn jump_tiles(&self) -> f64 {
        self.max_rise_units() as f64 / TILE as f64 - LEDGE_MARGIN
    }

    pub fn max_gap_tiles(&self) -> f64 {
        let mut best = 0i64;
        for k in 0..=self.coyote as i64 {
            let mut x: i64 = 0;
            let mut y: i64 = 0;
            let mut vy: i64 = 0;
            let mut f = 0;
            while f < k {
                vy = (vy + self.g as i64).min(self.max_fall as i64);
                y += vy;
                x += self.run as i64;
                f += 1;
            }
            vy = -(self.v0 as i64);
            let mut landed = None;
            for _ in 0..2000 {
                vy = (vy + self.g as i64).min(self.max_fall as i64);
                y += vy;
                x += self.run as i64;
                if vy > 0 && y >= 0 {
                    landed = Some(x);
                    break;
                }
            }
            if let Some(xl) = landed {
                let gap = xl + self.pw as i64 - 2;
                best = best.max(gap);
            }
        }
        best as f64 / TILE as f64
    }

    pub fn speed_tiles(&self) -> f64 {
        self.run as f64 * FPS as f64 / TILE as f64
    }
}

pub struct World<'a> {
    pub lvl: &'a Level,
    pub phys: Phys,
    pub platforms: Vec<usize>,
    pub enemies: Vec<usize>,
    pub removed: Option<&'a [bool]>,
    pub removed_enemies: u32,
    pub open_doors: u16,
    pub extra_keys: u8,
}

fn overlap(ax: i32, ay: i32, aw: i32, ah: i32, bx: i32, by: i32, bw: i32, bh: i32) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

impl<'a> World<'a> {
    pub fn new(lvl: &'a Level) -> World<'a> {
        Self::with_phys(lvl, Phys::new(lvl, 1.0, 1.0))
    }

    pub fn with_phys(lvl: &'a Level, phys: Phys) -> World<'a> {
        let platforms = (0..lvl.movers.len()).filter(|&i| lvl.movers[i].kind == MoverKind::Platform).collect();
        let enemies = (0..lvl.movers.len()).filter(|&i| lvl.movers[i].kind == MoverKind::Enemy).collect();
        World {
            lvl,
            phys,
            platforms,
            enemies,
            removed: None,
            removed_enemies: 0,
            open_doors: 0,
            extra_keys: 0,
        }
    }

    pub fn spawn(&self) -> State {
        let (sx, sy) = self.lvl.start;
        let p = &self.phys;
        State {
            t: 0,
            x: sx * TILE + (TILE - p.pw) / 2,
            y: (sy + 1) * TILE - p.ph,
            vy: 0,
            flags: 0,
            coyote: 0,
            buffer: 0,
            riding: -1,
            face: 1,
            keys: self.extra_keys,
            event: 0,
            hit: 0,
            bump: 0,
            got_keys: 0,
            doors: self.open_doors,
            coins: 0,
        }
    }

    fn door_closed(&self, s: &State, tx: i32, ty: i32) -> Option<usize> {
        let i = self.lvl.idx(tx, ty);
        let d = self.lvl.cell_door[i];
        if d >= 0 && s.doors & (1 << d) == 0 {
            Some(d as usize)
        } else {
            None
        }
    }

    fn blocks(&self, s: &mut State, tx: i32, ty: i32) -> bool {
        let lvl = self.lvl;
        if tx < 0 || tx >= lvl.w {
            return true;
        }
        if ty < 0 {
            return true;
        }
        if ty >= lvl.h {
            return lvl.mode == Mode::TopDown;
        }
        match lvl.tile(tx, ty) {
            Tile::Solid => match self.removed {
                Some(r) => !r[lvl.idx(tx, ty)],
                None => true,
            },
            Tile::Door => match self.door_closed(s, tx, ty) {
                None => false,
                Some(d) => {
                    if s.keys > 0 {
                        s.keys -= 1;
                        s.doors |= 1 << d;
                        s.event |= EV_DOOR;
                        false
                    } else {
                        true
                    }
                }
            },
            _ => false,
        }
    }

    fn move_x(&self, s: &mut State, dx: i32) -> bool {
        if dx == 0 {
            return false;
        }
        let p = &self.phys;
        let nx = s.x + dx;
        let y0 = s.y.div_euclid(TILE);
        let y1 = (s.y + p.ph - 1).div_euclid(TILE);
        if dx > 0 {
            let col = (nx + p.pw - 1).div_euclid(TILE);
            let cur = (s.x + p.pw - 1).div_euclid(TILE);
            for c in cur + 1..=col {
                for r in y0..=y1 {
                    if self.blocks(s, c, r) {
                        s.x = c * TILE - p.pw;
                        return true;
                    }
                }
            }
        } else {
            let col = nx.div_euclid(TILE);
            let cur = s.x.div_euclid(TILE);
            let mut c = cur - 1;
            while c >= col {
                for r in y0..=y1 {
                    if self.blocks(s, c, r) {
                        s.x = (c + 1) * TILE;
                        return true;
                    }
                }
                c -= 1;
            }
        }
        s.x = nx;
        false
    }

    fn platform_top(&self, s: &State, tx: i32, ty: i32, down_held: bool) -> bool {
        if s.climbing() || ty < 0 || ty >= self.lvl.h || tx < 0 || tx >= self.lvl.w {
            return false;
        }
        match self.lvl.tile(tx, ty) {
            Tile::OneWay => true,
            Tile::Ladder => !down_held && self.lvl.tile(tx, ty - 1) != Tile::Ladder,
            _ => false,
        }
    }

    fn move_y(&self, s: &mut State, dy: i32, down_held: bool) -> bool {
        if dy == 0 {
            return false;
        }
        let p = &self.phys;
        let ny = s.y + dy;
        let x0 = s.x.div_euclid(TILE);
        let x1 = (s.x + p.pw - 1).div_euclid(TILE);
        if dy > 0 {
            let feet = s.y + p.ph;
            let row = (ny + p.ph - 1).div_euclid(TILE);
            let cur = (s.y + p.ph - 1).div_euclid(TILE);
            for r in cur + 1..=row {
                for c in x0..=x1 {
                    let plat = self.lvl.mode == Mode::Platformer && feet <= r * TILE && self.platform_top(s, c, r, down_held);
                    if plat || self.blocks(s, c, r) {
                        s.y = r * TILE - p.ph;
                        return true;
                    }
                }
            }
        } else {
            let row = ny.div_euclid(TILE);
            let cur = s.y.div_euclid(TILE);
            let mut r = cur - 1;
            while r >= row {
                for c in x0..=x1 {
                    if self.blocks(s, c, r) {
                        s.y = (r + 1) * TILE;
                        if r >= 0 && c >= 0 && c < self.lvl.w {
                            s.bump = self.lvl.idx(c, r) as u32 + 1;
                        }
                        return true;
                    }
                }
                r -= 1;
            }
        }
        s.y = ny;
        false
    }

    fn ladder_col(&self, s: &State) -> i32 {
        (s.x + self.phys.pw / 2).div_euclid(TILE)
    }

    fn on_ladder(&self, s: &State) -> bool {
        let c = self.ladder_col(s);
        let y0 = s.y.div_euclid(TILE);
        let y1 = (s.y + self.phys.ph - 1).div_euclid(TILE);
        (y0..=y1).any(|r| self.lvl.tile(c, r) == Tile::Ladder)
    }

    fn ladder_below(&self, s: &State) -> bool {
        let c = self.ladder_col(s);
        let feet = s.y + self.phys.ph;
        feet % TILE == 0 && self.lvl.tile(c, feet / TILE) == Tile::Ladder
    }

    pub fn near_ladder(&self, s: &State) -> bool {
        self.lvl.mode == Mode::Platformer && (self.on_ladder(s) || self.ladder_below(s))
    }

    pub fn step(&self, s: &mut State, inp: u8) {
        if s.over() {
            return;
        }
        s.t += 1;
        s.event = 0;
        s.bump = 0;
        let dir = (inp & BTN_R != 0) as i8 - (inp & BTN_L != 0) as i8;
        if dir != 0 {
            s.face = dir;
        }
        match self.lvl.mode {
            Mode::Platformer => self.step_plat(s, inp),
            Mode::TopDown => self.step_top(s, inp),
        }
        self.interact(s);
    }

    fn step_top(&self, s: &mut State, inp: u8) {
        let p = self.phys;
        let dx = ((inp & BTN_R != 0) as i32 - (inp & BTN_L != 0) as i32) * p.run;
        let dy = ((inp & BTN_D != 0) as i32 - (inp & BTN_U != 0) as i32) * p.run;
        self.move_x(s, dx);
        self.move_y(s, dy, false);
        s.flags = (s.flags & !F_PREVJ) | if inp & BTN_J != 0 { F_PREVJ } else { 0 };
    }

    fn step_plat(&self, s: &mut State, inp: u8) {
        let p = self.phys;
        let lvl = self.lvl;
        let was_riding = s.riding;
        if s.riding >= 0 {
            let m = &lvl.movers[s.riding as usize];
            let (ox, oy) = m.pos(s.t - 1);
            let (nx, ny) = m.pos(s.t);
            if ny < oy {
                self.move_y(s, ny - oy, false);
            }
            self.move_x(s, nx - ox);
            if ny > oy {
                self.move_y(s, ny - oy, false);
            }
        }
        let jp = inp & BTN_J != 0;
        let jpress = jp && s.flags & F_PREVJ == 0;
        let dir = (inp & BTN_R != 0) as i32 - (inp & BTN_L != 0) as i32;
        let up = inp & BTN_U != 0;
        let down = inp & BTN_D != 0;
        let mut grounded = s.grounded();
        let mut climbing = s.climbing();

        if !climbing && (up || down) && !jpress {
            let grab = (up && self.on_ladder(s)) || (down && (self.ladder_below(s) || (self.on_ladder(s) && !grounded)));
            if grab {
                climbing = true;
                s.x = self.ladder_col(s) * TILE + (TILE - p.pw) / 2;
                s.vy = 0;
                s.riding = -1;
            }
        }

        if climbing {
            s.flags |= F_CLIMB;
            if jpress {
                s.flags &= !F_CLIMB;
                s.vy = -p.v0;
                s.coyote = 0;
                s.buffer = 0;
                s.event |= EV_JUMP;
                grounded = false;
            } else {
                s.vy = 0;
                if dir != 0 {
                    self.move_x(s, dir * p.climb);
                }
                let dy = (down as i32 - up as i32) * p.climb;
                let mut landed = false;
                if dy != 0 {
                    let blocked = self.move_y(s, dy, true);
                    if blocked && dy > 0 {
                        landed = true;
                    }
                }
                if landed {
                    climbing = false;
                    grounded = true;
                } else if !self.on_ladder(s) {
                    climbing = false;
                    grounded = false;
                } else {
                    grounded = false;
                }
                s.flags &= !(F_CLIMB | F_GROUND);
                if climbing {
                    s.flags = (s.flags | F_CLIMB) & !F_AIR;
                }
                if grounded {
                    s.flags = (s.flags | F_GROUND) & !F_AIR;
                    s.coyote = p.coyote;
                } else {
                    s.coyote = 0;
                }
                s.riding = -1;
                s.buffer = 0;
                s.flags = (s.flags & !F_PREVJ) | if jp { F_PREVJ } else { 0 };
                return;
            }
        }

        if jpress && s.event & EV_JUMP == 0 {
            s.buffer = p.buffer;
        }
        let can_jump = grounded || s.coyote > 0;
        if s.buffer > 0 && can_jump && s.event & EV_JUMP == 0 {
            s.vy = -p.v0;
            s.buffer = 0;
            s.coyote = 0;
            s.riding = -1;
            s.event |= EV_JUMP;
        } else if jpress && !can_jump && s.event & EV_JUMP == 0 && s.air_used() < p.air {
            s.vy = -p.v0;
            s.buffer = 0;
            s.riding = -1;
            s.flags = (s.flags & !F_AIR) | ((s.air_used() + 1) << F_AIR_SHIFT);
            s.event |= EV_JUMP;
        }
        if !jp && s.vy < -p.cut {
            s.vy = -p.cut;
        }
        s.vy = (s.vy + p.g).min(p.max_fall);
        self.move_x(s, dir * p.run);
        let feet_before = s.y + p.ph;
        let vy = s.vy;
        let blocked = self.move_y(s, vy, down);
        let mut grounded = false;
        s.riding = -1;
        if blocked {
            if vy > 0 {
                grounded = true;
            }
            s.vy = 0;
        }
        if !grounded && s.vy >= 0 {
            for &i in &self.platforms {
                let m = &lvl.movers[i];
                let (px, py) = m.pos(s.t);
                let top_before = if was_riding == i as i8 { py } else { m.pos(s.t - 1).1 };
                let feet = s.y + p.ph;
                if feet_before <= top_before && feet >= py && s.x < px + m.w && px < s.x + p.pw {
                    s.y = py - p.ph;
                    s.vy = 0;
                    grounded = true;
                    s.riding = i as i8;
                    break;
                }
            }
        }
        s.flags &= !(F_GROUND | F_CLIMB);
        if grounded {
            s.flags = (s.flags | F_GROUND) & !F_AIR;
            s.coyote = p.coyote;
        } else {
            s.coyote = s.coyote.saturating_sub(1);
        }
        s.buffer = s.buffer.saturating_sub(1);
        s.flags = (s.flags & !F_PREVJ) | if jp { F_PREVJ } else { 0 };
    }

    pub fn spike_hit(&self, s: &State) -> Option<(i32, i32)> {
        let p = &self.phys;
        let lvl = self.lvl;
        let x0 = s.x.div_euclid(TILE).max(0);
        let x1 = (s.x + p.pw - 1).div_euclid(TILE).min(lvl.w - 1);
        let y0 = s.y.div_euclid(TILE).max(0);
        let y1 = (s.y + p.ph - 1).div_euclid(TILE).min(lvl.h - 1);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if lvl.tile(tx, ty) == Tile::Spike {
                    if let Some(r) = self.removed {
                        if r[lvl.idx(tx, ty)] {
                            continue;
                        }
                    }
                    let inset = 3 * PX;
                    if overlap(s.x, s.y, p.pw, p.ph, tx * TILE + inset, ty * TILE + 6 * PX, TILE - 2 * inset, TILE - 6 * PX) {
                        return Some((tx, ty));
                    }
                }
            }
        }
        None
    }

    pub fn enemy_hit(&self, s: &State) -> Option<usize> {
        let p = &self.phys;
        for &i in &self.enemies {
            if self.removed_enemies & (1 << i) != 0 {
                continue;
            }
            let m = &self.lvl.movers[i];
            let (ex, ey) = m.pos(s.t);
            if overlap(s.x + PX, s.y + PX, p.pw - 2 * PX, p.ph - 2 * PX, ex, ey, m.w, m.h) {
                return Some(i);
            }
        }
        None
    }

    fn interact(&self, s: &mut State) {
        let p = &self.phys;
        let lvl = self.lvl;
        if lvl.mode == Mode::Platformer && s.y >= lvl.h * TILE {
            s.flags |= F_DEAD;
            s.event |= EV_DIE_FALL;
            return;
        }
        if let Some((tx, ty)) = self.spike_hit(s) {
            s.flags |= F_DEAD;
            s.event |= EV_DIE_SPIKE;
            s.hit = lvl.idx(tx, ty) as u16;
            return;
        }
        if let Some(i) = self.enemy_hit(s) {
            s.flags |= F_DEAD;
            s.event |= EV_DIE_ENEMY;
            s.hit = i as u16;
            return;
        }
        let x0 = s.x.div_euclid(TILE).max(0);
        let x1 = (s.x + p.pw - 1).div_euclid(TILE).min(lvl.w - 1);
        let y0 = s.y.div_euclid(TILE).max(0);
        let y1 = (s.y + p.ph - 1).div_euclid(TILE).min(lvl.h - 1);
        let mut at_goal = false;
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let i = lvl.idx(tx, ty);
                let c = lvl.cell_coin[i];
                if c >= 0 && s.coins & (1u64 << c) == 0 && overlap(s.x, s.y, p.pw, p.ph, tx * TILE + 4 * PX, ty * TILE + 4 * PX, 8 * PX, 8 * PX) {
                    s.coins |= 1u64 << c;
                    s.event |= EV_COIN;
                }
                let k = lvl.cell_key[i];
                if k >= 0 && s.got_keys & (1u16 << k) == 0 && overlap(s.x, s.y, p.pw, p.ph, tx * TILE + 3 * PX, ty * TILE + 3 * PX, 10 * PX, 10 * PX) {
                    s.got_keys |= 1u16 << k;
                    s.keys += 1;
                    s.event |= EV_KEY;
                }
                if lvl.cell_goal[i] {
                    at_goal = true;
                }
            }
        }
        if at_goal {
            let need = if lvl.params.all_coins {
                if lvl.coins.len() >= 64 {
                    u64::MAX
                } else {
                    (1u64 << lvl.coins.len()) - 1
                }
            } else {
                0
            };
            if s.coins & need == need {
                s.flags |= F_WON;
                s.event |= EV_WIN;
            }
        }
    }

    pub fn feet_tile(&self, s: &State) -> (i32, i32) {
        let cx = (s.x + self.phys.pw / 2).div_euclid(TILE);
        let fy = (s.y + self.phys.ph - 1).div_euclid(TILE);
        (cx, fy)
    }

    pub fn center_tile(&self, s: &State) -> (i32, i32) {
        ((s.x + self.phys.pw / 2).div_euclid(TILE), (s.y + self.phys.ph / 2).div_euclid(TILE))
    }

    pub fn run(&self, inputs: &[u8]) -> (State, usize) {
        let mut s = self.spawn();
        for (i, &b) in inputs.iter().enumerate() {
            self.step(&mut s, b);
            if s.over() {
                return (s, i + 1);
            }
        }
        (s, inputs.len())
    }
}
