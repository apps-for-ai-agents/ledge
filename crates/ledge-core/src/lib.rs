pub mod check;
pub mod json;
pub mod level;
pub mod physics;
pub mod solve;
pub mod trace;

pub use check::{check, check_with, Diag, Report};
pub use solve::DEFAULT_MAX_STATES;
pub use level::{Level, Mode, Tile, TILE};
pub use physics::{State, World};

#[derive(Clone, Debug)]
pub struct Replay {
    pub won: bool,
    pub dead: bool,
    pub frames: usize,
    pub coins: u32,
    pub end: State,
    pub cause: &'static str,
}

pub fn replay(lvl: &Level, inputs: &[u8]) -> Replay {
    let world = World::new(lvl);
    let (end, frames) = world.run(inputs);
    let cause = if end.won() {
        "reached the goal"
    } else if end.event & physics::EV_DIE_SPIKE != 0 {
        "died on spikes"
    } else if end.event & physics::EV_DIE_ENEMY != 0 {
        "hit an enemy"
    } else if end.event & physics::EV_DIE_FALL != 0 {
        "fell out of the level"
    } else {
        "inputs ran out before the goal"
    };
    Replay {
        won: end.won(),
        dead: end.dead(),
        frames,
        coins: end.coins.count_ones(),
        end,
        cause,
    }
}

pub fn check_text(text: &str) -> Report {
    check(&Level::parse(text))
}
