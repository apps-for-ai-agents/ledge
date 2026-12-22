use crate::physics::{BTN_D, BTN_J, BTN_L, BTN_R, BTN_U};

pub fn buttons_name(b: u8) -> String {
    let mut s = String::new();
    if b & BTN_L != 0 {
        s.push('L');
    }
    if b & BTN_R != 0 {
        s.push('R');
    }
    if b & BTN_U != 0 {
        s.push('U');
    }
    if b & BTN_D != 0 {
        s.push('D');
    }
    if b & BTN_J != 0 {
        s.push('J');
    }
    if s.is_empty() {
        s.push('.');
    }
    s
}

pub fn encode(inputs: &[u8]) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < inputs.len() {
        let b = inputs[i];
        let mut j = i;
        while j < inputs.len() && inputs[j] == b {
            j += 1;
        }
        out.push(format!("{}{}", buttons_name(b), j - i));
        i = j;
    }
    out.join(" ")
}

pub fn decode(text: &str) -> Result<Vec<u8>, String> {
    let mut v = Vec::new();
    for (n, tok) in text.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).enumerate() {
        let tok = tok.trim_matches('"');
        let split = tok.find(|c: char| c.is_ascii_digit()).unwrap_or(tok.len());
        let (btn, cnt) = tok.split_at(split);
        let btn = btn.trim_end_matches(['*', 'x', ':']);
        let mut b = 0u8;
        for c in btn.chars() {
            b |= match c.to_ascii_uppercase() {
                'L' => BTN_L,
                'R' => BTN_R,
                'U' => BTN_U,
                'D' => BTN_D,
                'J' => BTN_J,
                '.' | '-' | '_' => 0,
                _ => return Err(format!("token {} `{tok}`: unknown button `{c}`; use L R U D J or `.`", n + 1)),
            };
        }
        let count = if cnt.is_empty() {
            1
        } else {
            cnt.parse::<usize>().map_err(|_| format!("token {} `{tok}`: bad frame count", n + 1))?
        };
        if count > 1_000_000 || v.len() + count > 10_000_000 {
            return Err("input sequence too long".into());
        }
        v.extend(std::iter::repeat(b).take(count));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let v = vec![0, 0, BTN_R, BTN_R | BTN_J, BTN_R | BTN_J, 0];
        let s = encode(&v);
        assert_eq!(s, ".2 R1 RJ2 .1");
        assert_eq!(decode(&s).unwrap(), v);
        assert_eq!(decode("R*3 JR2").unwrap(), vec![BTN_R, BTN_R, BTN_R, BTN_R | BTN_J, BTN_R | BTN_J]);
    }
}
