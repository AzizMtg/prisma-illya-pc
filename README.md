# Prisma Illya on PC

Fate/kaleid liner Prisma Illya (3DS, Japan) as a PC game on one screen. It needs your own decrypted copy of the game (.3ds or .cci), and holds no part of it.

**Early version.** The title, menus, story, map, deck editor, gallery and fights run on one screen, and saving and loading work, in English and Japanese. Not checked yet: a full playthrough, multiplayer, the ending video, and PCs other than the one it was made on.

<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>

![The map beside Illya, on one screen](docs/screenshots/map.png)

## Playing

1. Download the newest `prisma-illya-...-windows-x64.zip` from the [Releases](https://github.com/AzizMtg/prisma-illya-pc/releases) page and unpack it into a folder of its own.
2. Start `prisma-illya.exe`.
3. Choose your game file, English or Japanese, and whether you want the HD story art. Then play.

That is all: the game downloads and sets up what you chose by itself. Next time it starts straight away.

Windows may warn about a program it does not know: choose More info, then Run anyway. It needs 64-bit Windows 10 or 11 and a graphics card with Vulkan.
Options and saves are in `%APPDATA%\prisma-illya-pc`, or the folder given with `--data`. `--setup` shows the first screen again, to choose another game file.

### With RecompLauncher

The download works with [RecompLauncher](https://recomplauncher.com). It asks for your game file, and shows the language, HD story art, resolution and other options on the game's page. Play then starts the game straight away. If you chose English, the first start downloads the translation before that.
Everything the game writes stays in the folder the launcher gives it. The launcher updates the game, so the game does not look for a newer translation itself: each version comes with the one that fits it.

## One screen

What the 3DS splits over two screens is one picture here, put together for each kind of scene:

| Scene | What you see |
|---|---|
| Fights | The full 3D view, your cards in a corner. They leave while someone talks, when the deck is empty and when the fight is over. |
| Story | The characters and what they say, nothing else. |
| Map | The map as a panel beside the character. |
| Title and menus | Both screens side by side on one background. |
| Deck editor | The list beside your wheel of cards. |

| A fight with your cards up | The same fight without them |
|---|---|
| ![A fight with the wheel of cards in the corner](docs/screenshots/fight-cards.png) | ![A fight with the whole view free](docs/screenshots/fight.png) |

![Choosing a deck, both screens on one background](docs/screenshots/deck-select.png)

## Keys

Enter: A. Backspace: B. C: X. V: Y. Q and E: L and R. F: Start. WASD: move. Arrows: D-pad. The mouse is the touch screen.
Tab turns the cards on or off, F11 is fullscreen, Esc opens the options, where all of these can be changed. Controllers work too.

## HD story art

The story's characters, faces and backgrounds can be shown 8 times sharper, redrawn by AI from your own copy of the game.

| Off | On |
|---|---|
| ![The original drawings](docs/screenshots/hd-off.png) | ![The HD drawings](docs/screenshots/hd-on.png) |

Turn on HD story art on the first screen, or later in Esc > Display. The game does the rest while you play, and the new drawings show by themselves when they are ready. It took about 2 minutes on a laptop with an RTX 3050 Ti, slower graphics cards take longer. If you quit before, it goes on the next time.
Set Resolution higher too, 8x for a 4K screen.

It downloads [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN) and [Real-CUGAN](https://github.com/nihui/realcugan-ncnn-vulkan) from their own pages, 91 MB, runs them on your PC, and deletes them when it is done. The pictures take about 70 MB. `scripts/make-hd-art.py` does the same by hand.

The pictures are still the game's art: keep them to yourself. The ending pictures stay as they are.

## English or Japanese

The English translation is its own project, [prisma-illya-english](https://github.com/AzizMtg/prisma-illya-english). When you choose English, the game downloads it from that project's Releases page, less than 1 MB, and makes the English files from your own copy, on your PC. Your game file is not changed.

Esc > Language switches between English and Japanese. It changes when the game starts again, so save first, then choose Restart the game. Both languages use the same saves.
A newer translation is downloaded when the game starts, for the next time you play. Esc > Language > Update by itself turns that off. Besides that, the game goes online only to make the HD story art, when you turn it on.

Without internet on that PC: make the patch elsewhere with that project's patcher, choosing Azahar emulator, and unpack it into `%APPDATA%\prisma-illya-pc\mods\00040000000FA700`.

## Building

Rust and MinGW-w64, then `scripts/build-windows.sh`. `scripts/package.py` puts the download together, with the licenses of everything in it. The engine's changes for this game are in `engine/`: a start-up flag the game waits for, the top screen read without waiting for the GPU, and logs and caches kept in a launcher's folder.

## Legal

Unofficial fan work, not connected to or approved by the makers and owners of Fate/kaleid liner Prisma Illya. No game files are included or linked, bring your own copy.
The screenshots show the game's art, which belongs to its owners and is not under this project's license.
The code is under the MIT license, see [LICENSE](LICENSE). The projects it builds on are in [NOTICE.md](NOTICE.md).
