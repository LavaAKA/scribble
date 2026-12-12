//! The panda mascot: one list of tilted ellipses, used both for the window icon pixels and for painting in the UI.

use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke};

const BLACK: Color32 = Color32::from_rgb(34, 33, 36);
const WHITE: Color32 = Color32::from_rgb(250, 247, 240);
const RIM: Color32 = Color32::from_rgb(112, 108, 112);
const BLUSH: Color32 = Color32::from_rgb(240, 180, 176);

/// (center x, center y, radius x, radius y, tilt in radians, color), in units of the face's half-width, back to front.
const FACE: [(f32, f32, f32, f32, f32, Color32); 20] = [
    (-0.62, -0.57, 0.33, 0.33, 0.0, RIM), // ears, rimmed so they show on a black sidebar
    (0.62, -0.57, 0.33, 0.33, 0.0, RIM),
    (-0.62, -0.57, 0.30, 0.30, 0.0, BLACK),
    (0.62, -0.57, 0.30, 0.30, 0.0, BLACK),
    (0.0, 0.10, 0.93, 0.82, 0.0, RIM), // head, a bit wider than tall
    (0.0, 0.10, 0.90, 0.79, 0.0, WHITE),
    (-0.39, 0.03, 0.20, 0.29, 0.65, BLACK), // eye patches droop outward, which is what makes it read as a panda
    (0.39, 0.03, 0.20, 0.29, -0.65, BLACK),
    (-0.34, -0.03, 0.085, 0.085, 0.0, WHITE), // eyes: ring, pupil, glint
    (0.34, -0.03, 0.085, 0.085, 0.0, WHITE),
    (-0.33, -0.02, 0.064, 0.064, 0.0, BLACK),
    (0.33, -0.02, 0.064, 0.064, 0.0, BLACK),
    (-0.355, -0.045, 0.024, 0.024, 0.0, WHITE),
    (0.305, -0.045, 0.024, 0.024, 0.0, WHITE),
    (-0.60, 0.40, 0.12, 0.07, 0.0, BLUSH), // cheeks
    (0.60, 0.40, 0.12, 0.07, 0.0, BLUSH),
    (0.0, 0.33, 0.14, 0.09, 0.0, BLACK), // nose, then a little split mouth
    (0.0, 0.45, 0.022, 0.07, 0.0, BLACK),
    (-0.08, 0.535, 0.10, 0.024, -0.45, BLACK),
    (0.08, 0.535, 0.10, 0.024, 0.45, BLACK),
];

pub fn paint(p: &Painter, center: Pos2, half: f32) {
    for (x, y, rx, ry, tilt, color) in FACE {
        let (sin, cos) = tilt.sin_cos();
        let points = (0..40)
            .map(|i| {
                let (s, c) = (i as f32 / 40.0 * std::f32::consts::TAU).sin_cos();
                let (dx, dy) = (rx * c, ry * s);
                center + vec2(x + dx * cos - dy * sin, y + dx * sin + dy * cos) * half
            })
            .collect();
        p.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
}

/// `n` x `n` RGBA pixels for the window / taskbar icon, smoothed with 4x4 samples per pixel.
pub fn rgba(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n * n * 4];
    let half = n as f32 / 2.0;
    let inside = |u: f32, v: f32| {
        FACE.iter().rev().find(|(x, y, rx, ry, tilt, _)| {
            let ((sin, cos), dx, dy) = (tilt.sin_cos(), u - x, v - y);
            ((dx * cos + dy * sin) / rx).powi(2) + ((dy * cos - dx * sin) / ry).powi(2) <= 1.0
        })
    };
    for py in 0..n {
        for px in 0..n {
            let (mut sum, mut hits) = ([0u32; 3], 0u32);
            for sub in 0..16 {
                let u = (px as f32 + (sub % 4) as f32 / 4.0 + 0.125 - half) / half;
                let v = (py as f32 + (sub / 4) as f32 / 4.0 + 0.125 - half) / half;
                if let Some(f) = inside(u, v) {
                    let c = f.5.to_array();
                    (0..3).for_each(|k| sum[k] += c[k] as u32);
                    hits += 1;
                }
            }
            if hits > 0 {
                let c = sum.map(|s| (s / hits) as u8);
                out[(py * n + px) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], (hits * 255 / 16) as u8]);
            }
        }
    }
    out
}

enum Piece {
    /// from, to, width
    Stem(Pos2, Pos2, f32),
    Leaf([Pos2; 4]),
}

/// A few stalks standing in the bottom-right corner of `area`. `zoom` scales the whole grove.
fn grove(area: Rect, zoom: f32) -> Vec<Piece> {
    let mut out = vec![];
    // (distance from the right edge, height as a share of the area, width, lean)
    for (from_right, share, width, lean) in [(34.0, 0.62, 9.0, -6.0), (62.0, 0.40, 7.0, 4.0), (16.0, 0.28, 6.0, 2.0)] {
        let height = (area.height() * share).min(420.0 * zoom);
        let base = pos2(area.right() - from_right * zoom, area.bottom());
        let at = |t: f32| base + vec2(lean * zoom * t, -height * t);
        let width = width * zoom;
        let joints = (height / (62.0 * zoom)).ceil().max(2.0) as usize;
        for i in 0..joints {
            let (a, b) = (at(i as f32 / joints as f32), at((i + 1) as f32 / joints as f32));
            out.push(Piece::Stem(a + vec2(0.0, -2.0 * zoom), b + vec2(0.0, 2.0 * zoom), width));
            out.push(Piece::Stem(b + vec2(-width * 0.75, 0.0), b + vec2(width * 0.75, 0.0), 2.0 * zoom));
            // a pair of leaves on every other joint, always pointing into the page
            if i % 2 == 1 || i + 1 == joints {
                for (dx, dy) in [(-30.0, -14.0), (-24.0, 9.0)] {
                    let d = vec2(dx, dy) * zoom;
                    let side = vec2(-dy, dx).normalized() * 4.5 * zoom;
                    out.push(Piece::Leaf([b, b + d * 0.5 + side, b + d, b + d * 0.5 - side]));
                }
            }
        }
    }
    out
}

/// Faint bamboo in the editor, painted before the text so words stay on top.
pub fn bamboo(p: &Painter, area: Rect, color: Color32) {
    let (stalk, leaf) = (color.gamma_multiply(0.16), color.gamma_multiply(0.20));
    for piece in grove(area, 1.0) {
        match piece {
            Piece::Stem(a, b, width) => {
                p.line_segment([a, b], Stroke::new(width, stalk));
            }
            Piece::Leaf(points) => {
                p.add(Shape::convex_polygon(points.to_vec(), leaf, Stroke::NONE));
            }
        }
    }
}

/// An opaque picture for the setup wizard, built up shape by shape with soft edges.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

impl Canvas {
    fn new(w: usize, h: usize, fill: [u8; 3]) -> Self {
        Self { w, h, px: vec![fill; w * h] }
    }

    /// Blend `color` wherever `inside` holds within `bounds`, using 4x4 samples per pixel.
    fn draw(&mut self, bounds: Rect, color: [u8; 3], alpha: f32, inside: impl Fn(Pos2) -> bool) {
        let clamp = |v: f32, max: usize| (v.max(0.0) as usize).min(max);
        for y in clamp(bounds.top().floor(), self.h)..clamp(bounds.bottom().ceil(), self.h) {
            for x in clamp(bounds.left().floor(), self.w)..clamp(bounds.right().ceil(), self.w) {
                let hits = (0..16).filter(|s| inside(pos2(x as f32 + (s % 4) as f32 / 4.0 + 0.125, y as f32 + (s / 4) as f32 / 4.0 + 0.125))).count();
                let a = alpha * hits as f32 / 16.0;
                let p = &mut self.px[y * self.w + x];
                for k in 0..3 {
                    p[k] = (p[k] as f32 + (color[k] as f32 - p[k] as f32) * a).round() as u8;
                }
            }
        }
    }

    fn bamboo(&mut self, color: [u8; 3], alpha: f32, zoom: f32) {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(self.w as f32, self.h as f32));
        for piece in grove(area, zoom) {
            match piece {
                Piece::Stem(a, b, width) => {
                    // distance to the line segment
                    let near = move |p: Pos2| {
                        let t = ((p - a).dot(b - a) / (b - a).length_sq()).clamp(0.0, 1.0);
                        p.distance(a + (b - a) * t) <= width / 2.0
                    };
                    self.draw(Rect::from_two_pos(a, b).expand(width), color, alpha, near);
                }
                Piece::Leaf(q) => {
                    let inside = move |p: Pos2| {
                        let turns: [bool; 4] = std::array::from_fn(|i| {
                            let (e, v) = (q[(i + 1) % 4] - q[i], p - q[i]);
                            e.x * v.y - e.y * v.x >= 0.0
                        });
                        turns.iter().all(|t| *t) || turns.iter().all(|t| !*t)
                    };
                    let bounds = q.iter().fold(Rect::NOTHING, |mut r, p| {
                        r.extend_with(*p);
                        r
                    });
                    self.draw(bounds, color, alpha, inside);
                }
            }
        }
    }

    fn face(&mut self, center: Pos2, half: f32) {
        for (x, y, rx, ry, tilt, color) in FACE {
            let (sin, cos) = tilt.sin_cos();
            let c = center + vec2(x, y) * half;
            let (rx, ry) = (rx * half, ry * half);
            let inside = move |p: Pos2| {
                let d = p - c;
                ((d.x * cos + d.y * sin) / rx).powi(2) + ((d.y * cos - d.x * sin) / ry).powi(2) <= 1.0
            };
            self.draw(Rect::from_center_size(c, vec2(1.0, 1.0) * rx.max(ry) * 2.0), [color.r(), color.g(), color.b()], 1.0, inside);
        }
    }

    /// A 24-bit `.bmp`.
    fn bmp(&self) -> Vec<u8> {
        let row = (self.w * 3).div_ceil(4) * 4;
        let size = 54 + row * self.h;
        let mut out = Vec::with_capacity(size);
        out.extend(b"BM");
        for v in [size as u32, 0, 54, 40, self.w as u32, self.h as u32, 1 | (24 << 16), 0, (row * self.h) as u32, 2835, 2835, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        for line in self.px.chunks_exact(self.w).rev() {
            let start = out.len();
            for [r, g, b] in line {
                out.extend([*b, *g, *r]);
            }
            out.resize(start + row, 0);
        }
        out
    }
}

/// The app's Panda theme colors, so the wizard matches it.
const PANEL: [u8; 3] = [16, 16, 17];
const LEAF_GREEN: [u8; 3] = [142, 196, 90];

/// Writes the icon and the three wizard pictures into `dir`.
pub fn write_installer_art(dir: &std::path::Path) -> std::io::Result<()> {
    // the tall picture on the welcome and finish pages
    let mut side = Canvas::new(328, 628, [30, 31, 32]);
    side.bamboo(LEAF_GREEN, 0.75, 1.7);
    side.face(pos2(152.0, 190.0), 118.0);
    // the corner badge on the other pages
    let mut small = Canvas::new(116, 116, PANEL);
    small.face(pos2(58.0, 60.0), 54.0);
    // the faint grove behind every page, like the editor
    let mut back = Canvas::new(1000, 720, PANEL);
    back.bamboo(LEAF_GREEN, 0.14, 1.5);
    std::fs::write(dir.join("scribble.ico"), ico(256))?;
    std::fs::write(dir.join("wizard-side.bmp"), side.bmp())?;
    std::fs::write(dir.join("wizard-small.bmp"), small.bmp())?;
    std::fs::write(dir.join("wizard-back.bmp"), back.bmp())
}

/// The same face as a `.ico` file, for the Start menu shortcut.
pub fn ico(n: usize) -> Vec<u8> {
    let px = rgba(n);
    let mask_row = n.div_ceil(32) * 4;
    let image = 40 + n * n * 4 + mask_row * n;
    let mut out = Vec::with_capacity(22 + image);
    // ICONDIR, then one ICONDIRENTRY (a size of 256 is written as 0)
    out.extend([0, 0, 1, 0, 1, 0, n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
    out.extend((image as u32).to_le_bytes());
    out.extend(22u32.to_le_bytes());
    // BITMAPINFOHEADER; the height counts the color and mask halves
    for v in [40u32, n as u32, 2 * n as u32, 1 | (32 << 16), 0, 0, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for row in px.chunks_exact(n * 4).rev() {
        for p in row.chunks_exact(4) {
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    out.resize(22 + image, 0); // empty AND mask: transparency comes from the alpha channel
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn installer_bitmaps_have_the_right_size_and_content() {
        let mut c = super::Canvas::new(5, 3, [1, 2, 3]);
        c.face(eframe::egui::pos2(2.0, 1.0), 0.1); // too small to cover a pixel fully
        let f = c.bmp();
        assert_eq!(&f[..2], b"BM");
        assert_eq!(f.len(), 54 + 16 * 3); // rows are padded to 4 bytes
        assert_eq!(u32::from_le_bytes(f[2..6].try_into().unwrap()) as usize, f.len());
        assert_eq!(&f[54..57], [3, 2, 1]); // blue, green, red
    }

    #[test]
    fn ico_header_matches_its_contents() {
        let f = super::ico(64);
        assert_eq!(f.len(), 22 + u32::from_le_bytes(f[14..18].try_into().unwrap()) as usize);
        assert_eq!(&f[..8], [0, 0, 1, 0, 1, 0, 64, 64]);
    }

    #[test]
    fn icon_has_a_white_face_dark_ears_and_clear_corners() {
        let px = super::rgba(64);
        let at = |x: usize, y: usize| &px[(y * 64 + x) * 4..][..4];
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(12, 14), [34, 33, 36, 255]);
        assert_eq!(at(32, 18), [250, 247, 240, 255]);
    }
}
