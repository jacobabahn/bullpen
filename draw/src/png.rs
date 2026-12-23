//! Writing an image as PNG (8-bit RGBA, straight alpha), for the terminal and for
//! `--render`: each row filtered (against the row above, or the pixel to its left), then
//! zlib (miniz_oxide).

use tiny_skia::Pixmap;

pub fn encode(pm: &Pixmap) -> Vec<u8> {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let un = unmultiplied();
    let mut rgba = Vec::with_capacity(w * h * 4);
    for p in pm.data().chunks_exact(4) {
        let a = p[3] as usize;
        match a {
            0 => rgba.extend_from_slice(&[0, 0, 0, 0]),
            255 => rgba.extend_from_slice(p),
            _ => rgba.extend_from_slice(&[un[a << 8 | p[0] as usize], un[a << 8 | p[1] as usize], un[a << 8 | p[2] as usize], p[3]]),
        }
    }
    let stride = w * 4;
    let mut raw = vec![0; (stride + 1) * h];
    for y in 0..h {
        let row = &rgba[y * stride..(y + 1) * stride];
        let above = (y > 0).then(|| &rgba[(y - 1) * stride..y * stride]);
        filter(row, above, &mut raw[y * (stride + 1)..(y + 1) * (stride + 1)]);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]); // 8 bits, RGBA, deflate, adaptive filters, no interlace
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3));
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Each premultiplied channel `v` at alpha `a`, straight (at `a << 8 | v`): as
/// tiny-skia's `demultiply` makes it, worked out once.
fn unmultiplied() -> &'static [u8] {
    static TABLE: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = vec![0; 256 * 256];
        for a in 1..=255u8 {
            for v in 0..=a {
                let c = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, a).expect("v <= a").demultiply();
                t[(a as usize) << 8 | v as usize] = c.red();
            }
        }
        t
    })
}

/// A row filtered into `into` (the filter's number, then the bytes): by Up when it's the row
/// above again, which leaves nothing, else by Sub (each byte less the pixel's to its left).
/// Adding up what each would leave, to take the least, cost more than it saved.
fn filter(row: &[u8], above: Option<&[u8]>, into: &mut [u8]) {
    let (kind, bytes) = into.split_at_mut(1);
    if above == Some(row) {
        kind[0] = 2;
        return;
    }
    kind[0] = 1;
    bytes[..4].copy_from_slice(&row[..4]);
    let left = row[4..].iter().zip(row);
    bytes[4..].iter_mut().zip(left).for_each(|(o, (x, y))| *o = x.wrapping_sub(*y));
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}

/// PNG's checksum (CRC-32, the polynomial zlib uses), a byte at a time from a table.
fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, e) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    !data.iter().fold(!0u32, |crc, &b| table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8))
}

#[cfg(test)]
#[path = "tests/test_png.rs"]
mod tests;
