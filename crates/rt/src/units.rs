//! What the figures of the units do next (stand, look around, walk, fight).
//!
//! Every figure on the map (a unit has one to five) has a list of movements still to come. Once per picture the exe goes through all of them and starts what is due. At the change of turns that
//! can be hundreds at once, and many lists have several movements that nobody will see any more: each is started and run through to its end in steps of 0.12 seconds. With 150 units that took
//! 0.14 seconds, a stop. Here at most `limit` milliseconds of a picture go into it, twice that for figures the camera can see, and those out of sight wait while one in sight does. The others
//! follow with the next pictures and get the time they have missed, so nobody ends up behind. At least one goes on in every picture.
//! When the game gives such a figure something new to do, or asks where it will be, it catches up first: the new movement begins from where the figure would have been in the original.
//! Right after a game was loaded, or the map replaced by another one, all start at once, as in the original. `CIV4_UNITS=<ms>`: another limit, 0 for none.
use crate::{loader, log, on}; use std::{collections::HashMap, time::Instant}; use x86::*;
/// void events(float dt), eax = the list: [0] the figure, +8 and +0xc the first movement and the end, +0x18 its clock, +0x1c when the first one began, +0x20 it has not begun yet.
/// A movement's table: +8 begin(figure), +0xc go on(figure, time), +0x20 float how long.
const EVENTS: u32 = 0x4c18e0;
/// After so many pictures a figure out of sight counts as one in sight.
const PATIENCE: u32 = 90;
/// Functions that change a list or work something out from it, and where they get it (a register, or 8 for the first argument): it goes away, new lengths, whole length, something added, all to
/// their ends, three more that add, and where the figure will be at a time, at the end, and which way it will look then.
const ALSO: [(u32, usize); 11] = [(0x4c14d0, 8), (0x4c15c0, 0), (0x4c1640, 7), (0x4c1690, 2), (0x4c16c0, 1), (0x4c17c0, 0), (0x4c1820, 0), (0x4c1880, 0), (0x4c1a00, 0), (0x4c1af0, 7), (0x4c1b80, 3)];
static mut REST: [Option<GuestFn>; 11] = [None; 11];
static mut OLD: Option<GuestFn> = None; static mut WALK: bool = false; static mut FREE: bool = false; static mut SPENT: f64 = 0.;
/// Started, left for later, and how many of those are in sight; the last also for the picture before.
static mut DONE: u32 = 0; static mut LATE: u32 = 0; static mut SEEN: [u32; 2] = [0; 2];
/// The figures that wait: the time they have missed and for how many pictures. From the last picture, and for the next one (a figure that is gone by then is forgotten).
static mut WAIT: Option<[HashMap<u32, (f32, u32)>; 2]> = None;
fn limit() -> f64 { static L: std::sync::OnceLock<f64> = std::sync::OnceLock::new(); *L.get_or_init(|| std::env::var("CIV4_UNITS").ok().and_then(|v| v.parse().ok()).unwrap_or(6.)) }
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) { let Some(x) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == EVENTS) else { return }; OLD = Some(x.1); WAIT = Some(Default::default()); loader::set_fn(EVENTS, events);
    for (i, (at, _)) in ALSO.iter().enumerate() { if let Some(x) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == *at) { REST[i] = Some(x.1); loader::set_fn(*at, also) } }
}
/// Before and after the walk through everything on the map (city.rs).
pub unsafe fn begin() { let b = hold(); if let Some(w) = &mut *std::ptr::addr_of_mut!(WAIT) { w.swap(0, 1); w[1].clear() } FREE = limit() <= 0. || crate::load::recent() || crate::view::recent(); SEEN = [SEEN[1], 0]; (WALK, SPENT, DONE, LATE) = (true, 0., 0, 0); busy(b) }
pub unsafe fn end() { WALK = false; if on!("units") && DONE > 0 { let b = hold(); log!("units", "{DONE} started in {SPENT:.1} ms, {LATE} later, {} in sight{}", SEEN[1], if crate::slice::nested() { ", in between" } else { "" }); busy(b) } }
unsafe extern "C" fn events(c: &mut Cpu) {
    let old = OLD.unwrap(); if !WALK { return old(c) } let q = c.r[0]; let b = hold(); let (missed, n) = waiting(q).unwrap_or((0., 0)); busy(b);
    let dt = f32::from_bits(c.arg(0)) + missed; if missed != 0. { wr32(c.r[4] + 4, dt.to_bits()) } if !due(c, q, dt) { return old(c) }
    if !FREE && DONE > 0 {
        let first = in_sight(q) || n >= PATIENCE; let room = if first { SPENT < 2. * limit() } else { SPENT < limit() && SEEN[0] == 0 };
        if !room { let b = hold(); (*std::ptr::addr_of_mut!(WAIT)).as_mut().unwrap()[1].insert(q, (dt, n + 1)); busy(b); LATE += 1; SEEN[1] += first as u32; return c.ret(4) }
    }
    let t = Instant::now(); old(c); DONE += 1; SPENT += t.elapsed().as_secs_f64() * 1e3
}
/// What this list still has to make up for. It is forgotten here.
unsafe fn waiting(q: u32) -> Option<(f32, u32)> { let w = (*std::ptr::addr_of_mut!(WAIT)).as_mut().unwrap(); if w[0].is_empty() && w[1].is_empty() { return None } let (a, b) = (w[0].remove(&q), w[1].remove(&q)); b.or(a) }
unsafe extern "C" fn also(c: &mut Cpu) {
    let i = ALSO.iter().position(|x| x.0 == c.eip).unwrap(); let q = if ALSO[i].1 == 8 { c.arg(0) } else { c.r[ALSO[i].1] }; let b = hold(); let w = waiting(q); busy(b);
    if let (Some((missed, _)), true) = (w, i > 0) { let (r, ip, walk) = (c.r, c.eip, WALK); WALK = false; c.r[0] = q; c.invoke(EVENTS, &[missed.to_bits()]); WALK = walk; (c.r, c.eip) = (r, ip); if on!("units") { let b = hold(); log!("units", "{:x}: {missed:.3} s made up for", ALSO[i].0); busy(b) } }
    REST[i].unwrap()(c)
}
/// Does a movement begin or end within this time? (Not for a figure that has never been looked at: it would stand there with its arms stretched out.)
unsafe fn due(c: &mut Cpu, q: u32, dt: f32) -> bool {
    let f = |a: u32| f32::from_bits(rd32(q + a)); let first = rd32(q + 8); if first == 0 || rd32(q + 0xc) == first || f(0x18) == 0. { return false } if rd8(q + 0x20) != 0 { return true }
    let e = rd32(first); let (r, ip) = (c.r, c.eip); c.r[1] = e; c.invoke(rd32(rd32(e) + 0x20), &[]); let long = c.fpop() as f32; (c.r, c.eip) = (r, ip); f(0x18) + dt - f(0x1c) >= long
}
/// Is the figure about where the camera looks? The camera: +0x13c where it is, +0x17c what it looks at; a figure: +0x70 its pose (nine numbers for the direction, then the place).
unsafe fn in_sight(q: u32) -> bool {
    let (cam, pose) = (rd32(rd32(0xc8733c) + 8), rd32(rd32(q) + 0x70)); if cam == 0 || pose == 0 { return true }
    let f = |a: u32| f32::from_bits(rd32(a)); let to = [f(cam + 0x17c), f(cam + 0x180), f(cam + 0x184)]; let far = (0..3).map(|i| (to[i] - f(cam + 0x13c + 4 * i as u32)).powi(2)).sum::<f32>().sqrt();
    (f(pose + 0x24) - to[0]).hypot(f(pose + 0x28) - to[1]) < 1.2 * far
}
