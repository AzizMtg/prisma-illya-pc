//! What the player chose in the options, kept in `settings.txt` in the data folder, one `name = value` a line.
//! A line the program does not know, or a value it cannot read, is left at its default, so an older or newer file still loads.
use crate::layout::{Corner, Mode};
use sdl3::{gamepad::Button, keyboard::Scancode as Key};
use std::path::{Path, PathBuf};
use zakuro_core::services::hid::PadState as Pad;

/// A choice the program can make by itself: frame interpolation, and v-sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    Off,
    On,
    /// On while the PC keeps the game at full speed with it, off while it does not, see main's Adaptive.
    Auto,
}

impl Switch {
    pub const ALL: [Switch; 3] = [Switch::Auto, Switch::On, Switch::Off];

    pub fn name(self) -> &'static str {
        match self {
            Switch::Off => "off",
            Switch::On => "on",
            Switch::Auto => "auto",
        }
    }

    pub fn parse(text: &str) -> Option<Switch> {
        Switch::ALL.into_iter().find(|s| s.name() == text)
    }
}

/// The height of the wheel of cards, as a share of the picture's.
pub const CARD_SIZES: [(&str, f32); 3] = [("small", 0.34), ("medium", crate::layout::HEIGHT), ("large", 0.52)];

/// Everything the player can bind to a key or a controller's button: the console's buttons and the program's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Console(Pad),
    /// The circle pad pushed one way, which the left stick also does.
    Circle(Direction),
    Menu,
    Card,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// The actions in the order the controls page lists them, with the names they have there and in the file.
pub const ACTIONS: [(Action, &str, &str); 23] = [
    (Action::Console(Pad::A), "A (confirm)", "a"),
    (Action::Console(Pad::B), "B (back)", "b"),
    (Action::Console(Pad::X), "X", "x"),
    (Action::Console(Pad::Y), "Y", "y"),
    (Action::Console(Pad::L), "L", "l"),
    (Action::Console(Pad::R), "R", "r"),
    (Action::Console(Pad::ZL), "ZL", "zl"),
    (Action::Console(Pad::ZR), "ZR", "zr"),
    (Action::Console(Pad::START), "Start", "start"),
    (Action::Console(Pad::SELECT), "Select", "select"),
    (Action::Console(Pad::UP), "D-pad up", "up"),
    (Action::Console(Pad::DOWN), "D-pad down", "down"),
    (Action::Console(Pad::LEFT), "D-pad left", "left"),
    (Action::Console(Pad::RIGHT), "D-pad right", "right"),
    (Action::Circle(Direction::Up), "Circle pad up", "circle_up"),
    (Action::Circle(Direction::Down), "Circle pad down", "circle_down"),
    (Action::Circle(Direction::Left), "Circle pad left", "circle_left"),
    (Action::Circle(Direction::Right), "Circle pad right", "circle_right"),
    (Action::Menu, "Options menu", "menu"),
    (Action::Card, "Cards on/off", "card"),
    (Action::Fullscreen, "Fullscreen", "fullscreen"),
    // the touch screen is the mouse, and these two have no controller default
    (Action::Console(Pad::C_STICK_UP), "C stick up", "cstick_up"),
    (Action::Console(Pad::C_STICK_DOWN), "C stick down", "cstick_down"),
];

/// What the controls page shows as unbound.
pub const NONE: &str = "-";

/// The keys bound to an action by default. Enter and Space confirm, Backspace goes back and Escape opens the options, as in most PC games.
fn default_keys(action: Action) -> Vec<Key> {
    use Key::*;
    match action {
        Action::Console(pad) => match pad {
            Pad::A => vec![Return, Space, J],
            Pad::B => vec![Backspace, K],
            Pad::X => vec![C, I],
            Pad::Y => vec![V, U],
            Pad::L => vec![Q],
            Pad::R => vec![E],
            Pad::ZL => vec![Z],
            Pad::ZR => vec![X],
            Pad::START => vec![F],
            Pad::SELECT => vec![G],
            Pad::UP => vec![Up],
            Pad::DOWN => vec![Down],
            Pad::LEFT => vec![Left],
            Pad::RIGHT => vec![Right],
            _ => vec![],
        },
        Action::Circle(Direction::Up) => vec![W],
        Action::Circle(Direction::Down) => vec![S],
        Action::Circle(Direction::Left) => vec![A],
        Action::Circle(Direction::Right) => vec![D],
        Action::Menu => vec![Escape, F1],
        Action::Card => vec![Tab],
        Action::Fullscreen => vec![F11],
    }
}

/// A controller's control: a button, or a trigger pulled past half way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Button(Button),
    LeftTrigger,
    RightTrigger,
}

impl Control {
    pub fn name(self) -> String {
        match self {
            Control::Button(button) => button.string(),
            Control::LeftTrigger => "lefttrigger".into(),
            Control::RightTrigger => "righttrigger".into(),
        }
    }

    fn parse(text: &str) -> Option<Control> {
        match text {
            "lefttrigger" => Some(Control::LeftTrigger),
            "righttrigger" => Some(Control::RightTrigger),
            other => Button::from_string(other).map(Control::Button),
        }
    }

    /// The name the controls page shows, by the labels of an Xbox controller.
    pub fn label(self) -> &'static str {
        match self {
            Control::Button(button) => match button {
                Button::South => "A",
                Button::East => "B",
                Button::West => "X",
                Button::North => "Y",
                Button::LeftShoulder => "LB",
                Button::RightShoulder => "RB",
                Button::Start => "Start",
                Button::Back => "Back",
                Button::Guide => "Guide",
                Button::LeftStick => "Left stick click",
                Button::RightStick => "Right stick click",
                Button::DPadUp => "D-pad up",
                Button::DPadDown => "D-pad down",
                Button::DPadLeft => "D-pad left",
                Button::DPadRight => "D-pad right",
                _ => "Other button",
            },
            Control::LeftTrigger => "LT",
            Control::RightTrigger => "RT",
        }
    }
}

/// A controller's controls bound to an action by default, by its labels on an Xbox pad, so its A confirms as the console's A does.
/// The sticks are the circle pad and the C stick, and pressing them, which the console cannot, opens the options and shows or hides the card.
fn default_controls(action: Action) -> Vec<Control> {
    use Button::*;
    let button = |b| vec![Control::Button(b)];
    match action {
        Action::Console(pad) => match pad {
            Pad::A => button(South),
            Pad::B => button(East),
            Pad::X => button(North),
            Pad::Y => button(West),
            Pad::L => button(LeftShoulder),
            Pad::R => button(RightShoulder),
            Pad::ZL => vec![Control::LeftTrigger],
            Pad::ZR => vec![Control::RightTrigger],
            Pad::START => button(Start),
            Pad::SELECT => button(Back),
            Pad::UP => button(DPadUp),
            Pad::DOWN => button(DPadDown),
            Pad::LEFT => button(DPadLeft),
            Pad::RIGHT => button(DPadRight),
            _ => vec![],
        },
        Action::Circle(_) => vec![],
        Action::Menu => button(LeftStick),
        Action::Card => button(RightStick),
        Action::Fullscreen => vec![],
    }
}

/// A language by its name in the file and on the command line, whether it is English.
pub fn parse_language(text: &str) -> Option<bool> {
    match text {
        "english" => Some(true),
        "japanese" => Some(false),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Whether the game runs in English, where the patch is installed, or in Japanese as it was made, see english::installed.
    pub english: bool,
    /// Whether a newer translation is downloaded by itself when the game starts.
    pub english_updates: bool,
    pub resolution: u32,
    pub fullscreen: bool,
    pub smoothing: Switch,
    /// Drawing a picture in between each two of the game's own, when it draws 30 a second, as it does in its fights.
    /// and whether a picture waits for the screen's next refresh, or shows as soon as it is ready, which can tear.
    pub vsync: Switch,
    /// Whether the story's drawings are the upscaled ones, where they are installed, see engine::hd_art.
    pub hd_art: bool,
    /// Whether the player asked for them and they are still to be made.
    pub hd_art_wanted: bool,
    /// The game's sound, 0 to 100.
    pub volume: u8,
    /// Whether the wheel of cards shows in fights, and then whether it goes away while it is of no use.
    pub card: bool,
    pub card_mode: Mode,
    pub card_corner: Corner,
    pub card_size: f32,
    /// What each action is bound to, in the order of ACTIONS.
    pub keys: Vec<Vec<Key>>,
    pub controls: Vec<Vec<Control>>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            english: true,
            english_updates: true,
            resolution: 3,
            fullscreen: false,
            smoothing: Switch::Auto,
            vsync: Switch::Auto,
            hd_art: true,
            hd_art_wanted: false,
            volume: 100,
            card: true,
            card_mode: Mode::Auto,
            card_corner: Corner::BottomRight,
            card_size: crate::layout::HEIGHT,
            keys: ACTIONS.iter().map(|&(action, ..)| default_keys(action)).collect(),
            controls: ACTIONS.iter().map(|&(action, ..)| default_controls(action)).collect(),
        }
    }
}

impl Settings {
    pub fn path(data: &Path) -> PathBuf {
        data.join("settings.txt")
    }

    /// The settings in the data folder, the defaults where it has none.
    pub fn load(data: &Path) -> Settings {
        let mut settings = Settings::default();
        let text = std::fs::read_to_string(Settings::path(data)).ok();
        for line in text.unwrap_or_default().lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some((name, value)) = line.split_once('=') {
                settings.set(name.trim(), value.trim());
            }
        }
        settings
    }

    fn set(&mut self, name: &str, value: &str) {
        let on = |value: &str| match value {
            "on" | "true" | "yes" => Some(true),
            "off" | "false" | "no" => Some(false),
            _ => None,
        };
        match name {
            "language" => self.english = parse_language(value).unwrap_or(self.english),
            "language_updates" => self.english_updates = on(value).unwrap_or(self.english_updates),
            "resolution" => self.resolution = value.parse().ok().filter(|r| (1..=8).contains(r)).unwrap_or(self.resolution),
            "fullscreen" => self.fullscreen = on(value).unwrap_or(self.fullscreen),
            "interpolation" => self.smoothing = Switch::parse(value).unwrap_or(self.smoothing),
            "vsync" => self.vsync = Switch::parse(value).unwrap_or(self.vsync),
            "hd_art" => self.hd_art = on(value).unwrap_or(self.hd_art),
            "hd_art_wanted" => self.hd_art_wanted = on(value).unwrap_or(self.hd_art_wanted),
            "volume" => self.volume = value.parse().ok().filter(|v| *v <= 100).unwrap_or(self.volume),
            "card" => self.card = on(value).unwrap_or(self.card),
            "card_mode" => self.card_mode = Mode::parse(value).filter(|m| *m != Mode::Hidden).unwrap_or(self.card_mode),
            "card_corner" => self.card_corner = Corner::parse(value).unwrap_or(self.card_corner),
            "card_size" => self.card_size = CARD_SIZES.iter().find(|(n, _)| *n == value).map_or(self.card_size, |&(_, s)| s),
            _ => {
                let binding = |prefix: &str| name.strip_prefix(prefix).and_then(|n| ACTIONS.iter().position(|&(_, _, file)| file == n));
                if let Some(i) = binding("key.") {
                    self.keys[i] = value.split(',').map(str::trim).filter_map(Key::from_name).collect();
                } else if let Some(i) = binding("pad.") {
                    self.controls[i] = value.split(',').map(str::trim).filter_map(Control::parse).collect();
                }
            }
        }
    }

    pub fn card_size_name(&self) -> &'static str {
        CARD_SIZES.iter().min_by(|a, b| (a.1 - self.card_size).abs().total_cmp(&(b.1 - self.card_size).abs())).map_or("medium", |(n, _)| n)
    }

    pub fn to_text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        let mut text = String::from("# Fate/kaleid liner Prisma Illya for PC, the options as the menu left them. Esc opens the menu in the game.\n");
        text += &format!("language = {}\n", if self.english { "english" } else { "japanese" });
        text += &format!("language_updates = {}\n", on(self.english_updates));
        text += &format!("resolution = {}\n", self.resolution);
        text += &format!("fullscreen = {}\n", on(self.fullscreen));
        text += &format!("interpolation = {}\n", self.smoothing.name());
        text += &format!("vsync = {}\n", self.vsync.name());
        text += &format!("hd_art = {}\n", on(self.hd_art));
        text += &format!("hd_art_wanted = {}\n", on(self.hd_art_wanted));
        text += &format!("volume = {}\n", self.volume);
        text += &format!("card = {}\n", on(self.card));
        text += &format!("card_mode = {}\n", self.card_mode.name());
        text += &format!("card_corner = {}\n", self.card_corner.name());
        text += &format!("card_size = {}\n", self.card_size_name());
        for (i, &(_, _, file)) in ACTIONS.iter().enumerate() {
            let keys: Vec<&str> = self.keys[i].iter().map(|k| k.name()).collect();
            text += &format!("key.{file} = {}\n", keys.join(", "));
        }
        for (i, &(_, _, file)) in ACTIONS.iter().enumerate() {
            let controls: Vec<String> = self.controls[i].iter().map(|c| c.name()).collect();
            text += &format!("pad.{file} = {}\n", controls.join(", "));
        }
        text
    }

    pub fn save(&self, data: &Path) {
        let path = Settings::path(data);
        let partial = path.with_extension("txt.new");
        if let Err(e) = std::fs::write(&partial, self.to_text()).and_then(|()| std::fs::rename(&partial, &path)) {
            log::warn!("Could not save the options to {}: {e}", path.display());
        }
    }

    /// Binds a key to an action alone, taking it from any other action it was bound to, so a key does one thing.
    pub fn bind_key(&mut self, action: usize, key: Key) {
        for keys in &mut self.keys {
            keys.retain(|k| *k != key);
        }
        self.keys[action] = vec![key];
    }

    pub fn bind_control(&mut self, action: usize, control: Control) {
        for controls in &mut self.controls {
            controls.retain(|c| *c != control);
        }
        self.controls[action] = vec![control];
    }

    pub fn reset_keys(&mut self) {
        self.keys = Settings::default().keys;
    }

    pub fn reset_controls(&mut self) {
        self.controls = Settings::default().controls;
    }

    /// What the card does, Hidden when it is off.
    pub fn card_shown_mode(&self) -> Mode {
        if self.card {
            self.card_mode
        } else {
            Mode::Hidden
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_as_they_were_saved() {
        let mut settings = Settings { english: false, english_updates: false, resolution: 5, smoothing: Switch::Off, vsync: Switch::Off, card: false, hd_art: false, hd_art_wanted: true, volume: 40, ..Default::default() };
        settings.card_corner = Corner::TopLeft;
        settings.card_size = 0.52;
        settings.bind_key(0, Key::H);
        settings.bind_control(1, Control::Button(Button::North));
        let mut back = Settings::default();
        for line in settings.to_text().lines() {
            if let Some((name, value)) = line.split_once('=') {
                back.set(name.trim(), value.trim());
            }
        }
        assert_eq!(back, settings);
    }

    #[test]
    fn a_key_bound_to_one_action_leaves_the_others() {
        let mut settings = Settings::default();
        // Space confirms by default, and moves to Y here
        settings.bind_key(3, Key::Space);
        assert_eq!(settings.keys[3], vec![Key::Space]);
        assert!(!settings.keys[0].contains(&Key::Space));
        assert!(settings.keys[0].contains(&Key::Return));
    }

    #[test]
    fn every_console_button_and_the_menu_have_a_key_by_default() {
        let settings = Settings::default();
        for (i, &(action, label, _)) in ACTIONS.iter().enumerate() {
            let essential = !matches!(action, Action::Console(Pad::C_STICK_UP | Pad::C_STICK_DOWN));
            assert!(!essential || !settings.keys[i].is_empty(), "{label}");
        }
    }

    #[test]
    fn a_file_with_lines_it_does_not_know_still_loads() {
        let mut settings = Settings::default();
        settings.set("resolution", "twelve");
        settings.set("shader_cache", "on");
        settings.set("key.nothing", "A");
        assert_eq!(settings, Settings::default());
    }
}
