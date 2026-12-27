//! The search for a way (A*, in the exe) is most of what the computer players' turns cost late in a game, and most of the search is one question:
//! may the group go on from this place? (`pathValid` in CvGameCoreUtils.cpp; for units that cannot fight it looks at every unit near the place.)
//! The exe asks it for each of the place's eight neighbours, but the neighbour counts in one case only: ships may not slip through between two pieces
//! of land that touch at a corner. So the answer is kept while the search looks at one place. Nothing in the game changes in that time; the
//! pictures that `slice` draws come before a place is looked at.
//!
//! The other question is what a step costs (`pathCost`). It is asked even where the neighbour already has a way that costs no more than the way to
//! this place alone. Costs are never below 1, so the answer cannot matter then, and is 0 here.
//!
//! CIV4_ROUTES=0 switches both off. Topic "route" works everything out anyway and compares.
use crate::{loader, on, slice::LIBS}; use std::sync::OnceLock; use x86::*;
struct Place { at: u32, spent: (u32, u32), group: u32, finder: u32, sea: bool, go: bool }
static mut KNOWN: Option<Place> = None; static mut LOOKING: bool = false;
struct Old { at: u32, f: GuestFn, domain: u32 }
static mut VALID: Vec<Old> = vec![]; static mut COST: Vec<Old> = vec![];
/// Topic "route": questions, answered from memory, wrong; the same for the costs.
static mut N: [u64; 6] = [0; 6];
unsafe fn count(k: usize) { N[k] += 1; if k == 0 && N[0] % 1_000_000 == 0 { let b = hold(); eprintln!("[route] {} questions, {} known, {} wrong; {} costs, {} needless, {} wrong", N[0], N[1], N[2], N[3], N[4], N[5]); busy(b) } }
pub fn wanted() -> bool { static W: OnceLock<bool> = OnceLock::new(); *W.get_or_init(|| std::env::var("CIV4_ROUTES").as_deref() != Ok("0")) }
pub unsafe fn install(all: &std::collections::HashMap<u32, GuestFn>) { if !wanted() { return }
    for l in &LIBS { if let (Some(&f), Some(&g)) = (all.get(&l.valid), all.get(&l.cost)) { VALID.push(Old { at: l.valid, f, domain: l.domain }); COST.push(Old { at: l.cost, f: g, domain: 0 }); loader::set_fn(l.valid, valid); loader::set_fn(l.cost, cost) } }
}
/// The exe looks at one place and its neighbours: `f` is its function for that.
#[inline(always)] pub unsafe fn place(c: &mut Cpu, f: GuestFn) { KNOWN = None; LOOKING = true; f(c); LOOKING = false }

/// int pathValid(FAStarNode* parent, FAStarNode* node, int data, const void* pointer, FAStar* finder)
unsafe extern "C" fn valid(c: &mut Cpu) {
    let at = c.eip; let o = VALID.iter().find(|o| o.at == at).unwrap_unchecked(); let (p, n, group, finder) = (c.arg(0), c.arg(1), c.arg(3), c.arg(4)); if p == 0 || !LOOKING { return (o.f)(c) }
    let straight = rd32(p) == rd32(n) || rd32(p + 4) == rd32(n + 4); let spent = (rd32(p + 0x18), rd32(p + 0x1c)); let ret = rd32(c.r[4]);
    let known = match &KNOWN { Some(k) if k.at == p && k.spent == spent && k.group == group && k.finder == finder => Some((k.go, k.sea)), _ => None };
    match known {
        Some((go, sea)) if !go || straight || !sea => { if !on!("route") { c.r[0] = go as u32; return c.ret(0) } count(1); (o.f)(c); if c.eip == ret && (c.r[0] != 0) != go { count(2) } }
        Some(_) => (o.f)(c),
        None => { c.r[1] = group; let sea = c.invoke(o.domain, &[]) == 0; c.eip = at; (o.f)(c); let go = c.r[0] != 0; if c.eip == ret && (go || straight || !sea) { KNOWN = Some(Place { at: p, spent, group, finder, sea, go }) } }
    }
    if on!("route") { count(0) }
}
/// int pathCost(FAStarNode* parent, FAStarNode* node, int data, const void* pointer, FAStar* finder)
unsafe extern "C" fn cost(c: &mut Cpu) {
    let at = c.eip; let o = COST.iter().find(|o| o.at == at).unwrap_unchecked(); let (p, n) = (c.arg(0), c.arg(1)); let needless = p != 0 && rd32(n + 0x24) != u32::MAX && rd32(p + 0xc) as i32 >= rd32(n + 0xc) as i32;
    if !on!("route") { if needless { c.r[0] = 0; return c.ret(0) } return (o.f)(c) }
    let ret = rd32(c.r[4]); (o.f)(c); if c.eip != ret { return } count(3); if needless { count(4); if (c.r[0] as i32) < 0 { count(5) } }
}
