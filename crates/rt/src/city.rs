//! The look of the cities (houses, walls, wonders) and of the squares of the map (farms, mines, villages, resources).
//!
//! Once per picture the exe builds the look of every city anew that has changed since the last one. At the start of a turn that can be many at once, and
//! a stop. Here at most `limit` milliseconds of a picture go into it, but always at least one city; the others follow with the next pictures and keep
//! their old look until then, as cities out of sight do in the original. A new city gets its first look at once: its constructor builds it.
//! The same with the squares of the map: a new age, a traded map or a border that grows can change hundreds of them at once.
//! Right after a game was loaded, or the map replaced by another one ("Regenerate Map"), all are built at once, so that nothing changes before the player's eyes.
//! `CIV4_CITIES=<ms>`: another limit for each of the two, 0 for none, as in the original.
use crate::{loader, log, on}; use std::time::Instant; use x86::*;
/// void rebuild(): goes through all players' cities, calls STEP for each that has changed and clears its mark. void step(), this = the city's body on the map.
const REBUILD: u32 = 0x45a290; const STEP: u32 = 0x5fb1b0;
/// Where the exe keeps the address of CvCity::setLayoutDirty(bool).
const MARK: u32 = 0xbc1e24;
/// void squares(float dt), edi = the owner of the list: once per picture calls SQUARE, update(float dt), of everything that stands on a square of the map. If that square has changed
/// (or its [0x240] says so already), it is built anew and entered into a list of the globe, whose end is at [[0xc8733c]+0x98]+0x1dc.
const SQUARES: u32 = 0x45a260; const SQUARE: u32 = 0x48fe00;
/// Where the exe keeps the addresses of CvPlot::isLayoutDirty() and CvPlot::isLayoutStateDifferent().
const DIRTY: u32 = 0xbc2058; const DIFFERENT: u32 = 0xbc205c;
static mut MAP: [Option<GuestFn>; 2] = [None; 2]; static mut WALK: Option<Instant> = None; static mut DONE: u32 = 0; static mut WAIT: u32 = 0; static mut FULL: bool = false; static mut SPREAD: bool = false;
static mut OLD: [Option<GuestFn>; 2] = [None; 2]; static mut SINCE: Option<Instant> = None; static mut BUILT: u32 = 0; static mut LATER: Vec<u32> = Vec::new();
fn limit() -> u128 { static L: std::sync::OnceLock<u128> = std::sync::OnceLock::new(); *L.get_or_init(|| std::env::var("CIV4_CITIES").ok().and_then(|v| v.parse().ok()).unwrap_or(6)) }
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    let f = |a: u32| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == a).map(|x| x.1); let (Some(r), Some(s)) = (f(REBUILD), f(STEP)) else { return };
    OLD = [Some(r), Some(s)]; loader::set_fn(REBUILD, rebuild); loader::set_fn(STEP, step);
    let (Some(r), Some(s)) = (f(SQUARES), f(SQUARE)) else { return }; MAP = [Some(r), Some(s)]; loader::set_fn(SQUARES, squares); loader::set_fn(SQUARE, square)
}
unsafe extern "C" fn rebuild(c: &mut Cpu) {
    SINCE = Some(Instant::now()); BUILT = 0; OLD[0].unwrap()(c);
    if on!("city") && BUILT > 0 { let b = hold(); log!("city", "{BUILT} built in {:.1} ms, {} later{}", SINCE.unwrap().elapsed().as_secs_f64() * 1e3, (*std::ptr::addr_of!(LATER)).len(), if crate::slice::nested() { ", in between" } else { "" }); busy(b) }
    SINCE = None; if (*std::ptr::addr_of!(LATER)).is_empty() { return }
    let (r, ip) = (c.r, c.eip); while let Some(city) = (*std::ptr::addr_of_mut!(LATER)).pop() { c.r[1] = city; c.invoke(rd32(MARK), &[1]); } (c.r, c.eip) = (r, ip)
}
unsafe extern "C" fn step(c: &mut Cpu) {
    if let Some(t) = SINCE { if BUILT > 0 && limit() > 0 && t.elapsed().as_millis() >= limit() && !crate::load::recent() && !crate::view::recent() {
        let city = rd32(rd32(c.r[1] + 0x80) + 0x11c); let b = hold(); (*std::ptr::addr_of_mut!(LATER)).push(city); busy(b); return c.ret(0) } BUILT += 1 }
    OLD[1].unwrap()(c)
}
unsafe extern "C" fn squares(c: &mut Cpu) {
    WALK = Some(Instant::now()); (DONE, WAIT, FULL) = (0, 0, false); crate::units::begin(); MAP[0].unwrap()(c); crate::units::end();
    if on!("city") && DONE > 0 { let b = hold(); log!("city", "{DONE} squares built in {:.1} ms, {WAIT} later{}", WALK.unwrap().elapsed().as_secs_f64() * 1e3, if crate::slice::nested() { ", in between" } else { "" }); busy(b) } WALK = None; FULL = false;
    if WAIT > 0 { SPREAD = true } else if SPREAD { SPREAD = false; crate::globe::changed() }
}
unsafe extern "C" fn square(c: &mut Cpu) {
    let this = c.r[1]; if FULL && changed(c, this) { WAIT += 1; return c.ret(4) }
    let list = rd32(rd32(0xc8733c) + 0x98) + 0x1dc; let end = rd32(list); MAP[1].unwrap()(c);
    if rd32(list) != end { DONE += 1; if let Some(t) = WALK { if limit() > 0 && t.elapsed().as_millis() >= limit() && !crate::load::recent() && !crate::view::recent() { FULL = true } } }
}
/// Would this square be built anew now?
unsafe fn changed(c: &mut Cpu, this: u32) -> bool {
    if rd8(this + 0x240) != 0 { return f32::from_bits(rd32(this + 0x23c)) <= 0. } let plot = rd32(this + 0x120); if plot == 0 { return false }
    let (r, ip) = (c.r, c.eip); let mut y = false; for f in [DIRTY, DIFFERENT] { c.r[1] = plot; c.invoke(rd32(f), &[]); y |= c.r[0] & 0xff != 0; } (c.r, c.eip) = (r, ip); y
}
