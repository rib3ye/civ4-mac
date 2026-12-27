//! The game's question windows ("What would you like to work on next?", events, advice, votes).
//!
//! In the original such a window is never higher than 480 points, whatever the screen, and its list cuts the line that happens to lie on its edge.
//! Here it may take five eighths of the screen's height (the same 480 on a screen of 768), it ends below a whole line, the wheel, the arrows and the
//! thumb stop at whole lines, and a line that would only fit in part is left out until there is room for it. `CIV4_LIST=0`: as in the original.
use crate::{loader, on, text, user}; use x86::*;
/// void show(CvPopup*): places the window and gives it its size. void picture(): once per picture. bool scroll(way, _, _) of the part that scrolls.
/// void place(RECT* out, parent) of any part. bool hit(x, y, flags, _) of any part: does the mouse at x, y touch it?
const SHOW: u32 = 0x57b840; const PICTURE: u32 = 0x414e60; const SCROLL: u32 = 0x84dc58; const PLACE: u32 = 0x7944fd; const HIT: u32 = 0x7943a0;
/// Here a part has just asked for the place of one of its children: 0x7a7a58 decides how much of each child can be seen, 0x7aa... draws them to find out
/// what lies under the mouse. A child outside is left out.
const ASKS: [u32; 2] = [0x7a7b2a, 0x7aaba9];
const SET_SIZE: u32 = 0x791be3; const INNER: u32 = 0x7bd26f; const SCROLL_TO: u32 = 0x848f52; const SCREEN: u32 = 0xc8733c;
/// Function tables of the classes GLabelCtrl, CvGFCPopupCtrl, GScrollPanelCtrl, ReflowButtonCtrl (a line to choose), CvPopupReflowLabel and ReflowLabelCtrl (text).
const LABEL: u32 = 0xae50ac; const WINDOW: u32 = 0xaf4d0c; const PANEL: u32 = 0xae74d4; const LINE: u32 = 0xaf0a6c; const TEXT: [u32; 2] = [0xaf496c, 0xae791c];
static mut OLD: [Option<GuestFn>; 5] = [None; 5];
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    if std::env::var("CIV4_LIST").is_ok_and(|v| v == "0") { return }
    let new: [(u32, GuestFn); 5] = [(SHOW, show), (PICTURE, picture), (SCROLL, scroll), (PLACE, place), (HIT, hit)];
    let old: Vec<Option<GuestFn>> = new.iter().map(|n| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == n.0).map(|x| x.1)).collect(); if old.iter().any(|o| o.is_none()) { return }
    for (i, (a, f)) in new.into_iter().enumerate() { OLD[i] = old[i]; loader::set_fn(a, f) }
}

/// An open window with its list. `limit`: greatest height of the window. `seen`: height of all lines and of the visible part when last looked at.
/// `at`: how far it was scrolled then. `texts`: the texts in it with the height of one line of each.
struct List { window: u32, panel: u32, limit: i32, seen: (i32, i32), sized: u8, at: i32, texts: Vec<(u32, i32)> }
static mut LISTS: Vec<List> = Vec::new();
unsafe fn ok(a: u32) -> bool { a >= 0x10000 && a < 0xF000_0000 && a & 3 == 0 }
unsafe fn int(a: u32) -> i32 { rd32(a) as i32 }
/// A part's top edge and height within its parent, and what it lies in.
unsafe fn top(k: u32) -> i32 { int(k + 0x80) } unsafe fn high(k: u32) -> i32 { int(k + 0x88) } unsafe fn up(k: u32) -> u32 { let p = if k == 0 { 0 } else { rd32(k + 0x48) }; if p == 0 { 0 } else { p - 0x24 } }
/// Height of everything in the list, and where it begins (0 or, scrolled, above that).
unsafe fn all(p: u32) -> i32 { int(p + 0x100) } unsafe fn begins(p: u32) -> i32 { int(p + 0xa4) }
/// The parts inside a part, in the game's order.
unsafe fn kids(c: &mut Cpu, w: u32) -> Vec<u32> { children(c, w, 1) }
/// `which`: 1 without, 3 with the windows that stand by themselves.
unsafe fn children(c: &mut Cpu, w: u32, which: u32) -> Vec<u32> {
    let e = c.r[4]; c.r[4] -= 0x80; let (a, b) = (c.r[4] + 0x10, c.r[4] + 0x40); for i in 0..5 { wr32(a + 4 * i, 0) } wr32(a, 0xaf1dac);
    c.r[1] = w + 0x24; c.invoke(rd32(rd32(w + 0x24) + 0x50), &[a, which]); c.r[1] = b; c.invoke(0x575cd0, &[a]); c.r[1] = a; c.invoke(0x575b90, &[]);
    let mut v = vec![]; loop { c.r[1] = b; let k = c.invoke(0x791bcc, &[]); if k == 0 || v.len() > 2000 { break } v.push(k); c.r[1] = b; c.invoke(0x796b49, &[]); }
    c.r[1] = b; c.invoke(0x575b90, &[]); c.r[4] = e; v
}

/// Where the parts of a list begin and end: each line to choose, each line of a text (a text says what it needs at least: its longest word, one line).
unsafe fn edges(c: &mut Cpu, p: u32) -> (Vec<(i32, i32)>, Vec<(u32, i32)>) {
    let (mut v, mut texts) = (vec![], vec![]);
    for k in kids(c, p) { let (t, h) = (top(k), high(k)); if TEXT.contains(&rd32(k)) {
            let e = c.r[4]; c.r[4] -= 0x20; let a = c.r[4] + 8; wr32(a + 4, 0); c.r[1] = k; c.invoke(rd32(rd32(k) + 0x18c), &[a, 0, 0, 0]); let one = int(a + 4); c.r[4] = e;
            if (8..80).contains(&one) && h % one == 0 { texts.push((k, one)); v.extend((0..h / one).map(|i| (t + i * one, t + (i + 1) * one))); continue } }
        v.push((t, t + h)) }
    (v, texts)
}
unsafe fn scroll_to(c: &mut Cpu, p: u32, y: i32) { c.r[1] = p; let s = c.invoke(INNER, &[]); if ok(s) { let s = rd32(s + 0x10c); if ok(s) { c.r[1] = s; c.invoke(SCROLL_TO, &[rd32(s + 0xfc), y as u32]); } } }

#[allow(static_mut_refs)] unsafe extern "C" fn show(c: &mut Cpu) {
    let b = hold(); let (ret, q) = (rd32(c.r[4]), rd32(c.arg(0) + 4)); let w = rd32(q + 4); let screen = int(rd32(SCREEN) + 0x11c); let mut limit = 0;
    let l = rd32(w + 0xc0); if rd32(w) == WINDOW && ok(l) && rd32(l + 32) & 0x20 != 0 && int(l + 12) >= 480 && (480..20000).contains(&screen) { limit = (screen * 5 / 8).max(480); wr32(l + 12, limit as u32) }
    OLD[0].unwrap_unchecked()(c); let p = rd32(q + 8); if c.eip != ret || limit == 0 || rd32(w) != WINDOW || rd32(p) != PANEL { busy(b); return }
    limit = limit.min(screen - 40 - top(w)).max(480); wr32(l + 12, limit as u32);
    LISTS.retain(|x| x.window != w && x.panel != p); if LISTS.len() > 30 { LISTS.remove(0); } LISTS.push(List { window: w, panel: p, limit, seen: (0, 0), sized: 0, at: 0, texts: vec![] });
    let (r, e) = (c.r, c.eip); look(c); if on!("popup") { tree(c, w, 0) } c.r = r; c.eip = e; busy(b)
}
/// Test aid (command `tree`): print all parts of the windows that draw something or lie under the mouse in the next picture. 1 = asked for, 2 = a whole picture is being watched.
pub static mut TREE: u8 = 0; /** In so many pictures all windows are told that the theme has changed: they measure their text again. */ pub static mut RENEW: u8 = 0; /** What all windows lie in. */ static mut ROOT: u32 = 0; static mut ROOTS: Vec<u32> = Vec::new();
/// Windows whose size shall not change in the next pictures that show them (one that is closed is laid out anew only when it opens): width, height, how many pictures.
static mut KEEP: Vec<(u32, i32, i32, u8)> = Vec::new();
#[allow(static_mut_refs)] unsafe fn kept(c: &mut Cpu) { let b = hold(); let (r, e) = (c.r, c.eip); for (w, x, y, _) in KEEP.clone() { if LOG.contains(&rd32(w)) && (int(w + 0x84), high(w)) != (x, y) { c.r[1] = w; c.invoke(SET_SIZE, &[0, 0, x as u32, y as u32, 5]); } } KEEP.retain_mut(|k| { if !LOG.contains(&rd32(k.0)) { return false } c.r[1] = k.0 + 0x24; if c.invoke(rd32(rd32(k.0 + 0x24) + 0xa8), &[]) & 0xff != 0 { k.3 -= 1 } k.3 > 0 }); c.r = r; c.eip = e; busy(b) }
/// Before every picture, in a game and in the menus.
#[allow(static_mut_refs)] pub unsafe fn each(c: &mut Cpu) { if !LOGS.is_empty() && RENEW == 0 { let b = hold(); let (r, e) = (c.r, c.eip); for w in std::mem::take(&mut LOGS) { if LOG.contains(&rd32(w)) { widen(c, w) } } c.r = r; c.eip = e; busy(b) }
    if !KEEP.is_empty() { kept(c) }
    match RENEW { 0 => (), 1 => { RENEW = 0; if ROOT != 0 && rd32(ROOT) == 0xaacf04 { let b = hold(); let (r, e) = (c.r, c.eip); let t = std::time::Instant::now(); let mut n = 0; renew(c, ROOT, 0, &mut n); crate::log!("size", "{n} parts renewed, {:.1} ms", t.elapsed().as_secs_f64() * 1e3); c.r = r; c.eip = e; busy(b) } } _ => RENEW -= 1 }
    if TITLE.2 { let b = hold(); if crate::textsize::now() > 100 { style(c) } TITLE.2 = false; busy(b) } crate::textsize::picture(c); if TREE == 1 { TREE = 2; ROOTS.clear() } else if TREE == 2 && !ROOTS.is_empty() { TREE = 0; let b = hold(); let (r, e) = (c.r, c.eip); let l = std::mem::take(&mut ROOTS); for w in l { tree(c, w, 0) } c.r = r; c.eip = e; busy(b) } }
#[allow(static_mut_refs)] unsafe extern "C" fn picture(c: &mut Cpu) { each(c);
    if !LISTS.is_empty() { let b = hold(); let (r, e) = (c.r, c.eip); look(c); c.r = r; c.eip = e; busy(b) } OLD[1].unwrap_unchecked()(c) }
/// Lines get their final height only after the window has its width, so this looks again until nothing changes any more.
#[allow(static_mut_refs)] unsafe fn look(c: &mut Cpu) {
    let mut i = 0; while i < LISTS.len() {
        let (w, p) = (LISTS[i].window, LISTS[i].panel); if rd32(w) != WINDOW || rd32(p) != PANEL { LISTS.swap_remove(i); continue } i += 1; let l = &mut LISTS[i - 1];
        // the thumb was let go between two lines
        let at = -begins(p); if at != l.at && user::u().keys[1] & 0x80 == 0 { l.at = at; if let Some(y) = near(c, p, at, |_| true) { if y != at { l.at = y; scroll_to(c, p, y); if on!("popup") { eprintln!("[popup] let go at {at}: to {y}") } } } }
        let (all, view, tall) = (all(p), high(p), high(w)); if (all, view) == l.seen { continue } l.seen = (all, view); if all <= view && l.sized == 0 || l.sized > 5 { continue }
        let (parts, texts) = edges(c, p); l.texts = texts; let room = l.limit - (tall - view); let want = if all <= room { all } else { parts.iter().map(|x| x.1).filter(|&e| e <= room && e > room / 2).max().unwrap_or(room) };
        if on!("popup") { eprintln!("[popup] window {w:x} limit {} height {tall}, list {view} of {all}, room {room}: {want}, texts {:x?}", l.limit, l.texts) }
        if want != view { l.sized += 1; c.r[1] = w; c.invoke(SET_SIZE, &[0, 0, rd32(w + 0x84), (tall + want - view) as u32, 5]); l.seen = (self::all(p), high(p)) }
    }
}
/// The beginning of a line nearest to `y`, or the end of the list; none if that is far away (a text whose lines are not known).
unsafe fn near(c: &mut Cpu, p: u32, y: i32, fits: impl Fn(i32) -> bool) -> Option<i32> { let end = (all(p) - high(p)).max(0); edges(c, p).0.into_iter().map(|x| x.0).filter(|&t| t <= end).chain([0, end]).filter(|&t| fits(t)).min_by_key(|t| (t - y).abs()).filter(|t| (t - y).abs() <= 80) }

/// The wheel (1, 2), the arrows (5, 6) and a click beside the thumb (9, 10) stop where a line begins.
#[allow(static_mut_refs)] unsafe extern "C" fn scroll(c: &mut Cpu) {
    let (s, way, ret) = (c.r[1], c.arg(0), rd32(c.r[4])); let from = int(s + 0xf8); OLD[2].unwrap_unchecked()(c); let to = int(s + 0xf8); if c.eip != ret || to == from { return } let p = up(up(s)); let Some(l) = LISTS.iter_mut().find(|l| l.panel == p) else { return };
    let b = hold(); if on!("popup") { eprintln!("[popup] way {way}: {from} to {to}") }
    if matches!(way, 1 | 2 | 5 | 6 | 9 | 10) { let (r, e) = (c.r, c.eip); if let Some(y) = near(c, p, to, |t| if to > from { t > from } else { t < from }) { if y != to { c.r[1] = s; c.invoke(SCROLL_TO, &[rd32(s + 0xfc), y as u32]); } } c.r = r; c.eip = e; l.at = int(s + 0xf8) }
    busy(b)
}
/// How much of the part `k` of such a list is shown. A line to choose that lies across an edge is not shown at all (the outermost 3 points of one are
/// always empty); of a text only the whole lines, from `.0` to `.1` counted from its top.
enum Shown { All, None, Lines(i32, i32) }
#[allow(static_mut_refs)] unsafe fn shown(k: u32) -> Shown {
    let v = rd32(k); if v != LINE && !TEXT.contains(&v) { return Shown::All } let p = up(k); let Some(l) = LISTS.iter().find(|l| l.panel == p) else { return Shown::All }; let (view, a) = (high(p), top(k) + begins(p)); let e = a + high(k);
    if all(p) <= view || a >= 0 && e <= view || e <= 0 || a >= view { return Shown::All } if v == LINE { return if a < -3 || e > view + 3 { Shown::None } else { Shown::All } }
    let Some(&(_, one)) = l.texts.iter().find(|t| t.0 == k) else { return Shown::All }; let from = ((-a).max(0) + one - 1) / one * one; let to = if e > view { (view - a) / one * one } else { high(k) }; if to > from { Shown::Lines(from, to) } else { Shown::None }
}
unsafe extern "C" fn place(c: &mut Cpu) {
    let (k, out, ret) = (c.r[1], c.arg(0), rd32(c.r[4])); OLD[3].unwrap_unchecked()(c); if !ASKS.contains(&ret) { return }
    if ROOT == 0 { let mut r = k; loop { let u = up(r); if u == 0 { break } r = u } if rd32(r) == 0xaacf04 { ROOT = r } }
    #[allow(static_mut_refs)] if TREE == 2 { let mut r = k; loop { let u = up(r); if u == 0 { break } r = u } if !ROOTS.contains(&r) { ROOTS.push(r) } }
    match shown(k) { Shown::All => (), Shown::None => for (i, v) in [-30000i32, -30000, -30001, -30001].into_iter().enumerate() { wr32(out + 4 * i as u32, v as u32) },
        // The game counts what can be seen from the upper edge of this rectangle; it need not be the true one. One point too wide: a part that
        // seems to fit in is drawn without an edge.
        Shown::Lines(from, to) => { let y = if from > 0 { -from } else { int(out + 4) }; wr32(out + 4, y as u32); wr32(out + 12, (y + to - 1) as u32); wr32(out + 8, rd32(up(k) + 0x98) + 1) } }
}
unsafe extern "C" fn hit(c: &mut Cpu) { if let Shown::None = shown(c.r[1]) { c.r[0] = 0; c.ret(16) } else { OLD[4].unwrap_unchecked()(c) } }

/// The game counts another number of pixels (size.rs): the windows that stand by themselves would keep their old places, and those at the right edge could no longer be seen.
/// What is in the middle stays in the middle, everything else keeps its distance from the nearer edge; the lists get their greatest height anew.
#[allow(static_mut_refs)] pub unsafe fn moved(c: &mut Cpu, from: (i32, i32), to: (i32, i32)) {
    if ROOT == 0 || rd32(ROOT) != 0xaacf04 { return } let (mut find, mut v): (Vec<(u32, u32)>, Vec<Vec<u32>>) = (vec![(ROOT, 0)], vec![]); let size = |k: u32| (int(k + 0x84), high(k));
    // directly in the surface: files, Options, the World Builder; in panels without a size: questions; the parts of a talk with a leader belong together
    while let Some((w, d)) = find.pop() { for k in children(c, w, 3) { let has = size(k).0 > 0 && size(k).1 > 0; if !has && d < 3 { if class(k) == "CvDiplomacyScreen" { let l: Vec<u32> = children(c, k, 3).into_iter().filter(|k| size(*k).0 > 0 && size(*k).1 > 0).collect(); if !l.is_empty() { v.push(l) } } else { find.push((k, d + 1)) } } else if has && size(k) != from && size(k) != to && (d == 1 || rd32(k) == WINDOW) { v.push(vec![k]) } } }
    for l in v {
        // an open event log is laid out anew in the next pictures and then gets as high as everything in it (`kept`)
        if rd32(l[0]) == LOG[0] { let room = to.1 - top(l[0]) - 2; KEEP.retain(|k| k.0 != l[0]); KEEP.push((l[0], size(l[0]).0, if room > 100 { high(l[0]).min(room) } else { high(l[0]) }, 4)); continue }
        let over = |f: &dyn Fn(u32) -> (i32, i32)| l.iter().map(|k| f(*k)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap(); let ((x, x1), (y, y1)) = (over(&|k| (int(k + 0x7c), int(k + 0x7c) + size(k).0)), over(&|k| (top(k), top(k) + size(k).1)));
        let new = |a: i32, z: i32, from: i32, to: i32| { let (n, right) = (z - a, from - z); (if (a - right).abs() <= 8 { (to - n) / 2 } else if a < right { a } else { to - n - right }).min(to - n).max(0) - a }; let dx = new(x, x1, from.0, to.0); let mut dy = new(y, y1, from.1, to.1);
        if let Some(q) = LISTS.iter_mut().find(|q| q.window == l[0]) { dy = 0; q.limit = (to.1 * 5 / 8).max(480).min(to.1 - 40 - y).max(480); q.seen = (0, 0); q.sized = 0; let o = rd32(q.window + 0xc0); if ok(o) { wr32(o + 12, q.limit as u32) } }
        if on!("popup") { eprintln!("[popup] {:x} {} and {} more, {x},{y} to {x1},{y1}: moved by {dx},{dy}", l[0], class(l[0]), l.len() - 1) } if (dx, dy) != (0, 0) { for w in l { c.r[1] = w; c.invoke(SET_SIZE, &[(int(w + 0x7c) + dx) as u32, (top(w) + dy) as u32, 0, 0, 6]); } }
    }
}
/// The class of a C++ object, from the compiler's own notes; the parts of a window (topic `popup`).
unsafe fn class(o: u32) -> String { let v = rd32(o); if !(0xa9c000..0xb8e000).contains(&v) { return format!("? {v:x}") } let l = rd32(v - 4); if !(0xa9c000..0xc00000).contains(&l) { return format!("? {v:x}") } let t = rd32(l + 12); if !(0xa9c000..0xd00000).contains(&t) { return format!("? {v:x}") } text::a(t + 8).trim_start_matches(".?AV").trim_end_matches('@').to_string() }
/// Test aid (command `parts <function table> ...`): all parts of these classes that exist, each with what it lies in, wished and true places.
pub unsafe fn parts(v: &[u32]) { for a in (0x2000_0000u32..0x5000_0000).step_by(4) { if !v.contains(&rd32(a)) || !ok(rd32(a + 0x48)) { continue } let mut r = a; let mut s = String::new(); while r != 0 && s.len() < 1500 { s += &format!(" < {r:x} {} {},{} {} x {} (wished {} x {})", class(r), int(r + 0x7c), top(r), int(r + 0x84), high(r), int(r + 0x70), int(r + 0x74)); r = up(r) } eprintln!("[popup] part{s}") } }
/// The game's own message "theme changed" (GFC OnUpdateTheme, all of it) to a part and everything in it, from the inside out.
unsafe fn renew(c: &mut Cpu, w: u32, d: usize, n: &mut u32) {
    if d < 24 { for k in children(c, w, 3) { renew(c, k, d + 1, n) } } *n += 1; c.r[4] -= 0x60; let m = c.r[4] + 0x20; for (i, v) in [0, 0, 2, 0xf, 0, 0, 0, rd32(0xbf7980) & 0xffff].into_iter().enumerate() { wr32(m + 4 * i as u32, v) }
    if w == TITLE.0 { style(c) } if TABS.contains(&rd32(w)) { wr32(w + 0xf4, rd32(w + 0xf4) & !0x800_0000) } c.r[1] = w; let f = rd32(rd32(w) + 0x10c); if f == 0x791144 { c.invoke(f, &[m]); } /* the root is no part */ c.r[4] += 0x60; measure(c, w); if LOG.contains(&rd32(w)) { #[allow(static_mut_refs)] LOGS.push(w) }
}
/// GTabCtrl, CvGTabCtrl, MyTabCtrl: 0x8000000 at +0xf4 says that the places of the tabs are known. While its window is closed such a part keeps that through a change of the theme, and the tabs would be too narrow when the window opens.
const TABS: [u32; 3] = [0xafa3bc, 0xb0af18, 0xb0a8ec];
/// CvGTurnLog, the event log, and MyTabWindowCtrl, the windows with the units and buildings of the World Builder: they never change their size. They get as wide as their tabs need: (window, its own width, the width it has got here). What the part with the tabs wishes for is no help:
/// that is always a little more than it has. The tabs: at +0x120 the first row of them, there at +0x14 and +0x18 where its tabs begin and end, 0x50 bytes each, the width at +0x10.
const LOG: [u32; 2] = [0xb0beec, 0xb0ac84]; static mut WIDE: Vec<(u32, i32, i32)> = Vec::new(); /** Those to be looked at before the next picture: only then everything in them has its new place. */ static mut LOGS: Vec<u32> = Vec::new();
#[allow(static_mut_refs)] unsafe fn widen(c: &mut Cpu, w: u32) {
    let Some(t) = kids(c, w).into_iter().find(|k| TABS.contains(&rd32(*k))) else { return }; let row = rd32(t + 0x120); if !ok(row) || rd32(t + 0xf4) & 0x800_0000 == 0 { return } let (a, z) = (rd32(row + 0x14), rd32(row + 0x18)); if !ok(a) || z < a || (z - a) % 0x50 != 0 || z - a > 0x50 * 20 { return }
    let need = (a..z).step_by(0x50).map(|t| int(t + 0x10)).sum::<i32>() + 4; let now = int(w + 0x84); let own = WIDE.iter().find(|x| x.0 == w && x.2 == now).map_or(now, |x| x.1); let want = if crate::textsize::now() > 100 { own.max(now - int(t + 0x84) + need) } else { own }; crate::log!("size", "window with tabs {w:x}: {now} wide, its own {own}, tabs need {need} of {}: {want}", int(t + 0x84));
    if want != now && (own..own + 200).contains(&want) { c.r[1] = w; c.invoke(SET_SIZE, &[0, 0, want as u32, high(w) as u32, 5]); WIDE.retain(|x| x.0 != w); WIDE.push((w, own, int(w + 0x84))) }
}
/// GTabCtrl and MyTabCtrl, slots 0x1d0 and 0x1bc (shown or hidden) of the function table: both find the places of the tabs if they are not known. So a window that is made while the letters are big gets its width, too.
const LAYOUT: [u32; 2] = [0x866b9e, 0x866930]; static mut LAYOUT_OLD: [Option<GuestFn>; 2] = [None; 2];
#[allow(static_mut_refs)] unsafe extern "C" fn layout(c: &mut Cpu) {
    let (i, t) = (LAYOUT.iter().position(|a| *a == c.eip).unwrap_or(0), c.r[1]); let known = || rd32(t + 0xf4) & 0x800_0000 != 0; let was = known(); LAYOUT_OLD[i].unwrap_unchecked()(c);
    if !was && known() && crate::textsize::now() > 100 { let w = up(t); if w != 0 && LOG.contains(&rd32(w)) { LOGS.push(w) } }
}
/// The wished size of a field to type in: size* (size* out, int how). It asks for 32 letters X (Popup.py), at bigger letters more than a question window (400 at most) can show. The texts above it get the same width,
/// break their lines there and lose their ends. In such a window it asks for what can be seen.
const FIELD: u32 = 0x7d866a; static mut FIELD_OLD: Option<GuestFn> = None;
unsafe extern "C" fn field(c: &mut Cpu) {
    let (w, out, ret) = (c.r[1], c.arg(0), rd32(c.r[4])); FIELD_OLD.unwrap_unchecked()(c); if c.eip != ret { return } let mut p = up(w); let mut n = 0; while p != 0 && rd32(p) != WINDOW && n < 6 { p = up(p); n += 1 } if p == 0 || rd32(p) != WINDOW { return }
    let l = rd32(p + 0xc0); if !ok(l) { return } let most = int(l + 8) - 40; if most > 100 && int(out) > most { crate::log!("size", "field {w:x}: {} -> {most}", int(out)); wr32(out, most as u32) }
}
/// Texts that a screen puts at a place of its own, and how: 4 around that place, 2 up to it, otherwise from it on (8: around it in height), and the size they got. The part itself does not keep how.
/// Python `setLabel` and `setText` (one that can be clicked, a GButtonCtrl without a frame) are placed by 0x5589e0; `setLabelAt` (0x55bea0) and `setTextAt` (0x55ade0) make one inside a panel, placed by 0x558d70.
/// Texts that a panel places by itself are not among them.
static mut TEXTS: std::collections::BTreeMap<u32, (u32, i32, i32)> = std::collections::BTreeMap::new(); static mut ASKED: u32 = 0; static mut MAKERS: [Option<GuestFn>; 6] = [None; 6]; const LINK: u32 = 0xae576c;
pub unsafe fn install_texts(tables: &[&[(u32, GuestFn)]]) {
    if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == FIELD) { FIELD_OLD = Some(f.1); loader::set_fn(FIELD, field) }
    for (i, a) in LAYOUT.iter().enumerate() { if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == *a) { LAYOUT_OLD[i] = Some(f.1); loader::set_fn(*a, layout) } }
    for (i, a) in TITLES.iter().enumerate() { if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == *a) { TITLED[i] = Some(f.1); loader::set_fn(*a, title) } }
    let new: [(u32, GuestFn); 6] = [(0x7c3083, made), (0x7a3593, made_link), (0x5589e0, placed), (0x558d70, placed_inside), (0x55bea0, label_inside), (0x55ade0, link_inside)];
    let old: Vec<Option<GuestFn>> = new.iter().map(|n| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == n.0).map(|x| x.1)).collect(); if old.iter().any(|o| o.is_none()) { return }
    for (i, (a, f)) in new.into_iter().enumerate() { MAKERS[i] = old[i]; loader::set_fn(a, f) }
}
/// void CvGameTextMgr::getTradeScreenHeader(CvWString& out, int who, int for whom, bool attitude) of the three rules libraries: the title of a leader's window, "Saladin - Arabian Empire (Pleased)".
/// The five little pictures beside it get what it leaves over (the window has 478 points), so with bigger letters a long title gets smaller ones. The label does not know marks like <font=2>; it has a style of the theme.
/// MADE: where the two windows of that kind come back to when they have made the label. TITLE: that label, how many letters it has, is it new.
const TITLES: [u32; 3] = [0x1009a140, 0x1339b560, 0x1389d110]; static mut TITLED: [Option<GuestFn>; 3] = [None; 3]; const MADE: [u32; 2] = [0x552a38, 0x58d206]; static mut TITLE: (u32, u32, bool) = (0, 0, false);
unsafe extern "C" fn title(c: &mut Cpu) { let (i, ret, out) = (TITLES.iter().position(|a| *a == c.eip).unwrap_or(0), rd32(c.r[4]), c.arg(0)); TITLED[i].unwrap_unchecked()(c); if c.eip == ret { TITLE = (0, rd32(out + 0x14), false) } }
unsafe fn style(c: &mut Cpu) {
    let (w, n, _) = TITLE; TITLE.2 = false; if w == 0 || rd32(w) != LABEL { return } let s = crate::textsize::now(); let fits = |px: u32| n * px * s * 45 / 10000 <= 300;
    let name = if s <= 100 || fits(16) { "Size3_Bold" } else if s < 117 || fits(14) { "Size2_Bold" } else { "Size1_Normal" }; let (r, e) = (c.r, c.eip);
    c.r[4] -= 0x100; let (t, v, a) = (c.r[4] + 0x40, c.r[4] + 0x50, c.r[4] + 0x60); text::puta(a, &format!("SF_CtrlTheme_Civ4_Control_Font_{name}"), 0x60); wr32(v, 0); // as the game does it: a string, its number in the theme, the label's property "font"
    c.r[1] = t; c.invoke(0x74bf32, &[a, u32::MAX]); if c.invoke(0x7543b9, &[t, v]) & 255 != 0 { c.r[1] = w + 0x24; c.invoke(rd32(rd32(w + 0x24) + 0xb8), &[rd32(0xc0558c) & 0xffff, rd32(v) & 0xffff, 1, 1, 0x10]); } c.r[1] = t; c.invoke(0x7460c9, &[]); c.r = r; c.eip = e;
    crate::log!("size", "title of {n} letters: {name}")
}
#[allow(static_mut_refs)] unsafe fn note(w: u32, how: u32) { if ok(w) && (rd32(w) == LABEL || rd32(w) == LINK) { TEXTS.insert(w, (how & 15, int(w + 0x84), high(w))); } }
#[allow(static_mut_refs)] unsafe extern "C" fn made(c: &mut Cpu) { let w = c.r[1]; TEXTS.remove(&w); if MADE.contains(&rd32(c.r[4])) { TITLE = (w, TITLE.1, true) } else if TITLE.0 == w { TITLE.0 = 0 } MAKERS[0].unwrap_unchecked()(c) }
#[allow(static_mut_refs)] unsafe extern "C" fn made_link(c: &mut Cpu) { TEXTS.remove(&c.r[1]); MAKERS[1].unwrap_unchecked()(c) }
unsafe extern "C" fn placed(c: &mut Cpu) { let (w, how) = (c.r[0], c.arg(3)); MAKERS[2].unwrap_unchecked()(c); note(w, how) }
unsafe extern "C" fn placed_inside(c: &mut Cpu) { let w = c.r[3]; MAKERS[3].unwrap_unchecked()(c); if ASKED != 0 { note(w, ASKED) } }
unsafe extern "C" fn label_inside(c: &mut Cpu) { ASKED = c.arg(10) & 15 | 16; MAKERS[4].unwrap_unchecked()(c); ASKED = 0 }
unsafe extern "C" fn link_inside(c: &mut Cpu) { ASKED = 16; MAKERS[5].unwrap_unchecked()(c); ASKED = 0 }
/// Such a text gets its box when it is made and never again. Here it gets the box it would have now, unless its screen has given it another one since.
#[allow(static_mut_refs)] unsafe fn measure(c: &mut Cpu, w: u32) {
    let Some(&(how, a, b)) = TEXTS.get(&w) else { return }; let was = (int(w + 0x84), high(w)); if up(w) == 0 || was.0 <= 0 || was != (a, b) || (rd32(w) != LABEL && rd32(w) != LINK) { return }
    let e = c.r[4]; c.r[4] -= 0x60; let m = c.r[4] + 0x20; wr32(m, 0); wr32(m + 4, 0); c.r[1] = w; c.invoke(rd32(rd32(w) + 0x18c), &[m, 1, 0, 0]); let now = (int(m), int(m + 4));
    if now != was && now.0 > 0 {
        let x = int(w + 0x7c) + if how & 4 != 0 { was.0 / 2 - now.0 / 2 } else if how & 2 != 0 { was.0 - now.0 } else { 0 }; let y = top(w) + if how & 8 != 0 { was.1 / 2 - now.1 / 2 } else { 0 };
        crate::log!("size", "text {w:x} ({how}) at {},{} {was:?} -> {x},{y} {now:?}", int(w + 0x7c), top(w)); for (i, v) in [0x8800, x, y, now.0, now.1].into_iter().enumerate() { wr32(m + 4 * i as u32, v as u32) } c.r[1] = w; c.invoke(0x7af6d3, &[m, 1, 0]);
        TEXTS.insert(w, (how, int(w + 0x84), high(w)));
    }
    c.r[4] = e
}
unsafe fn tree(c: &mut Cpu, w: u32, d: usize) { eprintln!("[popup] {}{w:x} {} {},{} {} x {}", "  ".repeat(d), class(w), int(w + 0x7c), top(w), int(w + 0x84), high(w)); if d < 8 { for k in children(c, w, 3) { tree(c, k, d + 1) } } }
