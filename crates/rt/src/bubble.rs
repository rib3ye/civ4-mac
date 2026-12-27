//! The round pictures with a red pointer over the resources of the map (CvPlotIndicator) don't swing from side to side.
//!
//! A picture leans to one side while its pointer's tip is left of the middle of the screen, and to the other side right of it (0x498091 in the exe). Whatever the view was centered on stands
//! exactly in the middle: while zooming, the rounding of the last digit decides in every picture anew, and it swings by up to a quarter turn (55 changes in 112 pictures, tip at 900.0 all the time).
//! Here it keeps its side until the tip is clearly past the middle. `CIV4_BUBBLE=0`: as in the original.
use crate::{loader, log}; use x86::*;
/// place(picture, angle to lean to, size); ebx: the pointer's tip on the screen (x, y). Turns the picture by a quarter of the way.
const PLACE: u32 = 0x498470;
/// The angles for the left half by kind of picture; right of the middle a quarter turn further. The game itself, with the size of the screen at +0x118.
const LEAN: u32 = 0xc87484; const GAME: u32 = 0xc8733c;
/// How far past the middle, as a part of half the width.
const PAST: f32 = 0.06;
static mut OLD: Option<GuestFn> = None; static mut KEEP: bool = true;
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    KEEP = !std::env::var("CIV4_BUBBLE").is_ok_and(|v| v == "0"); if !KEEP && !crate::on!("bubble") { return }
    let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == PLACE).map(|x| x.1) else { return }; OLD = Some(f); loader::set_fn(PLACE, place)
}
fn f(a: u32) -> f32 { unsafe { f32::from_bits(rd32(a)) } }
/// The side to lean to: `to` as the game wants it, `left` the angle for the left half, `now` how it leans.
fn side(to: f32, left: f32, now: f32, x: f32, middle: f32) -> f32 {
    if (x - middle).abs() >= middle * PAST { return to } let q = std::f32::consts::FRAC_PI_2; let right = if left < std::f32::consts::PI { left + q } else { left - q };
    let other = if (to - left).abs() < 0.01 { right } else if (to - right).abs() < 0.01 { left } else { return to }; if (now - other).abs() < (now - to).abs() { other } else { to }
}
unsafe extern "C" fn place(c: &mut Cpu) {
    let (i, to, xy) = (c.arg(0), f32::from_bits(c.arg(1)), c.r[3]); let b = |o: u32| rd32(i + (o & !3)) >> (8 * (o & 3)) & 255; let before = f(i + 0x198);
    // On the screen (+0x18c), placed before (+0x18e), not one that always shows (+0x200) or keeps its angle (+0x215).
    if KEEP && b(0x18c) != 0 && b(0x18e) == 0 && b(0x215) == 0 && rd32(i + 0x200) != 0 && b(0x180) < 4 { let t = side(to, f(LEAN + 4 * b(0x180)), before, f(xy), rd32(rd32(GAME) + 0x118) as f32 / 2.0); if t != to { wr32(c.r[4] + 8, t.to_bits()) } }
    OLD.unwrap()(c); log!("bubble", "{i:x} tip {:.2} {:.2} to {to:.3} from {before:.3} now {:.3}", f(xy), f(xy + 4), f(i + 0x198))
}
#[cfg(test)] mod tests {
    #[test] fn keeps_its_side() {
        let s = |to, now, x| super::side(to, 0.78, now, x, 900.0); let (l, r) = (0.78f32, 0.78 + std::f32::consts::FRAC_PI_2);
        assert_eq!(s(l, l, 899.9), l); assert_eq!(s(r, l, 900.0), l); assert_eq!(s(r, l, 950.0), l); assert_eq!(s(r, l, 960.0), r); assert_eq!(s(l, r, 899.9), r); assert_eq!(s(l, r, 840.0), l); assert_eq!(s(r, 1.7, 901.0), r); assert_eq!(s(1.0, l, 900.0), 1.0);
        let t = |to, now| super::side(to, 3.92, now, 900.0, 900.0); assert!((t(3.92, 3.92 - std::f32::consts::FRAC_PI_2) - 2.3492).abs() < 0.001);
    }
}
