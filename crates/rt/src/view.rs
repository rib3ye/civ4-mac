//! "Regenerate Map": the view goes to the new start.
//!
//! The exe keeps the view near the explored part of the map: 0x48a3f0 corrects every point to look at, with the limits at +0x24 to +0x30 of the small map in the
//! corner. It finds these limits anew only when it draws the interface the next time. CvGame::regenerateMap looks at the new start before that, so in the
//! original the view stops at the edge of what was explored on the old map, often in the dark, as if the map were gone (players reported it in 2007).
//! Here the limits are found anew right before that look. `CIV4_VIEW=0`: as in the original.
use crate::loader; use std::time::Instant; use x86::*;
/// CvDLLEngineIFace::RebuildAllPlots(): the whole map is another one. Only called through the table of functions, by CvGame::regenerateMap and CvMap::setAllPlotTypes.
const REBUILT: u32 = 0x4d7720;
/// CvDLLInterfaceIFace::lookAt(NiPoint3 there, CameraLookAtTypes, NiPoint3 direction), only called through the table of functions.
const LOOK: u32 = 0x4d9090;
/// void limits(screen, bool the whole map, bool): finds the explored part and sets the limits. The screen: [[interface + 0x204]], its small map: [screen + 0x308].
const LIMITS: u32 = 0x55ccf0;
/// Where the exe keeps the addresses of CvGlobals::getInstance() and CvGlobals::getInterface().
const GLOBALS: u32 = 0xbc195c; const INTERFACE: u32 = 0xbc196c;
static mut OLD: [Option<GuestFn>; 2] = [None; 2]; static mut LAST: Option<Instant> = None; static mut STALE: bool = false;
/// Was the whole map replaced within the last seconds?
pub unsafe fn recent() -> bool { LAST.is_some_and(|t| t.elapsed().as_secs() < 3) }
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    if std::env::var("CIV4_VIEW").is_ok_and(|v| v == "0") { return } let f = |a: u32| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == a).map(|x| x.1);
    let (Some(r), Some(l)) = (f(REBUILT), f(LOOK)) else { return }; OLD = [Some(r), Some(l)]; loader::set_fn(REBUILT, rebuilt); loader::set_fn(LOOK, look)
}
unsafe extern "C" fn rebuilt(c: &mut Cpu) { STALE = true; LAST = Some(Instant::now()); OLD[0].unwrap()(c) }
unsafe extern "C" fn look(c: &mut Cpu) {
    if STALE { STALE = false; let (r, ip) = (c.r, c.eip); c.invoke(rd32(GLOBALS), &[]); c.r[1] = c.r[0]; c.invoke(rd32(INTERFACE), &[]);
        let s = if c.r[0] == 0 { 0 } else { rd32(c.r[0] + 0x204) }; let s = if s == 0 { 0 } else { rd32(s) }; if s != 0 && rd32(s + 0x308) != 0 { c.invoke(LIMITS, &[s, 0, 1]); } (c.r, c.eip) = (r, ip) }
    OLD[1].unwrap()(c)
}
