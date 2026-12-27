//! The picture of the world that lies around the globe (2048 x 2048 dots).
//!
//! The exe paints all of it again at every change of turns: some 13,000 drawing calls and a stop of a tenth of a second, although only the globe view
//! shows it. Here that work waits until the globe view opens. It then happens within the same picture, before the globe is drawn, so nobody sees an
//! old picture of the world. The first painting after a map was loaded happens at once, as in the original. `CIV4_WORLD=0`: always at once.
use crate::{loader, log}; use x86::*;
/// void update(float), this = the globe, once per picture. It paints everything if bit 0 of the engine's notes is set. For bit 1 (set by CvGame::doTurn)
/// it paints the changed places, or sets bit 0 for the next picture if there are ten or more.
const UPDATE: u32 = 0x4694e0; const DELETE: u32 = 0x8f46b6; const ENGINE: u32 = 0xc8733c;
/// What the view shows: 2 the map, 8 the globe. The exe itself treats 4 like 8 when it decides whether the picture must be up to date.
const VIEW: u32 = 0xc871b4;
static mut OLD: Option<GuestFn> = None;
/// The texture that has been painted once.
static mut DONE: u32 = 0;
/// All of it must be painted before the globe is seen again.
pub static mut OWED: bool = false;
/// Did the picture before show the globe?
static mut SHOWN: bool = false;
/// For the topic "globe": the texture itself.
pub static mut WORLD: usize = 0;
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    if std::env::var("CIV4_WORLD").is_ok_and(|v| v == "0") { return }
    if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == UPDATE) { OLD = Some(f.1); loader::set_fn(UPDATE, update) }
}
/// Squares that were built over several pictures (city.rs) are done now: the globe has to take over the later ones too.
pub unsafe fn changed() { let notes = rd32(rd32(ENGINE) + 0x150); wr32(notes, rd32(notes) | 2) }
unsafe extern "C" fn update(c: &mut Cpu) {
    let (this, view, notes) = (c.r[1], rd32(VIEW), rd32(rd32(ENGINE) + 0x150)); let texture = rd32(this + 0x120);
    let all = rd32(notes) & 1 != 0; let seen = view != 0 && matches!(rd32(view), 4 | 8);
    let (a, e) = (rd32(this + 0x1d8), rd32(this + 0x1dc)); let left = a != 0 && a != e; let opens = seen && !SHOWN; SHOWN = seen;
    if !seen && texture != 0 && texture == DONE && rd32(this + 0x124) == 0 {
        if all { wr32(notes, rd32(notes) & !1); OWED = true; let b = hold(); log!("globe", "the painting waits"); busy(b) }
        // The list of changed places, which painting everything would have emptied
        if OWED && left { let (r, ip) = (c.r, c.eip); let mut p = a; while p < e { let q = rd32(p); if q != 0 { c.invoke(DELETE, &[q]); } p += 4 } wr32(this + 0x1dc, a); (c.r, c.eip) = (r, ip) }
    } else if all || OWED || opens && left { wr32(notes, rd32(notes) | 1); OWED = false; OLD.unwrap()(c); DONE = rd32(this + 0x120); return }
    OLD.unwrap()(c)
}
