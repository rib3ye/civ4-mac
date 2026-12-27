//! Code discovery: recursive descent from entry points, exports and address constants.
use crate::pe::Pe;
use iced_x86::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};
pub struct Analysis {
    /// every reached instruction, by address
    pub insns: BTreeMap<u32, Instruction>,
    /// call targets, exports, code pointers found in data
    pub funcs: BTreeSet<u32>,
    /// direct call targets, exports, entry point: certainly functions
    pub strong: BTreeSet<u32>,
    /// branch targets, jump-table targets
    pub labels: BTreeSet<u32>,
    /// indirect jump site -> table targets
    pub tables: BTreeMap<u32, Vec<u32>>,
    pub unresolved: Vec<u32>, pub bad: Vec<u32>,
    /// `funcs` before `promote`: somebody calls them or takes their address
    pub taken: BTreeSet<u32>,
    /// calls that never come back
    pub dead: BTreeSet<u32>,
    /// jumps (from, to) to the start of a function that are no tail calls: the piece belongs to the jumping function as well
    pub inner: BTreeSet<(u32, u32)>,
}
struct Ctx<'a> { pe: &'a Pe, a: Analysis, work: Vec<u32>, seen: HashSet<u32>, table_bytes: BTreeSet<u32> }
impl<'a> Ctx<'a> {
    fn decode(&self, va: u32) -> Option<Instruction> {
        let o = va.wrapping_sub(self.pe.base) as usize; if !self.pe.is_code(va) { return None }
        let end = (o + 16).min(self.pe.image.len());
        let mut d = Decoder::with_ip(32, &self.pe.image[o..end], va as u64, DecoderOptions::NONE);
        let i = d.decode(); if i.is_invalid() { None } else { Some(i) }
    }
    fn walk(&mut self) {
        while let Some(mut va) = self.work.pop() {
            let mut recent: Vec<Instruction> = vec![];
            loop {
                if !self.seen.insert(va) { break }
                let Some(i) = self.decode(va) else { self.a.bad.push(va); break };
                self.a.insns.insert(va, i); recent.push(i);
                let next = i.next_ip32();
                match i.flow_control() {
                    FlowControl::Next | FlowControl::Interrupt if i.mnemonic() != Mnemonic::Int3 => {
                        for k in 0..i.op_count() { if i.op_kind(k) == OpKind::Immediate32 { self.maybe_ptr(i.immediate32()); } }
                    }
                    FlowControl::ConditionalBranch | FlowControl::XbeginXabortXend => { let t = i.near_branch32(); self.a.labels.insert(t); self.work.push(t); self.a.labels.insert(next); }
                    FlowControl::UnconditionalBranch => { let t = i.near_branch32(); self.a.labels.insert(t); self.work.push(t); break }
                    FlowControl::Call => { let t = i.near_branch32(); if self.pe.is_code(t) { self.a.funcs.insert(t); self.a.strong.insert(t); self.work.push(t); } }
                    FlowControl::IndirectCall => {}
                    FlowControl::IndirectBranch => { self.table(&i, &recent); break }
                    _ => break,
                }
                va = next;
            }
        }
    }
    /// An immediate that looks like a function start.
    fn maybe_ptr(&mut self, v: u32) { if self.pe.is_code(v) && self.plausible(v) && self.a.funcs.insert(v) { self.work.push(v); } }
    /// Does a straight decode from here reach a sane end without hitting garbage?
    fn plausible(&self, v: u32) -> bool {
        if self.seen.contains(&v) { return true }
        if self.table_bytes.contains(&v) { return false }
        let mut va = v; let mut n = 0;
        while n < 40 {
            let Some(i) = self.decode(va) else { return false };
            if self.a.insns.contains_key(&va) { return n > 0 || self.a.insns.contains_key(&v) }
            match i.mnemonic() { Mnemonic::Hlt | Mnemonic::In | Mnemonic::Out | Mnemonic::Insb | Mnemonic::Insd | Mnemonic::Outsb | Mnemonic::Outsd | Mnemonic::Arpl | Mnemonic::Bound | Mnemonic::Les | Mnemonic::Lds | Mnemonic::Retf | Mnemonic::Iretd | Mnemonic::Into | Mnemonic::Daa | Mnemonic::Das | Mnemonic::Aaa | Mnemonic::Aas | Mnemonic::Aam | Mnemonic::Aad | Mnemonic::Salc | Mnemonic::Cli | Mnemonic::Sti => return false, _ => {} }
            if n == 0 && (i.mnemonic() == Mnemonic::Int3 || (i.mnemonic() == Mnemonic::Add && self.pe.u16_at(va - self.pe.base) == 0)) { return false }
            match i.flow_control() {
                FlowControl::Return => return true,
                FlowControl::UnconditionalBranch | FlowControl::ConditionalBranch | FlowControl::Call => { if !self.pe.is_code(i.near_branch32()) { return false } if i.flow_control() == FlowControl::UnconditionalBranch { return true } }
                FlowControl::IndirectBranch => return true,
                _ => {}
            }
            va = i.next_ip32(); n += 1;
        }
        true
    }
    fn table(&mut self, i: &Instruction, recent: &[Instruction]) {
        if i.op0_kind() != OpKind::Memory || i.memory_index_scale() != 4 || i.memory_index() == Register::None || i.memory_base() != Register::None { if !(i.op0_kind() == OpKind::Memory && i.memory_base() == Register::None && i.memory_index() == Register::None) { self.a.unresolved.push(i.ip32()); } return }
        let t = i.memory_displacement32();
        // bound from the preceding cmp when visible; otherwise stop at the first non-code entry
        let mut bound = None;
        for r in recent.iter().rev().skip(1).take(12) { if r.mnemonic() == Mnemonic::Cmp && matches!(r.op1_kind(), OpKind::Immediate8 | OpKind::Immediate8to32 | OpKind::Immediate8to16 | OpKind::Immediate16 | OpKind::Immediate32) { bound = Some(r.immediate(1) as u32 + 1); break } }
        // two-level tables: movzx idx, byte [reg+bytetab] -> count unknown here, use max of the byte table
        for r in recent.iter().rev().skip(1).take(3) {
            if matches!(r.mnemonic(), Mnemonic::Movzx | Mnemonic::Mov) && r.op1_kind() == OpKind::Memory && r.memory_size() == MemorySize::UInt8 {
                let bt = r.memory_displacement32(); if self.pe.is_code(bt) { if let Some(n) = bound { let mut m = 0; for k in 0..n.min(1024) { m = m.max(self.pe.image[(bt - self.pe.base + k) as usize]); self.table_bytes.insert(bt + k); } bound = Some(m as u32 + 1); } }
            }
        }
        let mut v = vec![]; let mut k = 0u32;
        while k < bound.unwrap_or(1024).min(4096) {
            let ea = t.wrapping_add(k * 4); let e = self.pe.u32_at(ea.wrapping_sub(self.pe.base));
            if !self.pe.is_code(e) || (bound.is_none() && k > 0 && (self.a.labels.contains(&ea) || self.seen.contains(&ea))) { if k == 0 { k += 1; v.push(0); continue } break }
            for b in 0..4 { self.table_bytes.insert(ea + b); }
            v.push(e); self.a.labels.insert(e); self.work.push(e); k += 1;
        }
        self.a.tables.insert(i.ip32(), v);
    }
}
pub fn analyze(pe: &Pe, extra: &[u32]) -> Analysis {
    let mut c = Ctx { pe, a: Analysis { insns: Default::default(), funcs: Default::default(), strong: Default::default(), labels: Default::default(), tables: Default::default(), unresolved: vec![], bad: vec![], taken: Default::default(), dead: Default::default(), inner: Default::default() }, work: vec![], seen: Default::default(), table_bytes: Default::default() };
    let mut roots: Vec<u32> = pe.exports.values().chain(pe.export_ordinals.values()).copied().collect();
    if pe.entry != 0 { roots.push(pe.base + pe.entry); } roots.extend_from_slice(extra);
    for r in roots { if pe.is_code(r) { c.a.funcs.insert(r); c.a.strong.insert(r); c.work.push(r); } }
    c.walk();
    // pointers in data: relocations when there are any, otherwise every aligned dword of the data sections
    let mut cands: Vec<u32> = vec![];
    if !pe.relocs.is_empty() { for &r in &pe.relocs { let at = pe.base + r;
        // operands of instructions were seen during the walk; words between code are jump tables
        if pe.is_code(at) { continue } cands.push(pe.u32_at(r)); } }
    else { for s in &pe.sections { if s.flags & 0x2000_0000 == 0 && s.name != ".rsrc" { let n = s.vsize.min(s.rsize) & !3; for o in (0..n).step_by(4) { cands.push(pe.u32_at(s.va + o)); } } } }
    for v in cands { c.maybe_ptr(v); c.walk(); }
    // gaps in code sections: runs starting right after int3/nop padding at 16-byte alignment
    let secs: Vec<_> = pe.sections.iter().filter(|s| s.flags & 0x2000_0000 != 0).cloned().collect();
    for s in secs { let mut va = pe.base + s.va; let end = va + s.vsize;
        while va < end {
            if let Some(i) = c.a.insns.get(&va) { va = i.next_ip32(); continue }
            let b = pe.image[(va - pe.base) as usize];
            if b == 0xcc || b == 0x90 || c.table_bytes.contains(&va) { va += 1; continue }
            if va & 15 == 0 && c.plausible(va) { c.a.funcs.insert(va); c.work.push(va); c.walk(); if c.a.insns.contains_key(&va) { continue } }
            va += 1;
        } }
    // Windows' own libraries (d3dx9, msxml3) keep their tables of methods inside the code section, and every function there starts with mov edi,edi / push ebp / mov ebp,esp.
    let inside = |a: &Analysis, va: u32| a.insns.range(..=va).next_back().is_some_and(|(_, i)| i.next_ip32() > va);
    for &r in &pe.relocs { let at = pe.base + r; if pe.is_code(at) && !c.table_bytes.contains(&at) && !inside(&c.a, at) { c.maybe_ptr(pe.u32_at(r)); c.walk(); } }
    for s in pe.sections.iter().filter(|s| s.flags & 0x2000_0000 != 0) { let (a, n) = (s.va as usize, s.vsize as usize); let Some(b) = pe.image.get(a..a + n) else { continue };
        for (o, _) in b.windows(5).enumerate().filter(|w| w.1 == [0x8b, 0xff, 0x55, 0x8b, 0xec]) { let va = pe.base + s.va + o as u32; if !inside(&c.a, va) || c.a.insns.contains_key(&va) { if c.a.funcs.insert(va) { c.work.push(va); c.walk(); } } } }
    c.a.taken = c.a.funcs.clone(); promote(&mut c.a);
    c.a
}
/// A block reached from two functions becomes a function of its own, so its code is generated once.
fn promote(a: &mut Analysis) {
    use std::collections::HashMap;
    let mut owner: HashMap<u32, u32> = HashMap::new(); let mut heads: BTreeSet<u32> = a.funcs.clone();
    loop {
        let mut newh = vec![]; owner.clear();
        for &f in &heads {
            let mut work = vec![f]; owner.insert(f, f);
            while let Some(mut va) = work.pop() { loop {
                let Some(i) = a.insns.get(&va) else { break }; let next = i.next_ip32();
                let mut go = |t: u32, work: &mut Vec<u32>| { if heads.contains(&t) { return } match owner.get(&t) { None => { owner.insert(t, f); work.push(t) } Some(&o) if o != f => newh.push(t), _ => {} } };
                match i.flow_control() {
                    FlowControl::ConditionalBranch => { go(i.near_branch32(), &mut work); go(next, &mut work); break }
                    FlowControl::UnconditionalBranch => { go(i.near_branch32(), &mut work); break }
                    FlowControl::IndirectBranch => { if let Some(v) = a.tables.get(&va) { for &t in v { if t != 0 { go(t, &mut work) } } } break }
                    FlowControl::Return | FlowControl::Exception | FlowControl::Interrupt => break,
                    _ => {}
                }
                // falling through into another head or an owned block
                if heads.contains(&next) { break } if a.labels.contains(&next) { go(next, &mut work); break }
                va = next;
            } }
        }
        if newh.is_empty() { break } heads.extend(newh);
    }
    a.funcs = heads.clone(); a.strong = heads;
}
