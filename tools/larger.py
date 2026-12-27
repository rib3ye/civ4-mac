#!/usr/bin/env python3
"""larger.py GAME OUT : the game's buttons enlarged smoothly, worked out from the user's own copy: OUT/small.bin (the round buttons and small symbols, 4 times as large) and OUT/buttons.bin (units, buildings,
technologies and the like, 3 times). crates/rt/src/small.rs and buttons.rs show them on sharp screens. Of a picture with many buttons one is enough here: the program enlarges the others itself."""
import glob, os, struct, sys
import numpy as np
from icons import blur, grow
def packed(f):
    "(name, size, place) of every file in one of the game's packed files"
    d = open(f, 'rb'); d.seek(9)
    for _ in range(struct.unpack('<I', d.read(4))[0]):
        k, = struct.unpack('<I', d.read(4)); name = bytes((c - 1) & 255 for c in d.read(k)).decode('latin1'); d.read(-k % 4 + 8); yield name.lower().replace('\\', '/'), *struct.unpack('<II', d.read(8))
def pictures(game):
    "(name, bytes) of all .dds files that belong to the interface"
    for p in sorted(glob.glob(game + '/**/*', recursive=True)):
        q = p.lower().replace(game.lower(), '')
        if q.endswith('.dds') and '/interface/' in q: yield q, open(p, 'rb').read()
        if q.endswith('.fpk'):
            with open(p, 'rb') as d:
                for n, size, at in packed(p):
                    if n.endswith('.dds') and 'interface/' in n: d.seek(at); yield n, d.read(size)
def unpack(raw, kind):
    "blocks (rows, columns, bytes) as dots: colors and cover, 0 to 1"
    bh, bw, n = raw.shape; c = raw[..., n - 8:].astype(np.uint32); c0, c1 = c[..., 0] | c[..., 1] << 8, c[..., 2] | c[..., 3] << 8; bits = c[..., 4] | c[..., 5] << 8 | c[..., 6] << 16 | c[..., 7] << 24
    rgb = lambda v: np.stack([(v >> 11 & 31) / 31., (v >> 5 & 63) / 63., (v & 31) / 31.], -1); p, q = rgb(c0), rgb(c1); four = (c0 > c1) | (kind != b'DXT1'); f = four[..., None]
    pal = np.stack([p, q, np.where(f, (2 * p + q) / 3, (p + q) / 2), np.where(f, (p + 2 * q) / 3, 0)], 2); i = (bits[..., None] >> 2 * np.arange(16, dtype=np.uint32) & 3).astype(int); col = np.take_along_axis(pal, i[..., None], 2)
    if kind == b'DXT1': a = 1. - ((i == 3) & ~four[..., None])
    elif kind == b'DXT3': a = np.stack([raw[..., :8] & 15, raw[..., :8] >> 4], -1).reshape(bh, bw, 16) / 15.
    else:
        a0, a1 = raw[..., 0] / 255., raw[..., 1] / 255.; v = sum(raw[..., 2 + k].astype(np.uint64) << np.uint64(8 * k) for k in range(6)); big = raw[..., 0] > raw[..., 1]
        t = np.stack([a0, a1] + [np.where(big, ((7 - j) * a0 + j * a1) / 7, ((5 - j) * a0 + j * a1) / 5 if j < 5 else float(j == 6)) for j in range(1, 7)], -1); a = np.take_along_axis(t, (v[..., None] >> np.uint64(3) * np.arange(16, dtype=np.uint64) & np.uint64(7)).astype(int), 2)
    return np.concatenate([col, a[..., None]], -1).reshape(bh, bw, 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(bh * 4, bw * 4, 4)
def tga(b):
    "a .tga file with 32 bits a dot, as it lies in the texture: blue, green, red, cover; None for other kinds"
    kind, w, h, deep, how = b[2], *struct.unpack_from('<HH', b, 12), b[16], b[17]; at = 18 + b[0]
    if deep != 32 or kind not in (2, 10) or b[1]: return None
    if kind == 2: o = b[at:at + w * h * 4]
    else:
        o = bytearray()
        while len(o) < w * h * 4: k = b[at]; n = (k & 127) + 1; at += 1; m = 1 if k > 127 else n; o += b[at:at + 4 * m] * (n // m); at += 4 * m
    a = np.frombuffer(bytes(o[:w * h * 4]), np.uint8).reshape(h, w, 4); return a if how & 32 else a[::-1]
M = (1 << 64) - 1
def total(b, h=0xcbf29ce484222325):
    "the number the program knows a picture by"
    for v in np.frombuffer(b, '<u8').tolist(): h = (h ^ v) * 0x100000001b3 & M; h = (h << 23 | h >> 41) & M
    return h
def larger(a, k):
    w = a[..., 3:]; p = a[..., :3] * w
    for r in (1., 3.): m = blur(w, r); q = blur(p, r) / np.maximum(m, 1e-5); p, w = np.where(w > .3, p, q * .3001), np.where(w > .3, w, .3001)     # colors go on beyond the outline
    c = grow(p / w, k, True); c = c + .6 * (c - blur(c, k * .45)); return (np.concatenate([c, grow(a[..., 3:], k, True)], -1).clip(0, 1) * 255 + .5).astype(np.uint8)
HUD = {'Resource/Civ4/HUD/' + n: w for n, w in {'HUD_icons.tga': 28, 'city_icons.tga': 28, 'HUD_zoom.tga': 36, 'HUD_log.tga': 28, 'wb_icons.tga': 34, 'HUD_jump.tga': 20}.items()} | {'Beyond the Sword/Resource/Civ4/HUD/HUD_BTS_icons.tga': 28}
def main(game, out):
    small, buttons = {}, {}
    for n, w in HUD.items():
        a = tga(open(f'{game}/{n}', 'rb').read())
        for y in range(0, a.shape[0] - w + 1, w):
            for x in range(0, a.shape[1] - w + 1, w):
                c = a[y:y + w, x:x + w]
                if c[..., 3].any(): small[total(c.tobytes(), 0xcbf29ce484222325 ^ w)] = (w, c[..., [2, 1, 0, 3]] / 255.)
    for n, b in pictures(game):
        h, w = struct.unpack_from('<II', b, 12); kind = b[84:88]; k = 8 if kind == b'DXT1' else 16
        if kind not in (b'DXT1', b'DXT3', b'DXT5') or len(b) < 128 + w * h * k // 16 or w % 16 or h % 16: continue
        raw = lambda: np.frombuffer(b, np.uint8, w * h * k // 16, 128).reshape(h // 4, w // 4, k)
        if w == h and w in (16, 32): r = raw(); small[total(r.tobytes())] = (w, unpack(r, kind))
        elif 'interface/buttons/' in n and k == 16 and w % 64 == h % 64 == 0 and w <= 512 and h <= 1024:
            r = raw(); cells = [r[y:y + 16, x:x + 16] for y in range(0, h // 4, 16) for x in range(0, w // 4, 16)]; c = max(cells, key=lambda c: len(np.unique(c))); s = total(c.tobytes())
            if s not in buttons: buttons[s] = unpack(c, kind)
    head = b'CIV4SML2' + struct.pack('<II', len(small), 4); at = 16 + 16 * len(small); body = []
    for s, (w, a) in small.items(): head += struct.pack('<QII', s, w, at); body.append(larger(a, 4).tobytes()); at += len(body[-1])
    open(out + '/small.bin', 'wb').write(head + b''.join(body))
    head = b'CIV4BTN1' + struct.pack('<IIII', len(buttons), len(buttons), 192, 0) + b''.join(struct.pack('<QII', s, i, 0) for i, s in enumerate(buttons)); head += bytes(-len(head) % 16384)
    open(out + '/buttons.bin', 'wb').write(head + b''.join(larger(a, 3).tobytes() for a in buttons.values())); print(len(small), 'small ones,', len(buttons), 'buttons')
if __name__ == '__main__': main(sys.argv[1].rstrip('/'), sys.argv[2])
