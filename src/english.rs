//! The English translation, fetched from its own project's releases and made into game files here from the player's own copy.
//! What is downloaded is the project's patcher page, which holds only the differences, and is read for them and never run.
//! The files go in the data folder's `english` folder, apart from the mods folder, so nothing the player put there is touched.
use crate::{engine::TITLE, net, Result};
use base64::Engine as _;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use zakuro_fs::Title;

const RELEASES: &str = "https://api.github.com/repos/AzizMtg/prisma-illya-english/releases?per_page=10";
/// Where a release's files must come from, whatever the list says.
const DOWNLOADS: &str = "https://github.com/AzizMtg/prisma-illya-english/releases/download/";
/// The version that goes with this one of the program, which it gets under a launcher: those update a program themselves, and want it to look for nothing newer.
/// Raise it with each release here that follows one of the translation.
pub const MATCHING: &str = "v0.9-beta";

/// No download, and no file made from one, is near this large.
const MOST: usize = 64 << 20;

/// The files in use, and the ones made for the next start.
fn current(data: &Path) -> PathBuf {
    data.join("english")
}
fn next(data: &Path) -> PathBuf {
    data.join("english.new")
}

/// The version file, which is written last, so files without one are incomplete.
fn version_in(folder: &Path) -> Option<String> {
    fs::read_to_string(folder.join("version.txt")).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

/// The version downloaded, the newest.
pub fn version(data: &Path) -> Option<String> {
    version_in(&next(data)).or_else(|| version_in(&current(data)))
}

/// Whether the game can start in English, with the files downloaded or a patch the player put in the mods folder.
pub fn installed(data: &Path) -> bool {
    version(data).is_some() || zakuro_core::mods::present(data, TITLE)
}

/// The folder whose mods folder the game's changes come from: the downloaded translation when there is one.
pub fn folder(data: &Path) -> PathBuf {
    if version_in(&current(data)).is_some() { current(data) } else { data.to_owned() }
}

/// Puts files made before into use. Only while no game runs from the old ones.
pub fn take_up(data: &Path) {
    let (new, now, old) = (next(data), current(data), data.join("english.old"));
    if version_in(&new).is_none() {
        return;
    }
    let swap = || -> std::io::Result<()> {
        if old.exists() {
            fs::remove_dir_all(&old)?;
        }
        if now.exists() {
            fs::rename(&now, &old)?;
        }
        if let Err(e) = fs::rename(&new, &now) {
            // the ones from before stay in use
            let _ = fs::rename(&old, &now);
            return Err(e);
        }
        Ok(())
    };
    match swap() {
        Ok(()) => drop(fs::remove_dir_all(&old)),
        Err(e) => log::warn!("The new English files wait for the next start: {e}"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Working(&'static str),
    /// Ready for the next start, or nothing newer was there.
    Done,
    Failed(String),
}

/// A download going on in the background.
#[derive(Clone)]
pub struct Fetch(Arc<Mutex<State>>);

impl Fetch {
    /// Gets the newest translation and makes its files, unless it is the version there already.
    pub fn start(data: &Path, game: &Path) -> Fetch {
        let fetch = Fetch(Arc::new(Mutex::new(State::Working("Looking for the English translation..."))));
        let (shared, data, game) = (fetch.clone(), data.to_owned(), game.to_owned());
        std::thread::spawn(move || {
            let result = get(&data, &game, |step| shared.set(State::Working(step)));
            shared.set(match result {
                Ok(()) => State::Done,
                Err(e) => State::Failed(e.to_string()),
            });
        });
        fetch
    }

    fn set(&self, state: State) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = state;
    }

    pub fn state(&self) -> State {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub fn get(data: &Path, game: &Path, step: impl Fn(&'static str)) -> Result<()> {
    step("Looking for the English translation...");
    let (tag, url) = if crate::launcher() {
        (MATCHING.to_owned(), format!("{DOWNLOADS}{MATCHING}/prisma-illya-english-patcher.html"))
    } else {
        newest(&serde_json::from_slice(&download(RELEASES)?)?).ok_or("No English translation was found on its page.")?
    };
    if version(data).as_deref() == Some(tag.as_str()) {
        return Ok(());
    }
    step("Downloading the English translation...");
    let page = String::from_utf8(download(&url)?).map_err(|_| "The English translation did not download well. Try again.")?;
    step("Putting the English text in the game...");
    let made = make(&Title::load(game)?, &page)?;
    write(data, &tag, &made)
}

fn download(url: &str) -> Result<Vec<u8>> {
    net::get(url, MOST as u64).map_err(|e| {
        log::warn!("{url}: {e}");
        "The English translation could not be downloaded. Check the internet connection and try again.".into()
    })
}

/// The newest release that has the patcher, its version and the patcher's address.
fn newest(list: &serde_json::Value) -> Option<(String, String)> {
    list.as_array()?.iter().filter(|r| r["draft"] != true).find_map(|release| {
        let tag = release["tag_name"].as_str()?;
        let asset = release["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-patcher.html")))?;
        let url = asset["browser_download_url"].as_str()?;
        url.starts_with(DOWNLOADS).then(|| (tag.to_owned(), url.to_owned()))
    })
}

/// The text of a script element of the page.
fn element<'a>(page: &'a str, id: &str) -> Result<&'a str> {
    let start = format!(" id=\"{id}\">");
    let text = page.split_once(&start).and_then(|(_, rest)| rest.split_once("</script>"));
    text.map(|(text, _)| text.trim()).ok_or_else(|| "This version of the English translation is not one this program can read. Look for a newer version of the program.".into())
}

#[derive(serde::Deserialize)]
struct Patch {
    title: String,
    /// The hash of the game's program, as the game file holds it.
    code: String,
    ips: String,
    /// Path, size and checksum before, size and checksum after, and how much of the differences are its.
    files: Vec<(String, usize, u32, usize, u32, usize)>,
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    crc.sum()
}

/// The files of the translation, by their path in the mods folder.
fn make(title: &Title, page: &str) -> Result<Vec<(PathBuf, Vec<u8>)>> {
    let base64 = base64::engine::general_purpose::STANDARD;
    let patch: Patch = serde_json::from_str(element(page, "patch")?)?;
    let mut ops = Vec::new();
    flate2::read::ZlibDecoder::new(&base64.decode(element(page, "ops")?)?[..]).take(MOST as u64).read_to_end(&mut ops)?;
    if patch.title != format!("{TITLE:016X}") {
        return Err("The English translation is for another game.".into());
    }
    let code = title.exefs_file(".code").ok_or("The game file has no program.")?;
    if net::hash(code) != patch.code {
        return Err("This copy of the game has a changed program, so the English translation cannot be used with it.".into());
    }
    let romfs = title.romfs.as_ref().ok_or("The game file has no RomFS.")?;
    let mut made = vec![(PathBuf::from("code.ips"), base64.decode(&patch.ips)?)];
    let mut at = 0usize;
    for (path, size, crc, new_size, new_crc, length) in &patch.files {
        let inside = path.split('/').all(|part| !matches!(part, "" | "." | "..") && !part.contains(['\\', ':']));
        let end = at.checked_add(*length).filter(|end| *end <= ops.len());
        let (true, Some(end), true) = (inside, end, *new_size <= MOST) else { return Err("The English translation is damaged.".into()) };
        let old = romfs.lookup(path).ok().and_then(|file| title.read_romfs(&file, 0, *size).filter(|b| b.len() == *size && file.data_size == *size as u64));
        let Some(old) = old.filter(|b| crc32(b) == *crc) else {
            return Err(format!("This copy of the game is damaged or changed ({path}). The English translation needs an untouched one.").into());
        };
        let new = apply(old, &ops[at..end], *new_size).filter(|b| crc32(b) == *new_crc).ok_or("The English translation is damaged.")?;
        made.push((Path::new("romfs").join(path), new));
        at = end;
    }
    Ok(made)
}

/// Differences are, over and over: how many new bytes, those, how many bytes to copy from the old file, and from where.
fn apply(old: &[u8], mut ops: &[u8], size: usize) -> Option<Vec<u8>> {
    fn number(ops: &mut &[u8]) -> Option<usize> {
        let (mut n, mut shift) = (0usize, 0);
        loop {
            let (&b, rest) = ops.split_first()?;
            *ops = rest;
            n |= ((b & 127) as usize).checked_shl(shift).filter(|_| shift < 35)?;
            if b < 128 {
                return Some(n);
            }
            shift += 7;
        }
    }
    let mut out = Vec::with_capacity(size);
    while out.len() < size {
        let fresh = number(&mut ops)?;
        out.extend_from_slice(ops.get(..fresh)?);
        ops = &ops[fresh..];
        let (same, from) = (number(&mut ops)?, number(&mut ops)?);
        out.extend_from_slice(old.get(from..from.checked_add(same)?)?);
        if fresh == 0 && same == 0 || out.len() > size {
            return None;
        }
    }
    Some(out)
}

/// Writes the files for the next start, the version last.
fn write(data: &Path, tag: &str, made: &[(PathBuf, Vec<u8>)]) -> Result<()> {
    let new = next(data);
    if new.exists() {
        fs::remove_dir_all(&new)?;
    }
    let mods = zakuro_core::mods::dir(&new, TITLE);
    for (path, bytes) in made {
        let path = mods.join(path);
        fs::create_dir_all(path.parent().expect("inside the mods folder"))?;
        fs::write(path, bytes)?;
    }
    fs::write(new.join("version.txt"), tag)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differences_make_the_new_file_and_damaged_ones_none() {
        // "new" then 4 bytes from 2, then "!"
        let ops = [3, b'n', b'e', b'w', 4, 2, 1, b'!', 0, 0];
        assert_eq!(apply(b"abcdefgh", &ops, 8).unwrap(), b"newcdef!");
        assert_eq!(apply(b"abc", &ops, 8), None);
        assert_eq!(apply(b"abcdefgh", &ops[..5], 8), None);
        assert_eq!(apply(b"abcdefgh", &[0, 0, 0], 8), None);
        assert_eq!(apply(b"abcdefgh", &ops, 5), None);
    }

    #[test]
    fn the_newest_release_with_a_patcher_from_the_project_is_taken() {
        let release = |tag: &str, draft: bool, name: &str, from: &str| {
            serde_json::json!({"tag_name": tag, "draft": draft, "assets": [{"name": name, "browser_download_url": format!("{from}{tag}/{name}")}]})
        };
        let html = "prisma-illya-english-patcher.html";
        let list = serde_json::json!([
            release("v4", true, html, DOWNLOADS),
            release("v3", false, "notes.txt", DOWNLOADS),
            release("v2", false, html, "https://example.com/"),
            release("v1", false, html, DOWNLOADS),
        ]);
        assert_eq!(newest(&list).unwrap(), ("v1".to_owned(), format!("{DOWNLOADS}v1/{html}")));
        assert_eq!(newest(&serde_json::json!({"message": "rate limit"})), None);
    }

    #[test]
    fn new_files_wait_beside_the_ones_in_use_until_they_are_taken_up() {
        let data = std::env::temp_dir().join(format!("prisma-illya-english-{}", std::process::id()));
        let file = |text: &str| vec![(PathBuf::from("romfs/a.txt"), text.as_bytes().to_vec())];
        assert!(!installed(&data));
        write(&data, "v1", &file("one")).unwrap();
        assert!(installed(&data));
        assert_eq!(folder(&data), data, "not in use yet");
        take_up(&data);
        write(&data, "v2", &file("two")).unwrap();
        let path = zakuro_core::mods::dir(&folder(&data), TITLE).join("romfs/a.txt");
        assert_eq!((fs::read_to_string(&path).unwrap().as_str(), version(&data).as_deref()), ("one", Some("v2")));
        take_up(&data);
        assert_eq!(fs::read_to_string(&path).unwrap(), "two");
        assert!(!next(&data).exists() && !data.join("english.old").exists());
        fs::remove_dir_all(data).unwrap();
    }
}
