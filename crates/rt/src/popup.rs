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
/// Function tables of the classes CvGFCPopupCtrl, GScrollPanelCtrl, ReflowButtonCtrl (a line to choose), CvPopupReflowLabel and ReflowLabelCtrl (text).
const WINDOW: u32 = 0xaf4d0c; const PANEL: u32 = 0xae74d4; const LINE: u32 = 0xaf0a6c; const TEXT: [u32; 2] = [0xaf496c, 0xae791c];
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
unsafe fn kids(c: &mut Cpu, w: u32) -> Vec<u32> {
    let e = c.r[4]; c.r[4] -= 0x80; let (a, b) = (c.r[4] + 0x10, c.r[4] + 0x40); for i in 0..5 { wr32(a + 4 * i, 0) } wr32(a, 0xaf1dac);
    c.r[1] = w + 0x24; c.invoke(rd32(rd32(w + 0x24) + 0x50), &[a, 1]); c.r[1] = b; c.invoke(0x575cd0, &[a]); c.r[1] = a; c.invoke(0x575b90, &[]);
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
pub static mut TREE: u8 = 0; static mut ROOTS: Vec<u32> = Vec::new();
#[allow(static_mut_refs)] unsafe extern "C" fn picture(c: &mut Cpu) { if TREE == 1 { TREE = 2; ROOTS.clear() } else if TREE == 2 && !ROOTS.is_empty() { TREE = 0; let b = hold(); let (r, e) = (c.r, c.eip); for w in std::mem::take(&mut ROOTS) { tree(c, w, 0) } c.r = r; c.eip = e; busy(b) }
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
    #[allow(static_mut_refs)] if TREE == 2 { let mut r = k; loop { let u = up(r); if u == 0 { break } r = u } if !ROOTS.contains(&r) { ROOTS.push(r) } }
    match shown(k) { Shown::All => (), Shown::None => for (i, v) in [-30000i32, -30000, -30001, -30001].into_iter().enumerate() { wr32(out + 4 * i as u32, v as u32) },
        // The game counts what can be seen from the upper edge of this rectangle; it need not be the true one. One point too wide: a part that
        // seems to fit in is drawn without an edge.
        Shown::Lines(from, to) => { let y = if from > 0 { -from } else { int(out + 4) }; wr32(out + 4, y as u32); wr32(out + 12, (y + to - 1) as u32); wr32(out + 8, rd32(up(k) + 0x98) + 1) } }
}
unsafe extern "C" fn hit(c: &mut Cpu) { if let Shown::None = shown(c.r[1]) { c.r[0] = 0; c.ret(16) } else { OLD[4].unwrap_unchecked()(c) } }

/// The class of a C++ object, from the compiler's own notes; the parts of a window (topic `popup`).
unsafe fn class(o: u32) -> String { let v = rd32(o); if !(0xa9c000..0xb8e000).contains(&v) { return format!("? {v:x}") } let l = rd32(v - 4); if !(0xa9c000..0xc00000).contains(&l) { return format!("? {v:x}") } let t = rd32(l + 12); if !(0xa9c000..0xd00000).contains(&t) { return format!("? {v:x}") } text::a(t + 8).trim_start_matches(".?AV").trim_end_matches('@').to_string() }
/// Test aid (command `parts <function table> ...`): all parts of these classes that exist, each with what it lies in, wished and true places.
pub unsafe fn parts(v: &[u32]) { for a in (0x2000_0000u32..0x5000_0000).step_by(4) { if !v.contains(&rd32(a)) || !ok(rd32(a + 0x48)) { continue } let mut r = a; let mut s = String::new(); while r != 0 && s.len() < 1500 { s += &format!(" < {r:x} {} {},{} {} x {} (wished {} x {})", class(r), int(r + 0x7c), top(r), int(r + 0x84), high(r), int(r + 0x70), int(r + 0x74)); r = up(r) } eprintln!("[popup] part{s}") } }
unsafe fn tree(c: &mut Cpu, w: u32, d: usize) { eprintln!("[popup] {}{w:x} {} {},{} {} x {}", "  ".repeat(d), class(w), int(w + 0x7c), top(w), int(w + 0x84), high(w)); if d < 8 { for k in kids(c, w) { tree(c, k, d + 1) } } }
