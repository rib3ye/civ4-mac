//! One guest function -> one Rust function.
//!
//! The eight registers and the flags live in local variables (`ax` ... `di`, `q`), so that the compiler can keep them in registers of the
//! Mac. The machine state `c` holds them only where other code can look: before a call, a jump out or a return the changed ones are written
//! back (mark S), after a call those needed again are read (mark L). `sp` is kept as a host address. x87 stack slots become local variables
//! within a block (`Fp`).
use crate::{analyze::Analysis, flow::*, pe::Pe};
use iced_x86::{Code, FlowControl, Instruction, InstructionInfoFactory, MemorySize, Mnemonic as M, OpAccess, OpKind, Register as R};
use interp::{cc, gpr, is_mm, mm_fn, width};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
const C: u8 = 1; const O: u8 = 2; const Z: u8 = 4; const S: u8 = 8; const P: u8 = 16; const ALL: u8 = 31;
pub struct Out { pub code: String, pub calls: BTreeSet<u32>, pub insns: usize }
/// `imports`: IAT slot -> address of a recompiled export. `host`: IAT slot -> Windows function that can be built in (`builtin`). `conservative`: flags stay live across calls and returns.
pub struct Env<'a> { pub pe: &'a Pe, pub a: &'a Analysis, pub imports: &'a BTreeMap<u32, u32>, pub host: &'a BTreeMap<u32, String>, pub known: &'a BTreeSet<u32>, pub small: &'a BTreeMap<u32, usize>, /** always called through the table, so that the runtime can stand in front of them */ pub hooks: &'a BTreeSet<u32>, pub conservative: bool }

/// Windows functions called so often that a call costs more than their work: compiled in place. The arguments are on the stack.
pub fn builtin(name: &str) -> Option<&'static str> { Some(match name {
    "InterlockedIncrement" => "ax=lock_add(lod(sp),1);sp+=4;", "InterlockedDecrement" => "ax=lock_add(lod(sp),!0);sp+=4;", "InterlockedExchange" => "ax=lock_xchg(lod(sp),lod(sp+4));sp+=8;",
    "InterlockedExchangeAdd" => "ax=lock_xadd(lod(sp),lod(sp+4));sp+=8;", "InterlockedCompareExchange" => "ax=lock_cas(lod(sp),lod(sp+4),lod(sp+8));sp+=12;",
    "EnterCriticalSection" => "cs_enter(c,lod(sp));ax=0;sp+=4;", "LeaveCriticalSection" => "cs_leave(lod(sp));ax=0;sp+=4;", _ => return None }) }
/// Number of arguments of such a call.
pub fn builtin_args(host: &BTreeMap<u32, String>, i: &Instruction) -> Option<i32> { inline(host, i)?; Some(match host[&i.memory_displacement32()].as_str() { "InterlockedExchange" | "InterlockedExchangeAdd" => 2, "InterlockedCompareExchange" => 3, _ => 1 }) }
/// The code for a call through the import table to one of these.
fn inline(host: &BTreeMap<u32, String>, i: &Instruction) -> Option<&'static str> { if i.flow_control() != FlowControl::IndirectCall || i.op0_kind() != OpKind::Memory || i.memory_base() != R::None || i.memory_index() != R::None || i.segment_prefix() == R::FS { return None } builtin(host.get(&i.memory_displacement32())?) }

fn cond_uses(n: u32) -> u8 { match n >> 1 { 0 => O, 1 => C, 2 => Z, 3 => C | Z, 4 => S, 5 => P, 6 => S | O, _ => Z | S | O } }
/// (flags read, flags written)
fn flag_effect(i: &Instruction) -> (u8, u8) {
    let n = cc(i); if n < 16 { return (cond_uses(n), 0) }
    let imm = i.op_count() < 2 || i.op_kind(1) != OpKind::Register;
    match i.mnemonic() {
        M::Add | M::Sub | M::Cmp | M::Test | M::And | M::Or | M::Xor | M::Neg | M::Imul | M::Mul | M::Xadd | M::Cmpxchg | M::Sahf | M::Popfd | M::Fcomi | M::Fucomi | M::Fcomip | M::Fucomip => (0, ALL),
        M::Adc | M::Sbb => (C, ALL), M::Inc | M::Dec => (0, ALL & !C),
        M::Shl | M::Sal | M::Shr | M::Sar => (0, if imm { ALL } else { 0 }),
        M::Shld | M::Shrd => (0, if i.op_kind(2) != OpKind::Register { ALL } else { 0 }),
        M::Rol | M::Ror => (0, if imm { C | O } else { 0 }), M::Rcl | M::Rcr => (C, if imm { C | O } else { 0 }),
        M::Bt | M::Bts | M::Btr | M::Btc => (0, C), M::Clc | M::Stc => (0, C), M::Cmc => (C, C), M::Bsf | M::Bsr => (0, Z),
        M::Lahf | M::Pushfd => (ALL, 0), M::Salc => (C, 0),
        M::Cmpsb | M::Cmpsw | M::Cmpsd | M::Scasb | M::Scasw | M::Scasd => (0, if i.has_rep_prefix() || i.has_repne_prefix() { 0 } else { ALL }),
        M::Loope | M::Loopne => (Z, 0),
        _ => (0, 0),
    }
}
/// Flags an instruction writes only sometimes: a repeat count or shift count of zero leaves them alone.
fn may_write(i: &Instruction) -> u8 { match i.mnemonic() { M::Cmpsb | M::Cmpsw | M::Cmpsd | M::Scasb | M::Scasw | M::Scasd | M::Shl | M::Sal | M::Shr | M::Sar | M::Shld | M::Shrd => ALL, M::Rol | M::Ror | M::Rcl | M::Rcr => C | O, _ => 0 } }
#[derive(Clone)]
enum Fl { Sub(String, String, u32), Logic(String, u32), Add(String, String, u32), Res(String, u32) }
fn s(v: &str, w: u32) -> String { match w { 32 => format!("({v} as i32)"), 16 => format!("({v} as i16)"), _ => format!("({v} as i8)") } }
fn fuse(f: &Fl, n: u32) -> Option<String> {
    let neg = |x: String| if n & 1 != 0 { format!("!({x})") } else { x };
    Some(match f {
        Fl::Sub(a, b, w) => match n { 2 => format!("{a}<{b}"), 3 => format!("{a}>={b}"), 4 => format!("{a}=={b}"), 5 => format!("{a}!={b}"), 6 => format!("{a}<={b}"), 7 => format!("{a}>{b}"), 8 | 9 => neg(format!("{}<0", s(&format!("({a}-{b})"), *w))), 12 => format!("{}<{}", s(a, *w), s(b, *w)), 13 => format!("{}>={}", s(a, *w), s(b, *w)), 14 => format!("{}<={}", s(a, *w), s(b, *w)), 15 => format!("{}>{}", s(a, *w), s(b, *w)), _ => return None },
        Fl::Logic(r, w) => match n { 0 | 2 => "false".into(), 1 | 3 => "true".into(), 4 | 6 => format!("{r}==0"), 5 | 7 => format!("{r}!=0"), 8 | 12 => format!("{}<0", s(r, *w)), 9 | 13 => format!("{}>=0", s(r, *w)), 14 => format!("{}<=0", s(r, *w)), 15 => format!("{}>0", s(r, *w)), 10 | 11 => neg(format!("({r} as u8).count_ones()&1==0")), _ => return None },
        Fl::Add(r, a, w) => match n { 2 => format!("{r}<{a}"), 3 => format!("{r}>={a}"), _ => return fuse(&Fl::Res(r.clone(), *w), n) },
        Fl::Res(r, w) => match n { 4 => format!("{r}==0"), 5 => format!("{r}!=0"), 8 => format!("{}<0", s(r, *w)), 9 => format!("{}>=0", s(r, *w)), _ => return None },
    })
}
fn is_imm(k: OpKind) -> bool { !matches!(k, OpKind::Register | OpKind::Memory) }
fn hx(v: u32) -> String { if v < 10 { format!("{v}u32") } else { format!("0x{v:x}u32") } }
const RN: [&str; 8] = ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"];
/// Value of a 32-bit register; assignment to one.
fn rv(n: usize) -> &'static str { if n == 4 { "(sp as u32)" } else { RN[n] } }
fn rset(n: usize, v: &str) -> String { if n == 4 { format!("sp=hp({v});") } else { format!("{}={v};", RN[n]) } }
/// Registers of a memory operand, without the displacement.
fn terms(i: &Instruction) -> Vec<String> {
    let mut t: Vec<String> = vec![]; let r = |r: R| { let (n, w) = gpr(r); if w == 16 { format!("({}&0xffff)", rv(n)) } else { rv(n).to_string() } };
    if i.memory_base() != R::None { t.push(r(i.memory_base())) }
    if i.memory_index() != R::None { t.push(if i.memory_index_scale() == 1 { r(i.memory_index()) } else { format!("{}*{}", rv(gpr(i.memory_index()).0), i.memory_index_scale()) }) }
    if i.segment_prefix() == R::FS { t.push("c.fs".into()) } t
}
/// Guest address of a memory operand, 32 bits.
fn ea(i: &Instruction) -> String {
    let mut t = terms(i); let d = i.memory_displacement32(); if d != 0 || t.is_empty() { if !t.is_empty() && (d as i32) < 0 { let j = t.join("+"); return format!("{j}-{}", hx(d.wrapping_neg())) } t.push(hx(d)) }
    t.join("+")
}
/// Host address of a memory operand. Displacements below 64 KB are added to the 64-bit address: for an address that is mapped the 32-bit sum
/// cannot have wrapped around, because the first and last 64 KB of the guest's addresses are never mapped (nor their neighbours, see rt/mem.rs).
fn ha(i: &Instruction) -> String {
    let t = terms(i); let d = i.memory_displacement32() as i32; if t.is_empty() { return format!("BASE+{:#x}", d as u32) }
    let plus = |b: String| if d == 0 { b } else if d < 0 { format!("{b}-{:#x}", d.unsigned_abs()) } else { format!("{b}+{d:#x}") };
    if i.memory_base() == R::ESP && t.len() == 1 { return plus("sp".into()) }
    if d.unsigned_abs() < 0x10000 { plus(format!("hp({})", t.join("+"))) } else { format!("hp({})", ea(i)) }
}
fn cell(ty: &str, a: &str) -> String { format!("(*(({a})as*mut {ty}))") }
fn memw(a: &str, w: u32) -> String { match w { 8 => cell("u8", a), 16 => cell("P2", a) + ".0", 32 => cell("P4", a) + ".0", _ => cell("P8", a) + ".0" } }
fn reg(r: R) -> String { let (n, w) = gpr(r); if n == 99 { return if r == R::FS { "0x3b".into() } else { "0x23".into() } } match w { 8 => if n < 4 { format!("({}&0xff)", rv(n)) } else { format!("({}>>8&0xff)", rv(n - 4)) }, 16 => format!("({}&0xffff)", rv(n)), _ => rv(n).into() } }
fn setreg(r: R, v: &str) -> String { let (n, w) = gpr(r); if n == 99 { return format!("let _={v};") } match w { 8 => if n < 4 { rset(n, &format!("insl({},{v})", rv(n))) } else { rset(n - 4, &format!("insh({},{v})", rv(n - 4))) }, 16 => rset(n, &format!("insw({},{v})", rv(n))), _ => rset(n, v) } }
fn get(i: &Instruction, k: u32) -> String {
    match i.op_kind(k) {
        OpKind::Register => reg(i.op_register(k)),
        OpKind::Memory => { let w = i.memory_size().size() as u32 * 8; let m = memw(&ha(i), w); if w == 32 { m } else { format!("({m} as u32)") } }
        _ => { let v = i.immediate(k) as u32; let w = width(i, k); hx(if w > 0 && w < 32 { v & ((1 << w) - 1) } else { v }) }
    }
}
fn set(i: &Instruction, k: u32, v: &str) -> String {
    if i.op_kind(k) == OpKind::Register { setreg(i.op_register(k), v) } else { let w = i.memory_size().size() as u32 * 8; let m = memw(&ha(i), w); match w { 8 => format!("{m}=({v}) as u8;"), 16 => format!("{m}=({v}) as u16;"), _ => format!("{m}={v};") } }
}
fn sti(r: R) -> u32 { r as u32 - R::ST0 as u32 }
fn fmem(i: &Instruction) -> String {
    let a = ha(i);
    match i.memory_size() { MemorySize::Float32 => format!("({}.0 as f64)", cell("F4", &a)), MemorySize::Float64 => cell("F8", &a) + ".0", MemorySize::Int16 => format!("({} as i16 as f64)", memw(&a, 16)), MemorySize::Int32 => format!("({} as i32 as f64)", memw(&a, 32)), MemorySize::Int64 => format!("({} as i64 as f64)", memw(&a, 64)), _ => format!("c.fld80({})", ea(i)) }
}
fn mget(i: &Instruction, k: u32) -> String { match i.op_kind(k) { OpKind::Register => { let r = i.op_register(k); if is_mm(r) { format!("c.mm[{}]", r as u32 - R::MM0 as u32) } else { format!("({} as u64)", reg(r)) } } OpKind::Memory => { let w = i.memory_size().size() as u32 * 8; format!("({} as u64)", memw(&ha(i), w)) } _ => format!("{}", i.immediate(k) as u8) } }

// Marks in the generated text, resolved once the whole function is known: R/W/K registers read, written, written whole (3 hex digits, bit = register,
// 0x100 = flags); S write changed registers back to the machine state (c call, r return, t jump out, T jump out where the flags are wanted,
// s helper that also uses the flags); L read them again after a call (c) or helper (s).
const FLG: u16 = 0x100;
enum It<'a> { T(&'a str), R(u16), W(u16), K(u16), S(char), L(char) }
fn items(s: &str) -> Vec<It<'_>> { let mut v = vec![]; for (n, x) in s.split('\u{1}').enumerate() { if n == 0 { v.push(It::T(x)); continue } let k = x.as_bytes()[0]; let z = if matches!(k, b'S' | b'L') { 2 } else { 4 }; let a = &x[1..z]; v.push(match k { b'S' => It::S(a.chars().next().unwrap()), b'L' => It::L(a.chars().next().unwrap()), b'R' => It::R(u16::from_str_radix(a, 16).unwrap()), b'W' => It::W(u16::from_str_radix(a, 16).unwrap()), _ => It::K(u16::from_str_radix(a, 16).unwrap()) }); v.push(It::T(&x[z..])) } v }
/// Registers to write back at a mark S when `d` have changed.
fn synced(k: char, d: u16, cons: bool) -> u16 { let r = d & 0xff | if matches!(k, 'c' | 'r') { 1 << 4 } else { 0 }; if d & FLG != 0 && (cons || matches!(k, 'T' | 's')) { r | FLG } else { r } }
fn after(v: &[It], mut d: u16) -> u16 { for x in v { match x { It::W(m) => d |= m, It::L(_) => d = 0, _ => {} } } d }
/// Registers whose value is needed before `v`, given those needed after it. `d` = changed ones before `v`.
fn before(v: &[It], d: u16, cons: bool, mut live: u16, mut seen: impl FnMut(usize, u16)) -> u16 {
    let mut at = Vec::with_capacity(v.len()); let mut x = d; for i in v { at.push(x); match i { It::W(m) => x |= m, It::L(_) => x = 0, _ => {} } }
    for (n, i) in v.iter().enumerate().rev() { match i { It::R(m) => live |= m, It::K(m) => live &= !m, It::S(k) => live |= synced(*k, at[n], cons) & 0xff, It::L(_) => { seen(n, live); live = 0 } _ => {} } } live }
fn expand(v: &[It], mut d: u16, cons: bool, needed: &BTreeMap<usize, u16>) -> String {
    let mut o = String::new();
    for (n, i) in v.iter().enumerate() { match i { It::T(t) => o += t, It::W(m) => d |= m,
        It::S(k) => { let m = synced(*k, d, cons); for r in 0..8 { if m >> r & 1 != 0 { let _ = write!(o, "c.r[{r}]={};", rv(r)); } } if m & FLG != 0 { o += "q.put(c);" } }
        It::L(k) => { d = 0; let m = needed.get(&n).copied().unwrap_or(0); for r in 0..8 { if m >> r & 1 != 0 { o += &rset(r, &format!("c.r[{r}]")) } } if cons || *k == 's' { o += "q=Fl::get(c);" } } _ => {} } } o }
/// (registers read, written, written whole)
fn usage(f: &mut InstructionInfoFactory, i: &Instruction) -> (u16, u16, u16) {
    let mut u = (0, 0, 0);
    for r in f.info(i).used_registers() { let n = gpr(r.register().full_register32()).0; if n > 7 { continue } let b = 1u16 << n; let whole = r.register().size() == 4;
        match r.access() { OpAccess::Read | OpAccess::CondRead => u.0 |= b, OpAccess::ReadWrite | OpAccess::ReadCondWrite | OpAccess::CondWrite => { u.0 |= b; u.1 |= b } OpAccess::Write => { u.1 |= b; if whole { u.2 |= b } else { u.0 |= b } } _ => {} } }
    u
}
/// Loops that only wait for another thread to change memory: nothing is written, nothing is called, no register feeds itself. Their loads must
/// not move out of the loop. Returns the first block of each.
fn waits(v: &[Blk], sc: &[Vec<usize>], f: &mut InstructionInfoFactory) -> Vec<usize> {
    let mut out = vec![]; let mut done = BTreeSet::new();
    for k in 0..v.len() {
        if done.contains(&k) || sc[k].is_empty() { continue }
        // blocks reachable from k within a few steps, and of those the ones that lead back to k
        let mut set = vec![k]; let mut n = 0; while n < set.len() && set.len() <= 8 { for &t in &sc[set[n]] { if !set.contains(&t) { set.push(t) } } n += 1 }
        let mut back: BTreeSet<usize> = set.iter().copied().filter(|&b| sc[b].contains(&k)).collect(); if back.is_empty() { continue }
        loop { let more: Vec<usize> = set.iter().copied().filter(|b| !back.contains(b) && *b != k && sc[*b].iter().any(|t| back.contains(t) && *t != k)).collect(); if more.is_empty() { break } back.extend(more) } back.insert(k);
        let (mut reads, mut wr, mut ok) = (false, 0u16, true); let mut us = vec![];
        for &b in &back { for (i, how) in &v[b].insns { if *how == How::Plain && !matches!(i.flow_control(), FlowControl::Next | FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch | FlowControl::Return) || i.has_rep_prefix() || i.has_repne_prefix() { ok = false }
            for m in f.info(i).used_memory() { if m.base() == R::ESP { continue } if matches!(m.access(), OpAccess::Read | OpAccess::CondRead) { reads = true } else if !matches!(m.access(), OpAccess::NoMemAccess | OpAccess::None) { ok = false } }
            let (r, w, _) = usage(f, i); let (r, w) = (r & !16, w & !16); wr |= w; us.push((r, w)); } }
        if ok && reads && !us.iter().any(|&(r, w)| w != 0 && r & wr != 0) { out.push(k); done.extend(back); }
    }
    out
}
/// Does this text store flags in `q`?
fn sets_flags(t: &str) -> bool { t.match_indices("q.").any(|(p, _)| { let r = &t[p + 2..]; !(r.starts_with("cond(") || r.starts_with("zf()")) }) }

/// The x87 stack while a block runs: every slot that was touched is a local variable of its own, and pushes and pops only move `d`.
/// `flush` puts what changed back into the machine state, before anything else may look at it.
#[derive(Default)] struct Fp { on: bool, /** pushes minus pops since `base` */ d: i32, /** slot relative to the top at `base` -> variable, changed */ map: BTreeMap<i32, (String, bool)>, n: u32, e: u32 }
impl Fp {
    fn base(&mut self, o: &mut String) { if !self.on { self.on = true; self.d = 0; self.map.clear(); self.e += 1; let _ = write!(o, "let tb{}=c.top;", self.e); } }
    fn slot(&self, p: i32) -> String { format!("c.fp[(tb{}+{}&7) as usize]", self.e, p & 7) }
    fn name(&mut self) -> String { self.n += 1; format!("f{}", self.n) }
    fn get(&mut self, o: &mut String, i: u32) -> String { self.base(o); let p = i as i32 - self.d; if let Some(v) = self.map.get(&p) { return v.0.clone() } let v = self.name(); let _ = write!(o, "let {v}={};", self.slot(p)); self.map.insert(p, (v.clone(), false)); v }
    fn put(&mut self, o: &mut String, i: u32, x: &str) { self.base(o); let v = self.name(); let _ = write!(o, "let {v}:f64={x};"); self.map.insert(i as i32 - self.d, (v, true)); }
    fn push(&mut self, o: &mut String, x: &str) { self.base(o); self.d += 1; self.put(o, 0, x) }
    fn drop(&mut self, o: &mut String) { self.base(o); self.map.remove(&-self.d); self.d -= 1 }
    fn pop(&mut self, o: &mut String) -> String { let v = self.get(o, 0); self.drop(o); v }
    fn flush(&mut self, o: &mut String) { if !self.on { return } for (p, (v, ch)) in &self.map { if *ch && *p >= -self.d { let _ = write!(o, "{}={v};", self.slot(*p)); } } if self.d != 0 { let _ = write!(o, "c.top=tb{}+{}&7;", self.e, -self.d & 7); } o.push('\n'); self.on = false }
    /// status word
    fn sw(&self) -> String { if self.on { format!("(c.fcc|(tb{}+{}&7)<<11)", self.e, -self.d & 7) } else { "c.fsw()".into() } }
}

fn is_table(e: &Env, i: &Instruction) -> bool { i.flow_control() == FlowControl::IndirectBranch && e.a.tables.contains_key(&i.ip32()) }
/// Basic blocks of the function at `entry`, that one first. `None` when it has more than `max` instructions.
pub fn discover(a: &Analysis, entry: u32, max: usize) -> Option<Vec<(u32, Vec<Instruction>)>> {
    // does going from the instruction at `f` to `t` leave the function?
    let tail = |f: u32, t: u32| t != entry && a.strong.contains(&t) && !a.inner.contains(&(f, t));
    let mut starts = BTreeSet::from([entry]); let mut work = vec![entry]; let mut reached = BTreeSet::new();
    while let Some(mut va) = work.pop() {
        loop {
            if !reached.insert(va) { break } if reached.len() > max { return None }
            let Some(i) = a.insns.get(&va) else { break }; let next = i.next_ip32();
            let mut add = |t: u32| if !tail(va, t) && starts.insert(t) { work.push(t) };
            match i.flow_control() { FlowControl::ConditionalBranch => { add(i.near_branch32()); add(next); break } FlowControl::UnconditionalBranch => { add(i.near_branch32()); break } FlowControl::IndirectBranch => { if let Some(v) = a.tables.get(&va) { for &t in v { if t != 0 { add(t) } } } break } FlowControl::Return | FlowControl::Exception | FlowControl::Interrupt => break, _ => {} }
            if a.dead.contains(&va) { break } if tail(va, next) { break } if a.strong.contains(&next) { starts.insert(next); }
            va = next;
        }
    }
    Some(std::iter::once(entry).chain(starts.iter().copied().filter(|&x| x != entry)).map(|st| { let mut v = vec![]; let mut va = st; loop { let Some(i) = a.insns.get(&va) else { break }; v.push(*i); if !matches!(i.flow_control(), FlowControl::Next | FlowControl::Call | FlowControl::IndirectCall) || a.dead.contains(&va) { break } let f = va; va = i.next_ip32(); if starts.contains(&va) || tail(f, va) { break } } (st, v) }).collect())
}

/// Functions small and simple enough to be built into their callers, with their size: no calls except to functions of the same kind, no jumps
/// out, nothing unusual with the stack pointer.
pub fn small(a: &Analysis, known: &BTreeSet<u32>, host: &BTreeMap<u32, String>) -> BTreeMap<u32, usize> {
    const MOST: usize = 40;
    fn size(a: &Analysis, known: &BTreeSet<u32>, host: &BTreeMap<u32, String>, f: u32, memo: &mut BTreeMap<u32, Option<usize>>, depth: u32) -> Option<usize> {
        if let Some(r) = memo.get(&f) { return *r } if depth > 4 || !known.contains(&f) { return None } memo.insert(f, None); // recursive ones stay out
        let parts = discover(a, f, MOST)?; let mut n = 0; let mut ret = false;
        for (_, v) in &parts {
            let l = v.last()?; if matches!(l.flow_control(), FlowControl::Next | FlowControl::Call | FlowControl::IndirectCall) && !parts.iter().any(|p| p.0 == l.next_ip32()) { return None }
            for i in v {
                n += 1; if i.segment_prefix() == R::FS { return None }
                match i.flow_control() {
                    FlowControl::Next => { if i.op_count() > 0 && i.op0_kind() == OpKind::Register && gpr(i.op0_register()).0 == 4 && !matches!(i.mnemonic(), M::Push | M::Cmp | M::Test) && !(matches!(i.mnemonic(), M::Add | M::Sub) && is_imm(i.op1_kind())) && !(i.mnemonic() == M::Mov && i.op1_register() == R::EBP) || i.mnemonic() == M::Xchg && i.op1_register() == R::ESP { return None } }
                    FlowControl::Return => ret = true,
                    FlowControl::ConditionalBranch => { if !parts.iter().any(|p| p.0 == i.near_branch32()) || !parts.iter().any(|p| p.0 == i.next_ip32()) { return None } }
                    FlowControl::UnconditionalBranch => { if !parts.iter().any(|p| p.0 == i.near_branch32()) { return None } }
                    FlowControl::Call => n += size(a, known, host, i.near_branch32(), memo, depth + 1)?,
                    FlowControl::IndirectCall if inline(host, i).is_some() => n += 3,
                    _ => return None,
                }
            }
        }
        if !ret || n > MOST { return None } memo.insert(f, Some(n)); Some(n)
    }
    let mut memo = BTreeMap::new(); for &f in known { size(a, known, host, f, &mut memo, 0); } memo.into_iter().filter_map(|(k, v)| Some((k, v?))).collect()
}

/// `In`: a call whose target is built in here; `Out`: its return.
#[derive(Clone, Copy, PartialEq)] enum How { Plain, In, Out }
/// `ctx`: the function the last instruction belongs to; `next`: where that one goes on without a jump.
#[derive(Default)] struct Blk { insns: Vec<(Instruction, How)>, ctx: usize, next: u32, broken: bool, goto: Option<usize>, out: u8 }
/// One function, or one copy of a small function built in: its blocks by address and the block after the call.
struct Ctx { idx: BTreeMap<u32, usize>, ret: usize }
struct Build<'a> { e: &'a Env<'a>, bl: Vec<Blk>, ctx: Vec<Ctx>, room: usize }
impl Build<'_> {
    fn block(&mut self) -> usize { self.bl.push(Blk::default()); self.bl.len() - 1 }
    /// Adds a function that returns to block `ret`. With `open`, the first block is given back, for the calling block to go on with.
    fn add(&mut self, parts: Vec<(u32, Vec<Instruction>)>, ret: usize, open: bool) -> (usize, Option<(u32, Vec<Instruction>)>) {
        let x = self.ctx.len(); let mut idx = BTreeMap::new(); let first = parts[0].0;
        let open = open && !parts.iter().any(|p| p.1.last().is_some_and(|l| matches!(l.flow_control(), FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch) && l.near_branch32() == first || matches!(l.flow_control(), FlowControl::Next | FlowControl::Call | FlowControl::ConditionalBranch) && l.next_ip32() == first));
        for (n, p) in parts.iter().enumerate() { if n > 0 || !open { let b = self.block(); idx.insert(p.0, b); } }
        self.ctx.push(Ctx { idx, ret }); let mut it = parts.into_iter(); let head = if open { it.next() } else { None };
        for (st, v) in it { let mut cur = self.ctx[x].idx[&st]; let mut o = vec![]; self.run(st, &v, x, &mut cur, &mut o); self.close(cur, o, x, st, &v) } (x, head)
    }
    fn close(&mut self, b: usize, insns: Vec<(Instruction, How)>, ctx: usize, st: u32, v: &[Instruction]) { self.bl[b] = Blk { insns, ctx, next: v.last().map_or(st, |l| l.next_ip32()), broken: v.is_empty(), goto: None, out: 0 } }
    /// Instructions of one block into block `cur`, small functions included. Leaves the last piece open in `cur` and `o`.
    fn run(&mut self, _st: u32, v: &[Instruction], x: usize, cur: &mut usize, o: &mut Vec<(Instruction, How)>) {
        for i in v {
            let t = if i.flow_control() == FlowControl::Call { self.e.small.get(&i.near_branch32()).copied().filter(|n| *n <= self.room) } else { None };
            let Some(size) = t else { o.push((*i, How::Plain)); continue };
            self.room -= size; let parts = discover(self.e.a, i.near_branch32(), usize::MAX).unwrap(); o.push((*i, How::In));
            if parts.len() == 1 { let w = &parts[0].1; self.run(parts[0].0, &w[..w.len() - 1], x, cur, o); o.push((w[w.len() - 1], How::Out)); continue }
            let first = parts[0].0; let after = self.block(); let (y, head) = self.add(parts, after, true);
            match head { Some((st, w)) => { self.run(st, &w, y, cur, o); self.close(*cur, std::mem::take(o), y, st, &w) } None => { let g = self.ctx[y].idx[&first]; self.bl[*cur] = Blk { insns: std::mem::take(o), ctx: y, goto: Some(g), ..Blk::default() } } }
            *cur = after;
        }
    }
}

pub fn function(e: &Env, entry: u32) -> Option<Out> {
    let a = e.a; if !a.insns.contains_key(&entry) { return None }
    let parts = discover(a, entry, usize::MAX)?; let n = parts.iter().map(|p| p.1.len()).sum::<usize>(); let mut bu = Build { e, bl: vec![], ctx: vec![], room: 300 + 4 * n }; bu.add(parts, usize::MAX, false); let Build { mut bl, ctx, .. } = bu;
    // liveness of flags
    let base = if e.conservative { ALL } else { 0 };
    // flags wanted by code outside this function that a branch or fall-through reaches
    fn wants(a: &Analysis, t: u32, base: u8, depth: u32) -> u8 { let (mut left, mut w, mut va) = (ALL, 0, t); for _ in 0..24 { let Some(i) = a.insns.get(&va) else { return w | left }; let (u, d) = flag_effect(i); w |= u & left; left &= !d; if left == 0 { return w } match i.flow_control() { FlowControl::Call | FlowControl::IndirectCall | FlowControl::Return => return w | left & base, FlowControl::UnconditionalBranch => { va = i.near_branch32(); continue } FlowControl::ConditionalBranch => { if depth == 0 { return w | left } return w | left & (wants(a, i.near_branch32(), base, depth - 1) | wants(a, i.next_ip32(), base, depth - 1)) } FlowControl::Next => {} _ => return w | left } va = i.next_ip32() } w | left }
    // (following blocks, addresses outside this function, flags live at the end when nothing follows)
    let ends = |b: &Blk| -> (Vec<usize>, Vec<u32>, u8) {
        if let Some(g) = b.goto { return (vec![g], vec![], 0) } if b.broken { return (vec![], vec![], ALL) }
        let x = &ctx[b.ctx]; let l = b.insns.last().filter(|l| l.1 == How::Plain).map(|l| l.0); let flow = l.map_or(FlowControl::Next, |l| l.flow_control());
        let (v, rest): (Vec<u32>, u8) = match flow { FlowControl::ConditionalBranch => (vec![l.unwrap().near_branch32(), b.next], base), FlowControl::UnconditionalBranch => (vec![l.unwrap().near_branch32()], base), FlowControl::IndirectBranch => (a.tables.get(&l.unwrap().ip32()).map(|v| v.iter().copied().filter(|t| *t != 0).collect()).unwrap_or_default(), base), FlowControl::Return => { if x.ret != usize::MAX { return (vec![x.ret], vec![], 0) } (vec![], base) } FlowControl::Exception | FlowControl::Interrupt => (vec![], 0), _ => (vec![b.next], 0) };
        (v.iter().filter_map(|t| x.idx.get(t).copied()).collect(), v.iter().copied().filter(|t| !x.idx.contains_key(t)).collect(), rest)
    };
    let sc: Vec<_> = bl.iter().map(ends).collect(); let ex: Vec<u8> = sc.iter().map(|s| s.1.iter().fold(0, |m, &t| m | wants(a, t, base, 5))).collect();
    let call = |i: &(Instruction, How)| i.1 == How::Plain && matches!(i.0.flow_control(), FlowControl::Call | FlowControl::IndirectCall) && inline(e.host, &i.0).is_none();
    let mut live_in = vec![0u8; bl.len()]; let mut ch = true;
    while ch { ch = false; for k in (0..bl.len()).rev() { let out = sc[k].0.iter().fold(if sc[k].0.is_empty() { sc[k].2 } else { 0 } | ex[k], |m, &t| m | live_in[t]); bl[k].out = out; let mut l = out; for i in bl[k].insns.iter().rev() { if call(i) { l = base } let (u, d) = flag_effect(&i.0); l = l & !d | u; } if l != live_in[k] { live_in[k] = l; ch = true } } }
    // emission
    KNOWN.with(|k| k.set(e.known)); let mut calls = BTreeSet::new(); let mut n = 0; let mut blocks = vec![]; let mut fp = Fp::default(); let mut info = InstructionInfoFactory::new();
    let kind = |t: u32| if wants(a, t, base, 5) != 0 { 'T' } else { 't' };
    for b in &bl {
        n += b.insns.len(); let mut o = String::new(); let m = b.insns.len(); let Ctx { idx, ret } = &ctx[b.ctx];
        let mut live = vec![0u8; m + 1]; live[m] = b.out; for k in (0..m).rev() { let i = &b.insns[k]; let mut l = live[k + 1]; if call(i) { l = base } let (u, d) = flag_effect(&i.0); live[k] = l & !d | u; }
        let mut cur: Option<Fl> = None; let mut term = b.goto.map(Term::Goto);
        for k in 0..m {
            let (i, how) = &b.insns[k]; let lv = live[k + 1];
            // can every reader of this instruction's flags be answered from its operands?
            let mut plan = |f: Fl, own: u8| -> bool { if lv & own == 0 { return false } let mut left = own; for j in k + 1..m { let q = &b.insns[j].0; let (u, d) = flag_effect(q); if call(&b.insns[j]) && base != 0 { return true } if u & left != 0 { let n = cc(q); if n > 15 || (u & !left) != 0 || fuse(&f, n).is_none() { return true } } if d == 0 && may_write(q) & left & live[j + 1] != 0 { return true } if d & left != 0 && left & !d & live[j + 1] != 0 { return true } left &= !d; if left == 0 { break } } if left & b.out != 0 { return true } cur = Some(f); false };
            // other threads must see these as one step
            let hold = i.has_lock_prefix() || i.mnemonic() == M::Xchg && i.op0_kind() == OpKind::Memory;
            let (rd, mut wr, mut kill) = usage(&mut info, i); let own = inline(e.host, i).is_some(); if own { wr |= 1; kill |= 1 } let at = o.len(); let _ = write!(o, "\u{1}R{rd:03x}"); if *how == How::Plain && i.flow_control() != FlowControl::Next && !own { fp.flush(&mut o) } if hold { o.push_str("busy(1);") }
            match how {
                How::In => { let _ = writeln!(o, "sp-=4;sto(sp,{:#x});", i.next_ip32()); }
                How::Out => { let _ = writeln!(o, "sp+={};", 4 + if i.op_count() > 0 { i.immediate16() } else { 0 }); }
                How::Plain if i.flow_control() == FlowControl::Return && *ret != usize::MAX => { let _ = writeln!(o, "sp+={};", 4 + if i.op_count() > 0 { i.immediate16() } else { 0 }); term = Some(Term::Goto(*ret)) }
                How::Plain => if let Some(t) = instr(e, i, k, lv, &mut plan, &mut o, &mut calls, idx, &kind, &mut fp) { term = Some(t) }
            }
            if hold { o.push_str("busy(0);\n") }
            let d = flag_effect(i).1 | may_write(i);
            if cc(i) < 16 { let nn = cc(i); let cnd = cur.as_ref().and_then(|f| fuse(f, nn)).unwrap_or_else(|| format!("q.cond({nn})"));
                if i.flow_control() == FlowControl::ConditionalBranch { let (t, f) = (i.near_branch32(), i.next_ip32()); term = Some(cbr(cnd, t, f, idx, &mut o, &mut calls, &kind)) }
                else if i.op_count() == 1 { let _ = writeln!(o, "{}", set(i, 0, &format!("({cnd}) as u32"))); } else { let _ = writeln!(o, "if {cnd}{{{}}}", set(i, 0, &get(i, 1))); } }
            else if d != 0 && lv & d != 0 && !CUR_KEEP.with(|x| x.replace(false)) { cur = None }
            let fl = if sets_flags(&o[at..]) { FLG } else { 0 }; if !o[at..].contains("\u{1}L") && wr | fl != 0 { let _ = write!(o, "\u{1}W{:03x}\u{1}K{kill:03x}", wr | fl); }
        }
        fp.flush(&mut o);
        let t = match term { Some(t) => t, None if !b.broken && idx.contains_key(&b.next) => Term::Goto(idx[&b.next]), None => { let _ = write!(o, "{}", go(b.next, &mut calls, kind(b.next))); Term::End } };
        blocks.push(Block { body: o, term: t });
    }
    { let sc: Vec<Vec<usize>> = blocks.iter().map(|b| succ(&b.term)).collect(); for k in waits(&bl, &sc, &mut info) { blocks[k].body.insert_str(0, "core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);\n"); eprintln!("wait loop at {:x} in {entry:x}", bl[k].insns[0].0.ip32()); } }
    // which registers have changed, which are needed
    let cons = e.conservative; let sc: Vec<Vec<usize>> = blocks.iter().map(|b| succ(&b.term)).collect(); let its: Vec<Vec<It>> = blocks.iter().map(|b| items(&b.body)).collect();
    let mut din = vec![0u16; blocks.len()]; let mut ch = true; while ch { ch = false; for k in 0..blocks.len() { let d = after(&its[k], din[k]); for &t in &sc[k] { if din[t] | d != din[t] { din[t] |= d; ch = true } } } }
    let mut lin = vec![0u16; blocks.len()]; let mut needed: Vec<BTreeMap<usize, u16>> = vec![BTreeMap::new(); blocks.len()]; ch = true;
    while ch { ch = false; for k in (0..blocks.len()).rev() { let mut out = sc[k].iter().fold(0, |m, &t| m | lin[t]); if matches!(blocks[k].term, Term::Switch(..)) { out |= after(&its[k], din[k]) & 0xff | regs_of(&blocks[k].term) } let nd = &mut needed[k]; let l = before(&its[k], din[k], cons, out, |n, m| { nd.insert(n, m); }); if l != lin[k] { lin[k] = l; ch = true } } }
    let done: Vec<Block> = blocks.iter().enumerate().map(|(k, b)| Block { body: expand(&its[k], din[k], cons, &needed[k]), term: match &b.term { Term::Goto(x) => Term::Goto(*x), Term::If(c, x, y) => Term::If(c.clone(), *x, *y), Term::Switch(r, v, d) => Term::Switch(r.clone(), v.clone(), expand(&items(d), after(&its[k], din[k]), cons, &BTreeMap::new())), Term::End => Term::End } }).collect();
    let body = structure(&done); let mut top = String::new();
    for r in 0..8 { if r == 4 { continue } let _ = if lin[0] >> r & 1 != 0 { write!(top, "let mut {}=c.r[{r}];", RN[r]) } else { write!(top, "let mut {}=0u32;", RN[r]) }; }
    let _ = write!(top, "let e0=c.r[4];let mut sp=hp(e0);let mut q={};", if cons || live_in[0] != 0 { "Fl::get(c)" } else { "Fl::NONE" });
    Some(Out { code: format!("#[no_mangle] pub unsafe extern \"C\" fn f_{entry:x}(c:&mut Cpu){{{top}\n{body}}}\n"), calls, insns: n })
}
/// Registers read by the operand of a jump table's default branch.
fn regs_of(t: &Term) -> u16 { let Term::Switch(e, _, d) = t else { return 0 }; (0..8).filter(|&r| e.contains(RN[r]) || d.contains(RN[r])).fold(0, |m, r| m | 1 << r) }
/// Instructions left to the interpreter, by kind.
pub static SLOW: std::sync::Mutex<BTreeMap<String, usize>> = std::sync::Mutex::new(BTreeMap::new());
thread_local! { static CUR_KEEP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
thread_local! { static KNOWN: std::cell::Cell<*const BTreeSet<u32>> = const { std::cell::Cell::new(std::ptr::null()) }; }
fn go(t: u32, calls: &mut BTreeSet<u32>, k: char) -> String { if !KNOWN.with(|k| unsafe { (*k.get()).contains(&t) }) { return format!("\u{1}STreturn c.jump({t:#x});") } calls.insert(t); format!("\u{1}S{k}return f_{t:x}(c);") }
fn cbr(cnd: String, t: u32, f: u32, idx: &BTreeMap<u32, usize>, o: &mut String, calls: &mut BTreeSet<u32>, kind: &dyn Fn(u32) -> char) -> Term {
    match (idx.get(&t), idx.get(&f)) { (Some(&a), Some(&b)) => if a == b { Term::Goto(a) } else { Term::If(cnd, a, b) }, (None, Some(&b)) => { let _ = write!(o, "if {cnd}{{{}}}\n", go(t, calls, kind(t))); Term::Goto(b) } (Some(&a), None) => { let _ = write!(o, "if !({cnd}){{{}}}\n", go(f, calls, kind(f))); Term::Goto(a) } _ => { let _ = write!(o, "if {cnd}{{{}}}\n{}", go(t, calls, kind(t)), go(f, calls, kind(f))); Term::End } }
}
#[allow(clippy::too_many_arguments)]
fn instr(e: &Env, i: &Instruction, k: usize, lv: u8, plan: &mut dyn FnMut(Fl, u8) -> bool, o: &mut String, calls: &mut BTreeSet<u32>, idx: &BTreeMap<u32, usize>, kind: &dyn Fn(u32) -> char, fp: &mut Fp) -> Option<Term> {
    let ip = i.ip32(); let next = i.next_ip32();
    macro_rules! w { ($($t:tt)*) => { let _ = writeln!(o, $($t)*); } }
    // decide between fused flags (keep operands in locals) and stored flags
    let mut fl = |f: Fl, own: u8| -> bool { let spill = plan(f, own); if !spill && lv & own != 0 { CUR_KEEP.with(|x| x.set(true)) } spill };
    match i.flow_control() {
        FlowControl::Call => { let t = i.near_branch32(); w!("sp-=4;sto(sp,{next:#x});\u{1}Sc{}", if e.known.contains(&t) && !e.hooks.contains(&t) { calls.insert(t); format!("f_{t:x}(c);") } else { format!("c.jump({t:#x});") }); w!("if c.eip!={next:#x}&&!c.landed({next:#x},e0){{return}}\u{1}Lc"); return None }
        FlowControl::IndirectCall => {
            if let Some(t) = inline(e.host, i) { w!("{t}"); return None }
            if i.op0_kind() == OpKind::Memory && i.memory_base() == R::None && i.memory_index() == R::None { if let Some(&t) = e.imports.get(&i.memory_displacement32()) { calls.insert(t); w!("sp-=4;sto(sp,{next:#x});\u{1}Scf_{t:x}(c);if c.eip!={next:#x}&&!c.landed({next:#x},e0){{return}}\u{1}Lc"); return None } }
            w!("let t{k}={};sp-=4;sto(sp,{next:#x});\u{1}Scc.jump(t{k});if c.eip!={next:#x}&&!c.landed({next:#x},e0){{return}}\u{1}Lc", get(i, 0)); return None }
        FlowControl::Return => { w!("c.eip=lod(sp);sp+={};\u{1}Srreturn;", 4 + if i.op_count() > 0 { i.immediate16() } else { 0 }); return Some(Term::End) }
        FlowControl::UnconditionalBranch => { let t = i.near_branch32(); return Some(match idx.get(&t) { Some(&b) => Term::Goto(b), None => { w!("{}", go(t, calls, kind(t))); Term::End } }) }
        FlowControl::ConditionalBranch if cc(i) > 15 => { let cnd = match i.mnemonic() { M::Jecxz => "cx==0", M::Loop => "{cx-=1;cx!=0}", M::Loope => "{cx-=1;cx!=0&&q.zf()}", M::Loopne => "{cx-=1;cx!=0&&!q.zf()}", _ => "cx&0xffff==0" }; return Some(cbr(cnd.into(), i.near_branch32(), next, idx, o, calls, kind)) }
        FlowControl::ConditionalBranch => return None,
        FlowControl::IndirectBranch => {
            if is_table(e, i) { let v = &e.a.tables[&ip]; let mut g: BTreeMap<usize, Vec<u32>> = BTreeMap::new(); for (n, t) in v.iter().enumerate() { if let Some(&b) = idx.get(t) { g.entry(b).or_default().push(n as u32) } } if !g.is_empty() { return Some(Term::Switch(reg(i.memory_index()), g.into_iter().map(|(b, k)| (k, b)).collect(), format!("let t={};\u{1}STreturn c.jump(t);", get(i, 0)))) } }
            if i.op0_kind() == OpKind::Memory && i.memory_base() == R::None && i.memory_index() == R::None { if let Some(&t) = e.imports.get(&i.memory_displacement32()) { w!("{}", go(t, calls, if e.conservative { 'T' } else { 't' })); return Some(Term::End) } }
            w!("let t{k}={};\u{1}STreturn c.jump_ind(t{k},e0);", get(i, 0)); return Some(Term::End)
        }
        FlowControl::Interrupt | FlowControl::Exception | FlowControl::XbeginXabortXend => { w!("\u{1}Ssunsupported(c,{ip:#x},\"{i}\");"); return Some(Term::End) }
        FlowControl::Next => {}
    }
    if cc(i) < 16 { return None }
    let wd = if i.op_count() > 0 { width(i, 0) } else { 32 };
    let rmw = |v: &str| set(i, 0, v);
    match i.mnemonic() {
        M::Mov => { w!("{}", set(i, 0, &get(i, 1))); }
        M::Movzx => { w!("{}", set(i, 0, &get(i, 1))); }
        M::Movsx => { let f = if width(i, 1) == 8 { "i8" } else { "i16" }; w!("{}", set(i, 0, &format!("({} as {f} as i32 as u32)", get(i, 1)))); }
        M::Lea => { if i.op0_register() == R::ESP && i.memory_base() == R::ESP && terms(i).len() == 1 { w!("sp={};", ha(i)); } else { w!("{}", set(i, 0, &format!("({})", ea(i)))); } }
        M::Push if wd == 32 || is_imm(i.op0_kind()) => { let v = if is_imm(i.op0_kind()) { hx(i.immediate(0) as u32) } else { get(i, 0) }; w!("let v{k}={v};sp-=4;sto(sp,v{k});"); }
        M::Pop if wd == 32 => { if i.op0_kind() == OpKind::Register && gpr(i.op0_register()).0 == 99 { w!("sp+=4;"); } else if i.op0_register() == R::ESP { w!("sp=hp(lod(sp));"); } else { w!("let v{k}=lod(sp);sp+=4;{}", set(i, 0, &format!("v{k}"))); } }
        M::Xor | M::Sub if i.op0_kind() == OpKind::Register && i.op1_kind() == OpKind::Register && i.op0_register() == i.op1_register() => { w!("let r{k}=0u32;{}", rmw("0")); if fl(Fl::Logic(format!("r{k}"), wd), ALL) { w!("q.logic(0,{wd});"); } }
        M::And | M::Or | M::Xor | M::Test => { let op = match i.mnemonic() { M::Or => "|", M::Xor => "^", _ => "&" }; let test = i.mnemonic() == M::Test; let same = test && i.op0_kind() == OpKind::Register && i.op1_kind() == OpKind::Register && i.op0_register() == i.op1_register(); if test && lv == 0 { return None } w!("let r{k}={};", if same { get(i, 0) } else { format!("{}{op}{}", get(i, 0), get(i, 1)) }); if !test { w!("{}", rmw(&format!("r{k}"))); } if fl(Fl::Logic(format!("r{k}"), wd), ALL) { w!("q.logic(r{k},{wd});"); } }
        M::Cmp => { if lv == 0 { return None } w!("let a{k}={};let b{k}={};", get(i, 0), get(i, 1)); if fl(Fl::Sub(format!("a{k}"), format!("b{k}"), wd), ALL) { w!("q.sub(a{k},b{k},{wd});"); } }
        M::Sub | M::Add if lv == 0 && i.op0_register() == R::ESP && is_imm(i.op1_kind()) => { let d = i.immediate(1) as i32 * if i.mnemonic() == M::Sub { -1 } else { 1 }; if d < 0 { w!("sp-={};", d.unsigned_abs()); } else { w!("sp+={d};"); } }
        M::Sub => { if lv == 0 && wd == 32 { w!("{}", rmw(&format!("{}-{}", get(i, 0), get(i, 1)))); return None } w!("let a{k}={};let b{k}={};", get(i, 0), get(i, 1)); if fl(Fl::Sub(format!("a{k}"), format!("b{k}"), wd), ALL) { w!("let r{k}=q.sub(a{k},b{k},{wd});{}", rmw(&format!("r{k}"))); } else { w!("{}", rmw(&if wd == 32 { format!("a{k}-b{k}") } else { format!("(a{k}-b{k})") })); } }
        M::Add => { if lv == 0 && wd == 32 { w!("{}", rmw(&format!("{}+{}", get(i, 0), get(i, 1)))); return None } let mk = if wd == 32 { String::new() } else { format!("&{:#x}", (1u32 << wd) - 1) }; w!("let a{k}={};let b{k}={};", get(i, 0), get(i, 1)); if fl(Fl::Add(format!("r{k}"), format!("a{k}"), wd), ALL) { w!("let r{k}=q.add(a{k},b{k},{wd});"); } else { w!("let r{k}=(a{k}+b{k}){mk};"); } w!("{}", rmw(&format!("r{k}"))); }
        M::Inc | M::Dec => { let inc = i.mnemonic() == M::Inc; let op = if inc { "+" } else { "-" }; if lv & !C == 0 && wd == 32 { w!("{}", rmw(&format!("{}{op}1", get(i, 0)))); return None } let mk = if wd == 32 { String::new() } else { format!("&{:#x}", (1u32 << wd) - 1) }; w!("let a{k}={};", get(i, 0)); if fl(Fl::Res(format!("r{k}"), wd), ALL & !C) { w!("let r{k}=q.{}(a{k},{wd});", if inc { "inc" } else { "dec" }); } else { w!("let r{k}=(a{k}{op}1){mk};"); } w!("{}", rmw(&format!("r{k}"))); }
        M::Neg => { w!("let a{k}={};", get(i, 0)); if fl(Fl::Sub("0u32".into(), format!("a{k}"), wd), ALL) { w!("let r{k}=q.neg(a{k},{wd});{}", rmw(&format!("r{k}"))); } else { w!("{}", rmw(&format!("0u32.wrapping_sub(a{k})"))); } }
        M::Not => { w!("{}", rmw(&format!("!{}", get(i, 0)))); }
        M::Adc | M::Sbb => { w!("let a{k}={};let b{k}={};let r{k}=q.{}(a{k},b{k},{wd});{}", get(i, 0), get(i, 1), if i.mnemonic() == M::Adc { "adc" } else { "sbb" }, rmw(&format!("r{k}"))); }
        M::Shl | M::Sal | M::Shr | M::Sar => {
            let f = match i.mnemonic() { M::Shr => "shr", M::Sar => "sar", _ => "shl" }; let imm = i.op_count() < 2 || is_imm(i.op1_kind()); let cnt = if i.op_count() < 2 { 1 } else if imm { i.immediate(1) as u32 & 31 } else { 0 };
            if imm && cnt == 0 { return None } w!("let a{k}={};", get(i, 0));
            if imm { let ex = match (f, wd) { ("shl", 32) => format!("a{k}<<{cnt}"), ("shl", _) => format!("a{k}<<{cnt}&{:#x}", (1u32 << wd) - 1), ("shr", _) => format!("a{k}>>{cnt}"), (_, 32) => format!("(a{k} as i32>>{cnt}) as u32"), (_, 16) => format!("(a{k} as i16 as i32>>{cnt}) as u32&0xffff"), _ => format!("(a{k} as i8 as i32>>{cnt}) as u32&0xff") }; if lv == 0 || !fl(Fl::Res(format!("r{k}"), wd), ALL) { w!("let r{k}={ex};"); } else { w!("let r{k}=q.{f}(a{k},{cnt},{wd});"); } }
            else if lv == 0 && wd == 32 { let sh = "(cx&31)"; match f { "shl" => { w!("let r{k}=a{k}<<{sh};"); } "shr" => { w!("let r{k}=a{k}>>{sh};"); } _ => { w!("let r{k}=(a{k} as i32>>{sh}) as u32;"); } } }
            else { w!("let n{k}={};let r{k}=q.{f}(a{k},n{k},{wd});", get(i, 1)); }
            w!("{}", rmw(&format!("r{k}")));
        }
        M::Rol | M::Ror | M::Rcl | M::Rcr => { let f = format!("{:?}", i.mnemonic()).to_lowercase(); let n = if i.op_count() < 2 { "1".into() } else { get(i, 1) }; w!("let a{k}={};let n{k}={n};let r{k}=q.{f}(a{k},n{k},{wd});{}", get(i, 0), rmw(&format!("r{k}"))); }
        M::Shld | M::Shrd => { let f = if i.mnemonic() == M::Shld { "shld" } else { "shrd" }; w!("let a{k}={};let b{k}={};let n{k}={};let r{k}=q.{f}(a{k},b{k},n{k});{}", get(i, 0), get(i, 1), get(i, 2), rmw(&format!("r{k}"))); }
        M::Imul if i.op_count() > 1 => { let n = i.op_count(); if lv == 0 && wd == 32 { w!("{}", rmw(&format!("{}*{}", get(i, n - 2), get(i, n - 1)))); } else { w!("let a{k}={};let b{k}={};let r{k}=q.imul(a{k},b{k},{wd});{}", get(i, n - 2), get(i, n - 1), rmw(&format!("r{k}"))); } }
        M::Imul | M::Mul => { let sg = i.mnemonic() == M::Imul; w!("let b{k}={};", get(i, 0)); if wd == 32 { w!("let t{k}={};ax=t{k} as u32;dx=(t{k}>>32) as u32;", if sg { format!("(ax as i32 as i64*b{k} as i32 as i64) as u64") } else { format!("ax as u64*b{k} as u64") }); if lv != 0 { w!("q.mulf(t{k},{sg});"); } } else { w!("\u{1}Ssc.mul1(b{k},{wd},{sg});\u{1}Ls"); } }
        M::Div | M::Idiv => { let sg = i.mnemonic() == M::Idiv; w!("let b{k}={};if b{k}==0{{\u{1}Ssdiv_zero_at(c,{ip:#x})}}", get(i, 0)); if wd != 32 { w!("\u{1}Ssc.div1(b{k},{wd},{sg});\u{1}Ls"); } else if sg { w!("let n{k}=((dx as u64)<<32|ax as u64) as i64;let d{k}=b{k} as i32 as i64;ax=n{k}.wrapping_div(d{k}) as u32;dx=n{k}.wrapping_rem(d{k}) as u32;"); } else { w!("let n{k}=(dx as u64)<<32|ax as u64;ax=(n{k}/b{k} as u64) as u32;dx=(n{k}%b{k} as u64) as u32;"); } }
        M::Cdq => { w!("dx=(ax as i32>>31) as u32;"); } M::Cwde => { w!("ax=ax as i16 as i32 as u32;"); }
        M::Xchg => { w!("let a{k}={};let b{k}={};{}{}", get(i, 0), get(i, 1), if i.op0_kind() == OpKind::Memory { set(i, 0, &format!("b{k}")) } else { String::new() }, set(i, 1, &format!("a{k}"))); if i.op0_kind() != OpKind::Memory { w!("{}", set(i, 0, &format!("b{k}"))); } }
        M::Leave => { w!("sp=hp(bp);bp=lod(sp);sp+=4;"); }
        M::Nop | M::Wait | M::Emms | M::Femms | M::Fnclex | M::Ffree => {}
        M::Cld => { w!("c.df=0;"); } M::Std => { w!("c.df=1;"); } M::Clc => { w!("q.cf=0;"); } M::Stc => { w!("q.cf=1;"); }
        M::Sahf => { w!("q.set_ah_flags(ax>>8&0xff);"); }
        M::Movsb | M::Movsw | M::Movsd | M::Stosb | M::Stosw | M::Stosd if i.mnemonic() != M::Movsd || i.code() == Code::Movsd_m32_m32 => { let mv = matches!(i.mnemonic(), M::Movsb | M::Movsw | M::Movsd); let z = match i.mnemonic() { M::Movsb | M::Stosb => 1, M::Movsw | M::Stosw => 2, _ => 4 }; let rep = i.has_rep_prefix() || i.has_repne_prefix(); match (rep, mv) { (true, true) => { w!("(cx,si,di)=rep_movs(c.df,cx,si,di,{z});"); } (true, false) => { w!("di=rep_stos(c.df,cx,ax,di,{z});cx=0;"); } (_, true) => { w!("movs1(c.df,&mut si,&mut di,{z});"); } _ => { w!("stos1(c.df,ax,&mut di,{z});"); } } }
        M::Cmpsb | M::Cmpsw | M::Cmpsd | M::Scasb | M::Scasw | M::Scasd if i.mnemonic() != M::Cmpsd || i.code() == Code::Cmpsd_m32_m32 => { let z = match i.mnemonic() { M::Cmpsb | M::Scasb => 1, M::Cmpsw | M::Scasw => 2, _ => 4 }; let eq = !i.has_repne_prefix(); let rep = i.has_rep_prefix() || i.has_repne_prefix();
            match (rep, matches!(i.mnemonic(), M::Cmpsb | M::Cmpsw | M::Cmpsd)) { (true, true) => { w!("let t{k}=rep_cmps(c.df,cx,si,di,{z},{eq},q);cx=t{k}.0;si=t{k}.1;di=t{k}.2;q.set(t{k}.3);"); } (true, _) => { w!("let t{k}=rep_scas(c.df,cx,ax,di,{z},{eq},q);cx=t{k}.0;di=t{k}.1;q.set(t{k}.2);"); } (_, true) => { w!("q.cmps1(c.df,&mut si,&mut di,{z});"); } _ => { w!("q.scas1(c.df,ax,&mut di,{z});"); } } }
        M::Bswap if wd == 32 => { w!("{}", rmw(&format!("{}.swap_bytes()", get(i, 0)))); }
        M::Bsf | M::Bsr if wd == 32 => { w!("let a{k}={};let b{k}={};let r{k}=q.{}(a{k},b{k});{}", get(i, 0), get(i, 1), if i.mnemonic() == M::Bsf { "bsf" } else { "bsr" }, rmw(&format!("r{k}"))); }
        M::Bt | M::Bts | M::Btr | M::Btc if i.op0_kind() == OpKind::Register || i.op1_kind() != OpKind::Register => { w!("let a{k}={};let n{k}={}&{};q.cf=a{k}>>n{k}&1;", get(i, 0), get(i, 1), wd - 1); match i.mnemonic() { M::Bts => { w!("{}", rmw(&format!("(a{k}|1<<n{k})"))); } M::Btr => { w!("{}", rmw(&format!("(a{k}&!(1<<n{k}))"))); } M::Btc => { w!("{}", rmw(&format!("(a{k}^1<<n{k})"))); } _ => {} } }
        M::Xlatb if i.segment_prefix() != R::FS => { w!("let t{k}=bx+(ax&0xff);ax=insl(ax,*(hp(t{k})as*mut u8) as u32);"); }
        // x87
        M::Fld => { if i.op0_kind() == OpKind::Memory { fp.push(o, &fmem(i)); } else { let v = fp.get(o, sti(i.op0_register())); fp.push(o, &v); } }
        M::Fild => fp.push(o, &fmem(i)),
        M::Fst | M::Fstp => { let pop = i.mnemonic() == M::Fstp;
            if i.op0_kind() == OpKind::Memory { let v = if pop { fp.pop(o) } else { fp.get(o, 0) }; match i.memory_size() { MemorySize::Float32 => { w!("{}.0={v} as f32;", cell("F4", &ha(i))); } MemorySize::Float64 => { w!("{}.0={v};", cell("F8", &ha(i))); } _ => { w!("c.fst80({},{v});", ea(i)); } } }
            else { let d = sti(i.op0_register()); if d != 0 { let v = fp.get(o, 0); fp.put(o, d, &v) } if pop { fp.drop(o) } } }
        M::Fistp | M::Fist => { let bits = i.memory_size().size() as u32 * 8; let v = if i.mnemonic() == M::Fistp { fp.pop(o) } else { fp.get(o, 0) }; w!("let n{k}=c.toi({v},{bits});{}=n{k} as u{bits};", memw(&ha(i), bits)); }
        M::Fld1 => fp.push(o, "1.0"), M::Fldz => fp.push(o, "0.0"), M::Fldpi => fp.push(o, "core::f64::consts::PI"), M::Fldl2e => fp.push(o, "core::f64::consts::LOG2_E"), M::Fldln2 => fp.push(o, "core::f64::consts::LN_2"), M::Fldlg2 => fp.push(o, "core::f64::consts::LOG10_2"), M::Fldl2t => fp.push(o, "core::f64::consts::LOG2_10"),
        M::Fxam => { let v = fp.get(o, 0); w!("c.fcc=fxam({v});"); } M::Fprem | M::Fprem1 => { let (a, b) = (fp.get(o, 0), fp.get(o, 1)); w!("let t{k}=fprem({a},{b},{});c.fcc=t{k}.1;", i.mnemonic() == M::Fprem1); fp.put(o, 0, &format!("t{k}.0")); }
        M::Fadd | M::Fmul | M::Fsub | M::Fsubr | M::Fdiv | M::Fdivr | M::Fiadd | M::Fimul | M::Fisub | M::Fisubr | M::Fidiv | M::Fidivr | M::Faddp | M::Fmulp | M::Fsubp | M::Fsubrp | M::Fdivp | M::Fdivrp => {
            let (op, rev) = match i.mnemonic() { M::Fadd | M::Fiadd | M::Faddp => ("+", false), M::Fmul | M::Fimul | M::Fmulp => ("*", false), M::Fsub | M::Fisub | M::Fsubp => ("-", false), M::Fsubr | M::Fisubr | M::Fsubrp => ("-", true), M::Fdiv | M::Fidiv | M::Fdivp => ("/", false), _ => ("/", true) };
            let pop = matches!(i.mnemonic(), M::Faddp | M::Fmulp | M::Fsubp | M::Fsubrp | M::Fdivp | M::Fdivrp);
            let (d, x) = if i.op0_kind() == OpKind::Memory { (0, fmem(i)) } else { (sti(i.op0_register()), fp.get(o, sti(i.op1_register()))) }; let y = fp.get(o, d);
            fp.put(o, d, &if rev { format!("{x}{op}{y}") } else { format!("{y}{op}{x}") }); if pop { fp.drop(o) } o.push('\n');
        }
        M::Fcom | M::Fucom | M::Ficom | M::Fcomp | M::Fucomp | M::Ficomp | M::Fcompp | M::Fucompp => { let n = i.op_count(); let b = if n > 0 && i.op_kind(n - 1) == OpKind::Memory { fmem(i) } else { fp.get(o, if n > 0 { sti(i.op_register(n - 1)) } else { 1 }) }; let a = fp.get(o, 0); w!("c.fcc=fcc({a},{b});"); for _ in 0..match i.mnemonic() { M::Fcompp | M::Fucompp => 2, M::Fcomp | M::Fucomp | M::Ficomp => 1, _ => 0 } { fp.drop(o) } }
        M::Ftst => { let a = fp.get(o, 0); w!("c.fcc=fcc({a},0.0);"); }
        M::Fnstsw => { let v = fp.sw(); w!("let v{k}={v};{}", set(i, 0, &format!("v{k}"))); } M::Fnstcw => { w!("let v{k}=c.fcw;{}=v{k} as u16;", memw(&ha(i), 16)); } M::Fldcw => { w!("c.fcw={} as u32;", memw(&ha(i), 16)); }
        M::Fchs => { let v = fp.get(o, 0); fp.put(o, 0, &format!("-{v}")) } M::Fabs => { let v = fp.get(o, 0); fp.put(o, 0, &format!("{v}.abs()")) } M::Fsqrt => { let v = fp.get(o, 0); fp.put(o, 0, &format!("{v}.sqrt()")) } M::Frndint => { let v = fp.get(o, 0); fp.put(o, 0, &format!("c.round({v})")) }
        M::Fxch => { let n = if i.op_count() > 1 { sti(i.op1_register()) } else { 1 }; let (a, b) = (fp.get(o, 0), fp.get(o, n)); fp.put(o, 0, &b); fp.put(o, n, &a) }
        M::Fsin | M::Fcos | M::Fsincos | M::Fptan | M::Fpatan | M::Fyl2x | M::F2xm1 | M::Fscale => { fp.flush(o); w!("c.{}();", format!("{:?}", i.mnemonic()).to_lowercase()); }
        // MMX
        M::Movd | M::Movq if is_mm(i.op_register(0)) || (i.op_count() > 1 && is_mm(i.op_register(1))) => { let n = if i.mnemonic() == M::Movd { "&0xffffffff" } else { "" }; w!("let v{k}={}{n};", mget(i, 1)); if i.op0_kind() == OpKind::Register { let r = i.op0_register(); if is_mm(r) { w!("c.mm[{}]=v{k};", r as u32 - R::MM0 as u32); } else { w!("{}", setreg(r, &format!("(v{k} as u32)"))); } } else if i.mnemonic() == M::Movd { w!("{}=v{k} as u32;", memw(&ha(i), 32)); } else { w!("{}=v{k};", memw(&ha(i), 64)); } }
        m if is_mm(i.op_register(0)) && mm_fn(m).is_some() => { let d = i.op0_register() as u32 - R::MM0 as u32; w!("let v{k}=simd::{}(c.mm[{d}],{});c.mm[{d}]=v{k};", mm_fn(m).unwrap().1, mget(i, 1)); }
        _ => { fp.flush(o); *SLOW.lock().unwrap().entry(format!("{:?}{}", i.mnemonic(), if e.conservative { " (conservative)" } else { "" })).or_default() += 1; w!("\u{1}Ssc.slow_step({ip:#x});\u{1}Ls"); }
    }
    None
}
