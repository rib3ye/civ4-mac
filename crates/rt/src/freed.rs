//! Test aids for mistakes with memory. None of them is on in normal use.
//!
//! CIV4_FREED=<MB>: freed blocks are filled with a pattern and kept back for a while instead of being used again, so that a program which goes on
//! using one crashes at once, and the report can say who had freed it. Blocks that were written to meanwhile are reported when they are let go.
//! CIV4_FRESH=1: new blocks are filled with a small number that is no valid address, so that using a pointer nobody has written yet crashes too;
//! CIV4_FRESH=2: with 0xCD bytes.
//! CIV4_HISTORY=1: changes nothing, only notes who asked for a block and who gave it back, for the report after a crash.
use crate::mem; use std::{collections::{BTreeMap, VecDeque}, sync::OnceLock}; use x86::*;
const WORDS: usize = 160;
struct Event { n: u32, at: u32, stack: [u32; WORDS] }
static mut GONE: BTreeMap<u32, Event> = BTreeMap::new(); static mut MADE: BTreeMap<u32, Event> = BTreeMap::new(); static mut ORDER: VecDeque<(u32, u32)> = VecDeque::new(); static mut HELD: u64 = 0; static mut WRITTEN: u32 = 0;
fn num(k: &str) -> u64 { std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(0) }
fn limit() -> u64 { static L: OnceLock<u64> = OnceLock::new(); *L.get_or_init(|| num("CIV4_FREED") << 20) }
fn pattern() -> u64 { static L: OnceLock<u64> = OnceLock::new(); *L.get_or_init(|| num("CIV4_FRESH")) }
fn history() -> bool { static L: OnceLock<bool> = OnceLock::new(); *L.get_or_init(|| num("CIV4_HISTORY") != 0) }
pub fn on() -> bool { static L: OnceLock<bool> = OnceLock::new(); *L.get_or_init(|| limit() != 0 || pattern() != 0 || history()) }
unsafe fn event(c: &Cpu, n: u32) -> Event { let mut stack = [0; WORDS]; for (i, w) in stack.iter_mut().enumerate() { *w = rd32(c.r[4] + 4 * i as u32) } Event { n, at: crate::kernel::ms(), stack } }
/// HeapAlloc has handed out a block.
pub unsafe fn made(c: &Cpu, p: u32, n: u32, zeroed: bool) {
    if p == 0 { return } if !zeroed { match pattern() { 0 => {} 1 => for i in 0..n / 4 { wr32(p + 4 * i, 0xCD0) }, _ => mem::fill(p, 0xCD, n) } } if history() { MADE.insert(p, event(c, n)); }
}
/// Instead of `mem::free` in HeapFree.
pub unsafe fn free(c: &Cpu, p: u32) -> bool {
    if p == 0 || !mem::mem().valid(p) { if p != 0 && history() { eprintln!("[freed] {p:x} is no block"); show(p); now(c) } return mem::mem().free(p) } if limit() == 0 { if history() { MADE.remove(&p); GONE.insert(p, event(c, mem::mem().size(p))); } return mem::mem().free(p) }
    if GONE.contains_key(&p) { eprintln!("[freed] {p:x} is freed twice"); show(p); now(c); return true }
    let n = mem::mem().size(p); let e = event(c, n); mem::fill(p, 0xDD, n); GONE.insert(p, e); ORDER.push_back((p, n)); HELD += n as u64;
    while HELD > limit() || ORDER.len() > 1_500_000 {
        let Some((q, m)) = ORDER.pop_front() else { break };
        if let Some(i) = mem::bytes(q, m).iter().position(|&b| b != 0xDD) { if WRITTEN < 40 { WRITTEN += 1; eprintln!("[freed] written at +{i:#x} after it was freed ({:02x?}):", &mem::bytes(q, m)[i..m.min(i as u32 + 16) as usize]); show(q) } }
        GONE.remove(&q); HELD -= m as u64; mem::mem().free(q);
    } true
}
unsafe fn now(c: &Cpu) { eprintln!("  and now:"); for (_, s) in crate::crash::guest_stack(c.r[4], 24) { eprintln!("    {s}") } }
/// What is known about the block that this address is in?
pub unsafe fn show(a: u32) {
    let l = crate::loader::ld();
    for (m, what) in [(&*std::ptr::addr_of!(MADE), "made"), (&*std::ptr::addr_of!(GONE), "freed")] {
        let Some((p, x)) = m.range(..=a).next_back() else { continue }; if a >= p + x.n.max(1) { continue }
        eprintln!("  {a:x} is in {p:x}, {} bytes, {what} at {} (now {}):", x.n, x.at, crate::kernel::ms());
        for &r in &x.stack { if let Some(m) = l.at(r) { if r > m.base + 0x1006 { let b = mem::bytes(r - 6, 6); if b[1] == 0xE8 || b[0] == 0xFF && b[1] & 0x38 == 0x10 || b[3] == 0xFF && b[4] & 0x38 == 0x10 || b[4] == 0xFF && b[5] & 0x38 == 0x10 { eprintln!("    {}:{r:x}", m.name) } } } }
    }
}
