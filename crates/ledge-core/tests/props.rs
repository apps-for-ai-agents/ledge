use ledge_core::level::{Level, Tile, TILE};
use ledge_core::physics::{World, BTN_D, BTN_J, BTN_L, BTN_R, BTN_U};
use ledge_core::{check, replay, trace};
use proptest::prelude::*;

fn build(w: usize, h: usize, cells: &[u8], start_x: usize, goal: (usize, usize), topdown: bool) -> String {
    let mut g = vec![vec![b'.'; w]; h];
    for y in 0..h {
        for x in 0..w {
            let c = cells[(y * w + x) % cells.len()];
            g[y][x] = c;
        }
    }
    for x in 0..w {
        g[0][x] = b'#';
        g[h - 1][x] = b'#';
    }
    for y in 0..h {
        g[y][0] = b'#';
        g[y][w - 1] = b'#';
    }
    let sx = 1 + start_x % (w - 2);
    g[h - 2][sx] = b'@';
    g[h - 3][sx] = b'.';
    let gx = 1 + goal.0 % (w - 2);
    let gy = 1 + goal.1 % (h - 2);
    if (gx, gy) == (sx, h - 2) {
        g[gy][(gx % (w - 3)) + 1] = b'G';
    } else {
        g[gy][gx] = b'G';
    }
    let mut s = String::new();
    if topdown {
        s.push_str("mode: topdown\n");
    }
    s.push_str("time: 30\nmap:\n");
    for row in g {
        s.push_str(std::str::from_utf8(&row).unwrap());
        s.push('\n');
    }
    s
}

fn cell() -> impl Strategy<Value = u8> {
    prop_oneof![
        30 => Just(b'.'),
        8 => Just(b'#'),
        2 => Just(b'='),
        1 => Just(b'H'),
        1 => Just(b'^'),
        2 => Just(b'o'),
        1 => Just(b'k'),
        1 => Just(b'D'),
    ]
}

fn level() -> impl Strategy<Value = String> {
    (10usize..22, 6usize..10, proptest::collection::vec(cell(), 40..120), 0usize..64, (0usize..64, 0usize..64), proptest::bool::weighted(0.2))
        .prop_map(|(w, h, cells, sx, goal, td)| build(w, h, &cells, sx, goal, td))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, ..ProptestConfig::default() })]

    #[test]
    fn solver_trace_replays_to_a_win(text in level()) {
        let lvl = Level::parse(&text);
        prop_assume!(!lvl.has_errors());
        let r = check(&lvl);
        if r.beatable {
            let rp = replay(&lvl, &r.solution);
            prop_assert!(rp.won, "trace did not win: {} after {} frames\n{}", rp.cause, rp.frames, text);
            prop_assert_eq!(rp.frames, r.frames as usize);
            prop_assert_eq!(rp.coins as usize, r.coins_got);
            let again = replay(&lvl, &trace::decode(&trace::encode(&r.solution)).unwrap());
            prop_assert!(again.won);
            prop_assert_eq!(again.frames, rp.frames);
        }
        let r2 = check(&lvl);
        prop_assert_eq!(r.to_text("x"), r2.to_text("x"));
        prop_assert_eq!(r.solution, r2.solution);
    }

    #[test]
    fn player_never_ends_inside_a_wall(text in level(), inputs in proptest::collection::vec(0u8..32, 1..400)) {
        let lvl = Level::parse(&text);
        prop_assume!(!lvl.has_errors());
        let world = World::new(&lvl);
        let p = world.phys;
        let mut s = world.spawn();
        for &b in &inputs {
            let b = b & (BTN_L | BTN_R | BTN_U | BTN_D | BTN_J);
            world.step(&mut s, b);
            if s.over() {
                break;
            }
            let x0 = s.x.div_euclid(TILE);
            let x1 = (s.x + p.pw - 1).div_euclid(TILE);
            let y0 = s.y.div_euclid(TILE);
            let y1 = (s.y + p.ph - 1).div_euclid(TILE);
            for ty in y0..=y1 {
                for tx in x0..=x1 {
                    let t = lvl.tile(tx, ty);
                    let door_closed = t == Tile::Door && s.doors & (1 << lvl.cell_door[lvl.idx(tx, ty)]) == 0;
                    prop_assert!(t != Tile::Solid && !door_closed, "inside a wall at ({},{}) frame {}\n{}", tx, ty, s.t, text);
                }
            }
        }
    }

    #[test]
    fn same_inputs_same_run(text in level(), inputs in proptest::collection::vec(0u8..32, 1..300)) {
        let lvl = Level::parse(&text);
        prop_assume!(!lvl.has_errors());
        let a = replay(&lvl, &inputs);
        let b = replay(&lvl, &inputs);
        prop_assert_eq!(a.end, b.end);
    }
}
