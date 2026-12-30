//! A canvas the menu is painted on, premultiplied RGBA the GPU lays over the game's picture: panels with rounded corners, bars and text.
use ab_glyph::{point, Font, FontArc, GlyphId, PxScale, ScaleFont};

/// The subset of Source Han Sans Mido ships, under the SIL Open Font License (engine/vendor/LICENSE-menu-font),
/// for the letters the fonts of the system lack.
const FALLBACK: &[u8] = include_bytes!("../engine/vendor/menu-font.ttf");

/// The fonts the menu is written in, first found first, with serifs like the game's own menus.
/// A `fonts/menu.ttf` in the data folder goes before them. No font of the system is shipped, their licences do not allow it.
fn fonts(data: Option<&std::path::Path>) -> Vec<FontArc> {
    let windows = std::env::var_os("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts"));
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    paths.extend(data.map(|d| d.join("fonts/menu.ttf")));
    if let Some(dir) = &windows {
        paths.extend(["pala.ttf", "georgia.ttf", "constan.ttf", "segoeui.ttf", "arial.ttf"].map(|f| dir.join(f)));
    }
    paths.extend(
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
            "/usr/share/fonts/dejavu/DejaVuSerif.ttf",
            "/usr/share/fonts/noto/NotoSerif-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSerif-Regular.ttf",
            "/usr/share/fonts/liberation/LiberationSerif-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
            "/usr/share/fonts/TTF/DejaVuSerif.ttf",
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
        ]
        .map(std::path::PathBuf::from),
    );
    let mut fonts: Vec<FontArc> =
        paths.iter().filter_map(|p| std::fs::read(p).ok()).filter_map(|bytes| FontArc::try_from_vec(bytes).ok()).take(1).collect();
    fonts.push(FontArc::try_from_slice(FALLBACK).expect("the menu's font is a TrueType font"));
    fonts
}

pub type Rgba = [f32; 4];

/// A colour from 0-255 parts and an opacity.
pub const fn rgb(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    [r as f32 / 255., g as f32 / 255., b as f32 / 255., a]
}

pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// premultiplied RGBA
    pub pixels: Vec<u8>,
    fonts: Vec<FontArc>,
}

impl Canvas {
    #[cfg(test)]
    pub fn new() -> Canvas {
        Canvas::with_fonts(None)
    }

    /// A canvas that takes the menu's font from the data folder first, see fonts.
    pub fn with_fonts(data: Option<&std::path::Path>) -> Canvas {
        Canvas { width: 0, height: 0, pixels: Vec::new(), fonts: fonts(data) }
    }

    /// The font that has a letter, and its glyph there.
    fn glyph(&self, c: char) -> (&FontArc, GlyphId) {
        self.fonts
            .iter()
            .map(|font| (font, font.glyph_id(c)))
            .find(|(_, id)| id.0 != 0)
            .unwrap_or_else(|| (&self.fonts[0], self.fonts[0].glyph_id(c)))
    }

    /// Clears the canvas to transparent, at a size.
    pub fn clear(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.pixels.clear();
        self.pixels.resize((width * height * 4) as usize, 0);
    }

    /// Lays a colour over a pixel with a coverage, over what is there.
    fn blend(&mut self, x: i32, y: i32, color: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let a = (color[3] * coverage).clamp(0., 1.);
        if a <= 0. {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        let px = &mut self.pixels[i..i + 4];
        for c in 0..3 {
            let under = px[c] as f32 / 255.;
            px[c] = ((color[c] * a + under * (1. - a)) * 255.).round() as u8;
        }
        let under = px[3] as f32 / 255.;
        px[3] = ((a + under * (1. - a)) * 255.).round() as u8;
    }

    /// A rectangle with rounded corners, smoothed at its edges, filled with a colour from top to bottom.
    pub fn rounded(&mut self, (x, y, w, h): (f32, f32, f32, f32), radius: f32, top: Rgba, bottom: Rgba) {
        let (x0, y0) = (x.floor() as i32, y.floor() as i32);
        let (x1, y1) = ((x + w).ceil() as i32, (y + h).ceil() as i32);
        let r = radius.min(w / 2.).min(h / 2.);
        for py in y0..y1 {
            let t = ((py as f32 + 0.5 - y) / h).clamp(0., 1.);
            let color = [0, 1, 2, 3].map(|c| top[c] + (bottom[c] - top[c]) * t);
            for px in x0..x1 {
                // distance from the rounded rectangle's edge, negative inside
                let (cx, cy) = (px as f32 + 0.5 - (x + w / 2.), py as f32 + 0.5 - (y + h / 2.));
                let (qx, qy) = (cx.abs() - (w / 2. - r), cy.abs() - (h / 2. - r));
                let outside = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r;
                let coverage = (0.5 - outside).clamp(0., 1.);
                self.blend(px, py, color, coverage);
            }
        }
    }

    /// A bar that fades to nothing on its right, as the game's own selection bars do.
    pub fn bar(&mut self, (x, y, w, h): (f32, f32, f32, f32), left: Rgba, right: Rgba) {
        for py in y.floor() as i32..(y + h).ceil() as i32 {
            for px in x.floor() as i32..(x + w).ceil() as i32 {
                let t = ((px as f32 + 0.5 - x) / w).clamp(0., 1.);
                let color = [0, 1, 2, 3].map(|c| left[c] + (right[c] - left[c]) * t);
                self.blend(px, py, color, 1.);
            }
        }
    }

    /// A small triangle pointing right, or left, centred on a point, like the game's cursor.
    pub fn triangle(&mut self, (cx, cy): (f32, f32), size: f32, right: bool, color: Rgba) {
        let half = size / 2.;
        for py in (cy - half).floor() as i32..(cy + half).ceil() as i32 {
            for px in (cx - half).floor() as i32..(cx + half).ceil() as i32 {
                let (fx, fy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
                let along = if right { fx + half } else { half - fx };
                // inside while the distance from the middle line is under what the width allows there
                let room = half * (1. - along / size).max(0.);
                let coverage = ((room - fy.abs()) + 0.5).clamp(0., 1.) * (along >= 0. && along <= size) as u8 as f32;
                self.blend(px, py, color, coverage);
            }
        }
    }

    /// How wide text is at a size, in pixels.
    pub fn measure(&self, text: &str, size: f32) -> f32 {
        let scale = PxScale::from(size);
        let mut width = 0.;
        let mut last: Option<(usize, GlyphId)> = None;
        for c in text.chars() {
            let (font, id) = self.glyph(c);
            let which = self.fonts.iter().position(|f| std::ptr::eq(f, font)).unwrap_or(0);
            let font = font.as_scaled(scale);
            if let Some((_, last)) = last.filter(|(before, _)| *before == which) {
                width += font.kern(last, id);
            }
            width += font.h_advance(id);
            last = Some((which, id));
        }
        width
    }

    /// Text from a point on its baseline's left, at a size in pixels, and says how wide it was.
    pub fn text(&mut self, text: &str, (x, baseline): (f32, f32), size: f32, color: Rgba) -> f32 {
        let scale = PxScale::from(size);
        let mut caret = x;
        let mut last: Option<(usize, GlyphId)> = None;
        let mut coverage = Vec::new();
        for c in text.chars() {
            let (font, id) = self.glyph(c);
            let which = self.fonts.iter().position(|f| std::ptr::eq(f, font)).unwrap_or(0);
            let font = font.clone();
            let scaled = font.as_scaled(scale);
            if let Some((_, last)) = last.filter(|(before, _)| *before == which) {
                caret += scaled.kern(last, id);
            }
            let glyph = id.with_scale_and_position(scale, point(caret, baseline));
            caret += scaled.h_advance(id);
            last = Some((which, id));
            coverage.clear();
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|gx, gy, c| coverage.push((bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32, c)));
            }
            for &(px, py, c) in &coverage {
                self.blend(px, py, color, c);
            }
        }
        caret - x
    }

    /// Text centred on a point across, on a baseline.
    pub fn text_centered(&mut self, text: &str, (cx, baseline): (f32, f32), size: f32, color: Rgba) {
        let width = self.measure(text, size);
        self.text(text, (cx - width / 2., baseline), size, color);
    }

    /// Text that ends at a point across, on a baseline.
    pub fn text_right(&mut self, text: &str, (right, baseline): (f32, f32), size: f32, color: Rgba) {
        let width = self.measure(text, size);
        self.text(text, (right - width, baseline), size, color);
    }

    /// The pixel at a place, for tests.
    #[cfg(test)]
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_draws_ink_and_measures_what_it_draws() {
        let mut canvas = Canvas::new();
        canvas.clear(200, 40);
        let width = canvas.text("Options", (4., 30.), 24., rgb(255, 255, 255, 1.));
        assert!((width - canvas.measure("Options", 24.)).abs() < 0.01);
        assert!(width > 40. && width < 196.);
        assert!(canvas.pixels.chunks(4).any(|p| p[3] > 200), "some pixels are inked");
    }

    #[test]
    fn a_panel_is_premultiplied_and_rounded() {
        let mut canvas = Canvas::new();
        canvas.clear(100, 100);
        canvas.rounded((0., 0., 100., 100.), 20., rgb(200, 100, 50, 0.5), rgb(200, 100, 50, 0.5));
        let middle = canvas.at(50, 50);
        assert_eq!(middle[3], 128);
        assert!(middle[0] <= middle[3], "premultiplied {middle:?}");
        assert_eq!(canvas.at(0, 0)[3], 0, "the corner is rounded off");
    }
}
