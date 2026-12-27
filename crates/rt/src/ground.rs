//! Finer textures for the map: the ground (grass, plains, desert, tundra, snow, coast, hills and mountains) and what stands on it.
//!
//! The game has 128 x 128 dots for the ground of one plot (256 x 256 for hills and mountains), which on a sharp screen covers 250 to 300 real dots and more. A file can hold the same
//! textures at four times the size (gen/ground.bin), as blocks that the graphics chip reads as they are; a texture recognized by its contents gets the larger one. The smaller sizes in it are the original's:
//! seen from afar nothing changes. Every texture is there twice, with and without the lines of the grid; of the second one the file has only the blocks that differ. With them come the grey textures that the
//! game lays over each kind of ground, repeated without end (512 x 512 dots for 2 x 2 plots).
//! gen/skins.bin is a second file of the same kind: roads, fields, trees, resources, improvements, buildings, units.
//! Without the files, or with `CIV4_GROUND=0` (`CIV4_SKINS=0` for the second): as in the original. Topic `skin`: one line for every texture of this kind that is drawn for the first time.
use crate::{buttons::{add, START}, d3d9::Tex, log, mem}; use metal::*; use std::{collections::{HashMap, HashSet}, os::fd::AsRawFd, path::Path};
const DXT1: u32 = u32::from_le_bytes(*b"DXT1"); const DXT3: u32 = u32::from_le_bytes(*b"DXT3"); const DXT5: u32 = u32::from_le_bytes(*b"DXT5"); const NONE: u32 = !0;
struct One { sum: u64, w: u32, h: u32, /** how many times as large */ k: u32, sizes: u32, /** the texture it is made of, if only differences are here */ base: u32, at: usize, n: usize }
struct File { all: &'static [u8], list: Vec<One> } static mut FILES: Vec<File> = Vec::new(); /// Those made so far, for the next texture with the same contents: at most `HELD` blocks together, the oldest leave first (textures in use keep their picture).
static mut DONE: Vec<(u64, Texture, usize)> = Vec::new(); const HELD: usize = (1 << 30) / 16;
/// Where each texture is: the file, its place in the list; and all sizes there are.
static mut WHERE: Option<(HashMap<u64, (usize, usize)>, HashSet<(u32, u32)>)> = None;
fn blocks(o: &One) -> usize { (0..o.sizes).map(|l| (((o.w * o.k) >> l).max(1).div_ceil(4) * ((o.h * o.k) >> l).max(1).div_ceil(4)) as usize).sum() }
/// Before the game starts. The pictures stay in the file until they are needed.
pub unsafe fn prepare(gen: &Path) { for (name, off) in [("ground.bin", "CIV4_GROUND"), ("skins.bin", "CIV4_SKINS")] { if !std::env::var(off).is_ok_and(|v| v == "0") { open(&gen.join(name)) } }
    let mut at = HashMap::new(); let mut sizes = HashSet::new(); for (i, f) in (*std::ptr::addr_of!(FILES)).iter().enumerate() { for (j, o) in f.list.iter().enumerate() { at.insert(o.sum, (i, j)); sizes.insert((o.w, o.h)); } } WHERE = Some((at, sizes)) }
unsafe fn open(path: &Path) { let Ok(f) = std::fs::File::open(path) else { return }; let len = f.metadata().map_or(0, |m| m.len() as usize); if len < 16 { return }
    let p = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0); if p == libc::MAP_FAILED { return } let b: &'static [u8] = std::slice::from_raw_parts(p as *const u8, len); let u = |i: usize| b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap())); let u8 = |i: usize| u(i) as u64 | (u(i + 4) as u64) << 32;
    let list: Vec<One> = (0..u(8) as usize).map(|i| 16 + 48 * i).map(|i| One { sum: u8(i), w: u(i + 8), h: u(i + 12), k: u(i + 16), sizes: u(i + 20), base: u(i + 24), at: u8(i + 32) as usize, n: u8(i + 40) as usize }).collect();
    let fine = |o: &One| if o.base == NONE { o.n == blocks(o) && o.at + o.n * 16 <= len } else { list.get(o.base as usize).is_some_and(|x| x.base == NONE && (x.w, x.h, x.k, x.sizes) == (o.w, o.h, o.k, o.sizes)) && o.at + (o.n * 4).next_multiple_of(16) + o.n * 16 <= len };
    if &b[..8] != b"CIV4GND1" || !list.iter().all(fine) { eprintln!("{}: another version or cut off, not used", path.display()); return } (*std::ptr::addr_of_mut!(FILES)).push(File { all: b, list }) }
/// The finer picture, if `t` is one of these textures.
pub unsafe fn find(dev: &Device, t: &Tex) -> Option<Texture> {
    let (at, sizes) = (*std::ptr::addr_of!(WHERE)).as_ref()?; let name = crate::on!("skin"); if t.kind != 0 || !matches!(t.fmt, DXT1 | DXT3 | DXT5) || t.is_rt() || t.mem[0] == 0 || t.w < 4 || t.h < 4 || !name && !sizes.contains(&(t.w, t.h)) { return None }
    let sum = add(START, mem::bytes(t.mem[0], t.w.div_ceil(4) * t.h.div_ceil(4) * if t.fmt == DXT1 { 8 } else { 16 })); if name { (*std::ptr::addr_of_mut!(NAMES)).get_or_insert_default().insert(t as *const Tex as usize, sum); }
    let done = &mut *std::ptr::addr_of_mut!(DONE); if let Some(d) = done.iter().find(|d| d.0 == sum) { return Some(d.1.clone()) } let &(i, j) = at.get(&sum)?; let files = &*std::ptr::addr_of!(FILES); let f = &files[i]; let o = &f.list[j]; if (o.w, o.h) != (t.w, t.h) { return None } let t0 = std::time::Instant::now();
    let own; let mut from = if o.base == NONE { &f.all[o.at..][..o.n * 16] } else { let x = &f.list[o.base as usize]; let mut v = f.all[x.at..][..x.n * 16].to_vec(); let (which, new) = f.all[o.at..].split_at((o.n * 4).next_multiple_of(16));
        for (n, b) in which.chunks_exact(4).zip(new.chunks_exact(16)).take(o.n) { let n = u32::from_le_bytes(n.try_into().unwrap()) as usize * 16; if let Some(q) = v.get_mut(n..n + 16) { q.copy_from_slice(b) } } own = v; &own[..] };
    let d = TextureDescriptor::new(); d.set_pixel_format(MTLPixelFormat::BC7_RGBAUnorm); d.set_width((o.w * o.k) as u64); d.set_height((o.h * o.k) as u64); d.set_mipmap_level_count(o.sizes as u64); d.set_storage_mode(MTLStorageMode::Shared); d.set_usage(MTLTextureUsage::ShaderRead); let m = dev.new_texture(&d);
    for l in 0..o.sizes { let (w, h) = (((o.w * o.k) >> l).max(1), ((o.h * o.k) >> l).max(1)); let row = w.div_ceil(4) as usize * 16; let n = row * h.div_ceil(4) as usize; m.replace_region(MTLRegion::new_2d(0, 0, w as u64, h as u64), l as u64, from.as_ptr() as *const _, row as u64); from = &from[n..] }
    log!("buttons", "ground, {} x {}{}: {:.1} ms", t.w, t.h, if o.base == NONE { "" } else { " with lines" }, t0.elapsed().as_secs_f64() * 1e3); done.push((sum, m.clone(), blocks(o))); while done.iter().map(|d| d.2).sum::<usize>() > HELD { done.remove(0); } Some(m)
}

/// Topic `skin`: the sum of each texture there is, and what was printed.
static mut NAMES: Option<HashMap<usize, u64>> = None; static mut SEEN: Option<HashSet<(u64, u64)>> = None;
/// For topic `skin`: how the texture `t` of stage `i` is used: blending (source, target), the test of the transparency (kind, value), what the stages do with it. One line for every way.
pub unsafe fn used(t: &Tex, i: usize, rs: &[u32; 256], tss: &[[u32; 33]; 8], shader: Option<u32>) {
    let Some(&sum) = (*std::ptr::addr_of_mut!(NAMES)).get_or_insert_default().get(&(t as *const Tex as usize)) else { return }; let blend = if rs[27] != 0 { format!("blend {} {}", rs[19], rs[20]) } else { "solid".into() }; let test = if rs[15] != 0 { format!("test {} {}", rs[25], rs[24]) } else { "-".into() };
    let how = match shader { Some(n) => format!("shader {n}"), None => tss.iter().take_while(|s| s[1] != 1).map(|s| format!("{}({},{}) {}({},{})", s[1], s[2], s[3], s[4], s[5], s[6])).collect::<Vec<_>>().join(" | ") };
    let line = format!("{sum:016x} stage {i} {} x {} {} {} : {blend} {test} : {how}", t.w, t.h, String::from_utf8_lossy(&t.fmt.to_le_bytes()), t.levels); let h = line.bytes().fold(START, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)); if (*std::ptr::addr_of_mut!(SEEN)).get_or_insert_default().insert((sum, h)) { log!("skin", "{line}") }
}
