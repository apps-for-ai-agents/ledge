use miniz_oxide::inflate::{decompress_to_vec_with_limit, decompress_to_vec_zlib_with_limit};

pub(crate) fn mask(v: u64) -> u32 {
    (v as u32) & 0x0FFF_FFFF
}

pub(crate) fn base64(s: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err(format!("`{}` is not a base64 character", c as char)),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

pub(crate) fn gunzip(d: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    if d.len() < 18 || d[0] != 0x1f || d[1] != 0x8b || d[2] != 8 {
        return Err("gzip data has no gzip header".into());
    }
    let flg = d[3];
    let mut p = 10usize;
    if flg & 4 != 0 {
        let xlen = *d.get(p).ok_or("gzip header is cut short")? as usize | (*d.get(p + 1).ok_or("gzip header is cut short")? as usize) << 8;
        p += 2 + xlen;
    }
    for bit in [8u8, 16] {
        if flg & bit != 0 {
            while *d.get(p).ok_or("gzip header is cut short")? != 0 {
                p += 1;
            }
            p += 1;
        }
    }
    if flg & 2 != 0 {
        p += 2;
    }
    if p + 8 > d.len() {
        return Err("gzip data is cut short".into());
    }
    decompress_to_vec_with_limit(&d[p..d.len() - 8], limit).map_err(|e| format!("gzip data: {e}"))
}

pub(crate) fn csv_gids(s: &str) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for part in s.split(',') {
        let t = part.trim();
        if t.is_empty() {
            continue;
        }
        let v: u64 = t.parse().map_err(|_| format!("`{t}` is not a tile number in the CSV data"))?;
        out.push(mask(v));
    }
    Ok(out)
}

pub(crate) fn bytes_gids(s: &str, compression: &str, n: usize) -> Result<Vec<u32>, String> {
    let raw = base64(s)?;
    let limit = n.saturating_mul(4).max(4);
    let bytes = match compression {
        "" => raw,
        "zlib" => decompress_to_vec_zlib_with_limit(&raw, limit).map_err(|e| format!("zlib data: {e}"))?,
        "gzip" => gunzip(&raw, limit)?,
        "zstd" => {
            return Err(
                "zstd-compressed tile data is not supported; in Tiled set the layer format to CSV, Base64 (uncompressed), zlib or gzip and save again".into(),
            )
        }
        other => return Err(format!("unknown tile data compression `{other}`")),
    };
    if bytes.len() % 4 != 0 {
        return Err(format!("decoded tile data is {} bytes, not a multiple of 4", bytes.len()));
    }
    let (words, _) = bytes.as_chunks::<4>();
    Ok(words.iter().map(|c| mask(u32::from_le_bytes(*c) as u64)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b64() {
        assert_eq!(base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64("aGVs\n bG8").unwrap(), b"hello");
        assert_eq!(base64("").unwrap(), b"");
        assert!(base64("a$b").is_err());
    }

    #[test]
    fn flags_masked() {
        assert_eq!(mask(2147483655), 7);
        assert_eq!(csv_gids("1, 2,\n3,").unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn gzip_roundtrip() {
        let data: Vec<u8> = [5u32, 0, 0x8000_0003].iter().flat_map(|v| v.to_le_bytes()).collect();
        let deflated = miniz_oxide::deflate::compress_to_vec(&data, 6);
        let mut gz = vec![0x1f, 0x8b, 8, 8, 0, 0, 0, 0, 0, 3];
        gz.extend_from_slice(b"name\0");
        gz.extend_from_slice(&deflated);
        gz.extend_from_slice(&[0; 8]);
        assert_eq!(gunzip(&gz, 64).unwrap(), data);
    }
}
