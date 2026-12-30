# Notices

This project builds on the work of others, each under its own license.

- **Mido** (github.com/K1ngst0m/Mido), the engine in `engine/`. MIT, copyright 2026 SMT4A Recomp contributors.
  It includes Zakuro and the other libraries named in `engine/vendor/`, each with its license there.
- **Dagda** (github.com/K1ngst0m/Dagda). MIT, copyright 2026 SMT4A Recomp contributors.
  The pacing and presentation in `src/desktop.rs` and the boot in `src/engine.rs` follow Dagda's, which drives the same engine.
- **Zakuro** (github.com/fearkov/zakuro), the 3DS runtime inside Mido. MIT, copyright 2026 fearkov.
- **Source Han Sans**, the subset of it Mido ships in `engine/vendor/menu-font.ttf`, which the menu writes letters its system font lacks in.
  SIL Open Font License 1.1, copyright Adobe, see `engine/vendor/LICENSE-menu-font`. No font of the system is shipped.
- **ab_glyph** (github.com/alexheretic/ab-glyph), which draws the menu's letters. MIT or Apache 2.0.
- **Fire Emblem Echoes on PC** (github.com/AzizMtg/fe-echoes-pc), the port this one started from. MIT.
- **The English translation** (github.com/AzizMtg/prisma-illya-english) is a separate project, and is not part of this one. The program downloads it when the player chooses English.

To make the HD story art, the program or `scripts/make-hd-art.py` runs **Real-ESRGAN** (github.com/xinntao/Real-ESRGAN, BSD 3-Clause)
and **Real-CUGAN** (github.com/nihui/realcugan-ncnn-vulkan, MIT) on the player's PC, downloaded from their own pages. Neither is shipped here, nor is any picture made with them.

This is unofficial fan work, not connected to or approved by the makers and owners of Fate/kaleid liner Prisma Illya.
It holds no part of the game. Players need their own copy.

A release must also include the licenses of the Rust crates and of SDL it is built from.
