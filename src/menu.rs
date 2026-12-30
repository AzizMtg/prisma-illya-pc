//! The options menu, which pauses the game: the display, the wheel of cards, and the controls.
//! It is drawn in the game's own colours, deep teal panels edged in gold with white text and the pink of its menus for the choice.
use crate::draw::{rgb, Canvas, Rgba};
use crate::layout::{Corner, Mode};
use crate::settings::{Control, Settings, Switch, ACTIONS, CARD_SIZES, NONE};
use sdl3::keyboard::Scancode as Key;

/// What the menu takes from the keyboard, a controller and the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    /// Delete, which unbinds a control or forgets a file.
    Clear,
    /// A key pressed or a controller's control, which a row waiting for one takes.
    Key(Key),
    Control(Control),
    /// The mouse moved to a place, or clicked there, in output pixels.
    Point(f32, f32),
    Click(f32, f32),
    Scroll(f32),
}

/// What the program does about a choice in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Resume,
    Quit,
    /// Starts the game again.
    Restart,
    /// Downloads the English translation.
    GetEnglish,
    /// Makes the HD story art.
    MakeHdArt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Display,
    Card,
    Keys,
    Controls,
    Language,
    Restart,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Main => "Options",
            Page::Display => "Display",
            Page::Card => "Cards in fights",
            Page::Keys => "Keyboard controls",
            Page::Controls => "Controller controls",
            Page::Language => "Language",
            Page::Restart => "Restart the game?",
        }
    }

    fn parent(self) -> Option<(Page, usize)> {
        match self {
            Page::Main => None,
            Page::Display => Some((Page::Main, 1)),
            Page::Card => Some((Page::Main, 2)),
            Page::Keys => Some((Page::Main, 3)),
            Page::Controls => Some((Page::Main, 4)),
            Page::Language => Some((Page::Main, LANGUAGE)),
            Page::Restart => Some((Page::Main, 6)),
        }
    }
}

/// What the running game was started with, which the game page compares with the settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Running {
    /// The scale of the console's resolution the game is drawn at.
    pub resolution: u32,
    /// How fast the emulation ran when the menu opened, at most the game's 60.
    pub frames_per_second: f32,
    /// Whether frame interpolation and v-sync are on now, which Auto changes.
    pub in_between: bool,
    pub vsync: bool,
    /// Whether the upscaled drawings are in the data folder.
    pub hd_installed: bool,
    /// How far they are, in percent, while they are being made.
    pub hd_making: Option<u32>,
    /// Whether the English patch is in the data folder, and whether the game runs with it.
    pub english_installed: bool,
    pub english: bool,
    /// What the download of the translation does now, while there is one, and the version downloaded.
    pub fetching: String,
    pub english_version: String,
    /// Whether a launcher keeps the game up to date, and nothing here does.
    pub launcher: bool,
}

pub struct Menu {
    pub open: bool,
    pub settings: Settings,
    page: Page,
    row: usize,
    /// The first row shown, on pages longer than the panel.
    offset: usize,
    /// The row of a control waiting for its key or button.
    listening: bool,
    pub notice: String,
    pub running: Running,
    /// The rows' places on the canvas the menu was last drawn on, for the mouse.
    hits: Vec<(f32, f32, f32, f32)>,
    /// Counts the changes of what the menu shows, so it is drawn again only then.
    pub revision: u64,
    drawn: u64,
}

/// The language's row on the first page.
const LANGUAGE: usize = 5;

/// How many rows a page shows at once.
const VISIBLE: usize = 10;

impl Menu {
    pub fn new(settings: Settings) -> Menu {
        Menu {
            open: false,
            settings,
            page: Page::Main,
            row: 0,
            offset: 0,
            listening: false,
            notice: String::new(),
            running: Running::default(),
            hits: Vec::new(),
            revision: 1,
            drawn: 0,
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.page = Page::Main;
        self.row = 0;
        self.offset = 0;
        self.listening = false;
        self.notice.clear();
        self.touch();
    }

    /// Opens the menu on a page, by its name, for testing what it looks like.
    pub fn open_at(&mut self, page: &str, row: usize) {
        self.open = true;
        let page = match page {
            "display" => Page::Display,
            "card" => Page::Card,
            "keys" => Page::Keys,
            "controls" => Page::Controls,
            "language" => Page::Language,
            "restart" => Page::Restart,
            _ => Page::Main,
        };
        self.open_page(page);
        self.select(row.min(self.rows().len() - 1));
        self.touch();
    }

    pub fn touch(&mut self) {
        self.revision += 1;
    }

    /// Whether a row of the controls is waiting for a key, a controller's control or none.
    pub fn listening(&self) -> Option<bool> {
        self.listening.then_some(self.page == Page::Keys)
    }

    fn rows(&self) -> Vec<(String, String)> {
        let s = &self.settings;
        let on = |b: bool| if b { "On" } else { "Off" }.to_owned();
        match self.page {
            Page::Main => ["Resume", "Display", "Cards in fights", "Keyboard controls", "Controller controls", "Language", "Restart the game", "Quit to desktop"]
                .iter()
                .enumerate()
                .map(|(i, l)| (l.to_string(), if i == LANGUAGE { self.language() } else { String::new() }))
                .collect(),
            Page::Display => vec![
                ("Resolution".into(), format!("{}x  ({} x {})", s.resolution, 400 * s.resolution, 240 * s.resolution)),
                ("HD story art".into(), self.hd_art()),
                ("Window".into(), if s.fullscreen { "Fullscreen" } else { "Windowed" }.into()),
                ("Frame interpolation".into(), switch(s.smoothing)),
                ("V-sync".into(), switch(s.vsync)),
                ("Volume".into(), format!("{}%", s.volume)),
            ],
            Page::Card => vec![
                ("Show the cards".into(), on(s.card)),
                ("When".into(), if s.card_mode == Mode::Always { "Always" } else { "When of use" }.into()),
                (
                    "Corner".into(),
                    match s.card_corner {
                        Corner::BottomRight => "Bottom right",
                        Corner::BottomLeft => "Bottom left",
                        Corner::TopLeft => "Top left",
                        Corner::TopRight => "Top right",
                    }
                    .into(),
                ),
                ("Size".into(), capitalised(s.card_size_name())),
            ],
            Page::Keys => {
                let mut rows: Vec<(String, String)> = ACTIONS
                    .iter()
                    .enumerate()
                    .map(|(i, &(_, label, _))| {
                        let keys: Vec<&str> = s.keys[i].iter().map(|k| k.name()).collect();
                        (label.to_owned(), if keys.is_empty() { NONE.to_owned() } else { keys.join(", ") })
                    })
                    .collect();
                rows.push(("Reset to the defaults".into(), String::new()));
                rows
            }
            Page::Controls => {
                let mut rows: Vec<(String, String)> = ACTIONS
                    .iter()
                    .enumerate()
                    .map(|(i, &(_, label, _))| {
                        let controls: Vec<&str> = s.controls[i].iter().map(|c| c.label()).collect();
                        (label.to_owned(), if controls.is_empty() { NONE.to_owned() } else { controls.join(", ") })
                    })
                    .collect();
                rows.push(("Reset to the defaults".into(), String::new()));
                rows
            }
            Page::Language => vec![("Language".into(), self.language()), ("Update by itself".into(), if self.running.launcher { "By the launcher".into() } else { on(s.english_updates) })],
            Page::Restart => vec![("No, keep playing".into(), String::new()), ("Yes, restart".into(), String::new())],
        }
    }

    fn hd_art(&self) -> String {
        match self.running.hd_making {
            _ if self.running.hd_installed => if self.settings.hd_art { "On" } else { "Off" }.into(),
            Some(percent) => format!("Being made, {percent}%"),
            None => "Off".into(),
        }
    }

    fn language(&self) -> String {
        let english = self.settings.english && self.running.english_installed;
        let name = if english { "English" } else { "Japanese" };
        if english == self.running.english { name.into() } else { format!("{name}, after a restart") }
    }

    /// The line under the rows, what the chosen row does.
    fn help(&self) -> String {
        if !self.notice.is_empty() {
            return self.notice.clone();
        }
        if self.listening {
            return match self.page {
                Page::Keys => "Press the key for it. Esc leaves it as it was.".into(),
                _ => "Press the controller's button for it. Esc leaves it as it was.".into(),
            };
        }
        let (r, s) = (&self.running, &self.settings);
        match (self.page, self.row) {
            (Page::Language, 0) if !r.fetching.is_empty() => r.fetching.clone(),
            (Page::Language, 0) if !r.english_installed => "Enter downloads the English fan translation from its GitHub page, less than 1 MB.".into(),
            (Page::Language, 0) if s.english != r.english => "It changes when the game starts again. Save in the game first, then choose Restart the game.".into(),
            (Page::Language, 0) => "English with the fan translation, or the original Japanese. Both use the same saves.".into(),
            (Page::Language, _) if r.launcher => "A newer English translation comes with the game's own updates, which your launcher installs.".into(),
            (Page::Language, _) => {
                let now = if r.english_version.is_empty() { String::new() } else { format!(" Now {}.", r.english_version) };
                format!("Looks for a newer English translation when the game starts, for the next time you play.{now}")
            }
            (Page::Display, 0) => format!("How sharp the 3D is. Higher needs a faster graphics card. It applies when the menu closes. Now {}x.", r.resolution),
            (Page::Display, 1) if r.hd_installed => "Characters, faces and backgrounds redrawn sharper by AI from your copy of the game. Off shows the original drawings.".into(),
            (Page::Display, 1) if r.hd_making.is_some() => "You can play on, it shows by itself when it is ready. If you quit, it goes on the next time.".into(),
            (Page::Display, 1) => "Sharper characters and backgrounds, made by AI from your game. Turning it on downloads 91 MB and takes some minutes while you play.".into(),
            (Page::Display, 3) => {
                let now = if r.in_between { "drawing them now" } else { "not drawing them now" };
                format!("Draws a picture between the game's own in its 30 FPS scenes. Auto does while the PC keeps full speed, {now}.")
            }
            (Page::Display, 4) => {
                let now = if r.vsync { "on now" } else { "off now" };
                format!("Off shows a picture as soon as it is ready, not at the screen's next refresh: smoother on a PC just short of full speed, but it can tear. Auto turns it off only then, {now}.")
            }
            (Page::Card, 0) => "Your wheel of cards, in a corner of the fight. Tab turns it on or off.".into(),
            (Page::Card, 1) => "When of use: they go away while someone talks, and when the deck is empty.".into(),
            (Page::Keys | Page::Controls, _) if self.row < ACTIONS.len() => "Enter to change it, Delete to unbind it.".into(),
            (Page::Restart, _) => "The game starts from its title screen. What was not saved in the game is lost.".into(),
            _ => format!("The game runs at {:.0} frames a second.", r.frames_per_second),
        }
    }

    /// Takes an input, and says what the program does about it.
    pub fn input(&mut self, input: Input) -> Option<Effect> {
        let before = (self.page, self.row, self.offset, self.listening, self.notice.clone(), self.settings.clone());
        let effect = self.handle(input);
        if before != (self.page, self.row, self.offset, self.listening, self.notice.clone(), self.settings.clone()) {
            self.touch();
        }
        effect
    }

    fn handle(&mut self, input: Input) -> Option<Effect> {
        if self.listening {
            match input {
                Input::Key(Key::Escape) => self.listening = false,
                Input::Key(key) if self.page == Page::Keys => {
                    self.settings.bind_key(self.row, key);
                    self.listening = false;
                }
                Input::Control(control) if self.page == Page::Controls => {
                    self.settings.bind_control(self.row, control);
                    self.listening = false;
                }
                Input::Click(..) => self.listening = false,
                _ => {}
            }
            return None;
        }
        let count = self.rows().len();
        match input {
            Input::Up => self.select((self.row + count - 1) % count),
            Input::Down => self.select((self.row + 1) % count),
            Input::Left | Input::Right if self.needs_english() => return self.get_english(),
            Input::Left | Input::Right if self.needs_hd_art() => return self.make_hd_art(),
            Input::Left => self.change(-1),
            Input::Right => self.change(1),
            Input::Accept => return self.accept(),
            Input::Back => return self.back(),
            Input::Clear => self.clear(),
            Input::Point(x, y) => {
                if let Some(row) = self.hit(x, y) {
                    self.select(row);
                }
            }
            Input::Click(x, y) => {
                if let Some(row) = self.hit(x, y) {
                    self.select(row);
                    return self.accept();
                }
            }
            Input::Scroll(lines) => {
                let rows = self.rows().len();
                if rows > VISIBLE {
                    let offset = (self.offset as f32 - lines).clamp(0., (rows - VISIBLE) as f32) as usize;
                    self.offset = offset;
                    self.row = self.row.clamp(offset, offset + VISIBLE - 1);
                }
            }
            Input::Key(_) | Input::Control(_) => {}
        }
        None
    }

    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.hits.iter().position(|&(hx, hy, w, h)| x >= hx && y >= hy && x < hx + w && y < hy + h).map(|i| i + self.offset)
    }

    fn select(&mut self, row: usize) {
        self.row = row;
        self.notice.clear();
        if self.row < self.offset {
            self.offset = self.row;
        } else if self.row >= self.offset + VISIBLE {
            self.offset = self.row + 1 - VISIBLE;
        }
    }

    fn open_page(&mut self, page: Page) {
        self.page = page;
        self.row = 0;
        self.offset = 0;
        self.notice.clear();
    }

    fn back(&mut self) -> Option<Effect> {
        match self.page.parent() {
            Some((page, row)) => {
                self.open_page(page);
                self.select(row);
                None
            }
            None => Some(Effect::Resume),
        }
    }

    /// Steps a row's value one way.
    fn change(&mut self, step: i32) {
        let s = &mut self.settings;
        let cycle = |at: usize, len: usize| ((at as i32 + step).rem_euclid(len as i32)) as usize;
        match (self.page, self.row) {
            (Page::Language, 0) if self.running.english_installed => s.english = !s.english,
            (Page::Language, 1) if !self.running.launcher => s.english_updates = !s.english_updates,
            (Page::Display, 0) => s.resolution = (s.resolution as i32 + step).clamp(1, 8) as u32,
            (Page::Display, 1) if self.running.hd_installed => s.hd_art = !s.hd_art,
            (Page::Display, 2) => s.fullscreen = !s.fullscreen,
            (Page::Display, 3) => {
                let at = Switch::ALL.iter().position(|m| *m == s.smoothing).unwrap_or(0);
                s.smoothing = Switch::ALL[cycle(at, Switch::ALL.len())];
            }
            (Page::Display, 4) => {
                let at = Switch::ALL.iter().position(|m| *m == s.vsync).unwrap_or(0);
                s.vsync = Switch::ALL[cycle(at, Switch::ALL.len())];
            }
            (Page::Display, 5) => s.volume = (s.volume as i32 + step * 10).clamp(0, 100) as u8,
            (Page::Card, 0) => s.card = !s.card,
            (Page::Card, 1) => s.card_mode = if s.card_mode == Mode::Always { Mode::Auto } else { Mode::Always },
            (Page::Card, 2) => {
                let corners = [Corner::BottomRight, Corner::BottomLeft, Corner::TopLeft, Corner::TopRight];
                let at = corners.iter().position(|c| *c == s.card_corner).unwrap_or(0);
                s.card_corner = corners[cycle(at, corners.len())];
            }
            (Page::Card, 3) => {
                let at = CARD_SIZES.iter().position(|(n, _)| *n == s.card_size_name()).unwrap_or(1);
                s.card_size = CARD_SIZES[(at as i32 + step).clamp(0, CARD_SIZES.len() as i32 - 1) as usize].1;
            }
            _ => {}
        }
    }

    fn accept(&mut self) -> Option<Effect> {
        match (self.page, self.row) {
            (Page::Main, 0) => return Some(Effect::Resume),
            (Page::Main, 1) => self.open_page(Page::Display),
            (Page::Main, 2) => self.open_page(Page::Card),
            (Page::Main, 3) => self.open_page(Page::Keys),
            (Page::Main, 4) => self.open_page(Page::Controls),
            (Page::Main, LANGUAGE) => self.open_page(Page::Language),
            (Page::Language, 0) if self.needs_english() => return self.get_english(),
            (Page::Display, 1) if self.needs_hd_art() => return self.make_hd_art(),
            (Page::Main, 6) => self.open_page(Page::Restart),
            (Page::Main, 7) => return Some(Effect::Quit),
            (Page::Keys, row) | (Page::Controls, row) if row < ACTIONS.len() => self.listening = true,
            (Page::Keys, _) => self.settings.reset_keys(),
            (Page::Controls, _) => self.settings.reset_controls(),
            (Page::Restart, 1) => return Some(Effect::Restart),
            (Page::Restart, _) => return self.back(),
            _ => self.change(1),
        }
        None
    }

    fn needs_hd_art(&self) -> bool {
        (self.page, self.row) == (Page::Display, 1) && !self.running.hd_installed
    }

    fn make_hd_art(&mut self) -> Option<Effect> {
        if self.running.hd_making.is_some() {
            return None;
        }
        self.notice.clear();
        self.settings.hd_art = true;
        self.settings.hd_art_wanted = true;
        Some(Effect::MakeHdArt)
    }

    fn needs_english(&self) -> bool {
        (self.page, self.row) == (Page::Language, 0) && !self.running.english_installed
    }

    fn get_english(&mut self) -> Option<Effect> {
        self.settings.english = true;
        self.notice.clear();
        self.running.fetching.is_empty().then_some(Effect::GetEnglish)
    }

    fn clear(&mut self) {
        match (self.page, self.row) {
            (Page::Keys, row) if row < ACTIONS.len() => self.settings.keys[row].clear(),
            (Page::Controls, row) if row < ACTIONS.len() => self.settings.controls[row].clear(),
            _ => {}
        }
    }

    /// Paints the menu over the whole output, when it changed since it was last painted. Says whether it did.
    pub fn paint(&mut self, canvas: &mut Canvas, (width, height): (u32, u32)) -> bool {
        if self.drawn == self.revision && canvas.width == width && canvas.height == height {
            return false;
        }
        self.drawn = self.revision;
        canvas.clear(width, height);
        let s = height as f32 / 1080.;
        // the game dims behind the menu, which pauses it
        canvas.bar((0., 0., width as f32, height as f32), DIM, DIM);
        let rows = self.rows();
        let shown = rows.len().min(VISIBLE);
        let (row_h, head, foot) = (58. * s, 120. * s, 152. * s);
        let w = (920. * s).min(width as f32 - 40. * s);
        let h = head + shown as f32 * row_h + foot;
        let (x, y) = (((width as f32 - w) / 2.).round(), ((height as f32 - h) / 2.).round());
        // a thin gilt edge, then the panel, warm and dark like the game's own
        canvas.rounded((x - 2. * s, y - 2. * s, w + 4. * s, h + 4. * s), 20. * s, GILT, GILT_DARK);
        canvas.rounded((x, y, w, h), 18. * s, PANEL_TOP, PANEL_BOTTOM);
        canvas.text_centered(self.page.title(), (x + w / 2., y + 66. * s), 40. * s, CREAM);
        canvas.bar((x + 60. * s, y + 92. * s, w / 2. - 60. * s, 2. * s), GILT_CLEAR, GILT);
        canvas.bar((x + w / 2., y + 92. * s, w / 2. - 60. * s, 2. * s), GILT, GILT_CLEAR);
        self.hits.clear();
        for (i, (label, value)) in rows.iter().enumerate().skip(self.offset).take(shown) {
            let top = y + head + (i - self.offset) as f32 * row_h;
            let selected = i == self.row;
            self.hits.push((x + 24. * s, top, w - 48. * s, row_h));
            if selected {
                canvas.bar((x + 24. * s, top + 4. * s, w - 48. * s, row_h - 8. * s), RED, RED_CLEAR);
                canvas.triangle((x + 50. * s, top + row_h / 2.), 16. * s, true, CREAM);
            }
            let baseline = top + row_h / 2. + 10. * s;
            canvas.text(label, (x + 76. * s, baseline), 28. * s, if selected { CREAM } else { CREAM_DIM });
            if self.listening && selected {
                canvas.text_right("Press one...", (x + w - 64. * s, baseline), 26. * s, GOLD);
            } else if !value.is_empty() {
                let right = x + w - 64. * s;
                canvas.text_right(value, (right, baseline), 26. * s, if selected { GOLD } else { GOLD_DIM });
                // arrows on a value that steps
                if selected && self.steps() {
                    let width = canvas.measure(value, 26. * s);
                    canvas.triangle((right - width - 18. * s, top + row_h / 2.), 12. * s, false, GOLD);
                    canvas.triangle((right + 18. * s, top + row_h / 2.), 12. * s, true, GOLD);
                }
            }
        }
        if rows.len() > VISIBLE {
            let more = format!("{} - {} of {}", self.offset + 1, self.offset + shown, rows.len());
            canvas.text_right(&more, (x + w - 64. * s, y + 84. * s), 20. * s, CREAM_DIM);
        }
        let below = y + head + shown as f32 * row_h;
        canvas.bar((x + 60. * s, below + 14. * s, w - 120. * s, 1. * s), GILT_CLEAR, GILT_CLEAR);
        wrap(canvas, &self.help(), (x + 60. * s, below + 50. * s), w - 120. * s, 23. * s, if self.notice.is_empty() { CREAM_DIM } else { GOLD });
        canvas.text_centered(
            "Arrows: choose and change    Enter: select    Esc or Backspace: back",
            (x + w / 2., y + h - 22. * s),
            20. * s,
            HINT,
        );
        true
    }

    /// Whether the chosen row has a value the arrows step.
    fn steps(&self) -> bool {
        match (self.page, self.row) {
            (Page::Display, 1) => self.running.hd_making.is_none(),
            (Page::Language, 1) => !self.running.launcher,
            (page, _) => matches!(page, Page::Display | Page::Card | Page::Language),
        }
    }
}

/// A short note, for the first seconds of play, on a canvas of its own size, for a picture of a height. Says where it goes on the picture.
pub fn toast(canvas: &mut Canvas, text: &str, height: u32) -> (f32, f32) {
    let s = height as f32 / 1080.;
    let size = 24. * s;
    let w = (canvas.measure(text, size) + 48. * s).ceil();
    let h = (54. * s).ceil();
    canvas.clear(w as u32 + 2, h as u32 + 2);
    canvas.rounded((0., 0., w + 2., h), 12. * s, GILT, GILT_DARK);
    canvas.rounded((1., 1., w, h - 2.), 11. * s, PANEL_TOP, PANEL_BOTTOM);
    canvas.text(text, (1. + 24. * s, 1. + 35. * s), size, CREAM);
    (28. * s, 28. * s)
}

/// Text broken into lines across a width, two at most.
pub fn wrap(canvas: &mut Canvas, text: &str, (x, baseline): (f32, f32), width: f32, size: f32, color: Rgba) {
    let mut line = String::new();
    let mut lines = Vec::new();
    for word in text.split(' ') {
        let next = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if canvas.measure(&next, size) > width && !line.is_empty() {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = next;
        }
    }
    lines.push(line);
    for (i, line) in lines.iter().take(2).enumerate() {
        canvas.text(line, (x, baseline + i as f32 * size * 1.35), size, color);
    }
}

fn switch(choice: Switch) -> String {
    match choice {
        Switch::Auto => "Auto",
        Switch::On => "On",
        Switch::Off => "Off",
    }
    .into()
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

const DIM: Rgba = rgb(2, 20, 30, 0.6);
pub const PANEL_TOP: Rgba = rgb(12, 92, 112, 0.97);
pub const PANEL_BOTTOM: Rgba = rgb(5, 52, 72, 0.97);
pub const GILT: Rgba = rgb(255, 190, 110, 0.95);
pub const GILT_DARK: Rgba = rgb(226, 138, 76, 0.95);
pub const GILT_CLEAR: Rgba = rgb(255, 190, 110, 0.0);
pub const CREAM: Rgba = rgb(255, 255, 246, 1.);
pub const CREAM_DIM: Rgba = rgb(206, 234, 236, 0.9);
pub const GOLD: Rgba = rgb(255, 226, 140, 1.);
const GOLD_DIM: Rgba = rgb(236, 208, 140, 0.9);
pub const HINT: Rgba = rgb(160, 206, 212, 0.9);
/// The pink of the game's chosen button, which fades away to the right.
pub const RED: Rgba = rgb(240, 92, 128, 0.95);
pub const RED_CLEAR: Rgba = rgb(240, 92, 128, 0.0);

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Menu {
        let mut menu = Menu::new(Settings::default());
        menu.toggle();
        menu
    }

    #[test]
    fn the_pages_open_and_close_back_to_where_they_were() {
        let mut menu = menu();
        menu.input(Input::Down);
        menu.input(Input::Accept);
        assert_eq!(menu.page, Page::Display);
        assert_eq!(menu.input(Input::Back), None);
        assert_eq!((menu.page, menu.row), (Page::Main, 1));
        assert_eq!(menu.input(Input::Back), Some(Effect::Resume));
    }

    #[test]
    fn a_value_steps_both_ways_and_stays_in_range() {
        let mut menu = menu();
        menu.open_page(Page::Display);
        for _ in 0..12 {
            menu.input(Input::Right);
        }
        assert_eq!(menu.settings.resolution, 8);
        menu.input(Input::Left);
        assert_eq!(menu.settings.resolution, 7);
    }

    #[test]
    fn the_hd_art_is_made_once_then_switched() {
        let mut menu = menu();
        menu.open_page(Page::Display);
        menu.input(Input::Down);
        assert_eq!(menu.input(Input::Accept), Some(Effect::MakeHdArt));
        menu.running.hd_making = Some(12);
        assert_eq!((menu.input(Input::Accept), menu.hd_art().as_str()), (None, "Being made, 12%"));
        assert!(menu.settings.hd_art && menu.settings.hd_art_wanted);
        menu.running.hd_making = None;
        menu.running.hd_installed = true;
        menu.input(Input::Accept);
        assert!(!menu.settings.hd_art);
    }

    #[test]
    fn the_language_is_downloaded_first_and_waits_for_a_restart() {
        let mut menu = menu();
        menu.select(LANGUAGE);
        menu.input(Input::Accept);
        assert_eq!(menu.page, Page::Language);
        assert_eq!(menu.input(Input::Accept), Some(Effect::GetEnglish));
        menu.running.fetching = "Downloading".into();
        assert_eq!(menu.input(Input::Accept), None, "once is enough");
        menu.running.fetching.clear();
        assert!(menu.settings.english);
        assert_eq!(menu.language(), "Japanese");
        menu.running.english_installed = true;
        menu.running.english = true;
        assert_eq!(menu.language(), "English");
        menu.input(Input::Right);
        assert!(!menu.settings.english);
        assert_eq!(menu.language(), "Japanese, after a restart");
        menu.input(Input::Back);
        // the row under it asks before it restarts, and comes back to itself
        menu.input(Input::Down);
        menu.input(Input::Accept);
        assert_eq!(menu.page, Page::Restart);
        menu.input(Input::Back);
        assert_eq!((menu.page, menu.row), (Page::Main, LANGUAGE + 1));
    }

    #[test]
    fn a_key_is_bound_by_pressing_it_and_escape_leaves_it() {
        let mut menu = menu();
        menu.open_page(Page::Keys);
        menu.input(Input::Accept);
        assert_eq!(menu.listening(), Some(true));
        menu.input(Input::Key(Key::H));
        assert_eq!(menu.settings.keys[0], vec![Key::H]);
        menu.input(Input::Accept);
        menu.input(Input::Key(Key::Escape));
        assert_eq!(menu.settings.keys[0], vec![Key::H]);
        assert_eq!(menu.listening(), None);
    }

    #[test]
    fn the_menu_paints_once_for_each_change() {
        let mut menu = menu();
        let mut canvas = Canvas::new();
        assert!(menu.paint(&mut canvas, (960, 540)));
        assert!(!menu.paint(&mut canvas, (960, 540)));
        menu.input(Input::Down);
        assert!(menu.paint(&mut canvas, (960, 540)));
        // the middle of the panel is opaque, the corners only dimmed
        assert!(canvas.at(480, 270)[3] > 240);
        assert!(canvas.at(2, 2)[3] < 200);
    }

    #[test]
    fn the_mouse_chooses_the_row_under_it() {
        let mut menu = menu();
        let mut canvas = Canvas::new();
        menu.paint(&mut canvas, (1920, 1080));
        let (x, y, w, h) = menu.hits[2];
        menu.input(Input::Point(x + w / 2., y + h / 2.));
        assert_eq!(menu.row, 2);
    }
}
