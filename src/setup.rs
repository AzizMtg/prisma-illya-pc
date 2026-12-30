//! The first start: the player gives their game file and chooses the language, and the translation is downloaded when it is English.
use crate::draw::Canvas;
use crate::english::{self, Fetch, State};
use crate::menu::{wrap, CREAM, CREAM_DIM, GILT, GILT_CLEAR, GILT_DARK, GOLD, HINT, PANEL_BOTTOM, PANEL_TOP, RED, RED_CLEAR};
use crate::{engine, Result};
use sdl3::{event::Event, gamepad::Button, keyboard::Scancode as Key, mouse::MouseButton, pixels::PixelFormat};
use std::path::{Path, PathBuf};

const ROWS: usize = 4;

pub struct Setup {
    pub game: Option<PathBuf>,
    pub english: bool,
    pub hd_art: bool,
    /// Whether the HD art is there, and whether English needs no download.
    hd_installed: bool,
    installed: bool,
    row: usize,
    /// What went wrong, or what goes on.
    message: String,
    fetch: Option<Fetch>,
    hits: Vec<(f32, f32, f32, f32)>,
}

#[derive(Debug, PartialEq)]
enum Act {
    Pick,
    Play,
}

impl Setup {
    pub fn new(data: &Path, game: Option<PathBuf>, english: bool) -> Setup {
        let hd_installed = engine::hd_art(data).is_some();
        let mut setup = Setup { game: None, english, hd_art: hd_installed, hd_installed, installed: english::installed(data), row: 0, message: String::new(), fetch: None, hits: Vec::new() };
        if let Some(game) = game {
            setup.give(game);
        }
        setup
    }

    /// Takes a game file, when it is the right one.
    fn give(&mut self, path: PathBuf) {
        match engine::verify(&path) {
            Ok(()) => {
                self.game = Some(path);
                self.message.clear();
                self.row = ROWS - 1;
            }
            Err(e) => self.message = e.to_string(),
        }
    }

    fn accept(&mut self) -> Option<Act> {
        match self.row {
            0 => Some(Act::Pick),
            1 | 2 => {
                self.switch();
                None
            }
            _ if self.game.is_none() => {
                self.message = "Choose your game file first.".into();
                self.row = 0;
                None
            }
            _ => Some(Act::Play),
        }
    }

    fn switch(&mut self) {
        if self.row == 1 {
            self.english = !self.english;
            self.message.clear();
        } else if self.row == 2 {
            self.hd_art = !self.hd_art;
            self.message.clear();
        }
    }

    fn help(&self) -> &str {
        match self.row {
            _ if !self.message.is_empty() => &self.message,
            0 => "Your own decrypted copy of the Japanese game, a .3ds or .cci file. You can also drop it on this window.",
            1 if self.english && self.installed => "The English fan translation. You can change it later in the options.",
            1 if self.english => "The English fan translation. It is downloaded from its GitHub page when you play, less than 1 MB. You can change it later.",
            1 => "The game as it was made. You can change it later in the options.",
            2 if self.hd_installed => "The story's characters and backgrounds redrawn sharper by AI.",
            2 if self.hd_art => "Made by AI from your game while you play. It downloads 91 MB, takes some minutes, and shows by itself when it is ready.",
            2 => "Sharper characters and backgrounds in the story. You can also turn it on later in the options.",
            _ if self.game.is_none() => "Choose your game file first.",
            _ => "Esc in the game opens the options.",
        }
    }

    pub fn paint(&mut self, canvas: &mut Canvas, (width, height): (u32, u32)) {
        canvas.clear(width, height);
        let (fw, fh) = (width as f32, height as f32);
        canvas.bar((0., 0., fw, fh), crate::draw::rgb(8, 74, 96, 1.), crate::draw::rgb(4, 40, 58, 1.));
        let s = (fh / 720.).min(fw / 1100.);
        let (w, h) = (900. * s, 520. * s);
        let (x, y) = (((fw - w) / 2.).round(), ((fh - h) / 2.).round());
        canvas.rounded((x - 2. * s, y - 2. * s, w + 4. * s, h + 4. * s), 20. * s, GILT, GILT_DARK);
        canvas.rounded((x, y, w, h), 18. * s, PANEL_TOP, PANEL_BOTTOM);
        canvas.text_centered("Fate/kaleid liner Prisma Illya", (x + w / 2., y + 70. * s), 38. * s, CREAM);
        canvas.bar((x + 60. * s, y + 98. * s, w / 2. - 60. * s, 2. * s), GILT_CLEAR, GILT);
        canvas.bar((x + w / 2., y + 98. * s, w / 2. - 60. * s, 2. * s), GILT, GILT_CLEAR);
        let file = match &self.game {
            Some(path) => shortened(canvas, &path.file_name().unwrap_or_default().to_string_lossy(), 24. * s, 480. * s),
            None => "Choose...".into(),
        };
        let rows = [("Game file", file), ("Language", if self.english { "English" } else { "Japanese" }.into()), ("HD story art", if self.hd_art { "On" } else { "Off" }.into()), ("Play", String::new())];
        self.hits.clear();
        let row_h = 60. * s;
        for (i, (label, value)) in rows.iter().enumerate() {
            let top = y + 130. * s + i as f32 * row_h;
            let selected = i == self.row && self.fetch.is_none();
            self.hits.push((x + 24. * s, top, w - 48. * s, row_h));
            if selected {
                canvas.bar((x + 24. * s, top + 6. * s, w - 48. * s, row_h - 12. * s), RED, RED_CLEAR);
                canvas.triangle((x + 50. * s, top + row_h / 2.), 16. * s, true, CREAM);
            }
            let baseline = top + row_h / 2. + 10. * s;
            let bright = selected && !(i == ROWS - 1 && self.game.is_none());
            canvas.text(label, (x + 76. * s, baseline), 30. * s, if bright { CREAM } else { CREAM_DIM });
            let right = x + w - 76. * s;
            canvas.text_right(value, (right, baseline), 24. * s, GOLD);
            if selected && (i == 1 || i == 2) {
                let width = canvas.measure(value, 24. * s);
                canvas.triangle((right - width - 18. * s, top + row_h / 2.), 12. * s, false, GOLD);
                canvas.triangle((right + 18. * s, top + row_h / 2.), 12. * s, true, GOLD);
            }
        }
        let below = y + 130. * s + ROWS as f32 * row_h;
        let color = if self.message.is_empty() { CREAM_DIM } else { GOLD };
        wrap(canvas, self.help(), (x + 60. * s, below + 52. * s), w - 120. * s, 23. * s, color);
        canvas.text_centered("Arrows: choose and change    Enter: select    Unofficial fan project", (x + w / 2., y + h - 26. * s), 19. * s, HINT);
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.hits.iter().position(|&(hx, hy, w, h)| x >= hx && y >= hy && x < hx + w && y < hy + h)
    }

    /// Follows the download. True when the game can start.
    fn follow(&mut self) -> bool {
        match self.fetch.as_ref().map(Fetch::state) {
            Some(State::Working(step)) => self.message = step.into(),
            Some(State::Done) => return true,
            Some(State::Failed(why)) => {
                self.fetch = None;
                self.message = format!("{why} Or set the language to Japanese for now.");
            }
            None => {}
        }
        false
    }
}

/// A name cut in the middle to a width, so its ending still shows.
fn shortened(canvas: &Canvas, name: &str, size: f32, width: f32) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut keep = letters.len();
    let mut text = name.to_owned();
    while canvas.measure(&text, size) > width && keep > 8 {
        keep -= 1;
        let tail = keep / 3;
        text = letters[..keep - tail].iter().chain(&['.', '.', '.']).chain(&letters[letters.len() - tail..]).collect();
    }
    text
}

/// Shows the setup until the player plays, with the game file, whether it is in English and whether with the HD art, or closes it.
/// With `play` it plays at once, so it shows only how the translation is downloaded, and stays when that fails.
pub fn run(data: &Path, game: Option<PathBuf>, english: bool, play: bool) -> Result<Option<(PathBuf, bool, bool)>> {
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let controllers = sdl.gamepad().ok();
    let mut pad = None;
    mido::input::reconnect(controllers.as_ref(), &mut pad);
    let mut window = video.window("Fate/kaleid liner Prisma Illya", 1280, 720);
    let mut window = window.resizable().high_pixel_density().position_centered().build()?;
    window.set_minimum_size(640, 384)?;
    let mut screen = window.into_canvas();
    let creator = screen.texture_creator();
    let mut events = sdl.event_pump()?;
    let mut canvas = Canvas::with_fonts(Some(data));
    let mut setup = Setup::new(data, game, english);
    let mut play = play && setup.game.is_some();
    loop {
        let mut act = std::mem::take(&mut play).then_some(Act::Play);
        let first = events.wait_event_timeout(std::time::Duration::from_millis(40));
        for event in first.into_iter().chain(events.poll_iter()).collect::<Vec<_>>() {
            let busy = setup.fetch.is_some();
            let scale = |x: f32, y: f32| {
                let (pixels, points) = (screen.output_size().unwrap_or((1, 1)), screen.window().size());
                (x * pixels.0 as f32 / points.0.max(1) as f32, y * pixels.1 as f32 / points.1.max(1) as f32)
            };
            match event {
                Event::Quit { .. } => return Ok(None),
                Event::GamepadAdded { .. } | Event::GamepadRemoved { .. } => {
                    mido::input::reconnect(controllers.as_ref(), &mut pad);
                }
                _ if busy => {}
                Event::DropFile { filename, .. } => setup.give(PathBuf::from(filename)),
                Event::MouseMotion { x, y, .. } => {
                    let (x, y) = scale(x, y);
                    setup.row = setup.hit(x, y).unwrap_or(setup.row);
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => {
                    let (x, y) = scale(x, y);
                    if let Some(row) = setup.hit(x, y) {
                        setup.row = row;
                        act = setup.accept();
                    }
                }
                Event::KeyDown { scancode: Some(Key::Up | Key::W), .. } | Event::GamepadButtonDown { button: Button::DPadUp, .. } => {
                    setup.row = (setup.row + ROWS - 1) % ROWS
                }
                Event::KeyDown { scancode: Some(Key::Down | Key::S), .. } | Event::GamepadButtonDown { button: Button::DPadDown, .. } => {
                    setup.row = (setup.row + 1) % ROWS
                }
                Event::KeyDown { scancode: Some(Key::Left | Key::Right | Key::A | Key::D), .. }
                | Event::GamepadButtonDown { button: Button::DPadLeft | Button::DPadRight, .. } => setup.switch(),
                Event::KeyDown { scancode: Some(Key::Return | Key::KpEnter | Key::Space), repeat: false, .. }
                | Event::GamepadButtonDown { button: Button::South | Button::Start, .. } => act = setup.accept(),
                _ => {}
            }
        }
        match act {
            Some(Act::Pick) => {
                let name = "Fate/kaleid liner Prisma Illya (decrypted .3ds or .cci)";
                if let Some(path) = mido::profile::pick_file(Some(screen.window()), "All files", &mut events, name, "3ds;cci")? {
                    setup.give(path);
                }
            }
            Some(Act::Play) if setup.english && !setup.installed => {
                setup.fetch = setup.game.as_deref().map(|game| Fetch::start(data, game));
            }
            Some(Act::Play) => return Ok(setup.game.map(|game| (game, setup.english, setup.hd_art))),
            None => {}
        }
        if setup.follow() {
            return Ok(setup.game.map(|game| (game, setup.english, setup.hd_art)));
        }
        let size = screen.output_size()?;
        setup.paint(&mut canvas, size);
        let mut texture = creator.create_texture_streaming(PixelFormat::RGBA32, size.0, size.1)?;
        texture.update(None, &canvas.pixels, size.0 as usize * 4)?;
        screen.copy(&texture, None, None)?;
        screen.present();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_plays_only_with_a_game_file_and_the_language_switches() {
        let mut setup = Setup::new(Path::new("nowhere"), None, true);
        setup.row = ROWS - 1;
        assert_eq!(setup.accept(), None);
        assert_eq!((setup.row, setup.message.as_str()), (0, "Choose your game file first."));
        assert_eq!(setup.accept(), Some(Act::Pick));
        setup.row = 1;
        assert_eq!(setup.accept(), None);
        assert!(!setup.english);
        setup.give("not-there.3ds".into());
        assert!(setup.game.is_none() && !setup.message.is_empty());
    }

    #[test]
    fn a_long_file_name_keeps_its_ending() {
        let canvas = Canvas::new();
        let name = shortened(&canvas, "Fate Kaleid Liner - Prisma Illya (Japan) (a very long name that goes on).3ds", 24., 300.);
        assert!(canvas.measure(&name, 24.) <= 300. && name.ends_with(".3ds") && name.contains("..."), "{name}");
    }
}
