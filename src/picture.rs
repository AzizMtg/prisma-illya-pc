//! The picture work of the HD art: resizing, blurring, and finding the nearest pixel of a kind.

/// Rows of pixels of some channels each, 0 to 255.
#[derive(Clone)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub c: usize,
    pub px: Vec<f32>,
}

#[derive(Clone, Copy)]
pub enum Filter {
    /// The average of what a pixel covers.
    Box,
    Linear,
    Cubic,
    Lanczos,
}

impl Filter {
    fn support(self) -> f64 {
        match self {
            Filter::Box => 0.5,
            Filter::Linear => 1.,
            Filter::Cubic => 2.,
            Filter::Lanczos => 3.,
        }
    }

    fn weight(self, x: f64) -> f64 {
        let sinc = |x: f64| if x == 0. { 1. } else { (x * std::f64::consts::PI).sin() / (x * std::f64::consts::PI) };
        let a = x.abs();
        match self {
            Filter::Box => (x > -0.5 && x <= 0.5) as u8 as f64,
            Filter::Linear => (1. - a).max(0.),
            Filter::Cubic if a < 1. => (1.5 * a - 2.5) * a * a + 1.,
            Filter::Cubic if a < 2. => ((-0.5 * a + 2.5) * a - 4.) * a + 2.,
            Filter::Lanczos if a < 3. => sinc(x) * sinc(x / 3.),
            _ => 0.,
        }
    }

    /// For each new pixel, the first old one it takes from and how much of each.
    fn taps(self, from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
        let scale = from as f64 / to as f64;
        let wide = scale.max(1.);
        let reach = self.support() * wide;
        let tap = |i: usize| {
            let middle = (i as f64 + 0.5) * scale;
            let first = ((middle - reach + 0.5).floor().max(0.)) as usize;
            let last = ((middle + reach + 0.5).floor() as usize).min(from);
            let weights: Vec<f64> = (first..last).map(|x| self.weight((x as f64 + 0.5 - middle) / wide)).collect();
            let all: f64 = weights.iter().sum();
            (first, weights.iter().map(|w| (w / all) as f32).collect())
        };
        (0..to).map(tap).collect()
    }
}

impl Picture {
    pub fn new(w: usize, h: usize, c: usize) -> Picture {
        Picture { w, h, c, px: vec![0.; w * h * c] }
    }

    pub fn from_bytes(w: usize, h: usize, c: usize, bytes: &[u8]) -> Picture {
        Picture { w, h, c, px: bytes.iter().map(|&b| b as f32).collect() }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.px.iter().map(|v| (v.clamp(0., 255.) + 0.5) as u8).collect()
    }

    pub fn at(&self, x: usize, y: usize) -> &[f32] {
        &self.px[(y * self.w + x) * self.c..][..self.c]
    }

    pub fn at_mut(&mut self, x: usize, y: usize) -> &mut [f32] {
        &mut self.px[(y * self.w + x) * self.c..][..self.c]
    }

    /// One of its channels alone.
    pub fn channel(&self, i: usize) -> Picture {
        Picture { w: self.w, h: self.h, c: 1, px: self.px.iter().skip(i).step_by(self.c).copied().collect() }
    }

    pub fn cut(&self, x: usize, y: usize, w: usize, h: usize) -> Picture {
        let rows = (y..y + h).flat_map(|y| self.px[(y * self.w + x) * self.c..][..w * self.c].iter().copied());
        Picture { w, h, c: self.c, px: rows.collect() }
    }

    /// With its border repeated around it.
    pub fn padded(&self, by: usize) -> Picture {
        let mut out = Picture::new(self.w + 2 * by, self.h + 2 * by, self.c);
        for y in 0..out.h {
            for x in 0..out.w {
                let from = self.at(x.saturating_sub(by).min(self.w - 1), y.saturating_sub(by).min(self.h - 1));
                out.at_mut(x, y).copy_from_slice(from);
            }
        }
        out
    }

    pub fn resized(&self, w: usize, h: usize, filter: Filter) -> Picture {
        if (w, h) == (self.w, self.h) {
            return self.clone();
        }
        let mut wide = Picture::new(w, self.h, self.c);
        let taps = filter.taps(self.w, w);
        for y in 0..self.h {
            for (x, (first, weights)) in taps.iter().enumerate() {
                let to = &mut wide.px[(y * w + x) * self.c..][..self.c];
                for (from, weight) in self.px[(y * self.w + first) * self.c..].chunks_exact(self.c).zip(weights) {
                    to.iter_mut().zip(from).for_each(|(t, f)| *t += f * weight);
                }
            }
        }
        let mut out = Picture::new(w, h, self.c);
        wide.down(&mut out, &filter.taps(self.h, h));
        out
    }

    /// Mixes whole rows into the rows of another picture.
    fn down(&self, out: &mut Picture, taps: &[(usize, Vec<f32>)]) {
        let row = self.w * self.c;
        for (to, (first, weights)) in out.px.chunks_exact_mut(row).zip(taps) {
            for (from, weight) in self.px[first * row..].chunks_exact(row).zip(weights) {
                to.iter_mut().zip(from).for_each(|(t, f)| *t += f * weight);
            }
        }
    }

    /// A Gaussian blur, the picture mirrored past its borders.
    pub fn blurred(&self, sigma: f32) -> Picture {
        let reach = (4. * sigma + 0.5) as isize;
        let mut weights: Vec<f32> = (-reach..=reach).map(|i| (-0.5 * (i as f32 / sigma).powi(2)).exp()).collect();
        let all: f32 = weights.iter().sum();
        weights.iter_mut().for_each(|w| *w /= all);
        let mirrored = |i: isize, n: usize| {
            let i = i.rem_euclid(2 * n as isize) as usize;
            if i < n { i } else { 2 * n - 1 - i }
        };
        let mut wide = Picture::new(self.w, self.h, self.c);
        for x in 0..self.w {
            let from: Vec<usize> = (-reach..=reach).map(|i| mirrored(x as isize + i, self.w)).collect();
            for y in 0..self.h {
                for c in 0..self.c {
                    wide.px[(y * self.w + x) * self.c + c] = from.iter().zip(&weights).map(|(&x, w)| self.px[(y * self.w + x) * self.c + c] * w).sum();
                }
            }
        }
        let mut out = Picture::new(self.w, self.h, self.c);
        let row = self.w * self.c;
        for (y, to) in out.px.chunks_exact_mut(row).enumerate() {
            for (i, weight) in (-reach..=reach).zip(&weights) {
                let from = &wide.px[mirrored(y as isize + i, self.h) * row..][..row];
                to.iter_mut().zip(from).for_each(|(t, f)| *t += f * weight);
            }
        }
        out
    }

    /// Each pixel the brightest of the nine around it.
    pub fn grown(&self) -> Picture {
        let mut out = self.clone();
        for y in 0..self.h {
            for x in 0..self.w {
                let around = (y.saturating_sub(1)..(y + 2).min(self.h)).flat_map(|y| (x.saturating_sub(1)..(x + 2).min(self.w)).map(move |x| (x, y)));
                out.px[y * self.w + x] = around.map(|(x, y)| self.px[y * self.w + x]).fold(0., f32::max);
            }
        }
        out
    }
}

/// For each pixel of a picture, the nearest one where `is` holds, as its index, and how far it is, squared. None when it holds nowhere.
pub fn nearest(w: usize, h: usize, is: impl Fn(usize) -> bool) -> Option<Vec<(u32, u32)>> {
    const FAR: i64 = 1 << 24;
    // in each column first
    let mut row_of = vec![FAR; w * h];
    for x in 0..w {
        let mut last = FAR;
        for y in 0..h {
            last = if is(y * w + x) { y as i64 } else { last };
            row_of[y * w + x] = last;
        }
        last = FAR;
        for y in (0..h).rev() {
            last = if is(y * w + x) { y as i64 } else { last };
            let (up, y) = (row_of[y * w + x], y as i64);
            if last != FAR && (up == FAR || last - y < y - up) {
                row_of[y as usize * w + x] = last;
            }
        }
    }
    // then across, keeping the columns that are the nearest somewhere in the row
    let mut out = vec![(0, 0); w * h];
    let mut kept: Vec<(i64, i64, i64)> = Vec::with_capacity(w);
    for y in 0..h {
        kept.clear();
        for x in 0..w {
            let row = row_of[y * w + x];
            if row == FAR {
                continue;
            }
            let (x, down) = (x as i64, (row - y as i64).pow(2));
            // the first pixel at which this column is nearer than another before it
            let from = |(ox, od, _): (i64, i64, i64)| ((x * x + down) - (ox * ox + od)).div_euclid(2 * (x - ox)) + 1;
            while kept.last().is_some_and(|&k| from(k) <= k.2) {
                kept.pop();
            }
            let start = kept.last().map_or(0, |&k| from(k));
            kept.push((x, down, start));
        }
        if kept.is_empty() {
            return None;
        }
        let mut k = 0;
        for x in 0..w {
            while k + 1 < kept.len() && kept[k + 1].2 <= x as i64 {
                k += 1;
            }
            let (nx, down, _) = kept[k];
            out[y * w + x] = ((row_of[y * w + nx as usize] as usize * w + nx as usize) as u32, ((x as i64 - nx).pow(2) + down) as u32);
        }
    }
    Some(out)
}

/// The size of the patch each pixel is part of, patches being pixels where `is` holds that touch by their sides. 0 elsewhere.
pub fn patches(w: usize, h: usize, is: impl Fn(usize) -> bool) -> Vec<u32> {
    let mut size = vec![0; w * h];
    let mut seen = vec![false; w * h];
    for start in 0..w * h {
        if seen[start] || !is(start) {
            continue;
        }
        let mut patch = vec![start];
        seen[start] = true;
        let mut at = 0;
        while at < patch.len() {
            let (x, y) = (patch[at] % w, patch[at] / w);
            at += 1;
            let sides = [(x > 0).then(|| y * w + x - 1), (x + 1 < w).then(|| y * w + x + 1), (y > 0).then(|| (y - 1) * w + x), (y + 1 < h).then(|| (y + 1) * w + x)];
            for i in sides.into_iter().flatten() {
                if !seen[i] && is(i) {
                    seen[i] = true;
                    patch.push(i);
                }
            }
        }
        patch.iter().for_each(|&i| size[i] = patch.len() as u32);
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_pixel_is_found_as_by_looking_at_all() {
        let (w, h) = (23, 17);
        let is = |i: usize| (i * 7919 + i / 5) % 31 == 0;
        let found = nearest(w, h, is).unwrap();
        for i in 0..w * h {
            let far = |j: usize| ((i % w).abs_diff(j % w).pow(2) + (i / w).abs_diff(j / w).pow(2)) as u32;
            let best = (0..w * h).filter(|&j| is(j)).map(far).min().unwrap();
            assert_eq!(found[i].1, best, "{i}");
            assert!(is(found[i].0 as usize) && far(found[i].0 as usize) == best);
        }
        assert!(nearest(4, 4, |_| false).is_none());
    }

    #[test]
    fn a_flat_picture_stays_flat_and_sizes_are_kept() {
        let flat = Picture { w: 12, h: 9, c: 3, px: vec![90.; 12 * 9 * 3] };
        for filter in [Filter::Box, Filter::Linear, Filter::Cubic, Filter::Lanczos] {
            for (w, h) in [(24, 18), (6, 3), (12, 9)] {
                let out = flat.resized(w, h, filter);
                assert!((out.w, out.h) == (w, h) && out.px.iter().all(|v| (v - 90.).abs() < 0.01));
            }
        }
        assert!(flat.blurred(2.5).px.iter().all(|v| (v - 90.).abs() < 0.01));
        assert_eq!((flat.padded(2).w, flat.cut(1, 2, 3, 4).px.len()), (16, 36));
    }

    #[test]
    fn halving_averages_and_patches_are_counted() {
        let p = Picture { w: 4, h: 1, c: 1, px: vec![0., 10., 20., 40.] };
        assert_eq!(p.resized(2, 1, Filter::Box).px, [5., 30.]);
        assert_eq!(patches(4, 2, |i| [0, 1, 5, 7].contains(&i)), [3, 3, 0, 0, 0, 3, 0, 1]);
    }
}
