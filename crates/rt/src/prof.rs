//! Test aid: topic "hitch" prints every picture that took longer than CIV4_HITCH ms (40) and where its time went: per Windows function,
//! without the functions called inside it, and a few parts with a name of their own (`part`). What is left over is the game's own code.
use std::{cell::RefCell, collections::HashMap, time::Instant};
#[derive(Default)] struct P { stack: Vec<(&'static str, Instant, u64)>, sum: HashMap<&'static str, (u64, u32)>, last: Option<Instant> }
thread_local! { static P: RefCell<P> = RefCell::default(); }
/// CIV4_HITCH, the time in ms from which a picture counts as slow (also for the topic "fps").
pub fn limit(or: f64) -> f64 { static MIN: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new(); MIN.get_or_init(|| std::env::var("CIV4_HITCH").ok().and_then(|v| v.parse().ok())).unwrap_or(or) }
pub fn on() -> bool { crate::on!("hitch") }
pub fn enter(n: &'static str) { P.with(|p| p.borrow_mut().stack.push((n, Instant::now(), 0))) }
pub fn leave() { P.with(|p| { let p = &mut *p.borrow_mut(); if let Some((n, t, inner)) = p.stack.pop() { let d = t.elapsed().as_nanos() as u64; let e = p.sum.entry(n).or_default(); e.0 += d.saturating_sub(inner); e.1 += 1; if let Some(x) = p.stack.last_mut() { x.2 += d } } }) }
/// Time spent in `f` gets a line of its own.
pub fn part<T>(n: &'static str, f: impl FnOnce() -> T) -> T { if !on() { return f() } enter(n); let r = f(); leave(); r }
/// Called once a picture, by the thread that draws.
pub fn picture(frame: u32) { P.with(|p| { let p = &mut *p.borrow_mut(); let now = Instant::now(); static T0: std::sync::OnceLock<Instant> = std::sync::OnceLock::new(); let t0 = *T0.get_or_init(Instant::now);
    if let Some((n, t, inner)) = p.stack.last_mut() { let d = (now - *t).as_nanos() as u64; let e = p.sum.entry(*n).or_default(); e.0 += d.saturating_sub(*inner); e.1 += 1; *t = now; *inner = 0 }
    let min = limit(40.);
    if let Some(l) = p.last { let ms = (now - l).as_secs_f64() * 1e3; if ms >= min { let mut v: Vec<_> = p.sum.iter().map(|(n, x)| (*n, x.0 as f64 / 1e6, x.1)).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); let all: f64 = v.iter().map(|x| x.1).sum();
        eprintln!("[hitch] {:.2} s, picture {frame}: {ms:.0} ms, game code {:.0}{}", (now - t0).as_secs_f64(), (ms - all).max(0.), v.iter().take(9).filter(|x| x.1 >= 0.5).map(|x| format!(", {} {:.1} ({})", x.0, x.1, x.2)).collect::<String>()); if crate::on!("sample") { tree(ms) } } }
    if crate::on!("pc") { places(frame) }
    if crate::on!("sample") { if unsafe { BUF.is_null() } { start() } N.store(0, Relaxed) }
    p.last = Some(Instant::now()); p.sum.clear() }) }

// Topic "sample" (with or, for true times, without "hitch"): interrupt the game about 1,400 times a second and print where it was during each slow picture, as a tree of the functions of the original game.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed}; const DEEP: usize = 120; const MANY: usize = 40_000;
static mut BUF: *mut [usize; DEEP] = std::ptr::null_mut(); static N: AtomicUsize = AtomicUsize::new(MANY); static mut TOP: usize = 0;
extern "C" fn sampled(_: i32, _: *mut libc::siginfo_t, u: *mut libc::c_void) { unsafe { let n = N.load(Relaxed); if n >= MANY { return } N.store(n + 1, Relaxed); let b = &mut *BUF.add(n); let s = &(*(*(u as *mut libc::ucontext_t)).uc_mcontext).__ss; b[0] = s.__pc as usize; b[1] = s.__lr as usize; let mut f = s.__fp as usize; let mut k = 2;
    while k < DEEP - 1 && f & 15 == 0 && f > s.__sp as usize && f < TOP - 16 { let (next, ret) = (*(f as *const usize), *((f + 8) as *const usize)); if ret == 0 { break } b[k] = ret; k += 1; if next <= f { break } f = next } b[k] = 0 } }
fn start() { unsafe { let me = libc::pthread_self(); TOP = libc::pthread_get_stackaddr_np(me) as usize; BUF = libc::mmap(std::ptr::null_mut(), MANY * std::mem::size_of::<[usize; DEEP]>(), 3, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) as *mut _; let mut s: libc::sigaction = std::mem::zeroed(); s.sa_sigaction = sampled as usize; s.sa_flags = libc::SA_RESTART | libc::SA_SIGINFO; libc::sigaction(libc::SIGPROF, &s, std::ptr::null_mut()); let me = me as usize;
    std::thread::spawn(move || loop { std::thread::sleep(std::time::Duration::from_micros(600)); if N.load(Relaxed) < MANY { libc::pthread_kill(me as libc::pthread_t, libc::SIGPROF); } }); } }
fn name(pc: usize) -> (usize, String) { thread_local! { static C: RefCell<HashMap<usize, (usize, String)>> = RefCell::default(); } C.with(|c| c.borrow_mut().entry(pc).or_insert_with(|| unsafe { let mut i: libc::Dl_info = std::mem::zeroed(); if libc::dladdr(pc as *const _, &mut i) == 0 || i.dli_sname.is_null() { return (pc, "?".into()) } let s = std::ffi::CStr::from_ptr(i.dli_sname).to_string_lossy().into_owned();
    let s = match s.strip_prefix("f_").and_then(|x| u32::from_str_radix(x, 16).ok()) { Some(a) => { let l = crate::loader::ld(); let m = l.at(a); let e = m.and_then(|m| m.exports.iter().find(|x| *x.1 == a).map(|x| x.0.clone())); format!("{}:{a:x}{}", m.map(|m| m.name.split('.').next().unwrap()).unwrap_or(""), e.map(|e| format!(" {}", e.split("@@").next().unwrap())).unwrap_or_default()) } None => s }; (i.dli_saddr as usize, s) }).clone()) }
#[derive(Default)] struct Node { n: u32, own: u32, kids: HashMap<usize, Node> }
fn show(k: usize, t: &Node, names: &HashMap<usize, String>, depth: usize, min: u32, per: f64) { let mut v: Vec<_> = t.kids.iter().filter(|x| x.1.n >= min).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1.n)); let _ = k; for (a, x) in v { let skip = x.kids.len() == 1 && x.own * 20 < x.n && x.kids.values().next().unwrap().n * 20 >= x.n * 19; if !skip { eprintln!("  {:6.1} ms {}{} {}", x.n as f64 * per, " ".repeat(depth.min(60)), names[a], if x.own * 10 >= x.n { format!("(itself {:.1})", x.own as f64 * per) } else { String::new() }) } show(*a, x, names, depth + !skip as usize, min, per) } }
/// Topic "pc": the machine instructions of this program at which the game was interrupted, counted over the whole run and written to `pc.txt` in the
/// player's folder every 100 pictures (addresses as in the program file). CIV4_PC=<n>: count from picture n on.
fn places(frame: u32) { static mut C: Option<HashMap<usize, u32>> = None; unsafe { if BUF.is_null() { start() } let c = (*std::ptr::addr_of_mut!(C)).get_or_insert_with(HashMap::new); let n = N.swap(MANY, Relaxed).min(MANY); static FROM: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); if n < MANY && frame > *FROM.get_or_init(|| std::env::var("CIV4_PC").ok().and_then(|v| v.parse().ok()).unwrap_or(0)) { for i in 0..n { *c.entry((*BUF.add(i))[0]).or_default() += 1 } } N.store(0, Relaxed);
    if frame % 100 == 0 { extern "C" { fn _dyld_get_image_vmaddr_slide(i: u32) -> isize; } let d = _dyld_get_image_vmaddr_slide(0) as usize; let mut v: Vec<_> = c.iter().collect(); v.sort(); let _ = std::fs::write(format!("{}/pc.txt", std::env::var("CIV4_USER").unwrap_or(".".into())), v.iter().map(|(a, n)| format!("{:x} {n}\n", a.wrapping_sub(d))).collect::<String>()); } } }
/// Print the samples taken since the last picture.
fn tree(ms: f64) { let n = N.swap(MANY, Relaxed); if n == 0 || n >= MANY { return } let per = ms / n as f64; let mut root = Node::default(); let mut names = HashMap::new(); let mut own: HashMap<usize, u32> = HashMap::new();
    for i in 0..n { let b = unsafe { &*BUF.add(i) }; let mut v = vec![]; for (k, &pc) in b.iter().enumerate().take_while(|x| *x.1 != 0) { let (a, s) = name(if k == 0 { pc } else { pc - 1 }); if k == 1 && (a == v[0] || b[2] != 0 && name(b[2] - 1).0 == a) { continue } names.entry(a).or_insert(s); v.push(a) } *own.entry(v[0]).or_default() += 1; let mut t = &mut root; let last = v.len() - 1; for (k, a) in v.iter().rev().enumerate() { t = t.kids.entry(*a).or_default(); t.n += 1; if k == last { t.own += 1 } } }
    show(0, &root, &names, 0, (n as u32 / 40).max(1), per); let mut o: Vec<_> = own.into_iter().collect(); o.sort_by_key(|x| std::cmp::Reverse(x.1)); eprintln!("  busiest: {}", o.iter().take(45).map(|(a, k)| format!("{} {:.1}", names[a], *k as f64 * per)).collect::<Vec<_>>().join(", ")) }

/// Topic "step": which instructions still go through the interpreter, counted; the busiest are printed now and then.
static STEPS: std::sync::Mutex<Option<HashMap<u32, u64>>> = std::sync::Mutex::new(None);
pub unsafe fn stepped(c: &mut x86::Cpu, a: u32) { let b = x86::hold(); { let mut g = STEPS.lock().unwrap(); *g.get_or_insert_with(HashMap::new).entry(a).or_default() += 1; } x86::busy(b); interp::step_at(c, a) }
pub fn steps() { let Some(m) = STEPS.lock().unwrap().take() else { return }; let mut v: Vec<_> = m.into_iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); eprintln!("[step] {} in all: {}", v.iter().map(|x| x.1).sum::<u64>(), v.iter().take(25).map(|(a, n)| format!("{a:x} {} x{n}", interp::decode(*a))).collect::<Vec<_>>().join(", ")) }

/// Topic `cost`: what a picture costs the processor (all threads) and the graphics card, without waiting for the display; one line every 300 pictures.
pub unsafe fn cost(gpu: &mut f64, frames: u64) { static mut LAST: Option<(std::time::Instant, f64, u64)> = None; if frames % 300 != 0 { return } let mut u: libc::rusage = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_SELF, &mut u); let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6; let cpu = s(u.ru_utime) + s(u.ru_stime); let now = std::time::Instant::now();
    if let Some((t, c, f)) = LAST { let n = (frames - f) as f64 / 1000.; eprintln!("[cost] picture {frames}: {:.2} ms each, processor {:.2} ms, graphics card {:.2} ms", now.duration_since(t).as_secs_f64() / n, (cpu - c) / n, *gpu / n) } LAST = Some((now, cpu, frames)); *gpu = 0. }
