"""Puts the Windows download together: python scripts/package.py <prisma-illya.exe> <prisma-illya-VERSION-windows-x64.zip>

The zip holds the program, a short guide, recomplauncher.json for RecompLauncher, and the licenses of everything built into it. No game files, no translation.
Build the program with scripts/build-windows.sh first. Needs cargo in PATH.
"""
import json, os, pathlib, re, subprocess, sys, zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
GUIDE = """Fate/kaleid liner Prisma Illya on PC
Unofficial fan project, not connected to the makers and owners of the game.

1. Unpack the zip into a folder of its own, anywhere.
2. Start prisma-illya.exe.
3. Choose your own decrypted copy of the Japanese game (.3ds or .cci), choose English or Japanese, and play.
   English is downloaded from https://github.com/AzizMtg/prisma-illya-english and needs the internet once.
   HD story art, if you turn it on, is made on your PC while you play. It downloads 91 MB and takes some minutes.

Windows may warn about a program it does not know: choose More info, then Run anyway.
Needs 64-bit Windows 10 or 11 and a graphics card with Vulkan.

Esc in the game opens the options. Enter: A. Backspace: B. WASD: move. Controllers work too.
Saves and options are kept in %APPDATA%\\prisma-illya-pc.

More, and the source: https://github.com/AzizMtg/prisma-illya-pc
"""


def licenses(folder):
    names = re.compile(r"(licen[sc]e|copying|notice|unlicense|copyright)", re.I)
    found = [p for p in sorted(pathlib.Path(folder).iterdir()) if names.match(p.name)]
    files = [f for p in found for f in ([p] if p.is_file() else sorted(p.rglob("*")))]
    return [(f.name, f.read_text("utf-8", "replace").strip()) for f in files if f.is_file()]


def main():
    exe, out = sys.argv[1:3]
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--features", "bundled-sdl", "--filter-platform", "x86_64-pc-windows-gnu"],
        cwd=ROOT, check=True, capture_output=True).stdout)
    used = {n["id"] for n in meta["resolve"]["nodes"]}
    texts, missing = {}, []                 # license text -> the packages under it, so each is there once
    for p in sorted(meta["packages"], key=lambda p: p["name"]):
        if p["id"] not in used or p["source"] is None:
            continue
        name = "%s %s (%s)" % (p["name"], p["version"], p["license"] or "see below")
        found = licenses(os.path.dirname(p["manifest_path"]))
        for _, text in found:
            texts.setdefault(text, []).append(name)
        if not found:
            missing.append("%s, %s, %s" % (name, ", ".join(p["authors"]) or "its authors", p["repository"] or ""))
    sdl = [p for p in meta["packages"] if p["name"] == "sdl3-src"]
    for p in sdl:
        inside = pathlib.Path(p["manifest_path"]).parent
        for f in inside.glob("*/LICENSE.txt"):
            texts.setdefault(f.read_text("utf-8", "replace").strip(), []).append("SDL 3")
    for f in sorted((ROOT / "engine" / "vendor").glob("LICENSE*")):
        texts.setdefault(f.read_text("utf-8", "replace").strip(), []).append("engine/vendor: " + f.name)
    if (ROOT / "engine" / "LICENSE").is_file():
        texts.setdefault((ROOT / "engine" / "LICENSE").read_text("utf-8").strip(), []).append("Mido")
    line = "\n\n" + "=" * 80 + "\n"
    third = "Everything built into prisma-illya.exe, with its license." + "".join(
        line + "\n".join(sorted(set(names))) + "\n\n" + text for text, names in texts.items())
    third += line + "Packages that name their license and ship no copy of it:\n\n" + "\n".join(missing) + "\n"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        z.write(exe, "prisma-illya.exe")
        z.write(ROOT / "recomplauncher.json", "recomplauncher.json")
        for name, text in (("README.txt", GUIDE), ("LICENSE.txt", (ROOT / "LICENSE").read_text("utf-8")),
                           ("NOTICE.txt", (ROOT / "NOTICE.md").read_text("utf-8")), ("THIRD-PARTY-LICENSES.txt", third)):
            z.writestr(name, text.replace("\r\n", "\n").replace("\n", "\r\n"))
    print("%d license texts, SDL %s, without a copy: %s" % (len(texts), any("SDL 3" in n for n in texts.values()), missing))
    print("%s, %.1f MB" % (out, os.path.getsize(out) / 2**20))


if __name__ == "__main__":
    main()
