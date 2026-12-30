"""Makes the HD story art: the characters, faces and backgrounds of the game, upscaled 8 times
as a texture pack the port loads. Real-ESRGAN's anime model draws the characters 4 times larger and Real-CUGAN the
backgrounds, whose fine textures it keeps, then Real-CUGAN doubles both without adding anything to them.

    python scripts/make-hd-art.py <romfs folder> <realesrgan-ncnn-vulkan.exe> <realcugan-ncnn-vulkan.exe> <work folder> <pack folder> [gpu]

Everything is made from the player's own copy of the game. The pack is the game's art: do not share it.
"""
import glob, hashlib, json, os, struct, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bclim

SCALE = 8
PAD = 12            # source pixels repeated around a picture, so its borders are not upscaled as edges
M64 = (1 << 64) - 1
K1, MUL = 0xB492B66FBE98F273, 0x9DDFEA08EB382D69


def city(s):
    """CityHash64 of more than 64 bytes, what names a texture in a pack."""
    n = len(s)
    if n <= 64:
        raise ValueError("too short")
    f = lambda i: int.from_bytes(s[i:i + 8], "little")
    rot = lambda v, r: (v >> r | v << (64 - r)) & M64

    def h16(u, v):
        a = (u ^ v) * MUL & M64
        a ^= a >> 47
        b = (v ^ a) * MUL & M64
        b ^= b >> 47
        return b * MUL & M64

    def weak(i, a, b):
        w, x, y, z = f(i), f(i + 8), f(i + 16), f(i + 24)
        a = (a + w) & M64
        b = rot((b + a + z) & M64, 21)
        c = a
        a = (a + x + y) & M64
        b = (b + rot(a, 44)) & M64
        return (a + z) & M64, (b + c) & M64

    x, y = f(n - 40), (f(n - 16) + f(n - 56)) & M64
    z = h16((f(n - 48) + n) & M64, f(n - 24))
    v, w = weak(n - 64, n, z), weak(n - 32, (y + K1) & M64, x)
    x = (x * K1 + f(0)) & M64
    for i in range(0, (n - 1) & ~63, 64):
        x = rot((x + y + v[0] + f(i + 8)) & M64, 37) * K1 & M64
        y = rot((y + v[1] + f(i + 48)) & M64, 42) * K1 & M64
        x ^= w[1]
        y = (y + v[0] + f(i + 40)) & M64
        z = rot((z + w[0]) & M64, 33) * K1 & M64
        v = weak(i, v[1] * K1 & M64, (x + w[0]) & M64)
        w = weak(i + 32, (z + w[1]) & M64, (y + f(i + 16)) & M64)
        z, x = x, z
    return h16((h16(v[0], w[0]) + (y ^ y >> 47) * K1 + z) & M64, (h16(v[1], w[1]) + x) & M64)


assert city(bytes((i * 31 + 7) & 255 for i in range(4096))) == 0xA90603EB23A61B29


def panes(b):
    """{picture: (x, y) of its middle, from the middle of the screen, y up} of a layout."""
    names, mats, out = [], [], {}
    at = struct.unpack_from("<H", b, 6)[0]
    for _ in range(struct.unpack_from("<I", b, 16)[0]):
        kind, size = b[at:at + 4], struct.unpack_from("<I", b, at + 4)[0]
        if kind == b"txl1":
            for i in range(struct.unpack_from("<I", b, at + 8)[0]):
                a = struct.unpack_from("<I", b, at + 12 + 4 * i)[0] + at + 12
                names.append(b[a:b.index(b"\0", a)].decode())
        elif kind == b"mat1":
            for i in range(struct.unpack_from("<I", b, at + 8)[0]):
                a = struct.unpack_from("<I", b, at + 12 + 4 * i)[0] + at
                mats.append(struct.unpack_from("<H", b, a + 52)[0] if struct.unpack_from("<I", b, a + 48)[0] & 3 else None)
        elif kind == b"pic1":
            m = mats[struct.unpack_from("<H", b, at + 0x5C)[0]]
            if m is not None:
                out[names[m]] = struct.unpack_from("<2f", b, at + 36)
        at += size
    return out


def archive(path):
    b = open(path, "rb").read()
    pics, where = {}, {}
    for p, (o, s) in bclim.arc_files(b).items():
        c, name = b[o:o + s], os.path.basename(p)
        if name.endswith(".bclim"):
            w, h, f, tw, th = bclim.info(c)
            raw = c[:tw * th * bclim.BITS[f] // 8]
            pics[name] = dict(img=np.asarray(bclim.decode(c)), hash=city(raw), tex=(tw, th), fmt=bclim.FORMATS.index(f))
        elif name.endswith(".bclyt"):
            where.update(panes(c))
    return pics, where


GREY = 128


def solid(rgba):
    """The picture without the clear and half clear pixels left inside a drawing, away from its outline."""
    rgba = rgba.copy()
    spots, n = ndimage.label(rgba[..., 3] == 0)
    size = np.bincount(spots.ravel(), minlength=n + 1)
    size[0] = 0
    outside = size[spots] > 12
    if not outside.any():
        return rgba
    hole = (rgba[..., 3] < 255) & (ndimage.distance_transform_edt(~outside) > 2.3)
    i = ndimage.distance_transform_edt(rgba[..., 3] < 100, return_distances=False, return_indices=True)
    rgba[hole, :3] = rgba[i[0], i[1], :3][hole]
    rgba[hole, 3] = 255
    return rgba


def on_grey(rgba):
    a = rgba[..., 3:] / 255.
    return np.uint8(rgba[..., :3] * a + GREY * (1 - a) + .5)


def resized(x, size, how):
    """A picture of floats at another size, (width, height)."""
    x = x.astype(np.float32)
    return np.dstack([np.asarray(Image.fromarray(x[..., c]).resize(size, how)) for c in range(x.shape[2])])


def true_to(source, out, fine):
    """Gives an upscaled picture back what the model changed at the source's own size: its colours,
    and for a background also the textures it wiped, but not the noise of the compression."""
    h, w = source.shape[:2]
    lost = source.astype(np.float32) - resized(out, (w, h), Image.BOX)
    broad = ndimage.gaussian_filter(lost, (2.5, 2.5, 0))
    if fine:
        rest = lost - broad
        broad += np.sign(rest) * np.maximum(np.abs(rest) - 7, 0)
    return np.uint8(np.clip(out + resized(broad, (out.shape[1], out.shape[0]), Image.BICUBIC), 0, 255) + .5)


def padded(rgb):
    return np.pad(rgb, ((PAD, PAD), (PAD, PAD)) + ((0, 0),) * (rgb.ndim - 2), "edge")


def upscale(exe, options, gpu, src, dst):
    os.makedirs(dst, exist_ok=True)
    want = [f for f in os.listdir(src) if not os.path.exists(os.path.join(dst, f))]
    if not want:
        return
    part = src + "-todo"
    os.makedirs(part, exist_ok=True)
    for f in os.listdir(part):
        os.remove(os.path.join(part, f))
    for f in want:
        os.link(os.path.join(src, f), os.path.join(part, f))
    done = subprocess.run([exe, "-i", part, "-o", dst, *options, "-g", str(gpu)],
                          cwd=os.path.dirname(exe), capture_output=True, text=True)
    missing = [f for f in want if not os.path.exists(os.path.join(dst, f))]
    if done.returncode or missing:
        raise SystemExit(f"the upscaler failed, {len(missing)} pictures missing\n{done.stderr[-2000:]}")


def main(romfs, esrgan, cugan, work, pack, gpu=0):
    layout = os.path.join(romfs, "layout")
    jobs = {}
    for part in ("people", "places"):
        os.makedirs(os.path.join(work, "1-" + part), exist_ok=True)

    def put(pixels, part="people"):
        """A picture to upscale, named by what it holds, so equal ones and earlier runs are upscaled once."""
        if pixels.ndim == 2:
            pixels = np.repeat(pixels[..., None], 3, 2)
        name = hashlib.sha1(pixels.tobytes() + repr(pixels.shape).encode()).hexdigest()[:16]
        path = os.path.join(work, "1-" + part, name + ".png")
        if not os.path.exists(path):
            Image.fromarray(pixels).save(path)
        return part, name

    for path in sorted(glob.glob(os.path.join(layout, "layout_bustup", "*.arc"))):
        pics, where = archive(path)
        body = max(pics, key=lambda p: pics[p]["img"].size)
        b = dict(pics[body], img=solid(pics[body]["img"]))
        rgb, (h, w) = on_grey(b["img"]), b["img"].shape[:2]
        jobs[b["hash"]] = dict(b, name=body, color=put(padded(rgb)), alpha=put(padded(b["img"][..., 3])), size=(w, h), at=(0, 0))
        for name, p in pics.items():
            if name == body or p["hash"] in jobs:
                continue
            # an expression is drawn on its character first, and cut back out once upscaled
            fh, fw = p["img"].shape[:2]
            x = round(w / 2 + where[name][0] - where[body][0] - fw / 2)
            y = round(h / 2 - where[name][1] + where[body][1] - fh / 2)
            on, a = rgb.astype(float), p["img"][..., 3:] / 255.
            on[y:y + fh, x:x + fw] = on[y:y + fh, x:x + fw] * (1 - a) + p["img"][..., :3] * a
            jobs[p["hash"]] = dict(p, name=name, color=put(padded(np.uint8(on + .5))), alpha=None, size=(fw, fh), at=(x, y))
    for path in sorted(glob.glob(os.path.join(layout, "layout_bg", "*.arc"))):
        for name, p in archive(path)[0].items():
            h, w = p["img"].shape[:2]
            jobs[p["hash"]] = dict(p, name=name, color=put(padded(p["img"][..., :3]), "places"), alpha=False, size=(w, h), at=(0, 0))
    print(len(jobs), "textures", flush=True)
    upscale(esrgan, ["-n", "realesrgan-x4plus-anime", "-s", "4"], gpu, os.path.join(work, "1-people"), os.path.join(work, "2-people"))
    upscale(cugan, ["-m", "models-se", "-n", "-1", "-s", "4"], gpu, os.path.join(work, "1-places"), os.path.join(work, "2-places"))
    print("first pass done", flush=True)

    # the second pass only takes the part of the picture that is needed
    second = os.path.join(work, "3")
    os.makedirs(second, exist_ok=True)
    for j in jobs.values():
        x, y, w, h = *j["at"], *j["size"]
        for kind in ("color", "alpha"):
            if j[kind]:
                name = f"{j['hash']:016X}-{kind}.png"
                j[kind + "2"] = name
                if not os.path.exists(os.path.join(second, name)):
                    im = Image.open(os.path.join(work, "2-" + j[kind][0], j[kind][1] + ".png")).convert("RGB")
                    im.crop(((x) * 4, (y) * 4, (x + w + 2 * PAD) * 4, (y + h + 2 * PAD) * 4)).save(os.path.join(second, name))
    upscale(cugan, ["-m", "models-se", "-n", "-1", "-s", "2"], gpu, second, os.path.join(work, "4"))
    print("second pass done", flush=True)

    os.makedirs(pack, exist_ok=True)
    json.dump({"options": {"use_new_hash": True, "flip_png_files": True}}, open(os.path.join(pack, "pack.json"), "w"))

    def finish(j):
        (w, h), (tw, th) = j["size"], j["tex"]
        # the flying characters are over 4 times the others' size, and do not need as much
        k = 6 if tw * th > 512 * 256 else SCALE

        def load(kind, mode):
            im = Image.open(os.path.join(work, "4", j[kind + "2"])).convert(mode)
            return np.asarray(im if k == SCALE else im.resize(((w + 2 * PAD) * k, (h + 2 * PAD) * k), Image.LANCZOS))
        (x, y), (part, name) = j["at"], j["color"]
        source = np.asarray(Image.open(os.path.join(work, "1-" + part, name + ".png")))[y:y + h + 2 * PAD, x:x + w + 2 * PAD]
        rgb = true_to(source, load("color", "RGB"), part == "places")
        if j["alpha"]:
            alpha = load("alpha", "L").astype(float)
            alpha = np.clip((alpha - 12) * 255 / 231, 0, 255)
            # the grey behind the outline goes, for the colour of the nearest pixel wholly inside
            i = ndimage.distance_transform_edt(alpha < 250, return_distances=False, return_indices=True)
            rgb = rgb[i[0], i[1]]
        elif j["alpha"] is None:
            # around the lines of a face its character is the same picture, so a soft edge there cannot be seen
            m = padded(np.uint8(j["img"][..., 3] > 0) * 255)
            m[:PAD], m[-PAD:], m[:, :PAD], m[:, -PAD:] = 0, 0, 0, 0
            m = Image.fromarray(m).filter(ImageFilter.MaxFilter(3)).resize((m.shape[1] * k, m.shape[0] * k), Image.BILINEAR)
            alpha = np.clip(np.asarray(m.filter(ImageFilter.GaussianBlur(k / 3))).astype(float) * 1.6, 0, 255)
        else:
            alpha = np.full(rgb.shape[:2], 255.)
        out = np.dstack([rgb, np.uint8(alpha + .5)])[PAD * k:, PAD * k:][:th * k, :tw * k]
        # what is past the picture in its texture repeats its border, as filtering reads a little of it
        out = out[:(h + 2) * k, :(w + 2) * k]
        full = np.zeros((th * k, tw * k, 4), np.uint8)
        full[:out.shape[0], :out.shape[1]] = out
        im = Image.fromarray(full)
        if j["alpha"] is False:
            im = im.convert("RGB")
        im.save(os.path.join(pack, f"tex1_{tw}x{th}_{j['hash']:016X}_{j['fmt']}.png"), compress_level=6)
        return j["name"], tuple(im.size)
    with ThreadPoolExecutor(4) as pool:
        done = list(pool.map(finish, jobs.values()))
    size = sum(os.path.getsize(f) for f in glob.glob(os.path.join(pack, "*")))
    print(len(done), "pictures,", size >> 20, "MB")


if __name__ == "__main__":
    main(*sys.argv[1:])
