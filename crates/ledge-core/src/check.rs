use crate::json::{esc, num};
use crate::level::{Level, Mode, MoverKind, Severity, Tile, FPS, TILE};
use crate::physics::*;
use crate::solve::*;
use std::fmt::Write as _;

#[derive(Clone, Debug)]
pub struct Diag {
    pub severity: Severity,
    pub code: &'static str,
    pub at: Option<(i32, i32)>,
    pub from: Option<(i32, i32)>,
    pub message: String,
    pub needs: Option<f64>,
    pub max: Option<f64>,
    pub fix: Option<String>,
}

impl Diag {
    fn new(severity: Severity, code: &'static str, at: Option<(i32, i32)>, message: String) -> Diag {
        Diag {
            severity,
            code,
            at,
            from: None,
            message,
            needs: None,
            max: None,
            fix: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub name: String,
    pub mode: &'static str,
    pub w: i32,
    pub h: i32,
    pub parsed: bool,
    pub beatable: bool,
    pub capped: bool,
    pub frames: u32,
    pub coins_total: usize,
    pub coins_got: usize,
    pub solution: Vec<u8>,
    pub diags: Vec<Diag>,
    pub jump: f64,
    pub gap: f64,
    pub speed: f64,
    pub states: usize,
    pub searches: usize,
}

impl Report {
    pub fn seconds(&self) -> f64 {
        self.frames as f64 / FPS as f64
    }

    pub fn unknown(&self) -> bool {
        self.parsed && self.capped && !self.beatable
    }

    pub fn verdict(&self) -> &'static str {
        if self.beatable {
            "beatable"
        } else if self.unknown() {
            "unknown"
        } else {
            "not_beatable"
        }
    }

    pub fn headline(&self) -> String {
        if !self.parsed {
            return "level has errors and was not played".into();
        }
        if self.beatable {
            format!("beatable in {:.1} s, {} of {} coins", self.seconds(), self.coins_got, self.coins_total)
        } else if self.unknown() {
            "UNKNOWN (search limit)".into()
        } else {
            "NOT beatable".into()
        }
    }

    pub fn errors(&self) -> usize {
        self.diags.iter().filter(|d| d.severity == Severity::Error).count()
    }

    pub fn to_text(&self, label: &str) -> String {
        let mut s = String::new();
        let _ = write!(s, "{label}: {}x{} {}", self.w, self.h, self.mode);
        if self.parsed && self.mode == "platformer" {
            let _ = write!(s, ", jump {:.1} tiles, gap {:.1} tiles, run {:.1} tiles/s", self.jump, self.gap, self.speed);
        }
        s.push('\n');
        for d in &self.diags {
            let _ = writeln!(s, "  {:<7} {}", d.severity.name(), d.message);
            if let Some(f) = &d.fix {
                let _ = writeln!(s, "          fix: {f}");
            }
        }
        let _ = writeln!(s, "  result  {}", self.headline());
        s
    }

    pub fn to_json(&self) -> String {
        let mut s = String::from("{");
        let _ = write!(s, "\"name\":\"{}\",\"mode\":\"{}\",\"width\":{},\"height\":{},", esc(&self.name), self.mode, self.w, self.h);
        let beatable = if self.unknown() { "null".to_string() } else { self.beatable.to_string() };
        let _ = write!(s, "\"played\":{},\"beatable\":{beatable},\"verdict\":\"{}\",\"capped\":{},", self.parsed, self.verdict(), self.capped);
        let _ = write!(s, "\"summary\":\"{}\",", esc(&self.headline()));
        if self.beatable {
            let _ = write!(s, "\"time_s\":{},\"frames\":{},", num(self.seconds(), 2), self.frames);
        }
        let _ = write!(s, "\"coins\":{{\"total\":{},\"collected\":{}}},", self.coins_total, self.coins_got);
        let _ = write!(
            s,
            "\"physics\":{{\"jump_tiles\":{},\"gap_tiles\":{},\"run_tiles_per_s\":{}}},",
            num(self.jump, 2),
            num(self.gap, 2),
            num(self.speed, 2)
        );
        let _ = write!(s, "\"errors\":{},\"diagnostics\":[", self.errors());
        for (i, d) in self.diags.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "{{\"severity\":\"{}\",\"code\":\"{}\",", d.severity.name(), d.code);
            if let Some((x, y)) = d.at {
                let _ = write!(s, "\"at\":[{x},{y}],");
            }
            if let Some((x, y)) = d.from {
                let _ = write!(s, "\"from\":[{x},{y}],");
            }
            if let Some(v) = d.needs {
                let _ = write!(s, "\"needs\":{},", num(v, 1));
            }
            if let Some(v) = d.max {
                let _ = write!(s, "\"max\":{},", num(v, 1));
            }
            if let Some(f) = &d.fix {
                let _ = write!(s, "\"fix\":\"{}\",", esc(f));
            }
            let _ = write!(s, "\"message\":\"{}\"}}", esc(&d.message));
        }
        s.push_str("],");
        if self.beatable {
            let _ = write!(s, "\"solution\":\"{}\",", crate::trace::encode(&self.solution));
        }
        let _ = write!(s, "\"search\":{{\"states\":{},\"searches\":{}}}}}", self.states, self.searches);
        s
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Target {
    Goal,
    Coin(usize),
    Key(usize),
}

fn target_name(lvl: &Level, t: Target) -> (String, (i32, i32)) {
    match t {
        Target::Goal => {
            let g = lvl.goals[0];
            ("goal".into(), g)
        }
        Target::Coin(i) => ("coin".into(), lvl.coins[i]),
        Target::Key(i) => ("key".into(), lvl.keys[i]),
    }
}

fn want_of(ts: &[Target]) -> Want {
    let mut w = Want::default();
    for t in ts {
        match *t {
            Target::Goal => w.goal = true,
            Target::Coin(i) => w.coins |= 1u64 << i,
            Target::Key(i) => w.keys |= 1u16 << i,
        }
    }
    w
}

fn reached_node(g: &Graph, t: Target) -> Option<u32> {
    match t {
        Target::Goal => g.goal_first,
        Target::Coin(i) => Some(g.coin_first[i]).filter(|v| *v != u32::MAX),
        Target::Key(i) => Some(g.key_first[i]).filter(|v| *v != u32::MAX),
    }
}

#[derive(Clone, Copy, Default)]
struct Mods<'m> {
    jump: f64,
    speed: f64,
    removed: Option<&'m [bool]>,
    enemies: u32,
    extra_keys: u8,
    no_movers: bool,
    restored: u32,
}

struct Ctx<'l> {
    lvl: &'l Level,
    stand: std::collections::HashSet<(i32, i32)>,
    horizon: u32,
    states: usize,
    searches: usize,
    budget: usize,
    tried_max: [bool; 2],
    max_states: usize,
    limit_hit: bool,
}

impl<'l> Ctx<'l> {
    fn probe(&mut self, m: Mods, start: Option<State>, ts: &[Target]) -> Option<Graph> {
        if self.budget == 0 || (self.limit_hit && start.is_none()) {
            return None;
        }
        self.budget -= 1;
        let phys = Phys::new(self.lvl, if m.jump > 0.0 { m.jump } else { 1.0 }, if m.speed > 0.0 { m.speed } else { 1.0 });
        let mut world = World::with_phys(self.lvl, phys);
        world.removed = m.removed;
        world.removed_enemies = m.enemies;
        world.extra_keys = m.extra_keys;
        if m.no_movers {
            let lvl = self.lvl;
            world.platforms.retain(|&i| m.restored & (1 << i) != 0 && lvl.movers[i].kind == MoverKind::Platform);
            world.enemies.retain(|&i| m.restored & (1 << i) != 0 && lvl.movers[i].kind == MoverKind::Enemy);
        }
        let mut sr = Searcher::new(&world);
        if m.no_movers && m.restored == 0 {
            sr.zones.clear();
        }
        let st = start.unwrap_or_else(|| world.spawn());
        let mut opts = Opts::probe(self.horizon, self.max_states, want_of(ts));
        if self.lvl.params.all_coins {
            opts.track_coins = all_mask(self.lvl);
        }
        let g = sr.search(st, &opts);
        self.states += g.nodes.len();
        self.searches += 1;
        if g.capped && ts.iter().any(|&t| reached_node(&g, t).is_none()) {
            self.limit_hit = true;
        }
        Some(g)
    }

    fn movers_block(&mut self, t: Target) -> Option<Vec<usize>> {
        let count = self.lvl.movers.len();
        if count == 0 {
            return Some(Vec::new());
        }
        let bare = Mods { jump: 1.0, speed: 1.0, no_movers: true, ..Default::default() };
        let g = self.probe(bare, None, &[t])?;
        if reached_node(&g, t).is_none() {
            return Some(Vec::new());
        }
        let mut restored = 0u32;
        for i in 0..count {
            let g = self.probe(Mods { restored: restored | (1 << i), ..bare }, None, &[t])?;
            if reached_node(&g, t).is_some() {
                restored |= 1 << i;
            }
        }
        Some((0..count).filter(|i| restored & (1 << i) == 0).collect())
    }

    fn takeoff(&self, g: &Graph, v: u32, phys: &Phys) -> (i32, i32) {
        let path = g.path_nodes(v);
        let world = World::with_phys(self.lvl, *phys);
        if !self.stand.is_empty() {
            let mut last = world.feet_tile(&g.nodes[0].st);
            for &n in path.iter().take(path.len().saturating_sub(1)) {
                let s = &g.nodes[n as usize].st;
                if s.grounded() || s.climbing() {
                    let ft = world.feet_tile(s);
                    if self.stand.contains(&ft) {
                        last = ft;
                    } else {
                        break;
                    }
                }
            }
            return last;
        }
        for &n in path.iter().rev().skip(1) {
            let s = &g.nodes[n as usize].st;
            if s.grounded() || s.climbing() {
                return world.feet_tile(s);
            }
        }
        world.feet_tile(&g.nodes[0].st)
    }

    fn min_scale(&mut self, jump_axis: bool, start: Option<State>, ts: &[Target]) -> Vec<Option<(f64, (i32, i32))>> {
        const GRID: [f64; 9] = [1.08, 1.16, 1.25, 1.35, 1.5, 1.7, 2.0, 2.4, 3.0];
        let mut res: Vec<Option<(f64, (i32, i32))>> = vec![None; ts.len()];
        let mut bracket: Vec<Option<(f64, f64)>> = vec![None; ts.len()];
        let mut lo = 1.0;
        for &s in GRID.iter() {
            let pending: Vec<usize> = (0..ts.len()).filter(|&i| bracket[i].is_none()).collect();
            if pending.is_empty() {
                break;
            }
            let pts: Vec<Target> = pending.iter().map(|&i| ts[i]).collect();
            let m = if jump_axis { Mods { jump: s, speed: 1.0, ..Default::default() } } else { Mods { jump: 1.0, speed: s, ..Default::default() } };
            let Some(g) = self.probe(m, start, &pts) else { break };
            let phys = Phys::new(self.lvl, m.jump, m.speed);
            for &i in &pending {
                if let Some(v) = reached_node(&g, ts[i]) {
                    bracket[i] = Some((lo, s));
                    res[i] = Some((s, self.takeoff(&g, v, &phys)));
                }
            }
            lo = s;
            if s == GRID[GRID.len() - 1] && start.is_none() {
                self.tried_max[if jump_axis { 0 } else { 1 }] = true;
            }
        }
        for i in 0..ts.len() {
            let Some((mut a, mut b)) = bracket[i] else { continue };
            for _ in 0..4 {
                let mid = (a + b) / 2.0;
                let m = if jump_axis { Mods { jump: mid, speed: 1.0, ..Default::default() } } else { Mods { jump: 1.0, speed: mid, ..Default::default() } };
                let Some(g) = self.probe(m, start, &[ts[i]]) else { break };
                if let Some(v) = reached_node(&g, ts[i]) {
                    let phys = Phys::new(self.lvl, m.jump, m.speed);
                    res[i] = Some((mid, self.takeoff(&g, v, &phys)));
                    b = mid;
                } else {
                    a = mid;
                }
            }
        }
        res
    }
}

fn all_mask(lvl: &Level) -> u64 {
    if lvl.coins.is_empty() {
        0
    } else if lvl.coins.len() >= 64 {
        u64::MAX
    } else {
        (1u64 << lvl.coins.len()) - 1
    }
}

fn spike_clusters(lvl: &Level) -> Vec<Vec<(i32, i32)>> {
    let mut seen = vec![false; lvl.tiles.len()];
    let mut out = Vec::new();
    for y in 0..lvl.h {
        for x in 0..lvl.w {
            let i = lvl.idx(x, y);
            if seen[i] || lvl.tiles[i] != Tile::Spike {
                continue;
            }
            let mut comp = Vec::new();
            let mut st = vec![(x, y)];
            seen[i] = true;
            while let Some((cx, cy)) = st.pop() {
                comp.push((cx, cy));
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if lvl.in_bounds(nx, ny) {
                        let j = lvl.idx(nx, ny);
                        if !seen[j] && lvl.tiles[j] == Tile::Spike {
                            seen[j] = true;
                            st.push((nx, ny));
                        }
                    }
                }
            }
            comp.sort();
            out.push(comp);
        }
    }
    out
}

fn span(c: &[(i32, i32)]) -> String {
    let (x0, y0) = c.iter().fold((i32::MAX, i32::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let (x1, y1) = c.iter().fold((i32::MIN, i32::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    if (x0, y0) == (x1, y1) {
        format!("({x0},{y0})")
    } else {
        format!("({x0},{y0})-({x1},{y1})")
    }
}

fn closest(lvl: &Level, g: &Graph, at: (i32, i32), phys: &Phys) -> Option<((i32, i32), f64)> {
    let world = World::with_phys(lvl, *phys);
    let (tx0, ty0) = (at.0 * TILE, at.1 * TILE);
    let mut best: Option<(i64, (i32, i32))> = None;
    for n in &g.nodes {
        let s = &n.st;
        let dx = (tx0 - (s.x + phys.pw)).max(s.x - (tx0 + TILE)).max(0) as i64;
        let dy = (ty0 - (s.y + phys.ph)).max(s.y - (ty0 + TILE)).max(0) as i64;
        let d = dx * dx + dy * dy;
        if best.map_or(true, |b| d < b.0) {
            best = Some((d, world.center_tile(s)));
        }
    }
    best.map(|(d, p)| (p, (d as f64).sqrt() / TILE as f64))
}

struct Explain {
    diags: Vec<Diag>,
}

fn not_reached(t: Target, what: &str, at: (i32, i32), max_states: usize) -> Diag {
    let mut d = Diag::new(
        Severity::Warning,
        if t == Target::Goal { "goal_not_reached" } else { "not_reached" },
        Some(at),
        format!(
            "{what} at ({},{}) not reached before the search limit ({max_states} states); this is not proof that it is unreachable",
            at.0, at.1
        ),
    );
    d.fix = Some("raise the limit: `--max-states N` on the command line, `max_states` in the MCP tools".into());
    d
}

fn explain_unreachable(ctx: &mut Ctx, base_graph: &Graph, ts: &[Target], beatable: bool, phys: &Phys) -> Explain {
    let lvl = ctx.lvl;
    let mut out = Explain { diags: Vec::new() };
    if ts.is_empty() {
        return out;
    }
    let mut fixed: Vec<bool> = vec![false; ts.len()];
    let mut msgs: Vec<Vec<Diag>> = vec![Vec::new(); ts.len()];
    if lvl.mode == Mode::Platformer {
        let j = ctx.min_scale(true, None, ts);
        let sp = ctx.min_scale(false, None, ts);
        let base_jump = phys.jump_tiles();
        let base_gap = phys.max_gap_tiles();
        for i in 0..ts.len() {
            let (what, at) = target_name(lvl, ts[i]);
            let pick = match (j[i], sp[i]) {
                (Some(a), Some(b)) => Some(if a.0 <= b.0 + 0.02 { (true, a) } else { (false, b) }),
                (Some(a), None) => Some((true, a)),
                (None, Some(b)) => Some((false, b)),
                (None, None) => None,
            };
            if let Some((vertical, (s, from))) = pick {
                let mut d;
                if vertical {
                    let need = (lvl.params.jump + LEDGE_MARGIN) * s - LEDGE_MARGIN;
                    let need = (need * 10.0).ceil() / 10.0;
                    d = Diag::new(
                        Severity::Error,
                        if ts[i] == Target::Goal { "goal_unreachable" } else { "unreachable" },
                        Some(at),
                        format!("unreachable: {what} at ({},{}) needs a {:.1}-tile jump, max is {:.1} (from ({},{}))", at.0, at.1, need, base_jump, from.0, from.1),
                    );
                    d.needs = Some(need);
                    d.max = Some(base_jump);
                    d.fix = Some(format!("lower the {what} or add a step so no jump is taller than {:.1} tiles (or set `jump: {:.1}`)", base_jump, need));
                } else {
                    let p2 = Phys::new(lvl, 1.0, s);
                    let need = (p2.max_gap_tiles() * 10.0).ceil() / 10.0;
                    d = Diag::new(
                        Severity::Error,
                        if ts[i] == Target::Goal { "goal_unreachable" } else { "unreachable" },
                        Some(at),
                        format!("unreachable: {what} at ({},{}) needs a {:.1}-tile gap jump, max is {:.1} (from ({},{}))", at.0, at.1, need, base_gap, from.0, from.1),
                    );
                    d.needs = Some(need);
                    d.max = Some(base_gap);
                    d.fix = Some(format!("shorten the gap to {:.0} tiles or less, or add a platform in between", base_gap.floor()));
                }
                d.from = Some(from);
                msgs[i].push(d);
                fixed[i] = true;
            }
        }
    }
    let clusters = spike_clusters(lvl);
    let mut cl_rank: Vec<(u32, usize)> = clusters
        .iter()
        .enumerate()
        .map(|(ci, c)| (c.iter().map(|p| *base_graph.spike_deaths.get(&(lvl.idx(p.0, p.1) as u16)).unwrap_or(&0)).sum::<u32>(), ci))
        .filter(|x| x.0 > 0)
        .collect();
    cl_rank.sort_by(|a, b| b.cmp(a));
    for &(_, ci) in cl_rank.iter().take(12) {
        let pending: Vec<usize> = (0..ts.len()).filter(|&i| ts[i] == Target::Goal || !fixed[i]).collect();
        if pending.is_empty() {
            break;
        }
        let mut mask = vec![false; lvl.tiles.len()];
        for p in &clusters[ci] {
            mask[lvl.idx(p.0, p.1)] = true;
        }
        let pts: Vec<Target> = pending.iter().map(|&i| ts[i]).collect();
        let Some(g) = ctx.probe(Mods { jump: 1.0, speed: 1.0, removed: Some(&mask), ..Default::default() }, None, &pts) else { break };
        for &i in &pending {
            if reached_node(&g, ts[i]).is_some() {
                let (what, at) = target_name(lvl, ts[i]);
                let sp = span(&clusters[ci]);
                let mut d = Diag::new(
                    Severity::Error,
                    if ts[i] == Target::Goal { "goal_blocked_by_spikes" } else { "blocked_by_spikes" },
                    Some(clusters[ci][0]),
                    format!("spikes at {sp} make the only path to the {what} at ({},{}) impossible", at.0, at.1),
                );
                d.fix = Some(format!("remove or move the spikes at {sp}, or give the player a way over them"));
                msgs[i].push(d);
                fixed[i] = true;
            }
        }
    }
    if lvl.mode == Mode::Platformer {
        let mut runs: Vec<(u32, Vec<(i32, i32)>)> = Vec::new();
        let mut seen = vec![false; lvl.tiles.len()];
        let mut bumped: Vec<(u32, u32)> = base_graph.bumps.iter().map(|(k, v)| (*k, *v)).collect();
        bumped.sort();
        for &(idx, _) in &bumped {
            let i = idx as usize;
            if i >= lvl.tiles.len() || seen[i] || lvl.tiles[i] != Tile::Solid {
                continue;
            }
            let (x, y) = ((i as i32) % lvl.w, (i as i32) / lvl.w);
            let roof = |xx: i32| y == 0 || lvl.tile(xx, y - 1) == Tile::Solid;
            if !roof(x) {
                continue;
            }
            let mut x0 = x;
            while x0 > 0 && lvl.tile(x0 - 1, y) == Tile::Solid && lvl.tile(x0 - 1, y + 1) != Tile::Solid && roof(x0 - 1) {
                x0 -= 1;
            }
            let mut x1 = x;
            while x1 + 1 < lvl.w && lvl.tile(x1 + 1, y) == Tile::Solid && lvl.tile(x1 + 1, y + 1) != Tile::Solid && roof(x1 + 1) {
                x1 += 1;
            }
            let mut cnt = 0;
            let mut cells = Vec::new();
            for xx in x0..=x1 {
                let j = lvl.idx(xx, y);
                seen[j] = true;
                cnt += base_graph.bumps.get(&(j as u32)).copied().unwrap_or(0);
                cells.push((xx, y));
            }
            runs.push((cnt, cells));
        }
        runs.sort_by(|a, b| b.0.cmp(&a.0));
        for (_, cells) in runs.iter().take(6) {
            let pending: Vec<usize> = (0..ts.len()).filter(|&i| ts[i] == Target::Goal || !fixed[i]).collect();
            if pending.is_empty() {
                break;
            }
            let mut mask = vec![false; lvl.tiles.len()];
            for p in cells {
                mask[lvl.idx(p.0, p.1)] = true;
            }
            let pts: Vec<Target> = pending.iter().map(|&i| ts[i]).collect();
            let Some(g) = ctx.probe(Mods { jump: 1.0, speed: 1.0, removed: Some(&mask), ..Default::default() }, None, &pts) else { break };
            for &i in &pending {
                if reached_node(&g, ts[i]).is_some() {
                    let (what, at) = target_name(lvl, ts[i]);
                    let sp = span(cells);
                    let mut d = Diag::new(
                        Severity::Error,
                        if ts[i] == Target::Goal { "goal_blocked_by_ceiling" } else { "blocked_by_ceiling" },
                        Some(cells[0]),
                        format!("the ceiling at {sp} cuts off the only jump to the {what} at ({},{})", at.0, at.1),
                    );
                    d.fix = Some(format!("raise or remove the blocks at {sp} to give the jump more headroom"));
                    msgs[i].push(d);
                    fixed[i] = true;
                }
            }
        }
    }
    let mut en_rank: Vec<(u32, usize)> = base_graph.enemy_deaths.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, c)| (*c, i)).collect();
    en_rank.sort_by(|a, b| b.cmp(a));
    for &(_, ei) in en_rank.iter().take(8) {
        let pending: Vec<usize> = (0..ts.len()).filter(|&i| ts[i] == Target::Goal || !fixed[i]).collect();
        if pending.is_empty() {
            break;
        }
        let pts: Vec<Target> = pending.iter().map(|&i| ts[i]).collect();
        let Some(g) = ctx.probe(Mods { jump: 1.0, speed: 1.0, enemies: 1 << ei, ..Default::default() }, None, &pts) else { break };
        let m = &lvl.movers[ei];
        for &i in &pending {
            if reached_node(&g, ts[i]).is_some() {
                let (what, at) = target_name(lvl, ts[i]);
                let mut d = Diag::new(
                    Severity::Error,
                    if ts[i] == Target::Goal { "goal_blocked_by_enemy" } else { "blocked_by_enemy" },
                    Some(m.tile),
                    format!(
                        "the enemy patrolling ({},{})-({},{}) blocks the only path to the {what} at ({},{})",
                        m.tile.0, m.tile.1, m.end_tile.0, m.end_tile.1, at.0, at.1
                    ),
                );
                d.fix = Some("shorten its patrol, slow it down, or leave a gap the player can wait in".into());
                msgs[i].push(d);
                fixed[i] = true;
            }
        }
    }
    if !lvl.doors.is_empty() {
        let pending: Vec<usize> = (0..ts.len()).filter(|&i| ts[i] == Target::Goal || !fixed[i]).collect();
        if !pending.is_empty() {
            let pts: Vec<Target> = pending.iter().map(|&i| ts[i]).collect();
            if let Some(g) = ctx.probe(Mods { jump: 1.0, speed: 1.0, extra_keys: lvl.doors.len().min(8) as u8, ..Default::default() }, None, &pts) {
                for &i in &pending {
                    if let Some(v) = reached_node(&g, ts[i]) {
                        let (what, at) = target_name(lvl, ts[i]);
                        let opened = g.nodes[v as usize].st.doors;
                        let doors: Vec<String> = (0..lvl.doors.len()).filter(|d| opened & (1 << d) != 0).map(|d| format!("({},{})", lvl.doors[d].0, lvl.doors[d].1)).collect();
                        let at_door = (0..lvl.doors.len()).find(|d| opened & (1 << d) != 0).map(|d| lvl.doors[d]);
                        let mut d = Diag::new(
                            Severity::Error,
                            if ts[i] == Target::Goal { "goal_behind_locked_door" } else { "behind_locked_door" },
                            at_door.or(Some(at)),
                            format!(
                                "the {what} at ({},{}) is behind the locked door{} {} and no reachable key opens {}",
                                at.0,
                                at.1,
                                if doors.len() > 1 { "s" } else { "" },
                                doors.join(", "),
                                if doors.len() > 1 { "them" } else { "it" }
                            ),
                        );
                        d.fix = Some("put a key `k` where the player can reach it before the door".into());
                        msgs[i].push(d);
                        fixed[i] = true;
                    }
                }
            }
        }
    }
    for i in 0..ts.len() {
        let mut walled = false;
        if msgs[i].is_empty() && lvl.mode == Mode::TopDown {
            let found = ctx.movers_block(ts[i]);
            walled = found.as_ref().map_or(false, |b| b.is_empty());
            if let Some(blockers) = found.filter(|b| !b.is_empty()) {
                let (what, at) = target_name(lvl, ts[i]);
                let names: Vec<String> = blockers
                    .iter()
                    .map(|&b| {
                        let m = &lvl.movers[b];
                        let kind = match m.kind {
                            MoverKind::Enemy => "enemy patrolling",
                            MoverKind::Platform => "platform moving",
                        };
                        format!("the {kind} ({},{})-({},{})", m.tile.0, m.tile.1, m.end_tile.0, m.end_tile.1)
                    })
                    .collect();
                let enemy = blockers.iter().any(|&b| lvl.movers[b].kind == MoverKind::Enemy);
                let code = match (enemy, ts[i] == Target::Goal) {
                    (true, true) => "goal_blocked_by_enemy",
                    (true, false) => "blocked_by_enemy",
                    (false, true) => "goal_unreachable",
                    (false, false) => "unreachable",
                };
                let verb = if names.len() > 1 { "together block" } else { "blocks" };
                let mut d = Diag::new(
                    Severity::Error,
                    code,
                    Some(lvl.movers[blockers[0]].tile),
                    format!("{} {verb} the only path to the {what} at ({},{})", names.join(" and "), at.0, at.1),
                );
                d.fix = Some("shorten its patrol, slow it down, or leave a gap the player can wait in".into());
                msgs[i].push(d);
            }
        }
        if ctx.limit_hit {
            let (what, at) = target_name(lvl, ts[i]);
            msgs[i] = vec![not_reached(ts[i], &what, at, ctx.max_states)];
        }
        if msgs[i].is_empty() {
            let (what, at) = target_name(lvl, ts[i]);
            let near = closest(lvl, base_graph, at, phys);
            let mut m = if walled {
                format!("unreachable: {what} at ({},{}) is walled off", at.0, at.1)
            } else if ctx.tried_max == [true, true] {
                format!("unreachable: {what} at ({},{}) stays out of reach even with a 3x higher jump or a 3x faster run", at.0, at.1)
            } else {
                format!("unreachable: {what} at ({},{}): no route reaches it", at.0, at.1)
            };
            if let Some((p, d)) = near {
                let _ = write!(m, "; the player gets no closer than ({},{}), {:.1} tiles away", p.0, p.1, d);
            }
            if base_graph.horizon_hit {
                let _ = write!(m, " within the {:.0} s time limit", lvl.params.time);
            }
            let mut d = Diag::new(Severity::Error, if ts[i] == Target::Goal { "goal_unreachable" } else { "unreachable" }, Some(at), m);
            d.from = near.map(|n| n.0);
            d.fix = Some(if lvl.mode == Mode::Platformer {
                "open a passage, add a ladder `H`, or add platforms leading to it".into()
            } else {
                "open a passage in the walls around it".into()
            });
            msgs[i].push(d);
        }
        let _ = beatable;
        let rank = |c: &str| match c {
            "goal_behind_locked_door" | "behind_locked_door" => 0,
            "goal_blocked_by_spikes" | "blocked_by_spikes" => 1,
            "goal_blocked_by_enemy" | "blocked_by_enemy" => 2,
            "goal_blocked_by_ceiling" | "blocked_by_ceiling" => 3,
            _ => 4,
        };
        msgs[i].sort_by_key(|d| rank(d.code));
    }
    for i in 0..ts.len() {
        if ctx.limit_hit && msgs[i].first().map_or(false, |d| d.severity == Severity::Error) {
            let at = target_name(lvl, ts[i]);
            msgs[i] = vec![not_reached(ts[i], &at.0, at.1, ctx.max_states)];
        }
        out.diags.extend(msgs[i].drain(..));
    }
    out
}

pub fn check(lvl: &Level) -> Report {
    check_with(lvl, DEFAULT_MAX_STATES)
}

pub fn check_with(lvl: &Level, max_states: usize) -> Report {
    let max_states = max_states.max(1);
    let mut r = Report {
        name: lvl.name.clone(),
        mode: lvl.mode.name(),
        w: lvl.w,
        h: lvl.h,
        coins_total: lvl.coins.len(),
        ..Default::default()
    };
    for n in &lvl.notes {
        r.diags.push(Diag::new(n.severity, n.code, None, n.message.clone()));
    }
    if lvl.has_errors() {
        return r;
    }
    r.parsed = true;
    let world = World::new(lvl);
    let phys = world.phys;
    r.jump = phys.jump_tiles();
    r.gap = phys.max_gap_tiles();
    r.speed = phys.speed_tiles();
    if lvl.mode == Mode::TopDown {
        r.jump = 0.0;
        r.gap = 0.0;
    }
    let horizon = (lvl.params.time * FPS as f64) as u32;
    let mut ctx = Ctx {
        lvl,
        stand: Default::default(),
        horizon,
        states: 0,
        searches: 0,
        budget: 90,
        tried_max: [false; 2],
        max_states,
        limit_hit: false,
    };
    let sr = Searcher::new(&world);
    let mut opts = Opts::full(horizon, max_states);
    if lvl.params.all_coins {
        opts.track_coins = all_mask(lvl);
    }
    let mut g = sr.search(world.spawn(), &opts);
    ctx.states += g.nodes.len();
    ctx.searches += 1;
    ctx.limit_hit = g.capped;
    if g.capped {
        r.diags.push(Diag::new(
            Severity::Warning,
            "search_capped",
            None,
            format!(
                "search stopped at the limit of {max_states} states; results may be incomplete (raise it with `--max-states N` or the MCP argument `max_states`)"
            ),
        ));
    }
    let n = g.nodes.len();
    let reach_coins: u64 = g.coin_touch.iter().fold(0, |a, b| a | b) | g.nodes.iter().fold(0, |a, nd| a | nd.st.coins);
    let reach_keys: u16 = g.nodes.iter().fold(0, |a, nd| a | nd.st.got_keys);
    let opened_doors: u16 = g.nodes.iter().fold(0, |a, nd| a | nd.st.doors);
    for nd in &g.nodes {
        if nd.st.grounded() || nd.st.climbing() {
            ctx.stand.insert(world.feet_tile(&nd.st));
        }
    }
    let mut unreachable: Vec<Target> = Vec::new();
    for i in 0..lvl.keys.len() {
        if reach_keys & (1 << i) == 0 {
            unreachable.push(Target::Key(i));
        }
    }
    for i in 0..lvl.coins.len() {
        if reach_coins & (1u64 << i) == 0 {
            unreachable.push(Target::Coin(i));
        }
    }

    if g.won.is_empty() && lvl.mode == Mode::Platformer && !g.capped && ctx.stand.is_empty() && g.fall_deaths > 0 {
        let mut d = Diag::new(Severity::Error, "no_floor", Some(lvl.start), "there is no floor: the player falls out of the map".into());
        d.fix = Some("add solid tiles `#` under the player start".into());
        r.diags.push(d);
    } else if g.won.is_empty() {
        g.edges = Vec::new();
        let mut ts = vec![Target::Goal];
        ts.extend(unreachable.iter().copied());
        let ex = explain_unreachable(&mut ctx, &g, &ts, false, &phys);
        r.diags.extend(ex.diags);
        if !ctx.limit_hit && lvl.params.all_coins && !lvl.coins.is_empty() && reach_coins == all_mask(lvl) {
            r.diags.push(Diag::new(
                Severity::Error,
                "coins_required",
                None,
                format!("every coin can be reached, but not all {} on one route that ends at the goal (`coins: all` is set)", lvl.coins.len()),
            ));
        }
    } else {
        let mut can_win = can_reach(n, &g.edges, &g.won);
        for (i, nd) in g.nodes.iter().enumerate() {
            if nd.st.t >= horizon {
                can_win[i] = true;
            }
        }
        let win_coins: u64 = (0..n).filter(|&i| can_win[i]).fold(0, |a, i| a | g.coin_touch[i] | g.nodes[i].st.coins);
        let mut trace = g.path(g.best_win.or(g.goal_first).unwrap());
        let target = win_coins & all_mask(lvl);
        if target != 0 && !lvl.params.all_coins {
            if let Some(t) = coin_route(&mut ctx, &sr, &world, target) {
                trace = t;
            } else {
                let mut ob = Opts::full(horizon, max_states);
                ob.edges = false;
                ob.track_coins = target;
                ob.win_mask = Some(target);
                ob.max_nodes = max_states / 5 * 3;
                let gb = sr.search(world.spawn(), &ob);
                ctx.states += gb.nodes.len();
                ctx.searches += 1;
                if let Some(b) = gb.best_win {
                    trace = gb.path(b);
                }
            }
        }
        let (mut end, mut frames) = world.run(&trace);
        if !end.won() {
            trace = g.path(g.goal_first.unwrap());
            let rr = world.run(&trace);
            end = rr.0;
            frames = rr.1;
            r.diags.push(Diag::new(Severity::Warning, "replay_fallback", None, "internal: coin route did not replay; using the direct route".into()));
        }
        if end.won() {
            trace = simplify(&world, trace, end.coins.count_ones());
            let rr = world.run(&trace);
            end = rr.0;
            frames = rr.1;
        }
        r.beatable = end.won();
        r.frames = frames as u32;
        r.coins_got = end.coins.count_ones() as usize;
        r.solution = trace;

        let mut coin_trap = Vec::new();
        let mut coin_conflict = Vec::new();
        for i in 0..lvl.coins.len() {
            let bit = 1u64 << i;
            if g.capped || end.coins & bit != 0 || reach_coins & bit == 0 {
                continue;
            }
            if win_coins & bit == 0 {
                coin_trap.push(i);
            } else {
                coin_conflict.push(i);
            }
        }
        let ex = explain_unreachable(&mut ctx, &g, &unreachable, true, &phys);
        r.diags.extend(ex.diags);
        let before = r.diags.len();
        if !g.capped {
            softlocks(&mut ctx, &g, &can_win, &mut r, &world, horizon);
        }
        let soft_msgs: Vec<String> = r.diags[before..].iter().map(|d| d.message.clone()).collect();
        for &i in &coin_trap {
            let at = lvl.coins[i];
            let tag = format!("the coin at ({},{})", at.0, at.1);
            if soft_msgs.iter().any(|m| m.contains(&tag)) {
                continue;
            }
            let at = lvl.coins[i];
            let mut d = Diag::new(
                Severity::Error,
                "coin_softlock",
                Some(at),
                format!("softlock: taking the coin at ({},{}) leaves the player stuck; the goal can't be reached after it", at.0, at.1),
            );
            d.fix = Some("add a way back out (a ladder `H`, a step, or a lower ledge) near the coin".into());
            r.diags.push(d);
        }
        for &i in &coin_conflict {
            let at = lvl.coins[i];
            r.diags.push(Diag::new(
                Severity::Warning,
                "coin_route",
                Some(at),
                format!("the coin at ({},{}) can be reached, but not on the same route as the other coins and the goal", at.0, at.1),
            ));
        }
        let skipped = lvl.coins.len() - r.coins_got;
        if skipped > 0 {
            let mut d = Diag::new(
                Severity::Warning,
                "coins_skipped",
                None,
                if g.capped {
                    format!("the route found skips {} of {} coins", skipped, lvl.coins.len())
                } else {
                    format!("goal reachable, but only by skipping {} of {} coins", skipped, lvl.coins.len())
                },
            );
            d.needs = Some(lvl.coins.len() as f64);
            d.max = Some(r.coins_got as f64);
            r.diags.insert(0, d);
        }
        for i in 0..lvl.doors.len() {
            if !g.capped && opened_doors & (1 << i) == 0 {
                let at = lvl.doors[i];
                r.diags.push(Diag::new(
                    Severity::Warning,
                    "door_never_opens",
                    Some(at),
                    format!("the door at ({},{}) is never opened: no key is left when the player reaches it", at.0, at.1),
                ));
            }
        }
    }
    if r.beatable {
        r.diags.insert(0, Diag::new(Severity::Info, "beatable", None, r.headline()));
    }
    r.capped = ctx.limit_hit;
    r.states = ctx.states;
    r.searches = ctx.searches;
    r
}

fn simplify(world: &World, mut tr: Vec<u8>, coins: u32) -> Vec<u8> {
    let ok = |t: &[u8], limit: usize| {
        let (s, f) = world.run(t);
        s.won() && s.coins.count_ones() >= coins && f <= limit
    };
    let mut limit = world.run(&tr).1;
    let mut i = 0;
    while i < tr.len() {
        if tr[i] & BTN_J != 0 && (i == 0 || tr[i - 1] & BTN_J == 0) {
            let mut j = i;
            while j < tr.len() && tr[j] & BTN_J != 0 {
                j += 1;
            }
            let mut c = tr.clone();
            for b in &mut c[i..j] {
                *b &= !BTN_J;
            }
            if ok(&c, limit) {
                tr = c;
                limit = world.run(&tr).1;
                continue;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let mut i = 1;
    while i + 1 < tr.len() {
        if tr[i] != tr[i - 1] && tr[i - 1] == tr[i + 1] && tr[i] & BTN_J == 0 {
            let mut c = tr.clone();
            c[i] = tr[i - 1];
            if ok(&c, limit) {
                tr = c;
                limit = world.run(&tr).1;
            }
        }
        i += 1;
    }
    let mut i = 0;
    while i < tr.len() {
        if tr[i] == 0 {
            let mut j = i;
            while j < tr.len() && tr[j] == 0 {
                j += 1;
            }
            if j < tr.len() && j - i <= 8 {
                let mut c = tr.clone();
                let fill = tr[j] & !BTN_J;
                for b in &mut c[i..j] {
                    *b = fill;
                }
                if fill != 0 && ok(&c, limit) {
                    tr = c;
                    limit = world.run(&tr).1;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    let (_, f) = world.run(&tr);
    tr.truncate(f);
    tr
}

fn coin_route(ctx: &mut Ctx, sr: &Searcher, world: &World, target: u64) -> Option<Vec<u8>> {
    coin_route_with(ctx, sr, world, target, false).or_else(|| coin_route_with(ctx, sr, world, target, true))
}

fn coin_route_with(ctx: &mut Ctx, sr: &Searcher, world: &World, target: u64, careful: bool) -> Option<Vec<u8>> {
    let lvl = ctx.lvl;
    let mut cur = world.spawn();
    let mut acts: Vec<u8> = Vec::new();
    let mut left = target;
    let mut skip: u64 = 0;
    let mut rounds = 0;
    while left != 0 {
        rounds += 1;
        let aim = left & !skip;
        if aim == 0 || rounds > 3 * lvl.coins.len() + 4 || ctx.budget < 2 {
            return None;
        }
        ctx.budget -= 2;
        let mut o = Opts::probe(ctx.horizon, ctx.max_states, Want::default());
        o.stop_any_coin = aim;
        let g = sr.search(cur, &o);
        ctx.states += g.nodes.len();
        ctx.searches += 1;
        let (v, c) = g
            .coin_first
            .iter()
            .enumerate()
            .filter(|(i, v)| aim & (1u64 << i) != 0 && **v != u32::MAX)
            .map(|(i, v)| (*v, i))
            .next()?;
        let part = g.path(v);
        let mut st = cur;
        for &a in &part {
            world.step(&mut st, a);
        }
        if st.coins & (1u64 << c) == 0 || st.over() {
            return None;
        }
        let rest = left & !st.coins;
        let ok = !careful || {
            let chk = Opts::probe(ctx.horizon, ctx.max_states, Want { goal: true, coins: rest, keys: 0 });
            let gc = sr.search(st, &chk);
            ctx.states += gc.nodes.len();
            ctx.searches += 1;
            gc.goal_first.is_some() && (0..lvl.coins.len()).all(|i| rest & (1u64 << i) == 0 || gc.coin_first[i] != u32::MAX)
        };
        if !ok {
            skip |= 1u64 << c;
            continue;
        }
        skip = 0;
        acts.extend_from_slice(&part);
        left = rest;
        cur = st;
    }
    if ctx.budget == 0 {
        return None;
    }
    ctx.budget -= 1;
    let mut fin = Opts::probe(ctx.horizon, ctx.max_states, Want::default());
    fin.stop_on_win = true;
    let g = sr.search(cur, &fin);
    ctx.states += g.nodes.len();
    ctx.searches += 1;
    let v = g.goal_first?;
    acts.extend(g.path(v));
    Some(acts)
}

fn softlocks(ctx: &mut Ctx, g: &Graph, can_win: &[bool], r: &mut Report, world: &World, horizon: u32) {
    let lvl = ctx.lvl;
    let n = g.nodes.len();
    if can_win.iter().all(|&c| c) {
        return;
    }
    let mut outdeg = vec![0u32; n];
    for &(a, _) in &g.edges {
        outdeg[a as usize] += 1;
    }
    let rev = Csr::build(n, &g.edges, true);
    let mut doomed = vec![false; n];
    let mut stack: Vec<u32> = (0..n as u32).filter(|&i| !can_win[i as usize] && outdeg[i as usize] == 0).collect();
    for &i in &stack {
        doomed[i as usize] = true;
    }
    while let Some(v) = stack.pop() {
        for &u in rev.of(v) {
            let ui = u as usize;
            if can_win[ui] || doomed[ui] {
                continue;
            }
            outdeg[ui] -= 1;
            if outdeg[ui] == 0 {
                doomed[ui] = true;
                stack.push(u);
            }
        }
    }
    let stuck = |i: usize| !can_win[i] && !doomed[i];
    let sr = Searcher::new(world);
    if (0..n).all(|i| !stuck(i)) {
        return;
    }
    let mut dsu = Dsu::new(n);
    for &(a, b) in &g.edges {
        if stuck(a as usize) && stuck(b as usize) {
            dsu.union(a, b);
        }
    }
    let mut first: FxMap<u32, (u32, u32, u32)> = FxMap::default();
    for &(a, b) in &g.edges {
        if can_win[a as usize] && stuck(b as usize) {
            let root = dsu.find(b);
            let t = g.nodes[b as usize].st.t;
            let e = first.entry(root).or_insert((u32::MAX, a, b));
            if t < e.0 {
                *e = (t, a, b);
            }
        }
    }
    let mut comps: Vec<(u32, u32, u32, u32)> = first.into_iter().map(|(root, (t, a, b))| (t, root, a, b)).collect();
    comps.sort();
    let mut coins_in: FxMap<u32, u64> = FxMap::default();
    let mut keys_in: FxMap<u32, u16> = FxMap::default();
    let mut bbox: FxMap<u32, (i32, i32, i32, i32)> = FxMap::default();
    let wanted: std::collections::HashSet<u32> = comps.iter().map(|c| c.1).collect();
    for i in 0..n {
        if !stuck(i) {
            continue;
        }
        let root = dsu.find(i as u32);
        if !wanted.contains(&root) {
            continue;
        }
        *coins_in.entry(root).or_insert(0) |= g.coin_touch[i];
        *keys_in.entry(root).or_insert(0) |= g.nodes[i].st.got_keys;
        let s = &g.nodes[i].st;
        if (s.grounded() || s.climbing()) && !sr.near_mover(s) {
            let (fx, fy) = world.feet_tile(s);
            let e = bbox.entry(root).or_insert((fx, fy, fx, fy));
            *e = (e.0.min(fx), e.1.min(fy), e.2.max(fx), e.3.max(fy));
        }
    }
    let mut reported = 0;
    let mut seen_msgs: Vec<String> = Vec::new();
    for &(_, root, a, b) in comps.iter() {
        if reported >= 3 {
            break;
        }
        if !bbox.contains_key(&root) {
            continue;
        }
        let sb = g.nodes[b as usize].st;
        let sa = g.nodes[a as usize].st;
        let Some(vg) = ctx.probe(Mods { jump: 1.0, speed: 1.0, ..Default::default() }, Some(sb), &[Target::Goal]) else { break };
        if vg.capped || vg.goal_first.is_some() || vg.horizon_hit && sb.t + 60 >= horizon {
            continue;
        }
        let _ = sa.got_keys;
        let from = world.feet_tile(&sa);
        let new_keys = sb.got_keys & !sa.got_keys;
        let new_doors = sb.doors & !sa.doors;
        let mut items: Vec<String> = Vec::new();
        let ci = coins_in.get(&root).copied().unwrap_or(0);
        let ki = keys_in.get(&root).copied().unwrap_or(0) & !sa.got_keys;
        for k in 0..lvl.keys.len() {
            if ki & (1 << k) != 0 {
                items.push(format!("the key at ({},{})", lvl.keys[k].0, lvl.keys[k].1));
            }
        }
        for c in 0..lvl.coins.len() {
            if ci & (1u64 << c) != 0 {
                items.push(format!("the coin at ({},{})", lvl.coins[c].0, lvl.coins[c].1));
            }
        }
        let region = bbox.get(&root).copied();
        let mut d;
        if new_doors != 0 {
            let di = new_doors.trailing_zeros() as usize;
            let at = lvl.doors[di];
            d = Diag::new(
                Severity::Error,
                "softlock",
                Some(at),
                format!("softlock: opening the door at ({},{}) spends the last key the player needs; the goal can't be reached after it", at.0, at.1),
            );
            d.fix = Some("add another key, or make the other locked door unnecessary".into());
        } else if new_keys != 0 {
            let ki = new_keys.trailing_zeros() as usize;
            let at = lvl.keys[ki];
            d = Diag::new(
                Severity::Error,
                "softlock",
                Some(at),
                format!("softlock: after taking the key at ({},{}) the player cannot return", at.0, at.1),
            );
            d.fix = Some("add a way back up from the key: a ladder `H`, a step, or a lower ledge".into());
        } else {
            let to = region.map(|b| if (b.0, b.1) == (b.2, b.3) { format!("({},{})", b.0, b.1) } else { format!("({},{})-({},{})", b.0, b.1, b.2, b.3) });
            let lure = if items.is_empty() { String::new() } else { format!(" to {}", items.join(" and ")) };
            let verb = if sb.y > sa.y { "dropping" } else { "moving" };
            let place = to.map(|t| format!(" into {t}")).unwrap_or_default();
            let at = region.map(|b| (b.0, b.1)).unwrap_or(world.feet_tile(&sb));
            if let Some(first_key) = (0..lvl.keys.len()).find(|k| ki & (1 << k) != 0) {
                let kp = lvl.keys[first_key];
                d = Diag::new(
                    Severity::Error,
                    "softlock",
                    Some(kp),
                    format!("softlock: after taking the key at ({},{}) the player cannot return ({verb} from ({},{}){place} is one-way)", kp.0, kp.1, from.0, from.1),
                );
            } else {
                d = Diag::new(
                    Severity::Error,
                    "softlock",
                    Some(at),
                    format!("softlock: after {verb} from ({},{}){place}{lure} the player cannot get back to the goal", from.0, from.1),
                );
            }
            d.from = Some(from);
            d.fix = Some("add a way back out: a ladder `H`, a step, or a lower ledge".into());
            if lvl.mode == Mode::Platformer {
                let esc = ctx.min_scale(true, Some(sb), &[Target::Goal]);
                if let Some(Some((s, _))) = esc.first() {
                    let need = (((lvl.params.jump + LEDGE_MARGIN) * s - LEDGE_MARGIN) * 10.0).ceil() / 10.0;
                    let _ = write!(d.message, "; climbing out needs a {:.1}-tile jump, max is {:.1}", need, world.phys.jump_tiles());
                    d.needs = Some(need);
                    d.max = Some(world.phys.jump_tiles());
                }
            }
        }
        if seen_msgs.contains(&d.message) {
            continue;
        }
        seen_msgs.push(d.message.clone());
        r.diags.push(d);
        reported += 1;
    }
}

pub fn movers_desc(lvl: &Level) -> Vec<String> {
    lvl.movers
        .iter()
        .map(|m| {
            format!(
                "{} ({},{})-({},{}) period {:.2} s",
                match m.kind {
                    MoverKind::Enemy => "enemy",
                    MoverKind::Platform => "platform",
                },
                m.tile.0,
                m.tile.1,
                m.end_tile.0,
                m.end_tile.1,
                m.period as f64 / FPS as f64
            )
        })
        .collect()
}
