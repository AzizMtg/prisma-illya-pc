//! Booting Fate/kaleid liner Prisma Illya (Japan) on Zakuro, with its code compiled at startup by zakuro-aot.
use crate::Result;
use std::{path::Path, time::Instant};
use zakuro_core::{loader, Config, System};

/// The Japanese release, the only one, CTR-P-AYLJ, the copy this build is made for.
pub const TITLE: u64 = 0x0004_0000_000F_A700;
pub const PRODUCT: &str = "CTR-P-AYLJ";

/// Checks that the file is the game this build is made for, before anything else reads it.
pub fn verify(path: &Path) -> Result<()> {
    let title = zakuro_fs::Title::load(path)?;
    if title.program_id() != TITLE {
        return Err(format!(
            "This is not Fate/kaleid liner Prisma Illya (Japan). Expected the title {TITLE:016X}, the file is {:016X}.",
            title.program_id()
        )
        .into());
    }
    if title.romfs.is_none() {
        return Err("The game file has no RomFS. Dump the whole cartridge again.".into());
    }
    if title.ncch.product_code != PRODUCT {
        log::warn!("Expected the product code {PRODUCT}, the file has {}", title.ncch.product_code);
    }
    Ok(())
}

/// The upscaled drawings of the story, a texture pack in the mods folder which scripts/make-hd-art.py makes from the player's own copy, none when it is not there.
pub fn hd_art(data: &Path) -> Option<std::sync::Arc<zakuro_gpu::pack::Pack>> {
    zakuro_gpu::pack::Pack::open(&zakuro_core::mods::textures(data, TITLE)).map(std::sync::Arc::new)
}

/// Whether the English patch is in the mods folder.
pub fn english_installed(data: &Path) -> bool {
    zakuro_core::mods::present(data, TITLE)
}

pub struct Boot<'a> {
    pub data: &'a Path,
    /// With the patch of the mods folder, or the game as it was made.
    pub english: bool,
    pub resolution: u32,
    pub interpolate: bool,
    pub device: Option<std::sync::Arc<zakuro_gpu::SharedDevice>>,
    pub hardware: bool,
}

pub fn boot(path: &Path, boot: Boot<'_>) -> Result<System> {
    // in Japanese the mods come from a folder that is not there, so the game's own files and code run
    let mods = if boot.english { boot.data.to_owned() } else { boot.data.join("no-mods") };
    let mut system = loader::load(
        path,
        Config {
            data_dir: Some(boot.data.to_owned()),
            mod_data_dir: (!boot.english).then(|| mods.clone()),
            resolution: if boot.hardware { boot.resolution } else { 1 },
            device: boot.device,
            interpolate: boot.hardware && boot.interpolate,
            hardware_renderer: boot.hardware,
            // main gives it the pack of hd_art, which the options turn on and off
            texture_packs: false,
            find_recompiled: false,
            ..Default::default()
        },
    )?;
    let title = system.title.as_ref().ok_or("the loader returned no title")?;
    // the code as it runs, with the patch of the mods folder, which the loader put in memory too
    let (code, _) = zakuro_core::mods::code(title, Some(&mods))?;
    let started = Instant::now();
    let image = zakuro_aot::compile_title(TITLE, &title.exheader, &code, &[], &[], zakuro_aot::CompileOptions::default(), |_, _| {});
    let compiled = started.elapsed();
    let (library, count) = mido::bind_image(image, &[], zakuro_aot::PluginState::default(), &mut system.memory)?;
    println!(
        "program={TITLE:016X} abi={} entries={count} code_bytes={} codegen_ms={}",
        recomp_abi::ABI,
        code.len(),
        compiled.as_millis()
    );
    system.recompiled = Some(library);
    Ok(system)
}
