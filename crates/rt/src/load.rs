//! Loading a saved game. After every block read from the file (some 1250 of them) the exe draws a full picture and waits for the display:
//! 0x474950, put into the file stream at 0x474da8. That was 10 of 14 seconds at 120 pictures a second, and would be 20 at 60.
//! Here such a picture comes at most 30 times a second.
use crate::loader; use std::time::Instant; use x86::{Cpu, GuestFn};
const PICTURE: u32 = 0x474950;
static mut OLD: Option<GuestFn> = None; static mut LAST: Option<Instant> = None;
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) { if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == PICTURE) { OLD = Some(f.1); loader::set_fn(PICTURE, picture) } }
unsafe extern "C" fn picture(c: &mut Cpu) { if LAST.is_some_and(|t| t.elapsed().as_millis() < 33) { return c.ret(0) } OLD.unwrap()(c); LAST = Some(Instant::now()) }
/// Has a game been read from a file within the last ten seconds?
pub unsafe fn recent() -> bool { LAST.is_some_and(|t| t.elapsed().as_secs() < 10) }
