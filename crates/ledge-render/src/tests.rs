use super::*;
use ledge_core::level::Level;

const LVL: &str = "name: T\nmap:\n#######\n#@.o.G#\n#######\n";

fn shot(ov: &Overlay) -> Frame {
    let lvl = Level::parse(LVL);
    let w = World::new(&lvl);
    draw(&lvl, &w.spawn(), &w.phys, ov)
}

fn noise(w: usize, h: usize, seed: u32) -> Frame {
    let mut s = seed;
    let px = (0..w * h)
        .map(|_| {
            s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
            ((s >> 16) % 32) as u8
        })
        .collect();
    Frame { w, h, px }
}

fn rd16(g: &[u8], i: usize) -> usize {
    u16::from_le_bytes([g[i], g[i + 1]]) as usize
}

fn unlzw(min: u8, d: &[u8]) -> Vec<u8> {
    let clear = 1usize << min;
    let eoi = clear + 1;
    let mut table: Vec<Vec<u8>> = (0..=eoi).map(|i| vec![i as u8]).collect();
    let mut size = min as u32 + 1;
    let mut out = Vec::new();
    let mut prev: Option<Vec<u8>> = None;
    let (mut acc, mut nb, mut pos) = (0u32, 0u32, 0usize);
    loop {
        while nb < size {
            acc |= (d[pos] as u32) << nb;
            pos += 1;
            nb += 8;
        }
        let code = (acc & ((1 << size) - 1)) as usize;
        acc >>= size;
        nb -= size;
        if code == clear {
            table.truncate(eoi + 1);
            size = min as u32 + 1;
            prev = None;
            continue;
        }
        if code == eoi {
            break;
        }
        let entry = if code < table.len() {
            table[code].clone()
        } else {
            let p = prev.clone().expect("code before table entry");
            let mut e = p.clone();
            e.push(p[0]);
            e
        };
        out.extend_from_slice(&entry);
        if let Some(mut p) = prev.take() {
            if table.len() < 4096 {
                p.push(entry[0]);
                table.push(p);
            }
        }
        if table.len() == 1 << size && size < 12 {
            size += 1;
        }
        prev = Some(entry);
    }
    out
}

struct Image {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    px: Vec<u8>,
}

fn parse_gif(g: &[u8]) -> (usize, usize, Vec<Image>, bool) {
    assert_eq!(&g[..6], b"GIF89a");
    assert_eq!(g[10], 0xF4);
    assert_eq!(&g[13..13 + 96], PALETTE.as_flattened());
    let mut i = 13 + 96;
    let mut imgs = Vec::new();
    let mut looped = false;
    loop {
        match g[i] {
            0x21 => {
                if g[i + 1] == 0xFF && &g[i + 3..i + 14] == b"NETSCAPE2.0" {
                    looped = rd16(g, i + 16) == 0;
                }
                i += 2;
                while g[i] != 0 {
                    i += g[i] as usize + 1;
                }
                i += 1;
            }
            0x2C => {
                let (x, y, w, h) = (rd16(g, i + 1), rd16(g, i + 3), rd16(g, i + 5), rd16(g, i + 7));
                assert_eq!(g[i + 9], 0);
                let min = g[i + 10];
                i += 11;
                let mut data = Vec::new();
                while g[i] != 0 {
                    let n = g[i] as usize;
                    data.extend_from_slice(&g[i + 1..i + 1 + n]);
                    i += n + 1;
                }
                i += 1;
                let px = unlzw(min, &data);
                assert_eq!(px.len(), w * h);
                imgs.push(Image { x, y, w, h, px });
            }
            0x3B => {
                assert_eq!(i, g.len() - 1);
                break;
            }
            b => panic!("unexpected block {b:#x} at {i}"),
        }
    }
    (rd16(g, 6), rd16(g, 8), imgs, looped)
}

#[test]
fn crc_known_value() {
    assert_eq!(enc::crc32(b"123456789"), 0xCBF4_3926);
}

#[cfg(feature = "png")]
#[test]
fn png_chunks_and_idat() {
    let f = shot(&Overlay::default());
    let png = encode_png(&f);
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let mut chunks = Vec::new();
    let mut i = 8;
    while i < png.len() {
        let n = u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        let kind = png[i + 4..i + 8].to_vec();
        let crc = u32::from_be_bytes(png[i + 8 + n..i + 12 + n].try_into().unwrap());
        assert_eq!(crc, enc::crc32(&png[i + 4..i + 8 + n]));
        chunks.push((kind, png[i + 8..i + 8 + n].to_vec()));
        i += 12 + n;
    }
    assert_eq!(i, png.len());
    assert_eq!(chunks[0].0, b"IHDR");
    let ih = &chunks[0].1;
    assert_eq!(ih.len(), 13);
    assert_eq!(u32::from_be_bytes(ih[0..4].try_into().unwrap()) as usize, f.w);
    assert_eq!(u32::from_be_bytes(ih[4..8].try_into().unwrap()) as usize, f.h);
    assert_eq!(&ih[8..], &[8, 3, 0, 0, 0]);
    assert_eq!(chunks[1].0, b"PLTE");
    assert_eq!(chunks[1].1.len(), 96);
    let last = chunks.last().unwrap();
    assert_eq!(last.0, b"IEND");
    assert!(last.1.is_empty());
    let idat: Vec<u8> = chunks.iter().filter(|c| c.0 == b"IDAT").flat_map(|c| c.1.clone()).collect();
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).unwrap();
    assert_eq!(raw.len(), (f.w + 1) * f.h);
    for y in 0..f.h {
        let row = &raw[y * (f.w + 1)..(y + 1) * (f.w + 1)];
        assert_eq!(row[0], 0);
        assert_eq!(&row[1..], &f.px[y * f.w..(y + 1) * f.w]);
    }
}

#[test]
fn gif_two_frames_two_descriptors() {
    let a = shot(&Overlay::default());
    let mut b = a.clone();
    for y in 5..9 {
        for x in 20..31 {
            b.px[y * b.w + x] = 16;
        }
    }
    let g = encode_gif(&[a.clone(), b.clone()], 7);
    assert_eq!(*g.last().unwrap(), 0x3B);
    let (w, h, imgs, looped) = parse_gif(&g);
    assert!(looped);
    assert_eq!((w, h), (a.w, a.h));
    assert_eq!(imgs.len(), 2);
    assert_eq!((imgs[0].x, imgs[0].y, imgs[0].w, imgs[0].h), (0, 0, a.w, a.h));
    assert_eq!(imgs[0].px, a.px);
    assert_eq!((imgs[1].x, imgs[1].y, imgs[1].w, imgs[1].h), (20, 5, 11, 4));
    assert!(imgs[1].px.iter().all(|&p| p == 16));
}

#[test]
fn gif_lzw_roundtrip_with_table_resets() {
    let frames = [noise(150, 120, 1), noise(150, 120, 2), noise(150, 120, 2), noise(1, 1, 3)];
    let g = encode_gif(&frames, 4);
    let (w, h, imgs, _) = parse_gif(&g);
    assert_eq!((w, h), (150, 120));
    assert_eq!(imgs.len(), 4);
    assert_eq!(imgs[0].px, frames[0].px);
    assert_eq!(imgs[1].px, frames[1].px);
    assert_eq!((imgs[2].w, imgs[2].h), (1, 1));
    let mut flat = Frame {
        w: 64,
        h: 64,
        px: vec![7; 64 * 64],
    };
    flat.px[100] = 3;
    let (_, _, one, _) = parse_gif(&encode_gif(&[flat.clone()], 1));
    assert_eq!(one[0].px, flat.px);
}

#[test]
fn draw_size_with_and_without_bars() {
    let plain = shot(&Overlay::default());
    assert_eq!((plain.w, plain.h), (7 * 16, 3 * 16));
    assert_eq!(plain.px.len(), plain.w * plain.h);
    let banner = shot(&Overlay {
        banner: Some("hello".into()),
        ..Default::default()
    });
    assert_eq!((banner.w, banner.h), (7 * 16, 3 * 16 + BAR_PX));
    let both = shot(&Overlay {
        banner: Some("a very long banner line that does not fit in the frame at all".into()),
        status: Some("ok".into()),
        ..Default::default()
    });
    assert_eq!((both.w, both.h), (7 * 16, 3 * 16 + 2 * BAR_PX));
    assert_eq!(&both.px[BAR_PX * both.w..(BAR_PX + plain.h) * both.w], &plain.px[..]);
    assert!(both.px.iter().all(|&p| (p as usize) < PALETTE.len()));
}

#[test]
fn scale_rgba_and_text() {
    let f = Frame {
        w: 2,
        h: 1,
        px: vec![3, 4],
    };
    let s = scale(&f, 3);
    assert_eq!((s.w, s.h), (6, 3));
    assert_eq!(&s.px[6..12], &[3, 3, 3, 4, 4, 4]);
    assert_eq!(to_rgba(&f), vec![22, 22, 34, 255, 252, 252, 246, 255]);
    assert_eq!(text_width(""), 0);
    assert_eq!(text_width("Ab"), 11);
    let mut t = Frame {
        w: 12,
        h: 8,
        px: vec![0; 96],
    };
    draw_text(&mut t, 0, 0, "i", 9);
    draw_text(&mut t, 6, 0, "I", 9);
    assert!(t.px.contains(&9));
    for y in 0..8 {
        assert_eq!(&t.px[y * 12..y * 12 + 5], &t.px[y * 12 + 6..y * 12 + 11]);
    }
}

#[test]
fn run_frames_cover_start_end_and_pause() {
    let lvl = Level::parse(LVL);
    let inputs = vec![ledge_core::physics::BTN_R; 40];
    let frames = render_run(&lvl, &inputs, 4, &Overlay::default());
    let world = World::new(&lvl);
    let (end, n) = world.run(&inputs);
    assert!(end.won());
    let body = n.div_ceil(4) + 1;
    assert_eq!(frames.len(), body + 15);
    assert_eq!(
        frames[0],
        shot(&Overlay {
            trail: vec![(world.spawn().x + world.phys.pw / 2, world.spawn().y + world.phys.ph / 2)],
            ..Default::default()
        })
    );
    assert!(frames[body - 1..].iter().all(|f| *f == frames[body - 1]));
    assert_ne!(frames[0], frames[body - 1]);
}
