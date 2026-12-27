//! Tables and lists in the game's screens, for example the list of all cities (F1).
//!
//! The exe's table is told about every cell that a screen fills in: CHANGED(5, column, 1, 5, row, 1, 0). It then measures every column that has no width
//! of its own, cell by cell, although only one of them can have changed. For the list of 27 cities that made 88,000 looks at cells, 72,000 measured texts
//! and 0.35 s until it opened. Here only the column of that cell is measured. The others keep the width that the last full round has entered for them, as
//! long as it is the same picture and the same table and nothing but single cells has changed since then. The first cell of every picture still gets a full round.
//! `CIV4_TABLE=0`: as in the original. Topic "table": the widths of all columns after every change, to compare both ways.
use crate::{loader, log, on, rd32}; use x86::*;
/// bool changed(kind, column, columns, kind, row, rows, _), this = the table's window; kind 5 = other contents. Called through the table of functions (slot 156).
const CHANGED: u32 = 0x65b3c0;
/// int width(window, column, _), this = the table's contents: the widest cell. Called through the table of functions (slot 99), by CHANGED for every column from BACK - 6.
const WIDTH: u32 = 0x659110; const BACK: u32 = 0x65be14;
static mut OLD: [Option<GuestFn>; 2] = [None; 2];
/// The table and column that just changed while the other columns are known; the table whose columns are all known, its contents, and in which picture that was found out.
static mut NOW: Option<(u32, u32)> = None; static mut KNOWN: Option<(u32, u32)> = None; static mut MEASURED: u32 = 0; static mut LEFT: u32 = 0; static mut AS_BEFORE: bool = false;
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    AS_BEFORE = std::env::var("CIV4_TABLE").is_ok_and(|v| v == "0"); if AS_BEFORE && !on!("table") { return } let f = |a: u32| tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == a).map(|x| x.1);
    let (Some(c), Some(w)) = (f(CHANGED), f(WIDTH)) else { return }; OLD = [Some(c), Some(w)]; loader::set_fn(CHANGED, changed); loader::set_fn(WIDTH, width)
}
fn picture() -> u32 { unsafe { crate::gpu::g().st.frames } }
unsafe extern "C" fn changed(c: &mut Cpu) {
    let table = c.r[1]; let one = c.arg(0) == 5 && c.arg(2) == 1 && c.arg(3) == 5 && c.arg(5) == 1; let was = NOW; let now = picture(); let what = if on!("table") { let b = hold(); let t = format!("{} {} {} {} {} {}", c.arg(0) as i32, c.arg(1), c.arg(2), c.arg(3) as i32, c.arg(4), c.arg(5)); busy(b); t } else { String::new() };
    NOW = if one && !AS_BEFORE && KNOWN == Some((table, now)) { Some((table, c.arg(1))) } else { None }; KNOWN = None; OLD[0].unwrap()(c); NOW = was; if one { KNOWN = Some((table, now)) }
    if on!("table") { let b = hold(); let (a, e) = (rd32(table + 0x1b8), rd32(table + 0x1bc)); let v: Vec<i32> = if a == 0 { vec![] } else { (a..e).step_by(0x2c).map(|q| rd32(q + 0x20) as i32).collect() }; log!("table", "{} {}: {v:?}", now, what); busy(b) }
}
unsafe extern "C" fn width(c: &mut Cpu) {
    if let Some((table, column)) = NOW { let i = c.arg(1); if i != column && c.arg(0) == table && rd32(c.r[4]) == BACK { let first = rd32(table + 0x1b8); let q = first + i * 0x2c; let w = rd32(q + 0x20);
        if first != 0 && q < rd32(table + 0x1bc) && rd32(q + 0x10) == w && rd32(q + 0x1c) == w { LEFT += 1; c.r[0] = w; return c.ret(12) } } }
    MEASURED += 1; if on!("tables") && MEASURED % 500 == 0 { let b = hold(); log!("tables", "{MEASURED} columns measured, {LEFT} left alone"); busy(b) } OLD[1].unwrap()(c)
}
