#!/usr/bin/env python3
"""buttons.py [folder] : puts the buttons "move all of one type" and "upgrade all of one type" into the working copy of the game (game/run; never the originals). Can be run again at any time.
The code is extras/MoveAllType.py, the picture is drawn here; the game's own files get a few short additions, marked MoveAllType. Mods with an own main screen get them too, except Gods of Old and Afterworld (they use the same way of picking a square)."""
import glob, os, sys, struct, zlib
import numpy as np
os.chdir(os.path.dirname(os.path.abspath(__file__)) + '/..'); R = sys.argv[1] if len(sys.argv) > 1 else 'game/run'; B = f'{R}/Beyond the Sword'
OUT = lambda p: 'Gods of Old' in p or 'Afterworld' in p
def patch(p, adds):
    s = open(p, encoding='latin-1', newline='').read(); nl = '\r\n' if '\r\n' in s else '\n'
    if 'MoveAllType' in s: return 'already'
    t = s.replace('\r\n', '\n')
    for old, new in adds:
        if t.count(old) != 1: return f'NOT DONE, {t.count(old)} places for {old.strip()[:50]!r}'
        t = t.replace(old, new)
    f = open(p + '.new', 'w', encoding='latin-1', newline=''); f.write(t.replace('\n', nl)); f.close(); os.replace(p + '.new', p); return 'done'
IMPORT = ('gc = CyGlobalContext()\n', 'import MoveAllType\ngc = CyGlobalContext()\n')
PICK = ("\t\tpPlot = argsList[0]\n\t\tCvUtil.pyPrint('Plot was picked", "\t\tpPlot = argsList[0]\n\t\tMoveAllType.picked(pPlot)\n\t\tCvUtil.pyPrint('Plot was picked")
ROW = ('\t\t\t\t\tif (CyInterface().canCreateGroup()):\n', '\t\t\t\t\tiCount = MoveAllType.button(screen, pHeadSelectedUnit, iCount)\n\n\t\t\t\t\tif (CyInterface().canCreateGroup()):\n')
HAND = ('\tdef handleInput (self, inputClass):\n', '\tdef handleInput (self, inputClass):\n\t\tif MoveAllType.pressed(inputClass): return 1\n')
HELP = ('\t\teWidgetType, iData1, iData2, bOption = argsList\n', '\t\teWidgetType, iData1, iData2, bOption = argsList\n\t\tszHelp = MoveAllType.help(eWidgetType, iData1, iData2)\n\t\tif szHelp: return szHelp\n')
def icon(n, up=False):
    "the picture, n x n: four markers in the corners, arrows to the one in the middle; for upgrades three markers and an arrow up"
    k = 6; N = n * k; y, x = (np.mgrid[0:N, 0:N] + .5) / N; im = np.zeros((N, N, 4)); im[..., :3] = 1
    def box(a, r): q = np.maximum(np.abs(np.stack([x, y]) - .5) - (.5 - a - r), 0); return np.hypot(*q) < r
    def put(m, col): im[m] = [*col, 1]
    put(box(.02, .12), (.38, .40, .56)); inner = box(.06, .10); g = (.80 + .14 * (1 - y))[..., None] * np.array([1, .97, .84]); im[inner, :3] = g[inner]
    for a in (1 / 3, 2 / 3):
        for u in (x, y): put(inner & (np.abs(u - a) < .008), (.70, .66, .52))
    def ring(cx, cy, r): d = np.hypot(x - cx, y - cy); put(d < r + .018, (.16, .16, .10)); put(d < r, (.93, .91, .16)); put(d < r * .62, (.10, .42, .30)); put((d < r * .55) & (y > cy), (.45, .78, .62))
    for sx in () if up else (-1, 1):
        for sy in (-1, 1):
            cx, cy = .5 + sx * .30, .5 + sy * .30; dx, dy = -sx / 2 ** .5, -sy / 2 ** .5; l = (x - cx) * dx + (y - cy) * dy; w = np.abs((x - cx) * dy - (y - cy) * dx)
            for e, col in ((.016, (.1, .1, .1)), (0, (1, 1, 1))): put(((l > .10 - e) & (l < .185 + e) & (w < .022 + e)) | ((l > .165 - e) & (w < (.255 + e * 1.6 - l) * .75) & (l < .255 + e)), col)
            ring(cx, cy, .075)
    if up:
        for e, col in ((.022, (.1, .1, .1)), (0, (.30, .78, .28))): put((np.abs(x - .5) < .085 + e) & (y > .36) & (y < .64 + e), col); put((y > .13 - e * 1.5) & (y < .40 + e) & (np.abs(x - .5) < (y - .13 + e * 1.5) * .85), col)
        for cx in (.23, .5, .77): ring(cx, .79, .085)
    else: ring(.5, .5, .125)
    a = im[..., 3:]; c = (im[..., :3] * a).reshape(n, k, n, k, 3).sum((1, 3)); a = a.reshape(n, k, n, k, 1).sum((1, 3)); return np.concatenate([np.where(a > 0, c / np.maximum(a, 1e-9), 1), a / k / k], 2)
def dds(p, n, up=False):
    s = [n >> i for i in range(n.bit_length())]; h = struct.pack('<4s7I44x', b'DDS ', 124, 0x2100F, n, n, n * 4, 0, len(s)) + struct.pack('<8I', 32, 0x41, 0, 32, 0xFF0000, 0xFF00, 0xFF, 0xFF000000) + struct.pack('<5I', 0x401008, 0, 0, 0, 0); assert len(h) == 128
    os.makedirs(os.path.dirname(p), exist_ok=True); f = open(p, 'wb'); f.write(h)
    for m in s: f.write((icon(m, up)[..., [2, 1, 0, 3]] * 255 + .5).astype(np.uint8).tobytes())
    f.close()
def png(p, n, up=False):
    d = (icon(n, up) * 255 + .5).astype(np.uint8); c = lambda t, b: struct.pack('>I', len(b)) + t + b + struct.pack('>I', zlib.crc32(t + b)); open(p, 'wb').write(b'\x89PNG\r\n\x1a\n' + c(b'IHDR', struct.pack('>2I5B', n, n, 8, 6, 0, 0, 0)) + c(b'IDAT', zlib.compress(b''.join(b'\0' + r.tobytes() for r in d))) + c(b'IEND', b''))
if __name__ == '__main__':
    if 'original' in os.path.realpath(R).split('/'): sys.exit('never in the originals')
    open(f'{B}/Assets/Python/MoveAllType.py', 'w', newline='').write(open('extras/MoveAllType.py').read().replace('\n', '\r\n')); dds(f'{B}/Assets/Art/Interface/Buttons/Actions/MoveAllType.dds', 128); dds(f'{B}/Assets/Art/Interface/Buttons/Actions/UpgradeAllType.dds', 128, True)
    for p in sorted(glob.glob(f'{B}/**/CvMainInterface.py', recursive=True)):
        print(p[len(B) + 1:], '-', 'left out' if OUT(p) else patch(p, [IMPORT, ROW, HAND]))
    for p in sorted(glob.glob(f'{B}/**/CvEventManager.py', recursive=True)):
        print(p[len(B) + 1:], '-', 'left out' if OUT(p) else patch(p, [IMPORT, PICK]))
    for p in sorted(glob.glob(f'{B}/**/CvGameUtils.py', recursive=True)):
        print(p[len(B) + 1:], '-', 'left out' if OUT(p) else patch(p, [IMPORT, HELP]))
