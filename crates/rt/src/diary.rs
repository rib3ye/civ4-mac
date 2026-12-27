//! The finished app's diary: errors, slow pictures and how smooth it was, for the last five sessions ("log.txt", "log 1.txt", … in the app's folder of saves and settings).
//! Tests have no diary; they print to the terminal.
use std::{fs, os::fd::AsRawFd, path::Path, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, Instant, SystemTime}};
static ON: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { ON.load(Relaxed) }
/// Local time of day, with the date if asked for.
pub fn clock(t: SystemTime, date: bool) -> String { unsafe { let s = t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as libc::time_t; let mut m: libc::tm = std::mem::zeroed(); libc::localtime_r(&s, &mut m); let c = format!("{:02}:{:02}:{:02}", m.tm_hour, m.tm_min, m.tm_sec); if date { format!("{}-{:02}-{:02} {c}", m.tm_year + 1900, m.tm_mon + 1, m.tm_mday) } else { c } } }
/// From now on everything printed to standard error goes to the file.
pub fn start(folder: &Path) {
    let f = |k: u32| folder.join(if k == 0 { "log.txt".into() } else { format!("log {k}.txt") }); let _ = fs::create_dir_all(folder); for k in (0..4).rev() { let _ = fs::rename(f(k), f(k + 1)); }
    let Ok(l) = fs::File::create(f(0)) else { return }; if unsafe { libc::dup2(l.as_raw_fd(), 2) } < 0 { return } ON.store(true, Relaxed);
    let built = std::env::current_exe().and_then(fs::metadata).and_then(|m| m.modified()).map_or("?".into(), |t| clock(t, true)); eprintln!("{} started; program of {built}", clock(SystemTime::now(), true));
}
pub fn note(s: &str) { if on() { eprintln!("{} {s}", clock(SystemTime::now(), false)) } }
/// Charger or battery, the Mac's low power mode and its heat (0 to 3): each of them can make the game slower.
unsafe fn power() -> String { use objc::{class, msg_send, runtime::{Object, BOOL, YES}, sel, sel_impl}; let mut part = -1; let on = crate::sdl::SDL_GetPowerInfo(std::ptr::null_mut(), &mut part); let i: *mut Object = msg_send![class!(NSProcessInfo), processInfo]; let low: BOOL = msg_send![i, isLowPowerModeEnabled]; let heat: i64 = msg_send![i, thermalState];
    format!("{}{}{}", if on == 1 { format!("battery {part} %") } else { "charger".into() }, if low == YES { ", low power mode" } else { "" }, if heat > 0 { format!(", heat {heat} of 3") } else { String::new() }) }
const STEPS: [u32; 6] = [12, 20, 35, 60, 100, 1000];
struct Sum { since: Instant, n: u32, over: [u32; 6], lines: u32 }
static mut SUM: Option<Sum> = None;
/// Once per picture: `dt` since the one before; `what` describes a slow one. Called by the thread that draws, with the lock held.
pub unsafe fn picture(dt: Duration, what: impl FnOnce() -> String) { if !on() { return }
    let s = (*std::ptr::addr_of_mut!(SUM)).get_or_insert_with(|| Sum { since: Instant::now(), n: 0, over: [0; 6], lines: 0 }); s.n += 1; let ms = dt.as_millis() as u32; for (o, m) in s.over.iter_mut().zip(STEPS) { *o += (ms >= m) as u32 }
    if ms >= 100 { s.lines += 1; if s.lines <= 200 { note(&format!("picture of {ms} ms: {}", what())) } }
    if s.since.elapsed().as_secs() >= 300 { let l = STEPS.iter().zip(s.over).map(|(m, n)| format!(", {n} over {m} ms")).collect::<String>(); note(&format!("last {:.0} s: {} pictures{l}", s.since.elapsed().as_secs_f64(), s.n)); note(&format!("{}; {}", power(), crate::sound::heard())); SUM = None }
}
