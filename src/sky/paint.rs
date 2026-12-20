//! Drawing what falls, straight into a screen-sized buffer in the compositor's own format
//! (premultiplied BGRA). The screen is mostly clear and what's on it is small and scattered, so
//! the canvas keeps a grid of tiles: whatever is drawn marks the tiles it touches, and only those
//! are cleared for the next frame and sent as changed. A screenful of flakes is a few hundred
//! small tiles, never the whole screen.

/// The tiles' side, in the buffer's pixels.
pub const TILE: i32 = 32;

/// A colour, not premultiplied, each part from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Ink {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
    }

    pub fn alpha(self, a: f32) -> Self {
        Self { a: self.a * a, ..self }
    }

    /// Part of the way to another colour.
    pub fn mix(self, other: Ink, k: f32) -> Self {
        let k = k.clamp(0.0, 1.0);
        Self { r: self.r + (other.r - self.r) * k, g: self.g + (other.g - self.g) * k, b: self.b + (other.b - self.b) * k, a: self.a + (other.a - self.a) * k }
    }

    pub fn lighter(self, k: f32) -> Self {
        self.mix(Ink { a: self.a, ..WHITE }, k)
    }

    pub fn darker(self, k: f32) -> Self {
        self.mix(Ink { r: 0.0, g: 0.0, b: 0.0, a: self.a }, k)
    }
}

pub const WHITE: Ink = Ink::rgb(255, 255, 255);

/// Which tiles hold something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tiles {
    pub cols: i32,
    pub rows: i32,
    pub on: Vec<bool>,
}

impl Tiles {
    pub fn new(w: i32, h: i32) -> Self {
        let (cols, rows) = ((w + TILE - 1) / TILE, (h + TILE - 1) / TILE);
        Self { cols, rows, on: vec![false; (cols * rows).max(0) as usize] }
    }

    pub fn any(&self) -> bool {
        self.on.iter().any(|&t| t)
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.on.iter().filter(|&&t| t).count()
    }

    /// Marks the tiles under a box of buffer pixels.
    fn mark(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (c0, c1) = ((x0 / TILE).max(0), ((x1 - 1) / TILE).min(self.cols - 1));
        let (r0, r1) = ((y0 / TILE).max(0), ((y1 - 1) / TILE).min(self.rows - 1));
        for r in r0..=r1 {
            for c in c0..=c1 {
                self.on[(r * self.cols + c) as usize] = true;
            }
        }
    }

    /// Both sets together.
    pub fn union(&self, other: &Tiles) -> Tiles {
        if self.on.len() != other.on.len() {
            return Tiles { on: vec![true; self.on.len()], ..self.clone() };
        }
        Tiles { on: self.on.iter().zip(&other.on).map(|(a, b)| *a || *b).collect(), ..self.clone() }
    }

    /// The marked tiles as rectangles of buffer pixels (x, y, w, h), runs along each row joined,
    /// and a run joined with the one under it when they're the same: what's sent as damage.
    pub fn rects(&self, w: i32, h: i32) -> Vec<(i32, i32, i32, i32)> {
        let mut runs: Vec<(i32, i32, i32, i32)> = Vec::new();
        let mut above: Vec<usize> = Vec::new();
        for r in 0..self.rows {
            let mut here = Vec::new();
            let mut c = 0;
            while c < self.cols {
                if !self.on[(r * self.cols + c) as usize] {
                    c += 1;
                    continue;
                }
                let start = c;
                while c < self.cols && self.on[(r * self.cols + c) as usize] {
                    c += 1;
                }
                let (x, y) = (start * TILE, r * TILE);
                let rw = (c * TILE).min(w) - x;
                let rh = ((r + 1) * TILE).min(h) - y;
                // The same run on the row above grows down instead
                if let Some(&i) = above.iter().find(|&&i| runs[i].0 == x && runs[i].2 == rw) {
                    runs[i].3 += rh;
                    here.push(i);
                } else {
                    runs.push((x, y, rw, rh));
                    here.push(runs.len() - 1);
                }
            }
            above = here;
        }
        runs
    }
}

/// A frame being drawn: the buffer's pixels, its size, and how many of its pixels make one of
/// the screen's (drawing is in the screen's logical pixels).
/// A still part of the picture drawn once and kept: a box of buffer pixels (x, y, w, h) on the
/// screen, and its own pixels.
#[derive(Clone, Debug, Default)]
pub struct Band {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
}

impl Band {
    /// A clear band over this box of logical pixels, cut to the screen.
    pub fn new(x: f32, y: f32, w: f32, h: f32, scale: f32, screen: (i32, i32)) -> Option<Band> {
        let (x0, y0) = (((x * scale).floor() as i32).max(0), ((y * scale).floor() as i32).max(0));
        let (x1, y1) = ((((x + w) * scale).ceil() as i32).min(screen.0), (((y + h) * scale).ceil() as i32).min(screen.1));
        (x1 > x0 && y1 > y0).then(|| Band { x: x0, y: y0, w: x1 - x0, h: y1 - y0, px: vec![0; ((x1 - x0) * (y1 - y0) * 4) as usize] })
    }
}

/// A frame being drawn: the buffer's pixels (or a band's, `origin` being where it sits on the
/// screen), its size, and how many of its pixels make one of the screen's (drawing is in the
/// screen's logical pixels).
pub struct Canvas<'a> {
    px: &'a mut [u8],
    pub w: i32,
    pub h: i32,
    origin: (i32, i32),
    pub scale: f32,
    /// What was drawn on, in tiles of the whole screen.
    pub tiles: Tiles,
    /// Everything is drawn this see-through.
    pub opacity: f32,
}

impl<'a> Canvas<'a> {
    pub fn new(px: &'a mut [u8], w: i32, h: i32, scale: f32) -> Self {
        Self { px, w, h, origin: (0, 0), scale, tiles: Tiles::new(w, h), opacity: 1.0 }
    }

    /// Drawing into a band of a screen this big.
    pub fn band(band: &'a mut Band, screen: (i32, i32), scale: f32) -> Self {
        Self { w: band.w, h: band.h, origin: (band.x, band.y), px: &mut band.px, scale, tiles: Tiles::new(screen.0, screen.1), opacity: 1.0 }
    }

    /// Clears these tiles (what the buffer held last time it was drawn).
    pub fn clear(&mut self, tiles: &Tiles) {
        self.restore(tiles, &[]);
    }

    /// Puts these tiles back as the bands have them: their pixels where there are bands, clear
    /// everywhere else.
    pub fn restore(&mut self, tiles: &Tiles, bands: &[Band]) {
        if tiles.cols != self.tiles.cols || tiles.rows != self.tiles.rows {
            let len = ((self.w * self.h * 4) as usize).min(self.px.len());
            self.px[..len].fill(0);
            self.blit(bands);
            return;
        }
        let stride = self.w as usize * 4;
        for r in 0..tiles.rows {
            for c in 0..tiles.cols {
                if !tiles.on[(r * tiles.cols + c) as usize] {
                    continue;
                }
                let (x0, x1) = (c * TILE, ((c + 1) * TILE).min(self.w));
                for y in (r * TILE)..((r + 1) * TILE).min(self.h) {
                    let row = y as usize * stride;
                    self.px[row + x0 as usize * 4..row + x1 as usize * 4].fill(0);
                    for b in bands {
                        if y < b.y || y >= b.y + b.h {
                            continue;
                        }
                        let (a, z) = (x0.max(b.x), x1.min(b.x + b.w));
                        if z <= a {
                            continue;
                        }
                        let from = ((y - b.y) * b.w + (a - b.x)) as usize * 4;
                        let len = (z - a) as usize * 4;
                        self.px[row + a as usize * 4..][..len].copy_from_slice(&b.px[from..from + len]);
                    }
                }
            }
        }
    }

    /// Lays the bands in, whole (over pixels that are clear).
    pub fn blit(&mut self, bands: &[Band]) {
        let stride = self.w as usize * 4;
        for b in bands {
            for y in b.y..(b.y + b.h).min(self.h) {
                let len = (b.w.min(self.w - b.x)) as usize * 4;
                let from = ((y - b.y) * b.w) as usize * 4;
                let row = y as usize * stride + b.x as usize * 4;
                self.px[row..row + len].copy_from_slice(&b.px[from..from + len]);
            }
        }
    }

    /// A box in pixels, from one in logical pixels, cut to the canvas and marked; the box
    /// returned is in the canvas's own pixels.
    fn area(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<(i32, i32, i32, i32)> {
        let s = self.scale;
        let (ox, oy) = self.origin;
        let (x0, y0) = (((x0 * s).floor() as i32 - ox).max(0), ((y0 * s).floor() as i32 - oy).max(0));
        let (x1, y1) = (((x1 * s).ceil() as i32 - ox).min(self.w), ((y1 * s).ceil() as i32 - oy).min(self.h));
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        self.tiles.mark(x0 + ox, y0 + oy, x1 + ox, y1 + oy);
        Some((x0, y0, x1, y1))
    }

    /// A point in logical pixels, in the canvas's own.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale - self.origin.0 as f32, y * self.scale - self.origin.1 as f32)
    }

    /// Lays a colour over one pixel, `cover` of it.
    #[inline]
    fn put(&mut self, x: i32, y: i32, ink: Ink, cover: f32) {
        let a = (ink.a * cover * self.opacity).clamp(0.0, 1.0);
        // (a NaN fails this too, and is never drawn)
        if a.is_nan() || a <= 0.002 {
            return;
        }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        let p = &mut self.px[i..i + 4];
        // BGRA, premultiplied, in whole numbers (out of 256)
        let a8 = (a * 256.0) as u32;
        let keep = 256 - a8;
        let blend = |src: f32, dst: u8| ((((src * 255.0) as u32) * a8 + dst as u32 * keep + 128) >> 8).min(255) as u8;
        p[0] = blend(ink.b, p[0]);
        p[1] = blend(ink.g, p[1]);
        p[2] = blend(ink.r, p[2]);
        p[3] = blend(1.0, p[3]);
    }

    /// A round spot, its edge softened over `soft` of its radius (0 a crisp edge, 1 a glow).
    pub fn dot(&mut self, x: f32, y: f32, r: f32, ink: Ink, soft: f32) {
        let r = r.max(0.3);
        let Some((x0, y0, x1, y1)) = self.area(x - r - 1.0, y - r - 1.0, x + r + 1.0, y + r + 1.0) else { return };
        let s = self.scale;
        let ((cx, cy), rr) = (self.at(x, y), r * s);
        let band = (rr * soft.clamp(0.0, 1.0)).max(0.7);
        let inner = rr - band;
        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                if d >= rr + 0.5 {
                    continue;
                }
                let cover = if d <= inner { 1.0 } else { (1.0 - (d - inner) / band).clamp(0.0, 1.0) };
                // A tiny dot is still seen: its coverage is spread, not lost
                let cover = if rr < 0.8 { cover * rr / 0.8 } else { cover };
                self.put(px, py, ink, cover * cover * (3.0 - 2.0 * cover));
            }
        }
    }

    /// A stroke from one point to another with round ends, `w` wide; `fade` draws it fading
    /// out toward its start (a raindrop's streak).
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, ink: Ink, fade: bool) {
        let half = w.max(0.4) / 2.0;
        let Some((x0, y0, x1, y1)) = self.area(a.0.min(b.0) - half - 1.0, a.1.min(b.1) - half - 1.0, a.0.max(b.0) + half + 1.0, a.1.max(b.1) + half + 1.0) else { return };
        let s = self.scale;
        let ((ax, ay), (bx, by), hw) = (self.at(a.0, a.1), self.at(b.0, b.1), half * s);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-4);
        let thin = (hw * 2.0).min(1.0);
        let hw = hw.max(0.5);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let t = (((fx - ax) * dx + (fy - ay) * dy) / len2).clamp(0.0, 1.0);
                let (ex, ey) = (ax + dx * t - fx, ay + dy * t - fy);
                let d = (ex * ex + ey * ey).sqrt();
                let cover = (hw + 0.5 - d).clamp(0.0, 1.0) * thin;
                if cover > 0.0 {
                    self.put(px, py, ink, if fade { cover * t } else { cover });
                }
            }
        }
    }

    /// A leaf or a petal: a pointed (or, `notch`, a notched) blade `len` long and `wide` across,
    /// turned `angle` round its middle and seen at `face` of its width (it tumbles: 1 flat on,
    /// 0 edge on). A darker vein along it when `vein` is given.
    #[allow(clippy::too_many_arguments)]
    pub fn blade(&mut self, x: f32, y: f32, len: f32, wide: f32, angle: f32, face: f32, ink: Ink, vein: Option<Ink>, notch: bool) {
        let reach = len.max(wide) / 2.0 + 1.5;
        let Some((x0, y0, x1, y1)) = self.area(x - reach, y - reach, x + reach, y + reach) else { return };
        let s = self.scale;
        let (cx, cy) = self.at(x, y);
        let (sin, cos) = angle.sin_cos();
        let (half_len, half_w) = (len * s / 2.0, (wide * s / 2.0 * face.abs()).max(0.45));
        for py in y0..y1 {
            let fy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let fx = px as f32 + 0.5 - cx;
                // Along the blade (u, from −1 at its stalk to 1 at its tip) and across it (v)
                let u = (fx * cos + fy * sin) / half_len;
                let v = -fx * sin + fy * cos;
                if !(-1.05..=1.05).contains(&u) {
                    continue;
                }
                let t = ((u + 1.0) / 2.0).clamp(0.0, 1.0);
                // Widest past the middle for a petal, near it for a leaf
                // (a sine a hair under 0 at the tip would make a NaN of the power, and a NaN paints white)
                let shape = if notch { (std::f32::consts::PI * t.powf(0.75)).sin().max(0.0) } else { (std::f32::consts::PI * t).sin().max(0.0).powf(0.8) };
                let mut edge = half_w * shape;
                if notch && t > 0.86 {
                    // The little cleft at a cherry petal's tip
                    edge -= (half_w * 0.5) * (1.0 - (v.abs() / (half_w * 0.35)).min(1.0)) * ((t - 0.86) / 0.14);
                }
                let cover = (edge + 0.5 - v.abs()).clamp(0.0, 1.0) * (1.0 - (u.abs() - 1.0).max(0.0) * 20.0).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let mut here = ink;
                if let Some(vein) = vein
                    && v.abs() < 0.6 * s.max(1.0)
                    && face.abs() > 0.3
                {
                    here = vein;
                }
                // Lighter toward the stalk for a petal, where the light comes through
                if notch {
                    here = here.lighter((1.0 - t) * 0.35);
                }
                self.put(px, py, here, cover);
            }
        }
    }

    /// A filled triangle.
    pub fn triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), ink: Ink) {
        let Some((x0, y0, x1, y1)) = self.area(a.0.min(b.0).min(c.0) - 1.0, a.1.min(b.1).min(c.1) - 1.0, a.0.max(b.0).max(c.0) + 1.0, a.1.max(b.1).max(c.1) + 1.0) else { return };
        let s = self.scale;
        let _ = s;
        let p = [self.at(a.0, a.1), self.at(b.0, b.1), self.at(c.0, c.1)];
        // Wound the same way whatever order they came in
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0);
        if area.abs() < 1e-3 {
            return;
        }
        let sign = area.signum();
        let edges: Vec<(f32, f32, f32)> = (0..3)
            .map(|i| {
                let (q, r) = (p[i], p[(i + 1) % 3]);
                let (nx, ny) = (-(r.1 - q.1) * sign, (r.0 - q.0) * sign);
                let len = (nx * nx + ny * ny).sqrt().max(1e-4);
                (nx / len, ny / len, -(nx * q.0 + ny * q.1) / len)
            })
            .collect();
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let inside = edges.iter().map(|(nx, ny, c)| nx * fx + ny * fy + c).fold(f32::MAX, f32::min);
                let cover = (inside + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.put(px, py, ink, cover);
                }
            }
        }
    }

    /// A filled ellipse.
    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, ink: Ink) {
        let Some((x0, y0, x1, y1)) = self.area(x - rx - 1.0, y - ry - 1.0, x + rx + 1.0, y + ry + 1.0) else { return };
        let s = self.scale;
        let ((cx, cy), ax, ay) = (self.at(x, y), (rx * s).max(0.3), (ry * s).max(0.3));
        let near = ax.min(ay);
        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy) / ay;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx) / ax;
                let d = (dx * dx + dy * dy).sqrt();
                let cover = ((1.0 - d) * near + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.put(px, py, ink, cover);
                }
            }
        }
    }

    /// A rectangle, its corners rounded by `r`.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, ink: Ink) {
        let Some((x0, y0, x1, y1)) = self.area(x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0) else { return };
        let s = self.scale;
        let ((l, t), (rr, b)) = (self.at(x, y), self.at(x + w, y + h));
        let rad = (r * s).min(w * s / 2.0).min(h * s / 2.0).max(0.0);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                // The distance inside the rounded box
                let qx = (l + rad - fx).max(fx - (rr - rad)).max(0.0);
                let qy = (t + rad - fy).max(fy - (b - rad)).max(0.0);
                let out = (qx * qx + qy * qy).sqrt() - rad;
                let inside = (fx - l).min(rr - fx).min(fy - t).min(b - fy);
                let d = if qx > 0.0 && qy > 0.0 { -out } else { inside };
                let cover = (d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.put(px, py, ink, cover);
                }
            }
        }
    }

    /// A drift: from `x` along, one height every `step` logical pixels (heights between are
    /// joined smoothly), standing on `base`. Its body in `ink`, its top edge in `rim`.
    pub fn drift(&mut self, x: f32, step: f32, heights: &[f32], base: f32, ink: Ink, rim: Ink) {
        let top = heights.iter().copied().fold(0.0, f32::max);
        if heights.is_empty() || top < 0.25 {
            return;
        }
        let len = step * (heights.len() - 1).max(1) as f32;
        let Some((x0, y0, x1, y1)) = self.area(x, base - top - 1.0, x + len, base) else { return };
        let s = self.scale;
        let base_px = base * s - self.origin.1 as f32;
        let ox = self.origin.0 as f32;
        for px in x0..x1 {
            let along = ((px as f32 + ox + 0.5) / s - x) / step;
            let i = along.floor().max(0.0) as usize;
            if i >= heights.len() {
                continue;
            }
            let (a, b) = (heights[i.min(heights.len() - 1)], heights[(i + 1).min(heights.len() - 1)]);
            let k = along - along.floor();
            // A smooth step between two columns, not a straight one
            let k = k * k * (3.0 - 2.0 * k);
            let h = (a + (b - a) * k) * s;
            if h < 0.2 {
                continue;
            }
            let surface = base_px - h;
            let from = (surface.floor() as i32).max(y0);
            for py in from..y1 {
                let fy = py as f32 + 0.5;
                let cover = (fy - surface + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                // The rim: a brighter line along the top, blending over a pixel into the body (no
                // hard step, which rounding could put a row either way in a band and on screen)
                let depth = fy - surface;
                let body = ink.mix(rim, (-(depth - 1.6 * s).max(0.0) / (5.0 * s)).exp() * 0.5);
                let here = rim.mix(body, ((depth - 1.1 * s) / s).clamp(0.0, 1.0));
                self.put(px, py, here, cover);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_marks_only_the_tiles_it_touches() {
        let mut px = vec![0u8; 256 * 128 * 4];
        let mut c = Canvas::new(&mut px, 256, 128, 1.0);
        c.dot(10.0, 10.0, 3.0, WHITE, 0.5);
        assert_eq!(c.tiles.count(), 1);
        c.dot(32.0, 32.0, 2.0, WHITE, 0.5);
        assert_eq!(c.tiles.count(), 4, "a dot on a corner touches four tiles, the first one's among them");
        let tiles = c.tiles.clone();
        // Something was drawn, and only inside the marked tiles
        let lit = |px: &[u8], x: usize, y: usize| px[(y * 256 + x) * 4 + 3];
        assert!(lit(&px, 10, 10) > 200);
        assert_eq!(lit(&px, 200, 100), 0);
        let mut c = Canvas::new(&mut px, 256, 128, 1.0);
        c.clear(&tiles);
        assert!(px.iter().all(|&b| b == 0), "clearing the marked tiles leaves nothing");
    }

    #[test]
    fn a_band_draws_what_the_screen_would_and_puts_it_back() {
        let screen = (96, 96);
        // The same dot drawn on the screen and in a band, then the band laid in
        let mut whole = vec![0u8; 96 * 96 * 4];
        Canvas::new(&mut whole, 96, 96, 1.0).dot(50.0, 60.0, 5.0, WHITE, 0.5);
        let mut band = Band::new(30.0, 40.0, 50.0, 40.0, 1.0, screen).unwrap();
        let mut c = Canvas::band(&mut band, screen, 1.0);
        c.dot(50.0, 60.0, 5.0, WHITE, 0.5);
        let marked = c.tiles.clone();
        assert!(marked.on[(marked.cols + 1) as usize], "tiles are marked on the screen's grid");
        let bands = vec![band];
        let mut px = vec![0u8; 96 * 96 * 4];
        let mut c = Canvas::new(&mut px, 96, 96, 1.0);
        c.blit(&bands);
        assert_eq!(px, whole, "laid in, the band is the screen's picture");
        // Something drawn over it, then put back
        let mut c = Canvas::new(&mut px, 96, 96, 1.0);
        c.dot(48.0, 58.0, 9.0, Ink::rgb(255, 0, 0), 0.2);
        c.dot(10.0, 10.0, 3.0, WHITE, 0.2);
        let over = c.tiles.clone();
        let mut c = Canvas::new(&mut px, 96, 96, 1.0);
        c.restore(&over, &bands);
        assert_eq!(px, whole);
    }

    #[test]
    fn colours_are_premultiplied_bgra() {
        let mut px = vec![0u8; 32 * 32 * 4];
        let mut c = Canvas::new(&mut px, 32, 32, 1.0);
        c.rect(0.0, 0.0, 32.0, 32.0, 0.0, Ink::rgb(255, 0, 0).alpha(0.5));
        let p = &px[(16 * 32 + 16) * 4..][..4];
        assert_eq!(p[0], 0, "blue first");
        assert!((126..=129).contains(&p[2]), "red, halved by its alpha: {}", p[2]);
        assert!((126..=129).contains(&p[3]));
    }

    #[test]
    fn blades_leave_nothing_beside_them() {
        // Every angle and tumble: nothing outside the blade's own reach, and nothing brighter
        // than it is solid (a NaN once painted white pixels past a leaf's tip)
        for k in 0..64 {
            let mut px = vec![0u8; 64 * 64 * 4];
            let mut c = Canvas::new(&mut px, 64, 64, 1.0);
            let angle = k as f32 * 0.37;
            c.blade(32.0, 32.0, 16.0, 9.0, angle, (k as f32 * 0.9).cos(), Ink::rgb(200, 100, 40), Some(Ink::rgb(120, 60, 20)), k % 2 == 0);
            for y in 0..64 {
                for x in 0..64 {
                    let p = &px[(y * 64 + x) * 4..][..4];
                    let far = ((x as f32 - 31.5).powi(2) + (y as f32 - 31.5).powi(2)).sqrt() > 11.0;
                    assert!(!(far && p[3] > 0), "a pixel at {x},{y} away from the blade (angle {angle})");
                    assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "not premultiplied at {x},{y}: {p:?}");
                }
            }
        }
    }

    #[test]
    fn damage_joins_tiles_into_few_rectangles() {
        let mut t = Tiles::new(320, 320);
        for c in 2..6 {
            for r in 1..4 {
                t.on[(r * t.cols + c) as usize] = true;
            }
        }
        t.on[(8 * t.cols + 9) as usize] = true;
        let rects = t.rects(320, 320);
        assert_eq!(rects, vec![(64, 32, 128, 96), (288, 256, 32, 32)]);
        // The last column and row are cut to the buffer
        let t = Tiles { on: vec![true; 4], ..Tiles::new(40, 40) };
        assert_eq!(t.rects(40, 40), vec![(0, 0, 40, 40)]);
    }

    #[test]
    fn a_drift_stands_on_its_base() {
        let mut px = vec![0u8; 64 * 64 * 4];
        let mut c = Canvas::new(&mut px, 64, 64, 1.0);
        c.drift(0.0, 2.0, &[10.0; 33], 60.0, WHITE, WHITE);
        let a = |x: usize, y: usize| px[(y * 64 + x) * 4 + 3];
        assert!(a(20, 55) > 200, "inside the drift");
        assert_eq!(a(20, 45), 0, "above it");
        assert_eq!(a(20, 62), 0, "under its base");
    }
}
