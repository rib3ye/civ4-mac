//! Fallback interpreter. Same guest-stack protocol as generated functions:
//! runs from cpu.eip until the frame returns, leaving the new eip in cpu.eip.
use iced_x86::{Code, Decoder, DecoderOptions, FlowControl, Instruction, MemorySize, Mnemonic as M, OpKind, Register as R};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use x86::{simd, *};

thread_local! { static CACHE: RefCell<HashMap<u32, Instruction>> = RefCell::new(HashMap::new()); }
/// Called with every function the recompiler did not find; the finished app writes them into its diary.
pub static FOUND: std::sync::OnceLock<fn(u32)> = std::sync::OnceLock::new();
/// Entry addresses that had to be interpreted (feeds the next recompile). With CIV4_MISSED=<file> they are listed there, for docs/extra_functions.txt.
fn note(a: u32) { if let Some(f) = FOUND.get() { f(a) } static F: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new(); if let Some(p) = F.get_or_init(|| std::env::var("CIV4_MISSED").ok()) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{a:x}"); } } }
pub static MISSED: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

pub fn decode(a: u32) -> Instruction {
    CACHE.with(|c| *c.borrow_mut().entry(a).or_insert_with(|| {
        let b = unsafe { std::slice::from_raw_parts(p::<u8>(a), 15) };
        Decoder::with_ip(32, b, a as u64, DecoderOptions::NONE).decode()
    }))
}
pub fn gpr(r: R) -> (usize, u32) {
    use R::*;
    match r { AL => (0, 8), CL => (1, 8), DL => (2, 8), BL => (3, 8), AH => (4, 8), CH => (5, 8), DH => (6, 8), BH => (7, 8),
        AX => (0, 16), CX => (1, 16), DX => (2, 16), BX => (3, 16), SP => (4, 16), BP => (5, 16), SI => (6, 16), DI => (7, 16),
        EAX => (0, 32), ECX => (1, 32), EDX => (2, 32), EBX => (3, 32), ESP => (4, 32), EBP => (5, 32), ESI => (6, 32), EDI => (7, 32),
        _ => (99, 32) }
}
fn getr(c: &Cpu, r: R) -> u32 { let (i, w) = gpr(r); if i == 99 { return if r == R::FS { 0x3b } else { 0x23 } } match w { 8 => c.g8(i), 16 => c.g16(i), _ => c.r[i] } }
fn setr(c: &mut Cpu, r: R, v: u32) { let (i, w) = gpr(r); if i == 99 { return } match w { 8 => c.s8(i, v), 16 => c.s16(i, v), _ => c.r[i] = v } }
pub fn ea(c: &Cpu, i: &Instruction) -> u32 {
    let mut a = i.memory_displacement32();
    if i.memory_base() != R::None { a = a.wrapping_add(getr(c, i.memory_base())) }
    if i.memory_index() != R::None { a = a.wrapping_add(getr(c, i.memory_index()).wrapping_mul(i.memory_index_scale())) }
    if i.segment_prefix() == R::FS { a = a.wrapping_add(c.fs) }
    a
}
/// operand width in bits
pub fn width(i: &Instruction, k: u32) -> u32 {
    match i.op_kind(k) { OpKind::Register => gpr(i.op_register(k)).1, OpKind::Memory => i.memory_size().size() as u32 * 8, _ => if k > 0 { width(i, 0) } else { i.memory_size().size() as u32 * 8 } }
}
unsafe fn get(c: &Cpu, i: &Instruction, k: u32) -> u32 {
    match i.op_kind(k) {
        OpKind::Register => getr(c, i.op_register(k)),
        OpKind::Memory => { let a = ea(c, i); match i.memory_size().size() { 1 => rd8(a), 2 => rd16(a), _ => rd32(a) } }
        _ => { let v = i.immediate(k) as u32; let w = width(i, k); if w < 32 && w > 0 { v & ((1 << w) - 1) } else { v } }
    }
}
unsafe fn set(c: &mut Cpu, i: &Instruction, k: u32, v: u32) {
    match i.op_kind(k) { OpKind::Register => setr(c, i.op_register(k), v), _ => { let a = ea(c, i); match i.memory_size().size() { 1 => wr8(a, v), 2 => wr16(a, v), _ => wr32(a, v) } } }
}
/// load a floating or integer memory operand as f64
unsafe fn fmem(c: &Cpu, i: &Instruction) -> f64 {
    let a = ea(c, i);
    match i.memory_size() { MemorySize::Float32 => f32::from_bits(rd32(a)) as f64, MemorySize::Float64 => f64::from_bits(rd64(a)), MemorySize::Int16 => rd16(a) as i16 as f64, MemorySize::Int32 => rd32(a) as i32 as f64, MemorySize::Int64 => rd64(a) as i64 as f64, MemorySize::Float80 => c.fld80(a), m => panic!("fmem {m:?}") }
}
fn sti(r: R) -> u32 { r as u32 - R::ST0 as u32 }
pub fn is_mm(r: R) -> bool { r >= R::MM0 && r <= R::MM7 }
unsafe fn mget(c: &Cpu, i: &Instruction, k: u32) -> u64 {
    match i.op_kind(k) { OpKind::Register => { let r = i.op_register(k); if is_mm(r) { c.mm[r as usize - R::MM0 as usize] } else { getr(c, r) as u64 } } OpKind::Memory => { let a = ea(c, i); if i.memory_size().size() == 4 { rd32(a) as u64 } else { rd64(a) } } _ => i.immediate(k) as u8 as u64 }
}
pub fn mm_fn(m: M) -> Option<(fn(u64, u64) -> u64, &'static str)> {
    macro_rules! t { ($($n:ident $f:ident)*) => { match m { $(M::$n => Some((simd::$f as fn(u64, u64) -> u64, stringify!($f))),)* _ => None } } }
    t!(Paddb paddb Paddw paddw Paddd paddd Paddq paddq Psubb psubb Psubw psubw Psubd psubd Psubq psubq Paddsb paddsb Paddsw paddsw Paddusb paddusb Paddusw paddusw Psubsb psubsb Psubsw psubsw Psubusb psubusb Psubusw psubusw
       Pmullw pmullw Pmulhw pmulhw Pmaddwd pmaddwd Pcmpeqb pcmpeqb Pcmpeqw pcmpeqw Pcmpeqd pcmpeqd Pcmpgtb pcmpgtb Pcmpgtw pcmpgtw Pcmpgtd pcmpgtd Pmaxsw pmaxsw Pminsw pminsw Pmaxub pmaxub Pminub pminub Pand pand Pandn pandn Por por Pxor pxor
       Punpcklbw punpcklbw Punpckhbw punpckhbw Punpcklwd punpcklwd Punpckhwd punpckhwd Punpckldq punpckldq Punpckhdq punpckhdq Packuswb packuswb Packsswb packsswb Packssdw packssdw
       Psllw psllw Pslld pslld Psllq psllq Psrlw psrlw Psrld psrld Psrlq psrlq Psraw psraw Psrad psrad)
}
/// condition number for jcc/setcc/cmovcc
pub fn cc(i: &Instruction) -> u32 { use iced_x86::ConditionCode as C; match i.condition_code() { C::o => 0, C::no => 1, C::b => 2, C::ae => 3, C::e => 4, C::ne => 5, C::be => 6, C::a => 7, C::s => 8, C::ns => 9, C::p => 10, C::np => 11, C::l => 12, C::ge => 13, C::le => 14, C::g => 15, _ => 99 } }

/// Dispatch-table target for addresses with no compiled code.
pub unsafe extern "C" fn enter(c: &mut Cpu) {
    let b = hold(); if let Ok(mut m) = MISSED.lock() { if m.get_or_insert_with(HashSet::new).insert(c.eip) { note(c.eip) } } busy(b);
    run(c)
}
/// Execute the single non-branching instruction at `a`.
pub unsafe fn step_at(c: &mut Cpu, a: u32) { let b = hold(); let i = decode(a); step(c, &i); busy(b) }
pub unsafe fn run(c: &mut Cpu) {
    let entry = c.r[ESP];
    loop {
        let at = c.eip;
        let b = hold(); let i = decode(at); if i.flow_control() == FlowControl::Next { step(c, &i); } busy(b);
        let next = i.next_ip32();
        match i.flow_control() {
            FlowControl::Next => c.eip = next,
            FlowControl::ConditionalBranch => {
                let t = match i.mnemonic() { M::Jecxz => c.r[1] == 0, M::Jcxz => c.r[1] & 0xffff == 0, M::Loop => { c.r[1] = c.r[1].wrapping_sub(1); c.r[1] != 0 } M::Loope => { c.r[1] = c.r[1].wrapping_sub(1); c.r[1] != 0 && c.zf() } M::Loopne => { c.r[1] = c.r[1].wrapping_sub(1); c.r[1] != 0 && !c.zf() } _ => c.cond(cc(&i)) };
                c.eip = if t { i.near_branch32() } else { next };
            }
            FlowControl::UnconditionalBranch => c.eip = i.near_branch32(),
            FlowControl::Return => { c.ret(if i.op_count() > 0 { i.immediate16() as u32 } else { 0 }); return }
            FlowControl::Call | FlowControl::IndirectCall => {
                let t = if i.flow_control() == FlowControl::Call { i.near_branch32() } else { get(c, &i, 0) };
                c.push(next); c.jump(t);
                if c.eip != next && !c.landed(next, entry) { return }
            }
            FlowControl::IndirectBranch => {
                let t = get(c, &i, 0);
                if c.r[ESP] > entry { c.unw = t; c.eip = UNWIND; return }
                // stay here for jump tables, tail-call anything that has its own code
                if i.op0_kind() == OpKind::Memory && i.memory_index_scale() == 4 && i.memory_index() != R::None { c.eip = t } else { c.jump(t); return }
            }
            _ => unsupported(c, at, &format!("{i}")),
        }
    }
}
unsafe fn step(c: &mut Cpu, i: &Instruction) {
    macro_rules! bin { ($f:ident) => {{ let w = width(i, 0); let (a, b) = (get(c, i, 0), get(c, i, 1)); let v = c.$f(a, b, w); set(c, i, 0, v) }} }
    macro_rules! un { ($f:ident) => {{ let w = width(i, 0); let a = get(c, i, 0); let v = c.$f(a, w); set(c, i, 0, v) }} }
    macro_rules! sh { ($f:ident) => {{ let w = width(i, 0); let a = get(c, i, 0); let n = if i.op_count() > 1 { get(c, i, 1) & 31 } else { 1 }; let v = c.$f(a, n, w); set(c, i, 0, v) }} }
    macro_rules! farith { ($e:expr, $pop:expr) => {{ let f: fn(f64, f64) -> f64 = $e; if i.op_count() == 1 || i.op0_kind() == OpKind::Memory { let m = fmem(c, i); let a = c.st(0); c.sst(0, f(a, m)) } else { let (d, s) = (sti(i.op0_register()), sti(i.op1_register())); let v = f(c.st(d), c.st(s)); c.sst(d, v); if $pop { c.fpop(); } } }} }
    macro_rules! fcmp { ($pop:expr) => {{ let b = if i.op_count() > 0 && i.op_kind(i.op_count() - 1) == OpKind::Memory { fmem(c, i) } else if i.op_count() > 0 { c.st(sti(i.op_register(i.op_count() - 1))) } else { c.st(1) }; let a = c.st(0); c.fcom(a, b); for _ in 0..$pop { c.fpop(); } }} }
    let rep = i.has_rep_prefix() || i.has_repne_prefix();
    macro_rules! strop { ($f:ident, $r:ident, $w:expr) => { if rep { c.$r($w) } else { c.$f($w) } } }
    match i.mnemonic() {
        M::Mov => { let v = get(c, i, 1); set(c, i, 0, v) }
        M::Push => { let v = if width(i, 0) == 16 && i.op0_kind() != OpKind::Register { panic!("push16") } else { get(c, i, 0) }; c.push(match i.op0_kind() { OpKind::Register | OpKind::Memory => v, _ => i.immediate(0) as u32 }) }
        M::Pop => { let v = c.pop(); set(c, i, 0, v) }
        M::Add => bin!(add), M::Adc => bin!(adc), M::Sub => bin!(sub), M::Sbb => bin!(sbb),
        M::And => { let w = width(i, 0); let v = get(c, i, 0) & get(c, i, 1); c.logic(v, w); set(c, i, 0, v) }
        M::Or => { let w = width(i, 0); let v = get(c, i, 0) | get(c, i, 1); c.logic(v, w); set(c, i, 0, v) }
        M::Xor => { let w = width(i, 0); let v = get(c, i, 0) ^ get(c, i, 1); c.logic(v, w); set(c, i, 0, v) }
        M::Cmp => { let w = width(i, 0); let (a, b) = (get(c, i, 0), get(c, i, 1)); c.sub(a, b, w); }
        M::Test => { let w = width(i, 0); let v = get(c, i, 0) & get(c, i, 1); c.logic(v, w); }
        M::Lea => { let a = ea(c, i); set(c, i, 0, a) }
        M::Inc => un!(inc), M::Dec => un!(dec), M::Neg => un!(neg),
        M::Not => { let v = !get(c, i, 0); set(c, i, 0, v) }
        M::Shl | M::Sal => sh!(shl), M::Shr => sh!(shr), M::Sar => sh!(sar), M::Rol => sh!(rol), M::Ror => sh!(ror), M::Rcl => sh!(rcl), M::Rcr => sh!(rcr),
        M::Shld => { let (a, b, n) = (get(c, i, 0), get(c, i, 1), get(c, i, 2)); let v = c.shld(a, b, n); set(c, i, 0, v) }
        M::Shrd => { let (a, b, n) = (get(c, i, 0), get(c, i, 1), get(c, i, 2)); let v = c.shrd(a, b, n); set(c, i, 0, v) }
        M::Movzx => { let v = get(c, i, 1); set(c, i, 0, v) }
        M::Movsx => { let w = width(i, 1); let v = get(c, i, 1); set(c, i, 0, (((v << (32 - w)) as i32) >> (32 - w)) as u32) }
        M::Imul => match i.op_count() { 1 => { let v = get(c, i, 0); c.mul1(v, width(i, 0), true) } n => { let (a, b) = (get(c, i, n - 2), get(c, i, n - 1)); let v = c.imul(a, b, width(i, 0)); set(c, i, 0, v) } },
        M::Mul => { let v = get(c, i, 0); c.mul1(v, width(i, 0), false) }
        M::Div => { let v = get(c, i, 0); c.eip = i.ip32(); c.div1(v, width(i, 0), false) }
        M::Idiv => { let v = get(c, i, 0); c.eip = i.ip32(); c.div1(v, width(i, 0), true) }
        M::Cdq => c.r[2] = ((c.r[0] as i32) >> 31) as u32, M::Cwde => c.r[0] = c.r[0] as i16 as i32 as u32, M::Cbw => { let v = c.r[0] as i8 as i32 as u32; c.s16(0, v) } M::Cwd => { let v = ((c.r[0] as i16) >> 15) as u32; c.s16(2, v) }
        M::Xchg => { let (a, b) = (get(c, i, 0), get(c, i, 1)); set(c, i, 0, b); set(c, i, 1, a) }
        M::Xadd => { let (a, b) = (get(c, i, 0), get(c, i, 1)); let v = c.add(a, b, width(i, 0)); set(c, i, 1, a); set(c, i, 0, v) }
        M::Cmpxchg => { let w = width(i, 0); let d = get(c, i, 0); let a = if w == 32 { c.r[0] } else { c.r[0] & ((1 << w) - 1) }; c.sub(a, d, w); if a == d { let v = get(c, i, 1); set(c, i, 0, v) } else { match w { 8 => c.s8(0, d), 16 => c.s16(0, d), _ => c.r[0] = d } } }
        M::Bswap => { let v = get(c, i, 0).swap_bytes(); set(c, i, 0, v) }
        M::Bsf => { let (o, v) = (get(c, i, 0), get(c, i, 1)); let v = c.bsf(o, v); set(c, i, 0, v) }
        M::Bsr => { let (o, v) = (get(c, i, 0), get(c, i, 1)); let v = c.bsr(o, v); set(c, i, 0, v) }
        M::Bt | M::Bts | M::Btr | M::Btc if i.op0_kind() == OpKind::Register || i.op1_kind() != OpKind::Register => { let (a, n) = (get(c, i, 0), get(c, i, 1) & (width(i, 0) - 1)); c.cf = a >> n & 1; match i.mnemonic() { M::Bts => set(c, i, 0, a | 1 << n), M::Btr => set(c, i, 0, a & !(1 << n)), M::Btc => set(c, i, 0, a ^ 1 << n), _ => {} } }
        M::Bt | M::Bts | M::Btr | M::Btc if width(i, 0) == 32 => { let n = get(c, i, 1) as i32; let a = ea(c, i).wrapping_add(((n >> 5) * 4) as u32); let m = 1u32 << (n & 31); let v = unsafe { rd32(a) }; c.cf = (v & m != 0) as u32; let r = match i.mnemonic() { M::Bts => v | m, M::Btr => v & !m, M::Btc => v ^ m, _ => v }; unsafe { wr32(a, r) } }
        M::Leave => { c.r[ESP] = c.r[EBP]; c.r[EBP] = c.pop() }
        M::Enter => { let n = i.immediate16() as u32; let v = c.r[EBP]; c.push(v); c.r[EBP] = c.r[ESP]; c.r[ESP] = c.r[ESP].wrapping_sub(n) }
        M::Pushad => { let e = c.r[ESP]; for k in 0..8 { let v = if k == 4 { e } else { c.r[k] }; c.push(v) } }
        M::Popad => { for k in (0..8).rev() { let v = c.pop(); if k != 4 { c.r[k] = v } } }
        M::Pushfd => { let f = c.flags(); c.push(f) } M::Popfd => { let f = c.pop(); c.set_flags(f) }
        M::Lahf => { let f = c.flags(); c.s8(4, f) } M::Sahf => { let f = c.g8(4); c.set_ah_flags(f) }
        M::Clc => c.cf = 0, M::Stc => c.cf = 1, M::Cmc => c.cf ^= 1, M::Cld => c.df = 0, M::Std => c.df = 1,
        M::Nop | M::Wait | M::Fnop | M::Pause | M::Emms | M::Femms | M::Prefetchnta | M::Prefetcht0 | M::Prefetcht1 | M::Prefetcht2 | M::Sfence => {}
        M::Cpuid => c.cpuid(), M::Rdtsc => c.rdtsc(),
        M::Xlatb => { let v = rd8(ea(c, i)); c.s8(0, v) }
        M::Salc => { let v = if c.cf != 0 { 0xff } else { 0 }; c.s8(0, v) }
        M::Movsb => strop!(movs, rep_movs, 1), M::Movsw => strop!(movs, rep_movs, 2), M::Movsd if i.code() == Code::Movsd_m32_m32 => strop!(movs, rep_movs, 4),
        M::Stosb => strop!(stos, rep_stos, 1), M::Stosw => strop!(stos, rep_stos, 2), M::Stosd => strop!(stos, rep_stos, 4),
        M::Lodsb => strop!(lods, rep_lods, 1), M::Lodsw => strop!(lods, rep_lods, 2), M::Lodsd => strop!(lods, rep_lods, 4),
        M::Cmpsb | M::Cmpsw | M::Cmpsd => { let w = match i.mnemonic() { M::Cmpsb => 1, M::Cmpsw => 2, _ => 4 }; if rep { c.rep_cmps(w, !i.has_repne_prefix()) } else { c.cmps(w) } }
        M::Scasb | M::Scasw | M::Scasd => { let w = match i.mnemonic() { M::Scasb => 1, M::Scasw => 2, _ => 4 }; if rep { c.rep_scas(w, !i.has_repne_prefix()) } else { c.scas(w) } }
        // x87
        M::Fld => { let v = if i.op0_kind() == OpKind::Memory { fmem(c, i) } else { c.st(sti(i.op0_register())) }; c.fpush(v) }
        M::Fild => { let v = fmem(c, i); c.fpush(v) }
        M::Fst | M::Fstp => {
            let v = c.st(0);
            if i.op0_kind() == OpKind::Memory { let a = ea(c, i); match i.memory_size() { MemorySize::Float32 => wr32(a, (v as f32).to_bits()), MemorySize::Float64 => wr64(a, v.to_bits()), _ => c.fst80(a, v) } } else { c.sst(sti(i.op0_register()), v) }
            if i.mnemonic() == M::Fstp { c.fpop(); }
        }
        M::Fist | M::Fistp | M::Fisttp => {
            let v = c.st(0); let a = ea(c, i); let bits = i.memory_size().size() as u32 * 8; let n = if i.mnemonic() == M::Fisttp { c.toi_trunc(v, bits) } else { c.toi(v, bits) };
            match bits { 16 => wr16(a, n as u32), 32 => wr32(a, n as u32), _ => wr64(a, n as u64) } if i.mnemonic() != M::Fist { c.fpop(); }
        }
        M::Fld1 => c.fpush(1.), M::Fldz => c.fpush(0.), M::Fldpi => c.fpush(std::f64::consts::PI), M::Fldl2e => c.fpush(std::f64::consts::LOG2_E), M::Fldln2 => c.fpush(std::f64::consts::LN_2), M::Fldlg2 => c.fpush(std::f64::consts::LOG10_2), M::Fldl2t => c.fpush(std::f64::consts::LOG2_10),
        M::Fadd | M::Fiadd => farith!(|a, b| a + b, false), M::Faddp => farith!(|a, b| a + b, true),
        M::Fmul | M::Fimul => farith!(|a, b| a * b, false), M::Fmulp => farith!(|a, b| a * b, true),
        M::Fsub | M::Fisub => farith!(|a, b| a - b, false), M::Fsubp => farith!(|a, b| a - b, true),
        M::Fsubr | M::Fisubr => farith!(|a, b| b - a, false), M::Fsubrp => farith!(|a, b| b - a, true),
        M::Fdiv | M::Fidiv => farith!(|a, b| a / b, false), M::Fdivp => farith!(|a, b| a / b, true),
        M::Fdivr | M::Fidivr => farith!(|a, b| b / a, false), M::Fdivrp => farith!(|a, b| b / a, true),
        M::Fcom | M::Fucom | M::Ficom => fcmp!(0), M::Fcomp | M::Fucomp | M::Ficomp => fcmp!(1), M::Fcompp | M::Fucompp => fcmp!(2),
        M::Ftst => { let a = c.st(0); c.fcom(a, 0.) }
        M::Fcomi | M::Fucomi | M::Fcomip | M::Fucomip => { let (a, b) = (c.st(0), c.st(sti(i.op1_register()))); c.fcomi(a, b); if matches!(i.mnemonic(), M::Fcomip | M::Fucomip) { c.fpop(); } }
        M::Fnstsw => { let v = c.fsw(); set(c, i, 0, v) } M::Fnstcw => { let v = c.fcw; wr16(ea(c, i), v) } M::Fldcw => c.fcw = rd16(ea(c, i)),
        M::Fchs => { let v = -c.st(0); c.sst(0, v) } M::Fabs => { let v = c.st(0).abs(); c.sst(0, v) } M::Fsqrt => { let v = c.st(0).sqrt(); c.sst(0, v) }
        M::Frndint => { let v = c.round(c.st(0)); c.sst(0, v) }
        M::Fxch => c.fxch(if i.op_count() > 1 { sti(i.op1_register()) } else { 1 }),
        M::Fsin => c.fsin(), M::Fcos => c.fcos(), M::Fsincos => c.fsincos(), M::Fptan => c.fptan(), M::Fpatan => c.fpatan(), M::Fyl2x => c.fyl2x(), M::Fyl2xp1 => c.fyl2xp1(), M::F2xm1 => c.f2xm1(), M::Fscale => c.fscale(), M::Fxtract => c.fxtract(),
        M::Fprem => c.fprem(false), M::Fprem1 => c.fprem(true), M::Fxam => c.fxam(), M::Ffree | M::Fnclex => {} M::Fdecstp => c.top = c.top.wrapping_sub(1) & 7, M::Fincstp => c.top = (c.top + 1) & 7,
        M::Fbstp => { let a = ea(c, i); c.fbstp(a) } M::Fninit => c.fninit(),
        M::Fnstenv => { let a = ea(c, i); c.fnstenv(a) } M::Fldenv => { let a = ea(c, i); c.fldenv(a) } M::Fnsave => { let a = ea(c, i); c.fnsave(a) } M::Frstor => { let a = ea(c, i); c.frstor(a) }
        // MMX moves
        M::Movd if i.op_register(0) < R::XMM0 && i.op_register(1) < R::XMM0 || is_mm(i.op_register(0)) || is_mm(i.op_register(1)) => { let v = mget(c, i, 1) & 0xffff_ffff; mset(c, i, v, 4) }
        M::Movq if is_mm(i.op_register(0)) || is_mm(i.op_register(1)) => { let v = mget(c, i, 1); mset(c, i, v, 8) }
        m => {
            let n = cc(i);
            if n < 16 { let t = c.cond(n); if i.op_count() == 1 { set(c, i, 0, t as u32) } else if t { let v = get(c, i, 1); set(c, i, 0, v) } return }
            if let (Some((f, _)), true) = (mm_fn(m), is_mm(i.op_register(0))) { let v = f(mget(c, i, 0), mget(c, i, 1)); mset(c, i, v, 8); return }
            unsupported(c, i.ip32(), &format!("{i}"))
        }
    }
}
unsafe fn mset(c: &mut Cpu, i: &Instruction, v: u64, n: usize) {
    if i.op0_kind() == OpKind::Register { let r = i.op_register(0); if is_mm(r) { c.mm[r as usize - R::MM0 as usize] = v } else { setr(c, r, v as u32) } }
    else { let a = ea(c, i); if n == 4 { wr32(a, v as u32) } else { wr64(a, v) } }
}
