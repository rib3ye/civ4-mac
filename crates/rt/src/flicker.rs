//! Test aid (topic `flicker`): does anything vanish or flash up for one to four pictures? Every picture is read back and cut into tiles of 8 x 8 dots. A tile that looks the same before and
//! after, but different in between, is reported, with the pictures (`CIV4_FLICKER=<folder>`: before, in between, after; at most 40 times).
use crate::log; use std::collections::VecDeque;
struct Pic { frame: u32, inner: u32, tiles: Vec<[u8; 3]>, all: Vec<u8> }
static mut LAST: VecDeque<Pic> = VecDeque::new(); static mut SAVED: u32 = 0;
const T: usize = 8; const LONGEST: usize = 4;
fn apart(a: [u8; 3], b: [u8; 3]) -> i32 { (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).max().unwrap() }
#[allow(static_mut_refs)]
/// Command `film N`: keeps the next N pictures (every one), as f<number>.png, with an x when drawn in the middle of a calculation.
pub static mut FILM: u32 = 0;
static mut MORE: u32 = 0; static mut KEPT: u32 = 0; static mut NEWEST: u32 = 0;
pub unsafe fn picture(frame: u32, inner: u32, mut all: Vec<u8>, w: usize, h: usize) {
    // does this test find anything at all? CIV4_FLASH=1: every 100th picture is black
    if frame % 100 == 50 && std::env::var("CIV4_FLASH").is_ok() { all.fill(0) }
    let (tw, th) = (w / T, h / T); let mut tiles = Vec::with_capacity(tw * th);
    for y in 0..th { for x in 0..tw { let mut s = [0u32; 3]; for j in (0..T).step_by(2) { let o = ((y * T + j) * w + x * T) * 4; for i in (0..T).step_by(2) { for k in 0..3 { s[k] += all[o + i * 4 + k] as u32 } } } let n = ((T / 2) * (T / 2)) as u32; tiles.push([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]) } }
    if LAST.front().is_some_and(|p| p.tiles.len() != tiles.len()) { LAST.clear() } LAST.push_back(Pic { frame, inner, tiles, all }); if LAST.len() > LONGEST + 2 { LAST.pop_front(); }
    if FILM > 0 { FILM -= 1; if let Ok(f) = std::env::var("CIV4_FLICKER") { let mut v = LAST.back().unwrap().all.clone(); for q in v.chunks_mut(4) { q.swap(0, 2); q[3] = 255 } crate::remote::png(&format!("{f}/f{frame:06}{}.png", if inner != 0 { "x" } else { "" }), w as u32, h as u32, &v) } }
    // CIV4_KEEP=6940b0: keeps every picture drawn from inside this function, five before and 24 after (at most 200), as k<number>.png, with an x when drawn in the middle of a calculation
    if let Some(at) = std::env::var("CIV4_KEEP").ok().and_then(|v| u32::from_str_radix(&v, 16).ok()) { if inner == at { MORE = 25 }
        if MORE > 0 { MORE -= 1; if let Ok(f) = std::env::var("CIV4_FLICKER") { for p in LAST.iter() { if KEPT < 200 && p.frame > NEWEST { KEPT += 1; NEWEST = p.frame; let mut v = p.all.clone(); for q in v.chunks_mut(4) { q.swap(0, 2); q[3] = 255 } crate::remote::png(&format!("{f}/k{:06}{}.png", p.frame, if p.inner != 0 { "x" } else { "" }), w as u32, h as u32, &v) } } } } }
    // two still pictures, then one or two that are like neither these nor the two still ones that follow (a flash while a window opens or closes)
    for k in 1..=2 { let n = LAST.len(); if n < k + 4 { break } let differ = |a: &Pic, b: &Pic, by: i32| (0..tw * th).filter(|&t| apart(a.tiles[t], b.tiles[t]) > by).count();
        let (a0, a1, c0, c1) = (&LAST[n - k - 4], &LAST[n - k - 3], &LAST[n - 2], &LAST[n - 1]); let few = tw * th / 16; if differ(a0, a1, 10) > few || differ(c0, c1, 10) > few { continue }
        let odd = (0..tw * th).filter(|&t| (0..k).all(|i| { let b = &LAST[n - 3 - i]; apart(b.tiles[t], a1.tiles[t]) > 24 && apart(b.tiles[t], c0.tiles[t]) > 24 })).count(); if odd * 12 < tw * th { continue }
        log!("flicker", "{k} pictures like neither before nor after, up to {} ({:x}): {} % of the tiles", LAST[n - 3].frame, LAST[n - 3].inner, odd * 100 / (tw * th)); save([a1, &LAST[n - 3], c0], w, h)
    }
    for k in 1..=LONGEST { let n = LAST.len(); if n < k + 2 { break }
        let (a, c) = (&LAST[n - k - 2], &LAST[n - 1]); let mid: Vec<&Pic> = (1..=k).map(|i| &LAST[n - 1 - i]).collect(); let mut hit = vec![];
        // the view itself is moving
        if (0..tw * th).filter(|&t| apart(a.tiles[t], c.tiles[t]) >= 10).count() > tw * th / 16 { continue }
        for t in 0..tw * th { if apart(a.tiles[t], c.tiles[t]) < 10 && mid.iter().all(|b| apart(b.tiles[t], a.tiles[t]) > 36) { hit.push((t % tw, t / tw)) } }
        // the largest group of tiles that touch each other
        let mut best = vec![]; while let Some(p) = hit.pop() { let mut g = vec![p]; let mut i = 0; while i < g.len() { let q = g[i]; i += 1; hit.retain(|r| if r.0.abs_diff(q.0) <= 1 && r.1.abs_diff(q.1) <= 1 { g.push(*r); false } else { true }) } if g.len() > best.len() { best = g } } let hit = best;
        if hit.len() < 4 { continue } let (x0, x1) = (hit.iter().map(|p| p.0).min().unwrap(), hit.iter().map(|p| p.0).max().unwrap()); let (y0, y1) = (hit.iter().map(|p| p.1).min().unwrap(), hit.iter().map(|p| p.1).max().unwrap());
        log!("flicker", "{} tiles for {k} pictures, {} to {} ({}), x {} to {}, y {} to {}", hit.len(), mid[k - 1].frame, mid[0].frame, std::iter::once(&a).chain(mid.iter().rev()).chain([&c]).map(|b| if b.inner != 0 { format!("{:x}", b.inner) } else { "-".into() }).collect::<Vec<_>>().join(" "), x0 * T, (x1 + 1) * T, y0 * T, (y1 + 1) * T);
        save([a, mid[0], c], w, h)
    }
}
unsafe fn save(v: [&Pic; 3], w: usize, h: usize) { if let Ok(f) = std::env::var("CIV4_FLICKER") { if SAVED < 40 { SAVED += 1; let _ = std::fs::create_dir_all(&f); for (name, p) in ["a", "b", "c"].iter().zip(v) { let mut v = p.all.clone(); for q in v.chunks_mut(4) { q.swap(0, 2); q[3] = 255 } crate::remote::png(&format!("{f}/{:02}{name}.png", SAVED), w as u32, h as u32, &v) } } } }
