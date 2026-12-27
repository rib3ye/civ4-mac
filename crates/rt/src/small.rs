//! The small buttons: advisors, the switches above the small map, the city screen's buttons, menu and Civilopedia, the reminders, what a technology brings, the World Builder's tools, the dots on the units.
//!
//! The game has them 16 to 64 dots wide, each in a texture of its own: some are cut out of larger files (the picture in the upper left corner of 32 x 32 or 64 x 64 dots), the others are files of their own. On a
//! sharp screen every dot covers four real ones. `tools/larger.py` makes a file with the same pictures at four times the size (gen/small.bin), one for every state of a button; here such a texture, recognized
//! by its contents, gets the larger one, with the smaller sizes below it. Without the file, or with `CIV4_SMALL=0`: as in the original.
use crate::{buttons::{add, half, Px, START}, d3d9::Tex, log, mem}; use metal::*; use std::{collections::HashMap, path::Path};
const UP: usize = 4; const LEVELS: usize = 3; const DXT1: u32 = u32::from_le_bytes(*b"DXT1"); const DXT3: u32 = u32::from_le_bytes(*b"DXT3"); const DXT5: u32 = u32::from_le_bytes(*b"DXT5");
struct File { all: Vec<u8>, /** the widths there are */ wide: Vec<u32>, /** sum: width and place of the picture */ sums: HashMap<u64, (usize, usize)> }
static mut FILE: Option<File> = None; static mut DONE: Vec<(u64, Texture)> = Vec::new();
/// Before the game starts.
pub unsafe fn prepare(gen: &Path) { if std::env::var("CIV4_SMALL").is_ok_and(|v| v == "0") { return } let Ok(b) = std::fs::read(gen.join("small.bin")) else { return }; let u = |i: usize| b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()));
    if b.get(..8) != Some(b"CIV4SML2") || u(12) as usize != UP { eprintln!("small.bin: another version, not used"); return } let mut f = File { all: vec![], wide: vec![], sums: HashMap::new() };
    for i in (0..u(8) as usize).map(|i| 16 + 16 * i) { let (w, at) = (u(i + 8), u(i + 12) as usize); if w == 0 || w > 64 || at + w as usize * w as usize * UP * UP * 4 > b.len() { eprintln!("small.bin: cut off, not used"); return } if !f.wide.contains(&w) { f.wide.push(w) } f.sums.insert(u(i) as u64 | (u(i + 4) as u64) << 32, (w as usize, at)); }
    f.all = b; FILE = Some(f) }
/// The sum of a picture's bytes, its width and its place in the file, if `t` holds a small button.
unsafe fn known(f: &File, t: &Tex) -> Option<(u64, usize, usize)> { if t.kind != 0 || t.w != t.h || !matches!(t.w, 16 | 32 | 64) || t.is_rt() || t.mem[0] == 0 { return None }
    match t.fmt { 21 if t.levels == 1 => { let b = mem::bytes(t.mem[0], t.w * t.h * 4); let row = t.w as usize * 4; f.wide.iter().filter(|w| **w <= t.w && **w * 2 > t.w).find_map(|&w| { let s = (0..w as usize).fold(START ^ w as u64, |h, y| add(h, &b[y * row..][..w as usize * 4])); f.sums.get(&s).map(|&(w, a)| (s, w, a)) }) }
        DXT1 | DXT3 | DXT5 => { let s = add(START, mem::bytes(t.mem[0], t.w * t.h / if t.fmt == DXT1 { 2 } else { 1 })); f.sums.get(&s).filter(|x| x.0 == t.w as usize).map(|&(w, a)| (s, w, a)) } _ => None } }
/// The larger picture, if `t` holds a small button, and how many texels wide the button is in `t`.
pub unsafe fn find(dev: &Device, t: &Tex) -> Option<(Texture, u32)> {
    let f = (*std::ptr::addr_of!(FILE)).as_ref()?; let (sum, w, at) = known(f, t)?; let done = &mut *std::ptr::addr_of_mut!(DONE); if let Some(d) = done.iter().find(|d| d.0 == sum) { return Some((d.1.clone(), w as u32)) }
    let (n, k) = (UP * t.w as usize, UP * w); let mut v: Vec<Px> = vec![[0; 4]; n * n]; for y in 0..k { for x in 0..k { v[y * n + x] = f.all[at + (y * k + x) * 4..][..4].try_into().unwrap() } }
    let d = TextureDescriptor::new(); d.set_pixel_format(MTLPixelFormat::RGBA8Unorm); d.set_width(n as u64); d.set_height(n as u64); d.set_mipmap_level_count(LEVELS as u64); d.set_storage_mode(MTLStorageMode::Shared); d.set_usage(MTLTextureUsage::ShaderRead); let m = dev.new_texture(&d);
    for l in 0..LEVELS { let n = n >> l; if l > 0 { v = half(&v, n * 2) } m.replace_region(MTLRegion::new_2d(0, 0, n as u64, n as u64), l as u64, v.as_ptr() as *const _, n as u64 * 4) } log!("buttons", "small button, {w} dots"); done.push((sum, m.clone())); Some((m, w as u32))
}
