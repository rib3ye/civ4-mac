#!/usr/bin/env python3
"""icons.py ORIGINAL.dds OUT.png : the icons that lie on the map (bread, hammers, coins), 8 times as large, worked out from the user's own copy of the game's picture.
The original has 64 x 64 dots for each icon and looks blurry zoomed in. Here the outline is followed between the dots and drawn sharp, and the edges inside are steepened."""
import struct, sys, zlib
import numpy as np
K = 8
def dxt3(p):
    b = open(p, 'rb').read(); h, w = struct.unpack_from('<2I', b, 12); assert b[:4] == b'DDS ' and b[84:88] == b'DXT3', 'not the picture this was written for'
    d = np.frombuffer(b, np.uint8, w * h, 128).reshape(h // 4, w // 4, 16); a = np.stack([d[..., :8] & 15, d[..., :8] >> 4], -1).reshape(h // 4, w // 4, 16) / 15.
    c = d[..., 8:12].copy().view('<u2').astype(int); rgb = np.stack([(c >> 11) / 31., (c >> 5 & 63) / 63., (c & 31) / 31.], -1); p0, p1 = rgb[..., 0, :], rgb[..., 1, :]
    pal = np.stack([p0, p1, (2 * p0 + p1) / 3, (p0 + 2 * p1) / 3], -2); ix = d[..., 12:16].copy().view('<u4')[..., 0]; ix = np.stack([ix >> 2 * i & 3 for i in range(16)], -1).astype(int)
    col = np.take_along_axis(pal, ix[..., None], -2); im = np.concatenate([col, a[..., None]], -1); return im.reshape(h // 4, w // 4, 4, 4, 4).transpose(0, 2, 1, 3, 4).reshape(h, w, 4)
def grow(f, k, sharp):
    "k times as large; sharp: through the dots (Catmull-Rom), otherwise the softer B-spline"
    for ax in (0, 1):
        n = f.shape[ax]; x = (np.arange(n * k) + .5) / k - .5; i = np.floor(x).astype(int); t = x - i; sh = [1] * f.ndim; sh[ax] = -1
        w = [(-t + 2 * t ** 2 - t ** 3) / 2, (2 - 5 * t ** 2 + 3 * t ** 3) / 2, (t + 4 * t ** 2 - 3 * t ** 3) / 2, (t ** 3 - t ** 2) / 2] if sharp else [(1 - t) ** 3 / 6, (3 * t ** 3 - 6 * t * t + 4) / 6, (-3 * t ** 3 + 3 * t * t + 3 * t + 1) / 6, t ** 3 / 6]
        f = sum(np.take(f, np.clip(i + j - 1, 0, n - 1), ax) * w[j].reshape(sh) for j in range(4))
    return f
def blur(f, s):
    r = int(3 * s + 1); k = np.exp(-np.arange(-r, r + 1) ** 2 / 2 / s / s); k /= k.sum()
    for ax in (0, 1):
        q = np.pad(f, [(r, r) if a == ax else (0, 0) for a in range(f.ndim)], mode='edge'); f = sum(k[j] * np.take(q, range(j, j + f.shape[ax]), ax) for j in range(2 * r + 1))
    return f
def shock(f, n, step):
    "make every edge steeper without moving it: brighter on its bright side, darker on its dark side, never beyond what is around it"
    for _ in range(n):
        g = blur(f @ np.array([.3, .59, .11]), 4.5); gy, gx = np.gradient(g); gyy, gyx = np.gradient(gy); gxy, gxx = np.gradient(gx); m = gx * gx + gy * gy + 1e-9
        e = (gxx * gx * gx + 2 * gxy * gx * gy + gyy * gy * gy) / m; s = np.tanh(e / .0025)[..., None]; q = np.pad(f, [(1, 1), (1, 1), (0, 0)], mode='edge'); near = [q[1:-1, 1:-1], q[:-2, 1:-1], q[2:, 1:-1], q[1:-1, :-2], q[1:-1, 2:]]
        up = np.max(near, 0) - f; down = f - np.min(near, 0); f = f + step * np.where(s < 0, -s * up, -s * down)
    return f
def icon(c):
    a = c[..., 3:]; w = np.clip(a * 1.6 - .6, 0, 1); p = c[..., :3] * w
    for r in (1.2, 4.): m = blur(w, r); q = blur(p, r) / np.maximum(m, 1e-5); p, w = np.where(w > .5, p, q * .5001), np.where(w > .5, w, .5001)   # colors go on beyond the outline
    col = np.clip(blur(grow(p / w, K, True), 2.6), 0, 1); col = np.clip(shock(col, 10, .3), 0, 1); col = np.clip(col + .5 * (col - blur(col, 6.)), 0, 1)
    A = grow(a[..., 0], K, False); A = blur(A, 3.); edge = np.clip((A - .5) * 4 + .5, 0, 1); A = np.maximum(edge, np.clip(A, 0, 1) * .55 * (A > .02)); return np.concatenate([col, A[..., None]], -1)
def png(p, im):
    d = (np.clip(im, 0, 1) * 255 + .5).astype(np.uint8); h, w = d.shape[:2]; c = lambda t, b: struct.pack('>I', len(b)) + t + b + struct.pack('>I', zlib.crc32(t + b))
    open(p, 'wb').write(b'\x89PNG\r\n\x1a\n' + c(b'IHDR', struct.pack('>2I5B', w, h, 8, 6, 0, 0, 0)) + c(b'IDAT', zlib.compress(b''.join(b'\0' + r.tobytes() for r in d), 9)) + c(b'IEND', b''))
if __name__ == '__main__': o = dxt3(sys.argv[1]); png(sys.argv[2], np.concatenate([icon(o[i:i + 64]) for i in range(0, len(o), 64)]))
