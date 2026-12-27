//! What a function does to the stack and to ebx, ebp, esi and edi, so that calls can hand over registers instead of memory.
//!
//! Every function is assumed to behave as compilers promise: it returns to its caller with the stack as it found it (less its arguments) and
//! those four registers unchanged. `solve` checks each function under that assumption, takes the promise back where it does not hold, and
//! repeats until nothing changes. What is left is consistent: each proof only uses promises that were proved themselves.
//!
//! Inside a function esp is followed as an offset from its value at entry. A call through a pointer removes an unknown number of arguments;
//! the offset after it is then taken from the way to the `ret`, where it must be 0 again.
//!
//! `refine` comes first and mends how the code was cut into functions: calls that never come back end a block, and a piece that a function
//! jumps to in the middle of its work (behind a `catch`, say) belongs to that function even when its address is also taken elsewhere.
use crate::{analyze::Analysis, emit::{builtin_args, discover}, pe::Pe}; use iced_x86::{FlowControl, Instruction, InstructionInfoFactory, Mnemonic as M, OpAccess, OpKind, Register as R};
use interp::{gpr, width}; use rayon::prelude::*; use std::collections::{BTreeMap, BTreeSet, HashMap};
/// ebx, ebp, esi, edi
pub const KEPT: [usize; 4] = [3, 5, 6, 7];
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Sum { /** may return with another esp or to another place: only through memory */ pub odd: bool, /** bytes of arguments removed on return, if it is always the same number */ pub pops: Option<u32>, /** of the four, those not given back unchanged (bit = register) */ pub changes: u8 }
pub const GOOD: Sum = Sum { odd: false, pops: None, changes: 0 };
#[derive(Clone, Copy, PartialEq, Debug)] enum V { Any, /** value of this register at entry */ Ent(u8), /** address: esp at entry plus this */ Sp(i32), Num(i32) }
#[derive(Clone, PartialEq, Debug)] struct St { sp: Option<i32>, /** esp was set to something unknown, not just moved by a call */ lost: bool, r: [V; 8], m: BTreeMap<i32, V>, /** registers whose entry value was pushed, and those pushed where esp was unknown */ saved: u8, adrift: u8 }
impl St {
    fn new() -> St { St { sp: Some(0), lost: false, r: std::array::from_fn(|i| V::Ent(i as u8)), m: BTreeMap::new(), saved: 0, adrift: 0 } }
    /// true when something was lost
    fn meet(&mut self, o: &St) -> bool { let a = self.clone(); if self.sp != o.sp { self.lost = self.sp.is_none() && self.lost || o.sp.is_none() && o.lost; self.sp = None } else if self.sp.is_none() { self.lost |= o.lost } for i in 0..8 { if self.r[i] != o.r[i] { self.r[i] = V::Any } } self.m.retain(|k, v| o.m.get(k) == Some(v)); self.saved &= o.saved; self.adrift &= o.adrift; *self != a }
    fn set(&mut self, v: V) { match v { V::Sp(x) => { self.sp = Some(x); self.lost = false } _ => { self.sp = None; self.lost = true } } }
    fn at(&self, i: &Instruction) -> Option<i32> { if i.memory_index() != R::None || i.segment_prefix() == R::FS { return None } let d = i.memory_displacement32() as i32; let b = i.memory_base(); if b == R::ESP { return self.sp.map(|x| x + d) } let (n, w) = gpr(b); if w != 32 || n > 7 { return None } if let V::Sp(x) = self.r[n] { Some(x + d) } else { None } }
    fn val(&self, i: &Instruction, k: u32) -> V { match i.op_kind(k) { OpKind::Register => { let (n, w) = gpr(i.op_register(k)); if w != 32 || n > 7 { V::Any } else if n == 4 { self.sp.map_or(V::Any, V::Sp) } else { self.r[n] } } OpKind::Memory => if i.memory_size().size() == 4 { self.at(i).and_then(|a| self.m.get(&a).copied()).unwrap_or(V::Any) } else { V::Any }, _ => if width(i, k) == 32 || i.mnemonic() == M::Push { V::Num(i.immediate(k) as i32) } else { V::Any } } }
    fn store(&mut self, a: i32, w: i32, v: V) { self.m.retain(|k, _| *k + 4 <= a || *k >= a + w); if v != V::Any { self.m.insert(a, v); } }
    /// One instruction that is no jump, call or return.
    fn exec(&mut self, i: &Instruction, info: &mut InstructionInfoFactory) {
        let r0 = if i.op_count() > 0 && i.op0_kind() == OpKind::Register { gpr(i.op0_register()) } else { (99, 0) };
        match i.mnemonic() {
            M::Push => { let v = self.val(i, 0); let w = if r0.0 < 8 && r0.1 == 16 { 2 } else { 4 }; if let V::Ent(r) = v { if KEPT.contains(&(r as usize)) { self.saved |= 1 << r; if self.sp.is_none() { self.adrift |= 1 << r } else { self.adrift &= !(1 << r) } } } if let Some(x) = self.sp { self.sp = Some(x - w); self.store(x - w, w, v) } }
            M::Pop => { let mut v = self.sp.and_then(|x| self.m.get(&x).copied()).unwrap_or(V::Any); if v == V::Any && r0.0 < 8 && r0.1 == 32 && !self.lost { let b = 1u8 << r0.0; // the register saved earlier, where one of the two places is unknown
                if (if self.sp.is_none() { self.saved } else { self.adrift }) & b != 0 { v = V::Ent(r0.0 as u8); self.saved &= !b; self.adrift &= !b } } if let Some(x) = self.sp { self.sp = Some(x + 4); self.m.retain(|k, _| *k >= x + 4) } if r0.0 == 4 { self.set(v) } else if r0.0 < 8 { self.r[r0.0] = if r0.1 == 32 { v } else { V::Any } } else if i.op0_kind() == OpKind::Memory { if let Some(a) = self.at(i) { self.store(a, 4, v) } } }
            M::Leave => { self.set(self.r[5]); let v = self.sp.and_then(|x| self.m.get(&x).copied()).unwrap_or(V::Any); self.r[5] = v; self.sp = self.sp.map(|x| x + 4) }
            M::Mov if r0.0 < 8 && r0.1 == 32 => { let v = self.val(i, 1); if r0.0 == 4 { self.set(v) } else { self.r[r0.0] = v } }
            M::Mov if i.op0_kind() == OpKind::Memory => { let v = self.val(i, 1); if let Some(a) = self.at(i) { self.store(a, i.memory_size().size() as i32, v) } }
            M::Lea if r0.0 < 8 => { if r0.1 == 32 && i.memory_base() == i.op0_register() && i.memory_index() == R::None && i.memory_displacement32() == 0 { return } let v = if r0.1 == 32 { self.at(i).map_or(V::Any, V::Sp) } else { V::Any }; if r0.0 == 4 { if i.memory_base() == R::ESP && self.sp.is_none() && i.memory_index() == R::None { return } self.set(v) } else { self.r[r0.0] = v } }
            M::Add | M::Sub if r0.0 == 4 => { let sg = if i.mnemonic() == M::Add { 1 } else { -1 }; match self.val(i, 1) { V::Num(n) => self.sp = self.sp.map(|x| x + sg * n), _ => { self.sp = None; self.lost = true } } }
            M::Add | M::Sub if r0.0 < 8 && r0.1 == 32 => { let sg = if i.mnemonic() == M::Add { 1 } else { -1 }; self.r[r0.0] = match (self.r[r0.0], self.val(i, 1)) { (V::Sp(x), V::Num(n)) => V::Sp(x + sg * n), (V::Num(x), V::Num(n)) => V::Num(x.wrapping_add(sg * n)), _ => V::Any } }
            M::Xor if r0.0 < 8 && r0.0 != 4 && r0.1 == 32 && i.op1_kind() == OpKind::Register && i.op0_register() == i.op1_register() => self.r[r0.0] = V::Num(0),
            M::Or if r0.0 < 8 && r0.0 != 4 && r0.1 == 32 && self.val(i, 1) == V::Num(-1) => self.r[r0.0] = V::Num(-1),
            M::Xchg if r0.0 < 8 && r0.1 == 32 && i.op1_kind() == OpKind::Register && r0.0 != 4 && i.op1_register() != R::ESP => { let b = gpr(i.op1_register()).0; self.r.swap(r0.0, b) }
            M::Cmp | M::Test | M::Nop => {}
            M::Pushad => { if let Some(x) = self.sp { self.sp = Some(x - 32); self.store(x - 32, 32, V::Any) } } M::Popad => { self.sp = self.sp.map(|x| x + 32); for n in [0, 1, 2, 3, 5, 6, 7] { self.r[n] = V::Any } }
            M::Pushfd => if let Some(x) = self.sp { self.sp = Some(x - 4); self.store(x - 4, 4, V::Any) }, M::Popfd => self.sp = self.sp.map(|x| x + 4),
            _ => {
                let u = info.info(i); for r in u.used_registers() { let (n, w) = gpr(r.register()); let n = if w == 8 { n & 3 } else { n }; if n < 8 && !matches!(r.access(), OpAccess::Read | OpAccess::CondRead | OpAccess::None | OpAccess::NoMemAccess) { if n == 4 { self.sp = None; self.lost = true } else { self.r[n] = V::Any } } }
                let wr = u.used_memory().iter().any(|m| !matches!(m.access(), OpAccess::Read | OpAccess::CondRead | OpAccess::None | OpAccess::NoMemAccess)); if wr && (0..i.op_count()).any(|k| i.op_kind(k) == OpKind::Memory) { if let Some(a) = self.at(i) { self.store(a, (i.memory_size().size() as i32).max(1), V::Any) } }
            }
        }
    }
}
/// Change of esp by an instruction that is no call, when that is the same number wherever it runs.
fn delta(i: &Instruction) -> Option<i32> {
    let num = || if matches!(i.op1_kind(), OpKind::Register | OpKind::Memory) { None } else { Some(i.immediate(1) as i32) }; let sp = |k: u32| i.op_count() > k && i.op_kind(k) == OpKind::Register && gpr(i.op_register(k)).0 == 4 && gpr(i.op_register(k)).1 != 8;
    Some(match i.mnemonic() { M::Push => if i.op0_kind() == OpKind::Register && gpr(i.op0_register()).1 == 16 { -2 } else { -4 }, M::Pushfd => -4, M::Popfd => 4, M::Pushad => -32, M::Popad => 32, M::Pop => if sp(0) { return None } else { 4 }, M::Leave | M::Enter => return None, M::Cmp | M::Test => 0,
        M::Add if sp(0) => num()?, M::Sub if sp(0) => -num()?, M::Lea if sp(0) => if i.memory_base() == R::ESP && i.memory_index() == R::None { i.memory_displacement32() as i32 } else { return None },
        _ => if sp(0) || i.mnemonic() == M::Xchg && sp(1) { return None } else { 0 } })
}
fn is_call(i: &Instruction) -> bool { matches!(i.flow_control(), FlowControl::Call | FlowControl::IndirectCall) }

#[derive(Clone, Copy, Debug)] pub enum To { Fn(u32), Unknown }
pub struct Part { pub at: u32, pub v: Vec<Instruction>, pub next: Vec<usize>, /** heads of other functions that the end goes to */ pub out: Vec<u32> }
pub struct Body { pub entry: u32, pub module: usize, pub parts: Vec<Part> }
/// The whole program as far as calls between functions go.
pub struct Prog<'a> { pub pes: &'a [(Pe, bool)], pub ana: Vec<Analysis>, pub known: BTreeSet<u32>, /** per module: import slot -> function of another module, and -> Windows function that is built in */ pub imports: Vec<BTreeMap<u32, u32>>, pub host: Vec<BTreeMap<u32, String>>, /** functions that never come back, by name */ pub never: BTreeSet<u32>,
    /** "check the stack and make room": esp -= eax */ pub room: BTreeSet<u32>, /** straight pieces that rearrange the caller's stack (`_EH_prolog`): always built into the caller */ pub open: BTreeSet<u32>, pub sums: HashMap<u32, Sum> }
impl Prog<'_> {
    pub fn target(&self, m: usize, i: &Instruction) -> To { match i.flow_control() { FlowControl::Call | FlowControl::UnconditionalBranch => { let t = i.near_branch32(); if self.known.contains(&t) { To::Fn(t) } else { To::Unknown } } _ => if i.op0_kind() == OpKind::Memory && i.memory_base() == R::None && i.memory_index() == R::None && i.segment_prefix() != R::FS { self.imports[m].get(&i.memory_displacement32()).map_or(To::Unknown, |&t| To::Fn(t)) } else { To::Unknown } } }
    fn body(&self, m: usize, entry: u32) -> Option<Body> {
        let a = &self.ana[m]; let p = discover(a, entry, usize::MAX)?; let idx: BTreeMap<u32, usize> = p.iter().enumerate().map(|(n, x)| (x.0, n)).collect();
        Some(Body { entry, module: m, parts: p.into_iter().map(|(at, v)| { let t: Vec<u32> = match v.last() { None => vec![], Some(l) => match l.flow_control() { FlowControl::ConditionalBranch => vec![l.near_branch32(), l.next_ip32()], FlowControl::UnconditionalBranch => vec![l.near_branch32()], FlowControl::IndirectBranch => a.tables.get(&l.ip32()).map(|v| v.iter().copied().filter(|t| *t != 0).collect()).unwrap_or_default(), FlowControl::Return | FlowControl::Exception | FlowControl::Interrupt => vec![], _ => if a.dead.contains(&l.ip32()) { vec![] } else { vec![l.next_ip32()] } } };
            Part { at, next: t.iter().filter_map(|t| idx.get(t).copied()).collect(), out: t.iter().copied().filter(|t| !idx.contains_key(t)).collect(), v } }).collect() })
    }
    pub fn bodies(&self) -> Vec<Body> { let l: Vec<(usize, u32)> = self.ana.iter().enumerate().flat_map(|(n, a)| { let k = &self.known; a.funcs.iter().copied().filter(move |f| k.contains(f)).map(move |f| (n, f)) }).collect(); l.par_iter().filter_map(|&(n, f)| self.body(n, f)).collect() }
    fn renew(&mut self) { self.known = self.ana.iter().flat_map(|a| a.funcs.iter().copied().filter(|f| a.insns.contains_key(f))).collect() }
    /// Bytes of arguments a call removes.
    fn popped(&self, m: usize, i: &Instruction) -> Option<i32> { if let Some(n) = builtin_args(&self.host[m], i) { return Some(4 * n) } match self.target(m, i) { To::Fn(t) => { if self.open.contains(&t) || self.room.contains(&t) { return None } let s = self.sums.get(&t)?; if s.odd { None } else { s.pops.map(|n| n as i32) } } To::Unknown => None } }
    /// Functions that come back at all.
    fn returns(&self, all: &[Body], idx: &HashMap<u32, usize>) -> Vec<bool> {
        let mut r: Vec<bool> = vec![false; all.len()];
        loop {
            let new: Vec<usize> = (0..all.len()).into_par_iter().filter(|&k| !r[k] && !self.never.contains(&all[k].entry) && { let b = &all[k]; let ok = |t: u32| idx.get(&t).is_none_or(|&k| r[k]); let mut seen = vec![false; b.parts.len()]; let mut w = vec![0]; seen[0] = true; let mut found = false;
                while let Some(p) = w.pop() { let p = &b.parts[p]; if p.v.iter().any(|i| is_call(i) && matches!(self.target(b.module, i), To::Fn(t) if !ok(t))) { continue } let Some(l) = p.v.last() else { found = true; break };
                    match l.flow_control() { FlowControl::Return => { found = true } FlowControl::IndirectBranch if p.next.is_empty() => if match self.target(b.module, l) { To::Fn(t) => ok(t), To::Unknown => true } { found = true }, FlowControl::Exception | FlowControl::Interrupt => {} _ => {} }
                    if p.out.iter().any(|&t| ok(t)) { found = true } if found { break } for &t in &p.next { if !seen[t] { seen[t] = true; w.push(t) } } } found }).collect();
            if new.is_empty() { return r } for k in new { r[k] = true }
        }
    }
    /// Bytes of arguments each function removes; None when that differs or is unknown.
    fn pops(&self, all: &[Body], idx: &HashMap<u32, usize>) -> Vec<Option<u32>> {
        // 0 nothing known yet, 1 unknown, 2 this number, 3 different numbers
        type P = (u8, u32); let mut v: Vec<P> = vec![(0, 0); all.len()]; let join = |a: P, b: P| -> P { if a.0 == 2 && b.0 == 2 && a.1 != b.1 { (3, 0) } else if b.0 > a.0 { b } else { a } };
        loop { let of = |t: u32| idx.get(&t).map_or((1, 0), |&k| v[k]);
            let new: Vec<P> = all.par_iter().map(|b| { let mut a = (0, 0); for p in &b.parts { for &t in &p.out { a = join(a, of(t)) } if let Some(l) = p.v.last() { match l.flow_control() { FlowControl::Return => a = join(a, (2, if l.op_count() > 0 { l.immediate16() as u32 } else { 0 })), FlowControl::IndirectBranch if p.next.is_empty() => a = join(a, match self.target(b.module, l) { To::Fn(t) => of(t), To::Unknown => (1, 0) }), _ => {} } } } a }).collect();
            if new == v { return v.into_iter().map(|x| match x.0 { 0 => Some(0), 2 => Some(x.1), _ => None }).collect() } v = new }
    }
    /// Mend the cuts between functions, then prove what each function does.
    pub fn refine(&mut self) {
        for turn in 0..14 {
            self.renew(); let mut all = self.bodies(); let idx: HashMap<u32, usize> = all.iter().enumerate().map(|(k, x)| (x.entry, k)).collect();
            let ret = self.returns(&all, &idx); let dead: Vec<(usize, u32)> = all.par_iter().flat_map_iter(|b| b.parts.iter().flat_map(|p| p.v.iter()).filter(|i| is_call(i) && matches!(self.target(b.module, i), To::Fn(t) if !ret[idx[&t]])).map(|i| (b.module, i.ip32())).collect::<Vec<_>>()).collect();
            let mut nd = 0; for (m, a) in dead { if self.ana[m].dead.insert(a) { nd += 1 } } if nd > 0 { all = self.bodies() }
            if turn == 0 { self.special(&all) }
            let pops = self.pops(&all, &idx); self.sums = all.iter().zip(&pops).map(|(b, p)| (b.entry, Sum { pops: *p, ..GOOD })).collect();
            let r: Vec<(Sum, Vec<(u32, u32)>)> = all.par_iter().map_init(InstructionInfoFactory::new, |f, b| { let mut bad = vec![]; let s = self.check(b, f, &mut None, &mut bad); (s, bad) }).collect();
            let mut ne = 0; for (b, (_, bad)) in all.iter().zip(&r) { for &e in bad { if self.ana[b.module].inner.insert(e) { ne += 1 } }
                for p in &b.parts { for &t in &p.out { if let Some(&k) = idx.get(&t) { if r[k].0.odd || r[k].0.changes != 0 { if self.ana[b.module].inner.insert((p.v.last().map_or(p.at, |l| l.ip32()), t)) { ne += 1 } } } } } }
            // heads nobody needs any more
            let mut used: Vec<BTreeSet<u32>> = self.ana.iter().map(|a| a.taken.clone()).collect(); for b in &all { for p in &b.parts { for &t in &p.out { let f = p.v.last().map_or(p.at, |l| l.ip32()); if !self.ana[b.module].inner.contains(&(f, t)) { used[b.module].insert(t); } } } }
            let mut gone = 0; for (a, u) in self.ana.iter_mut().zip(used) { let n = a.funcs.len(); a.funcs.retain(|f| u.contains(f)); a.strong.retain(|f| u.contains(f)); gone += n - a.funcs.len() }
            eprintln!("cuts, turn {turn}: {} functions, {nd} calls that never come back, {ne} pieces joined, {gone} pieces dropped", all.len()); if nd + ne + gone == 0 { break }
        }
        self.solve()
    }
    /// Recognize the helpers that rearrange their caller's stack.
    fn special(&mut self, all: &[Body]) {
        for b in all { let n: usize = b.parts.iter().map(|p| p.v.len()).sum(); if n > 40 { continue } let has = |f: &dyn Fn(&Instruction) -> bool| b.parts.iter().flat_map(|p| p.v.iter()).any(f);
            let to_sp = has(&|i| i.mnemonic() == M::Xchg && (i.op0_register() == R::ESP || i.op1_register() == R::ESP) || i.mnemonic() == M::Mov && i.op0_register() == R::ESP && i.op1_register() == R::ECX); let page = has(&|i| (i.mnemonic() == M::Cmp || i.mnemonic() == M::Sub) && i.op_kind(1) == OpKind::Immediate32 && i.immediate32() == 0x1000);
            if to_sp && page { self.room.insert(b.entry); }
            let v = &b.parts[0].v; if b.parts.len() == 1 && v.last().is_some_and(|l| l.flow_control() == FlowControl::Return) && has(&|i| i.segment_prefix() == R::FS) && !v.iter().any(is_call) { let mut s = St::new(); let mut f = InstructionInfoFactory::new(); for i in &v[..v.len() - 1] { s.exec(i, &mut f) } let pro = v.iter().any(|i| i.mnemonic() == M::Lea && i.op0_register() == R::EBP); let epi = v.iter().any(|i| i.mnemonic() == M::Leave) && v[v.len() - 2].mnemonic() == M::Push; if s.sp != Some(0) && (pro || epi) { self.open.insert(b.entry); } }
        }
        let l = |s: &BTreeSet<u32>| s.iter().map(|a| format!("{a:x}")).collect::<Vec<_>>().join(" "); eprintln!("make room on the stack: {}\nprologue helpers: {}", l(&self.room), l(&self.open));
    }
    fn solve(&mut self) {
        let all = self.bodies(); let mut whys: HashMap<u32, String> = HashMap::new();
        for turn in 0..60 {
            let new: Vec<(Sum, Option<String>)> = all.par_iter().map_init(InstructionInfoFactory::new, |f, b| { let mut why = None; (self.check(b, f, &mut why, &mut vec![]), why) }).collect();
            let mut ch = 0; for (b, (s, w)) in all.iter().zip(new) { let o = self.sums[&b.entry]; let s = Sum { odd: s.odd | o.odd, pops: o.pops, changes: s.changes | o.changes }; if s != o { self.sums.insert(b.entry, s); ch += 1; if let Some(w) = w { whys.entry(b.entry).or_insert_with(|| format!("[{turn}] {w}")); } } }
            if ch == 0 { break } if turn == 59 { panic!("no end in sight") }
        }
        let mut out = String::new(); for (n, (p, _)) in self.pes.iter().enumerate() { let v: Vec<&Body> = all.iter().filter(|b| b.module == n).collect(); let s = |b: &&&Body| self.sums[&b.entry]; eprintln!("{:45} functions {:6} odd {:5} changing registers {:5} arguments unknown {:4}", p.name, v.len(), v.iter().filter(|b| s(b).odd).count(), v.iter().filter(|b| s(b).changes != 0 && !s(b).odd).count(), v.iter().filter(|b| s(b).pops.is_none()).count());
            for b in &v { let s = self.sums[&b.entry]; if s.odd || s.changes != 0 { out += &format!("{} {:x} odd {} pops {:?} changes {:x} {}\n", p.name, b.entry, s.odd, s.pops, s.changes, whys.get(&b.entry).cloned().unwrap_or_default()) } } }
        std::fs::write("gen/frames.txt", out).unwrap();
    }

    /// Check one function against the promises in `sums`. `bad`: jumps to other heads made in the middle of the function's work (from, to).
    fn check(&self, b: &Body, info: &mut InstructionInfoFactory, why: &mut Option<String>, bad: &mut Vec<(u32, u32)>) -> Sum {
        let n = b.parts.len(); let m = b.module;
        // backwards from the returns: esp at the start of each part, if that is fixed
        let ends = |p: &Part| -> bool { match p.v.last() { None => false, Some(l) => match l.flow_control() { FlowControl::Return => true, FlowControl::IndirectBranch => p.next.is_empty(), _ => !p.out.is_empty() } } };
        let mut back: Vec<Option<i32>> = vec![None; n];
        let through = |p: &Part, mut o: Option<i32>, stop: usize| -> Option<i32> { for i in p.v[stop..].iter().rev() { o = o.and_then(|x| Some(x - if is_call(i) { self.popped(m, i)? } else { delta(i)? })) } o };
        let end = |p: &Part, back: &[Option<i32>]| -> Option<i32> { if ends(p) { Some(0) } else { p.next.iter().find_map(|&t| back[t]) } };
        for _ in 0..50 { let mut ch = false; for k in (0..n).rev() { if back[k].is_none() { let p = &b.parts[k]; let v = through(p, end(p, &back), 0); if v.is_some() { back[k] = v; ch = true } } } if !ch { break } }
        // forwards
        let mut st: Vec<Option<St>> = vec![None; n]; st[0] = Some(St::new()); let mut work = vec![0]; let mut odd = false; let mut changes = 0u8; let mut rounds = 0; let mut pops = self.sums.get(&b.entry).and_then(|s| s.pops);
        let mut leave = |s: &St, more: u8, odd: &mut bool, why: &mut Option<String>, at: u32| -> bool { let mut ok = true; if s.sp != Some(0) { if !*odd && why.is_none() { *why = Some(format!("esp {:?} on leaving at {at:x}", s.sp)) } *odd = true; ok = false } for r in KEPT { let kept = s.r[r] == V::Ent(r as u8); ok &= kept; if !kept || more >> r & 1 != 0 { if changes >> r & 1 == 0 && why.is_none() { *why = Some(format!("register {r} is {:?} on leaving at {at:x}", s.r[r])) } changes |= 1 << r } } ok };
        while let Some(k) = work.pop() {
            rounds += 1; if rounds > 60 * n + 200 { if why.is_none() { *why = Some("too many rounds".into()) } return Sum { odd: true, pops: None, changes: 0xe8 } }
            let p = &b.parts[k]; let mut s = st[k].clone().unwrap(); let e = end(p, &back); if s.sp.is_none() && !s.lost { s.sp = back[k] }
            for (pos, i) in p.v.iter().enumerate() {
                if is_call(i) {
                    let own = builtin_args(&self.host[m], i).is_some(); let f = if own { None } else { match self.target(m, i) { To::Fn(t) => Some(t), To::Unknown => None } };
                    if let Some(t) = f { if self.room.contains(&t) { match s.r[0] { V::Num(k) => s.sp = s.sp.map(|x| x - k), _ => { s.sp = None } } s.r[0] = V::Any; if s.sp.is_none() && !s.lost { s.sp = through(p, e, pos + 1) } continue }
                        if self.open.contains(&t) { if let Some(x) = s.sp { s.sp = Some(x - 4); s.store(x - 4, 4, V::Any) } let q = &discover(&self.ana[m], t, usize::MAX).unwrap()[0].1; for j in &q[..q.len() - 1] { s.exec(j, info) } s.sp = s.sp.map(|x| x + 4); if s.sp.is_none() && !s.lost { s.sp = through(p, e, pos + 1) } continue } }
                    let ch = f.and_then(|t| self.sums.get(&t)).map_or(0, |f| f.changes);
                    s.sp = match (s.sp, self.popped(m, i)) { (Some(x), Some(d)) => Some(x + d), _ => { if s.lost { None } else { through(p, e, pos + 1) } } };
                    if own { s.r[0] = V::Any } else { for r in [0, 1, 2] { s.r[r] = V::Any } for r in KEPT { if ch >> r & 1 != 0 { s.r[r] = V::Any } } }
                    if let Some(x) = s.sp { s.m.retain(|k, _| *k >= x) } continue
                }
                match i.flow_control() { FlowControl::Next => {} FlowControl::Return => { leave(&s, 0, &mut odd, why, i.ip32()); break } _ => break }
                s.exec(i, info); if s.sp.is_none() && !s.lost { s.sp = through(p, e, pos + 1) }
            }
            let l = p.v.last(); let from = l.map_or(p.at, |l| l.ip32());
            for &t in &p.out { let f = self.sums.get(&t); if f.is_some_and(|f| f.odd) { if !odd && why.is_none() { *why = Some(format!("goes on in {t:x}, which is odd")) } odd = true } if !leave(&s, f.map_or(0, |f| f.changes), &mut odd, why, from) && self.known.contains(&t) { bad.push((from, t)) } if f.is_none() { pops = None } }
            if let Some(l) = l { if l.flow_control() == FlowControl::IndirectBranch && p.next.is_empty() { let f = match self.target(m, l) { To::Fn(t) => self.sums.get(&t), To::Unknown => None }; if f.is_some_and(|f| f.odd) { odd = true; if why.is_none() { *why = Some("jumps to an odd import".into()) } } leave(&s, f.map_or(0, |f| f.changes), &mut odd, why, from); } }
            for &t in &p.next { match &mut st[t] { None => { st[t] = Some(s.clone()); work.push(t) } Some(o) => if o.meet(&s) && !work.contains(&t) { work.push(t) } } }
        }
        Sum { odd, pops, changes }
    }
}
