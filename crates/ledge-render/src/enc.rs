use crate::pal::CLEAR;
use crate::{Frame, PALETTE};

#[cfg(any(feature = "png", test))]
pub(crate) fn crc32(d: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

#[cfg(feature = "png")]
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let c = crc32(&out[start..]);
    out.extend_from_slice(&c.to_be_bytes());
}

#[cfg(feature = "png")]
pub fn encode_png(f: &Frame) -> Vec<u8> {
    let (w, h) = (f.w.max(1), f.h.max(1));
    let mut raw = Vec::with_capacity((w + 1) * h);
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            raw.push(if x < f.w && y < f.h { f.px[y * f.w + x] } else { 0 });
        }
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"PLTE", PALETTE.as_flattened());
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9));
    chunk(&mut out, b"IEND", &[]);
    out
}

const MIN_BITS: u32 = 6;

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, code: u16, size: u32) {
        self.acc |= (code as u32) << self.n;
        self.n += size;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
}

fn lzw(o: &mut Vec<u8>, px: &[u8]) {
    let clear = 1u16 << MIN_BITS;
    let eoi = clear + 1;
    let mut dict = vec![0u16; 4096 << MIN_BITS];
    let mut b = Bits {
        out: Vec::with_capacity(px.len() / 2 + 16),
        acc: 0,
        n: 0,
    };
    let mut size = MIN_BITS + 1;
    let mut next = eoi + 1;
    b.put(clear, size);
    if let Some((&first, rest)) = px.split_first() {
        let mut cur = (first & 63) as u16;
        for &p in rest {
            let k = (p & 63) as u16;
            let slot = ((cur as usize) << MIN_BITS) | k as usize;
            if dict[slot] != 0 {
                cur = dict[slot];
                continue;
            }
            b.put(cur, size);
            if next < 4096 {
                dict[slot] = next;
                if next == 1 << size {
                    size += 1;
                }
                next += 1;
            } else {
                b.put(clear, size);
                dict.fill(0);
                size = MIN_BITS + 1;
                next = eoi + 1;
            }
            cur = k;
        }
        b.put(cur, size);
        if next == 1 << size && size < 12 {
            size += 1;
        }
    }
    b.put(eoi, size);
    if b.n > 0 {
        b.out.push(b.acc as u8);
    }
    o.push(MIN_BITS as u8);
    for c in b.out.chunks(255) {
        o.push(c.len() as u8);
        o.extend_from_slice(c);
    }
    o.push(0);
}

fn le16(o: &mut Vec<u8>, v: usize) {
    o.extend_from_slice(&(v.min(65535) as u16).to_le_bytes());
}

fn changed(a: &Frame, b: &Frame) -> (usize, usize, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..b.h {
        let (ra, rb) = (&a.px[y * a.w..(y + 1) * a.w], &b.px[y * b.w..(y + 1) * b.w]);
        if ra == rb {
            continue;
        }
        let l = ra.iter().zip(rb).position(|(p, q)| p != q).unwrap_or(0);
        let r = b.w - ra.iter().rev().zip(rb.iter().rev()).position(|(p, q)| p != q).unwrap_or(0);
        x0 = x0.min(l);
        x1 = x1.max(r);
        y0 = y0.min(y);
        y1 = y + 1;
    }
    if x0 == usize::MAX {
        (0, 0, 1, 1)
    } else {
        (x0, y0, x1, y1)
    }
}

pub fn encode_gif(frames: &[Frame], delay_cs: u16) -> Vec<u8> {
    let (sw, sh) = frames.first().map_or((1, 1), |f| (f.w.clamp(1, 65535), f.h.clamp(1, 65535)));
    let mut o = b"GIF89a".to_vec();
    le16(&mut o, sw);
    le16(&mut o, sh);
    o.extend_from_slice(&[0xF5, 0, 0]);
    o.extend_from_slice(PALETTE.as_flattened());
    o.extend_from_slice(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
    let mut prev: Option<&Frame> = None;
    for f in frames {
        let (x0, y0, x1, y1) = match prev {
            Some(p) if p.w == f.w && p.h == f.h && f.w > 0 && f.h > 0 => changed(p, f),
            _ => (0, 0, f.w, f.h),
        };
        let (x1, y1) = (x1.clamp(1, sw), y1.clamp(1, sh));
        let (x0, y0) = (x0.min(x1 - 1), y0.min(y1 - 1));
        let delta = prev.filter(|p| p.w == f.w && p.h == f.h);
        o.extend_from_slice(&[0x21, 0xF9, 4, if delta.is_some() { 5 } else { 4 }]);
        o.extend_from_slice(&delay_cs.to_le_bytes());
        o.extend_from_slice(&[CLEAR, 0, 0x2C]);
        for v in [x0, y0, x1 - x0, y1 - y0] {
            le16(&mut o, v);
        }
        o.push(0);
        let mut px = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            for x in x0..x1 {
                let p = if x < f.w && y < f.h { f.px[y * f.w + x] } else { 0 };
                let same = delta.is_some_and(|d| x < d.w && y < d.h && d.px[y * d.w + x] == p);
                px.push(if same { CLEAR } else { p });
            }
        }
        lzw(&mut o, &px);
        prev = Some(f);
    }
    o.push(0x3B);
    o
}
