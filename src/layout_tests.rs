use super::*;
use std::time::Duration;

const TEAL: [u8; 3] = [8, 154, 181];

/// A screen painted for a test, at twice the console's size.
struct Paint(Vec<u8>, u32, u32);

impl Paint {
    fn new((w, h): (u32, u32), color: [u8; 3]) -> Paint {
        let [r, g, b] = color;
        Paint([r, g, b, 255].repeat((w * h * 4) as usize), w * 2, h * 2)
    }

    fn fill(mut self, x: u32, y: u32, w: u32, h: u32, color: [u8; 3]) -> Paint {
        for py in y * 2..(y + h) * 2 {
            for px in x * 2..(x + w) * 2 {
                let i = ((py * self.1 + px) * 4) as usize;
                self.0[i..i + 3].copy_from_slice(&color);
            }
        }
        self
    }

    fn native(&self, size: (u32, u32)) -> Native {
        Native::new(&self.0, self.1, self.2, size)
    }
}

/// The wheel with its arrows, and a card with a black face in a brown frame, or without the brown.
fn wheel(frame: [u8; 3]) -> Paint {
    Paint::new(BOTTOM, [0; 3])
        .fill(4, 5, 20, 28, [80, 210, 230])
        .fill(294, 5, 20, 28, [80, 210, 230])
        .fill(120, 60, 80, 6, [109; 3])
        .fill(120, 110, 80, 110, frame)
        .fill(128, 118, 64, 94, [0; 3])
}

const BROWN: [u8; 3] = [102, 69, 52];
const EMPTY: [u8; 3] = [68, 51, 51];

fn map(light: f32) -> Paint {
    let dim = |c: [u8; 3]| c.map(|c| (c as f32 * light) as u8);
    let plate = dim([61, 187, 204]);
    Paint::new(BOTTOM, dim([16, 69, 66])).fill(5, 90, 96, 20, plate).fill(5, 201, 92, 18, plate).fill(107, 206, 94, 18, plate).fill(210, 76, 100, 20, plate)
}

fn fight() -> Paint {
    Paint::new(TOP, [120, 90, 70])
}

fn talk() -> Paint {
    let orange = [255, 170, 102];
    fight().fill(0, 160, 12, 70, orange).fill(388, 160, 12, 70, orange)
}

fn page() -> Paint {
    Paint::new(TOP, TEAL).fill(10, 15, 240, 160, [255; 3])
}

fn view(aspect: f32) -> Rect {
    Rect { x: 0., y: 0., w: (540. * aspect).round(), h: 540. }
}

/// Shows two screens for a while, and leaves the panel as it is after.
fn show(panel: &mut Panel, top: &Paint, bottom: &Paint, from: &mut Instant) {
    for _ in 0..30 {
        *from += Duration::from_millis(17);
        panel.take_top(&top.0, top.1, top.2);
        let v = view(panel.aspect());
        panel.update(Some((&bottom.0, bottom.1, bottom.2)), v, *from);
    }
}

fn pixel(panel: &Panel, x: f32, y: f32) -> [u8; 4] {
    let (canvas, (w, _), at) = panel.canvas();
    let i = (((y - at.1) as u32 * w + (x - at.0) as u32) * 4) as usize;
    canvas[i..i + 4].try_into().unwrap()
}

#[test]
fn each_kind_of_scene_is_told_from_its_pictures() {
    let told = |_top: Paint, bottom: Paint| scene(&bottom.native(BOTTOM));
    assert_eq!(told(fight(), wheel(BROWN)), Scene::Battle);
    assert_eq!(told(page(), wheel(BROWN).fill(270, 219, 50, 21, [204, 85, 255])), Scene::Deck);
    assert_eq!(told(talk(), map(1.)), Scene::Map);
    assert_eq!(told(talk(), map(0.33)), Scene::Top, "the map behind the story");
    assert_eq!(told(fight(), Paint::new(BOTTOM, [0; 3])), Scene::Top, "loading");
    assert_eq!(told(page(), Paint::new(BOTTOM, TEAL).fill(50, 80, 220, 30, [255; 3])), Scene::Pages { both: true });
    let white = Paint::new(TOP, [255; 3]).fill(100, 100, 200, 30, [20, 60, 120]);
    assert_eq!(told(white, Paint::new(BOTTOM, [255; 3])), Scene::Pages { both: false }, "a logo with nothing beside it");
    let sky = [40, 160, 255];
    assert_eq!(told(Paint::new(TOP, sky), Paint::new(BOTTOM, sky)), Scene::Pages { both: false });
    assert_eq!(told(Paint::new(TOP, sky), Paint::new(BOTTOM, sky).fill(50, 105, 220, 4, [30, 40, 90])), Scene::Pages { both: true });
}

#[test]
fn a_page_that_is_not_known_shows_both_screens() {
    let told = scene(&Paint::new(BOTTOM, [40, 200, 40]).fill(50, 50, 90, 90, [0; 3]).native(BOTTOM));
    assert_eq!(told, Scene::Pages { both: true });
}

#[test]
fn the_wheel_is_cut_out_and_keeps_the_black_inside_the_cards() {
    let cut = cut_out(&wheel(BROWN).native(BOTTOM));
    let at = |x: usize, y: usize| cut[y * 320 + x];
    assert_eq!(at(60, 200), [0., 0.], "the background");
    assert_eq!(at(160, 63), [0., 0.], "the grey circle on it");
    assert_eq!(at(160, 160), [1., 1.], "the card's black face");
    assert_eq!(at(122, 160), [1., 1.], "its frame");
    assert!(at(10, 10)[1] > 0.8, "the arrow");
    // the pink corners of the chosen card reach over the card beside it, and its face stays black
    let pink = [240, 80, 160];
    let cut = cut_out(&wheel(BROWN).fill(100, 100, 40, 30, pink).native(BOTTOM));
    assert_eq!(cut[160 * 320 + 160], [1., 1.], "the face under a light");
    assert_eq!(cut[90 * 320 + 105], [0., 0.]);
}

#[test]
fn the_wheel_shows_only_while_it_is_of_use() {
    let mut now = Instant::now();
    let mut panel = Panel::new(Mode::Auto, Corner::BottomRight);
    show(&mut panel, &fight(), &wheel(BROWN), &mut now);
    assert!(panel.opacity() > 0.99);
    show(&mut panel, &talk(), &wheel(BROWN), &mut now);
    assert!(!panel.visible(), "someone talks");
    show(&mut panel, &fight(), &wheel(BROWN), &mut now);
    assert!(panel.opacity() > 0.99, "and is done");
    show(&mut panel, &fight(), &wheel(EMPTY), &mut now);
    assert!(!panel.visible(), "no cards in the deck");
    panel.mode = Mode::Always;
    show(&mut panel, &fight(), &wheel(EMPTY), &mut now);
    assert!(panel.opacity() > 0.99);
    let strip = [190, 83, 247];
    show(&mut panel, &fight().fill(0, 215, 150, 18, strip), &wheel(BROWN), &mut now);
    assert!(!panel.visible(), "the fight is over");
    show(&mut panel, &fight(), &wheel(BROWN), &mut now);
    let low = panel.card.y;
    show(&mut panel, &fight().fill(240, 215, 160, 18, strip), &wheel(BROWN), &mut now);
    assert!(panel.visible() && panel.card.y + panel.card.h < 540. * 215. / 240. && panel.card.y < low, "over the note of the lessons");
    panel.mode = Mode::Hidden;
    show(&mut panel, &fight(), &wheel(BROWN), &mut now);
    assert!(!panel.visible());
}

#[test]
fn the_story_is_the_top_screen_alone_and_the_map_comes_over_it() {
    let mut now = Instant::now();
    let mut panel = Panel::new(Mode::Auto, Corner::BottomRight);
    show(&mut panel, &talk(), &map(0.33), &mut now);
    assert!(!panel.visible());
    show(&mut panel, &talk(), &map(1.), &mut now);
    assert!(panel.opacity() > 0.99);
    // over the box with what they say, which starts 147 pixels down
    let v = view(ASPECT);
    assert!(panel.card.y + panel.card.h <= v.h * 147. / 240. && panel.card.x + panel.card.w <= v.w);
    show(&mut panel, &talk(), &map(0.33), &mut now);
    assert!(!panel.visible());
}

#[test]
fn a_page_of_both_screens_is_one_whole_picture() {
    let mut now = Instant::now();
    let mut panel = Panel::new(Mode::Auto, Corner::BottomRight);
    show(&mut panel, &page(), &Paint::new(BOTTOM, TEAL).fill(50, 80, 220, 30, [250, 100, 130]), &mut now);
    assert_eq!(panel.aspect(), WIDE);
    let (canvas, size, at) = panel.canvas();
    assert_eq!((size, at), ((960, 540), (0., 0.)));
    assert!(canvas.chunks_exact(4).all(|p| p[3] == 255));
    // the background goes on past the screens in their own colour
    for (x, y) in [(5., 5.), (480., 20.), (950., 530.), (700., 40.)] {
        let p = pixel(&panel, x, y);
        assert!((0..3).all(|c| (p[c] as i32 - TEAL[c] as i32).abs() < 12), "{p:?} at {x} {y}");
    }
    let card = panel.card;
    assert_eq!(pixel(&panel, card.x + card.w / 2., card.y + card.h * 95. / 240.)[..3], [250, 100, 130]);
}

#[test]
fn the_top_screen_fills_the_picture_until_there_is_something_beside_it() {
    let mut now = Instant::now();
    let mut panel = Panel::new(Mode::Auto, Corner::BottomRight);
    let sky = [40, 160, 255];
    let logo = [240, 90, 140];
    let title = Paint::new(TOP, sky).fill(20, 100, 360, 60, logo);
    show(&mut panel, &title, &Paint::new(BOTTOM, sky), &mut now);
    assert_eq!(pixel(&panel, 860., 285.)[..3], logo);
    show(&mut panel, &title, &Paint::new(BOTTOM, sky).fill(50, 180, 220, 20, [30, 40, 90]), &mut now);
    assert_eq!(pixel(&panel, 860., 285.)[..3], sky);
    assert_eq!(pixel(&panel, 200., 285.)[..3], logo);
}

#[test]
fn a_click_touches_the_same_place_of_the_bottom_screen() {
    let mut now = Instant::now();
    let mut panel = Panel::new(Mode::Auto, Corner::BottomRight);
    show(&mut panel, &talk(), &map(1.), &mut now);
    let card = panel.card;
    assert_eq!(panel.touch((card.x, card.y)), Some((0, 0)));
    assert_eq!(panel.touch((card.x + card.w - 0.01, card.y + card.h - 0.01)), Some((319, 239)));
    assert_eq!(panel.touch((card.x + card.w / 2., card.y + card.h / 2.)), Some((160, 120)));
    assert_eq!(panel.touch((card.x - 1., card.y)), None);
}

#[test]
fn everything_stays_within_the_picture() {
    for aspect in [ASPECT, 1.7, WIDE] {
        let v = Rect { x: 60., y: 10., ..view(aspect) };
        let mut places = vec![Panel::place_map(v)];
        places.extend([Corner::BottomRight, Corner::BottomLeft, Corner::TopLeft, Corner::TopRight].map(|c| Panel::place(v, c, 0.52, false)));
        for scene in [Scene::Pages { both: true }, Scene::Deck] {
            let (a, b) = Panel::place_pages(v, scene);
            places.extend([a, b]);
        }
        for r in places {
            assert!(r.x >= v.x - 3. && r.y >= v.y && r.x + r.w <= v.x + v.w + 3. && r.y + r.h <= v.y + v.h, "{r:?} in {v:?}");
        }
    }
}

#[test]
fn the_canvas_is_premultiplied() {
    let mut now = Instant::now();
    let mut panel = Panel::new(Mode::Always, Corner::BottomRight);
    for (top, bottom) in [(fight(), wheel(BROWN)), (talk(), map(1.))] {
        show(&mut panel, &top, &bottom, &mut now);
        let (canvas, (w, h), _) = panel.canvas();
        assert_eq!(canvas.len(), (w * h * 4) as usize);
        assert!(canvas.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
    }
}
