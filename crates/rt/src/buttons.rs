//! The buttons of units, buildings and technologies.
//!
//! The game has them as 64 x 64 dots, up to 128 in one picture ("atlas"). On a sharp screen a button in the row of orders covers 128 x 128 real dots, so they looked coarse.
//! `tools/larger.py` makes a file with the same buttons at 192 x 192 (gen/buttons.bin). A texture with at least one of them, recognized by their contents, is unpacked here at three
//! times its size: the known ones come from the file, the others (a mod's own, or those that were not made larger) are enlarged smoothly. Smaller sizes are there too, for the small
//! buttons of the technology tree. Without the file, or with `CIV4_BUTTONS=0`: as in the original.
use crate::{d3d9::Tex, log, mem}; use metal::*; use std::{collections::HashMap, os::fd::AsRawFd, path::Path, sync::atomic::{AtomicUsize, Ordering::Relaxed}};
const UP: usize = 3; const N: usize = 64 * UP; const LEVELS: usize = 4; const DXT3: u32 = u32::from_le_bytes(*b"DXT3"); const DXT5: u32 = u32::from_le_bytes(*b"DXT5");
struct File { pics: &'static [u8], sums: HashMap<u64, u32> }
static mut FILE: Option<File> = None; static mut DONE: Vec<(u64, Texture)> = Vec::new();
/// Before the game starts. The pictures stay in the file until they are needed.
pub unsafe fn prepare(gen: &Path) { if std::env::var("CIV4_BUTTONS").is_ok_and(|v| v == "0") { return } let Ok(f) = std::fs::File::open(gen.join("buttons.bin")) else { return }; let len = f.metadata().map_or(0, |m| m.len() as usize); if len < 24 { return }
    let p = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0); if p == libc::MAP_FAILED { return } let b: &'static [u8] = std::slice::from_raw_parts(p as *const u8, len); let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize;
    let (n, k) = (u(8), u(12)); let at = (24 + k * 16).next_multiple_of(16384); if &b[..8] != b"CIV4BTN1" || u(16) != N || len != at + n * N * N * 4 { eprintln!("buttons.bin: another version, not used"); return }
    FILE = Some(File { pics: &b[at..], sums: (0..k).map(|i| 24 + i * 16).map(|i| (u64::from_le_bytes(b[i..i + 8].try_into().unwrap()), u(i + 8) as u32)).filter(|x| (x.1 as usize) < n).collect() }) }
pub fn add(h: u64, b: &[u8]) -> u64 { b.chunks_exact(8).fold(h, |h, x| (h ^ u64::from_le_bytes(x.try_into().unwrap())).wrapping_mul(0x100_0000_01b3).rotate_left(23)) } pub const START: u64 = 0xcbf2_9ce4_8422_2325;

pub type Px = [u8; 4];
/// 64 x 64 dots from DXT3 or DXT5 blocks; `row`: bytes from one row of blocks to the next.
fn unpack(b: &[u8], row: usize, five: bool, out: &mut [Px]) { for y in 0..16 { for x in 0..16 { let q = &b[y * row + x * 16..][..16]; let v = u64::from_le_bytes(q[..8].try_into().unwrap()); let c = [u16::from_le_bytes([q[8], q[9]]), u16::from_le_bytes([q[10], q[11]])]; let bits = u32::from_le_bytes(q[12..].try_into().unwrap());
    let e = c.map(|c| { let (r, g, l) = ((c >> 11) as u32, (c >> 5) as u32 & 63, c as u32 & 31); [r << 3 | r >> 2, g << 2 | g >> 4, l << 3 | l >> 2] }); let mix = |a: u32| std::array::from_fn::<u8, 3, _>(|i| ((e[0][i] * (3 - a) + e[1][i] * a + 1) / 3) as u8); let pal = [mix(0), mix(3), mix(1), mix(2)];
    let (a0, a1) = (q[0] as u32, q[1] as u32); let al = |i: usize| if !five { (v >> (4 * i) & 15) as u8 * 17 } else { match (v >> (16 + 3 * i) & 7) as u32 { 0 => a0 as u8, 1 => a1 as u8, k if a0 > a1 => (((8 - k) * a0 + (k - 1) * a1 + 3) / 7) as u8, 6 => 0, 7 => 255, k => (((6 - k) * a0 + (k - 1) * a1 + 2) / 5) as u8 } };
    for i in 0..16 { let c = pal[(bits >> (2 * i) & 3) as usize]; out[(y * 4 + i / 4) * 64 + x * 4 + i % 4] = [c[0], c[1], c[2], al(i)] } } } }
/// Three times as large, smooth. Clear dots don't count for the color.
fn enlarge(s: &[Px], out: &mut [Px]) { let w = |f: f32| { let g = |x: f32| { let x = x.abs(); if x < 1. { (1.5 * x - 2.5) * x * x + 1. } else { ((-0.5 * x + 2.5) * x - 4.) * x + 2. } }; [g(1. + f), g(f), g(1. - f), g(2. - f)] };
    let step: [(isize, [f32; 4]); UP] = std::array::from_fn(|i| { let x = (i as f32 + 0.5) / UP as f32 - 0.5; (x.floor() as isize, w(x - x.floor())) }); let near = |i: usize, j: usize| (i / UP) as isize + step[i % UP].0 + j as isize - 1; let hold = |i: isize| i.clamp(0, 63) as usize;
    let mut m = vec![[0f32; 4]; 64 * N]; for y in 0..64 { for x in 0..N { let mut r = [0f32; 4]; for j in 0..4 { let p = s[y * 64 + hold(near(x, j))]; let k = step[x % UP].1[j]; let a = p[3] as f32; for i in 0..3 { r[i] += k * p[i] as f32 * a } r[3] += k * a } m[y * N + x] = r } }
    for y in 0..N { for x in 0..N { let mut r = [0f32; 4]; for j in 0..4 { let p = &m[hold(near(y, j)) * N + x]; let k = step[y % UP].1[j]; for i in 0..4 { r[i] += k * p[i] } } let o = s[y / UP * 64 + x / UP]; out[y * N + x] = if r[3] < 1. { [o[0], o[1], o[2], 0] } else { [(r[0] / r[3] + 0.5) as u8, (r[1] / r[3] + 0.5) as u8, (r[2] / r[3] + 0.5) as u8, (r[3] + 0.5) as u8] } } } }
/// Half as large.
pub fn half(o: &[Px], n: usize) -> Vec<Px> { let h = n / 2; let mut v = Vec::with_capacity(h * h); for y in 0..h { for x in 0..h { let q = [0, 1, n, n + 1].map(|d| o[y * 2 * n + x * 2 + d]); let a: u32 = q.iter().map(|p| p[3] as u32).sum();
    let c = |i: usize| if a == 0 { q.iter().map(|p| p[i] as u32).sum::<u32>() / 4 } else { (q.iter().map(|p| p[i] as u32 * p[3] as u32).sum::<u32>() + a / 2) / a } as u8; v.push([c(0), c(1), c(2), ((a + 2) / 4) as u8]) } } v }

#[derive(Clone, Copy)] struct Out(*mut Px); unsafe impl Send for Out {} unsafe impl Sync for Out {} impl Out { unsafe fn row(self, at: usize, r: &[Px]) { std::ptr::copy_nonoverlapping(r.as_ptr(), self.0.add(at), r.len()) } }
/// The larger picture, if `t` holds buttons that were made larger.
pub unsafe fn find(dev: &Device, t: &Tex) -> Option<Texture> {
    let f = (*std::ptr::addr_of!(FILE)).as_ref()?; if t.kind != 0 || (t.fmt != DXT3 && t.fmt != DXT5) || t.w % 64 != 0 || t.h % 64 != 0 || t.w > 512 || t.h > 1024 || t.is_rt() || t.mem[0] == 0 { return None }
    let t0 = std::time::Instant::now(); let (nx, ny) = (t.w as usize / 64, t.h as usize / 64); let src = mem::bytes(t.mem[0], t.w * t.h); let row = nx * 256; let cell = |i: usize| &src[i / nx * 16 * row + i % nx * 256..];
    let sums: Vec<u64> = (0..nx * ny).map(|i| { let b = cell(i); (0..16).fold(START, |h, y| add(h, &b[y * row..][..256])) }).collect(); let have = sums.iter().filter(|s| f.sums.contains_key(s)).count(); if have == 0 { return None }
    let all = sums.iter().fold(START ^ t.w as u64, |h, s| add(h, &s.to_le_bytes())); let done = &mut *std::ptr::addr_of_mut!(DONE); if let Some(d) = done.iter().find(|d| d.0 == all) { return Some(d.1.clone()) }
    let mut v: Vec<Vec<Px>> = (0..LEVELS).map(|l| vec![[0; 4]; nx * ny * (N >> l) * (N >> l)]).collect(); let to: Vec<Out> = v.iter_mut().map(|v| Out(v.as_mut_ptr())).collect(); let next = AtomicUsize::new(0); let five = t.fmt == DXT5;
    std::thread::scope(|s| for _ in 0..8 { s.spawn(|| { let to = &to; let (mut small, mut large) = (vec![[0u8; 4]; 4096], vec![[0u8; 4]; N * N]); loop { let i = next.fetch_add(1, Relaxed); if i >= nx * ny { break }
        if let Some(&p) = f.sums.get(&sums[i]) { std::ptr::copy_nonoverlapping(f.pics[p as usize * N * N * 4..][..N * N * 4].as_ptr(), large.as_mut_ptr() as *mut u8, N * N * 4) } else { unpack(cell(i), row, five, &mut small); enlarge(&small, &mut large) }
        let mut cur = large.clone(); for (l, to) in to.iter().enumerate() { let n = N >> l; if l > 0 { cur = half(&cur, n * 2) } for y in 0..n { to.row((i / nx * n + y) * nx * n + i % nx * n, &cur[y * n..][..n]) } } } }); });
    let d = TextureDescriptor::new(); d.set_pixel_format(MTLPixelFormat::RGBA8Unorm); d.set_width((nx * N) as u64); d.set_height((ny * N) as u64); d.set_mipmap_level_count(LEVELS as u64); d.set_storage_mode(MTLStorageMode::Shared); d.set_usage(MTLTextureUsage::ShaderRead); let m = dev.new_texture(&d);
    for (l, b) in v.iter().enumerate() { let n = (N >> l) as u64; m.replace_region(MTLRegion::new_2d(0, 0, nx as u64 * n, ny as u64 * n), l as u64, b.as_ptr() as *const _, nx as u64 * n * 4) }
    log!("buttons", "{} x {}: {have} of {} buttons, {:.1} ms", t.w, t.h, nx * ny, t0.elapsed().as_secs_f64() * 1e3); done.push((all, m.clone())); Some(m)
}

#[cfg(test)] mod tests { use super::*;
    /// One color stays one color, half clear stays half clear, and halving keeps both.
    #[test] fn plain() { let mut b = vec![0u8; 4096]; for q in b.chunks_exact_mut(16) { q[..8].fill(0x88); q[8..10].copy_from_slice(&0xf800u16.to_le_bytes()); } let mut s = vec![[0; 4]; 4096]; unpack(&b, 256, false, &mut s); assert!(s.iter().all(|p| *p == [255, 0, 0, 136]));
        let mut l = vec![[0; 4]; N * N]; enlarge(&s, &mut l); assert!(l.iter().all(|p| *p == [255, 0, 0, 136])); assert!(half(&l, N).iter().all(|p| *p == [255, 0, 0, 136])) }
    #[test] fn five() { let mut b = vec![0u8; 4096]; for q in b.chunks_exact_mut(16) { q[0] = 200; q[1] = 60; q[2..8].copy_from_slice(&0b111_110_101_100_011_010_001_000u64.to_le_bytes()[..6]); } let mut s = vec![[0; 4]; 4096]; unpack(&b, 256, true, &mut s); assert_eq!(s[..4].iter().map(|p| p[3]).collect::<Vec<_>>(), [200, 60, 180, 160]); assert_eq!(s[64..68].iter().map(|p| p[3]).collect::<Vec<_>>(), [140, 120, 100, 80]) }
}
