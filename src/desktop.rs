//! The window, the keyboard, the mouse, controllers, the sound and the pace of the pictures.
//!
//! The pacing follows Dagda's desktop (github.com/K1ngst0m/Dagda, MIT), which drives the same Mido engine:
//! the guest runs one console refresh per step, the presenter submits each picture at its deadline,
//! and Mido's playback keeps the audio queue and the display clock together.
use crate::layout::Rect;
use crate::Result;
use mido::pacing::{configure, Cadence, Playback, STEP};
use mido::presenter::{self, viewport};
use sdl3::{
    event::Event,
    gamepad::{Axis, Button, Gamepad},
    keyboard::Scancode as Key,
    mouse::MouseButton,
    pixels::{Color, PixelFormat},
    render::{FRect, Texture, TextureCreator, WindowCanvas},
    video::{FullscreenType, WindowContext},
    EventPump, GamepadSubsystem, VideoSubsystem,
};
use crate::menu::Input as MenuInput;
use crate::settings::{Action, Control, Direction, Settings, ACTIONS};
use std::time::{Duration, Instant};
use zakuro_core::services::hid::{InputState, PadState as Pad};

/// A radial dead zone for the sticks, scaled back to the full range past it.
fn stick(x: f32, y: f32) -> (f32, f32) {
    let len = x.hypot(y);
    if len <= 0.18 {
        return (0., 0.);
    }
    let gain = ((len.min(1.) - 0.18) / 0.82) / len;
    (x * gain, y * gain)
}

/// Something laid over the game's picture: the card, the menu or a note, premultiplied RGBA at a place in output pixels.
pub struct Layer<'a> {
    pub pixels: &'a [u8],
    pub size: (u32, u32),
    pub at: (f32, f32),
    pub opacity: f32,
    /// Changes when the pixels do, so they are uploaded only then.
    pub revision: u64,
}

/// The pictures SDL shows: one the GPU composes into directly, and one the CPU uploads.
#[derive(Default)]
pub struct Pictures<'a> {
    normal: Option<presenter::FrameTexture<'a>>,
    composed: Option<presenter::FrameTexture<'a>>,
    last_composed: bool,
    /// The card, for pictures the CPU uploads, which the GPU did not compose it into.
    card: Option<Texture<'a>>,
    card_revision: u64,
}

pub struct Desktop {
    pub canvas: WindowCanvas,
    pub shared: Option<std::sync::Arc<zakuro_gpu::SharedDevice>>,
    /// The shape of the picture, which the scene sets, see fit.
    aspect: f32,
    events: EventPump,
    video: VideoSubsystem,
    controllers: Option<GamepadSubsystem>,
    pad: Option<Gamepad>,
    sound: Option<mido::pacing::Output>,
    pub playback: Playback,
    fifo: bool,
    cadence: Cadence,
    deadline: Instant,
    focus: mido::input::Focus,
    pub presented: u64,
    /// The mouse, in output pixels, and whether its left button is down.
    pub pointer: Option<(f32, f32)>,
    pub pressed: bool,
    /// Asked for since the last poll: the options menu, and the card shown or hidden.
    pub menu_pressed: bool,
    pub card_pressed: bool,
    /// What the menu takes, while it is open.
    pub menu_input: Vec<MenuInput>,
    pub input: InputState,
    /// The keys and the controller's controls bound to each action, see Settings.
    keys: Vec<(Key, Action)>,
    controls: Vec<(Control, Action)>,
    /// The triggers past half way at the last poll, so pulling one counts once in the menu.
    triggers: [bool; 2],
    _sdl: sdl3::Sdl,
}

impl Desktop {
    pub fn open(fullscreen: bool, renderer: presenter::Renderer) -> Result<Desktop> {
        let sdl = sdl3::init()?;
        let video = sdl.video()?;
        mido::support::backend("video", video.current_video_driver());
        let (width, height) = (1280, 720);
        let window = |vulkan: bool| -> Result<_> {
            let mut builder = video.window("Fate/kaleid liner Prisma Illya", width, height);
            builder.resizable().high_pixel_density().position_centered();
            if vulkan {
                builder.vulkan();
            }
            let mut window = builder.build()?;
            window.set_minimum_size(640, 384)?;
            if fullscreen {
                window.set_fullscreen(true)?;
            }
            Ok(window)
        };
        // the device is shared always, the two screens are read from it to be put together
        let (canvas, shared) = renderer.canvas(video.current_video_driver(), true, window)?;
        let mut playback = Playback::default();
        let sound = playback.open_audio(&sdl).map_err(|e| log::warn!("Audio unavailable: {e}")).ok();
        let controllers = sdl.gamepad().ok();
        let events = sdl.event_pump()?;
        let mut desktop = Desktop {
            canvas,
            shared,
            aspect: crate::layout::ASPECT,
            events,
            video,
            controllers,
            pad: None,
            sound,
            playback,
            fifo: false,
            cadence: Cadence::default(),
            deadline: Instant::now(),
            focus: Default::default(),
            presented: 0,
            pointer: None,
            pressed: false,
            menu_pressed: false,
            card_pressed: false,
            menu_input: Vec::new(),
            input: InputState::default(),
            keys: Vec::new(),
            controls: Vec::new(),
            triggers: [false; 2],
            _sdl: sdl,
        };
        mido::input::reconnect(desktop.controllers.as_ref(), &mut desktop.pad);
        println!("desktop audio={} controller={} tick_hz={:.4}", desktop.sound.is_some(), desktop.pad.is_some(), 1. / STEP.as_secs_f64());
        Ok(desktop)
    }

    /// Paces the pictures to the screen's refreshes with v-sync, or by the clock without, see Settings::vsync.
    pub fn configure_pacing(&mut self, interpolate: bool, vsync: bool) {
        if self.shared.is_none() {
            return;
        }
        self.cadence = configure(&mut self.canvas, self.video.current_video_driver(), &mut self.fifo, !vsync);
        self.cadence.sampling(None, interpolate && mido::pacing::prefer_ramp());
    }

    pub fn request_sample(&mut self, gpu: &mut zakuro_gpu::Gpu) {
        self.cadence.request_sample(gpu, false);
    }

    pub fn sample_due(&self) -> bool {
        self.cadence.pending != 0 && self.cadence.period.is_some()
    }

    pub fn additional_sample(&mut self) {
        self.deadline += self.cadence.consume();
    }

    /// The window's points turned to output pixels, which differ on a screen with a high pixel density.
    fn to_pixels(&self, x: f32, y: f32) -> (f32, f32) {
        let (pw, ph) = self.canvas.output_size().unwrap_or((1, 1));
        let (ww, wh) = self.canvas.window().size();
        (x * pw as f32 / ww.max(1) as f32, y * ph as f32 / wh.max(1) as f32)
    }

    /// The place of the game's picture in the output, the top screen's shape fitted to the window.
    /// Shapes the picture for a scene, as wide as the window up to what the scene has room for.
    pub fn fit(&mut self, widest: f32) {
        let (w, h) = self.canvas.output_size().unwrap_or((1280, 720));
        self.aspect = (w as f32 / h.max(1) as f32).clamp(crate::layout::ASPECT, widest);
    }

    pub fn view(&self) -> Rect {
        let out = self.canvas.output_size().unwrap_or((1200, 720));
        let r = viewport(out, self.aspect);
        Rect { x: r.x, y: r.y, w: r.w, h: r.h }
    }

    pub fn game_size(&self) -> Result<(u32, u32)> {
        Ok(presenter::pixel_size(viewport(self.canvas.output_size()?, self.aspect)))
    }

    /// Binds the keys and the controller's controls as the settings say.
    pub fn bind(&mut self, settings: &Settings) {
        self.keys.clear();
        self.controls.clear();
        for (i, &(action, ..)) in ACTIONS.iter().enumerate() {
            self.keys.extend(settings.keys[i].iter().map(|&key| (key, action)));
            self.controls.extend(settings.controls[i].iter().map(|&control| (control, action)));
        }
    }

    fn key_action(&self, key: Key) -> Option<Action> {
        self.keys.iter().find(|(k, _)| *k == key).map(|&(_, a)| a)
    }

    fn control_action(&self, control: Control) -> Option<Action> {
        self.controls.iter().find(|(c, _)| *c == control).map(|&(_, a)| a)
    }

    pub fn fullscreen(&self) -> bool {
        self.canvas.window().fullscreen_state() != FullscreenType::Off
    }

    pub fn set_fullscreen(&mut self, on: bool) -> Result<()> {
        if self.fullscreen() != on {
            self.canvas.window_mut().set_fullscreen(on)?;
        }
        Ok(())
    }

    /// Takes in the events since the last call. False when the player closed the window.
    /// While the menu is open, what the keys and the controller do goes to it, see menu_input,
    /// and while one of its rows waits for a key or a control, only presses go, so the key it takes does nothing else.
    pub fn poll(&mut self, menu_open: bool, listening: bool) -> Result<bool> {
        self.menu_pressed = false;
        self.card_pressed = false;
        self.menu_input.clear();
        while let Some(event) = self.events.poll_event() {
            if !self.focus.accepts(self.canvas.window(), &event) {
                continue;
            }
            match event {
                Event::Quit { .. } => return Ok(false),
                Event::KeyDown { scancode: Some(key), repeat, keymod, .. } => {
                    let alt = keymod.intersects(sdl3::keyboard::Mod::LALTMOD | sdl3::keyboard::Mod::RALTMOD);
                    if listening {
                        if !repeat {
                            self.menu_input.push(MenuInput::Key(key));
                        }
                        continue;
                    }
                    let action = self.key_action(key);
                    if !repeat && action == Some(Action::Fullscreen) || (alt && key == Key::Return && !repeat) {
                        let target = !self.fullscreen();
                        self.canvas.window_mut().set_fullscreen(target)?;
                        continue;
                    }
                    if menu_open {
                        let input = match key {
                            Key::Up | Key::W => Some(MenuInput::Up),
                            Key::Down | Key::S => Some(MenuInput::Down),
                            Key::Left | Key::A => Some(MenuInput::Left),
                            Key::Right | Key::D => Some(MenuInput::Right),
                            Key::Return | Key::KpEnter | Key::Space => Some(MenuInput::Accept),
                            Key::Backspace | Key::Escape => Some(MenuInput::Back),
                            Key::Delete => Some(MenuInput::Clear),
                            _ if action == Some(Action::Menu) => Some(MenuInput::Back),
                            _ => None,
                        };
                        self.menu_input.extend(input);
                    } else if !repeat {
                        match action {
                            Some(Action::Menu) => self.menu_pressed = true,
                            Some(Action::Card) => self.card_pressed = true,
                            _ => {}
                        }
                    }
                }
                Event::GamepadButtonDown { button, .. } => {
                    let control = Control::Button(button);
                    if listening {
                        self.menu_input.push(MenuInput::Control(control));
                        continue;
                    }
                    let action = self.control_action(control);
                    if menu_open {
                        let input = match button {
                            Button::DPadUp => Some(MenuInput::Up),
                            Button::DPadDown => Some(MenuInput::Down),
                            Button::DPadLeft => Some(MenuInput::Left),
                            Button::DPadRight => Some(MenuInput::Right),
                            Button::South | Button::Start => Some(MenuInput::Accept),
                            Button::East => Some(MenuInput::Back),
                            _ if action == Some(Action::Menu) => Some(MenuInput::Back),
                            _ => None,
                        };
                        self.menu_input.extend(input);
                    } else {
                        match action {
                            Some(Action::Menu) => self.menu_pressed = true,
                            Some(Action::Card) => self.card_pressed = true,
                            Some(Action::Fullscreen) => {
                                let target = !self.fullscreen();
                                self.canvas.window_mut().set_fullscreen(target)?;
                            }
                            _ => {}
                        }
                    }
                }
                Event::GamepadAxisMotion { axis: axis @ (Axis::TriggerLeft | Axis::TriggerRight), value, .. } => {
                    let (i, control) = if axis == Axis::TriggerLeft { (0, Control::LeftTrigger) } else { (1, Control::RightTrigger) };
                    let pulled = value as f32 / 32768. > 0.5;
                    if pulled && !self.triggers[i] && listening {
                        self.menu_input.push(MenuInput::Control(control));
                    }
                    self.triggers[i] = pulled;
                }
                Event::GamepadAdded { .. } | Event::GamepadRemoved { .. } => {
                    mido::input::reconnect(self.controllers.as_ref(), &mut self.pad);
                }
                Event::MouseMotion { x, y, .. } => {
                    let at = self.to_pixels(x, y);
                    self.pointer = Some(at);
                    if menu_open {
                        self.menu_input.push(MenuInput::Point(at.0, at.1));
                    }
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => {
                    let at = self.to_pixels(x, y);
                    self.pointer = Some(at);
                    if menu_open {
                        self.menu_input.push(MenuInput::Click(at.0, at.1));
                    } else {
                        self.pressed = true;
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => self.pressed = false,
                Event::MouseWheel { y, .. } if menu_open => self.menu_input.push(MenuInput::Scroll(y)),
                _ => (),
            }
        }
        self.input = if menu_open { InputState::default() } else { self.read_pad() };
        Ok(true)
    }

    fn read_pad(&self) -> InputState {
        let keyboard = self.events.keyboard_state();
        let mut buttons = Pad::empty();
        let (mut x, mut y) = (0f32, 0f32);
        let mut press = |action: Action, buttons: &mut Pad| match action {
            Action::Console(pad) => *buttons |= pad,
            Action::Circle(Direction::Up) => y += 1.,
            Action::Circle(Direction::Down) => y -= 1.,
            Action::Circle(Direction::Left) => x -= 1.,
            Action::Circle(Direction::Right) => x += 1.,
            _ => {}
        };
        for &(key, action) in &self.keys {
            if keyboard.is_scancode_pressed(key) {
                press(action, &mut buttons);
            }
        }
        if let Some(p) = &self.pad {
            let axis = |a| p.axis(a) as f32 / 32768.;
            for &(control, action) in &self.controls {
                let held = match control {
                    Control::Button(button) => p.button(button),
                    Control::LeftTrigger => axis(Axis::TriggerLeft) > 0.5,
                    Control::RightTrigger => axis(Axis::TriggerRight) > 0.5,
                };
                if held {
                    press(action, &mut buttons);
                }
            }
        }
        let (x, y) = (x.clamp(-1., 1.), y.clamp(-1., 1.));
        // the keys push the circle pad, as the left stick does, diagonals as far as straight
        let mut left = if x != 0. && y != 0. { (x * std::f32::consts::FRAC_1_SQRT_2, y * std::f32::consts::FRAC_1_SQRT_2) } else { (x, y) };
        let mut right = (0., 0.);
        if let Some(p) = &self.pad {
            let axis = |a| p.axis(a) as f32 / 32768.;
            if left == (0., 0.) {
                left = stick(axis(Axis::LeftX), -axis(Axis::LeftY));
            }
            right = stick(axis(Axis::RightX), -axis(Axis::RightY));
        }
        InputState { buttons, circle_x: left.0, circle_y: left.1, c_stick_x: right.0, c_stick_y: right.1, ..Default::default() }
    }

    pub fn pause_audio(&mut self) -> Result<()> {
        self.playback.reset_clock();
        self.cadence.recovery = Duration::ZERO;
        if self.playback.playing {
            if let Some(stream) = &self.sound {
                stream.pause()?;
            }
            self.playback.playing = false;
        }
        Ok(())
    }

    /// Queues the game's sound at a volume, 0 to 1.
    pub fn push_audio(&mut self, samples: &[[i16; 2]], volume: f32) -> Result<()> {
        if let Some(stream) = &self.sound {
            let scaled: Vec<[i16; 2]>;
            let samples = if volume < 1. {
                scaled = samples.iter().map(|s| s.map(|v| (v as f32 * volume) as i16)).collect();
                &scaled
            } else {
                samples
            };
            self.playback.push_audio(stream, samples, 1., 0, false)?;
        }
        Ok(())
    }

    /// Whether this refresh gets a picture, which a late one can skip to catch up.
    pub fn draw_frame(&mut self, started: Instant) -> bool {
        let draw = self.playback.draw(started.saturating_duration_since(self.deadline - self.playback.lead), self.presented == 0);
        if draw {
            self.playback.started = Some(started);
        }
        draw
    }

    pub fn target<'a, 't>(
        &'a mut self,
        creator: &'t TextureCreator<WindowContext>,
        pictures: &'a mut Pictures<'t>,
        size: (u32, u32),
    ) -> Result<Option<zakuro_gpu::PresentImage<'a>>> {
        presenter::target(&mut self.canvas, &self.shared, creator, &mut pictures.composed, size)
    }

    /// Shows a picture: the one the GPU composed into its texture, or `rgba` from the CPU, with the card over it when the GPU did not compose it in.
    pub fn present<'a>(
        &mut self,
        creator: &'a TextureCreator<WindowContext>,
        pictures: &mut Pictures<'a>,
        composited: bool,
        rgba: &[u8],
        (w, h): (u32, u32),
        layer: Option<&Layer>,
    ) -> Result<()> {
        if composited || !rgba.is_empty() {
            pictures.last_composed = composited && self.shared.is_some();
        }
        // the bars beside the picture, as dark as the game's own backgrounds
        self.canvas.set_draw_color(Color::RGB(8, 6, 5));
        self.canvas.clear();
        let surface = if pictures.last_composed { &mut pictures.composed } else { &mut pictures.normal };
        if !rgba.is_empty() {
            if surface.as_ref().is_none_or(|t| {
                let q = t.texture.query();
                q.width != w || q.height != h
            }) {
                *surface = Some(presenter::surface(creator, self.shared.clone(), (w, h))?);
            }
            let image = surface.as_mut().unwrap();
            image.finish();
            image.texture.update(None, rgba, w as usize * 4)?;
        }
        let out = self.canvas.output_size()?;
        if let Some(t) = surface.as_ref().map(|frame| &frame.texture) {
            self.canvas.copy(t, None, viewport(out, self.aspect))?;
        }
        // a picture the CPU gave has nothing laid over it yet
        if let Some(layer) = layer.filter(|_| !composited) {
            let (cw, ch) = layer.size;
            if pictures.card.as_ref().is_none_or(|t| {
                let q = t.query();
                (q.width, q.height) != (cw, ch)
            }) {
                let mut card = creator.create_texture_streaming(PixelFormat::RGBA32, cw, ch)?;
                // SAFETY: a live texture of this renderer, on its thread
                let blended = unsafe {
                    sdl3::sys::render::SDL_SetTextureBlendMode(card.raw(), sdl3::sys::blendmode::SDL_BLENDMODE_BLEND_PREMULTIPLIED)
                };
                if !blended {
                    return Err(sdl3::get_error().into());
                }
                card.set_scale_mode(sdl3::render::ScaleMode::Nearest);
                pictures.card = Some(card);
                pictures.card_revision = layer.revision.wrapping_sub(1);
            }
            let card = pictures.card.as_mut().unwrap();
            if pictures.card_revision != layer.revision {
                card.update(None, layer.pixels, cw as usize * 4)?;
                pictures.card_revision = layer.revision;
            }
            let a = (layer.opacity * 255.).round() as u8;
            card.set_alpha_mod(a);
            card.set_color_mod(a, a, a);
            self.canvas.copy(card, None, FRect::new(layer.at.0, layer.at.1, cw as f32, ch as f32))?;
        }
        let ready = Instant::now();
        if self.presented == 0 {
            self.deadline = ready;
        }
        if ready < self.deadline {
            std::thread::sleep(self.deadline - ready);
        }
        let submit = Instant::now();
        self.canvas.present();
        let done = Instant::now();
        self.playback.record_present(ready, submit, done);
        if let Some(started) = self.playback.started.take() {
            if self.fifo {
                self.deadline = self.cadence.fifo_deadline(&self.playback, self.deadline, started, submit, done);
            }
            let work = ready.duration_since(started);
            self.playback.observe(work + done.duration_since(submit));
            self.playback.prepare(work);
        }
        self.presented += 1;
        Ok(())
    }

    /// Waits until the next refresh is due.
    pub fn pace(&mut self) {
        let reserve = self.playback.reserve.map_or(Duration::MAX, |time| time.saturating_sub(STEP * 2));
        let step = self.cadence.advance() + self.cadence.recover(reserve);
        self.deadline += step;
        let now = Instant::now();
        if now.saturating_duration_since(self.deadline) > step * 3 {
            self.cadence.recovery = Duration::ZERO;
            self.deadline = now
        } else {
            let poll = self.deadline - self.playback.lead;
            if now < poll {
                std::thread::sleep(poll - now);
            }
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.pause_audio();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sticks_have_a_dead_zone_and_reach_their_full_range() {
        assert_eq!(stick(0.1, 0.1), (0., 0.));
        let (x, y) = stick(1., 0.);
        assert!((x - 1.).abs() < 1e-6 && y == 0.);
    }

}
