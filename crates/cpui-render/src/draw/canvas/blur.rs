//! Blurring the backdrop under a rounded panel; see `Frame::backdrop_blur`.

use super::{Canvas, IRect, corner_radius, div255, mix, mix_premul, rounded_coverage};

/// Buffers of a backdrop blur, owned by the renderer so steady frames do not allocate.
#[derive(Default)]
pub(crate) struct BlurBuffers {
    /// Pixels copied from the canvas, and the result of the blur passes.
    a: Vec<u32>,
    /// One pass of the blur, row by row.
    b: Vec<u32>,
}

impl Canvas<'_> {
    /// Blurs the backdrop in `target`, masked to `area` rounded by `radii`, at `opacity`.
    ///
    /// `area` is the panel's border box in physical pixels, used for the corner mask; `target`
    /// is the clipped area to redraw and `blur` is the blur radius in physical pixels. The
    /// pixels of `target` are replaced by the blurred result inside the rounded box, as a
    /// backdrop filter does, so translucent backgrounds on top show the softened backdrop.
    pub(crate) fn backdrop_blur(
        &mut self,
        area: IRect,
        radii: [f32; 4],
        target: IRect,
        blur: f32,
        opacity: f32,
        buffers: &mut BlurBuffers,
    ) {
        let all = IRect::new(0, 0, self.width as i32, self.height as i32);
        let target = target.intersect(area).intersect(self.region).intersect(all);
        if target.is_empty() || !blur.is_finite() || blur <= 0.0 || opacity <= 0.0 {
            return;
        }
        if self.copy_into(target, &mut buffers.a) != target {
            return;
        }
        let (w, h) = (target.width(), target.height());
        // A box of radius r approximates a Gaussian of sigma r after three passes; clamping to
        // the longer side keeps very large radii finite and no slower than the whole area.
        let radius = (blur.round() as usize).clamp(1, w.max(h));
        buffers.b.clear();
        buffers.b.resize(w * h, 0);
        for _ in 0..3 {
            box_blur_rows(&buffers.a, &mut buffers.b, w, h, radius);
            box_blur_cols(&buffers.b, &mut buffers.a, w, h, radius);
        }

        let limit = area.max_radius();
        let radii = radii.map(|r| r.clamp(0.0, limit));
        let center = (
            (area.x0 + area.x1) as f32 / 2.0,
            (area.y0 + area.y1) as f32 / 2.0,
        );
        let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
        let alpha = self.alpha;
        let stride = self.stride;
        let top = self.top;
        for y in target.y0..target.y1 {
            let py = y as f32 + 0.5;
            let row = (y - target.y0) as usize * w;
            let base = (y as usize - top) * stride;
            for x in target.x0..target.x1 {
                let px = x as f32 + 0.5;
                let r = corner_radius(radii, px < center.0, py < center.1);
                let cov = rounded_coverage(area, r, x, y);
                if cov == 0 {
                    continue;
                }
                let sa = div255(cov * opacity);
                if sa == 0 {
                    continue;
                }
                let src = buffers.a[row + (x - target.x0) as usize];
                let dst = &mut self.px[base + x as usize];
                *dst = if alpha {
                    mix_premul(*dst, src, sa)
                } else {
                    mix(*dst, src, sa)
                };
            }
        }
    }
}

/// A three-pass box blur of premultiplied pixels, horizontal then vertical per pass.
///
/// Edges replicate their outermost pixel, so the blurred result keeps their color to the edge.
fn box_blur_rows(src: &[u32], dst: &mut [u32], w: usize, h: usize, r: usize) {
    let n = (2 * r + 1) as u64;
    let edge = w.saturating_sub(1) as isize;
    for y in 0..h {
        let row = &src[y * w..][..w];
        let out = &mut dst[y * w..][..w];
        let mut sum = [0u64; 4];
        for k in 0..=2 * r {
            let x = (k as isize - r as isize).clamp(0, edge) as usize;
            add(&mut sum, row[x]);
        }
        for (x, slot) in out.iter_mut().enumerate() {
            *slot = average(&sum, n);
            let left = (x as isize - r as isize).clamp(0, edge) as usize;
            let right = (x as isize + r as isize + 1).clamp(0, edge) as usize;
            remove(&mut sum, row[left]);
            add(&mut sum, row[right]);
        }
    }
}

fn box_blur_cols(src: &[u32], dst: &mut [u32], w: usize, h: usize, r: usize) {
    let n = (2 * r + 1) as u64;
    let edge = h.saturating_sub(1) as isize;
    for x in 0..w {
        let mut sum = [0u64; 4];
        for k in 0..=2 * r {
            let y = (k as isize - r as isize).clamp(0, edge) as usize;
            add(&mut sum, src[y * w + x]);
        }
        for y in 0..h {
            dst[y * w + x] = average(&sum, n);
            let top = (y as isize - r as isize).clamp(0, edge) as usize;
            let bottom = (y as isize + r as isize + 1).clamp(0, edge) as usize;
            remove(&mut sum, src[top * w + x]);
            add(&mut sum, src[bottom * w + x]);
        }
    }
}

#[inline(always)]
fn add(sum: &mut [u64; 4], p: u32) {
    sum[0] += ((p >> 24) & 0xff) as u64;
    sum[1] += ((p >> 16) & 0xff) as u64;
    sum[2] += ((p >> 8) & 0xff) as u64;
    sum[3] += (p & 0xff) as u64;
}

#[inline(always)]
fn remove(sum: &mut [u64; 4], p: u32) {
    sum[0] -= ((p >> 24) & 0xff) as u64;
    sum[1] -= ((p >> 16) & 0xff) as u64;
    sum[2] -= ((p >> 8) & 0xff) as u64;
    sum[3] -= (p & 0xff) as u64;
}

#[inline(always)]
fn average(sum: &[u64; 4], n: u64) -> u32 {
    let channel = |v: u64| ((v + n / 2) / n).min(255) as u32;
    (channel(sum[0]) << 24) | (channel(sum[1]) << 16) | (channel(sum[2]) << 8) | channel(sum[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_blur_keeps_a_flat_field_flat() {
        let src = vec![0xff20_4080; 7 * 5];
        let mut mid = vec![0; src.len()];
        let mut out = vec![0; src.len()];
        box_blur_rows(&src, &mut mid, 7, 5, 3);
        box_blur_cols(&mid, &mut out, 7, 5, 3);
        assert!(mid.iter().all(|&p| p == 0xff20_4080));
        assert!(out.iter().all(|&p| p == 0xff20_4080));
    }

    #[test]
    fn a_box_blur_spreads_a_step_without_changing_its_bounds() {
        // Premultiplied white beside black: blurring must stay in range and soften the edge.
        let mut src = vec![0xff00_0000; 4];
        src[0] = 0xffff_ffff;
        src[1] = 0xffff_ffff;
        let mut dst = vec![0; 4];
        box_blur_rows(&src, &mut dst, 4, 1, 1);
        assert!(dst[0] >> 24 == 0xff && dst[1] >> 24 == 0xff);
        assert_eq!(dst[0] & 0xff, 255, "the edge replicates the first pixel");
        assert!(
            (dst[1] & 0xff) > 0 && (dst[1] & 0xff) < 255,
            "the step spreads"
        );
        assert!(dst[2] & 0xff > 0 && dst[2] & 0xff < dst[1] & 0xff);
        assert_eq!(dst[3] & 0xff, 0, "and no further than the radius");
    }
}
