#[derive(Clone, Debug, PartialEq)]
pub(crate) enum V {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Name(String),
    Path(String),
    Ident(String),
    Ctor(String, Vec<V>),
    Arr(Vec<V>),
    Dict(Vec<(V, V)>),
}

impl V {
    pub fn num(&self) -> Option<f64> {
        match self {
            V::Int(i) => Some(*i as f64),
            V::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            V::Int(i) => Some(*i),
            V::Float(f) if f.fract() == 0.0 => Some(*f as i64),
            _ => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            V::Str(s) | V::Name(s) | V::Path(s) => Some(s),
            V::Ctor(n, a) if n == "NodePath" || n == "StringName" => a.first().and_then(|v| v.str()),
            _ => None,
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            V::Bool(b) => *b,
            V::Int(i) => *i != 0,
            V::Float(f) => *f != 0.0,
            V::Str(s) | V::Name(s) => !s.trim().is_empty() && !matches!(s.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no"),
            _ => false,
        }
    }

    pub fn args(&self, name: &str) -> Option<&[V]> {
        match self {
            V::Ctor(n, a) if n == name => Some(a),
            _ => None,
        }
    }

    pub fn vec2(&self) -> Option<(f64, f64)> {
        match self {
            V::Ctor(n, a) if (n == "Vector2" || n == "Vector2i") && a.len() == 2 => Some((a[0].num()?, a[1].num()?)),
            _ => None,
        }
    }

    pub fn floats(&self) -> Vec<f64> {
        match self {
            V::Ctor(_, a) | V::Arr(a) => a.iter().filter_map(|v| v.num()).collect(),
            _ => Vec::new(),
        }
    }

    pub fn points(&self) -> Vec<(f64, f64)> {
        match self {
            V::Ctor(_, a) if a.iter().all(|v| v.num().is_some()) => {
                let f: Vec<f64> = a.iter().filter_map(|v| v.num()).collect();
                f.chunks_exact(2).map(|c| (c[0], c[1])).collect()
            }
            V::Ctor(_, a) | V::Arr(a) => a.iter().filter_map(|v| v.vec2()).collect(),
            _ => Vec::new(),
        }
    }

    pub fn res(&self) -> Option<(bool, &str)> {
        match self {
            V::Ctor(n, a) if n == "ExtResource" => a.first().and_then(|v| v.str()).map(|s| (true, s)),
            V::Ctor(n, a) if n == "SubResource" => a.first().and_then(|v| v.str()).map(|s| (false, s)),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        match self {
            V::Dict(d) => d.iter().find(|(k, _)| k.str() == Some(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn items(&self) -> &[V] {
        match self {
            V::Arr(a) | V::Ctor(_, a) => a,
            _ => &[],
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Prop {
    pub key: String,
    pub val: V,
    pub span: (usize, usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Section {
    pub tag: String,
    pub attrs: Vec<(String, V)>,
    pub props: Vec<Prop>,
    pub start: usize,
    pub head_end: usize,
    pub end: usize,
}

impl Section {
    pub fn attr(&self, k: &str) -> Option<&V> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| &a.1)
    }

    pub fn attr_str(&self, k: &str) -> Option<&str> {
        self.attr(k).and_then(|v| v.str())
    }

    pub fn prop(&self, k: &str) -> Option<&V> {
        self.props.iter().rev().find(|p| p.key == k).map(|p| &p.val)
    }

    pub fn prop_full(&self, k: &str) -> Option<&Prop> {
        self.props.iter().rev().find(|p| p.key == k)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Doc {
    pub pre: Vec<Prop>,
    pub sections: Vec<Section>,
}

impl Doc {
    pub fn find(&self, tag: &str) -> impl Iterator<Item = &Section> {
        let tag = tag.to_string();
        self.sections.iter().filter(move |s| s.tag == tag)
    }

    pub fn ext(&self, id: &str) -> Option<&Section> {
        self.find("ext_resource").find(|s| s.attr_str("id") == Some(id))
    }

    pub fn resource(&self) -> Option<&Section> {
        self.find("resource").next()
    }

    pub fn head(&self) -> Option<&Section> {
        self.sections.first().filter(|s| s.tag == "gd_scene" || s.tag == "gd_resource")
    }

    pub fn setting(&self, section: &str, key: &str) -> Option<&V> {
        self.sections.iter().filter(|s| s.tag == section).flat_map(|s| s.props.iter()).rev().find(|p| p.key == key).map(|p| &p.val)
    }
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
    line: usize,
}

fn ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

impl<'a> P<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.i += 1;
        if c == b'\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\t' || c == b'\r' || c == b'\n' {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn inline_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\t' || c == b'\r' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn err<T>(&self, m: &str) -> Result<T, String> {
        Err(format!("line {}: {m}", self.line))
    }

    fn string(&mut self) -> Result<String, String> {
        self.bump();
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(c) = self.bump() else { return self.err("a string is not closed") };
            match c {
                b'"' => break,
                b'\\' => {
                    let Some(e) = self.bump() else { return self.err("a string is not closed") };
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'u' | b'U' => {
                            let n = if e == b'u' { 4 } else { 6 };
                            let mut v = 0u32;
                            for _ in 0..n {
                                let Some(h) = self.peek().and_then(|h| (h as char).to_digit(16)) else { break };
                                self.i += 1;
                                v = v * 16 + h;
                            }
                            let ch = char::from_u32(v).unwrap_or('?');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        other => out.push(other),
                    }
                }
                other => out.push(other),
            }
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn number(&mut self) -> Result<V, String> {
        let st = self.i;
        if matches!(self.peek(), Some(b'-' | b'+')) {
            self.i += 1;
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == b'.' || ((c == b'-' || c == b'+') && matches!(self.s.get(self.i - 1), Some(b'e' | b'E'))) {
                self.i += 1;
            } else {
                break;
            }
        }
        let t = std::str::from_utf8(&self.s[st..self.i]).unwrap_or("");
        let low = t.to_ascii_lowercase();
        if low == "-inf" || low == "inf_neg" {
            return Ok(V::Float(f64::NEG_INFINITY));
        }
        if !low.contains(['.', 'e', 'n', 'i']) {
            if let Ok(i) = t.parse::<i64>() {
                return Ok(V::Int(i));
            }
        }
        match t.parse::<f64>() {
            Ok(f) => Ok(V::Float(f)),
            Err(_) => self.err(&format!("`{t}` is not a number")),
        }
    }

    fn list(&mut self, close: u8) -> Result<Vec<V>, String> {
        let mut out = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                None => return self.err("a list is not closed"),
                Some(c) if c == close => {
                    self.bump();
                    return Ok(out);
                }
                Some(b',') => {
                    self.bump();
                }
                _ => {
                    let v = self.value()?;
                    self.ws();
                    if self.peek() == Some(b':') {
                        self.bump();
                        self.ws();
                        let w = self.value()?;
                        out.push(V::Dict(vec![(v, w)]));
                    } else {
                        out.push(v);
                    }
                }
            }
        }
    }

    fn value(&mut self) -> Result<V, String> {
        self.ws();
        let Some(c) = self.peek() else { return self.err("a value is missing") };
        match c {
            b'"' => Ok(V::Str(self.string()?)),
            b'&' if self.s.get(self.i + 1) == Some(&b'"') => {
                self.i += 1;
                Ok(V::Name(self.string()?))
            }
            b'^' if self.s.get(self.i + 1) == Some(&b'"') => {
                self.i += 1;
                Ok(V::Path(self.string()?))
            }
            b'[' => {
                self.bump();
                Ok(V::Arr(self.list(b']')?))
            }
            b'{' => {
                self.bump();
                let mut d = Vec::new();
                loop {
                    self.ws();
                    match self.peek() {
                        None => return self.err("a dictionary is not closed"),
                        Some(b'}') => {
                            self.bump();
                            break;
                        }
                        Some(b',') => {
                            self.bump();
                        }
                        _ => {
                            let k = self.value()?;
                            self.ws();
                            if self.peek() != Some(b':') {
                                return self.err("expected `:` in a dictionary");
                            }
                            self.bump();
                            let v = self.value()?;
                            d.push((k, v));
                        }
                    }
                }
                Ok(V::Dict(d))
            }
            b'-' | b'+' | b'.' | b'0'..=b'9' => self.number(),
            c if ident_char(c) => {
                let st = self.i;
                while self.peek().is_some_and(ident_char) {
                    self.i += 1;
                }
                let id = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
                if self.peek() == Some(b'[') && id.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    let save = (self.i, self.line);
                    self.bump();
                    let _ = self.list(b']');
                    self.inline_ws();
                    if self.peek() != Some(b'(') {
                        self.i = save.0;
                        self.line = save.1;
                        return Ok(V::Ident(id));
                    }
                }
                self.inline_ws();
                if self.peek() == Some(b'(') {
                    self.bump();
                    let args = self.list(b')')?;
                    if args.len() == 1 && matches!(id.as_str(), "Array" | "Dictionary") {
                        return Ok(args.into_iter().next().unwrap_or(V::Nil));
                    }
                    return Ok(V::Ctor(id, args));
                }
                Ok(match id.as_str() {
                    "true" => V::Bool(true),
                    "false" => V::Bool(false),
                    "null" | "nil" => V::Nil,
                    "inf" => V::Float(f64::INFINITY),
                    "nan" => V::Float(f64::NAN),
                    "inf_neg" => V::Float(f64::NEG_INFINITY),
                    _ => V::Ident(id),
                })
            }
            other => self.err(&format!("unexpected `{}`", other as char)),
        }
    }

    fn header(&mut self) -> Result<(String, Vec<(String, V)>), String> {
        self.bump();
        self.inline_ws();
        let st = self.i;
        while self.peek().is_some_and(|c| ident_char(c) || c == b'.' || c == b'/' || c == b'-') {
            self.i += 1;
        }
        let tag = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
        let mut attrs = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                None => return self.err("a section header is not closed"),
                Some(b']') => {
                    self.bump();
                    break;
                }
                Some(c) if ident_char(c) => {
                    let st = self.i;
                    while self.peek().is_some_and(|c| ident_char(c) || c == b'/') {
                        self.i += 1;
                    }
                    let k = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
                    self.inline_ws();
                    if self.peek() != Some(b'=') {
                        return self.err(&format!("expected `=` after `{k}` in a section header"));
                    }
                    self.bump();
                    let v = self.value()?;
                    attrs.push((k, v));
                }
                Some(c) => return self.err(&format!("unexpected `{}` in a section header", c as char)),
            }
        }
        Ok((tag, attrs))
    }

    fn rest_of_line(&mut self) {
        while let Some(c) = self.peek() {
            if c == b'\n' {
                break;
            }
            self.i += 1;
        }
    }
}

pub(crate) fn parse(src: &str) -> Result<Doc, String> {
    let mut p = P { s: src.as_bytes(), i: 0, line: 1 };
    if src.starts_with('\u{feff}') {
        p.i = 3;
    }
    let mut doc = Doc::default();
    loop {
        p.ws();
        let Some(c) = p.peek() else { break };
        if c == b';' || c == b'#' {
            p.rest_of_line();
            continue;
        }
        if c == b'[' {
            if let Some(last) = doc.sections.last_mut() {
                last.end = p.i;
            }
            let start = p.i;
            let (tag, attrs) = p.header()?;
            doc.sections.push(Section { tag, attrs, props: Vec::new(), start, head_end: p.i, end: src.len() });
            continue;
        }
        let key = if c == b'"' {
            p.string()?
        } else {
            let st = p.i;
            while let Some(c) = p.peek() {
                if c == b'=' || c == b'\n' {
                    break;
                }
                p.i += 1;
            }
            String::from_utf8_lossy(&p.s[st..p.i]).trim().to_string()
        };
        p.inline_ws();
        if p.peek() != Some(b'=') {
            return p.err(&format!("expected `key = value`, got `{key}`"));
        }
        p.bump();
        p.inline_ws();
        let vstart = p.i;
        let val = p.value()?;
        let prop = Prop { key, val, span: (vstart, p.i) };
        match doc.sections.last_mut() {
            Some(s) => s.props.push(prop),
            None => doc.pre.push(prop),
        }
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        let d = parse("[gd_scene format=3 uid=\"uid://x\"]\n\n[node name=\"A\" type=\"Node2D\" parent=\".\" groups=[\"coins\"]]\nposition = Vector2(1.5, -2)\nk = { \"a\": [1, 2.5e+06, inf], &\"b\": PackedByteArray(\"AAA=\") }\n0:0/0/physics_layer_0/polygon_0/points = PackedVector2Array(-8, -8, 8, -8)\nlibraries/ = SubResource(\"1\")\nev = Object(InputEventKey,\"pressed\":false,\"keycode\":4194320)\nt = Array[Vector2i]([Vector2i(1, 2)])\n").unwrap();
        assert_eq!(d.sections.len(), 2);
        let n = &d.sections[1];
        assert_eq!(n.attr_str("name"), Some("A"));
        assert_eq!(n.attr("groups"), Some(&V::Arr(vec![V::Str("coins".into())])));
        assert_eq!(n.prop("position").unwrap().vec2(), Some((1.5, -2.0)));
        let k = n.prop("k").unwrap();
        assert_eq!(k.get("a").unwrap().floats()[1], 2_500_000.0);
        assert_eq!(n.prop("0:0/0/physics_layer_0/polygon_0/points").unwrap().points(), vec![(-8.0, -8.0), (8.0, -8.0)]);
        assert_eq!(n.prop("libraries/").unwrap().res(), Some((false, "1")));
        assert_eq!(n.prop("t").unwrap().items().len(), 1);
        let src = "[a]\nx = Vector2(3, 4)\n";
        let d = parse(src).unwrap();
        let p = &d.sections[0].props[0];
        assert_eq!(&src[p.span.0..p.span.1], "Vector2(3, 4)");
    }

    #[test]
    fn project_file() {
        let d = parse("; Engine configuration file.\nconfig_version=5\n\n[application]\n\nconfig/name=\"Sky\nClimb\"\n\n[physics]\n\n2d/default_gravity=2100\ncommon/physics_ticks_per_second=120\n").unwrap();
        assert_eq!(d.pre[0].key, "config_version");
        assert_eq!(d.setting("physics", "2d/default_gravity").and_then(|v| v.num()), Some(2100.0));
        assert_eq!(d.setting("application", "config/name").and_then(|v| v.str()), Some("Sky\nClimb"));
    }
}
