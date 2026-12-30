//! One screen. What the game splits over its two screens is put together in one picture, a different way for each kind of scene:
//!
//! - a fight: the top screen, with the wheel of cards cut out of its black background and laid in a corner, while the cards are of use;
//! - the story: the top screen alone, since the bottom one only has the map, dimmed;
//! - the map: the top screen, with the map as a panel beside the character and over what they say;
//! - the menus and the title: both screens side by side on one background, which goes on from their edges.
//!
//! The scene is told from the pictures themselves, by the few colours each kind always has, so it needs nothing from the game's code.
//! A click on what comes from the bottom screen is a touch of the stylus at the same place.
use rayon::prelude::*;
use std::time::Instant;

/// The screens of the console, in their own pixels.
pub const BOTTOM: (u32, u32) = (320, 240);
pub const TOP: (u32, u32) = (400, 240);
/// The shape of the top screen, and the widest one for the pages made of both screens.
pub const ASPECT: f32 = 5. / 3.;
pub const WIDE: f32 = 16. / 9.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Shown while the cards are of use: not with an empty deck, and not while someone talks.
    Auto,
    Always,
    Hidden,
}

impl Mode {
    pub fn parse(text: &str) -> Option<Mode> {
        match text {
            "auto" => Some(Mode::Auto),
            "always" => Some(Mode::Always),
            "hidden" => Some(Mode::Hidden),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Always => "always",
            Mode::Hidden => "hidden",
        }
    }
}

/// Which corner of the picture the card sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    BottomRight,
    BottomLeft,
    TopLeft,
    TopRight,
}

impl Corner {
    pub fn parse(text: &str) -> Option<Corner> {
        match text {
            "bottom-right" => Some(Corner::BottomRight),
            "bottom-left" => Some(Corner::BottomLeft),
            "top-left" => Some(Corner::TopLeft),
            "top-right" => Some(Corner::TopRight),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn next(self) -> Corner {
        match self {
            Corner::BottomRight => Corner::BottomLeft,
            Corner::BottomLeft => Corner::TopLeft,
            Corner::TopLeft => Corner::TopRight,
            Corner::TopRight => Corner::BottomRight,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Corner::BottomRight => "bottom-right",
            Corner::BottomLeft => "bottom-left",
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
        }
    }
}

/// How long fading in and out takes, in seconds.
const FADE_IN: f32 = 0.15;
const FADE_OUT: f32 = 0.25;
/// How long the title's picture takes to make room for its menu, in seconds.
const MOVE: f32 = 0.35;
/// The wheel's height, as a share of the picture's, unless the player chose another, see Panel::size.
pub const HEIGHT: f32 = 0.42;
/// The gap between the wheel and the picture's edges, as a share of the picture's height.
const MARGIN: f32 = 0.02;
/// The gap under it when the lessons have a note there.
const RAISED: f32 = 0.125;
/// The rounding of the map's corners and the reach of its shadow, as shares of its height.
const RADIUS: f32 = 0.05;
const SHADOW: f32 = 0.05;
/// The map's border, the orange of the frame around what the characters say.
const BORDER: [f32; 3] = [1., 0.67, 0.4];

/// A rectangle in output pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    fn between(self, to: Rect, t: f32) -> Rect {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Rect { x: mix(self.x, to.x), y: mix(self.y, to.y), w: mix(self.w, to.w), h: mix(self.h, to.h) }
    }
}

/// What the game is showing, which decides how its screens go together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// Only the top screen matters: the story, the loading screens, the videos.
    Top,
    Battle,
    Map,
    /// The title, the menus, and any page that is not told apart, so nothing the game shows is ever missing.
    /// While the bottom screen has nothing on it the top one fills the picture, and it makes room once there is something.
    Pages { both: bool },
    Deck,
}

/// A screen's picture at the console's own size, which the scene is told from.
pub struct Native {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

impl Native {
    /// From an upright RGBA picture at any scale, each pixel the mean of up to 3 x 3 of the picture's.
    fn new(pixels: &[u8], w: u32, h: u32, (nw, nh): (u32, u32)) -> Native {
        let (sx, sy) = ((w / nw).max(1), (h / nh).max(1));
        let step = |scale: u32| (scale / 3).max(1) as usize;
        let mut px = vec![[0u8; 3]; (nw * nh) as usize];
        px.par_chunks_mut(nw as usize).enumerate().for_each(|(y, row)| {
            for (x, out) in row.iter_mut().enumerate() {
                let (mut sum, mut count) = ([0u32; 3], 0);
                for yy in (0..sy).step_by(step(sy)) {
                    for xx in (0..sx).step_by(step(sx)) {
                        let i = (((y as u32 * sy + yy) * w + x as u32 * sx + xx) * 4) as usize;
                        for c in 0..3 {
                            sum[c] += pixels[i + c] as u32;
                        }
                        count += 1;
                    }
                }
                *out = sum.map(|s| (s / count) as u8);
            }
        });
        Native { w: nw as usize, h: nh as usize, px }
    }

    fn at(&self, x: usize, y: usize) -> [i32; 3] {
        self.px[y * self.w + x].map(i32::from)
    }

    /// The share of the pixels of a part of the picture that are as asked.
    fn share(&self, xs: std::ops::Range<usize>, ys: std::ops::Range<usize>, is: impl Fn([i32; 3]) -> bool) -> f32 {
        let count = (xs.len() * ys.len()) as f32;
        let mut found = 0;
        for y in ys {
            found += xs.clone().filter(|&x| is(self.at(x, y))).count();
        }
        found as f32 / count
    }

    fn whole(&self, is: impl Fn([i32; 3]) -> bool) -> f32 {
        self.share(0..self.w, 0..self.h, is)
    }

    fn hash(&self) -> u64 {
        self.px.iter().fold(0xCBF2_9CE4_8422_2325u64, |hash, p| (hash ^ (p[0] as u64 | (p[1] as u64) << 8 | (p[2] as u64) << 16)).wrapping_mul(0x0100_0000_01B3))
    }
}

fn max(p: [i32; 3]) -> i32 {
    p[0].max(p[1]).max(p[2])
}

/// How bright the map is, 1 when it is there to choose a place on, near a third behind the story. None when it is not the map.
/// The names of its places are on plates of one colour, which nothing else has at all four of these places.
fn map_light(bottom: &Native) -> Option<f32> {
    let plates = [(6..100, 92..108), (6..96, 203..218), (108..200, 208..223), (212..308, 78..94)];
    let mut light = 0f32;
    for (xs, ys) in plates {
        let mut greens = Vec::new();
        for y in ys.clone() {
            for x in xs.clone() {
                let [r, g, b] = bottom.at(x, y);
                // the plates are (61, 187, 204), however dimmed
                if g > 24 && (r * 100 - g * 33).abs() < g * 7 && (b * 100 - g * 109).abs() < g * 8 {
                    greens.push(g);
                }
            }
        }
        // the Japanese names fill their plates more, the school's leaves a quarter of its own
        if greens.len() < xs.len() * ys.len() / 7 {
            return None;
        }
        greens.sort_unstable();
        light = light.max(greens[greens.len() / 2] as f32 / 187.);
    }
    Some(light)
}

/// The wheel of cards: black where the pages have their colours, and an arrow for L and for R in its corners.
fn is_wheel(bottom: &Native) -> bool {
    let black = [(60, 6), (110, 5), (160, 5), (210, 5), (260, 8)].iter().all(|&(x, y)| max(bottom.at(x, y)) < 16);
    let arrow = |xs| bottom.share(xs, 3..36, |[r, g, b]| b > r + 60 && g > r + 40) > 0.12;
    black && arrow(4..28) && arrow(292..316)
}

/// The purple strip in the bottom right corner, with what a button does.
fn has_strip(bottom: &Native) -> bool {
    // over and under the words
    let purple = |[r, g, b]: [i32; 3]| b > 40 && b * 100 > r * 104 && r * 10 > g * 13;
    bottom.share(312..320, 220..224, purple) > 0.7 && bottom.share(312..320, 236..239, purple) > 0.7
}

/// A purple strip with what START does, in a bottom corner of the fight: on the left once the fight is over, on the right in the lessons.
fn has_note(top: &Native, x: usize) -> bool {
    top.share(x..x + 6, 218..230, |[r, g, b]| b > 200 && b - r > 25 && r - g > 50) > 0.6
}

/// The colours the pages have behind what is on them: teal, or the title's sky and clouds.
fn is_back([r, g, b]: [i32; 3]) -> bool {
    g > 8 && b * 10 >= g * 9 && (r * 10 < g * 7 || g > 200 && g >= r && b > r + 5)
}

/// How far each edge of a page is from what is on it, left, right, top and bottom, in its pixels up to 40.
/// A few specks of light do not count. A page of some other colour has none.
fn margins(page: &Native) -> [f32; 4] {
    let clear = |xs: std::ops::Range<usize>, ys| page.share(xs, ys, is_back) > 0.93;
    let count = |clear: &dyn Fn(usize) -> bool| (0..40).take_while(|&k| clear(k)).count() as f32;
    let (w, h) = (page.w, page.h);
    [
        count(&|k| clear(k..k + 1, 0..h)),
        count(&|k| clear(w - 1 - k..w - k, 0..h)),
        count(&|k| clear(0..w, k..k + 1)),
        count(&|k| clear(0..w, h - 1 - k..h - k)),
    ]
}

/// Someone talks: the orange frame of the box at both of its ends.
fn is_talking(top: &Native) -> bool {
    let orange = |xs| top.share(xs, 150..236, |[r, g, b]| r > 220 && (g - 165).abs() < 40 && b < 150 && r - b > 90) > 0.2;
    orange(0..20) && orange(380..400)
}

fn scene(bottom: &Native) -> Scene {
    let light = bottom.px.iter().map(|&p| max(p.map(i32::from))).max().unwrap_or(0);
    if let Some(light) = map_light(bottom) {
        return if light > 0.6 { Scene::Map } else { Scene::Top };
    }
    let strip = has_strip(bottom);
    if is_wheel(bottom) {
        return if strip { Scene::Deck } else { Scene::Battle };
    }
    if light < 24 || bottom.whole(|p| max(p) > 20) < 0.005 {
        return Scene::Top;
    }
    let middle = bottom.at(160, 120);
    let flat = bottom.whole(|p| (0..3).all(|c| (p[c] - middle[c]).abs() < 14)) > 0.997;
    let corners = [(110, 5), (160, 5), (210, 5)].map(|(x, y)| bottom.at(x, y));
    if strip && corners.iter().all(|&p| max(p) < 16) {
        // the deck's page before its cards come up
        return Scene::Deck;
    }
    // the sky of the title is a purer blue than the pages' teal
    if corners.iter().filter(|[_, g, b]| b * 10 > g * 14 && *b > 24).count() >= 2 {
        let dark = light * 100 / 255;
        return Scene::Pages { both: bottom.whole(|p| max(p) < dark) > 0.004 };
    }
    Scene::Pages { both: !flat }
}

/// The wheel cut out of the bottom screen: for each of its pixels, how much of its colour shows and how much it covers.
/// The background is what is black or grey and reached from the edges, so a card's own black, inside its frame, stays.
/// The pink and blue lights over that background only cover as much as they shine.
fn cut_out(bottom: &Native) -> Vec<[f32; 2]> {
    #[derive(Clone, Copy, PartialEq)]
    enum Part {
        Solid,
        Back,
        Light,
    }
    let (w, h) = (bottom.w, bottom.h);
    // a light can lie over a card, whose black must not be taken for the background, but not in the corner with the strip of the deck's page
    let strip = |i: usize| i % w >= 215 && i / w >= 218;
    let kind = |i: usize, from: Part| -> Part {
        let [r, g, b] = bottom.px[i].map(i32::from);
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        if high - low < 14 && high < 150 && (from != Part::Light || strip(i)) {
            Part::Back
        } else if (r - g > 25 && b - g > 15) || (b - r > 25 && g - r > 15) || (high < 60 && b > g && high - low >= 5) {
            Part::Light
        } else {
            Part::Solid
        }
    };
    let mut parts = vec![Part::Solid; w * h];
    let mut open = Vec::new();
    let visit = |i: usize, from: Part, parts: &mut Vec<Part>, open: &mut Vec<usize>| {
        if parts[i] == Part::Solid {
            let part = kind(i, from);
            if part != Part::Solid {
                parts[i] = part;
                open.push(i);
            }
        }
    };
    for x in 0..w {
        visit(x, Part::Back, &mut parts, &mut open);
        visit((h - 1) * w + x, Part::Back, &mut parts, &mut open);
    }
    for y in 0..h {
        visit(y * w, Part::Back, &mut parts, &mut open);
        visit(y * w + w - 1, Part::Back, &mut parts, &mut open);
    }
    while let Some(i) = open.pop() {
        let from = parts[i];
        let (x, y) = (i % w, i / w);
        if x > 0 {
            visit(i - 1, from, &mut parts, &mut open);
        }
        if x + 1 < w {
            visit(i + 1, from, &mut parts, &mut open);
        }
        if y > 0 {
            visit(i - w, from, &mut parts, &mut open);
        }
        if y + 1 < h {
            visit(i + w, from, &mut parts, &mut open);
        }
    }
    parts
        .iter()
        .zip(&bottom.px)
        .map(|(part, p)| match part {
            Part::Solid => [1., 1.],
            Part::Back => [0., 0.],
            Part::Light => [1., p[0].max(p[1]).max(p[2]) as f32 / 255.],
        })
        .collect()
}

/// Whether the wheel holds any card. The frames of cards are brown, the places with none have no brown at all.
fn has_cards(bottom: &Native) -> bool {
    bottom.whole(|[_, g, b]| g - b >= 12) > 0.004
}

/// A picture kept for composing, upright RGBA.
#[derive(Default)]
struct Picture {
    pixels: Vec<u8>,
    w: u32,
    h: u32,
}

impl Picture {
    fn set(&mut self, pixels: &[u8], w: u32, h: u32) {
        self.pixels.clear();
        self.pixels.extend_from_slice(&pixels[..(w * h * 4) as usize]);
        (self.w, self.h) = (w, h);
    }
}

/// The background of the pages made of both screens, on a coarse grid: the colours at the screens' edges, spread smoothly over the rest.
const GRID: (usize, usize) = (64, 36);

pub struct Panel {
    pub mode: Mode,
    pub corner: Corner,
    /// The wheel's height, as a share of the picture's.
    pub size: f32,
    pub scene: Scene,
    top: Picture,
    seen: u64,
    /// The player's choices the last picture was made with.
    made_with: (Mode, Corner, f32),
    /// Whether the scene's part of the bottom screen is of use now.
    wanted: bool,
    opacity: f32,
    /// How far the title's picture has made room for the menu, 0 to 1.
    moved: f32,
    /// The margins of the two screens, which settle over a few frames, see margins.
    clear: [[f32; 4]; 2],
    last_tick: Option<Instant>,
    /// Where the bottom screen is in the output, for the mouse.
    card: Rect,
    view: Rect,
    canvas: Vec<u8>,
    canvas_size: (u32, u32),
    offset: (f32, f32),
    back: Vec<[f32; 3]>,
    back_light: f32,
    /// Counts the changes of the canvas, for the GPU to upload it only then.
    pub revision: u64,
}

impl Panel {
    pub fn new(mode: Mode, corner: Corner) -> Panel {
        Panel {
            mode,
            corner,
            size: HEIGHT,
            scene: Scene::Top,
            top: Picture::default(),
            seen: 0,
            made_with: (mode, corner, HEIGHT),
            wanted: false,
            opacity: 0.,
            moved: 0.,
            clear: [[0.; 4]; 2],
            last_tick: None,
            card: Rect::default(),
            view: Rect::default(),
            canvas: Vec::new(),
            canvas_size: (0, 0),
            offset: (0., 0.),
            back: vec![[0.; 3]; GRID.0 * GRID.1],
            back_light: 0.,
            revision: 0,
        }
    }

    /// The widest shape the scene's picture can take. The pages have room for both screens, the others are the top screen's.
    pub fn aspect(&self) -> f32 {
        if self.covers() {
            WIDE
        } else {
            ASPECT
        }
    }

    /// Whether the canvas is the whole picture, both screens in it.
    fn covers(&self) -> bool {
        matches!(self.scene, Scene::Pages { .. } | Scene::Deck)
    }

    /// Where the wheel goes over a picture at `view`, in output pixels, higher when there is a note under it.
    pub fn place(view: Rect, corner: Corner, size: f32, raised: bool) -> Rect {
        let h = (view.h * size).round();
        let w = (h * BOTTOM.0 as f32 / BOTTOM.1 as f32).round();
        let margin = (view.h * MARGIN).round();
        let (left, top) = ((view.x + margin).round(), (view.y + margin).round());
        let below = if raised { (view.h * RAISED).round() } else { margin };
        let (right, bottom) = ((view.x + view.w - w - margin).round(), (view.y + view.h - h - below).round());
        let (x, y) = match corner {
            Corner::BottomRight => (right, bottom),
            Corner::BottomLeft => (left, bottom),
            Corner::TopLeft => (left, top),
            Corner::TopRight => (right, top),
        };
        Rect { x, y, w, h }
    }

    /// Where the map goes: beside the character on the left, over the box with what they say.
    fn place_map(view: Rect) -> Rect {
        let unit = view.h / 240.;
        let h = (142. * unit).round();
        let w = (h * 4. / 3.).round();
        Rect { x: (view.x + view.w - w - 6. * unit).round(), y: (view.y + 4. * unit).round(), w, h }
    }

    /// Where the two screens go on a page made of both, side by side in the middle.
    fn place_pages(view: Rect, scene: Scene) -> (Rect, Rect) {
        let (a, b) = if scene == Scene::Deck { (0.6, 0.53) } else { (0.56, 0.66) };
        // sized for a picture 427 of the console's pixels wide, smaller on a narrower one
        let unit = view.h / 240. * (view.w / view.h / WIDE).min(1.);
        let (tw, th, bw, bh) = (400. * a * unit, 240. * a * unit, 320. * b * unit, 240. * b * unit);
        // the menus' backgrounds go over into each other, the deck's wheel keeps clear of the list
        let overlap = if scene == Scene::Deck { -4. } else { 12. } * unit;
        let left = view.x + (view.w - tw - bw + overlap) / 2.;
        let middle = view.y + view.h / 2.;
        (Rect { x: left, y: middle - th / 2., w: tw, h: th }, Rect { x: left + tw - overlap, y: middle - bh / 2., w: bw, h: bh })
    }

    /// Whether the picture has to be made again even from the same screens: it is moving, or its place or size has changed.
    pub fn unsettled(&self, view: Rect) -> bool {
        let moving = matches!(self.scene, Scene::Pages { both } if self.moved != both as u8 as f32);
        moving || view != self.view || self.seen == 0 || (self.mode, self.corner, self.size) != self.made_with
    }

    /// Takes the top screen's newest picture, upright RGBA at any scale, for the next update.
    pub fn take_top(&mut self, pixels: &[u8], w: u32, h: u32) {
        if w > 0 && h > 0 && pixels.len() >= (w * h * 4) as usize {
            self.top.set(pixels, w, h);
        }
    }

    /// Takes the bottom screen's picture of the same time, and the picture's place in the output.
    /// Returns whether the canvas changed.
    pub fn update(&mut self, bottom: Option<(&[u8], u32, u32)>, view: Rect, now: Instant) -> bool {
        let elapsed = self.last_tick.map_or(0., |then| now.saturating_duration_since(then).as_secs_f32()).min(0.25);
        self.last_tick = Some(now);
        let mut dirty = false;
        if let Some((pixels, w, h)) = bottom.filter(|(pixels, w, h)| *w > 0 && *h > 0 && self.top.w > 0 && pixels.len() >= (*w * *h * 4) as usize) {
            let top = Native::new(&self.top.pixels, self.top.w, self.top.h, TOP);
            let low = Native::new(pixels, w, h, BOTTOM);
            let was = self.scene;
            self.made_with = (self.mode, self.corner, self.size);
            let now_is = scene(&low);
            if now_is != was {
                log::info!("scene: {was:?} to {now_is:?}");
                if now_is == Scene::Top && matches!(was, Scene::Battle | Scene::Map) {
                    // what is there fades away as it was
                } else {
                    self.opacity = 0.;
                }
                let steady = |scene| matches!(scene, Scene::Pages { .. });
                if steady(now_is) && !steady(was) {
                    self.moved = (now_is == Scene::Pages { both: true }) as u8 as f32;
                    self.clear = [margins(&top), margins(&low)];
                }
            }
            self.scene = now_is;
            self.wanted = match self.scene {
                Scene::Top => false,
                Scene::Battle => match self.mode {
                    Mode::Hidden => false,
                    // the fight is over
                    _ if has_note(&top, 4) => false,
                    Mode::Always => true,
                    Mode::Auto => has_cards(&low) && !is_talking(&top),
                },
                _ => true,
            };
            let moved = self.moved;
            let raised = self.scene == Scene::Battle && has_note(&top, 392);
            if let Scene::Pages { both } = self.scene {
                let step = elapsed / MOVE;
                self.moved = if both { (self.moved + step).min(1.) } else { (self.moved - step).max(0.) };
            }
            // the same pictures in the same place are drawn once
            let settings = (self.size.to_bits() as u64) << 8 | (self.corner as u64) << 1 | raised as u64;
            let seen = top.hash().rotate_left(17) ^ low.hash() ^ settings.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            if seen != self.seen || view != self.view || was != self.scene || moved != self.moved {
                self.seen = seen;
                self.view = view;
                dirty = match self.scene {
                    Scene::Top => false,
                    // what is hidden need not be drawn
                    Scene::Battle if !self.wanted => false,
                    Scene::Battle => {
                        self.draw_wheel(pixels, w, h, &low, view, raised);
                        true
                    }
                    Scene::Map => {
                        self.draw_map(pixels, w, h, view);
                        true
                    }
                    _ => {
                        self.draw_pages(pixels, w, h, &top, &low, view);
                        true
                    }
                };
                if self.scene == Scene::Battle && !self.wanted {
                    // drawn again once it is of use, even if nothing has changed by then
                    self.seen = 1;
                }
            }
        }
        // the pages are the picture itself, the rest fades, by the wall clock
        self.opacity = if self.covers() {
            1.
        } else if self.wanted {
            (self.opacity + elapsed / FADE_IN).min(1.)
        } else {
            (self.opacity - elapsed / FADE_OUT).max(0.)
        };
        if dirty {
            self.revision = self.revision.wrapping_add(1);
        }
        dirty
    }

    /// Whether anything is laid over the top screen.
    pub fn visible(&self) -> bool {
        self.opacity > 0.01 && !self.canvas.is_empty()
    }

    /// Whether the canvas leaves room for a note over the picture.
    pub fn leaves_room(&self) -> bool {
        !self.visible()
    }

    /// The canvas's opacity, eased so the fade looks even.
    pub fn opacity(&self) -> f32 {
        let t = self.opacity;
        t * t * (3. - 2. * t)
    }

    /// The premultiplied RGBA canvas, its size and its place in the output.
    pub fn canvas(&self) -> (&[u8], (u32, u32), (f32, f32)) {
        (&self.canvas, self.canvas_size, self.offset)
    }

    /// The touch of the stylus a pointer over the bottom screen's part stands for, in the bottom screen's pixels.
    pub fn touch(&self, pointer: (f32, f32)) -> Option<(u16, u16)> {
        if !self.visible() || !self.wanted || !self.card.contains(pointer) {
            return None;
        }
        let x = ((pointer.0 - self.card.x) / self.card.w * BOTTOM.0 as f32) as u16;
        let y = ((pointer.1 - self.card.y) / self.card.h * BOTTOM.1 as f32) as u16;
        Some((x.min(BOTTOM.0 as u16 - 1), y.min(BOTTOM.1 as u16 - 1)))
    }

    /// Sizes the canvas to a part of the output.
    fn room(&mut self, x: f32, y: f32, w: f32, h: f32) -> usize {
        let (w, h) = (w.round().max(1.) as u32, h.round().max(1.) as u32);
        self.canvas_size = (w, h);
        self.offset = (x.round(), y.round());
        self.canvas.resize((w * h * 4) as usize, 0);
        w as usize * 4
    }

    fn draw_wheel(&mut self, pixels: &[u8], w: u32, h: u32, low: &Native, view: Rect, raised: bool) {
        let card = Panel::place(view, self.corner, self.size, raised);
        self.card = card;
        let cut = cut_out(low);
        let shade = blurred(&cut, low.w, low.h, 4);
        let reach = (card.h * 0.03).ceil();
        let row = self.room(card.x - reach, card.y - reach, card.w + 2. * reach, card.h + 2. * reach);
        self.canvas.par_chunks_mut(row).enumerate().for_each(|(y, line)| {
            let v = (y as f32 + 0.5 - reach) / card.h;
            for (x, out) in line.chunks_exact_mut(4).enumerate() {
                let u = (x as f32 + 0.5 - reach) / card.w;
                let [shows, covers] = spread(&cut, low.w, low.h, u, v);
                // a soft shadow keeps the cards apart from a bright background
                let [shadow] = spread(&shade, low.w, low.h, u - 0.004, v - 0.008);
                let alpha = covers + shadow * 0.5 * (1. - covers);
                let color = if shows > 0. { sample(pixels, w, h, u, v) } else { [0.; 3] };
                put(out, color.map(|c| (c * shows).min(alpha)), alpha);
            }
        });
    }

    fn draw_map(&mut self, pixels: &[u8], w: u32, h: u32, view: Rect) {
        let card = Panel::place_map(view);
        self.card = card;
        let reach = (card.h * SHADOW).ceil();
        let row = self.room(card.x - reach, card.y - reach, card.w + 2. * reach, card.h + 2. * reach);
        let border = (card.h / 70.).max(1.);
        let radius = card.h * RADIUS;
        let (half_w, half_h) = (card.w / 2., card.h / 2.);
        self.canvas.par_chunks_mut(row).enumerate().for_each(|(y, line)| {
            for (x, out) in line.chunks_exact_mut(4).enumerate() {
                let (px, py) = (x as f32 + 0.5 - reach - half_w, y as f32 + 0.5 - reach - half_h);
                // the distance from the rounded edge, negative inside
                let (qx, qy) = (px.abs() - (half_w - radius), py.abs() - (half_h - radius));
                let distance = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - radius;
                let inside = (0.5 - distance).clamp(0., 1.);
                let shadow = 0.45 * (1. - (distance.max(0.) / reach).min(1.)).powi(2);
                let edge = (0.5 + distance + border).clamp(0., 1.);
                let color = if inside > 0. { sample(pixels, w, h, (px + half_w) / card.w, (py + half_h) / card.h) } else { [0.; 3] };
                let color = [0, 1, 2].map(|i| (color[i] * (1. - edge) + BORDER[i] * edge) * inside);
                put(out, color, inside + shadow * (1. - inside));
            }
        });
    }

    fn draw_pages(&mut self, pixels: &[u8], w: u32, h: u32, top: &Native, low: &Native, view: Rect) {
        let deck = self.scene == Scene::Deck;
        let (mut a, b) = Panel::place_pages(view, self.scene);
        let (mut apart, mut shows) = (1., 1.);
        if !deck {
            // with nothing beside it the top screen fills the picture, and goes over its edges to keep its shape
            let full = Rect { x: view.x, y: view.y + view.h / 2. - view.w * 0.3, w: view.w, h: view.w * 0.6 };
            apart = smooth(self.moved);
            a = full.between(a, apart);
            // what was beside it comes once there is room
            shows = smooth(self.moved * 2.5 - 1.5);
        }
        for (clear, page) in self.clear.iter_mut().zip([top, low]) {
            let to = margins(page);
            for i in 0..4 {
                clear[i] += (to[i] - clear[i]) * 0.2;
            }
        }
        self.card = b;
        // from here on in the canvas's own pixels
        let inside = |r: Rect| Rect { x: r.x - view.x, y: r.y - view.y, ..r };
        let (a, b) = (inside(a), inside(b));
        self.spread_background(top, (!deck && shows > 0.).then_some(low), a, b, view);
        let row = self.room(view.x, view.y, view.w, view.h);
        let cut = if deck { cut_out(low) } else { Vec::new() };
        // each edge goes over into the background as softly as what is near it allows
        let unit = view.h / 240.;
        let soft = |clear: [f32; 4], r: Rect, height: f32| clear.map(|c| (c * 0.9 * r.h / height).clamp(3. * unit, 24. * unit));
        let (soft_a, soft_b) = (soft(self.clear[0], a, 240.), soft(self.clear[1], b, 240.));
        let (picture, back) = (&self.top, &self.back);
        let (wide, high) = (self.canvas_size.0 as usize, self.canvas_size.1 as usize);
        // where each column and row of the canvas falls in each screen and in the background, found once
        let top_x = Axis::new(wide, a.x, a.w, picture.w as usize, soft_a[0], soft_a[1]);
        let top_y = Axis::new(high, a.y, a.h, picture.h as usize, soft_a[2], soft_a[3]);
        let low_x = Axis::new(wide, b.x, b.w, w as usize, soft_b[0], soft_b[1]);
        let low_y = Axis::new(high, b.y, b.h, h as usize, soft_b[2], soft_b[3]);
        let back_x = Axis::new(wide, 0., view.w, GRID.0, 0., 0.);
        let back_y = Axis::new(high, 0., view.h, GRID.1, 0., 0.);
        let filled = apart < 0.001;
        let shows = (shows * 256.) as u32;
        self.canvas.par_chunks_mut(row).enumerate().for_each(|(y, line)| {
            let (ty, ly, by) = (&top_y.0[y], &low_y.0[y], &back_y.0[y]);
            let behind: Vec<u32> = (0..GRID.0)
                .map(|x| {
                    let (p, q) = (back[by.first * GRID.0 + x], back[by.second * GRID.0 + x]);
                    let part = by.part as f32 / 256.;
                    let [r, g, b] = [0, 1, 2].map(|c| ((p[c] + (q[c] - p[c]) * part) * 255. + 0.5) as u32);
                    r | g << 8 | b << 16
                })
                .collect();
            let v = (y as f32 + 0.5 - b.y) / b.h;
            for (x, out) in line.chunks_exact_mut(4).enumerate() {
                let (tx, lx, bx) = (&top_x.0[x], &low_x.0[x], &back_x.0[x]);
                let over_top = if filled { 256 } else { tx.edge * ty.edge >> 8 };
                let over_low = (lx.edge * ly.edge >> 8) * shows >> 8;
                let mut color = 0;
                if over_top < 256 && (over_low < 256 || deck) {
                    color = mix(behind[bx.first], behind[bx.second], bx.part);
                }
                if over_top > 0 && (over_low < 256 || deck) {
                    color = mix(color, texel(&picture.pixels, picture.w as usize, tx, ty), over_top);
                }
                if over_low > 0 {
                    let c = texel(pixels, w as usize, lx, ly);
                    color = if deck {
                        let [share, cover] = spread(&cut, BOTTOM.0 as usize, BOTTOM.1 as usize, (x as f32 + 0.5 - b.x) / b.w, v);
                        // black with nothing of the wheel, so the colours add up
                        let (under, over) = (mix(color, 0, (cover * 256.) as u32), mix(0, c, (share * 256.) as u32));
                        let add = |shift: u32| ((under >> shift & 255) + (over >> shift & 255)).min(255) << shift;
                        add(0) | add(8) | add(16)
                    } else {
                        mix(color, c, over_low)
                    };
                }
                out.copy_from_slice(&(color | 255 << 24).to_le_bytes());
            }
        });
    }

    /// Finds the background's colours around the screens: theirs where they are, and between and around them the smooth surface that joins their edges.
    fn spread_background(&mut self, top: &Native, low: Option<&Native>, a: Rect, b: Rect, view: Rect) {
        let (cw, ch) = (view.w / GRID.0 as f32, view.h / GRID.1 as f32);
        let mut fixed = vec![false; GRID.0 * GRID.1];
        let mut light = 0.;
        // a page of another colour, such as the makers' logos on white, is taken as it is
        let plain = top.whole(is_back) < 0.15;
        for gy in 0..GRID.1 {
            for gx in 0..GRID.0 {
                let (x, y) = (gx as f32 * cw, gy as f32 * ch);
                for (picture, r) in low.map(|low| (low, b)).into_iter().chain([(top, a)]) {
                    if x < r.x || y < r.y || x + cw > r.x + r.w || y + ch > r.y + r.h {
                        continue;
                    }
                    let across = |v: f32, n: usize| ((v * n as f32) as usize).min(n - 1);
                    let (x0, x1) = (across((x - r.x) / r.w, picture.w), across((x + cw - r.x) / r.w, picture.w));
                    let (y0, y1) = (across((y - r.y) / r.h, picture.h), across((y + ch - r.y) / r.h, picture.h));
                    let (mut sum, mut behind) = ([0i32; 3], 0);
                    for py in y0..=y1 {
                        for px in x0..=x1 {
                            let p = picture.at(px, py);
                            behind += (plain || is_back(p)) as i32;
                            for c in 0..3 {
                                sum[c] += p[c];
                            }
                        }
                    }
                    let count = ((x1 - x0 + 1) * (y1 - y0 + 1)) as i32;
                    // what is on the page does not colour what is around it
                    if behind * 10 < count * 9 {
                        break;
                    }
                    let count = count as f32 * 255.;
                    let i = gy * GRID.0 + gx;
                    self.back[i] = sum.map(|s| s as f32 / count);
                    light += self.back[i].iter().sum::<f32>();
                    fixed[i] = true;
                    break;
                }
            }
        }
        // the surface starts from the last one, as bright as the screens are now, so it follows a fade at once
        let count = fixed.iter().filter(|f| **f).count().max(1) as f32;
        let light = light / count;
        let known = self.back_light > 0.02;
        let gain = if known { light / self.back_light } else { 0. };
        for (cell, _) in self.back.iter_mut().zip(&fixed).filter(|(_, fixed)| !**fixed) {
            *cell = if known { cell.map(|c| (c * gain).min(1.)) } else { [light / 3.; 3] };
        }
        self.back_light = light;
        for _ in 0..if known { 40 } else { 400 } {
            for gy in 0..GRID.1 {
                for gx in 0..GRID.0 {
                    let i = gy * GRID.0 + gx;
                    if fixed[i] {
                        continue;
                    }
                    let near = [
                        self.back[gy * GRID.0 + gx.saturating_sub(1)],
                        self.back[gy * GRID.0 + (gx + 1).min(GRID.0 - 1)],
                        self.back[gy.saturating_sub(1) * GRID.0 + gx],
                        self.back[(gy + 1).min(GRID.1 - 1) * GRID.0 + gx],
                    ];
                    let old = self.back[i];
                    self.back[i] = [0, 1, 2].map(|c| {
                        let mean = near.iter().map(|n| n[c]).sum::<f32>() / 4.;
                        // past the mean, which settles sooner
                        (old[c] + (mean - old[c]) * 1.7).clamp(0., 1.)
                    });
                }
            }
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn put(out: &mut [u8], color: [f32; 3], alpha: f32) {
    for i in 0..3 {
        out[i] = (color[i] * 255. + 0.5) as u8;
    }
    out[3] = (alpha * 255. + 0.5) as u8;
}

/// Where a column or a row of the canvas falls across a picture: its two nearest pixels, how far it is towards the second,
/// and how much of the picture shows there, which is less near its edges and nothing past them. Both shares are out of 256.
struct Step {
    first: usize,
    second: usize,
    part: u32,
    edge: u32,
}

struct Axis(Vec<Step>);

impl Axis {
    /// For a picture of `count` pixels laid from `at` over `length` of the canvas, with softened edges.
    fn new(size: usize, at: f32, length: f32, count: usize, soft_first: f32, soft_last: f32) -> Axis {
        let step = |k: usize| {
            let x = k as f32 + 0.5 - at;
            let place = (x / length * count as f32 - 0.5).clamp(0., (count - 1) as f32);
            let first = place as usize;
            let soft = |distance: f32, soft: f32| if soft > 0. { smooth(distance / soft) } else { 1. };
            let edge = if x < 0. || x >= length { 0. } else { soft(x, soft_first) * soft(length - x, soft_last) };
            let share = |part: f32| (part * 256. + 0.5) as u32;
            Step { first, second: (first + 1).min(count - 1), part: share(place - first as f32), edge: share(edge) }
        };
        Axis((0..size).map(step).collect())
    }
}

/// Two colours mixed, `part` out of 256 of the second, all of a pixel's bytes in two steps.
#[inline(always)]
fn mix(a: u32, b: u32, part: u32) -> u32 {
    const ODD: u32 = 0x00FF_00FF;
    const HALF: u32 = 0x0080_0080;
    let keep = 256 - part;
    let even = ((a & ODD) * keep + (b & ODD) * part + HALF) >> 8 & ODD;
    let odd = ((a >> 8 & ODD) * keep + (b >> 8 & ODD) * part + HALF) & !ODD;
    even | odd
}

/// A picture's colour where a column and a row fall in it.
#[inline(always)]
fn texel(pixels: &[u8], w: usize, x: &Step, y: &Step) -> u32 {
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        u32::from_le_bytes(pixels[i..i + 4].try_into().expect("four bytes"))
    };
    mix(mix(at(x.first, y.first), at(x.second, y.first), x.part), mix(at(x.first, y.second), at(x.second, y.second), x.part), y.part)
}

/// The values of a grid at (u, v), from 0 to 1 across it, mixed smoothly. Nothing past its edges.
fn spread<const N: usize>(grid: &[[f32; N]], w: usize, h: usize, u: f32, v: f32) -> [f32; N] {
    if !(-0.02..1.02).contains(&u) || !(-0.02..1.02).contains(&v) {
        return [0.; N];
    }
    let x = (u * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (a, b, c, d) = (grid[y0 * w + x0], grid[y0 * w + x1], grid[y1 * w + x0], grid[y1 * w + x1]);
    std::array::from_fn(|i| (a[i] * (1. - fx) + b[i] * fx) * (1. - fy) + (c[i] * (1. - fx) + d[i] * fx) * fy)
}

/// How much of what is around each pixel is covered, for the shadow.
fn blurred(cut: &[[f32; 2]], w: usize, h: usize, reach: usize) -> Vec<[f32; 1]> {
    let pass = |from: &[f32], across: bool| -> Vec<f32> {
        (0..w * h)
            .into_par_iter()
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let (at, end) = if across { (x, w) } else { (y, h) };
                let (first, last) = (at.saturating_sub(reach), (at + reach).min(end - 1));
                let sum: f32 = (first..=last).map(|k| if across { from[y * w + k] } else { from[k * w + x] }).sum();
                sum / (2 * reach + 1) as f32
            })
            .collect()
    };
    let covers: Vec<f32> = cut.iter().map(|c| c[1]).collect();
    pass(&pass(&covers, true), false).into_iter().map(|v| [v]).collect()
}

/// A picture's colour at (u, v), from 0 to 1 across it, filtered between its pixels.
fn sample(pixels: &[u8], w: u32, h: u32, u: f32, v: f32) -> [f32; 3] {
    let x = (u * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (x0, y0) = (x as u32, y as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2]].map(f32::from)
    };
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    [0, 1, 2].map(|i| ((a[i] * (1. - fx) + b[i] * fx) * (1. - fy) + (c[i] * (1. - fx) + d[i] * fx) * fy) / 255.)
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
