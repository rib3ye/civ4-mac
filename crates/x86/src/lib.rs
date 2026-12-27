//! 32-bit x86 machine state and instruction helpers. Shared by the generated code and the interpreter.
#![allow(clippy::missing_safety_doc)]
pub mod fpu; pub use fpu::{fprem, fxam};
pub mod simd;

/// Host address of guest address 0. Reserved by the runtime before any guest code runs.
pub const BASE: usize = 0x3000_0000_0000;
/// Value of `eip` while a non-local jump is travelling up the host stack.
pub const UNWIND: u32 = 0xFFFF_FFF1;
pub const EAX: usize = 0; pub const ECX: usize = 1; pub const EDX: usize = 2; pub const EBX: usize = 3;
pub const ESP: usize = 4; pub const EBP: usize = 5; pub const ESI: usize = 6; pub const EDI: usize = 7;

pub type GuestFn = unsafe extern "C" fn(&mut Cpu);

/// 1 while the guest thread whose turn it is runs something that must not be interrupted: a Windows function, or an instruction that is one step for other threads (`lock`, `xchg`). See `rt::gil`.
pub static BUSY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
#[inline(always)] pub fn busy(v: u8) { use std::sync::atomic::{compiler_fence, Ordering::*}; compiler_fence(SeqCst); BUSY.store(v, Relaxed); compiler_fence(SeqCst); }
/// Do not interrupt from here until `busy(the returned value)`.
#[inline(always)] pub fn hold() -> u8 { let b = BUSY.load(std::sync::atomic::Ordering::Relaxed); busy(1); b }

#[repr(C)]
pub struct Cpu {
    pub r: [u32; 8],
    pub eip: u32,
    pub fs: u32,
    // flags, kept as the values they derive from
    pub cf: u32, pub of: u32, /** ZF = (zr == 0) */ pub zr: u32, /** SF = bit 31 */ pub sr: u32, /** PF = parity of low byte */ pub pr: u32,
    pub df: u32,
    pub top: u32, pub fcw: u32, /** C0 C2 C3 in status-word position */ pub fcc: u32,
    pub unw: u32,
    pub fp: [f64; 8],
    pub mm: [u64; 8],
    pub xmm: [u128; 8],
    pub mxcsr: u32,
    pub tid: u32,
    /// address -> function table, two levels (page, offset)
    pub pages: *const *const GuestFn,
    pub trace: u32,
    /// single-step interpreter, for instructions the generator does not translate itself
    pub step: Option<unsafe fn(&mut Cpu, u32)>,
    pub last: [u32; 64], pub lastn: u32,
}

/// Unaligned memory cells, so generated code can use plain loads and stores.
#[repr(C, packed)] #[derive(Clone, Copy)] pub struct P2(pub u16);
#[repr(C, packed)] #[derive(Clone, Copy)] pub struct P4(pub u32);
#[repr(C, packed)] #[derive(Clone, Copy)] pub struct P8(pub u64);
#[repr(C, packed)] #[derive(Clone, Copy)] pub struct F4(pub f32);
#[repr(C, packed)] #[derive(Clone, Copy)] pub struct F8(pub f64);
#[inline(always)] pub fn p<T>(a: u32) -> *mut T { (BASE + a as usize) as *mut T }
#[inline(always)] pub unsafe fn rd8(a: u32) -> u32 { p::<u8>(a).read() as u32 }
#[inline(always)] pub unsafe fn rd16(a: u32) -> u32 { p::<u16>(a).read_unaligned() as u32 }
#[inline(always)] pub unsafe fn rd32(a: u32) -> u32 { p::<u32>(a).read_unaligned() }
#[inline(always)] pub unsafe fn rd64(a: u32) -> u64 { p::<u64>(a).read_unaligned() }
#[inline(always)] pub unsafe fn rd128(a: u32) -> u128 { p::<u128>(a).read_unaligned() }
#[inline(always)] pub unsafe fn wr8(a: u32, v: u32) { p::<u8>(a).write(v as u8) }
#[inline(always)] pub unsafe fn wr16(a: u32, v: u32) { p::<u16>(a).write_unaligned(v as u16) }
#[inline(always)] pub unsafe fn wr32(a: u32, v: u32) { p::<u32>(a).write_unaligned(v) }
#[inline(always)] pub unsafe fn wr64(a: u32, v: u64) { p::<u64>(a).write_unaligned(v) }
#[inline(always)] pub unsafe fn wr128(a: u32, v: u128) { p::<u128>(a).write_unaligned(v) }

/// Host address of guest address `a`. The compiler does not see through it, so constants added to the result stay offsets of the load or store
/// and several fields of one object share one address.
#[cfg(target_arch = "aarch64")] #[inline(always)] pub fn hp(a: u32) -> usize { let o: usize; unsafe { std::arch::asm!("orr {o}, {a}, #0x300000000000", a = in(reg) a as usize, o = lateout(reg) o, options(pure, nomem, nostack, preserves_flags)); } o }
#[cfg(not(target_arch = "aarch64"))] #[inline(always)] pub fn hp(a: u32) -> usize { BASE + a as usize }
#[inline(always)] pub unsafe fn lod(a: usize) -> u32 { (*(a as *mut P4)).0 }
#[inline(always)] pub unsafe fn sto(a: usize, v: u32) { (*(a as *mut P4)).0 = v }
// parts of a register held in a local variable: low byte, second byte, low half
#[inline(always)] pub fn insl(r: u32, v: u32) -> u32 { r & !0xff | v & 0xff }
#[inline(always)] pub fn insh(r: u32, v: u32) -> u32 { r & !0xff00 | (v & 0xff) << 8 }
#[inline(always)] pub fn insw(r: u32, v: u32) -> u32 { r & !0xffff | v & 0xffff }
/// string instructions of compiled code, without and with `rep`; `df` = direction flag, `w` = bytes per element
#[inline(always)] pub unsafe fn movs1(df: u32, si: &mut u32, di: &mut u32, w: u32) { let s = if df != 0 { w.wrapping_neg() } else { w }; Cpu::put(*di, Cpu::ld(*si, w), w); *si = si.wrapping_add(s); *di = di.wrapping_add(s); }
#[inline(always)] pub unsafe fn stos1(df: u32, ax: u32, di: &mut u32, w: u32) { let s = if df != 0 { w.wrapping_neg() } else { w }; Cpu::put(*di, ax, w); *di = di.wrapping_add(s); }
/// returns the new (ecx, esi, edi)
pub unsafe fn rep_movs(df: u32, mut n: u32, mut si: u32, mut di: u32, w: u32) -> (u32, u32, u32) {
    let b = n as usize * w as usize; if b == 0 { return (n, si, di) }
    // forward copies with overlap where the target follows the source must replicate, so only bulk-copy when safe
    if df == 0 && (di <= si || di as u64 >= si as u64 + b as u64) { std::ptr::copy(p::<u8>(si), p::<u8>(di), b); return (0, si.wrapping_add(b as u32), di.wrapping_add(b as u32)) }
    while n != 0 { movs1(df, &mut si, &mut di, w); n -= 1; } (0, si, di)
}
/// returns the new edi; ecx becomes 0
pub unsafe fn rep_stos(df: u32, n: u32, ax: u32, mut di: u32, w: u32) -> u32 { if df == 0 { match w { 4 => { let q = p::<P4>(di); for i in 0..n as usize { (*q.add(i)).0 = ax } } 2 => { let q = p::<P2>(di); for i in 0..n as usize { (*q.add(i)).0 = ax as u16 } } _ => std::ptr::write_bytes(p::<u8>(di), ax as u8, n as usize) } return di.wrapping_add(n.wrapping_mul(w)) } for _ in 0..n { stos1(df, ax, &mut di, w) } di }
/// `repe`/`repne cmps`: returns the new (ecx, esi, edi, flags). The flags are those of the last pair compared.
pub unsafe fn rep_cmps(df: u32, mut n: u32, mut si: u32, mut di: u32, w: u32, eq: bool, mut q: Fl) -> (u32, u32, u32, Fl) {
    if n == 0 { return (n, si, di, q) } let s = if df != 0 { w.wrapping_neg() } else { w };
    loop { let (a, b) = (Cpu::ld(si, w), Cpu::ld(di, w)); si = si.wrapping_add(s); di = di.wrapping_add(s); n -= 1; if n == 0 || (a == b) != eq { q.sub(a, b, w * 8); return (n, si, di, q) } }
}
/// `repe`/`repne scas`: returns the new (ecx, edi, flags)
pub unsafe fn rep_scas(df: u32, mut n: u32, ax: u32, mut di: u32, w: u32, eq: bool, mut q: Fl) -> (u32, u32, Fl) {
    if n == 0 { return (n, di, q) } let s = if df != 0 { w.wrapping_neg() } else { w }; let a = ax & msk(w * 8);
    loop { let b = Cpu::ld(di, w); di = di.wrapping_add(s); n -= 1; if n == 0 || (a == b) != eq { q.sub(a, b, w * 8); return (n, di, q) } }
}
// Windows functions built into compiled code. `busy` makes each one step for the other threads (see BUSY).
#[inline(always)] pub unsafe fn lock_add(p: u32, n: u32) -> u32 { busy(1); let v = rd32(p).wrapping_add(n); wr32(p, v); busy(0); v }
#[inline(always)] pub unsafe fn lock_xadd(p: u32, n: u32) -> u32 { busy(1); let v = rd32(p); wr32(p, v.wrapping_add(n)); busy(0); v }
#[inline(always)] pub unsafe fn lock_xchg(p: u32, n: u32) -> u32 { busy(1); let v = rd32(p); wr32(p, n); busy(0); v }
#[inline(always)] pub unsafe fn lock_cas(p: u32, n: u32, cmp: u32) -> u32 { busy(1); let v = rd32(p); if v == cmp { wr32(p, n) } busy(0); v }
/// Threads waiting for a critical section, and the runtime's functions that wait for one and that wake them.
pub static CS_WAIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); pub static mut CS_SLOW: Option<unsafe fn(&Cpu, u32)> = None; pub static mut CS_WAKE: Option<fn()> = None;
/// Critical section: +4 lock count (-1 = free), +8 how often its thread has entered, +12 that thread.
#[inline(always)] pub unsafe fn cs_enter(c: &Cpu, s: u32) { busy(1); let n = rd32(s.wrapping_add(8)); if rd32(s.wrapping_add(12)) == c.tid { wr32(s.wrapping_add(8), n.wrapping_add(1)) } else if n == 0 { wr32(s.wrapping_add(12), c.tid); wr32(s.wrapping_add(8), 1); wr32(s.wrapping_add(4), 0) } else { (CS_SLOW.unwrap_unchecked())(c, s) } busy(0) }
#[inline(always)] pub unsafe fn cs_leave(s: u32) { busy(1); let n = rd32(s.wrapping_add(8)).wrapping_sub(1); if n != !0 { wr32(s.wrapping_add(8), n); if n == 0 { wr32(s.wrapping_add(12), 0); wr32(s.wrapping_add(4), !0); if CS_WAIT.load(std::sync::atomic::Ordering::Relaxed) != 0 { (CS_WAKE.unwrap_unchecked())() } } } busy(0) }
/// x87 compare result as condition bits C0/C2/C3 of the status word
#[inline(always)] pub fn fcc(a: f64, b: f64) -> u32 { if a > b { 0 } else if a < b { 0x100 } else if a == b { 0x4000 } else { 0x4500 } }

#[inline(always)] fn msk(w: u32) -> u32 { if w == 32 { !0 } else { (1 << w) - 1 } }
#[inline(always)] fn sx(v: u32, w: u32) -> i32 { ((v << (32 - w)) as i32) >> (32 - w) }

/// The arithmetic flags of a compiled function, kept in local variables; same names and meaning as in `Cpu`.
#[derive(Clone, Copy)] pub struct Fl { pub cf: u32, pub of: u32, pub zr: u32, pub sr: u32, pub pr: u32 }
impl Fl {
    pub const NONE: Fl = Fl { cf: 0, of: 0, zr: 0, sr: 0, pr: 0 };
    #[inline(always)] pub fn get(c: &Cpu) -> Fl { Fl { cf: c.cf, of: c.of, zr: c.zr, sr: c.sr, pr: c.pr } }
    #[inline(always)] pub fn put(&self, c: &mut Cpu) { c.cf = self.cf; c.of = self.of; c.zr = self.zr; c.sr = self.sr; c.pr = self.pr; }
    #[inline(always)] pub fn set(&mut self, v: Fl) { *self = v }
    #[inline(always)] pub unsafe fn cmps1(&mut self, df: u32, si: &mut u32, di: &mut u32, w: u32) { let s = if df != 0 { w.wrapping_neg() } else { w }; self.sub(Cpu::ld(*si, w), Cpu::ld(*di, w), w * 8); *si = si.wrapping_add(s); *di = di.wrapping_add(s); }
    #[inline(always)] pub unsafe fn scas1(&mut self, df: u32, ax: u32, di: &mut u32, w: u32) { let s = if df != 0 { w.wrapping_neg() } else { w }; self.sub(ax & msk(w * 8), Cpu::ld(*di, w), w * 8); *di = di.wrapping_add(s); }
    /// carry and overflow after a 32-bit one-operand mul/imul with the product `t`
    #[inline(always)] pub fn mulf(&mut self, t: u64, signed: bool) { self.cf = if signed { t as i32 as i64 != t as i64 } else { t >> 32 != 0 } as u32; self.of = self.cf; }
}
macro_rules! flag_ops { ($($body:tt)*) => { impl Cpu { $($body)* } impl Fl { $($body)* } } }
flag_ops! {
    // conditions
    #[inline(always)] pub fn zf(&self) -> bool { self.zr == 0 }
    #[inline(always)] pub fn sf(&self) -> bool { (self.sr as i32) < 0 }
    #[inline(always)] pub fn pf(&self) -> bool { (self.pr as u8).count_ones() & 1 == 0 }
    /// condition code as encoded in Jcc (0=O 1=NO 2=B 3=AE 4=E 5=NE 6=BE 7=A 8=S 9=NS A=P B=NP C=L D=GE E=LE F=G)
    #[inline(always)] pub fn cond(&self, n: u32) -> bool {
        let b = match n >> 1 { 0 => self.of != 0, 1 => self.cf != 0, 2 => self.zf(), 3 => self.cf != 0 || self.zf(), 4 => self.sf(), 5 => self.pf(), 6 => self.sf() != (self.of != 0), _ => self.zf() || self.sf() != (self.of != 0) };
        b != (n & 1 != 0)
    }
    #[inline(always)] pub fn set_ah_flags(&mut self, f: u32) { self.cf = f & 1; self.pr = (!f >> 2) & 1; self.zr = (!f >> 6) & 1; self.sr = f << 24; }
    #[inline(always)] fn szp(&mut self, r: u32, w: u32) { self.zr = r; self.sr = r << (32 - w); self.pr = r; }

    #[inline(always)] pub fn add(&mut self, a: u32, b: u32, w: u32) -> u32 { let r = a.wrapping_add(b) & msk(w); self.cf = (r < a) as u32; self.of = ((a ^ r) & (b ^ r)) >> (w - 1) & 1; self.szp(r, w); r }
    #[inline(always)] pub fn adc(&mut self, a: u32, b: u32, w: u32) -> u32 { let t = a as u64 + b as u64 + self.cf as u64; let r = t as u32 & msk(w); self.cf = (t >> w) as u32 & 1; self.of = ((a ^ r) & (b ^ r)) >> (w - 1) & 1; self.szp(r, w); r }
    #[inline(always)] pub fn sub(&mut self, a: u32, b: u32, w: u32) -> u32 { let r = a.wrapping_sub(b) & msk(w); self.cf = (a < b) as u32; self.of = ((a ^ b) & (a ^ r)) >> (w - 1) & 1; self.szp(r, w); r }
    #[inline(always)] pub fn sbb(&mut self, a: u32, b: u32, w: u32) -> u32 { let t = (a as u64).wrapping_sub(b as u64).wrapping_sub(self.cf as u64); let r = t as u32 & msk(w); self.cf = (t >> 63) as u32; self.of = ((a ^ b) & (a ^ r)) >> (w - 1) & 1; self.szp(r, w); r }
    #[inline(always)] pub fn logic(&mut self, r: u32, w: u32) -> u32 { self.cf = 0; self.of = 0; self.szp(r, w); r }
    #[inline(always)] pub fn inc(&mut self, a: u32, w: u32) -> u32 { let r = a.wrapping_add(1) & msk(w); self.of = (r == 1 << (w - 1)) as u32; self.szp(r, w); r }
    #[inline(always)] pub fn dec(&mut self, a: u32, w: u32) -> u32 { let r = a.wrapping_sub(1) & msk(w); self.of = (a == 1 << (w - 1)) as u32; self.szp(r, w); r }
    #[inline(always)] pub fn neg(&mut self, a: u32, w: u32) -> u32 { self.sub(0, a, w) }
    #[inline(always)] pub fn shl(&mut self, a: u32, n: u32, w: u32) -> u32 { let n = n & 31; if n == 0 { return a } let t = (a as u64) << n; let r = t as u32 & msk(w); self.cf = (t >> w) as u32 & 1; self.of = (r >> (w - 1) & 1) ^ self.cf; self.szp(r, w); r }
    #[inline(always)] pub fn shr(&mut self, a: u32, n: u32, w: u32) -> u32 { let n = n & 31; if n == 0 { return a } self.cf = a >> (n - 1) & 1; self.of = a >> (w - 1) & 1; let r = a >> n; self.szp(r, w); r }
    #[inline(always)] pub fn sar(&mut self, a: u32, n: u32, w: u32) -> u32 { let n = n & 31; if n == 0 { return a } let s = sx(a, w); self.cf = (s >> (n - 1)) as u32 & 1; self.of = 0; let r = (s >> n) as u32 & msk(w); self.szp(r, w); r }
    #[inline(always)] pub fn rol(&mut self, a: u32, n: u32, w: u32) -> u32 { if n & 31 == 0 { return a } let n = n & 31 & (w - 1); let r = if n == 0 { a } else { (a << n | a >> (w - n)) & msk(w) }; self.cf = r & 1; self.of = (r >> (w - 1) & 1) ^ self.cf; r }
    #[inline(always)] pub fn ror(&mut self, a: u32, n: u32, w: u32) -> u32 { if n & 31 == 0 { return a } let n = n & 31 & (w - 1); let r = if n == 0 { a } else { (a >> n | a << (w - n)) & msk(w) }; self.cf = r >> (w - 1) & 1; self.of = (r >> (w - 1) ^ r >> (w - 2)) & 1; r }
    pub fn rcl(&mut self, a: u32, n: u32, w: u32) -> u32 { let mut r = a; for _ in 0..(n & 31) % (w + 1) { let o = r >> (w - 1) & 1; r = (r << 1 | self.cf) & msk(w); self.cf = o; } if n & 31 != 0 { self.of = (r >> (w - 1) & 1) ^ self.cf; } r }
    pub fn rcr(&mut self, a: u32, n: u32, w: u32) -> u32 { let mut r = a; for _ in 0..(n & 31) % (w + 1) { let o = r & 1; r = r >> 1 | self.cf << (w - 1); self.cf = o; } if n & 31 != 0 { self.of = (r >> (w - 1) ^ r >> (w - 2)) & 1; } r }
    #[inline(always)] pub fn shld(&mut self, a: u32, b: u32, n: u32) -> u32 { let n = n & 31; if n == 0 { return a } let r = a << n | b >> (32 - n); self.cf = a >> (32 - n) & 1; self.of = (a ^ r) >> 31; self.szp(r, 32); r }
    #[inline(always)] pub fn shrd(&mut self, a: u32, b: u32, n: u32) -> u32 { let n = n & 31; if n == 0 { return a } let r = a >> n | b << (32 - n); self.cf = a >> (n - 1) & 1; self.of = (a ^ r) >> 31; self.szp(r, 32); r }
    #[inline(always)] pub fn imul(&mut self, a: u32, b: u32, w: u32) -> u32 { let t = sx(a, w) as i64 * sx(b, w) as i64; let r = t as u32 & msk(w); self.cf = (sx(r, w) as i64 != t) as u32; self.of = self.cf; self.szp(r, w); r }
    #[inline(always)] pub fn bsf(&mut self, old: u32, v: u32) -> u32 { self.zr = v; if v == 0 { old } else { v.trailing_zeros() } }
    #[inline(always)] pub fn bsr(&mut self, old: u32, v: u32) -> u32 { self.zr = v; if v == 0 { old } else { 31 - v.leading_zeros() } }
}

impl Cpu {
    pub fn new() -> Box<Cpu> { let mut c: Box<Cpu> = unsafe { Box::new(std::mem::zeroed()) }; c.fcw = 0x27f; c.mxcsr = 0x1f80; c.zr = 1; c.pr = 1; c }
    // partial registers; 8-bit numbering: al cl dl bl ah ch dh bh
    #[inline(always)] pub fn g8(&self, i: usize) -> u32 { if i < 4 { self.r[i] & 0xff } else { (self.r[i - 4] >> 8) & 0xff } }
    #[inline(always)] pub fn s8(&mut self, i: usize, v: u32) { if i < 4 { self.r[i] = (self.r[i] & !0xff) | (v & 0xff) } else { self.r[i - 4] = (self.r[i - 4] & !0xff00) | ((v & 0xff) << 8) } }
    #[inline(always)] pub fn g16(&self, i: usize) -> u32 { self.r[i] & 0xffff }
    #[inline(always)] pub fn s16(&mut self, i: usize, v: u32) { self.r[i] = (self.r[i] & !0xffff) | (v & 0xffff) }
    #[inline(always)] pub unsafe fn push(&mut self, v: u32) { self.r[ESP] = self.r[ESP].wrapping_sub(4); wr32(self.r[ESP], v) }
    #[inline(always)] pub unsafe fn pop(&mut self) -> u32 { let v = rd32(self.r[ESP]); self.r[ESP] = self.r[ESP].wrapping_add(4); v }
    #[inline(always)] pub unsafe fn ret(&mut self, n: u32) { self.eip = rd32(self.r[ESP]); self.r[ESP] = self.r[ESP].wrapping_add(4 + n) }
    /// stack argument i of a host function (before the return address is popped)
    #[inline(always)] pub unsafe fn arg(&self, i: u32) -> u32 { rd32(self.r[ESP].wrapping_add(4 + 4 * i)) }

    pub fn flags(&self) -> u32 { 0x202 | self.cf | (self.pf() as u32) << 2 | (self.zf() as u32) << 6 | (self.sf() as u32) << 7 | self.df << 10 | self.of << 11 }
    pub fn set_flags(&mut self, f: u32) { self.set_ah_flags(f); self.df = f >> 10 & 1; self.of = f >> 11 & 1; }
    /// one-operand mul/imul
    #[inline(always)] pub fn mul1(&mut self, b: u32, w: u32, signed: bool) {
        match w {
            8 => { let t = if signed { (sx(self.r[0], 8) * sx(b, 8)) as u32 } else { (self.r[0] & 0xff) * b }; self.s16(0, t); self.cf = if signed { sx(t, 8) != sx(t, 16) } else { t >> 8 & 0xff != 0 } as u32; }
            16 => { let t = if signed { (sx(self.r[0], 16) * sx(b, 16)) as u32 } else { (self.r[0] & 0xffff) * b }; self.s16(0, t); self.s16(2, t >> 16); self.cf = if signed { sx(t, 16) != t as i32 } else { t >> 16 != 0 } as u32; }
            _ => { let t = if signed { (self.r[0] as i32 as i64 * b as i32 as i64) as u64 } else { self.r[0] as u64 * b as u64 }; self.r[0] = t as u32; self.r[2] = (t >> 32) as u32; self.cf = if signed { t as i32 as i64 != t as i64 } else { t >> 32 != 0 } as u32; }
        }
        self.of = self.cf;
    }
    #[inline(always)] pub fn div1(&mut self, b: u32, w: u32, signed: bool) {
        if b == 0 { div_zero(self) }
        match (w, signed) {
            (32, false) => { let n = (self.r[2] as u64) << 32 | self.r[0] as u64; self.r[0] = (n / b as u64) as u32; self.r[2] = (n % b as u64) as u32; }
            (32, true) => { let n = ((self.r[2] as u64) << 32 | self.r[0] as u64) as i64; let d = b as i32 as i64; self.r[0] = n.wrapping_div(d) as u32; self.r[2] = n.wrapping_rem(d) as u32; }
            (16, false) => { let n = self.r[2] << 16 | self.r[0] & 0xffff; self.s16(0, n / b); self.s16(2, n % b); }
            (16, true) => { let n = (self.r[2] << 16 | self.r[0] & 0xffff) as i32; let d = sx(b, 16); self.s16(0, n.wrapping_div(d) as u32); self.s16(2, n.wrapping_rem(d) as u32); }
            (_, false) => { let n = self.r[0] & 0xffff; self.s8(0, n / b); self.s8(4, n % b); }
            (_, true) => { let n = sx(self.r[0], 16); let d = sx(b, 8); self.s8(0, (n / d) as u32); self.s8(4, (n % d) as u32); }
        }
    }

    // string operations; w = element bytes
    #[inline(always)] fn step(&self, w: u32) -> u32 { if self.df != 0 { w.wrapping_neg() } else { w } }
    #[inline(always)] unsafe fn ld(a: u32, w: u32) -> u32 { match w { 1 => rd8(a), 2 => rd16(a), _ => rd32(a) } }
    #[inline(always)] unsafe fn put(a: u32, v: u32, w: u32) { match w { 1 => wr8(a, v), 2 => wr16(a, v), _ => wr32(a, v) } }
    #[inline(always)] pub unsafe fn movs(&mut self, w: u32) { let s = self.step(w); Self::put(self.r[7], Self::ld(self.r[6], w), w); self.r[6] = self.r[6].wrapping_add(s); self.r[7] = self.r[7].wrapping_add(s); }
    #[inline(always)] pub unsafe fn stos(&mut self, w: u32) { let s = self.step(w); Self::put(self.r[7], self.r[0], w); self.r[7] = self.r[7].wrapping_add(s); }
    #[inline(always)] pub unsafe fn lods(&mut self, w: u32) { let s = self.step(w); let v = Self::ld(self.r[6], w); match w { 1 => self.s8(0, v), 2 => self.s16(0, v), _ => self.r[0] = v } self.r[6] = self.r[6].wrapping_add(s); }
    #[inline(always)] pub unsafe fn cmps(&mut self, w: u32) { let s = self.step(w); let (a, b) = (Self::ld(self.r[6], w), Self::ld(self.r[7], w)); self.sub(a, b, w * 8); self.r[6] = self.r[6].wrapping_add(s); self.r[7] = self.r[7].wrapping_add(s); }
    #[inline(always)] pub unsafe fn scas(&mut self, w: u32) { let s = self.step(w); let b = Self::ld(self.r[7], w); self.sub(self.r[0] & msk(w * 8), b, w * 8); self.r[7] = self.r[7].wrapping_add(s); }
    pub unsafe fn rep_movs(&mut self, w: u32) {
        let n = self.r[1] as usize * w as usize; if n == 0 { return }
        let (s, d) = (self.r[6], self.r[7]);
        // forward copies with overlap where dst follows src must replicate, so only bulk-copy when safe
        if self.df == 0 && (d <= s || d as u64 >= s as u64 + n as u64) { std::ptr::copy(p::<u8>(s), p::<u8>(d), n); self.r[6] = s.wrapping_add(n as u32); self.r[7] = d.wrapping_add(n as u32); self.r[1] = 0; }
        else { while self.r[1] != 0 { self.movs(w); self.r[1] -= 1; } }
    }
    pub unsafe fn rep_stos(&mut self, w: u32) {
        if self.df == 0 && w == 4 { let v = self.r[0]; let mut a = self.r[7]; for _ in 0..self.r[1] { wr32(a, v); a = a.wrapping_add(4); } self.r[7] = a; self.r[1] = 0; }
        else { while self.r[1] != 0 { self.stos(w); self.r[1] -= 1; } }
    }
    pub unsafe fn rep_lods(&mut self, w: u32) { while self.r[1] != 0 { self.lods(w); self.r[1] -= 1; } }
    pub unsafe fn rep_cmps(&mut self, w: u32, eq: bool) { while self.r[1] != 0 { self.cmps(w); self.r[1] -= 1; if self.zf() != eq { break } } }
    pub unsafe fn rep_scas(&mut self, w: u32, eq: bool) { while self.r[1] != 0 { self.scas(w); self.r[1] -= 1; if self.zf() != eq { break } } }

    /// A late-90s style CPU: x87 + MMX + CMOV, no SSE and no 3DNow, so the libraries take their plain paths.
    pub fn cpuid(&mut self) {
        match self.r[0] {
            0 => { self.r = [1, 0x6c65746e, 0x49656e69, 0x756e6547, self.r[4], self.r[5], self.r[6], self.r[7]]; }
            1 => { self.r[0] = 0x673; self.r[1] = 0; self.r[2] = 1 | 1 << 4 | 1 << 8 | 1 << 15 | 1 << 23; self.r[3] = 0; }
            0x8000_0000 => { self.r[0] = 0x8000_0000; self.r[1] = 0; self.r[2] = 0; self.r[3] = 0; }
            _ => { for i in 0..4 { self.r[i] = 0 } }
        }
    }
    pub fn rdtsc(&mut self) { let t = tsc(); self.r[0] = t as u32; self.r[2] = (t >> 32) as u32; }

    #[inline(always)] pub unsafe fn slow_step(&mut self, a: u32) { (self.step.unwrap_unchecked())(self, a) }
    // control transfer
    #[inline(always)] pub unsafe fn lookup(&self, a: u32) -> GuestFn { let pg = *self.pages.add((a >> 12) as usize); *pg.add((a & 0xfff) as usize) }
    /// Jump: run the code at `a` in the current guest frame.
    #[inline(always)] pub unsafe fn jump(&mut self, a: u32) { self.eip = a; let f = self.lookup(a); f(self) }
    /// Call guest code from the host; returns true when it came back normally.
    pub unsafe fn call(&mut self, a: u32) -> bool { let e = self.r[ESP]; self.push(HOST_RET); let b = hold(); busy(0); self.jump(a); let r = self.eip == HOST_RET || self.landed(HOST_RET, e); busy(b); r }
    /// Call with stdcall/cdecl arguments, restoring esp afterwards.
    pub unsafe fn invoke(&mut self, a: u32, args: &[u32]) -> u32 { let e = self.r[ESP]; for &v in args.iter().rev() { self.push(v) } if self.call(a) { self.r[ESP] = e; } self.r[0] }
    /// Slow path after a call that did not come back to `ret`. `entry` is esp at entry of the calling function.
    /// true: control is back right after the call. false: the caller must return at once.
    #[cold] #[inline(never)] pub unsafe fn landed(&mut self, ret: u32, entry: u32) -> bool {
        loop {
            if self.eip != UNWIND { self.unw = self.eip; self.eip = UNWIND }
            if self.r[ESP] > entry { return false }
            let t = self.unw; self.eip = t;
            if t == ret { return true }
            // continue inside this frame, then see where that ended up
            self.jump(t);
            if self.eip == ret && self.r[ESP] <= entry { return true }
        }
    }
    /// Indirect jump that is not a jump table. `entry` as above.
    #[inline(always)] pub unsafe fn jump_ind(&mut self, a: u32, entry: u32) { if self.r[ESP] > entry { self.unw = a; self.eip = UNWIND } else { self.jump(a) } }
}
/// Return address used for calls made by the host.
pub const HOST_RET: u32 = 0xFFFF_FF01;

#[cfg(target_arch = "aarch64")] pub fn tsc() -> u64 { let t: u64; unsafe { std::arch::asm!("mrs {}, cntvct_el0", out(reg) t) }; t * 100 }
#[cfg(not(target_arch = "aarch64"))] pub fn tsc() -> u64 { 0 }

/// Divisor zero in compiled code, at `ip`.
#[cold] #[inline(never)] pub fn div_zero_at(c: &mut Cpu, ip: u32) -> ! { c.eip = ip; div_zero(c) }
#[cold] #[inline(never)] pub fn div_zero(c: &Cpu) -> ! { panic!("guest divide by zero, eip near {:#x} ret {:#x}", c.eip, unsafe { rd32(c.r[ESP]) }) }
#[cold] #[inline(never)] pub fn unsupported(c: &Cpu, at: u32, what: &str) -> ! { panic!("unsupported instruction {what} at {at:#x} (tid {})", c.tid) }
