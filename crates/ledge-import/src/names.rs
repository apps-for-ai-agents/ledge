use ledge_core::level::is_map_char;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Actor,
    Hazard,
    Terrain,
    Weak,
}

use Kind::*;

const WORDS: &[(&str, u8, Kind)] = &[
    ("player", b'@', Actor),
    ("hero", b'@', Actor),
    ("goal", b'G', Actor),
    ("exit", b'G', Actor),
    ("finish", b'G', Actor),
    ("flag", b'G', Actor),
    ("key", b'k', Actor),
    ("door", b'D', Actor),
    ("lock", b'D', Actor),
    ("locked", b'D', Actor),
    ("gate", b'D', Actor),
    ("coin", b'o', Actor),
    ("gem", b'o', Actor),
    ("collectible", b'o', Actor),
    ("collectable", b'o', Actor),
    ("pickup", b'o', Actor),
    ("item", b'o', Actor),
    ("diamond", b'o', Actor),
    ("star", b'o', Actor),
    ("enemy", b'E', Actor),
    ("mob", b'E', Actor),
    ("monster", b'E', Actor),
    ("slime", b'E', Actor),
    ("patrol", b'E', Actor),
    ("mover", b'M', Actor),
    ("elevator", b'M', Actor),
    ("spike", b'^', Hazard),
    ("hazard", b'^', Hazard),
    ("lava", b'^', Hazard),
    ("death", b'^', Hazard),
    ("kill", b'^', Hazard),
    ("ladder", b'H', Terrain),
    ("climb", b'H', Terrain),
    ("climbable", b'H', Terrain),
    ("platform", b'=', Terrain),
    ("jumpthrough", b'=', Terrain),
    ("jumpthru", b'=', Terrain),
    ("semisolid", b'=', Terrain),
    ("oneway", b'=', Terrain),
    ("wall", b'#', Terrain),
    ("ground", b'#', Terrain),
    ("solid", b'#', Terrain),
    ("block", b'#', Terrain),
    ("terrain", b'#', Terrain),
    ("collision", b'#', Terrain),
    ("collider", b'#', Terrain),
    ("start", b'@', Weak),
    ("spawn", b'@', Weak),
    ("end", b'G', Weak),
];

const COMPOUNDS: &[(&str, u8)] = &[
    ("exitdoor", b'G'),
    ("movingplatform", b'M'),
    ("oneway", b'='),
    ("jumpthrough", b'='),
    ("jumpthru", b'='),
    ("pickup", b'o'),
];

pub(crate) fn words(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        if !cur.is_empty() {
            let p = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            let split =
                (p.is_lowercase() && c.is_uppercase()) || (p.is_alphabetic() != c.is_alphabetic()) || (p.is_uppercase() && c.is_uppercase() && next_lower);
            if split {
                out.push(std::mem::take(&mut cur));
            }
        }
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn singular(w: &str) -> String {
    if w.len() > 4 && w.ends_with("ies") {
        format!("{}y", &w[..w.len() - 3])
    } else if w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") {
        w[..w.len() - 1].to_string()
    } else {
        w.to_string()
    }
}

pub(crate) fn guess(name: &str) -> Option<(u8, String)> {
    let ws = words(name);
    if ws.is_empty() {
        return None;
    }
    let joined: String = ws.concat();
    for (c, ch) in COMPOUNDS {
        if joined.contains(c) {
            return Some((*ch, (*c).to_string()));
        }
    }
    let mut actor: Option<(u8, &str)> = None;
    let mut hazard: Option<(u8, &str)> = None;
    let mut terrain: Option<(u8, &str)> = None;
    let mut weak: Option<(u8, &str)> = None;
    let (mut goal, mut door) = (false, false);
    for w in &ws {
        let sw = singular(w);
        let Some(&(word, ch, kind)) = WORDS.iter().find(|e| e.0 == w.as_str() || e.0 == sw.as_str()) else {
            continue;
        };
        match kind {
            Actor => {
                actor = Some((ch, word));
                goal |= ch == b'G';
                door |= ch == b'D';
            }
            Hazard => {
                hazard.get_or_insert((ch, word));
            }
            Terrain => terrain = Some((ch, word)),
            Weak => {
                weak.get_or_insert((ch, word));
            }
        }
    }
    if goal && door {
        return Some((b'G', "exit door".into()));
    }
    actor.or(hazard).or(terrain).or(weak).map(|(c, w)| (c, w.to_string()))
}

pub(crate) fn decorative(name: &str) -> Option<String> {
    words(name).into_iter().find(|w| {
        matches!(w.as_str(), "bg" | "fg" | "deco" | "decor")
            || ["background", "foreground", "parallax", "decor", "sky", "backdrop"]
                .iter()
                .any(|p| w.starts_with(p))
    })
}

pub(crate) enum Ov {
    Char(u8),
    Word(u8, String),
    Empty,
    Bad,
}

pub(crate) fn override_value(v: &str) -> Ov {
    let t = v.trim();
    if t.is_empty() {
        return if v.is_empty() { Ov::Bad } else { Ov::Empty };
    }
    if t.len() == 1 && is_map_char(t.as_bytes()[0]) {
        return if t == "." { Ov::Empty } else { Ov::Char(t.as_bytes()[0]) };
    }
    if matches!(t.to_ascii_lowercase().as_str(), "empty" | "none" | "ignore" | "skip" | "nothing") {
        return Ov::Empty;
    }
    match guess(t) {
        Some((c, w)) => Ov::Word(c, w),
        None => Ov::Bad,
    }
}

pub(crate) fn explicit(v: &str, src: &str) -> Result<(u8, String), String> {
    match override_value(v) {
        Ov::Char(c) => Ok((c, format!("{src} `ledge` = `{v}`"))),
        Ov::Word(c, w) => Ok((c, format!("{src} `ledge` = `{v}`, word `{w}`"))),
        Ov::Empty => Ok((b'.', format!("{src} `ledge` = `{v}`"))),
        Ov::Bad => Err(format!("{src} `ledge` = `{v}` is not a map character or a known word; ignored")),
    }
}

pub(crate) fn mode_value(v: &str) -> Option<&'static str> {
    match v.trim().to_ascii_lowercase().replace(['-', '_', ' '], "").as_str() {
        "platformer" | "platform" | "sideview" | "side" => Some("platformer"),
        "topdown" | "top" | "overhead" => Some("topdown"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: &str) -> Option<char> {
        guess(s).map(|r| r.0 as char)
    }

    #[test]
    fn splits_words() {
        assert_eq!(words("PlayerStart"), vec!["player", "start"]);
        assert_eq!(words("one_way-Platforms2"), vec!["one", "way", "platforms", "2"]);
        assert_eq!(words("HTTPServer"), vec!["http", "server"]);
    }

    #[test]
    fn heuristics() {
        assert_eq!(g("Walls"), Some('#'));
        assert_eq!(g("Collisions"), Some('#'));
        assert_eq!(g("OneWayPlatforms"), Some('='));
        assert_eq!(g("Platforms"), Some('='));
        assert_eq!(g("MovingPlatform"), Some('M'));
        assert_eq!(g("Spikes"), Some('^'));
        assert_eq!(g("PlayerStart"), Some('@'));
        assert_eq!(g("Spawn"), Some('@'));
        assert_eq!(g("EnemySpawn"), Some('E'));
        assert_eq!(g("exit_door"), Some('G'));
        assert_eq!(g("ExitGate"), Some('G'));
        assert_eq!(g("KeyDoor"), Some('D'));
        assert_eq!(g("Keys"), Some('k'));
        assert_eq!(g("Monkey"), None);
        assert_eq!(g("Stars"), Some('o'));
        assert_eq!(g("Enemies"), Some('E'));
        assert_eq!(g("Friend"), None);
        assert_eq!(g("Background"), None);
        assert_eq!(g("EndWall"), Some('#'));
        assert_eq!(g("Ladders"), Some('H'));
        assert_eq!(g("dirt"), None);
    }

    #[test]
    fn decor() {
        assert!(decorative("Background").is_some());
        assert!(decorative("bg0").is_some());
        assert!(decorative("Decorations").is_some());
        assert!(decorative("parallax clouds").is_some());
        assert!(decorative("Ground").is_none());
        assert!(decorative("Skeleton").is_none());
    }
}
