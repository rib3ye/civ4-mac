//! Guest strings. The ANSI code page is Windows-1252.
use x86::*; use crate::mem;
const HI: [u16; 32] = [0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039, 0x152, 0x8d, 0x17d, 0x8f, 0x90, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014, 0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178];
pub fn from1252(b: u8) -> u16 { if (0x80..0xa0).contains(&b) { HI[b as usize - 0x80] } else { b as u16 } }
pub fn to1252(w: u16) -> u8 { if w < 0x80 || (0xa0..0x100).contains(&w) { w as u8 } else { HI.iter().position(|&x| x == w).map(|i| i as u8 + 0x80).unwrap_or(b'?') } }
pub fn strlen(a: u32) -> u32 { let mut n = 0; unsafe { while rd8(a + n) != 0 { n += 1 } } n }
pub fn wlen(a: u32) -> u32 { let mut n = 0; unsafe { while rd16(a + 2 * n) != 0 { n += 1 } } n }
pub fn decode(b: &[u8]) -> String { b.iter().map(|&x| char::from_u32(from1252(x) as u32).unwrap_or('?')).collect() }
pub fn encode(s: &str) -> Vec<u8> { s.encode_utf16().map(to1252).collect() }
pub fn a(p: u32) -> String { if p == 0 { return String::new() } decode(mem::bytes(p, strlen(p))) }
pub fn wn(p: u32, n: u32) -> String { String::from_utf16_lossy(&(0..n).map(|i| unsafe { rd16(p + 2 * i) as u16 }).collect::<Vec<_>>()) }
pub fn w(p: u32) -> String { if p == 0 { return String::new() } wn(p, wlen(p)) }
/// Store with a terminator, cut to `cap` characters. Returns characters stored without the terminator.
pub fn puta(d: u32, s: &str, cap: u32) -> u32 { let b = encode(s); if cap == 0 || d == 0 { return 0 } let n = b.len().min(cap as usize - 1); mem::put(d, &b[..n]); unsafe { wr8(d + n as u32, 0) } n as u32 }
pub fn putw(d: u32, s: &str, cap: u32) -> u32 { let b: Vec<u16> = s.encode_utf16().collect(); if cap == 0 || d == 0 { return 0 } let n = b.len().min(cap as usize - 1); for (i, &c) in b[..n].iter().enumerate() { unsafe { wr16(d + 2 * i as u32, c as u32) } } unsafe { wr16(d + 2 * n as u32, 0) } n as u32 }
pub fn newa(s: &str) -> u32 { let d = mem::alloc(s.len() as u32 + 1); puta(d, s, u32::MAX); d }
pub fn neww(s: &str) -> u32 { let d = mem::alloc(2 * s.len() as u32 + 2); putw(d, s, u32::MAX); d }
