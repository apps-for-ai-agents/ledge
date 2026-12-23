use crate::pal::{ink, DARK};

pub struct Cv<'a> {
    pub px: &'a mut [u8],
    pub w: i32,
    pub h: i32,
    pub ox: i32,
    pub oy: i32,
}

impl Cv<'_> {
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: u8) {
        let (x, y) = (x - self.ox, y - self.oy);
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        let (x, y) = (x - self.ox, y - self.oy);
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            Some(self.px[(y * self.w + x) as usize])
        } else {
            None
        }
    }

    pub fn dark(&mut self, x: i32, y: i32) {
        if let Some(c) = self.get(x, y) {
            self.put(x, y, DARK[(c & 63) as usize]);
        }
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        let x0 = (x - self.ox).max(0);
        let y0 = (y - self.oy).max(0);
        let x1 = (x + w - self.ox).min(self.w);
        let y1 = (y + h - self.oy).min(self.h);
        if x0 >= x1 {
            return;
        }
        for yy in y0..y1 {
            let row = (yy * self.w) as usize;
            self.px[row + x0 as usize..row + x1 as usize].fill(c);
        }
    }

    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        self.fill(x, y, w, 1, c);
        self.fill(x, y + h - 1, w, 1, c);
        self.fill(x, y, 1, h, c);
        self.fill(x + w - 1, y, 1, h, c);
    }

    pub fn visible(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        x + w > self.ox && y + h > self.oy && x < self.ox + self.w && y < self.oy + self.h
    }

    pub fn map(&mut self, x: i32, y: i32, rows: &[&str], flip: bool) {
        self.map_with(x, y, rows, flip, &|c| c);
    }

    pub fn map_with(&mut self, x: i32, y: i32, rows: &[&str], flip: bool, re: &dyn Fn(u8) -> u8) {
        let w = rows.first().map_or(0, |r| r.len()) as i32;
        if !self.visible(x, y, w, rows.len() as i32) {
            return;
        }
        for (r, row) in rows.iter().enumerate() {
            for (c, ch) in row.bytes().enumerate() {
                if let Some(p) = ink(ch) {
                    let dx = if flip { w - 1 - c as i32 } else { c as i32 };
                    self.put(x + dx, y + r as i32, re(p));
                }
            }
        }
    }

    pub fn disc(&mut self, cx: i32, cy: i32, r: i32, c: u8) {
        for dy in -r..=r {
            let span = isqrt(r * r - dy * dy + r);
            self.fill(cx - span, cy + dy, 2 * span + 1, 1, c);
        }
    }
}

pub fn isqrt(v: i32) -> i32 {
    if v <= 0 {
        return 0;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

#[inline]
pub fn hash(a: i32, b: i32, s: u32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

pub const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

#[inline]
pub fn bayer(x: i32, y: i32) -> i32 {
    BAYER[(y & 3) as usize][(x & 3) as usize] as i32
}
