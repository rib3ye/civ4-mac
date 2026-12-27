//! The still picture of the map behind the big windows.
//!
//! While a big window is open (lists, advisors, another leader, the Civilopedia) the exe does not draw the world. It draws it one last time into a target, saves that as
//! ScreenShots\FrozenScreen.tga (8 MB), reads the file back and shows it behind the window. That took 45 to 50 ms for every window that opened, and of the sharper picture
//! only one dot in four was left. Here the picture stays on the graphics card, with all its dots: the exe gets a file of 16 x 16 dots in colors that nothing else has,
//! and the texture it makes of them gets the real picture. `CIV4_STILL=0`: as in the original.
use crate::{d3d9::{self, Tex}, loader, log, text}; use metal::Texture; use x86::*;
/// int save(char* name, D3DFORMAT, int levels, D3DXIMAGE_FILEFORMAT), eax = the NiRenderedTexture: writes it to a file. 0: done.
const SAVE: u32 = 0x6ad9d0;
/// Where the still picture is saved: the address after that call.
const HERE: u32 = 0x45c2ec;
/// The width and the height of a texture made of a file, and the two places where the exe asks for those of the still picture: it moves the picture by half a dot.
const WIDTH: u32 = 0x90ff20; const HEIGHT: u32 = 0x90ff40; const ASKS: [u32; 2] = [0x45c783, 0x45c7aa];
const SIZE: u32 = 16;
static mut OLD: [Option<GuestFn>; 3] = [None; 3]; static mut PICTURE: Option<Texture> = None; static mut REAL: [u32; 2] = [0; 2]; static mut USED: bool = true; static mut OFF: bool = false;
fn dot(i: u32) -> u32 { 0xff00_0000 | i.wrapping_mul(0x9e37_79b9) >> 8 }
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    if std::env::var("CIV4_STILL").is_ok_and(|v| v == "0") { return } let f = |a: u32| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == a).map(|x| x.1);
    let (Some(s), Some(w), Some(h)) = (f(SAVE), f(WIDTH), f(HEIGHT)) else { return }; OLD = [Some(s), Some(w), Some(h)]; loader::set_fn(SAVE, save); loader::set_fn(WIDTH, width); loader::set_fn(HEIGHT, height)
}
unsafe extern "C" fn width(c: &mut Cpu) { let mine = rd32(c.r[4]) == ASKS[0]; OLD[1].unwrap()(c); if mine && c.r[0] == SIZE { c.r[0] = REAL[0] } }
unsafe extern "C" fn height(c: &mut Cpu) { let mine = rd32(c.r[4]) == ASKS[1]; OLD[2].unwrap()(c); if mine && c.r[0] == SIZE { c.r[0] = REAL[1] } }
unsafe extern "C" fn save(c: &mut Cpu) {
    if rd32(c.r[4]) != HERE || OFF { return OLD[0].unwrap()(c) } if !USED { OFF = true; crate::diary::note("still picture of the map not recognized: from now on the original's way"); return OLD[0].unwrap()(c) }
    let (r, ip) = (c.r, c.eip); let d = rd32(r[0] + 0x24); let t = if d == 0 { 0 } else { c.r[1] = d; c.invoke(rd32(rd32(d) + 0x14), &[]) }; (c.r, c.eip) = (r, ip);
    let b = hold(); let done = t != 0 && little(&text::a(c.arg(0))); if done { let x = d3d9::h::<Tex>(t); REAL = [x.w, x.h]; PICTURE = Some(d3d9::picture(t)); USED = false; log!("still", "picture {} kept", crate::gpu::g().st.frames) } busy(b);
    if !done { return OLD[0].unwrap()(c) } c.r[0] = 0; c.ret(16)
}
/// The file the exe gets.
fn little(name: &str) -> bool {
    let Some(p) = crate::files::host(name) else { return false }; let mut v = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, SIZE as u8, 0, SIZE as u8, 0, 32, 0x28]; v.extend((0..SIZE * SIZE).flat_map(|i| dot(i).to_le_bytes())); std::fs::write(p, v).is_ok()
}
/// The real picture, if this texture was made of that file.
pub unsafe fn find(t: &Tex) -> Option<Texture> {
    if t.w != SIZE || t.h != SIZE || !matches!(t.fmt, 21 | 22) || t.mem[0] == 0 || PICTURE.is_none() || (0..SIZE * SIZE).any(|i| (rd32(t.mem[0] + 4 * i) ^ dot(i)) << 8 != 0) { return None }
    USED = true; log!("still", "picture {} used", crate::gpu::g().st.frames); PICTURE.clone()
}
