//! Block compression (BC3) for the pets' sheets: a quarter of the memory of plain pixels, and the graphics card reads it as it is.
//! Input: premultiplied BGRA whose sides are multiples of 4. Encoded once when a sheet is loaded, on a few threads.

fn to565(c: [f32; 3]) -> u16 {
    let q = |v: f32, m: f32| (v.clamp(0.0, 255.0) * m / 255.0).round() as u16;
    q(c[2], 31.0) << 11 | q(c[1], 63.0) << 5 | q(c[0], 31.0)
}
fn from565(v: u16) -> [f32; 3] {
    [(v & 31) as f32 * 255.0 / 31.0, (v >> 5 & 63) as f32 * 255.0 / 63.0, (v >> 11) as f32 * 255.0 / 31.0]
}

/// The two colours of `ends` and the pair a third of the way between them, then each pixel's nearest: the picks and the squared error.
fn fit(px: &[[f32; 3]; 16], ends: (u16, u16)) -> ([u8; 16], f32) {
    let (a, b) = (from565(ends.0), from565(ends.1));
    let mix = |t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let pal = [a, b, mix(1.0 / 3.0), mix(2.0 / 3.0)];
    let (mut picks, mut err) = ([0u8; 16], 0.0);
    for (n, p) in px.iter().enumerate() {
        let d = pal.map(|c| (0..3).map(|i| (c[i] - p[i]).powi(2)).sum::<f32>());
        let best = (0..4).min_by(|&x, &y| d[x].total_cmp(&d[y])).unwrap_or(0);
        picks[n] = best as u8;
        err += d[best];
    }
    (picks, err)
}

fn colour(px: &[[f32; 3]; 16]) -> [u8; 8] {
    // the line through the block's colours: its mean and main direction
    let mean = [0, 1, 2].map(|i| px.iter().map(|p| p[i]).sum::<f32>() / 16.0);
    let mut cov = [[0.0f32; 3]; 3];
    for p in px { for i in 0..3 { for j in 0..3 { cov[i][j] += (p[i] - mean[i]) * (p[j] - mean[j]); } } }
    let mut ax = [1.0f32, 1.0, 1.0];
    for _ in 0..6 {
        let v = [0, 1, 2].map(|i| (0..3).map(|j| cov[i][j] * ax[j]).sum::<f32>());
        let l = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if l < 1e-3 { break; }
        ax = v.map(|x| x / l);
    }
    let along = px.map(|p| (0..3).map(|i| (p[i] - mean[i]) * ax[i]).sum::<f32>());
    let (lo, hi) = along.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
    let at = |t: f32| [0, 1, 2].map(|i| mean[i] + ax[i] * t);
    let mut ends = (to565(at(hi)), to565(at(lo)));
    let (mut picks, mut err) = fit(px, ends);
    // one least-squares step: the best end colours for these picks
    let w = [1.0f32, 0.0, 2.0 / 3.0, 1.0 / 3.0];
    let (mut aa, mut ab, mut bb, mut ap, mut bp) = (0.0f32, 0.0f32, 0.0f32, [0.0f32; 3], [0.0f32; 3]);
    for (p, &k) in px.iter().zip(&picks) {
        let (a, b) = (w[k as usize], 1.0 - w[k as usize]);
        aa += a * a; ab += a * b; bb += b * b;
        for i in 0..3 { ap[i] += a * p[i]; bp[i] += b * p[i]; }
    }
    let det = aa * bb - ab * ab;
    if det.abs() > 1e-4 {
        let better = (to565([0, 1, 2].map(|i| (ap[i] * bb - bp[i] * ab) / det)), to565([0, 1, 2].map(|i| (bp[i] * aa - ap[i] * ab) / det)));
        let (p2, e2) = fit(px, better);
        if e2 < err { (ends, picks, err) = (better, p2, e2); }
    }
    let _ = err;
    // the larger end goes first (four-colour order on every card); swapping the ends swaps the picks in pairs
    if ends.0 < ends.1 { ends = (ends.1, ends.0); picks = picks.map(|k| k ^ 1); }
    if ends.0 == ends.1 { picks = [0; 16]; }
    let bits = picks.iter().enumerate().fold(0u32, |b, (n, &k)| b | (k as u32) << (2 * n));
    let mut out = [0u8; 8];
    out[..2].copy_from_slice(&ends.0.to_le_bytes());
    out[2..4].copy_from_slice(&ends.1.to_le_bytes());
    out[4..].copy_from_slice(&bits.to_le_bytes());
    out
}

fn alpha(a: &[u8; 16]) -> [u8; 8] {
    let (lo, hi) = (*a.iter().min().unwrap_or(&0), *a.iter().max().unwrap_or(&0));
    let mut out = [0u8; 8];
    (out[0], out[1]) = (hi, lo);
    if hi == lo { return out; }
    // eight steps from `hi` (0) to `lo` (1), the six between them numbered 2..7
    let bits = a.iter().enumerate().fold(0u64, |b, (n, &v)| {
        let s = ((hi - v) as f32 * 7.0 / (hi - lo) as f32).round() as u64;
        b | (match s { 0 => 0, 7 => 1, s => s + 1 }) << (3 * n)
    });
    out[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    out
}

/// `px` (premultiplied BGRA, `w` x `h`) as BC3 blocks, row by row.
pub fn encode(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    assert!(w % 4 == 0 && h % 4 == 0 && px.len() == w * h * 4, "a {w}x{h} picture cannot be cut into 4x4 blocks");
    let (stride, rows) = (w * 4, h / 4);
    let mut out = vec![0u8; w * h];
    let jobs = rows.div_ceil(4).max(1);
    std::thread::scope(|s| for (n, part) in out.chunks_mut(jobs * stride).enumerate() {
        s.spawn(move || for (r, line) in part.chunks_mut(stride).enumerate() { for (c, block) in line.chunks_mut(16).enumerate() {
            let at = |i: usize| ((n * jobs + r) * 4 + i / 4) * stride + (c * 4 + i % 4) * 4;
            let a: [u8; 16] = std::array::from_fn(|i| px[at(i) + 3]);
            if a == [0; 16] { continue; } // clear: all zeros is a clear block
            block[..8].copy_from_slice(&alpha(&a));
            block[8..].copy_from_slice(&colour(&std::array::from_fn(|i| std::array::from_fn(|ch| px[at(i) + ch] as f32))));
        } });
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a graphics card reads back from the blocks.
    pub fn decode(bc: &[u8], w: usize, h: usize) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        for (n, b) in bc.chunks(16).enumerate() {
            let (bx, by) = (n % (w / 4) * 4, n / (w / 4) * 4);
            let (hi, lo) = (b[0] as f32, b[1] as f32);
            let ab = b[2..8].iter().rev().fold(0u64, |v, &x| v << 8 | x as u64);
            let (c0, c1) = (from565(u16::from_le_bytes([b[8], b[9]])), from565(u16::from_le_bytes([b[10], b[11]])));
            let cb = u32::from_le_bytes(b[12..16].try_into().unwrap());
            for i in 0..16 {
                let o = ((by + i / 4) * w + bx + i % 4) * 4;
                let t = [0.0, 1.0, 1.0 / 3.0, 2.0 / 3.0][(cb >> (2 * i) & 3) as usize];
                for ch in 0..3 { px[o + ch] = (c0[ch] + (c1[ch] - c0[ch]) * t).round() as u8; }
                let k = (ab >> (3 * i) & 7) as f32;
                px[o + 3] = (if k == 0.0 { hi } else if k == 1.0 { lo } else { hi + (lo - hi) * (k - 1.0) / 7.0 }).round() as u8;
            }
        }
        px
    }

    /// Soft gradients and a hard edge come back close to what went in, clear stays clear and solid stays solid.
    #[test]
    fn a_picture_survives_compression() {
        let (w, h) = (64usize, 32usize);
        let px: Vec<u8> = (0..w * h).flat_map(|i| {
            let (x, y) = (i % w, i / w);
            if x < 8 { [0, 0, 0, 0] } else { [(x * 2) as u8, (90 + y * 2) as u8, (120 + x * 2) as u8, 255] }
        }).collect();
        let bc = encode(&px, w, h);
        assert_eq!(bc.len(), w * h, "a quarter of the plain size");
        let back = decode(&bc, w, h);
        let worst = px.iter().zip(&back).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 10, "off by {worst}");
        assert!((0..w * h).all(|i| back[i * 4 + 3] == px[i * 4 + 3]), "the outline moved");
    }
}
