pub(crate) struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<El>,
    pub text: String,
}

impl El {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str())
    }

    pub fn child(&self, k: &str) -> Option<&El> {
        self.kids.iter().find(|e| e.name == k)
    }

    pub fn all<'a>(&'a self, k: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.kids.iter().filter(move |e| e.name == k)
    }
}

const MAX_DEPTH: usize = 256;

fn line_of(src: &str, i: usize) -> usize {
    src.as_bytes()[..i.min(src.len())].iter().filter(|b| **b == b'\n').count() + 1
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let tail = &rest[p..];
        let rep = tail.find(';').filter(|e| *e <= 12).and_then(|e| {
            let ent = &tail[1..e];
            let c = match ent {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let num = ent.strip_prefix('#')?;
                    let v = match num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                        Some(h) => u32::from_str_radix(h, 16).ok()?,
                        None => num.parse().ok()?,
                    };
                    char::from_u32(v)?
                }
            };
            Some((c, e))
        });
        match rep {
            Some((c, e)) => {
                out.push(c);
                rest = &tail[e + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn close(el: El, stack: &mut [El], root: &mut Option<El>) -> Result<(), String> {
    match stack.last_mut() {
        Some(p) => {
            p.kids.push(el);
            Ok(())
        }
        None if root.is_some() => Err("more than one root element".into()),
        None => {
            *root = Some(el);
            Ok(())
        }
    }
}

fn start_tag(s: &str) -> Result<(El, bool, usize), String> {
    let b = s.as_bytes();
    let name_end = 1 + s[1..].find(|c: char| c.is_whitespace() || c == '/' || c == '>').ok_or("unclosed tag")?;
    let name = &s[1..name_end];
    if name.is_empty() {
        return Err("empty tag name".into());
    }
    let mut j = name_end;
    let mut attrs = Vec::new();
    let skip_ws = |j: &mut usize| {
        while *j < b.len() && b[*j].is_ascii_whitespace() {
            *j += 1;
        }
    };
    loop {
        skip_ws(&mut j);
        let Some(&c) = b.get(j) else {
            return Err(format!("unclosed tag `<{name}`"));
        };
        let make = |attrs| El {
            name: name.to_string(),
            attrs,
            kids: Vec::new(),
            text: String::new(),
        };
        if c == b'>' {
            return Ok((make(attrs), false, j + 1));
        }
        if c == b'/' {
            if b.get(j + 1) == Some(&b'>') {
                return Ok((make(attrs), true, j + 2));
            }
            return Err(format!("stray `/` in tag `<{name}`"));
        }
        let k_end = j + s[j..]
            .find(|c: char| c == '=' || c.is_whitespace() || c == '>' || c == '/')
            .ok_or("unclosed tag")?;
        let key = &s[j..k_end];
        if key.is_empty() {
            return Err(format!("bad attribute in tag `<{name}`"));
        }
        j = k_end;
        skip_ws(&mut j);
        if b.get(j) != Some(&b'=') {
            return Err(format!("attribute `{key}` has no value"));
        }
        j += 1;
        skip_ws(&mut j);
        let q = *b.get(j).ok_or("unclosed tag")?;
        if q != b'"' && q != b'\'' {
            return Err(format!("attribute `{key}` value is not quoted"));
        }
        let v_end = j + 1 + s[j + 1..].find(q as char).ok_or("unclosed attribute value")?;
        attrs.push((key.to_string(), unescape(&s[j + 1..v_end])));
        j = v_end + 1;
    }
}

pub(crate) fn parse(src: &str) -> Result<El, String> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let b = src.as_bytes();
    let err = |i: usize, m: &str| format!("XML line {}: {m}", line_of(src, i));
    let mut i = 0;
    let mut stack: Vec<El> = Vec::new();
    let mut root: Option<El> = None;
    while i < b.len() {
        if b[i] != b'<' {
            let end = src[i..].find('<').map_or(b.len(), |p| i + p);
            let raw = &src[i..end];
            match stack.last_mut() {
                Some(top) => top.text.push_str(&unescape(raw)),
                None if raw.trim().is_empty() => {}
                None => return Err(err(i, "text outside the root element")),
            }
            i = end;
            continue;
        }
        let rest = &src[i..];
        if let Some(r) = rest.strip_prefix("<!--") {
            let e = r.find("-->").ok_or_else(|| err(i, "unclosed comment"))?;
            i += 4 + e + 3;
        } else if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let e = r.find("]]>").ok_or_else(|| err(i, "unclosed CDATA"))?;
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&r[..e]);
            }
            i += 9 + e + 3;
        } else if rest.starts_with("<?") {
            let e = rest.find("?>").ok_or_else(|| err(i, "unclosed `<?`"))?;
            i += e + 2;
        } else if rest.starts_with("<!") {
            let rb = rest.as_bytes();
            let mut depth = 0i32;
            let mut j = 2;
            loop {
                match rb.get(j) {
                    None => return Err(err(i, "unclosed `<!`")),
                    Some(b'[') => depth += 1,
                    Some(b']') => depth -= 1,
                    Some(b'>') if depth <= 0 => break,
                    _ => {}
                }
                j += 1;
            }
            i += j + 1;
        } else if let Some(r) = rest.strip_prefix("</") {
            let e = r.find('>').ok_or_else(|| err(i, "unclosed end tag"))?;
            let name = r[..e].trim();
            let el = stack.pop().ok_or_else(|| err(i, &format!("`</{name}>` closes nothing")))?;
            if el.name != name {
                return Err(err(i, &format!("`</{name}>` does not match `<{}>`", el.name)));
            }
            close(el, &mut stack, &mut root).map_err(|m| err(i, &m))?;
            i += 2 + e + 1;
        } else {
            let (el, self_closing, len) = start_tag(rest).map_err(|m| err(i, &m))?;
            if self_closing {
                close(el, &mut stack, &mut root).map_err(|m| err(i, &m))?;
            } else {
                if stack.len() >= MAX_DEPTH {
                    return Err(err(i, "elements are nested too deeply"));
                }
                if stack.is_empty() && root.is_some() {
                    return Err(err(i, "more than one root element"));
                }
                stack.push(el);
            }
            i += len;
        }
    }
    if let Some(top) = stack.last() {
        return Err(format!("XML: `<{}>` is never closed", top.name));
    }
    root.ok_or_else(|| "XML: no root element".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tmx_like() {
        let x = "\u{feff}<?xml version=\"1.0\"?>\n<!DOCTYPE map SYSTEM \"x.dtd\" [ <!ENTITY a \"b\"> ]>\n<!-- c > d -->\n<map w='3' name=\"a &amp; b &#x41;&#66;\">\n <data encoding=\"csv\">1,2,\n3</data>\n <tile/><x><![CDATA[<raw>]]></x>\n</map>\n";
        let m = parse(x).unwrap();
        assert_eq!(m.name, "map");
        assert_eq!(m.attr("w"), Some("3"));
        assert_eq!(m.attr("name"), Some("a & b AB"));
        assert_eq!(m.child("data").unwrap().text, "1,2,\n3");
        assert_eq!(m.kids.len(), 3);
        assert_eq!(m.child("x").unwrap().text, "<raw>");
    }

    #[test]
    fn rejects_broken() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("<a x=1/>").is_err());
        assert!(parse("<a/><b/>").is_err());
        assert!(parse("").is_err());
    }
}
