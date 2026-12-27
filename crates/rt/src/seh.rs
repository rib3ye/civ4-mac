//! Structured exception handling: walks the guest's fs:[0] chain.
use crate::{loader::ld, log, mem}; use x86::*;
const END: u32 = 0xFFFF_FFFF;
/// Raise an exception in the guest. Returns if a handler asked to continue execution.
pub unsafe fn raise(c: &mut Cpu, code: u32, flags: u32, args: &[u32]) {
    let esp = c.r[4]; log!("seh", "raise {code:#x} {args:x?} from {}", ld().describe(rd32(esp)));
    if topic_throw(code) && args.len() >= 3 { log!("seh", "  C++ type {}", type_name(args[2])); }
    c.r[4] = (c.r[4] - 0x400) & !15; let rec = c.r[4]; mem::fill(rec, 0, 0x400);
    wr32(rec, code); wr32(rec + 4, flags & 1); wr32(rec + 12, rd32(esp)); wr32(rec + 16, args.len() as u32); for (i, &a) in args.iter().enumerate() { wr32(rec + 20 + 4 * i as u32, a) }
    let ctx = rec + 0x60; wr32(ctx, 0x10007); wr32(ctx + 0x9c, c.r[7]); wr32(ctx + 0xa0, c.r[6]); wr32(ctx + 0xa4, c.r[3]); wr32(ctx + 0xa8, c.r[2]); wr32(ctx + 0xac, c.r[1]); wr32(ctx + 0xb0, c.r[0]); wr32(ctx + 0xb4, c.r[5]); wr32(ctx + 0xb8, rd32(esp)); wr32(ctx + 0xc4, esp + 4);
    let mut f = rd32(c.fs); let disp = rec + 0x3f0;
    while f != END {
        let h = rd32(f + 4); let r = c.invoke(h, &[rec, f, ctx, disp]); if c.eip == UNWIND { return }
        match r { 0 => { c.r[4] = esp; return } _ => {} } f = rd32(f);
    }
    eprintln!("unhandled exception {code:#x} {args:x?}{}", if topic_throw(code) && args.len() >= 3 { format!(" C++ {}", type_name(args[2])) } else { String::new() }); c.r[4] = esp; backtrace(c); std::process::abort()
}
fn topic_throw(code: u32) -> bool { code == 0xE06D_7363 }
unsafe fn type_name(info: u32) -> String { if info == 0 { return "rethrow".into() } let arr = rd32(info + 12); let t = rd32(arr + 4); crate::text::a(rd32(t + 4) + 8) }
/// RtlUnwind: tell every frame below `target` to clean up, then unlink it.
pub unsafe fn unwind(c: &mut Cpu, target: u32, rec: u32) {
    let esp = c.r[4]; c.r[4] = (c.r[4] - 0x400) & !15; let mine = c.r[4]; mem::fill(mine, 0, 0x400); let ctx = mine + 0x60;
    let rec = if rec != 0 { rec } else { wr32(mine, 0xC000_0027); mine }; wr32(rec + 4, rd32(rec + 4) | 2 | if target == 0 { 4 } else { 0 });
    wr32(ctx, 0x10007); wr32(ctx + 0xb4, c.r[5]); let mut f = rd32(c.fs);
    while f != END && f != target { let n = rd32(f); let h = rd32(f + 4); c.invoke(h, &[rec, f, ctx, mine + 0x3f0]); if c.eip == UNWIND { return } wr32(c.fs, n); f = n }
    c.r[4] = esp;
}
pub fn backtrace(c: &Cpu) { unsafe {
    eprintln!("eax {:08x} ecx {:08x} edx {:08x} ebx {:08x} esp {:08x} ebp {:08x} esi {:08x} edi {:08x}", c.r[0], c.r[1], c.r[2], c.r[3], c.r[4], c.r[5], c.r[6], c.r[7]);
    // return addresses: stack words that follow a call instruction
    let mut n = 0; let mut a = c.r[4] & !3; let top = rd32(c.fs + 4); while a < top && n < 40 { let v = rd32(a); if let Some(m) = ld().at(v) { if m.sections.iter().any(|s| s.2 & 0x2000_0000 != 0 && v - m.base >= s.0 && v - m.base < s.0 + s.1) && is_ret(v) { eprintln!("  [{a:08x}] {}", ld().describe(v)); n += 1 } } a += 4 }
} }
unsafe fn is_ret(v: u32) -> bool { rd8(v - 5) == 0xe8 || (rd8(v - 6) == 0xff && rd8(v - 5) & 0x38 == 0x10) || (rd8(v - 3) == 0xff && rd8(v - 2) & 0x38 == 0x10) || (rd8(v - 2) == 0xff && rd8(v - 1) & 0x38 == 0x10) }
