//! Maps the relocated images, builds the address -> function table and resolves imports.
use crate::{api::Api, gil, kernel, log, mem, text}; use std::collections::HashMap; use x86::*;
#[derive(Default)] pub struct Module { pub name: String, pub base: u32, pub size: u32, pub entry: u32, pub exports: HashMap<String, u32>, pub sections: Vec<(u32, u32, u32)>, pub started: bool, imports: Vec<(String, String, u32, u32)> }
#[derive(Default)] pub struct Loader { pub mods: Vec<Module>, pub host: HashMap<(String, String), u32>, pub names: HashMap<u32, String>, next: u32 }
static mut L: Option<Loader> = None; pub static mut PAGES: *mut *const GuestFn = std::ptr::null_mut();
pub fn ld() -> &'static mut Loader { unsafe { L.as_mut().unwrap() } }
unsafe extern "C" fn nocode(c: &mut Cpu) { eprintln!("jump to non-code {:#x} (tid {}) ret {:#x}", c.eip, c.tid, rd32(c.r[4])); crate::seh::backtrace(c); std::process::abort() }
unsafe extern "C" fn unimplemented(c: &mut Cpu) { let n = ld().names.get(&c.eip).cloned().unwrap_or_default(); eprintln!("Windows function not implemented: {n} (tid {}) args {:x?}", c.tid, (0..6).map(|i| c.arg(i)).collect::<Vec<_>>()); crate::seh::backtrace(c); std::process::abort() }
unsafe fn page(a: u32, fill: GuestFn) -> *mut GuestFn { let e = PAGES.add((a >> 12) as usize); static mut NONE: *const GuestFn = std::ptr::null(); if NONE.is_null() { NONE = Box::leak(vec![nocode as GuestFn; 4096].into_boxed_slice()).as_ptr(); for i in 0..1 << 20 { *PAGES.add(i) = NONE } } if *e == NONE { *e = Box::leak(vec![fill; 4096].into_boxed_slice()).as_ptr() } *e as *mut GuestFn }
pub unsafe fn set_fn(a: u32, f: GuestFn) { *page(a, nocode).add((a & 0xfff) as usize) = f }
pub fn init(tables: &[&[(u32, GuestFn)]], apis: &[&'static [Api]], dir: &str) { unsafe {
    PAGES = libc::mmap(std::ptr::null_mut(), 8 << 20, 3, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) as *mut _; L = Some(Loader { next: 0xF000_0000, ..Default::default() }); let l = ld();
    for t in apis { for a in *t { if a.dll != "com" { let g = l.thunk(a.f, a.name); l.host.insert((a.dll.into(), a.name.into()), g); } } }
    let man = std::fs::read_to_string(format!("{dir}/manifest.tsv")).expect("manifest");
    for line in man.lines() { let f: Vec<&str> = line.split('\t').collect(); let h = |i: usize| u32::from_str_radix(f[i], 16).unwrap();
        match f[0] {
            "module" => { let img = std::fs::read(format!("{dir}/images/{}.img", f[1])).unwrap(); assert!(!mem::mem().is_free(h(2), h(3)), "{} lies in heap space", f[1]); mem::put(h(2), &img); l.mods.push(Module { name: f[1].into(), base: h(2), size: h(3), entry: h(4), ..Default::default() }) }
            "section" => { let m = l.mods.last_mut().unwrap(); m.sections.push((h(1), h(2), h(3))); if h(3) & 0x2000_0000 != 0 { let (a, e) = (m.base + h(1), m.base + h(1) + h(2)); let mut p = a & !0xfff; while p < e { page(p, interp::enter); p += 0x1000 } } }
            "export" => { l.mods.last_mut().unwrap().exports.insert(f[1].into(), h(2)); }
            "import" => { l.mods.last_mut().unwrap().imports.push((f[1].into(), f[2].into(), h(3), h(4))) } _ => {} } }
    if std::env::var("CIV4_INTERP").is_err() { for t in tables { for &(a, f) in *t { set_fn(a, f) } } } if crate::on!("miles") { crate::trace::install(tables) } crate::slice::install(tables); crate::hint::install(tables); crate::textsize::install(tables); crate::name::install(tables); crate::icons::prepare(); crate::load::install(tables); crate::globe::install(tables); crate::city::install(tables); crate::table::install(tables); crate::view::install(tables); crate::bubble::install(tables); crate::size::install(tables); crate::still::install(tables); crate::units::install(tables); crate::popup::install(tables); crate::popup::install_texts(tables); crate::sound::install(tables); crate::trace::watch(tables);
    let imps: Vec<_> = l.mods.iter().flat_map(|m| m.imports.iter().cloned()).collect();
    for (dll, name, iat, a) in imps { let v = if a != 0 { a } else { l.host_addr(&dll, &name) }; wr32(iat, v) }
} }
impl Loader {
    pub unsafe fn thunk(&mut self, f: GuestFn, name: &str) -> u32 { let g = self.next; self.next += 16; set_fn(g, f); self.names.insert(g, name.into()); g }
    /// Address of a hand-written function; a stub that reports itself when there is none.
    pub unsafe fn host_addr(&mut self, dll: &str, name: &str) -> u32 { let k = (dll.to_string(), name.trim_start_matches('#').to_string()); let k = if name.starts_with('#') { (k.0, format!("ord{}", k.1)) } else { k }; if let Some(&a) = self.host.get(&k) { return a } let a = self.thunk(unimplemented, &format!("{dll}!{name}")); self.host.insert(k, a); a }
    /// By name or path. A mod's own copy of a library is called library@mod; the plain name means the copy that is running, or else the standard one.
    pub fn find(&self, name: &str) -> Option<&Module> { let n = name.to_lowercase().replace('/', "\\"); let v: Vec<&str> = n.split('\\').collect(); let f = *v.last().unwrap(); let f = if f.contains('.') { f.to_string() } else { format!("{f}.dll") }; let f = if f == "msvcrt.dll" { "msvcr71.dll".to_string() } else { f };
        if let Some(i) = v.iter().position(|x| *x == "mods").filter(|i| v.len() > i + 2) { let k = format!("{f}@{}", v[i + 1]); return self.mods.iter().find(|m| m.name == k) }
        self.mods.iter().find(|m| m.started && m.name.split('@').next() == Some(&f)).or_else(|| self.mods.iter().find(|m| m.name == f)) }
    pub fn at(&self, a: u32) -> Option<&Module> { self.mods.iter().find(|m| a >= m.base && a < m.base + m.size) }
    pub fn describe(&self, a: u32) -> String { if let Some(n) = self.names.get(&a) { return n.clone() } match self.at(a) { Some(m) => { let e = m.exports.iter().filter(|(_, &x)| x <= a && a - x < 0x2000).max_by_key(|x| x.1); format!("{}:{a:x}{}", m.name, e.map(|(n, x)| format!(" ({n}+{:x})", a - x)).unwrap_or_default()) } None => format!("{a:x}") } }
}
/// Run a module's entry point once, dependencies first.
pub unsafe fn start(c: &mut Cpu, name: &str) -> u32 {
    let l = ld(); let Some(i) = l.mods.iter().position(|m| m.name == name) else { return 0 }; if l.mods[i].started { return l.mods[i].base } l.mods[i].started = true;
    let mut deps: Vec<String> = l.mods[i].imports.iter().map(|x| if x.0 == "msvcrt.dll" { "msvcr71.dll".into() } else { x.0.clone() }).collect(); deps.dedup(); for d in deps { start(c, &d); }
    let (b, e) = (ld().mods[i].base, ld().mods[i].entry); if e != 0 && !name.ends_with(".exe") { log!("load", "DllMain {name}"); let r = c.invoke(b + e, &[b, 1, 1]); log!("load", "DllMain {name} = {r}"); } b
}
/// Host names for interface vtables, allocated once.
pub unsafe fn vtable(t: &'static [Api]) -> u32 { static mut V: Option<HashMap<usize, u32>> = None; let m = V.get_or_insert_with(HashMap::new); *m.entry(t.as_ptr() as usize).or_insert_with(|| { let v = mem::alloc(4 * t.len() as u32); for (i, a) in t.iter().enumerate() { let g = ld().thunk(a.f, a.name); wr32(v + 4 * i as u32, g) } v }) }
pub fn boot_cpu(tid: u32, stack: u32) -> Box<Cpu> { unsafe { let mut c = Cpu::new(); c.pages = PAGES as *const _; c.step = Some(if crate::on!("step") { crate::prof::stepped } else { interp::step_at }); c.tid = tid; let _ = (gil::release as fn(), text::a as fn(u32) -> String); kernel::thread_block(&mut c, stack); c } }
