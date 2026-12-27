//! MMX and the SSE subset the binaries use, on plain integers.
macro_rules! lanes { ($name:ident,$t:ty,$n:expr,$r:ty,|$a:ident,$b:ident| $e:expr) => { #[inline(always)] pub fn $name(x: $r, y: $r) -> $r { let mut o: $r = 0; let bits = <$t>::BITS; let mut i = 0; while i < $n { let $a = (x >> (i * bits)) as $t; let $b = (y >> (i * bits)) as $t; let v: $t = $e; #[allow(trivial_numeric_casts)] { o |= ((v as u64) & (u64::MAX >> (64 - bits))) as $r << (i * bits); } i += 1; } o } } }
lanes!(paddb, u8, 8, u64, |a, b| a.wrapping_add(b)); lanes!(paddw, u16, 4, u64, |a, b| a.wrapping_add(b)); lanes!(paddd, u32, 2, u64, |a, b| a.wrapping_add(b));
lanes!(psubb, u8, 8, u64, |a, b| a.wrapping_sub(b)); lanes!(psubw, u16, 4, u64, |a, b| a.wrapping_sub(b)); lanes!(psubd, u32, 2, u64, |a, b| a.wrapping_sub(b));
lanes!(paddsb, i8, 8, u64, |a, b| a.saturating_add(b)); lanes!(paddsw, i16, 4, u64, |a, b| a.saturating_add(b)); lanes!(paddusb, u8, 8, u64, |a, b| a.saturating_add(b)); lanes!(paddusw, u16, 4, u64, |a, b| a.saturating_add(b));
lanes!(psubsb, i8, 8, u64, |a, b| a.saturating_sub(b)); lanes!(psubsw, i16, 4, u64, |a, b| a.saturating_sub(b)); lanes!(psubusb, u8, 8, u64, |a, b| a.saturating_sub(b)); lanes!(psubusw, u16, 4, u64, |a, b| a.saturating_sub(b));
lanes!(pmullw, i16, 4, u64, |a, b| a.wrapping_mul(b)); lanes!(pmulhw, i16, 4, u64, |a, b| ((a as i32 * b as i32) >> 16) as i16);
lanes!(pcmpeqb, u8, 8, u64, |a, b| if a == b { !0 } else { 0 }); lanes!(pcmpeqw, u16, 4, u64, |a, b| if a == b { !0 } else { 0 }); lanes!(pcmpeqd, u32, 2, u64, |a, b| if a == b { !0 } else { 0 });
lanes!(pcmpgtb, i8, 8, u64, |a, b| if a > b { !0 } else { 0 }); lanes!(pcmpgtw, i16, 4, u64, |a, b| if a > b { !0 } else { 0 }); lanes!(pcmpgtd, i32, 2, u64, |a, b| if a > b { !0 } else { 0 });
lanes!(pmaxsw, i16, 4, u64, |a, b| a.max(b)); lanes!(pminsw, i16, 4, u64, |a, b| a.min(b));
lanes!(pmaxub, u8, 8, u64, |a, b| a.max(b)); lanes!(pminub, u8, 8, u64, |a, b| a.min(b));
#[inline(always)] pub fn paddq(a: u64, b: u64) -> u64 { a.wrapping_add(b) }
#[inline(always)] pub fn psubq(a: u64, b: u64) -> u64 { a.wrapping_sub(b) }
#[inline(always)] pub fn pand(a: u64, b: u64) -> u64 { a & b }
#[inline(always)] pub fn pandn(a: u64, b: u64) -> u64 { !a & b }
#[inline(always)] pub fn por(a: u64, b: u64) -> u64 { a | b }
#[inline(always)] pub fn pxor(a: u64, b: u64) -> u64 { a ^ b }
#[inline(always)] fn w(v: u64, i: u32) -> i16 { (v >> (16 * i)) as i16 }
#[inline(always)] pub fn pmaddwd(a: u64, b: u64) -> u64 { let f = |i| (w(a, i) as i32 * w(b, i) as i32).wrapping_add(w(a, i + 1) as i32 * w(b, i + 1) as i32) as u32 as u64; f(0) | f(2) << 32 }
pub fn punpcklbw(a: u64, b: u64) -> u64 { let mut o = 0; for i in 0..4 { o |= (a >> (8 * i) & 255) << (16 * i) | (b >> (8 * i) & 255) << (16 * i + 8) } o }
pub fn punpckhbw(a: u64, b: u64) -> u64 { punpcklbw(a >> 32, b >> 32) }
pub fn punpcklwd(a: u64, b: u64) -> u64 { let mut o = 0; for i in 0..2 { o |= (a >> (16 * i) & 0xffff) << (32 * i) | (b >> (16 * i) & 0xffff) << (32 * i + 16) } o }
pub fn punpckhwd(a: u64, b: u64) -> u64 { punpcklwd(a >> 32, b >> 32) }
#[inline(always)] pub fn punpckldq(a: u64, b: u64) -> u64 { a & 0xffff_ffff | b << 32 }
#[inline(always)] pub fn punpckhdq(a: u64, b: u64) -> u64 { a >> 32 | b & 0xffff_ffff_0000_0000 }
pub fn packuswb(a: u64, b: u64) -> u64 { let mut o = 0; for i in 0..4 { o |= (w(a, i).clamp(0, 255) as u64) << (8 * i) | (w(b, i).clamp(0, 255) as u64) << (8 * i + 32) } o }
pub fn packsswb(a: u64, b: u64) -> u64 { let mut o = 0; for i in 0..4 { o |= (w(a, i).clamp(-128, 127) as u8 as u64) << (8 * i) | (w(b, i).clamp(-128, 127) as u8 as u64) << (8 * i + 32) } o }
pub fn packssdw(a: u64, b: u64) -> u64 { let d = |v: u64, i: u32| ((v >> (32 * i)) as i32).clamp(-32768, 32767) as i16 as u16 as u64; d(a, 0) | d(a, 1) << 16 | d(b, 0) << 32 | d(b, 1) << 48 }
#[inline(always)] pub fn psllq(a: u64, n: u64) -> u64 { if n > 63 { 0 } else { a << n } }
#[inline(always)] pub fn psrlq(a: u64, n: u64) -> u64 { if n > 63 { 0 } else { a >> n } }
macro_rules! sh { ($name:ident,$t:ty,$n:expr,$sat:expr,|$a:ident,$k:ident| $e:expr) => { #[inline(always)] pub fn $name(x: u64, n: u64) -> u64 { let bits = <$t>::BITS; let mut o = 0u64; let $k: u32 = if n >= bits as u64 { if $sat { bits - 1 } else { return 0 } } else { n as u32 }; let mut i = 0; while i < $n { let $a = (x >> (i * bits)) as $t; let v: $t = $e; o |= ((v as u64) & (u64::MAX >> (64 - bits))) << (i * bits); i += 1 } o } } }
sh!(psllw, u16, 4, false, |a, k| a << k); sh!(pslld, u32, 2, false, |a, k| a << k); sh!(psrlw, u16, 4, false, |a, k| a >> k); sh!(psrld, u32, 2, false, |a, k| a >> k); sh!(psraw, i16, 4, true, |a, k| a >> k); sh!(psrad, i32, 2, true, |a, k| a >> k);
