"""Read and write the game's textures: .bclim images inside darc .arc archives."""
import struct
import numpy as np

FORMATS = "L8 A8 LA4 LA8 HILO8 RGB565 RGB8 RGB5A1 RGBA4 RGBA8 ETC1 ETC1A4 L4 A4".split()
BITS = dict(L8=8, A8=8, LA4=8, LA8=16, HILO8=16, RGB565=16, RGB8=24, RGB5A1=16, RGBA4=16, RGBA8=32,
            ETC1=4, ETC1A4=8, L4=4, A4=4)
ETC = np.array([[2, 8], [5, 17], [9, 29], [13, 42], [18, 60], [24, 80], [33, 106], [47, 183]])
MODS = np.concatenate([ETC, -ETC], 1)       # index = low bit + 2 * high bit


def arc_files(b):
    """{path: (offset, size)} of a darc archive."""
    if b[:4] != b"darc":
        raise ValueError("not a darc archive")
    table = struct.unpack_from("<I", b, 16)[0]
    entry = lambda i: struct.unpack_from("<III", b, table + 12 * i)
    count = entry(0)[2]
    names, out, stack = table + 12 * count, {}, [("", count)]
    for i in range(1, count):
        while i >= stack[-1][1]:
            stack.pop()
        n, a, c = entry(i)
        s = names + (n & 0xFFFFFF)
        e = s
        while b[e:e + 2] != b"\0\0":
            e += 2
        path = stack[-1][0] + b[s:e].decode("utf-16le")
        if n >> 24:
            stack.append((path + "/", c))
        else:
            out[path] = (a, c)
    return out


def info(b):
    """(width, height, format name, texture width, texture height)"""
    if b[-40:-36] != b"CLIM":
        raise ValueError("not a bclim image")
    w, h, f = struct.unpack_from("<HHI", b, len(b) - 12)
    p2 = lambda n: max(8, 1 << (n - 1).bit_length())
    return w, h, FORMATS[f], p2(w), p2(h)


def _order(tw, th):
    """Flat pixel index of every texel in storage order (8x8 tiles, Z-order inside)."""
    i = np.arange(64)
    x = (i & 1) | (i >> 1 & 2) | (i >> 2 & 4)
    y = (i >> 1 & 1) | (i >> 2 & 2) | (i >> 3 & 4)
    ty, tx = np.mgrid[0:th // 8, 0:tw // 8]
    return ((ty.reshape(-1, 1) * 8 + y) * tw + tx.reshape(-1, 1) * 8 + x).ravel()


def _blocks(tw, th):
    """Flat pixel index [block, 16] in ETC order; inside a block pixels go down columns."""
    bx, by = np.array([0, 4, 0, 4]), np.array([0, 0, 4, 4])
    ty, tx = np.mgrid[0:th // 8, 0:tw // 8]
    x = (tx.reshape(-1, 1) * 8 + bx).reshape(-1, 1) + np.arange(16) // 4
    y = (ty.reshape(-1, 1) * 8 + by).reshape(-1, 1) + np.arange(16) % 4
    return y * tw + x


def _etc_decode(w):
    """uint64 colour blocks -> [n, 16, 3]"""
    w = w.astype(np.uint64)
    g = lambda s, n: (w >> np.uint64(s) & np.uint64((1 << n) - 1)).astype(int)
    diff, flip = g(33, 1), g(32, 1)
    base = np.zeros((len(w), 2, 3), int)
    for c, s in enumerate((56, 48, 40)):
        a5, d = g(s + 3, 5), g(s, 3)
        b5 = a5 + np.where(d > 3, d - 8, d) & 31
        base[:, 0, c] = np.where(diff, a5 << 3 | a5 >> 2, g(s + 4, 4) * 17)
        base[:, 1, c] = np.where(diff, b5 << 3 | b5 >> 2, g(s, 4) * 17)
    table = np.stack([g(37, 3), g(34, 3)], 1)
    i = np.arange(16)
    sub = np.where(flip[:, None], i % 4 > 1, i // 4 > 1).astype(int)
    idx = np.stack([g(k, 1) + 2 * g(k + 16, 1) for k in range(16)], 1)
    rows = np.arange(len(w))[:, None]
    return np.clip(base[rows, sub] + MODS[table[rows, sub], idx][..., None], 0, 255).astype(np.uint8)


def decode(b, full=False):
    """RGBA pixels [h, w, 4]; full keeps the padding up to the texture size."""
    w, h, f, tw, th = info(b)
    n = tw * th
    raw = np.frombuffer(b, np.uint8, n * BITS[f] // 8)
    out = np.full((n, 4), 255, np.uint8)
    if f.startswith("ETC1"):
        at = _blocks(tw, th)
        if f == "ETC1A4":
            raw = raw.reshape(-1, 16)
            a = raw[:, :8]
            out[at, 3] = np.stack([a & 15, a >> 4], 2).reshape(-1, 16) * 17
            raw = raw[:, 8:]
        out[at, :3] = _etc_decode(np.frombuffer(raw.tobytes(), "<u8"))
    else:
        px = np.zeros((n, 4), int) + 255
        if BITS[f] == 4:
            v = np.stack([raw & 15, raw >> 4], 1).ravel() * 17
        elif BITS[f] == 8:
            v = raw.astype(int)
        elif BITS[f] == 16:
            v = np.frombuffer(raw.tobytes(), "<u2").astype(int)
        else:
            v = raw.reshape(n, -1).astype(int)
        five = lambda x: (x & 31) << 3 | (x & 31) >> 2
        if f in ("L8", "L4"):
            px[:, :3] = v[:, None]
        elif f in ("A8", "A4"):
            px[:, 3] = v
        elif f == "LA4":
            px[:, :3], px[:, 3] = (v >> 4)[:, None] * 17, (v & 15) * 17
        elif f == "LA8":
            px[:, :3], px[:, 3] = (v >> 8)[:, None], v & 255
        elif f == "HILO8":
            px[:, 0], px[:, 1], px[:, 2] = v >> 8, v & 255, 0
        elif f == "RGB565":
            px[:, 0], px[:, 1], px[:, 2] = five(v >> 11), (v >> 5 & 63) << 2 | (v >> 9 & 3), five(v)
        elif f == "RGB5A1":
            px[:, 0], px[:, 1], px[:, 2], px[:, 3] = five(v >> 11), five(v >> 6), five(v >> 1), (v & 1) * 255
        elif f == "RGBA4":
            for c in range(4):
                px[:, c] = (v >> (12 - 4 * c) & 15) * 17
        elif f == "RGB8":
            px[:, :3] = v[:, ::-1]
        else:
            px[:] = v[:, ::-1]
        out[_order(tw, th)] = px
    out = out.reshape(th, tw, 4)
    return out if full else out[:h, :w]


def encode(b, rgba):
    """The same .bclim with new pixels. Pixels that did not change keep their exact value."""
    w, h, f, tw, th = info(b)
    if rgba.shape != (h, w, 4):
        raise ValueError("wrong image size")
    px = decode(b, True).astype(int)
    px[:h, :w] = rgba
    px = px.reshape(-1, 4)[_order(tw, th)]
    if f == "RGBA4":
        q = (px + 8) // 17
        raw = (q[:, 0] << 12 | q[:, 1] << 8 | q[:, 2] << 4 | q[:, 3]).astype("<u2")
    elif f == "RGB565":
        q = (px[:, :3] * (31, 63, 31) + 127) // 255
        raw = (q[:, 0] << 11 | q[:, 1] << 5 | q[:, 2]).astype("<u2")
    elif f == "RGBA8":
        raw = px[:, ::-1].astype(np.uint8)
    elif f == "RGB8":
        raw = px[:, 2::-1].astype(np.uint8)
    else:
        raise ValueError("cannot write " + f)
    raw = raw.tobytes()
    return raw + b[len(raw):]
