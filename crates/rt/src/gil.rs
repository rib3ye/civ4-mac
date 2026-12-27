//! One guest thread runs at a time. All Windows state is protected by this lock.
//!
//! Turns are handed over in two ways. A thread that calls Windows lets others in at the start of the call (`tick`). A thread that computes
//! without calling Windows, such as the computer players' path search, is interrupted with a signal once somebody has waited for `SLICE`
//! (`stop`), as Windows itself would do. Without that the music breaks up: a thread of the sound library mixes it, 0.8 seconds ahead at most.
use std::sync::{atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed}, Condvar, Mutex, MutexGuard}; use std::time::{Duration, Instant}; use x86::{busy, Cpu, BUSY};
struct St { held: bool, waiting: u32, gen: u64, /** how often the lock was taken */ turns: u64 }
static M: Mutex<St> = Mutex::new(St { held: false, waiting: 0, gen: 0, turns: 0 }); static FREE: Condvar = Condvar::new(); static EVENT: Condvar = Condvar::new(); static TAKEN: Condvar = Condvar::new();
static WANT: AtomicU32 = AtomicU32::new(0); /** thread whose turn it is, 0 for none; changed under `M` */ static HOLDER: AtomicUsize = AtomicUsize::new(0); static mut SINCE: Option<Instant> = None;
const SLICE: Duration = Duration::from_millis(2);
fn me() -> usize { unsafe { libc::pthread_self() as usize } }
/// Wait for a turn.
fn take(mut g: MutexGuard<St>) { g.waiting += 1; WANT.store(g.waiting, Relaxed); let (mut turn, mut since) = (g.turns, Instant::now());
    while g.held { g = FREE.wait_timeout(g, SLICE).unwrap().0; if g.turns != turn { (turn, since) = (g.turns, Instant::now()) } else if g.held && BUSY.load(Relaxed) == 0 && since.elapsed() >= SLICE { unsafe { libc::pthread_kill(HOLDER.load(Relaxed) as libc::pthread_t, libc::SIGURG); } } }
    g.waiting -= 1; WANT.store(g.waiting, Relaxed); g.held = true; g.turns += 1; HOLDER.store(me(), Relaxed); busy(1); unsafe { SINCE = Some(Instant::now()) } TAKEN.notify_all() }
fn give(g: &mut St) { g.held = false; HOLDER.store(0, Relaxed); FREE.notify_one() }
/// `take`, timed for the "hitch" topic.
fn turn(g: MutexGuard<St>) { if crate::prof::on() { crate::prof::enter("waiting for a turn"); take(g); crate::prof::leave() } else { take(g) } }
pub fn acquire() { turn(M.lock().unwrap()) }
pub fn release() { give(&mut M.lock().unwrap()) }
/// Wake every thread blocked in `wait_event`. Callable with or without the lock.
pub fn signal() { let mut g = M.lock().unwrap(); g.gen += 1; drop(g); EVENT.notify_all(); }
/// Give up the lock until `signal` or the timeout.
pub fn wait_event(d: Option<Duration>) {
    let mut g = M.lock().unwrap(); let gen = g.gen; give(&mut g); let end = d.map(|d| Instant::now() + d);
    while g.gen == gen { match end { None => g = EVENT.wait(g).unwrap(), Some(e) => { let n = Instant::now(); if n >= e { break } g = EVENT.wait_timeout(g, e - n).unwrap().0 } } }
    turn(g)
}
/// Run something slow without holding the lock.
pub fn unlocked<T>(f: impl FnOnce() -> T) -> T { release(); let r = f(); acquire(); r }
/// Called on every API entry: hand over when others have waited long enough.
#[inline(always)] pub fn tick(c: &Cpu) { busy(1); unsafe { if crate::mem::WATCH.0 != 0 { crate::mem::watched(c) } crate::crash::CPU = c } if WANT.load(Relaxed) != 0 { yield_if_due() } }
/// Looks at the clock only at every 16th call: with a waiting thread this comes at every request for memory, a million times a second.
#[cold] fn yield_if_due() { static mut N: u32 = 0; unsafe { N = N.wrapping_add(1); if N & 15 != 0 { return } } if unsafe { SINCE }.map(|s| s.elapsed() > Duration::from_micros(1500)).unwrap_or(false) { hand_over() } }
/// Let somebody else go first. The thread that hands over must not take the lock straight back: a waiting thread needs a moment to wake up, and would never get its turn.
fn hand_over() { let mut g = M.lock().unwrap(); if g.waiting == 0 { return } let (t, end) = (g.turns, Instant::now() + Duration::from_millis(20)); give(&mut g); while g.turns == t { let n = Instant::now(); if n >= end { break } g = TAKEN.wait_timeout(g, end - n).unwrap().0 } turn(g) }
/// The signal, on the thread that has had its turn. In guest code it holds none of our locks and none of the system's, so waiting here is safe.
extern "C" fn stop(_: i32) { if BUSY.load(Relaxed) != 0 || HOLDER.load(Relaxed) != me() { return } unsafe { let e = *libc::__error(); hand_over(); busy(0); *libc::__error() = e } }
pub fn init() { unsafe { let mut s: libc::sigaction = std::mem::zeroed(); s.sa_sigaction = stop as usize; s.sa_flags = libc::SA_RESTART; libc::sigaction(libc::SIGURG, &s, std::ptr::null_mut()); } }
