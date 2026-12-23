use crate::level::{Mode, TILE};
use crate::physics::*;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

#[derive(Default, Clone, Copy)]
pub struct FxBuild;

pub struct Fx(u64);

impl BuildHasher for FxBuild {
    type Hasher = Fx;
    fn build_hasher(&self) -> Fx {
        Fx(0)
    }
}

impl Hasher for Fx {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(*b as u64);
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_u128(&mut self, n: u128) {
        self.write_u64(n as u64);
        self.write_u64((n >> 64) as u64);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
    fn finish(&self) -> u64 {
        let mut x = self.0;
        x ^= x >> 29;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^= x >> 32;
        x
    }
}

pub type FxMap<K, V> = HashMap<K, V, FxBuild>;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub st: State,
    pub parent: u32,
    pub act: u8,
    pub reps: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Want {
    pub goal: bool,
    pub coins: u64,
    pub keys: u16,
}

impl Want {
    pub fn is_empty(&self) -> bool {
        !self.goal && self.coins == 0 && self.keys == 0
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub const DEFAULT_MAX_STATES: usize = 12_000_000;
#[cfg(target_arch = "wasm32")]
pub const DEFAULT_MAX_STATES: usize = 2_500_000;

#[derive(Clone, Debug)]
pub struct Opts {
    pub max_nodes: usize,
    pub max_frames: u32,
    pub edges: bool,
    pub track_coins: u64,
    pub stop_on_win: bool,
    pub want: Want,
    pub win_mask: Option<u64>,
    pub stop_any_coin: u64,
}

impl Opts {
    pub fn full(max_frames: u32, max_nodes: usize) -> Opts {
        Opts {
            max_nodes,
            max_frames,
            edges: true,
            track_coins: 0,
            stop_on_win: false,
            want: Want::default(),
            win_mask: None,
            stop_any_coin: 0,
        }
    }
    pub fn probe(max_frames: u32, max_nodes: usize, want: Want) -> Opts {
        Opts {
            max_nodes,
            max_frames,
            edges: false,
            track_coins: 0,
            stop_on_win: false,
            want,
            win_mask: None,
            stop_any_coin: 0,
        }
    }
}

#[derive(Default, Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<(u32, u32)>,
    pub won: Vec<u32>,
    pub coin_touch: Vec<u64>,
    pub coin_first: Vec<u32>,
    pub key_first: Vec<u32>,
    pub goal_first: Option<u32>,
    pub spike_deaths: FxMap<u16, u32>,
    pub bumps: FxMap<u32, u32>,
    pub enemy_deaths: Vec<u32>,
    pub fall_deaths: u32,
    pub capped: bool,
    pub horizon_hit: bool,
    pub best_win: Option<u32>,
}

impl Graph {
    pub fn path(&self, mut v: u32) -> Vec<u8> {
        let mut acts = Vec::new();
        while v != 0 {
            let n = &self.nodes[v as usize];
            for _ in 0..n.reps {
                acts.push(n.act);
            }
            v = n.parent;
        }
        acts.reverse();
        acts
    }

    pub fn path_nodes(&self, mut v: u32) -> Vec<u32> {
        let mut out = vec![v];
        while v != 0 {
            v = self.nodes[v as usize].parent;
            out.push(v);
        }
        out.reverse();
        out
    }
}

const NEAR: i32 = 4 * TILE;

pub struct Searcher<'w, 'a> {
    pub world: &'w World<'a>,
    pub(crate) zones: Vec<(i32, i32, i32, i32)>,
    xs: u32,
    ys: u32,
    vs: u32,
}

fn shift_below(v: i32) -> u32 {
    let mut s = 0;
    while s < 12 && (1i32 << (s + 1)) < v {
        s += 1;
    }
    s
}

impl<'w, 'a> Searcher<'w, 'a> {
    pub fn new(world: &'w World<'a>) -> Self {
        let reach_x = ((world.phys.max_gap_tiles() + 1.0) * TILE as f64) as i32;
        let reach_y = ((world.phys.jump_tiles() + 1.5) * TILE as f64) as i32;
        let zones = world
            .lvl
            .movers
            .iter()
            .filter(|m| m.period > 0)
            .map(|m| {
                let (x0, y0, x1, y1) = m.bounds();
                match (world.lvl.mode, m.kind) {
                    (Mode::TopDown, _) => (x0 - NEAR, y0 - NEAR, x1 + NEAR, y1 + NEAR),
                    (_, crate::level::MoverKind::Enemy) => (x0 - NEAR, y0 - reach_y, x1 + NEAR, y1 + NEAR),
                    _ => (x0 - reach_x, y0 - reach_y, x1 + reach_x, y1 + 2 * TILE),
                }
            })
            .collect();
        let p = &world.phys;
        let xs = shift_below(p.run).min(8);
        let ys = match world.lvl.mode {
            Mode::Platformer => shift_below(p.climb.min(p.run)).min(8),
            Mode::TopDown => xs,
        };
        let vs = shift_below(p.g).min(6);
        Searcher { world, zones, xs, ys, vs }
    }

    pub fn near_mover(&self, s: &State) -> bool {
        if s.riding >= 0 {
            return true;
        }
        let p = &self.world.phys;
        self.zones.iter().any(|&(x0, y0, x1, y1)| s.x < x1 && s.x + p.pw > x0 && s.y < y1 && s.y + p.ph > y0)
    }

    pub fn key(&self, s: &State) -> (u128, u64) {
        let lvl = self.world.lvl;
        let near = !self.zones.is_empty() && self.near_mover(s);
        let phase: u128 = if near { 1 + ((s.t % lvl.cycle_frames) >> 3) as u128 } else { 0 };
        let _ = near;
        let flags = (s.flags & (F_GROUND | F_CLIMB | F_PREVJ | F_WON)) as u128;
        let air = lvl.mode == Mode::Platformer && s.flags & (F_GROUND | F_CLIMB) == 0;
        let (xs, ys, vs) = if air { (self.xs + 1, self.ys + 1, self.vs + 1) } else { (self.xs, self.ys, self.vs) };
        let xq = ((s.x >> xs) as u128) & 0xFFFF;
        let yq = ((s.y >> ys) as u128) & 0xFFFF;
        let vyq = match lvl.mode {
            Mode::Platformer => (((s.vy >> vs) + 32768).clamp(0, 65535)) as u128,
            Mode::TopDown => 0,
        };
        let a = xq
            | (yq << 16)
            | (vyq << 32)
            | (flags << 48)
            | ((s.coyote as u128 & 7) << 53)
            | ((s.buffer as u128 & 7) << 56)
            | ((((s.riding + 1) as u128) & 31) << 59)
            | ((s.keys as u128 & 31) << 64)
            | ((phase & 0x7FF) << 69)
            | ((s.got_keys as u128) << 80)
            | ((s.doors as u128) << 96)
            | ((s.air_used() as u128) << 112);
        (a, s.coins)
    }

    pub fn actions(&self, s: &State, out: &mut [u8; 12]) -> usize {
        let mut n = 0;
        let mut push = |b: u8, n: &mut usize| {
            out[*n] = b;
            *n += 1;
        };
        match self.world.lvl.mode {
            Mode::TopDown => {
                for b in [0, BTN_L, BTN_R, BTN_U, BTN_D, BTN_L | BTN_U, BTN_L | BTN_D, BTN_R | BTN_U, BTN_R | BTN_D] {
                    push(b, &mut n);
                }
            }
            Mode::Platformer => {
                if s.climbing() {
                    for b in [BTN_U, BTN_D, 0, BTN_L, BTN_R, BTN_J, BTN_L | BTN_J, BTN_R | BTN_J] {
                        push(b, &mut n);
                    }
                    return n;
                }
                let prevj = s.flags & F_PREVJ != 0;
                let can_jump = s.grounded() || s.coyote > 0;
                let p = &self.world.phys;
                let rising_held = prevj && s.vy < 0 && !s.grounded();
                let release_ok = !rising_held || {
                    let k = (s.vy + p.v0) / p.g.max(1);
                    matches!(k / 2, 0 | 1 | 3 | 5 | 8)
                };
                if release_ok {
                    for b in [0, BTN_L, BTN_R] {
                        push(b, &mut n);
                    }
                }
                let air_left = !can_jump && !prevj && s.air_used() < p.air;
                if (can_jump && !prevj) || rising_held || air_left {
                    for b in [BTN_J, BTN_L | BTN_J, BTN_R | BTN_J] {
                        push(b, &mut n);
                    }
                }
                if self.world.near_ladder(s) {
                    push(BTN_U, &mut n);
                    push(BTN_D, &mut n);
                }
            }
        }
        n
    }

    pub fn search(&self, start: State, opts: &Opts) -> Graph {
        let world = self.world;
        let lvl = world.lvl;
        let mut g = Graph {
            coin_first: vec![u32::MAX; lvl.coins.len()],
            key_first: vec![u32::MAX; lvl.keys.len()],
            enemy_deaths: vec![0; lvl.movers.len()],
            ..Default::default()
        };
        let mut map: FxMap<(u128, u64), u32> = HashMap::with_capacity_and_hasher(1 << 16, FxBuild);
        let mut start = start;
        start.coins &= opts.track_coins;
        map.insert(self.key(&start), 0);
        g.nodes.push(Node { st: start, parent: 0, act: 0, reps: 0 });
        g.coin_touch.push(0);
        let mut want = opts.want;
        let mut acts = [0u8; 12];
        let mut head = 0usize;
        let mut best_win_score: i64 = -1;
        let plat = lvl.mode == Mode::Platformer;
        while head < g.nodes.len() {
            let u = head as u32;
            head += 1;
            let s = g.nodes[u as usize].st;
            if s.over() {
                continue;
            }
            if s.t >= opts.max_frames {
                g.horizon_hit = true;
                continue;
            }
            let na = self.actions(&s, &mut acts);
            let s_air = plat && s.flags & (F_GROUND | F_CLIMB) == 0;
            for &a in &acts[..na] {
                let mut s2 = s;
                world.step(&mut s2, a);
                let mut reps = 1u8;
                if s_air && !s2.over() && s2.flags & (F_GROUND | F_CLIMB) == 0 {
                    world.step(&mut s2, a);
                    reps = 2;
                }
                if s2.dead() {
                    if s2.event & EV_DIE_SPIKE != 0 {
                        *g.spike_deaths.entry(s2.hit).or_insert(0) += 1;
                    } else if s2.event & EV_DIE_ENEMY != 0 {
                        g.enemy_deaths[s2.hit as usize] += 1;
                    } else {
                        g.fall_deaths += 1;
                    }
                    continue;
                }
                if s2.bump != 0 {
                    *g.bumps.entry(s2.bump - 1).or_insert(0) += 1;
                }
                let touched = s2.coins & !s.coins;
                s2.coins &= opts.track_coins;
                s2.event = 0;
                s2.bump = 0;
                let k = self.key(&s2);
                let same_bucket = k == self.key(&s);
                if same_bucket
                    && s2.x == s.x
                    && s2.y == s.y
                    && s2.vy == s.vy
                    && s2.flags == s.flags
                    && s2.coyote == s.coyote
                    && s2.riding == s.riding
                    && (self.zones.is_empty() || !self.near_mover(&s2))
                {
                    if opts.edges {
                        g.edges.push((u, u));
                    }
                    continue;
                }
                let mut found = if same_bucket { None } else { map.get(&k).copied() };
                if found.is_some() && touched & opts.stop_any_coin != 0 {
                    found = None;
                }
                let v = match found {
                    Some(v) => {
                        if opts.edges {
                            g.edges.push((u, v));
                        }
                        g.coin_touch[v as usize] |= touched;
                        v
                    }
                    None => {
                        if g.nodes.len() >= opts.max_nodes {
                            g.capped = true;
                            continue;
                        }
                        let v = g.nodes.len() as u32;
                        g.nodes.push(Node { st: s2, parent: u, act: a, reps });
                        g.coin_touch.push(touched);
                        if !same_bucket && !map.contains_key(&k) {
                            map.insert(k, v);
                        }
                        if opts.edges {
                            g.edges.push((u, v));
                        }
                        let new_keys = s2.got_keys & !s.got_keys;
                        if new_keys != 0 {
                            for i in 0..lvl.keys.len() {
                                if new_keys & (1 << i) != 0 && g.key_first[i] == u32::MAX {
                                    g.key_first[i] = v;
                                }
                            }
                        }
                        if s2.won() {
                            g.won.push(v);
                            if g.goal_first.is_none() {
                                g.goal_first = Some(v);
                            }
                            let score = match opts.win_mask {
                                Some(m) => (s2.coins & m).count_ones() as i64,
                                None => 0,
                            };
                            if score > best_win_score {
                                best_win_score = score;
                                g.best_win = Some(v);
                            }
                            if opts.stop_on_win {
                                return g;
                            }
                            if let Some(m) = opts.win_mask {
                                if s2.coins & m == m {
                                    return g;
                                }
                            }
                        }
                        v
                    }
                };
                if touched != 0 {
                    for i in 0..lvl.coins.len() {
                        if touched & (1u64 << i) != 0 && g.coin_first[i] == u32::MAX {
                            g.coin_first[i] = v;
                        }
                    }
                    if touched & opts.stop_any_coin != 0 {
                        return g;
                    }
                }
                if !want.is_empty() {
                    want.coins &= !touched;
                    want.keys &= !s2.got_keys;
                    if s2.won() {
                        want.goal = false;
                    }
                    if want.is_empty() {
                        return g;
                    }
                }
            }
        }
        g
    }
}

pub struct Csr {
    pub start: Vec<u32>,
    pub adj: Vec<u32>,
}

impl Csr {
    pub fn build(n: usize, edges: &[(u32, u32)], reverse: bool) -> Csr {
        let mut start = vec![0u32; n + 1];
        for &(a, b) in edges {
            let k = if reverse { b } else { a };
            start[k as usize + 1] += 1;
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut fill = start.clone();
        let mut adj = vec![0u32; edges.len()];
        for &(a, b) in edges {
            let (k, v) = if reverse { (b, a) } else { (a, b) };
            adj[fill[k as usize] as usize] = v;
            fill[k as usize] += 1;
        }
        Csr { start, adj }
    }
    pub fn of(&self, v: u32) -> &[u32] {
        &self.adj[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }
}

pub fn can_reach(n: usize, edges: &[(u32, u32)], targets: &[u32]) -> Vec<bool> {
    let rev = Csr::build(n, edges, true);
    let mut ok = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    for &t in targets {
        if !ok[t as usize] {
            ok[t as usize] = true;
            stack.push(t);
        }
    }
    while let Some(v) = stack.pop() {
        for &u in rev.of(v) {
            if !ok[u as usize] {
                ok[u as usize] = true;
                stack.push(u);
            }
        }
    }
    ok
}

pub struct Dsu {
    p: Vec<u32>,
}

impl Dsu {
    pub fn new(n: usize) -> Dsu {
        Dsu { p: (0..n as u32).collect() }
    }
    pub fn find(&mut self, mut x: u32) -> u32 {
        while self.p[x as usize] != x {
            let gp = self.p[self.p[x as usize] as usize];
            self.p[x as usize] = gp;
            x = gp;
        }
        x
    }
    pub fn union(&mut self, a: u32, b: u32) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.p[ra.max(rb) as usize] = ra.min(rb);
        }
    }
}
