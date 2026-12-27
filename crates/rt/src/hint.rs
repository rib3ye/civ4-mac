//! The help text of a button.
//!
//! Whenever the game puts a picture with a function on the screen, it writes the whole help text for it, only to see whether there is one, and throws it away; the text is written again
//! when the mouse rests on the picture. In the city screen that means every building and unit, a quarter of the time the screen takes late in the game. The text about a building or a
//! unit always begins with its name, so it is never empty: here the answer is given without writing it. `CIV4_HELP=0`: as in the original. `CIV4_HELP=2`: writes it all the same and compares.
use crate::{loader, log, slice::LIBS}; use x86::*;
/// void text(std::wstring& out), this = what the button does. ASKS: the return addresses of the two places that only look whether the text is empty.
const TEXT: u32 = 0x4d06a0; const ASKS: [u32; 2] = [0x5610f8, 0x562a11];
static mut OLD: Option<GuestFn> = None; static mut HELP: Vec<(u32, GuestFn)> = Vec::new(); static mut ASKED: bool = false; static mut THERE: bool = false; static mut CHECK: bool = false; static mut N: u32 = 0;
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    let way = std::env::var("CIV4_HELP").unwrap_or_default(); if way == "0" { return } CHECK = way == "2";
    let f = |a: u32| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == a).map(|x| x.1); let Some(t) = f(TEXT) else { return }; OLD = Some(t); loader::set_fn(TEXT, text);
    for l in &LIBS { if let (Some(a), Some(b)) = (f(l.help1), f(l.help2)) { (*std::ptr::addr_of_mut!(HELP)).extend([(l.help1, a), (l.help2, b)]); loader::set_fn(l.help1, help); loader::set_fn(l.help2, help) } }
}
unsafe extern "C" fn text(c: &mut Cpu) {
    let (out, ret) = (c.arg(0), rd32(c.r[4])); if !ASKS.contains(&ret) { OLD.unwrap_unchecked()(c); return }
    let before = (ASKED, THERE); ASKED = true; THERE = false; OLD.unwrap_unchecked()(c); let there = THERE; (ASKED, THERE) = before; if !there || c.eip != ret { return }
    if CHECK { let n = rd32(out + 0x14); let b = hold(); N += 1; if n == 0 { eprintln!("[hint] WRONG: the text is empty") } else if N % 100 == 0 { log!("hint", "{N} texts, none empty") } busy(b); return }
    // a std::wstring of msvcp71 with room for 7 letters in itself: the text at +4, its length at +0x14, the room at +0x18
    if rd32(out + 0x14) == 0 && rd32(out + 0x18) < 8 { wr32(out + 4, b'x' as u32); wr32(out + 0x14, 1) }
}
/// void setUnitHelp / setBuildingHelp(CvWStringBuffer&, int which, bool pedia, bool strategy, bool chooser, CvCity*). With `pedia` the name is left out.
unsafe extern "C" fn help(c: &mut Cpu) {
    if ASKED && c.arg(1) != u32::MAX && c.arg(2) & 255 == 0 { THERE = true; if !CHECK { c.ret(0x18); return } }
    let at = c.eip; (*std::ptr::addr_of!(HELP)).iter().find(|x| x.0 == at).unwrap().1(c)
}
