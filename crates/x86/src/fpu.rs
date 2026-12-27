//! x87 on f64. The game runs the FPU in 53-bit (or, under Direct3D, 24-bit) mode, so f64 is wide enough.
use crate::*;
impl Cpu {
    #[inline(always)] pub fn st(&self, i: u32) -> f64 { self.fp[((self.top + i) & 7) as usize] }
    #[inline(always)] pub fn sst(&mut self, i: u32, v: f64) { self.fp[((self.top + i) & 7) as usize] = v }
    #[inline(always)] pub fn fpush(&mut self, v: f64) { self.top = self.top.wrapping_sub(1) & 7; self.fp[self.top as usize] = v }
    #[inline(always)] pub fn fpop(&mut self) -> f64 { let v = self.fp[(self.top & 7) as usize]; self.top = (self.top + 1) & 7; v }
    #[inline(always)] pub fn fxch(&mut self, i: u32) { let (a, b) = (self.st(0), self.st(i)); self.sst(0, b); self.sst(i, a) }
    /// compare into C0/C2/C3
    #[inline(always)] pub fn fcom(&mut self, a: f64, b: f64) { self.fcc = fcc(a, b) }
    /// compare into CPU flags
    #[inline(always)] pub fn fcomi(&mut self, a: f64, b: f64) { let (z, p, c) = if a > b { (0, 0, 0) } else if a < b { (0, 0, 1) } else if a == b { (1, 0, 0) } else { (1, 1, 1) }; self.cf = c; self.zr = 1 - z; self.pr = 1 - p; self.of = 0; self.sr = 0; }
    #[inline(always)] pub fn fsw(&self) -> u32 { self.fcc | (self.top & 7) << 11 }
    #[inline(always)] pub fn round(&self, v: f64) -> f64 { match self.fcw >> 10 & 3 { 0 => v.round_ties_even(), 1 => v.floor(), 2 => v.ceil(), _ => v.trunc() } }
    #[inline(always)] pub fn toi(&self, v: f64, bits: u32) -> i64 { let r = self.round(v); let lim = (1u64 << (bits - 1)) as f64; if r >= -lim && r < lim { r as i64 } else { (1u64 << (bits - 1)) as i64 } }
    #[inline(always)] pub fn toi_trunc(&self, v: f64, bits: u32) -> i64 { let r = v.trunc(); let lim = (1u64 << (bits - 1)) as f64; if r >= -lim && r < lim { r as i64 } else { (1u64 << (bits - 1)) as i64 } }
    pub fn fxam(&mut self) { self.fcc = fxam(self.st(0)) }
    pub fn fprem(&mut self, near: bool) { let (r, f) = fprem(self.st(0), self.st(1), near); self.sst(0, r); self.fcc = f }
    pub fn fsincos(&mut self) { let v = self.st(0); self.sst(0, v.sin()); self.fpush(v.cos()); self.fcc = 0 }
    pub fn fsin(&mut self) { let v = self.st(0); self.sst(0, v.sin()); self.fcc = 0 }
    pub fn fcos(&mut self) { let v = self.st(0); self.sst(0, v.cos()); self.fcc = 0 }
    pub fn fptan(&mut self) { let v = self.st(0); self.sst(0, v.tan()); self.fpush(1.0); self.fcc = 0 }
    pub fn fpatan(&mut self) { let x = self.fpop(); let y = self.st(0); self.sst(0, y.atan2(x)) }
    pub fn fyl2x(&mut self) { let x = self.fpop(); let y = self.st(0); self.sst(0, y * x.log2()) }
    pub fn fyl2xp1(&mut self) { let x = self.fpop(); let y = self.st(0); self.sst(0, y * x.ln_1p() * std::f64::consts::LOG2_E) }
    pub fn f2xm1(&mut self) { let x = self.st(0); self.sst(0, (x * std::f64::consts::LN_2).exp_m1()) }
    pub fn fscale(&mut self) { let (a, b) = (self.st(0), self.st(1)); let n = b.trunc().clamp(-5000., 5000.) as i32; self.sst(0, scalbn(a, n)) }
    pub fn fxtract(&mut self) { let v = self.st(0); if v == 0. { self.sst(0, f64::NEG_INFINITY); self.fpush(v); return } let e = v.abs().log2().floor(); let e = if scalbn(v.abs(), -(e as i32)) >= 2. { e + 1. } else if scalbn(v.abs(), -(e as i32)) < 1. { e - 1. } else { e }; self.sst(0, e); self.fpush(scalbn(v, -(e as i32))) }
    pub unsafe fn fld80(&self, a: u32) -> f64 { from80(rd64(a), rd16(a + 8) as u16) }
    pub unsafe fn fst80(&self, a: u32, v: f64) { let (m, e) = to80(v); wr64(a, m); wr16(a + 8, e as u32) }
    pub unsafe fn fbstp(&mut self, a: u32) { let t = self.fpop(); let v = self.round(t); let mut n = v.abs() as u64; for i in 0..9 { let d = (n % 100) as u32; n /= 100; wr8(a + i, d / 10 << 4 | d % 10) } wr8(a + 9, if v.is_sign_negative() { 0x80 } else { 0 }) }
    pub unsafe fn fnstenv(&mut self, a: u32) { wr32(a, self.fcw | 0xffff_0000); wr32(a + 4, self.fsw() | 0xffff_0000); wr32(a + 8, 0xffff_ffff); for i in 3..7 { wr32(a + 4 * i, 0) } }
    pub unsafe fn fldenv(&mut self, a: u32) { self.fcw = rd16(a); let s = rd16(a + 4); self.fcc = s & 0x4700; self.top = s >> 11 & 7 }
    pub unsafe fn fnsave(&mut self, a: u32) { self.fnstenv(a); for i in 0..8 { let v = self.st(i); self.fst80(a + 28 + 10 * i, v) } self.fninit() }
    pub unsafe fn frstor(&mut self, a: u32) { self.fldenv(a); for i in 0..8 { let v = self.fld80(a + 28 + 10 * i); self.sst(i, v) } }
    pub fn fninit(&mut self) { self.fcw = 0x37f; self.fcc = 0; self.top = 0 }
}
fn scalbn(mut v: f64, mut n: i32) -> f64 { while n > 1000 { v *= 2f64.powi(1000); n -= 1000 } while n < -1000 { v *= 2f64.powi(-1000); n += 1000 } v * 2f64.powi(n) }
fn libm_remainder(a: f64, b: f64) -> f64 { let r = a % b; let h = b.abs() / 2.; if r.abs() > h || (r.abs() == h && ((a / b).trunc() % 2.).abs() == 1.) { r - b.abs() * r.signum() } else { r } }
pub fn from80(m: u64, e: u16) -> f64 {
    let s = if e & 0x8000 != 0 { -1. } else { 1. }; let x = (e & 0x7fff) as i32;
    if m == 0 { return 0. * s } if x == 0x7fff { return if m << 1 == 0 { f64::INFINITY * s } else { f64::NAN } }
    scalbn(m as f64, x - 16383 - 63) * s
}
pub fn to80(v: f64) -> (u64, u16) {
    let b = v.to_bits(); let s = (b >> 48 & 0x8000) as u16; let e = (b >> 52 & 0x7ff) as i32; let f = b & ((1 << 52) - 1);
    if e == 0x7ff { return (1 << 63 | f << 11, s | 0x7fff) }
    if e == 0 { if f == 0 { return (0, s) } let z = f.leading_zeros(); return (f << z, s | (16383 - 1023 + 1 - (z as i32 - 11)) as u16) }
    (1 << 63 | f << 11, s | (e - 1023 + 16383) as u16)
}
/// Condition bits of the status word that say what kind of number `v` is.
pub fn fxam(v: f64) -> u32 { let c = if v.is_nan() { 0x100 } else if v.is_infinite() { 0x500 } else if v == 0. { 0x4000 } else if v.is_subnormal() { 0x4400 } else { 0x400 }; c | if v.is_sign_negative() { 0x200 } else { 0 } }
/// Remainder and condition bits (the last three bits of the quotient).
pub fn fprem(a: f64, b: f64, near: bool) -> (f64, u32) { let q = if near { (a / b).round_ties_even() } else { (a / b).trunc() }; let r = if near { libm_remainder(a, b) } else { a % b }; let q = q.abs() % 8.; let q = if q.is_finite() { q as u32 } else { 0 }; (r, (q >> 2 & 1) << 8 | (q >> 1 & 1) << 14 | (q & 1) << 9) }
