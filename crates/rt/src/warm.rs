//! Shaders and pipelines made in advance. Metal needs 0.02 to 0.1 seconds to compile an effect, and doing that at its first use stops the picture.
//! So everything ever used is noted in a file: one comes with the game (gen/shaders.txt, collected in test runs), one is the player's own
//! (shaders.txt in the user folder). At the start a few threads compile them all while the menu comes up; `func` and `pipe` hand them out.
use crate::gpu::{pipeline, Fx, PsoKey}; use metal::*; use std::{collections::HashMap, hash::Hasher, io::Write, path::PathBuf, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Mutex, OnceLock}};
/// Effects of older versions, whose texts begin with another PRELUDE (shader.rs), are left out while the lists are read and disappear from the player's own; raise this when the texts change in another way.
/// The list that comes with the game must be made with the texts of the program.
const VERSION: &str = "shaders 1";
fn fits(s: &str) -> bool { !s.contains("struct VU {") || s.starts_with(crate::shader::PRELUDE) }
static FUNCS: Mutex<Option<HashMap<u64, Function>>> = Mutex::new(None); static PIPES: Mutex<Option<HashMap<PsoKey, RenderPipelineState>>> = Mutex::new(None); static OWN: OnceLock<PathBuf> = OnceLock::new();
static LIST: Mutex<Option<Vec<PsoKey>>> = Mutex::new(None);
pub fn hash(src: &str, name: &str) -> u64 { let mut h = Fx::default(); h.write(src.as_bytes()); h.write(name.as_bytes()); h.write_u64(src.len() as u64); h.finish() }
pub fn compile(dev: &Device, src: &str, name: &str) -> Result<Function, String> { let o = CompileOptions::new(); o.set_fast_math_enabled(false); dev.new_library_with_source(src, &o)?.get_function(name, None) }
pub fn func(h: u64) -> Option<Function> { FUNCS.lock().unwrap().as_ref()?.get(&h).cloned() }
pub fn pipe(k: &PsoKey) -> Option<RenderPipelineState> { PIPES.lock().unwrap().as_ref()?.get(k).cloned() }
fn note(b: &[u8]) { let Some(p) = OWN.get() else { return }; if crate::shader::stretch() { return } let new = !p.exists(); if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let mut v = vec![]; if new { v.extend(VERSION.as_bytes()); v.push(b'\n') } v.extend(b); let _ = f.write_all(&v); } }
/// One that was not ready: remember it for the next start.
pub fn note_func(h: u64, src: &str, name: &str) { note(format!("S {h:x} {name} {}\n{src}\n", src.len()).as_bytes()) }
pub fn note_pipe(k: &PsoKey) { note(format!("P {}\n", k.line()).as_bytes()) }
/// The game wants `n` samples per pixel: make every pipeline of the list for that as well, in the background.
pub fn samples(n: u8) {
    if n < 2 || std::env::var("CIV4_COLD").is_ok() { return } let _ = std::thread::Builder::new().name("shaders".into()).spawn(move || { let l = loop { if let Some(l) = LIST.lock().unwrap().clone() { break l } std::thread::sleep(std::time::Duration::from_millis(20)) }; let t = std::time::Instant::now(); let Some(dev) = Device::system_default() else { return }; let l: Vec<_> = l.iter().filter_map(|k| k.with(n)).filter(|k| pipe(k).is_none()).collect(); make(&dev, &l); crate::log!("warm", "{} pipelines for {n} samples in {:.1} s", l.len(), t.elapsed().as_secs_f64()); });
}
fn work(n: usize, f: &(dyn Fn(usize) + Sync)) { let at = AtomicUsize::new(0); std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop { let i = at.fetch_add(1, Relaxed); if i >= n { break } objc::rc::autoreleasepool(|| f(i)) }); }) }
fn make(dev: &Device, l: &[PsoKey]) { work(l.len(), &|i| { let k = &l[i]; let (v, p) = k.funcs(); if let (Some(v), Some(p)) = (func(v), func(p)) { if let Ok(x) = pipeline(dev, k, &v, &p) { PIPES.lock().unwrap().as_mut().unwrap().insert(k.clone(), x); } } }) }
type Found = (HashMap<u64, (String, String)>, Vec<PsoKey>);
/// Reads a list; false if it is of another version. `keep`: writes it again without what does not fit any more, if there is such.
fn read(p: &PathBuf, out: &mut Found, keep: bool) -> bool {
    let Ok(b) = std::fs::read(p) else { return true }; let mut good = format!("{VERSION}\n").into_bytes(); let Some(b) = b.strip_prefix(&good[..]) else { return false }; let mut i = 0; let mut old = 0; let mut pipes: Vec<(PsoKey, &[u8])> = vec![];
    while let Some(n) = b[i..].iter().position(|c| *c == b'\n') { let at = i; let l = String::from_utf8_lossy(&b[i..i + n]).to_string(); i += n + 1; let f: Vec<&str> = l.split(' ').collect();
        match f[0] { "S" if f.len() == 4 => { let (Ok(h), Ok(len)) = (u64::from_str_radix(f[1], 16), f[3].parse::<usize>()) else { break }; let Some(s) = b.get(i..i + len) else { break }; i += len + 1; let s = String::from_utf8_lossy(s); if i > b.len() { break }
            if fits(&s) { out.0.insert(h, (s.into(), f[2].into())); good.extend(&b[at..i]) } else { old += 1 } } "P" => if let Some(k) = PsoKey::parse(&f[1..]) { pipes.push((k, &b[at..i])) }, _ => break } }
    for (k, l) in pipes { let (v, p) = k.funcs(); if out.0.contains_key(&v) && out.0.contains_key(&p) { good.extend(l); if !out.1.contains(&k) { out.1.push(k) } } else { old += 1 } }
    if old > 0 { crate::log!("warm", "{old} entries of {} do not fit any more", p.display()); if keep { let t = p.with_extension("new"); if std::fs::write(&t, &good).is_ok() { let _ = std::fs::rename(&t, p); } } } true }
/// Starts compiling, in the background. `shipped`: the folder with the game's list.
pub fn start(shipped: PathBuf, user: PathBuf) {
    let own = user.join("shaders.txt"); let mut all: Found = Default::default(); read(&shipped.join("shaders.txt"), &mut all, false); if !read(&own, &mut all, true) { let _ = std::fs::remove_file(&own); } let _ = OWN.set(own);
    *FUNCS.lock().unwrap() = Some(HashMap::new()); *PIPES.lock().unwrap() = Some(HashMap::new()); if std::env::var("CIV4_COLD").is_ok() { return }
    let _ = std::thread::Builder::new().name("shaders".into()).spawn(move || { let t = std::time::Instant::now(); let Some(dev) = Device::system_default() else { return }; let (src, pipes) = all; let src: Vec<_> = src.into_iter().collect();
        work(src.len(), &|i| { let (h, (s, n)) = &src[i]; if let Ok(f) = compile(&dev, s, n) { FUNCS.lock().unwrap().as_mut().unwrap().insert(*h, f); } }); let t1 = t.elapsed();
        make(&dev, &pipes);
        crate::log!("warm", "{} shaders in {:.1} s, {} pipelines in {:.1} s", src.len(), t1.as_secs_f64(), pipes.len(), (t.elapsed() - t1).as_secs_f64()); *LIST.lock().unwrap() = Some(pipes); });
}
