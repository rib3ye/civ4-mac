//! What was the game doing during a long picture? For the finished app's diary (in tests: topic "stops", with CIV4_HITCH as the limit in ms): a thread of
//! its own looks 50 times a second whether the picture being made is older than 30 ms. Only then it interrupts the game every 4 ms and keeps where it was.
//! Once that picture is finished and took 100 ms or more, the same thread writes down the way through the game's functions on which most of the time went,
//! the busiest functions, and which of the game's Python functions were running. While the game runs smoothly all this costs next to nothing.
use std::{collections::HashMap, sync::{Mutex, OnceLock, atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*}}, time::{Duration, Instant}};
use crate::rd32;
const DEEP: usize = 120; const MANY: usize = 500; const OLD: u64 = 30; const EVERY: u64 = 4; const PYTHON: u32 = 0x1e1b_87bc; // _PyThreadState_Current of python24.dll
struct Look { python: [u32; 8], pc: [usize; DEEP] }
static mut LOOKS: *mut Look = std::ptr::null_mut(); static mut TOP: usize = 0;
static N: AtomicUsize = AtomicUsize::new(MANY); static SERIAL: AtomicU32 = AtomicU32::new(0); static BEGAN: AtomicU64 = AtomicU64::new(0); static TOOK: [AtomicU32; 16] = [const { AtomicU32::new(0) }; 16];
/// False while the player is in another program: then the game makes no pictures at all.
pub static FRONT: AtomicBool = AtomicBool::new(true);
static INPUT: AtomicU64 = AtomicU64::new(0); static KIND: AtomicU32 = AtomicU32::new(0);
/// Modules and exported functions, copied by the game's thread so that the other one needs no lock.
#[derive(Default)] struct Names { mods: Vec<(u32, u32, String)>, exports: HashMap<u32, String> }
static NAMES: Mutex<Option<Names>> = Mutex::new(None);
fn now() -> u64 { static T: OnceLock<Instant> = OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_micros() as u64 }
fn on() -> bool { crate::diary::on() || crate::on!("stops") }
fn limit() -> u32 { if crate::diary::on() { 100 } else { crate::prof::limit(100.) as u32 } }

/// The player did something: 1 click, 2 right click, 3 key, 4 wheel, 5 another mouse button.
pub fn input(kind: u32) { KIND.store(kind, Relaxed); INPUT.store(now(), Relaxed) }
/// For the line of a slow picture that took `ms`: what the player did shortly before it began or during it.
pub fn before(ms: u32) -> String { let (t, i) = (now(), INPUT.load(Relaxed)); if i == 0 || t - i > ms as u64 * 1000 + 1_000_000 { return String::new() } let k = ["", "click", "right click", "key", "wheel", "mouse button"][KIND.load(Relaxed) as usize % 6]; format!("; {k} {} ms before its end", (t - i) / 1000) }

/// Called by the game's thread after every picture, with the lock held.
pub unsafe fn picture(dt: Duration) { if !on() { return } let ms = dt.as_millis() as u32;
    if LOOKS.is_null() { let me = libc::pthread_self(); TOP = libc::pthread_get_stackaddr_np(me) as usize; LOOKS = libc::mmap(std::ptr::null_mut(), MANY * std::mem::size_of::<Look>(), 3, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) as *mut _;
        let mut s: libc::sigaction = std::mem::zeroed(); s.sa_sigaction = look as usize; s.sa_flags = libc::SA_RESTART | libc::SA_SIGINFO; libc::sigaction(libc::SIGPROF, &s, std::ptr::null_mut()); let me = me as usize; let _ = std::thread::Builder::new().name("stops".into()).spawn(move || watch(me)); }
    if ms >= limit() { let l = crate::loader::ld(); let b = crate::hold(); { let mut g = NAMES.lock().unwrap(); if g.as_ref().is_none_or(|n| n.mods.len() != l.mods.len()) { let mut n = Names::default(); for m in &l.mods { n.mods.push((m.base, m.base + m.size, m.name.clone())); for (e, a) in &m.exports { n.exports.insert(*a, e.clone()); } } *g = Some(n) } } crate::busy(b) }
    let s = SERIAL.load(Relaxed).wrapping_add(1); TOOK[s as usize & 15].store(ms, Relaxed); BEGAN.store(now(), Relaxed); SERIAL.store(s, Release) }

/// Where is the game right now? Runs on the game's thread, in between two of its instructions: only reads.
extern "C" fn look(_: i32, _: *mut libc::siginfo_t, u: *mut libc::c_void) { unsafe { let n = N.load(Relaxed); if n >= MANY { return } let b = &mut *LOOKS.add(n); let s = &(*(*(u as *mut libc::ucontext_t)).uc_mcontext).__ss; b.pc[0] = s.__pc as usize; b.pc[1] = s.__lr as usize; let mut f = s.__fp as usize; let mut k = 2;
    while k < DEEP - 1 && f & 15 == 0 && f > s.__sp as usize && f < TOP - 16 { let (next, ret) = (*(f as *const usize), *((f + 8) as *const usize)); if ret == 0 { break } b.pc[k] = ret; k += 1; if next <= f { break } f = next } b.pc[k] = 0;
    let mut p = 0; let t = rd32(PYTHON); let ok = |x: u32| x > 0xffff && x < 0xffff_0000; let mut f = if ok(t) { rd32(t + 8) } else { 0 }; while p < 8 && ok(f) { b.python[p] = rd32(f + 0x10); p += 1; f = rd32(f + 0xc) } if p < 8 { b.python[p] = 0 }
    N.store(n + 1, Release) } }

fn watch(game: usize) { let mut names = HashMap::new(); let mut lines = 0; loop { std::thread::sleep(Duration::from_millis(20)); let s = SERIAL.load(Acquire); if !FRONT.load(Relaxed) || now() - BEGAN.load(Relaxed) < OLD * 1000 { continue }
    N.store(0, Relaxed); while SERIAL.load(Acquire) == s && N.load(Relaxed) < MANY { unsafe { libc::pthread_kill(game as libc::pthread_t, libc::SIGPROF); } std::thread::sleep(Duration::from_millis(EVERY)) }
    while SERIAL.load(Acquire) == s { std::thread::sleep(Duration::from_millis(50)) } std::thread::sleep(Duration::from_millis(2)); let n = N.swap(MANY, Acquire).min(MANY); std::thread::sleep(Duration::from_millis(1));
    let ms = TOOK[s.wrapping_add(1) as usize & 15].load(Relaxed); if ms < limit() || n < 3 || lines >= 300 { continue } lines += 1; let t = tell(unsafe { std::slice::from_raw_parts(LOOKS, n) }, &mut names); if crate::diary::on() { crate::diary::note(&format!("    {ms} ms: {t}")) } else { eprintln!("[stops] {ms} ms: {t}") } } }

/// Start address and name of the function around `pc`.
fn name(pc: usize) -> (usize, String) { unsafe { let mut i: libc::Dl_info = std::mem::zeroed(); if libc::dladdr(pc as *const _, &mut i) == 0 || i.dli_sname.is_null() { return (pc, String::new()) } let s = std::ffi::CStr::from_ptr(i.dli_sname).to_string_lossy(); let at = i.dli_saddr as usize;
    if let Some(a) = s.strip_prefix("f_").and_then(|x| u32::from_str_radix(x, 16).ok()) { let g = NAMES.lock().unwrap(); let Some(n) = g.as_ref() else { return (at, format!("{a:x}")) }; if let Some(e) = n.exports.get(&a) { let mut p = e.trim_start_matches('?').split("@@").next().unwrap().split('@'); let f = p.next().unwrap_or(""); return (at, match p.next() { Some(c) => format!("{c}::{f}"), None => f.into() }) }
        return (at, match n.mods.iter().find(|m| a >= m.0 && a < m.1) { Some(m) if m.0 == 0x40_0000 => format!("{a:x}"), Some(m) => format!("{}:{a:x}", if m.2.contains("gamecore") { "rules" } else { m.2.split('.').next().unwrap() }), None => format!("{a:x}") }) }
    // our own functions: _ZN2rt3gpu3Gpu4draw17h…E
    if let Some(mut r) = s.strip_prefix("_ZN") { let mut v = vec![]; while let Some(d) = r.find(|c: char| !c.is_ascii_digit()).filter(|d| *d > 0) { let n: usize = r[..d].parse().unwrap_or(0); if d + n > r.len() { break } v.push(&r[d..d + n]); r = &r[d + n..] } if v.last().is_some_and(|x| x.len() == 17 && x.starts_with('h')) { v.pop(); } let k = v.len().saturating_sub(2); return (at, format!("[{}]", v[k..].join("::"))) }
    if let Some(r) = s.strip_prefix("_R") { fn last(r: &str) -> Option<(&str, &str)> { (1..r.len()).find_map(|k| { let i = r.len() - k; let t = r.get(i..)?; let d = k.to_string(); (r.get(..i)?.ends_with(&d) && !t.as_bytes()[0].is_ascii_digit()).then(|| (&r[..i - d.len()], t)) }) } if let Some((r, f)) = last(r) { return (at, match last(r) { Some((_, m)) => format!("[{m}::{f}]"), None => format!("[{f}]") }) } }
    (at, format!("[{s}]")) } }

#[derive(Default)] struct Node { n: usize, kids: HashMap<usize, Node> }
fn tell(looks: &[Look], names: &mut HashMap<usize, (usize, String)>) -> String { let all = looks.len(); let mut root = Node::default(); let mut own: HashMap<usize, usize> = HashMap::new(); let mut text: HashMap<usize, String> = HashMap::new();
    for l in looks { let mut v: Vec<usize> = vec![]; for (k, &pc) in l.pc.iter().enumerate().take_while(|x| *x.1 != 0) { let e = names.entry(pc).or_insert_with(|| name(if k == 0 { pc } else { pc - 1 })); if k == 1 && Some(&e.0) == v.first() { continue } if v.last() == Some(&e.0) { continue } text.entry(e.0).or_insert_with(|| e.1.clone()); v.push(e.0) }
        if let Some(a) = v.first() { *own.entry(*a).or_default() += 1 } let mut t = &mut root; for a in v.iter().rev() { t = t.kids.entry(*a).or_default(); t.n += 1 } }
    // The way that took most of the time; a step is worth a word if time branches off there, and the last few always are.
    let mut way: Vec<(usize, String)> = vec![]; let mut t = &root; while let Some((a, k)) = t.kids.iter().max_by_key(|x| x.1.n) { if k.n * 5 < all { break } way.push((k.n, text[a].clone())); t = k }
    way.retain(|w| !w.1.is_empty()); let from = way.iter().rposition(|w| matches!(&w.1[..], "[thread_start]" | "8f47fa" | "4d6f20" | "686bb0" | "414e60")).map_or(0, |i| (i + 1).min(way.len() - 1)); let way = &way[from..]; let m = way.len();
    let mut path = vec![]; let mut last = 0; for (i, (n, s)) in way.iter().enumerate() { let falls = i > 0 && way[i - 1].0 > n + all / 20; if i == 0 || falls || i + 8 >= m || i + 1 < m && *n > way[i + 1].0 + all / 20 { path.push(if last == *n { s.clone() } else { format!("{}% {s}", n * 100 / all) }); last = *n } }
    let mut o: Vec<_> = own.into_iter().filter(|x| !text[&x.0].is_empty()).collect(); o.sort_by_key(|x| std::cmp::Reverse(x.1)); let busy = o.iter().take(5).map(|(a, n)| format!("{}% {}", n * 100 / all, text[a])).collect::<Vec<_>>();
    let mut py: HashMap<u32, (usize, usize)> = HashMap::new(); for l in looks { let mut seen = vec![]; for (i, &c) in l.python.iter().enumerate().take_while(|x| *x.1 != 0) { if !seen.contains(&c) { seen.push(c); let e = py.entry(c).or_default(); e.0 += 1; e.1 += i } } }
    let mut p: Vec<_> = py.into_iter().filter(|x| x.1.0 * 5 >= all).collect(); p.sort_by_key(|x| (std::cmp::Reverse(x.1.0), std::cmp::Reverse(x.1.1 / x.1.0))); let p = p.iter().take(5).filter(|x| x.0 < 0xffff_0000).filter_map(|(c, (n, _))| Some(format!("{}% {} {}", n * 100 / all, word(unsafe { rd32(c + 0x30) })?.rsplit(['/', '\\', ':']).next().unwrap(), word(unsafe { rd32(c + 0x34) })?))).collect::<Vec<_>>();
    format!("looked {all} times; {}; busiest: {}{}", path.join(" > "), busy.join(", "), if p.is_empty() { String::new() } else { format!("; Python: {}", p.join(", ")) }) }
/// A Python string object, if it looks like a name.
fn word(o: u32) -> Option<String> { if !(0x10000..0xffff_0000).contains(&o) { return None } /* its code may be gone by now, then anything can stand there */ unsafe { let n = rd32(o + 8); if n == 0 || n > 200 { return None } let s: String = (0..n).map(|i| *crate::p::<u8>(o + 0x14 + i) as char).collect(); s.chars().all(|c| c.is_ascii_graphic() || c == ' ').then_some(s) } }
