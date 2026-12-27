//! How large the whole interface is: "Text Size" in Options, Cmd and + or -.
//!
//! The game counts fewer pixels than the resolution chosen, 1636 x 1028 for 1800 x 1131 at 110 %, and lays out its windows for those; d3d9.rs shows them on the whole screen, with all its dots.
//! So everything grows alike and nothing overlaps: texts, buttons, icons, panels, the names on the map. The map itself looks as before.
//! The original needs at least 1024 x 768. Where the interface may not grow that much, the letters alone make up for the rest (textsize.rs).
use crate::{loader, log, textsize::{self, SIZES}}; use x86::*;
/// NiDX9Renderer* create(width, height, window, ...) and int recreate(width, height, ...) of the renderer.
const CREATE: u32 = 0x9a6580; const RECREATE: u32 = 0x9a56c0;
/// The mode of the screen with this format, width and height, or 0: in full screen the renderer takes no other sizes.
const MODE: u32 = 0x9aec70;
/// The start of the renderer: width in ecx, ebx and ebp hold the addresses of the width and the height the interface is laid out for.
const BEGIN: u32 = 0x4562a0;
/// CvInterface (edi) gets the two windows of the event log. The original makes new ones after every change of the resolution and only hides the old ones: they pile up, and every further change takes longer.
const LOGS: u32 = 0x50dad0; const AFTER: u32 = 0x40bf1e;
/// The resolution on its way from the settings to the renderer and from there to the interface; width and height.
const WAY: [u32; 2] = [0xbe2608, 0xbe260c];
/// Here hangs the object whose bit 0x200 at +0xac lets the next picture begin with another resolution.
const FLAGS: u32 = 0xc87160;
static mut OLD: [Option<GuestFn>; 5] = [None; 5];
/// The resolution chosen, what the game counts of it, the size of the interface and of the letters in percent.
static mut FULL: (u32, u32) = (0, 0); static mut COUNT: (u32, u32) = (0, 0); static mut PART: u32 = 100; static mut TEXT: u32 = 0;
/// What the game counted before the last change, until the open windows have been told (popup.rs).
static mut BEFORE: Option<(u32, u32)> = None;
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    let new: [(u32, GuestFn); 5] = [(CREATE, create), (RECREATE, recreate), (BEGIN, begin), (MODE, mode), (LOGS, logs)]; let old: Vec<Option<GuestFn>> = new.iter().map(|n| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == n.0).map(|x| x.1)).collect(); if old.iter().any(|o| o.is_none()) { return }
    for (i, (a, f)) in new.into_iter().enumerate() { OLD[i] = old[i]; loader::set_fn(a, f) }
}
fn part(v: u32, p: u32) -> u32 { (v * 100 + p / 2) / p }
/// `want` percent on a screen of `w` x `h`: how much of it the interface takes, and the letters in it.
pub fn split(want: u32, (w, h): (u32, u32)) -> (u32, u32) {
    let ui = SIZES.into_iter().rev().find(|&s| s <= want && part(w, s) >= 1024 && part(h, s) >= 768).unwrap_or(100); let rest = want * 100 / ui; (ui, SIZES.into_iter().min_by_key(|s| s.abs_diff(rest)).unwrap())
}
/// What the letters get of the size chosen, in percent; before the renderer exists: all of it.
pub unsafe fn letters() -> u32 { if TEXT == 0 { textsize::percent() } else { TEXT } }
/// The resolution that is shown when the game counts `w` x `h`.
pub unsafe fn full(w: u32, h: u32) -> (u32, u32) { if (w, h) == COUNT { FULL } else { (w, h) } }
/// What the game counted when the open windows got their places, and what it counts now; once after a change.
pub unsafe fn before() -> Option<((i32, i32), (i32, i32))> { let i = |p: (u32, u32)| (p.0 as i32, p.1 as i32); BEFORE.take().filter(|b| *b != COUNT).map(|b| (i(b), i(COUNT))) }
unsafe fn divide(full: (u32, u32)) -> (u32, u32) {
    FULL = full; let t; (PART, t) = split(textsize::percent(), full); COUNT = (part(full.0, PART), part(full.1, PART)); if t != TEXT { TEXT = t; textsize::part(t); textsize::look() }
    log!("size", "{} x {}, interface {PART} %, letters {t} %: the game counts {} x {}", full.0, full.1, COUNT.0, COUNT.1); COUNT
}
/// Another size was chosen. What the letters get of it. The interface follows with the next picture.
pub unsafe fn choose(want: u32) -> u32 {
    if FULL.0 == 0 || OLD[0].is_none() { return want } let (ui, t) = split(want, FULL); let o = rd32(FLAGS); if ui != PART && o != 0 { wr32(o + 0xac, rd32(o + 0xac) | 0x200) } if t != TEXT { TEXT = t; textsize::part(t) } t
}
unsafe extern "C" fn create(c: &mut Cpu) { let (w, h) = divide((c.arg(0), c.arg(1))); wr32(c.r[4] + 4, w); wr32(c.r[4] + 8, h); OLD[0].unwrap()(c) }
unsafe extern "C" fn logs(c: &mut Cpu) { if rd32(c.r[4]) == AFTER && rd32(c.r[7] + 0x218) != 0 && rd32(c.r[7] + 0x21c) != 0 { c.ret(0) } else { OLD[4].unwrap()(c) } }
unsafe extern "C" fn mode(c: &mut Cpu) { if (c.arg(1), c.arg(2)) == COUNT { wr32(c.r[4] + 8, FULL.0); wr32(c.r[4] + 12, FULL.1) } OLD[3].unwrap()(c) }
unsafe extern "C" fn begin(c: &mut Cpu) {
    let own = [c.r[3], c.r[5]]; let known = rd32(own[0]) == c.r[1] && rd32(own[1]) == c.arg(1); OLD[2].unwrap()(c);
    if known && COUNT != FULL { for (i, v) in [COUNT.0, COUNT.1].into_iter().enumerate() { wr32(own[i], v) } for (i, v) in [FULL.0, FULL.1].into_iter().enumerate() { wr32(WAY[i], v) } }
}
unsafe extern "C" fn recreate(c: &mut Cpu) {
    let (asked, way) = ((c.arg(0), c.arg(1)), (rd32(WAY[0]), rd32(WAY[1]))); let f = if asked == COUNT && way == FULL { FULL } else { asked }; let was = (FULL, COUNT, PART, TEXT); let t = std::time::Instant::now(); let (w, h) = divide(f);
    for (a, v) in [(c.r[4] + 4, w), (c.r[4] + 8, h), (WAY[0], w), (WAY[1], h)] { wr32(a, v) } OLD[1].unwrap()(c); wr32(WAY[0], f.0); wr32(WAY[1], f.1); if c.r[0] != 2 { (FULL, COUNT, PART, TEXT) = was; textsize::part(TEXT) } // not taken: as before
    log!("size", "another resolution: {:.1} ms, answer {}", t.elapsed().as_secs_f64() * 1e3, c.r[0]); if c.r[0] == 2 { if BEFORE.is_none() { BEFORE = Some(was.1) } textsize::again() }
}
#[cfg(test)] mod t { use super::split; #[test] fn shares() { for (w, want, both) in [((1800, 1131), 100, (100, 100)), ((1800, 1131), 110, (110, 100)), ((1800, 1131), 130, (130, 100)), ((1440, 900), 120, (110, 110)), ((1024, 768), 130, (100, 130)), ((1280, 800), 110, (100, 110)), ((3840, 2160), 130, (130, 100))] { assert_eq!(split(want, w), both, "{w:?} {want}") } } }
