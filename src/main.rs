//! Fate/kaleid liner Prisma Illya (3DS, Japan) as a PC game, on one screen.
//! The game's own code runs, compiled for the PC when it starts. Mido and Zakuro stand in for the console.
// no console window beside the game, output still goes where it is redirected
#![cfg_attr(windows, windows_subsystem = "windows")]
mod desktop;
mod draw;
mod engine;
mod english;
mod hd;
mod layout;
mod menu;
mod net;
mod picture;
mod settings;
mod setup;

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::Instant,
};
use zakuro_common::Screen;
use zakuro_core::{services::hid::PadState as Pad, FrameOutcome};

pub type Result<T> = mido::Result<T>;

/// Whether RecompLauncher started the program. It sets the game up and updates it, so nothing here does then.
pub fn launcher() -> bool {
    std::env::var_os("RECOMPLAUNCHER").is_some_and(|v| v == "1")
}

struct Options {
    game: Option<PathBuf>,
    data: PathBuf,
    /// What the command line sets over the options the player chose in the menu.
    english: Option<bool>,
    hd_art: Option<bool>,
    resolution: Option<u32>,
    fullscreen: bool,
    smoothing: Option<settings::Switch>,
    /// How the wheel of cards shows and where, when given, over what the player chose last time.
    panel: Option<layout::Mode>,
    corner: Option<layout::Corner>,
    /// Testing: run this many frames, without a window, from a saved state, saving the composed pictures of some frames.
    frames: Option<u64>,
    headless: bool,
    load: Option<PathBuf>,
    dump: BTreeSet<u64>,
    /// Testing: every so many frames, how fast the frames ran and where the time went.
    report: Option<u64>,
    /// Testing: where the steps went, printed at the end, to find code that runs in the interpreter.
    profile: bool,
    /// Testing: buttons to hold from frames on, as `300:A,420:DOWN+A,500:@160x180`, each for six frames.
    script: Vec<(u64, Pad, Option<(u16, u16)>)>,
    /// Testing: frames to save the machine's state at, to files.
    save_at: Vec<(u64, PathBuf)>,
    /// Testing: the menu open on a page and a row, as `display:2`, so the pictures saved show it.
    menu: Option<(String, usize)>,
    /// Testing: the frames to turn the upscaled story art off or on at, as the menu would.
    switch_hd_art: Vec<u64>,
    /// Testing: a frame to choose the other language at, as the menu would.
    switch_language: Option<u64>,
    /// Shows the setup though the game was set up before.
    setup: bool,
    /// Testing: saves a picture of the setup.
    setup_picture: Option<PathBuf>,
    /// Gets the translation, or a newer one, and ends.
    get_english: bool,
    /// Makes the HD story art and ends.
    make_hd_art: bool,
    /// Testing: a resolution to change to at a frame, as the menu would, as `13200:2`.
    rescale_at: Option<(u64, u32)>,
}

const USAGE: &str = "prisma-illya [--game FILE] [--data DIR] [--setup] [--get-english] [--make-hd-art] [--language english|japanese] [--hd-art on|off] [--resolution 1-8] [--fullscreen] [--interpolation auto|on|off] [--no-interpolation] [--panel auto|always|hidden] [--panel-corner bottom-right|bottom-left|top-left|top-right]\nEsc in the game opens the options.";

/// Where the saves, settings and caches go by default.
fn default_data() -> PathBuf {
    if let Some(data) = mido::profile::launcher() {
        return data;
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("prisma-illya-pc")
}

impl Options {
    fn parse() -> Result<Options> {
        let mut options = Options {
            game: None,
            data: default_data(),
            english: None,
            hd_art: None,
            resolution: None,
            fullscreen: false,
            smoothing: None,
            panel: None,
            corner: None,
            frames: None,
            headless: false,
            load: None,
            dump: BTreeSet::new(),
            report: None,
            profile: false,
            script: Vec::new(),
            save_at: Vec::new(),
            menu: None,
            rescale_at: None,
            switch_hd_art: Vec::new(),
            switch_language: None,
            setup: false,
            setup_picture: None,
            get_english: false,
            make_hd_art: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => (flag.to_owned(), Some(value.to_owned())),
                _ => (arg.clone(), None),
            };
            let mut value = || inline.clone().or_else(|| args.next()).ok_or_else(|| format!("{flag} needs a value\n{USAGE}"));
            match flag.as_str() {
                "--game" => options.game = Some(PathBuf::from(value()?)),
                "--data" => options.data = PathBuf::from(value()?),
                "--language" => options.english = Some(settings::parse_language(&value()?).ok_or("--language takes english or japanese")?),
                "--hd-art" => {
                    options.hd_art = Some(match value()?.as_str() {
                        "on" => true,
                        "off" => false,
                        _ => return Err("--hd-art takes on or off".into()),
                    })
                }
                "--resolution" => {
                    options.resolution = Some(value()?.parse().ok().filter(|r| (1..=8).contains(r)).ok_or("--resolution takes 1 to 8")?)
                }
                "--fullscreen" => options.fullscreen = true,
                "--no-interpolation" => options.smoothing = Some(settings::Switch::Off),
                "--interpolation" => {
                    options.smoothing = Some(settings::Switch::parse(&value()?).ok_or("--interpolation takes auto, on or off")?)
                }
                "--panel" => options.panel = Some(layout::Mode::parse(&value()?).ok_or("--panel takes auto, always or hidden")?),
                "--panel-corner" => {
                    options.corner = Some(layout::Corner::parse(&value()?).ok_or("--panel-corner takes bottom-right, bottom-left, top-left or top-right")?)
                }
                "--frames" => options.frames = Some(value()?.parse()?),
                "--headless" => options.headless = true,
                "--report" => options.report = Some(value()?.parse().ok().filter(|n| *n > 0).ok_or("--report takes a number of frames")?),
                "--profile" => options.profile = true,
                "--input" => options.script = parse_script(&value()?)?,
                "--save-state" => {
                    let spec = value()?;
                    let (frame, path) = spec.split_once(':').ok_or("--save-state takes FRAME:FILE")?;
                    options.save_at.push((frame.parse()?, PathBuf::from(path)));
                }
                "--rescale-at" => {
                    let spec = value()?;
                    let (frame, scale) = spec.split_once(':').ok_or("--rescale-at takes FRAME:SCALE")?;
                    options.rescale_at = Some((frame.parse()?, scale.parse()?));
                }
                "--switch-hd-art" => options.switch_hd_art = value()?.split(',').map(str::parse).collect::<std::result::Result<_, _>>()?,
                "--switch-language" => options.switch_language = Some(value()?.parse()?),
                "--setup" => options.setup = true,
                "--setup-picture" => options.setup_picture = Some(PathBuf::from(value()?)),
                "--make-hd-art" => options.make_hd_art = true,
                "--get-english" => options.get_english = true,
                "--menu" => {
                    let spec = value()?;
                    let (page, row) = spec.split_once(':').unwrap_or((&spec, "0"));
                    options.menu = Some((page.to_owned(), row.parse()?));
                }
                "--load" => options.load = Some(PathBuf::from(value()?)),
                "--dump" => {
                    for frame in value()?.split(',') {
                        options.dump.insert(frame.trim().parse()?);
                    }
                }
                "--help" | "-h" => {
                    println!("{USAGE}");
                    std::process::exit(0);
                }
                // a game file given on its own, as when it is dropped on the program
                other if !other.starts_with("--") && options.game.is_none() => options.game = Some(PathBuf::from(other)),
                other => return Err(format!("unknown option {other}\n{USAGE}").into()),
            }
        }
        // its mode for a TV
        if launcher() && std::env::var_os("RECOMPLAUNCHER_MODE").is_some_and(|m| m == "bigpicture") {
            options.fullscreen = true;
        }
        if options.headless && options.frames.is_none() {
            return Err("--headless needs --frames".into());
        }
        Ok(options)
    }
}

/// A testing script of buttons held from frames on, see Options::script.
fn parse_script(spec: &str) -> Result<Vec<(u64, Pad, Option<(u16, u16)>)>> {
    let mut script = Vec::new();
    for entry in spec.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let (frame, buttons) = entry.split_once(':').ok_or_else(|| format!("{entry}: an input is FRAME:BUTTONS"))?;
        let (mut held, mut touch) = (Pad::empty(), None);
        for name in buttons.split('+').map(str::trim) {
            if let Some((x, y)) = name.strip_prefix('@').and_then(|at| at.split_once('x')) {
                touch = Some((x.parse()?, y.parse()?));
                continue;
            }
            held |= match name.to_ascii_uppercase().as_str() {
                "A" => Pad::A,
                "B" => Pad::B,
                "X" => Pad::X,
                "Y" => Pad::Y,
                "L" => Pad::L,
                "R" => Pad::R,
                "ZL" => Pad::ZL,
                "ZR" => Pad::ZR,
                "START" => Pad::START,
                "SELECT" => Pad::SELECT,
                "UP" => Pad::UP,
                "DOWN" => Pad::DOWN,
                "LEFT" => Pad::LEFT,
                "RIGHT" => Pad::RIGHT,
                other => return Err(format!("{other}: no such button").into()),
            };
        }
        script.push((frame.parse()?, held, touch));
    }
    Ok(script)
}

/// The game file the player chose before, kept in the data folder.
fn remembered(data: &Path) -> Option<PathBuf> {
    let path = PathBuf::from(std::fs::read_to_string(data.join("game.txt")).ok()?.trim());
    path.exists().then_some(path)
}

fn remember(data: &Path, game: &Path) {
    if let Err(e) = std::fs::create_dir_all(data).and_then(|()| std::fs::write(data.join("game.txt"), game.to_string_lossy().as_bytes())) {
        log::warn!("Could not remember the game file: {e}");
    }
}

fn save_ppm(path: &Path, rgba: &[u8], w: u32, h: u32) -> Result<()> {
    let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
    for pixel in rgba.chunks_exact(4).take((w * h) as usize) {
        ppm.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, ppm)?;
    Ok(())
}

fn run() -> Result<()> {
    let mut options = Options::parse()?;
    std::fs::create_dir_all(&options.data)?;
    let game = options.game.clone().or_else(|| remembered(&options.data));
    if let Some(path) = &options.setup_picture {
        let mut canvas = draw::Canvas::with_fonts(Some(&options.data));
        setup::Setup::new(&options.data, game, true).paint(&mut canvas, (1280, 720));
        return save_ppm(path, &canvas.pixels, 1280, 720);
    }
    if options.get_english {
        let game = game.ok_or("--get-english needs --game")?;
        engine::verify(&game)?;
        english::get(&options.data, &game, |step| println!("{step}"))?;
        english::take_up(&options.data);
        println!("english {}", english::version(&options.data).unwrap_or_default());
        return Ok(());
    }
    if options.make_hd_art {
        let game = game.ok_or("--make-hd-art needs --game")?;
        engine::verify(&game)?;
        let making = hd::Making::start(&options.data, &game);
        let mut last = hd::State::Done;
        loop {
            match making.state() {
                hd::State::Done => return Ok(()),
                hd::State::Failed(why) => return Err(why.into()),
                state if state != last => {
                    println!("{state:?}");
                    last = state;
                }
                _ => std::thread::sleep(std::time::Duration::from_millis(200)),
            }
        }
    }
    // the first time, or when the game file is not where it was
    let first = game.is_none() || !settings::Settings::path(&options.data).exists();
    let game = match game {
        None if options.headless => return Err("--headless needs --game".into()),
        // a launcher asked for all of it, only the translation may still have to come
        Some(game) if !options.headless && !options.setup && launcher() => {
            if let Err(e) = engine::verify(&game) {
                mido::profile::wrong_input("game", &e);
                return Err(e);
            }
            let mut settings = settings::Settings::load(&options.data);
            if options.english.unwrap_or(settings.english) && !english::installed(&options.data) {
                let Some((game, english, hd_art)) = setup::run(&options.data, Some(game), true, true)? else { return Ok(()) };
                if hd_art && engine::hd_art(&options.data).is_none() {
                    options.hd_art = Some(true);
                }
                // Japanese for now, when it could not be downloaded
                if !english {
                    options.english = None;
                    settings.english = false;
                    settings.save(&options.data);
                }
                game
            } else {
                game
            }
        }
        game if !options.headless && (options.setup || first) => {
            let mut settings = settings::Settings::load(&options.data);
            let Some((game, english, hd_art)) = setup::run(&options.data, game, options.english.unwrap_or(settings.english), false)? else { return Ok(()) };
            settings.english = english;
            settings.hd_art = hd_art;
            settings.hd_art_wanted = hd_art && engine::hd_art(&options.data).is_none();
            settings.save(&options.data);
            game
        }
        game => game.expect("there is one, or the setup asked"),
    };
    engine::verify(&game)?;
    // before the game opens any of its files
    english::take_up(&options.data);
    if !options.headless {
        remember(&options.data, &game);
    }
    options.game = Some(game);
    mido::presenter::run_with_software(|renderer, startup| play(&options, renderer, startup))
}

/// The options as the command line changes them, for this run only.
fn with_options(mut settings: settings::Settings, options: &Options) -> settings::Settings {
    if let Some(english) = options.english {
        settings.english = english;
    }
    if let Some(on) = options.hd_art {
        settings.hd_art = on;
        settings.hd_art_wanted = on;
    }
    if let Some(resolution) = options.resolution {
        settings.resolution = resolution;
    }
    if options.fullscreen {
        settings.fullscreen = true;
    }
    if let Some(smoothing) = options.smoothing {
        settings.smoothing = smoothing;
    }
    match options.panel {
        Some(layout::Mode::Hidden) => settings.card = false,
        Some(mode) => {
            settings.card = true;
            settings.card_mode = mode;
        }
        None => {}
    }
    if let Some(corner) = options.corner {
        settings.card_corner = corner;
    }
    settings
}

/// Starts the game, from a saved state of the machine when there is one, as the options say.
fn start(
    options: &Options,
    settings: &settings::Settings,
    device: Option<std::sync::Arc<zakuro_gpu::SharedDevice>>,
    hardware: bool,
    state: Option<&[u8]>,
) -> Result<(zakuro_core::System, menu::Running)> {
    let game = options.game.as_deref().expect("chosen before");
    let english_installed = english::installed(&options.data);
    let english = settings.english && english_installed;
    let mut system = engine::boot(
        game,
        engine::Boot {
            data: &options.data,
            english,
            resolution: settings.resolution,
            interpolate: settings.smoothing != settings::Switch::Off,
            device,
            hardware,
        },
    )?;
    if let Some(state) = state {
        system.load_state(state)?;
        println!("loaded the state at frame {}", system.frames);
    }
    if options.profile {
        system.enable_profiler();
    }
    // the bottom screen comes down with the frame's transfers, for the card
    system.gpu.compose_top_transfers();
    system.gpu.enable_anisotropy();
    let hd_art = engine::hd_art(&options.data);
    let hd_installed = hd_art.is_some();
    if settings.hd_art {
        system.gpu.set_texture_pack(hd_art);
    }
    println!(
        "display language={} gpu={} scale={} interpolation={}",
        if english { "english" } else { "japanese" },
        system.gpu.draws_on_gpu(),
        system.gpu.scale(),
        system.gpu.interpolates()
    );
    let running = menu::Running {
        resolution: system.gpu.scale(),
        frames_per_second: 60.,
        in_between: system.gpu.interpolates(),
        vsync: true,
        hd_installed,
        hd_making: None,
        english_installed,
        english,
        fetching: String::new(),
        english_version: english::version(&options.data).unwrap_or_default(),
        launcher: launcher(),
    };
    Ok((system, running))
}

/// Frame interpolation and v-sync on Auto, which the program turns off while the emulation of a frame takes too long to keep the game at full speed,
/// interpolation first, and on again once frames take little enough, v-sync first.
/// A frame is a sixtieth of a second. Drawing in between costs about 5 ms a frame in the game's 30 FPS scenes, its fights,
/// and with v-sync a picture that misses a refresh waits for the next, so a frame just too long shows at 30.
struct Adaptive {
    /// The time each of the last frames took to emulate, in milliseconds.
    times: std::collections::VecDeque<f32>,
    /// No change before this frame, so the choice does not flap.
    wait_until: u64,
    /// How many frames in a row went by late with v-sync though they were quick to make, the time of them, and whether it was given up for it.
    /// Some PCs, as laptops with two graphics cards, hold a picture for two refreshes or more.
    waited: (usize, f32),
    held_back: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Interpolation(bool),
    Vsync(bool),
}

impl Adaptive {
    const FRAMES: usize = 90;
    /// Too slow past this, with the presentation's time on top.
    const SLOW: f32 = 14.0;
    /// Fast enough for v-sync under this, and for interpolation too under the other.
    const FAST_VSYNC: f32 = 11.0;
    const FAST_INTERPOLATION: f32 = 8.0;
    /// Frames that take longer than this, over this many, keep the game from its full speed.
    const LATE: f32 = 18.0;
    const WATCHED: usize = 40;

    fn new() -> Adaptive {
        Adaptive { times: std::collections::VecDeque::new(), wait_until: 0, waited: (0, 0.), held_back: false }
    }

    fn reset(&mut self, frame: u64) {
        self.times.clear();
        self.wait_until = frame + 120;
        self.waited = (0, 0.);
        self.held_back = false;
    }

    /// Takes how long a frame took in all, from the one before, and says whether v-sync, on now by its choice on Auto, is what makes the game slow.
    fn shown(&mut self, ms: f32, vsync: Option<bool>) -> bool {
        // a pause or a file being loaded says nothing
        if vsync != Some(true) || ms > 250. {
            self.waited = (0, 0.);
            return false;
        }
        self.waited = (self.waited.0 + 1, self.waited.1 + ms);
        if self.waited.0 < Self::WATCHED {
            return false;
        }
        let mean = self.waited.1 / self.waited.0 as f32;
        self.waited = (0, 0.);
        let quick = self.times.iter().sum::<f32>() / self.times.len().max(1) as f32;
        self.held_back = mean > Self::LATE && quick < Self::SLOW;
        self.held_back
    }

    /// Takes a frame's time, with whether each choice on Auto is on now, none for one that is not on Auto,
    /// and says what changes now, and the typical frame's time that decided it.
    fn frame(&mut self, frame: u64, ms: f32, interpolation: Option<bool>, vsync: Option<bool>) -> Option<(Change, f32)> {
        self.times.push_back(ms);
        if self.times.len() > Self::FRAMES {
            self.times.pop_front();
        }
        if frame < self.wait_until || self.times.len() < Self::FRAMES {
            return None;
        }
        let mut sorted: Vec<f32> = self.times.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        // the median, which a hitch of loading does not move
        let typical = sorted[sorted.len() / 2];
        let change = if typical > Self::SLOW {
            match (interpolation, vsync) {
                (Some(true), _) => Some(Change::Interpolation(false)),
                (_, Some(true)) => Some(Change::Vsync(false)),
                _ => None,
            }
        } else if vsync == Some(false) && !self.held_back && typical < Self::FAST_VSYNC {
            Some(Change::Vsync(true))
        } else if interpolation == Some(false) && typical < Self::FAST_INTERPOLATION {
            Some(Change::Interpolation(true))
        } else {
            None
        };
        if let Some(change) = change {
            self.times.clear();
            // soon after one went off, the next can follow while frames stay slow,
            // longer after one came on, the thresholds apart keep it from going back and forth
            let off = matches!(change, Change::Interpolation(false) | Change::Vsync(false));
            self.wait_until = frame + if off { 60 } else { 300 };
        }
        change.map(|change| (change, typical))
    }
}

/// The overlay's revisions, apart from the card's so that one never passes for the other.
const MENU_REVISION: u64 = 1 << 62;
const NOTE_REVISION: u64 = 1 << 61;

fn play(options: &Options, renderer: mido::presenter::Renderer, startup: &mut mido::presenter::Startup) -> Result<()> {
    let hardware = renderer != mido::presenter::Renderer::Software;
    let saved = settings::Settings::load(&options.data);
    let chosen = with_options(saved.clone(), options);
    let mut desktop = (!options.headless).then(|| desktop::Desktop::open(chosen.fullscreen, renderer)).transpose()?;
    startup.opened(desktop.as_ref().is_some_and(|d| d.shared.is_some()));
    // A device of its own when there is no window, so the screens still come straight from the GPU.
    let device = match desktop.as_ref() {
        Some(desktop) => desktop.shared.clone(),
        None if hardware => zakuro_gpu::SharedDevice::new().map(std::sync::Arc::new).map_err(|e| log::warn!("Vulkan: {e}")).ok(),
        None => None,
    };
    let state = options.load.as_ref().map(std::fs::read).transpose()?;
    // whether pictures wait for the screen's refresh now, which Auto changes
    let mut vsync = chosen.vsync != settings::Switch::Off;
    let (mut system, running) = start(options, &chosen, device.clone(), hardware, state.as_deref())?;
    let first = system.frames;
    if let Some(d) = desktop.as_mut() {
        d.bind(&chosen);
        d.playback.renderer(system.gpu.draws_on_gpu());
        d.configure_pacing(system.gpu.interpolates(), vsync);
    }
    let mut menu = menu::Menu::new(chosen.clone());
    menu.running = running;
    if let Some((page, row)) = &options.menu {
        menu.open_at(page, *row);
    }
    // what the game runs with now, which the menu's choices are compared with
    let mut applied = chosen;

    // a newer translation comes in the background, for the next start, where one was downloaded before
    let get_english = || options.game.as_deref().map(|game| english::Fetch::start(&options.data, game));
    // under a launcher only the version that goes with this program, when that is another
    let newer = |now: String| if launcher() { now != english::MATCHING } else { applied.english_updates };
    let wanted = applied.english && !options.headless && english::version(&options.data).is_some_and(newer);
    let mut fetch = wanted.then(get_english).flatten();
    let mut asked = false;
    let make_hd_art = || options.game.as_deref().map(|game| hd::Making::start(&options.data, game));
    let mut making = (applied.hd_art_wanted && !menu.running.hd_installed && !options.headless).then(make_hd_art).flatten();

    let creator = desktop.as_ref().map(|d| d.canvas.texture_creator());
    let mut pictures = desktop::Pictures::default();
    let mut panel = layout::Panel::new(applied.card_shown_mode(), applied.card_corner);
    panel.size = applied.card_size;
    println!("panel={} panel_corner={}", panel.mode.name(), panel.corner.name());
    let mut overlay = draw::Canvas::with_fonts(Some(&options.data));
    let mut note = draw::Canvas::with_fonts(Some(&options.data));
    let mut note_at: Option<(f32, f32)> = None;
    // what the note says, and since when, in seconds of play
    let mut note_text = ("Esc: options      Tab: cards on or off in fights".to_owned(), 0f32);
    // the screens' pictures of the frame before, which the GPU has finished by now
    let mut screens_before: [Option<zakuro_gpu::ScreenRef>; 2] = [None; 2];
    let mut screens_shown: [Option<zakuro_gpu::ScreenRef>; 2] = [None; 2];
    let mut dump_size;
    let last = options.frames.map_or(u64::MAX, |frames| first + frames);
    let mut report = Report::new(&system);
    let mut adaptive = Adaptive::new();
    let mut frame_before = Instant::now();
    let mut speed = Speed::default();
    // the card fades in the game's time, a frame a sixtieth of a second, so it keeps to the game when the game is slow, and a run from a state shows the same pictures every time
    let clock = Instant::now();
    let mut played = 0u64;
    loop {
        let frame = system.frames + 1;
        if frame > last {
            break;
        }
        let mut input = zakuro_core::services::hid::InputState::default();
        let mut effects = Vec::new();
        if let Some(host) = desktop.as_mut() {
            if !host.poll(menu.open, menu.listening().is_some())? {
                break;
            }
            if host.menu_pressed {
                menu.toggle();
                menu.running.frames_per_second = speed.fps();
                menu.running.in_between = system.gpu.interpolates();
                menu.running.vsync = vsync;
                host.pause_audio()?;
            }
            if host.card_pressed {
                menu.settings.card = !menu.settings.card;
            }
            // the menu's mouse is on the picture, which the menu covers
            let view = host.view();
            for input in host.menu_input.drain(..) {
                let on_picture = |x: f32, y: f32| (x - view.x, y - view.y);
                let input = match input {
                    menu::Input::Point(x, y) => menu::Input::Point(on_picture(x, y).0, on_picture(x, y).1),
                    menu::Input::Click(x, y) => menu::Input::Click(on_picture(x, y).0, on_picture(x, y).1),
                    other => other,
                };
                effects.extend(menu.input(input));
            }
            // F11 and the window's own button change it too
            menu.settings.fullscreen = host.fullscreen();
            input = host.input;
            // the mouse on the card is the stylus on the bottom screen
            if host.pressed && !menu.open {
                input.touch = host.pointer.and_then(|p| panel.touch(p));
            }
            if input != Default::default() {
                startup.interactive();
            }
        }
        if let Some((_, scale)) = options.rescale_at.filter(|(at, _)| *at == frame) {
            menu.settings.resolution = scale;
        }
        if options.switch_hd_art.contains(&frame) {
            menu.settings.hd_art = !menu.settings.hd_art;
        }
        if options.switch_language == Some(frame) {
            menu.settings.english = !menu.settings.english;
        }
        // what the menu changed, applied as it changes
        if menu.settings != applied {
            let was = applied.clone();
            applied = menu.settings.clone();
            panel.mode = applied.card_shown_mode();
            panel.corner = applied.card_corner;
            panel.size = applied.card_size;
            if let Some(host) = desktop.as_mut() {
                host.set_fullscreen(applied.fullscreen)?;
                if (&was.keys, &was.controls) != (&applied.keys, &applied.controls) {
                    host.bind(&applied);
                }
            }
            if was.hd_art != applied.hd_art {
                system.gpu.set_texture_pack(if applied.hd_art { engine::hd_art(&options.data) } else { None });
            }
            if was.vsync != applied.vsync {
                vsync = applied.vsync != settings::Switch::Off;
                adaptive.reset(frame);
                if let Some(host) = desktop.as_mut() {
                    host.configure_pacing(system.gpu.interpolates(), vsync);
                }
            }
            if was.smoothing != applied.smoothing {
                let on = applied.smoothing != settings::Switch::Off;
                system.set_interpolation(on);
                adaptive.reset(frame);
                if let Some(host) = desktop.as_mut() {
                    host.configure_pacing(system.gpu.interpolates(), vsync);
                }
            }
            // the command line's choices are for this run, the menu's are kept
            let mut keep = applied.clone();
            let given = with_options(saved.clone(), options);
            if options.resolution.is_some() && keep.resolution == given.resolution {
                keep.resolution = saved.resolution;
            }
            if options.english.is_some() && keep.english == given.english {
                keep.english = saved.english;
            }
            if options.hd_art.is_some() && keep.hd_art == given.hd_art {
                keep.hd_art = saved.hd_art;
                keep.hd_art_wanted = saved.hd_art_wanted;
            }
            keep.save(&options.data);
        }
        match making.as_ref().map(hd::Making::state) {
            Some(hd::State::Working(percent)) if menu.running.hd_making != Some(percent) => {
                menu.running.hd_making = Some(percent);
                menu.touch();
            }
            Some(hd::State::Working(_)) | None => {}
            Some(ended) => {
                making = None;
                menu.running.hd_making = None;
                menu.settings.hd_art_wanted = false;
                let pack = engine::hd_art(&options.data);
                menu.running.hd_installed = pack.is_some();
                note_text = match ended {
                    hd::State::Failed(why) => {
                        log::warn!("{why}");
                        menu.notice = why;
                        ("The HD story art could not be made. Esc: options, Display".to_owned(), played as f32 / 60.)
                    }
                    _ => ("The HD story art is ready".to_owned(), played as f32 / 60.),
                };
                note_at = None;
                if menu.settings.hd_art {
                    system.gpu.set_texture_pack(pack);
                }
                menu.touch();
            }
        }
        match fetch.as_ref().map(english::Fetch::state) {
            Some(english::State::Working(step)) if menu.running.fetching != step && asked => {
                menu.running.fetching = step.into();
                menu.touch();
            }
            Some(english::State::Working(_)) | None => {}
            Some(ended) => {
                fetch = None;
                menu.running.fetching.clear();
                menu.running.english_installed = english::installed(&options.data);
                menu.running.english_version = english::version(&options.data).unwrap_or_default();
                match ended {
                    english::State::Failed(why) if asked => menu.notice = why,
                    english::State::Failed(why) => log::warn!("{why}"),
                    _ => {}
                }
                asked = false;
                menu.touch();
            }
        }
        for effect in effects {
            match effect {
                menu::Effect::MakeHdArt => making = making.take().or_else(make_hd_art),
                menu::Effect::GetEnglish => {
                    asked = true;
                    fetch = fetch.take().or_else(get_english);
                }
                menu::Effect::Resume => menu.toggle(),
                menu::Effect::Quit => return Ok(()),
                menu::Effect::Restart => {
                    drop(system);
                    // not while files are being written
                    if fetch.is_none() {
                        english::take_up(&options.data);
                    }
                    let (fresh, running) = start(options, &applied, device.clone(), hardware, None)?;
                    menu.toggle();
                    system = fresh;
                    menu.running = menu::Running { hd_making: menu.running.hd_making, ..running };
                    screens_before = [None; 2];
                    adaptive.reset(system.frames);
                }
            }
        }
        // a new resolution once the menu closes, the game going on where it was
        if !menu.open && applied.resolution != menu.running.resolution && hardware {
            let state = system.save_state()?;
            drop(system);
            // the state holds the game's code, so it goes on in the language it started in
            let same = settings::Settings { english: menu.running.english, ..applied.clone() };
            let (fresh, running) = start(options, &same, device.clone(), hardware, Some(&state))?;
            system = fresh;
            menu.running = menu::Running { hd_making: menu.running.hd_making, ..running };
            screens_before = [None; 2];
            adaptive.reset(system.frames);
            if let Some(host) = desktop.as_mut() {
                host.configure_pacing(system.gpu.interpolates(), vsync);
            }
        }

        if let (true, Some(host), Some(creator)) = (menu.open, desktop.as_mut(), creator.as_ref()) {
            // paused: the picture stays, with the menu over it
            let size = host.game_size()?;
            let view = host.view();
            menu.paint(&mut overlay, size);
            let layer = desktop::Layer { pixels: &overlay.pixels, size, at: (view.x, view.y), opacity: 1., revision: MENU_REVISION | menu.revision };
            let started = Instant::now();
            if host.draw_frame(started) {
                let target = host.target(creator, &mut pictures, size)?;
                match display(&mut system, Some(&layer), view, size, target)? {
                    Some(pixels) => {
                        let pixels = pixels.to_vec();
                        host.present(creator, &mut pictures, true, &pixels, size, Some(&layer))?;
                    }
                    None => present_cpu(&mut system, Some(&layer), Some((host, creator)), &mut pictures, None)?,
                }
            }
            host.pace();
            continue;
        }

        if let Some(host) = desktop.as_mut() {
            host.request_sample(&mut system.gpu);
        }
        if !options.script.is_empty() {
            let held = || options.script.iter().filter(|(start, ..)| (*start..*start + 6).contains(&frame));
            input.buttons |= held().fold(Pad::empty(), |all, (_, buttons, _)| all | *buttons);
            input.touch = input.touch.or_else(|| held().find_map(|(.., touch)| *touch));
        }
        let started = Instant::now();
        system.set_input(input);
        let outcome = system.run_frame();
        if outcome != FrameOutcome::Completed {
            return Err(format!("{outcome:?} at frame {frame}").into());
        }
        let work = started.elapsed().as_secs_f32() * 1000.;
        speed.frame(work);
        played += 1;
        let auto = |choice: settings::Switch, now: bool| (choice == settings::Switch::Auto).then_some(now);
        let interpolating = auto(applied.smoothing, system.gpu.interpolates());
        // v-sync only matters with a window
        let syncing = auto(applied.vsync, vsync).filter(|_| desktop.is_some());
        let since = std::mem::replace(&mut frame_before, started);
        let late = adaptive.shown(started.duration_since(since).as_secs_f32() * 1000., syncing);
        let change = if late { Some((Change::Vsync(false), work)) } else { adaptive.frame(frame, work, interpolating, syncing) };
        if let Some((change, typical)) = change {
            match change {
                Change::Interpolation(on) => {
                    system.set_interpolation(on);
                }
                Change::Vsync(on) => vsync = on,
            }
            println!("{change:?} with frames of {typical:.1} ms");
            if let Some(host) = desktop.as_mut() {
                host.configure_pacing(system.gpu.interpolates(), vsync);
            }
        }
        for (_, path) in options.save_at.iter().filter(|(at, _)| *at == frame) {
            std::fs::write(path, system.save_state()?)?;
            println!("saved the state at frame {frame} to {}", path.display());
        }
        let samples = system.take_audio();
        if let Some(host) = desktop.as_mut() {
            host.push_audio(&samples, applied.volume as f32 / 100.)?;
        }

        // the one picture, from both screens of the frame before
        if let Some(host) = desktop.as_mut() {
            host.fit(panel.aspect());
        }
        dump_size = if panel.aspect() > layout::ASPECT { (1920, 1080) } else { (1800, 1080) };
        let view = match desktop.as_ref() {
            Some(host) => host.view(),
            None => layout::Rect { x: 0., y: 0., w: dump_size.0 as f32, h: dump_size.1 as f32 },
        };
        let now = clock + std::time::Duration::from_secs_f64(played as f64 / 60.);
        let layout_started = Instant::now();
        let screens = [Screen::Top, Screen::Bottom].map(|screen| system.direct_source(screen).map(|(screen, _)| screen));
        let [top, bottom] = std::mem::replace(&mut screens_before, screens);
        // the game draws 30 times a second, so every other frame has the same screens, and nothing to do for them
        if [top, bottom] == screens_shown && !panel.unsettled(view) {
            panel.update(None, view, now);
        } else {
            screens_shown = [top, bottom];
            // upright_view gives the picture and the scale it was drawn at
            if let Some((pixels, scale)) = top.and_then(|screen| system.gpu.upright_view(screen, false)) {
                panel.take_top(pixels, layout::TOP.0 * scale, layout::TOP.1 * scale);
            }
            let low = bottom.and_then(|screen| system.gpu.upright_view(screen, false));
            panel.update(low.map(|(pixels, scale)| (pixels, layout::BOTTOM.0 * scale, layout::BOTTOM.1 * scale)), view, now);
        }
        report.layout += layout_started.elapsed();

        let dump = options.dump.contains(&frame);
        if dump {
            // each screen as the game drew it, to work on the layouts
            for (screen, name) in [(Screen::Top, "top"), (Screen::Bottom, "bottom")] {
                let (pixels, w, h) = system.upright_screen(screen, false).unwrap_or_else(|| system.read_screen_scaled(screen));
                save_ppm(&options.data.join(format!("{name}-{frame}.ppm")), &pixels, w, h)?;
            }
        }
        let draw = desktop.as_mut().map_or(dump, |d| d.draw_frame(started));
        if !draw {
            system.track_top();
        } else {
            let size = match desktop.as_ref() {
                Some(host) => host.game_size()?,
                None => dump_size,
            };
            // for the first seconds of play, a note of how to reach the options, which a card coming up takes the place of
            if note_at.is_none() && !panel.leaves_room() {
                // it waits for a scene with room for it
                note_text.1 = played as f32 / 60.;
            }
            let shown = played as f32 / 60. - note_text.1;
            let noting = desktop.is_some() && shown < 7. && panel.leaves_room();
            if noting && note_at.is_none() {
                note_at = Some(menu::toast(&mut note, &note_text.0, size.1));
            }
            let (nx, ny) = note_at.unwrap_or_default();
            let card = card_layer(&panel);
            let note_layer = desktop::Layer {
                pixels: &note.pixels,
                size: (note.width, note.height),
                at: (view.x + nx * view.w / size.0 as f32, view.y + ny * view.h / size.1 as f32),
                opacity: (7. - shown).clamp(0., 1.) * (shown * 4.).min(1.),
                revision: NOTE_REVISION | (note_text.1 * 60.) as u64,
            };
            // the menu shows over a picture saved for testing, see Options::menu
            let menu_layer = menu.open.then(|| {
                menu.paint(&mut overlay, size);
                desktop::Layer { pixels: &overlay.pixels, size, at: (view.x, view.y), opacity: 1., revision: MENU_REVISION | menu.revision }
            });
            let layer = if menu_layer.is_some() { menu_layer.as_ref() } else if noting { Some(&note_layer) } else { card.as_ref() };
            let composed = compose(&mut system, layer, view, size, desktop.as_mut().zip(creator.as_ref()), &mut pictures, dump)?;
            match composed {
                Some(pixels) => {
                    if dump {
                        let path = options.data.join(format!("screen-{frame}.ppm"));
                        save_ppm(&path, &pixels, size.0, size.1)?;
                        println!("saved {}", path.display());
                    }
                }
                None => present_cpu(&mut system, layer, desktop.as_mut().zip(creator.as_ref()), &mut pictures, dump.then(|| options.data.join(format!("screen-{frame}.ppm"))))?,
            }
            if let (Some(host), Some(creator)) = (desktop.as_mut(), creator.as_ref()) {
                if host.sample_due() && system.gpu.next_sample() {
                    let target = host.target(creator, &mut pictures, size)?;
                    if let Some(pixels) = display(&mut system, layer, view, size, target)? {
                        host.additional_sample();
                        let pixels = pixels.to_vec();
                        host.present(creator, &mut pictures, true, &pixels, size, layer)?;
                    }
                }
            }
        }
        if let Some(host) = desktop.as_mut() {
            host.pace();
        }
        if options.report.is_some() {
            report.frame(&mut system);
        }
        if options.report.is_some_and(|every| (frame - first) % every == 0) {
            report.print(&system);
        }
    }
    if options.profile {
        let compiled = |pc: u32| system.recompiled.as_ref().is_some_and(|library| library.has_code(pc));
        for (thread, pc, hits) in system.hot_spots(25) {
            println!("hot: {thread} {pc:08X} {hits} compiled={}", compiled(pc));
        }
    }
    Ok(())
}

/// How fast the game ran over the last second, for the menu.
#[derive(Default)]
struct Speed {
    times: std::collections::VecDeque<f32>,
}

impl Speed {
    fn frame(&mut self, ms: f32) {
        self.times.push_back(ms);
        if self.times.len() > 60 {
            self.times.pop_front();
        }
    }

    /// The frames a second the emulation could run at, up to the 60 the game runs at.
    fn fps(&self) -> f32 {
        let total: f32 = self.times.iter().sum();
        if total <= 0. {
            return 60.;
        }
        (self.times.len() as f32 * 1000. / total).min(60.)
    }
}

fn card_layer(panel: &layout::Panel) -> Option<desktop::Layer<'_>> {
    panel.visible().then(|| {
        let (pixels, size, at) = panel.canvas();
        desktop::Layer { pixels, size, at, opacity: panel.opacity(), revision: panel.revision }
    })
}

/// How fast the frames since the last report ran, and how long the GPU of the host was busy for them.
struct Report {
    since: Instant,
    frames: u64,
    busy: std::time::Duration,
    /// the time putting the two screens together took
    layout: std::time::Duration,
    /// how many new pictures the game drew for the top screen, its own frame rate
    pictures: u64,
    last: Option<zakuro_gpu::ScreenRef>,
}

impl Report {
    fn new(system: &zakuro_core::System) -> Report {
        Report { since: Instant::now(), frames: system.frames, busy: system.gpu.busy, layout: Default::default(), pictures: 0, last: None }
    }

    /// counts the top screen's picture when the game drew a new one
    fn frame(&mut self, system: &mut zakuro_core::System) {
        let top = system.direct_source(Screen::Top).map(|(screen, _)| screen);
        if top.is_some() && top != self.last {
            self.pictures += 1;
        }
        self.last = top;
    }

    fn print(&mut self, system: &zakuro_core::System) {
        let seconds = self.since.elapsed().as_secs_f64();
        let frames = system.frames - self.frames;
        let busy = (system.gpu.busy - self.busy).as_secs_f64();
        println!(
            "report: {frames} frames in {seconds:.2}s, {:.1} fps, the game drew {:.1} a second of its time, gpu {:.1} ms a frame, layout {:.1} ms | {}",
            frames as f64 / seconds,
            self.pictures as f64 * 60. / frames.max(1) as f64,
            busy * 1000. / frames.max(1) as f64,
            self.layout.as_secs_f64() * 1000. / frames.max(1) as f64,
            system.status_line()
        );
        let last = self.last;
        *self = Report::new(system);
        self.last = last;
    }
}

/// The GPU composes the top screen and what is laid over it at the output's resolution, into the window's picture when it shares the device.
fn display<'a>(
    system: &'a mut zakuro_core::System,
    layer: Option<&desktop::Layer>,
    view: layout::Rect,
    size: (u32, u32),
    target: Option<zakuro_gpu::PresentImage<'_>>,
) -> Result<Option<&'a [u8]>> {
    let (pixels, canvas, (x, y), opacity, revision) = match layer {
        Some(l) => (l.pixels, [l.size.0, l.size.1], l.at, l.opacity, l.revision),
        None => (&[][..], [0, 0], (view.x, view.y), 0., 0),
    };
    let params = zakuro_gpu::DisplayParams {
        damage: None,
        target,
        size: [size.0, size.1],
        canvas,
        revision,
        pixels,
        // the layer's place within the picture, which is scaled to `size`
        offset: [(x - view.x) * size.0 as f32 / view.w, (y - view.y) * size.1 as f32 / view.h],
        gap: 0.,
        column_gap: [0., 0.],
        opacity,
        style: 0,
        mask: 0,
        gain: 1.,
        sharpness: 0.,
    };
    Ok(system.display_top(&params)?)
}

/// Composes on the GPU and shows the result. None when the GPU could not compose this picture.
fn compose<'t>(
    system: &mut zakuro_core::System,
    layer: Option<&desktop::Layer>,
    view: layout::Rect,
    size: (u32, u32),
    host: Option<(&mut desktop::Desktop, &'t sdl3::render::TextureCreator<sdl3::video::WindowContext>)>,
    pictures: &mut desktop::Pictures<'t>,
    dump: bool,
) -> Result<Option<Vec<u8>>> {
    match host {
        Some((host, creator)) => {
            let target = if dump { None } else { host.target(creator, pictures, size)? };
            let Some(pixels) = display(system, layer, view, size, target)? else { return Ok(None) };
            let pixels = pixels.to_vec();
            host.present(creator, pictures, true, &pixels, size, layer)?;
            Ok(Some(pixels))
        }
        None => Ok(display(system, layer, view, size, None)?.map(<[u8]>::to_vec)),
    }
}

/// Shows the top screen as the CPU has it, with what is laid over it drawn by SDL, when the GPU cannot compose.
fn present_cpu<'t>(
    system: &mut zakuro_core::System,
    layer: Option<&desktop::Layer>,
    host: Option<(&mut desktop::Desktop, &'t sdl3::render::TextureCreator<sdl3::video::WindowContext>)>,
    pictures: &mut desktop::Pictures<'t>,
    dump: Option<PathBuf>,
) -> Result<()> {
    let between = system.shows_between();
    let (pixels, w, h) = system
        .upright_screen(Screen::Top, between)
        .or_else(|| system.upright_screen(Screen::Top, false))
        .unwrap_or_else(|| system.read_screen_scaled(Screen::Top));
    if let Some(path) = dump {
        save_ppm(&path, &pixels, w, h)?;
        println!("saved {} (top screen only)", path.display());
    }
    if let Some((host, creator)) = host {
        host.present(creator, pictures, false, &pixels, (w, h), layer)?;
    }
    Ok(())
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    mido::support::run("Prisma Illya", env!("CARGO_PKG_VERSION"), run);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds frames of a time, from a frame on, and gives the first change.
    fn run(adaptive: &mut Adaptive, from: u64, ms: f32, interpolation: Option<bool>, vsync: Option<bool>) -> Option<(u64, Change)> {
        (from..from + 2000).find_map(|frame| adaptive.frame(frame, ms, interpolation, vsync).map(|(change, _)| (frame, change)))
    }

    #[test]
    fn slow_frames_take_interpolation_off_first_then_vsync() {
        let mut adaptive = Adaptive::new();
        let (at, change) = run(&mut adaptive, 0, 16., Some(true), Some(true)).unwrap();
        assert_eq!(change, Change::Interpolation(false));
        let (_, change) = run(&mut adaptive, at + 1, 16., Some(false), Some(true)).unwrap();
        assert_eq!(change, Change::Vsync(false));
    }

    #[test]
    fn fast_frames_bring_vsync_back_first_and_a_choice_not_on_auto_stays() {
        let mut adaptive = Adaptive::new();
        let (at, change) = run(&mut adaptive, 0, 5., Some(false), Some(false)).unwrap();
        assert_eq!(change, Change::Vsync(true));
        let (_, change) = run(&mut adaptive, at + 1, 5., Some(false), Some(true)).unwrap();
        assert_eq!(change, Change::Interpolation(true));
        assert_eq!(run(&mut Adaptive::new(), 0, 30., None, None), None);
        // frames in between change nothing
        assert_eq!(run(&mut Adaptive::new(), 0, 12., Some(false), Some(true)), None);
    }

    #[test]
    fn vsync_goes_off_for_good_when_it_holds_quick_frames_back() {
        let mut adaptive = Adaptive::new();
        for frame in 0..200 {
            adaptive.frame(frame, 6., None, Some(true));
            assert!(!adaptive.shown(16.7, Some(true)), "at full speed it stays");
        }
        assert!((0..100).any(|_| adaptive.shown(33., Some(true))));
        assert_eq!(run(&mut adaptive, 200, 6., None, Some(false)), None, "and does not come back");
        // slow frames are not its fault, frame() sees to those
        let mut adaptive = Adaptive::new();
        for frame in 0..100 {
            adaptive.frame(frame, 30., None, None);
            assert!(!adaptive.shown(33., Some(true)));
        }
        // not when the player chose it
        assert!(!(0..100).any(|_| Adaptive::new().shown(33., None)));
    }
}
