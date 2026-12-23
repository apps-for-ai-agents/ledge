use std::collections::HashMap;

pub(crate) struct Script {
    pub name: String,
    pub text: String,
    pub consts: Vec<(String, String, usize)>,
}

fn strip_comment(l: &str) -> &str {
    let mut in_str: Option<char> = None;
    let mut prev = ' ';
    for (i, c) in l.char_indices() {
        match in_str {
            Some(q) => {
                if c == q && prev != '\\' {
                    in_str = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    in_str = Some(c);
                } else if c == '#' {
                    return &l[..i];
                }
            }
        }
        prev = c;
    }
    l
}

impl Script {
    pub fn parse(name: &str, text: &str) -> Script {
        let mut consts = Vec::new();
        for (ln, raw) in text.lines().enumerate() {
            let t = strip_comment(raw).trim();
            let body = if let Some(p) = t.find("const ") {
                if t[..p].trim().is_empty() || t[..p].trim().starts_with('@') {
                    Some(&t[p + 6..])
                } else {
                    None
                }
            } else if let Some(p) = t.find("var ") {
                let pre = t[..p].trim();
                if pre.is_empty() || pre.starts_with('@') || pre == "static" {
                    Some(&t[p + 4..])
                } else {
                    None
                }
            } else {
                None
            };
            let Some(body) = body else { continue };
            if raw.starts_with(' ') || raw.starts_with('\t') {
                continue;
            }
            let Some(eq) = body.find('=') else { continue };
            let lhs = body[..eq].trim_end_matches(':').trim();
            let name = lhs.split(':').next().unwrap_or("").trim();
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rhs = body[eq + 1..].trim();
            consts.push((name.to_string(), rhs.to_string(), ln));
        }
        Script { name: name.to_string(), text: text.to_string(), consts }
    }

    pub fn has_word(&self, words: &[&str]) -> bool {
        let low = self.text.to_ascii_lowercase();
        words.iter().any(|w| low.contains(w))
    }

    pub fn eval(&self, name: &str, env: &HashMap<String, f64>) -> Option<f64> {
        let (_, rhs, _) = self.consts.iter().find(|c| c.0 == name)?;
        let mut seen = vec![name.to_string()];
        eval_expr(rhs, self, env, &mut seen)
    }

    pub fn find(&self, names: &[&str], env: &HashMap<String, f64>) -> Option<(String, f64)> {
        for n in names {
            for (cn, _, _) in &self.consts {
                if cn.eq_ignore_ascii_case(n) {
                    if let Some(v) = self.eval(cn, env) {
                        return Some((cn.clone(), v));
                    }
                }
            }
        }
        None
    }

    pub fn line_of(&self, pat: &dyn Fn(&str) -> bool) -> Option<usize> {
        self.text.lines().position(|l| pat(strip_comment(l)))
    }

    pub fn class_name(&self) -> Option<String> {
        self.text.lines().find_map(|l| {
            let t = strip_comment(l).trim();
            t.strip_prefix("class_name ").map(|r| r.split_whitespace().next().unwrap_or("").to_string())
        })
    }
}

struct Lex<'a> {
    s: &'a [u8],
    i: usize,
}

fn eval_expr(src: &str, sc: &Script, env: &HashMap<String, f64>, seen: &mut Vec<String>) -> Option<f64> {
    let mut lx = Lex { s: src.as_bytes(), i: 0 };
    let v = sum(&mut lx, sc, env, seen)?;
    lx.ws();
    if lx.i < lx.s.len() {
        return None;
    }
    Some(v)
}

impl Lex<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b'\t') {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
}

fn sum(lx: &mut Lex, sc: &Script, env: &HashMap<String, f64>, seen: &mut Vec<String>) -> Option<f64> {
    let mut v = prod(lx, sc, env, seen)?;
    loop {
        match lx.peek() {
            Some(b'+') => {
                lx.i += 1;
                v += prod(lx, sc, env, seen)?;
            }
            Some(b'-') => {
                lx.i += 1;
                v -= prod(lx, sc, env, seen)?;
            }
            _ => return Some(v),
        }
    }
}

fn prod(lx: &mut Lex, sc: &Script, env: &HashMap<String, f64>, seen: &mut Vec<String>) -> Option<f64> {
    let mut v = unary(lx, sc, env, seen)?;
    loop {
        match lx.peek() {
            Some(b'*') => {
                lx.i += 1;
                v *= unary(lx, sc, env, seen)?;
            }
            Some(b'/') => {
                lx.i += 1;
                let d = unary(lx, sc, env, seen)?;
                if d == 0.0 {
                    return None;
                }
                v /= d;
            }
            _ => return Some(v),
        }
    }
}

fn unary(lx: &mut Lex, sc: &Script, env: &HashMap<String, f64>, seen: &mut Vec<String>) -> Option<f64> {
    match lx.peek()? {
        b'-' => {
            lx.i += 1;
            Some(-unary(lx, sc, env, seen)?)
        }
        b'+' => {
            lx.i += 1;
            unary(lx, sc, env, seen)
        }
        b'(' => {
            lx.i += 1;
            let v = sum(lx, sc, env, seen)?;
            if lx.peek()? != b')' {
                return None;
            }
            lx.i += 1;
            Some(v)
        }
        c if c.is_ascii_digit() || c == b'.' => {
            let st = lx.i;
            while lx.i < lx.s.len() && (lx.s[lx.i].is_ascii_alphanumeric() || lx.s[lx.i] == b'.' || lx.s[lx.i] == b'_') {
                lx.i += 1;
            }
            let t = std::str::from_utf8(&lx.s[st..lx.i]).ok()?.replace('_', "");
            t.parse::<f64>().ok()
        }
        c if c.is_ascii_alphabetic() || c == b'_' => {
            let st = lx.i;
            while lx.i < lx.s.len() && (lx.s[lx.i].is_ascii_alphanumeric() || lx.s[lx.i] == b'_' || lx.s[lx.i] == b'.') {
                lx.i += 1;
            }
            let id = std::str::from_utf8(&lx.s[st..lx.i]).ok()?.to_string();
            if lx.peek() == Some(b'(') {
                let depth_start = lx.i;
                let mut depth = 0;
                while lx.i < lx.s.len() {
                    match lx.s[lx.i] {
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                lx.i += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    lx.i += 1;
                }
                let inner = std::str::from_utf8(&lx.s[depth_start + 1..lx.i.saturating_sub(1)]).ok()?;
                if id.ends_with("get_setting") || id.ends_with("get_setting_with_override") {
                    let key = inner.trim().trim_matches('"').trim_matches('&').trim_matches('"');
                    return env.get(key).copied();
                }
                if matches!(id.as_str(), "float" | "int" | "absf" | "abs") {
                    let v = eval_expr(inner, sc, env, seen)?;
                    return Some(if id.starts_with("abs") { v.abs() } else if id == "int" { v.trunc() } else { v });
                }
                return None;
            }
            if let Some(v) = env.get(&id) {
                return Some(*v);
            }
            if seen.contains(&id) || seen.len() > 16 {
                return None;
            }
            let (_, rhs, _) = sc.consts.iter().find(|c| c.0 == id)?;
            seen.push(id.clone());
            let r = eval_expr(rhs, sc, env, seen);
            seen.pop();
            r
        }
        _ => None,
    }
}

pub(crate) fn rise_px(v: f64, g: f64, ticks: f64, first_full: bool) -> f64 {
    if v <= 0.0 || g <= 0.0 || ticks <= 0.0 {
        return 0.0;
    }
    let dt = 1.0 / ticks;
    let dv = g * dt;
    let mut vy = if first_full { v } else { v - dv };
    let mut y = 0.0;
    let mut n = 0;
    while vy > 0.0 && n < 100_000 {
        y += vy * dt;
        vy -= dv;
        n += 1;
    }
    y
}

pub(crate) fn velocity_for(rise: f64, g: f64, ticks: f64, first_full: bool) -> f64 {
    let mut v = 1.0;
    while rise_px(v, g, ticks, first_full) < rise && v < 100_000.0 {
        v += 1.0;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_and_demo() {
        assert!((rise_px(400.0, 980.0, 60.0, true) - 85.0).abs() < 0.1);
        assert!((rise_px(725.0, 2100.0, 120.0, false) - 122.15).abs() < 0.1);
        let s = Script::parse("player.gd", "extends CharacterBody2D\n\nconst WALK_SPEED = 300.0\nconst ACCELERATION_SPEED = WALK_SPEED * 6.0\nconst JUMP_VELOCITY = -725.0 # up\n@export var gravity_scale: float = 1.0\nvar gravity = ProjectSettings.get_setting(\"physics/2d/default_gravity\")\n\nfunc f():\n\tvar speed = 3\n");
        let mut env = HashMap::new();
        env.insert("physics/2d/default_gravity".to_string(), 980.0);
        assert_eq!(s.find(&["SPEED", "WALK_SPEED"], &env), Some(("WALK_SPEED".into(), 300.0)));
        assert_eq!(s.eval("ACCELERATION_SPEED", &env), Some(1800.0));
        assert_eq!(s.eval("JUMP_VELOCITY", &env), Some(-725.0));
        assert_eq!(s.eval("gravity", &env), Some(980.0));
        assert_eq!(s.eval("gravity_scale", &env), Some(1.0));
        assert!(s.consts.iter().all(|c| c.0 != "speed"));
    }
}
