//! The HD story art: the characters, faces and backgrounds of the player's own game, drawn 8 times larger, as a texture pack.
//! Real-ESRGAN's anime model draws the characters 4 times larger and Real-CUGAN the backgrounds, whose fine textures it keeps,
//! then Real-CUGAN doubles both without adding anything. Both are downloaded from their own pages, run on the player's PC, and are deleted after.
//! scripts/make-hd-art.py does the same by hand.
use crate::picture::{nearest, patches, Filter, Picture};
use crate::{engine::TITLE, net, Result};
use std::{
    collections::HashMap,
    fs,
    io::{BufReader, BufWriter, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::Duration,
};
use zakuro_fs::Title;
use zakuro_gpu::texture::{sample_texel, TextureFormat};

struct Tool {
    url: &'static str,
    size: usize,
    sha256: &'static str,
    exe: &'static str,
    /// What is taken out of its zip, by the start of the name, past the folder it may all be in.
    takes: &'static [&'static str],
}

const ESRGAN: Tool = Tool {
    url: "https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0/realesrgan-ncnn-vulkan-20220424-windows.zip",
    size: 45_474_481,
    sha256: "abc02804e17982a3be33675e4d471e91ea374e65b70167abc09e31acb412802d",
    exe: "realesrgan-ncnn-vulkan.exe",
    takes: &["realesrgan-ncnn-vulkan.exe", "vcomp140.dll", "models/realesrgan-x4plus-anime."],
};
const CUGAN: Tool = Tool {
    url: "https://github.com/nihui/realcugan-ncnn-vulkan/releases/download/20220728/realcugan-ncnn-vulkan-20220728-windows.zip",
    size: 45_977_449,
    sha256: "c6e08d46c11704b1e3a1ada9ddd591cb5005f52f132136c8633ba25def400e01",
    exe: "realcugan-ncnn-vulkan.exe",
    takes: &["realcugan-ncnn-vulkan.exe", "vcomp140.dll", "models-se/"],
};

const SCALE: usize = 8;
/// Pixels repeated around a picture, so its borders are not drawn as edges.
const PAD: usize = 12;
const GREY: f32 = 128.;

fn folder(data: &Path) -> PathBuf {
    data.join("hd-art")
}

/// Where the pack is: the one made here, or one the player put in the mods folder.
pub fn pack(data: &Path) -> PathBuf {
    if folder(data).join("pack.json").is_file() { folder(data) } else { zakuro_core::mods::textures(data, TITLE) }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// How far it is, in percent.
    Working(u32),
    Done,
    Failed(String),
}

/// The art being made in the background. Dropped, it stops, and goes on where it was the next time.
pub struct Making(Arc<Shared>);

struct Shared {
    state: Mutex<State>,
    stop: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Making {
    pub fn start(data: &Path, game: &Path) -> Making {
        let shared = Arc::new(Shared { state: Mutex::new(State::Working(0)), stop: AtomicBool::new(false), child: Mutex::new(None) });
        let (mine, data, game) = (shared.clone(), data.to_owned(), game.to_owned());
        std::thread::spawn(move || {
            let ended = match make(&data, &game, &mine) {
                Ok(()) => State::Done,
                Err(e) => State::Failed(e.to_string()),
            };
            *lock(&mine.state) = ended;
        });
        Making(shared)
    }

    pub fn state(&self) -> State {
        lock(&self.0.state).clone()
    }
}

impl Drop for Making {
    fn drop(&mut self) {
        self.0.stop.store(true, Relaxed);
        if let Some(child) = lock(&self.0.child).as_mut() {
            let _ = child.kill();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    /// Says how far a part of the work is, the part being from one percentage to another.
    fn at(&self, (from, to): (u32, u32), done: usize, all: usize) -> Result<()> {
        *lock(&self.state) = State::Working(from + ((to - from) as usize * done.min(all) / all.max(1)) as u32);
        if self.stop.load(Relaxed) { Err("stopped".into()) } else { Ok(()) }
    }
}

fn make(data: &Path, game: &Path, shared: &Shared) -> Result<()> {
    if !cfg!(windows) {
        return Err("The HD art can only be made by itself on Windows. The README says how to make it by hand.".into());
    }
    let work = data.join("cache").join("hd-work");
    fs::create_dir_all(&work)?;
    let jobs = jobs(&Title::load(game)?, &work)?;
    let esrgan = tool(&ESRGAN, &work.join("esrgan"), shared, (0, 7))?;
    let cugan = tool(&CUGAN, &work.join("cugan"), shared, (7, 14))?;
    upscale(&esrgan, &["-n", "realesrgan-x4plus-anime", "-s", "4"], &work.join("1-people"), &work.join("2-people"), shared, (14, 45))?;
    upscale(&cugan, &["-m", "models-se", "-n", "-1", "-s", "4"], &work.join("1-places"), &work.join("2-places"), shared, (45, 52))?;
    // the second time only the part of the picture that is needed
    let second = work.join("3");
    fs::create_dir_all(&second)?;
    for job in &jobs {
        for (kind, source) in [("color", Some(&job.color)), ("alpha", job.outline.source())] {
            let to = second.join(format!("{:016X}-{kind}.png", job.hash));
            if let Some(source) = source.filter(|_| !whole(&to)) {
                let big = load(&work.join(source.replacen("1-", "2-", 1)))?;
                let cut = big.cut(job.at.0 * 4, job.at.1 * 4, (job.image.w + 2 * PAD) * 4, (job.image.h + 2 * PAD) * 4);
                save(&to, &cut)?;
            }
        }
    }
    upscale(&cugan, &["-m", "models-se", "-n", "-1", "-s", "2"], &second, &work.join("4"), shared, (52, 85))?;

    let new = net::beside(&folder(data), "new");
    if new.exists() {
        fs::remove_dir_all(&new)?;
    }
    fs::create_dir_all(&new)?;
    let (next, failed) = (AtomicUsize::new(0), Mutex::new(None));
    // two at a time, which leaves the game the rest of the processor
    std::thread::scope(|threads| {
        for _ in 0..2 {
            threads.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Relaxed)) {
                    let done = shared.at((85, 100), next.load(Relaxed).saturating_sub(2), jobs.len()).and_then(|()| finish(job, &work, &new));
                    if let Err(e) = done {
                        *lock(&failed) = Some(e.to_string());
                        return;
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e.into());
    }
    fs::write(new.join("pack.json"), r#"{"options": {"use_new_hash": true, "flip_png_files": true}}"#)?;
    if folder(data).exists() {
        fs::remove_dir_all(folder(data))?;
    }
    fs::rename(&new, folder(data))?;
    if let Err(e) = fs::remove_dir_all(&work) {
        log::warn!("{} is not needed any more, and could not be deleted: {e}", work.display());
    }
    Ok(())
}

/// Downloads a tool, unless it is there, and gives its program.
fn tool(tool: &Tool, to: &Path, shared: &Shared, part: (u32, u32)) -> Result<PathBuf> {
    let exe = to.join(tool.exe);
    if exe.is_file() {
        return Ok(exe);
    }
    let zip = net::get_known(tool.url, tool.size, tool.sha256, |n| shared.at(part, n, tool.size).is_ok()).map_err(|e| {
        log::warn!("{}: {e}", tool.url);
        "The tools that make the HD art could not be downloaded. Check the internet connection and try again."
    })?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip))?;
    let new = net::beside(to, "new");
    if new.exists() {
        fs::remove_dir_all(&new)?;
    }
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let Some(name) = file.enclosed_name().filter(|_| file.is_file()) else { continue };
        let name = name.to_string_lossy().replace('\\', "/");
        let Some(take) = tool.takes.iter().find_map(|t| name.find(t).filter(|&at| at == 0 || name[..at].ends_with('/')).map(|at| name[at..].to_owned())) else {
            continue;
        };
        let path = new.join(take);
        fs::create_dir_all(path.parent().expect("inside the folder"))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        fs::write(path, bytes)?;
    }
    fs::rename(&new, to)?;
    Ok(exe)
}

/// Whether a picture is there and complete, not one a tool was stopped in.
fn whole(path: &Path) -> bool {
    path.is_file() && load(path).is_ok()
}

fn names(folder: &Path) -> Result<Vec<std::ffi::OsString>> {
    Ok(fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?.into_iter().map(|f| f.file_name()).collect())
}

/// Runs a tool over the pictures of a folder that are not in the other yet.
fn upscale(exe: &Path, options: &[&str], from: &Path, to: &Path, shared: &Shared, part: (u32, u32)) -> Result<()> {
    fs::create_dir_all(to)?;
    let all = names(from)?;
    let todo = net::beside(from, "todo");
    if todo.exists() {
        fs::remove_dir_all(&todo)?;
    }
    fs::create_dir_all(&todo)?;
    let mut left = Vec::new();
    for name in &all {
        if !whole(&to.join(name)) {
            let _ = fs::remove_file(to.join(name));
            fs::copy(from.join(name), todo.join(name))?;
            left.push(name);
        }
    }
    if left.is_empty() {
        return Ok(());
    }
    let mut command = Command::new(exe);
    command.arg("-i").arg(std::path::absolute(&todo)?).arg("-o").arg(std::path::absolute(to)?).args(options);
    command.current_dir(exe.parent().expect("in its folder")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window, and the game goes first
        command.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    *lock(&shared.child) = Some(command.spawn()?);
    let ended = loop {
        std::thread::sleep(Duration::from_millis(300));
        let done = all.len() - left.len() + left.iter().filter(|n| to.join(n).exists()).count();
        let on = shared.at(part, done, all.len());
        let mut child = lock(&shared.child);
        let running = child.as_mut().expect("just started");
        if on.is_err() {
            let _ = running.kill();
        }
        if let Some(status) = running.try_wait()? {
            *child = None;
            on?;
            break status;
        }
    };
    let missing = left.iter().filter(|n| !whole(&to.join(n))).count();
    if missing > 0 {
        log::warn!("{} ended with {ended}, {missing} pictures missing", exe.display());
        return Err("The HD art could not be made on this PC's graphics card. The game keeps its original drawings.".into());
    }
    fs::remove_dir_all(&todo)?;
    Ok(())
}

/// How a picture gets its outline back.
enum Outline {
    /// From its own, upscaled as a picture too, the file of which this is.
    Own(String),
    /// A face, cut out of its character with a soft edge.
    Face,
    /// It has none, a background.
    None,
}

impl Outline {
    fn source(&self) -> Option<&String> {
        if let Outline::Own(file) = self { Some(file) } else { None }
    }
}

struct Job {
    /// Its RGBA pixels, the size and hash of its texture, and the number the texture's format has in its name.
    image: Picture,
    texture: (usize, usize),
    hash: u64,
    format: u32,
    /// The file of the picture to upscale, and where this one is in it.
    color: String,
    at: (usize, usize),
    outline: Outline,
}

fn u16_at(b: &[u8], at: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(b.get(at..at + 2).ok_or("a layout ends early")?.try_into()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).ok_or("a layout ends early")?.try_into()?) as usize)
}
fn f32_at(b: &[u8], at: usize) -> Result<f64> {
    Ok(f32::from_bits(u32_at(b, at)? as u32) as f64)
}

/// The files of a darc archive, by their names without folders.
fn archive(b: &[u8]) -> Result<Vec<(String, &[u8])>> {
    if !b.starts_with(b"darc") {
        return Err("an archive of the game is not one".into());
    }
    let table = u32_at(b, 16)?;
    let count = u32_at(b, table + 8)?;
    let mut out = Vec::new();
    for i in 1..count {
        let at = table + 12 * i;
        let (name, start, size) = (u32_at(b, at)?, u32_at(b, at + 4)?, u32_at(b, at + 8)?);
        if name >> 24 != 0 {
            continue;
        }
        let mut letters = Vec::new();
        let mut c = table + 12 * count + (name & 0xFF_FFFF);
        while u16_at(b, c)? != 0 {
            letters.push(u16_at(b, c)? as u16);
            c += 2;
        }
        let bytes = start.checked_add(size).and_then(|end| b.get(start..end)).ok_or("an archive of the game ends early")?;
        out.push((String::from_utf16_lossy(&letters), bytes));
    }
    Ok(out)
}

/// The pixels of a .bclim image, its texture's size, hash and format.
fn image(b: &[u8]) -> Result<(Picture, (usize, usize), u64, u32)> {
    let end = b.len().checked_sub(40).filter(|&at| b[at..].starts_with(b"CLIM")).ok_or("a picture of the game is not one")? + 28;
    let (w, h, number) = (u16_at(b, end)?, u16_at(b, end + 2)?, u32_at(b, end + 4)?);
    let format = match number {
        5 => TextureFormat::Rgb565,
        8 => TextureFormat::Rgba4,
        9 => TextureFormat::Rgba8,
        10 => TextureFormat::Etc1,
        11 => TextureFormat::Etc1A4,
        other => return Err(format!("a picture of the game has the format {other}").into()),
    };
    let (tw, th) = (w.next_power_of_two().max(8), h.next_power_of_two().max(8));
    let raw = b.get(..tw * th * format.bits_per_pixel() as usize / 8).ok_or("a picture of the game ends early")?;
    let mut out = Picture::new(w, h, 4);
    for y in 0..h {
        for x in 0..w {
            let texel = sample_texel(raw, format, tw as u32, x as u32, y as u32);
            out.at_mut(x, y).iter_mut().zip(texel).for_each(|(o, t)| *o = t as f32);
        }
    }
    Ok((out, (tw, th), zakuro_gpu::pack::texture_id(raw), number as u32))
}

/// Where a layout has each picture: its middle, from the middle of the screen, y up.
fn places(b: &[u8]) -> Result<HashMap<String, (f64, f64)>> {
    let (mut names, mut materials, mut out) = (Vec::new(), Vec::new(), HashMap::new());
    let mut at = u16_at(b, 6)?;
    for _ in 0..u32_at(b, 16)? {
        let size = u32_at(b, at + 4)?;
        match &b[at..at + 4] {
            b"txl1" => {
                for i in 0..u32_at(b, at + 8)? {
                    let start = u32_at(b, at + 12 + 4 * i)? + at + 12;
                    let name = b.get(start..).ok_or("a layout ends early")?.split(|c| *c == 0).next().unwrap_or_default();
                    names.push(String::from_utf8_lossy(name).into_owned());
                }
            }
            b"mat1" => {
                for i in 0..u32_at(b, at + 8)? {
                    let start = u32_at(b, at + 12 + 4 * i)? + at;
                    materials.push(if u32_at(b, start + 48)? & 3 != 0 { Some(u16_at(b, start + 52)?) } else { None });
                }
            }
            b"pic1" => {
                let name = materials.get(u16_at(b, at + 0x5C)?).copied().flatten().and_then(|i| names.get(i));
                if let Some(name) = name {
                    out.insert(name.clone(), (f32_at(b, at + 36)?, f32_at(b, at + 40)?));
                }
            }
            _ => {}
        }
        at += size.max(8);
    }
    Ok(out)
}

/// The archives of a folder of the game's layouts, in the order of their names.
fn archives<'a>(title: &'a Title, folder: &str) -> Result<Vec<&'a [u8]>> {
    let romfs = title.romfs.as_ref().ok_or("The game file has no RomFS.")?;
    let mut dir = romfs.root()?;
    if let Some((_, nameless)) = romfs.subdirs(&dir).into_iter().find(|(_, d)| d.name.is_empty()) {
        dir = nameless;
    }
    for part in ["layout", folder] {
        dir = romfs.subdirs(&dir).into_iter().find(|(_, d)| d.name == part).ok_or("The game file has no story drawings.")?.1;
    }
    let mut files: Vec<_> = romfs.files(&dir).into_iter().map(|(_, f)| f).filter(|f| f.name.ends_with(".arc")).collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files.iter().map(|f| title.read_romfs(f, 0, f.data_size as usize).ok_or_else(|| "The game file ends early.".into())).collect()
}

/// Puts a picture among the ones to upscale, named by what it holds, so equal ones are upscaled once and earlier work is found again.
fn put(work: &Path, part: &str, picture: &Picture) -> Result<String> {
    let rgb = if picture.c == 1 { Picture { c: 3, px: picture.px.iter().flat_map(|v| [*v; 3]).collect(), ..*picture } } else { picture.clone() };
    let bytes = rgb.to_bytes();
    let name = format!("{part}/{:016X}-{}.png", zakuro_gpu::pack::texture_id(&bytes), rgb.w);
    let path = work.join(&name);
    if !whole(&path) {
        fs::create_dir_all(work.join(part))?;
        save(&path, &rgb)?;
    }
    Ok(name)
}

/// The colours of a picture over grey.
fn on_grey(image: &Picture) -> Picture {
    let over = |p: &[f32]| [0, 1, 2].map(|c| p[c] * p[3] / 255. + GREY * (1. - p[3] / 255.));
    Picture { c: 3, px: image.px.chunks_exact(4).flat_map(over).collect(), ..*image }
}

/// The picture without the clear and half clear pixels left inside a drawing, away from its outline.
fn solid(image: &Picture) -> Picture {
    let (w, h) = (image.w, image.h);
    let alpha = |i: usize| image.px[i * 4 + 3];
    let clear = patches(w, h, |i| alpha(i) == 0.);
    let mut out = image.clone();
    let (Some(outside), Some(drawn)) = (nearest(w, h, |i| clear[i] > 12), nearest(w, h, |i| alpha(i) >= 100.)) else { return out };
    for i in 0..w * h {
        // further than 2.3 pixels from the outside
        if alpha(i) < 255. && outside[i].1 > 5 {
            let from = drawn[i].0 as usize * 4;
            out.px[i * 4..i * 4 + 3].copy_from_slice(&image.px[from..from + 3]);
            out.px[i * 4 + 3] = 255.;
        }
    }
    out
}

/// Every picture to make, with what is upscaled for it written to the work folder.
fn jobs(title: &Title, work: &Path) -> Result<Vec<Job>> {
    let mut jobs: Vec<Job> = Vec::new();
    for bytes in archives(title, "layout_bustup")? {
        let (mut pictures, mut place) = (Vec::new(), HashMap::new());
        for (name, bytes) in archive(bytes)? {
            if name.ends_with(".bclim") {
                pictures.push((name, image(bytes)?));
            } else if name.ends_with(".bclyt") {
                place.extend(places(bytes)?);
            }
        }
        // the largest is the character, the others are its faces
        let Some(body) = (0..pictures.len()).rev().max_by_key(|&i| pictures[i].1 .0.w * pictures[i].1 .0.h) else { continue };
        let (body_name, (body_image, texture, hash, format)) = pictures.swap_remove(body);
        let body = solid(&body_image);
        let rgb = on_grey(&body);
        let bytes = rgb.to_bytes();
        let rgb = Picture::from_bytes(rgb.w, rgb.h, 3, &bytes);
        let middle = place.get(&body_name).copied().unwrap_or_default();
        let (w, h) = (body.w, body.h);
        jobs.retain(|j| j.hash != hash);
        let outline = Outline::Own(put(work, "1-people", &body.channel(3).padded(PAD))?);
        jobs.push(Job { color: put(work, "1-people", &rgb.padded(PAD))?, image: body, texture, hash, format, at: (0, 0), outline });
        for (name, (face, texture, hash, format)) in pictures {
            if jobs.iter().any(|j| j.hash == hash) {
                continue;
            }
            // an expression is drawn on its character first, and cut back out once upscaled
            let to = place.get(&name).ok_or("a face of the game has no place")?;
            let x = (w as f64 / 2. + to.0 - middle.0 - face.w as f64 / 2.).round_ties_even();
            let y = (h as f64 / 2. - to.1 + middle.1 - face.h as f64 / 2.).round_ties_even();
            if x < 0. || y < 0. || x as usize + face.w > w || y as usize + face.h > h {
                return Err("a face of the game is not on its character".into());
            }
            let (x, y) = (x as usize, y as usize);
            let mut on = rgb.clone();
            for fy in 0..face.h {
                for fx in 0..face.w {
                    let from = face.at(fx, fy);
                    let a = from[3] / 255.;
                    on.at_mut(x + fx, y + fy).iter_mut().zip(from).for_each(|(t, f)| *t = *t * (1. - a) + f * a);
                }
            }
            jobs.push(Job { color: put(work, "1-people", &on.padded(PAD))?, image: face, texture, hash, format, at: (x, y), outline: Outline::Face });
        }
    }
    for bytes in archives(title, "layout_bg")? {
        for (name, bytes) in archive(bytes)? {
            if !name.ends_with(".bclim") {
                continue;
            }
            let (image, texture, hash, format) = image(bytes)?;
            let rgb = Picture { c: 3, px: image.px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(), ..image };
            jobs.retain(|j| j.hash != hash);
            jobs.push(Job { color: put(work, "1-places", &rgb.padded(PAD))?, image, texture, hash, format, at: (0, 0), outline: Outline::None });
        }
    }
    Ok(jobs)
}

/// Gives an upscaled picture back what the model changed at the source's own size: its colours,
/// and for a background also the textures it wiped, but not the noise of the compression.
fn true_to(source: &Picture, mut out: Picture, fine: bool) -> Picture {
    let small = out.resized(source.w, source.h, Filter::Box);
    let lost = Picture { px: source.px.iter().zip(&small.px).map(|(s, o)| s - o).collect(), ..*source };
    let mut back = lost.blurred(2.5);
    if fine {
        for (b, l) in back.px.iter_mut().zip(&lost.px) {
            let rest = l - *b;
            *b += rest.signum() * (rest.abs() - 7.).max(0.);
        }
    }
    let back = back.resized(out.w, out.h, Filter::Cubic);
    out.px.iter_mut().zip(&back.px).for_each(|(o, b)| *o = (*o + b).clamp(0., 255.));
    out
}

/// Puts a picture of the pack together from what was upscaled for it.
fn finish(job: &Job, work: &Path, pack: &Path) -> Result<()> {
    let ((w, h), (tw, th)) = ((job.image.w, job.image.h), job.texture);
    // the flying characters are over 4 times the others' size, and do not need as much
    let k = if tw * th > 512 * 256 { 6 } else { SCALE };
    let (pw, ph) = (w + 2 * PAD, h + 2 * PAD);
    let upscaled = |kind: &str| -> Result<Picture> { Ok(load(&work.join("4").join(format!("{:016X}-{kind}.png", job.hash)))?.resized(pw * k, ph * k, Filter::Lanczos)) };
    let source = load(&work.join(&job.color))?.cut(job.at.0, job.at.1, pw, ph);
    let mut rgb = true_to(&source, upscaled("color")?, matches!(job.outline, Outline::None));
    let alpha = match &job.outline {
        Outline::Own(_) => {
            let mut alpha = upscaled("alpha")?.channel(0);
            alpha.px.iter_mut().for_each(|a| *a = ((*a - 12.) * 255. / 231.).clamp(0., 255.));
            // the grey behind the outline goes, for the colour of the nearest pixel wholly inside
            if let Some(inside) = nearest(alpha.w, alpha.h, |i| alpha.px[i] >= 250.) {
                rgb.px = inside.iter().flat_map(|(i, _)| rgb.px[*i as usize * 3..][..3].iter().copied()).collect();
            }
            Some(alpha)
        }
        Outline::Face => {
            // around the lines of a face its character is the same picture, so a soft edge there cannot be seen
            let mut mask = Picture::new(pw, ph, 1);
            for y in 0..h {
                for x in 0..w {
                    mask.at_mut(x + PAD, y + PAD)[0] = if job.image.at(x, y)[3] > 0. { 255. } else { 0. };
                }
            }
            let mut alpha = mask.grown().resized(pw * k, ph * k, Filter::Linear).blurred(k as f32 / 3.);
            alpha.px.iter_mut().for_each(|a| *a = (*a * 1.6).min(255.));
            Some(alpha)
        }
        Outline::None => None,
    };
    // what is past the picture in its texture repeats its border, as filtering reads a little of it
    let (cw, ch) = (((w + 2) * k).min(tw * k), ((h + 2) * k).min(th * k));
    let channels = if alpha.is_some() { 4 } else { 3 };
    let mut out = Picture::new(tw * k, th * k, channels);
    for y in 0..ch {
        for x in 0..cw {
            let to = out.at_mut(x, y);
            to[..3].copy_from_slice(rgb.at(x + PAD * k, y + PAD * k));
            if let Some(alpha) = &alpha {
                to[3] = alpha.at(x + PAD * k, y + PAD * k)[0];
            }
        }
    }
    save(&pack.join(format!("tex1_{tw}x{th}_{:016X}_{}.png", job.hash, job.format)), &out)
}

fn save(path: &Path, picture: &Picture) -> Result<()> {
    let mut png = png::Encoder::new(BufWriter::new(fs::File::create(path)?), picture.w as u32, picture.h as u32);
    png.set_color(if picture.c == 4 { png::ColorType::Rgba } else { png::ColorType::Rgb });
    png.set_depth(png::BitDepth::Eight);
    let mut png = png.write_header()?;
    png.write_image_data(&picture.to_bytes())?;
    Ok(png.finish()?)
}

fn load(path: &Path) -> Result<Picture> {
    let mut decoder = png::Decoder::new(BufReader::new(fs::File::open(path)?));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut png = decoder.read_info()?;
    let mut bytes = vec![0; png.output_buffer_size().ok_or("a picture is too large")?];
    let info = png.next_frame(&mut bytes)?;
    let c = info.color_type.samples();
    let picture = Picture::from_bytes(info.width as usize, info.height as usize, c, &bytes[..info.buffer_size()]);
    Ok(match c {
        3 => picture,
        4 => Picture { c: 3, px: picture.px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(), ..picture },
        1 => Picture { c: 3, px: picture.px.iter().flat_map(|v| [*v; 3]).collect(), ..picture },
        _ => return Err("a picture has channels that are not known".into()),
    })
}
