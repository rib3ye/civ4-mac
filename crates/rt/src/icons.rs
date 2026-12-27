//! The icons that lie on the map: bread, hammers, coins.
//!
//! The game has them in one picture (Art/Interface/Symbols/Vertical_Symbols.dds, 64 x 1024 dots), a coin is 25 dots wide. Zoomed in all the way it covers about 170 dots of a sharp screen
//! and looks blurry. `tools/icons.py` makes them 8 times as large from the user's own copy (gen/icons.png), and here the texture gets those. Recognized by its contents, so a mod's own icons stay as they are.
//! `CIV4_ICONS=0`: as in the original.
use crate::{d3d9::Tex, log, mem}; use metal::*; use std::sync::OnceLock;
static FILE: &[u8] = include_bytes!("../../../gen/icons.png");
/// The sum of the picture they are drawn after.
const SUM: u64 = 0xc4a3a47b7c1d2e2e; const LEVELS: usize = 5;
static mut DONE: Option<Texture> = None;
fn sum(b: &[u8]) -> u64 { b.chunks_exact(8).fold(0xcbf2_9ce4_8422_2325, |h, x| (h ^ u64::from_le_bytes(x.try_into().unwrap())).wrapping_mul(0x100_0000_01b3).rotate_left(23)) }
/// The picture and its smaller sizes; clear dots don't count for the color.
fn sizes() -> Option<(usize, usize, Vec<Vec<u8>>)> {
    let mut r = png::Decoder::new(FILE).read_info().ok()?; let mut b = vec![0; r.output_buffer_size()]; let i = r.next_frame(&mut b).ok()?; if i.color_type != png::ColorType::Rgba || i.bit_depth != png::BitDepth::Eight { return None }
    let (w, h) = (i.width as usize, i.height as usize); let mut v = vec![b];
    for l in 1..LEVELS { let (ow, nw, nh) = (w >> (l - 1), w >> l, h >> l); let o = &v[l - 1]; let mut n = vec![0u8; nw * nh * 4];
        for y in 0..nh { for x in 0..nw { let mut s = [0u32; 4]; for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let p = &o[((y * 2 + dy) * ow + x * 2 + dx) * 4..][..4]; let a = p[3] as u32; for k in 0..3 { s[k] += p[k] as u32 * a } s[3] += a }
            let q = &mut n[(y * nw + x) * 4..][..4]; if s[3] > 0 { for k in 0..3 { q[k] = ((s[k] + s[3] / 2) / s[3]) as u8 } } q[3] = ((s[3] + 2) / 4) as u8 } } v.push(n) }
    Some((w, h, v))
}
type Sizes = Option<(usize, usize, Vec<Vec<u8>>)>; static READY: std::sync::Mutex<Option<std::thread::JoinHandle<Sizes>>> = std::sync::Mutex::new(None);
/// Unpack the picture beside the start of the game: it takes 0.05 to 0.1 s, which would be a stop when the icons are switched on.
pub fn prepare() { *READY.lock().unwrap() = std::thread::Builder::new().name("icons".into()).spawn(sizes).ok() }
/// The larger picture, if `t` holds the original icons.
pub unsafe fn find(dev: &Device, t: &Tex) -> Option<Texture> {
    if t.w != 64 || t.h != 1024 || t.kind != 0 || t.fmt != u32::from_le_bytes(*b"DXT3") || t.is_rt() || t.mem[0] == 0 { return None }
    static ON: OnceLock<bool> = OnceLock::new(); if !*ON.get_or_init(|| !std::env::var("CIV4_ICONS").is_ok_and(|v| v == "0")) { return None }
    let s = sum(mem::bytes(t.mem[0], 65536)); if s != SUM { log!("icons", "other icons, sum {s:x}"); return None }
    if let Some(m) = &*std::ptr::addr_of!(DONE) { return Some(m.clone()) }
    let t0 = std::time::Instant::now(); let (w, h, v) = match READY.lock().unwrap().take() { Some(j) => j.join().ok()??, _ => sizes()? }; let d = TextureDescriptor::new(); d.set_pixel_format(MTLPixelFormat::RGBA8Unorm); d.set_width(w as u64); d.set_height(h as u64); d.set_mipmap_level_count(LEVELS as u64); d.set_storage_mode(MTLStorageMode::Shared); d.set_usage(MTLTextureUsage::ShaderRead); let m = dev.new_texture(&d);
    for (l, b) in v.iter().enumerate() { m.replace_region(MTLRegion::new_2d(0, 0, (w >> l) as u64, (h >> l) as u64), l as u64, b.as_ptr() as *const _, ((w >> l) * 4) as u64) }
    log!("icons", "large icons in place, {:.0} ms", t0.elapsed().as_secs_f64() * 1e3); DONE = Some(m.clone()); Some(m)
}
