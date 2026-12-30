# Prisma Illya on PC

Fate/kaleid liner Prisma Illya (3DS, Japan) as a PC game on one screen. It needs your own decrypted copy of the game (.3ds or .cci), and holds no part of it.

**Early version.** The title, menus, story, map, deck editor and fights run at full speed on one screen. Not checked yet: a full playthrough, saving, the gallery, multiplayer and the ending video. There is no ready-made download for now, it is built from source.

What the 3DS splits over two screens is one picture here, put together for each kind of scene:

| Scene | What you see |
|---|---|
| Fights | The full 3D view, your cards in a corner. They leave while someone talks, when the deck is empty and when the fight is over. |
| Story | The characters and what they say, nothing else. |
| Map | The map as a panel beside the character. |
| Title and menus | Both screens side by side on one background. |
| Deck editor | The list beside your wheel of cards. |

## Playing

    prisma-illya.exe --game "your copy.3ds"

Options and saves go in `%APPDATA%\prisma-illya-pc`, or the folder given with `--data`.

## Keys

Enter: A. Backspace: B. C: X. V: Y. Q and E: L and R. F: Start. WASD: move. Arrows: D-pad. The mouse is the touch screen.
Tab turns the cards on or off, F11 is fullscreen, Esc opens the options, where all of these can be changed. Controllers work too.

## HD story art

The story's characters, faces and backgrounds can be shown 8 times sharper, redrawn by AI from your own copy of the game.
Once they are made, Esc > Display > HD story art turns them on and off while you play. Set Resolution higher too, 8x for a 4K screen.

To make them, unpack the game's RomFS, download [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0) and
[Real-CUGAN](https://github.com/nihui/realcugan-ncnn-vulkan/releases) (the ncnn-vulkan builds), then with Python, numpy, scipy and Pillow:

    python scripts/make-hd-art.py <romfs> <realesrgan-ncnn-vulkan.exe> <realcugan-ncnn-vulkan.exe> <work folder> <data folder>/mods/00040000000FA700/textures [graphics card, 0 or 1]

The pictures are still the game's art: keep them to yourself. The ending pictures stay as they are.

## English

The translation is its own project, [prisma-illya-english](https://github.com/AzizMtg/prisma-illya-english). Put its patch in the data folder, as `mods/00040000000FA700/` with its `code.ips` and `romfs`. The data folder is `%APPDATA%\prisma-illya-pc`, or what `--data` says.

## Building

Rust and MinGW-w64, then `scripts/build-windows.sh`. The engine's changes for this game are in `engine/`: a start-up flag the game waits for, and the top screen read without waiting for the GPU.

## Legal

Unofficial fan work, not connected to or approved by the makers and owners of Fate/kaleid liner Prisma Illya. No game files are included or linked, bring your own copy.
The code is under the MIT license, see [LICENSE](LICENSE). The projects it builds on are in [NOTICE.md](NOTICE.md).
