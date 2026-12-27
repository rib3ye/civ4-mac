//! Start-up shared by the real app and the interpreter-only build. `[--py code] [game arguments]`
use crate::*; use std::path::PathBuf;
pub fn boot(tables: &[&[(u32, GuestFn)]]) { unsafe {
    let args: Vec<String> = std::env::args().skip(1).collect(); let env = |k: &str| std::env::var(k).ok().map(PathBuf::from);
    let exe = std::env::current_exe().unwrap(); let res = exe.parent().unwrap().join("../Resources"); let dev = PathBuf::from(".");
    let gen = env("CIV4_GEN").unwrap_or_else(|| if res.join("gen/manifest.tsv").exists() { res.join("gen") } else { dev.join("gen") });
    let game = env("CIV4_GAME").unwrap_or_else(|| if res.join("Civ4").exists() { res.join("Civ4") } else { dev.join("game/run") });
    let user = env("CIV4_USER").unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/Civ4Mac"));
    if env("CIV4_USER").is_none() { diary::start(&user); let _ = interp::FOUND.set(|a| diary::note(&format!("not translated, slow: {a:x}"))); }
    // Apps opened from Finder may only have 256 files open; the game needs far more.
    let mut l: libc::rlimit = std::mem::zeroed(); libc::getrlimit(libc::RLIMIT_NOFILE, &mut l); l.rlim_cur = l.rlim_max.min(10240); libc::setrlimit(libc::RLIMIT_NOFILE, &l);
    crash::init(); gil::init(); kernel::init(); mem::init(); files::init(game.canonicalize().unwrap_or(game), user); loader::init(tables, &crate::tables(), gen.to_str().unwrap());
    let cl = "\"C:\\Civ4\\Beyond the Sword\\Civ4BeyondSword.exe\""; let py = args.iter().position(|a| a == "--py").map(|i| args[i + 1].clone());
    let extra: Vec<String> = if py.is_some() { vec![] } else { args }; let cl = format!("{cl} {}", extra.join(" ")); let cl = cl.trim_end();
    if !user::headless() && py.is_none() { if std::env::var("CIV4_HIDDEN").is_ok() { sdl::SDL_SetHint(c"SDL_MAC_BACKGROUND_APP".as_ptr(), c"1".as_ptr()); } assert!(sdl::SDL_Init(0x30), "SDL failed to start"); user::menu() }
    awake(); if py.is_none() { warm::start(gen.clone(), files::fsys().user.clone()); buttons::prepare(&gen); small::prepare(&gen); ground::prepare(&gen) }
    gil::acquire(); kernel::k().cmdline = text::newa(cl); kernel::k().cmdline_w = text::neww(cl);
    let t = std::thread::Builder::new().name("game".into()).stack_size(1 << 30).spawn(move || { crash::thread(); let mut c = loader::boot_cpu(1, 0x80_0000); let c = &mut *c;
        if let Some(src) = py { let ex = |m: &str, n: &str| loader::ld().find(m).unwrap().exports[n]; loader::start(c, "python24.dll"); c.invoke(ex("python24.dll", "Py_Initialize"), &[]); let p = text::newa(&src); let r = c.invoke(ex("python24.dll", "PyRun_SimpleString"), &[p]); eprintln!("PyRun = {r}"); std::process::exit(r as i32) }
        settings(); crate::name::first();
        let base = loader::start(c, "civ4beyondsword.exe"); let e = loader::ld().find("civ4beyondsword.exe").unwrap().entry; log!("load", "entry"); let r = c.invoke(base + e, &[]); eprintln!("game returned {r}"); misc::quit(r as i32) }).unwrap();
    if user::headless() || std::env::args().any(|a| a == "--py") { t.join().unwrap(); } else { user::main_loop() }
} }

/// macOS slows an app's clocks down five times when its window is covered or hidden ("App Nap"). Music and network games must go on then.
unsafe fn awake() { use objc::{class, msg_send, runtime::Object, sel, sel_impl}; let why: *mut Object = msg_send![class!(NSString), stringWithUTF8String: b"game\0".as_ptr()]; let p: *mut Object = msg_send![class!(NSProcessInfo), processInfo]; let t: *mut Object = msg_send![p, beginActivityWithOptions: 0xFF_00EF_FFFFu64 reason: why]; let _: *mut Object = msg_send![t, retain]; }

/// Settings before the game starts. First launch: full screen at this display's size, and no voice chat, which would only show four error boxes because there is no voice device.
/// Later: if the saved full-screen size no longer fits (another monitor, another display scaling), use this display's size, or the game would refuse to start.
unsafe fn settings() { let d = files::fsys().user.join("Documents/My Games/Beyond the Sword"); let f = d.join("CivilizationIV.ini"); let (w, h) = user::desktop();
    let Ok(b) = std::fs::read(&f) else { let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(f, include_str!("default.ini").replace("@W", &w.to_string()).replace("@H", &h.to_string()).replace('\n', "\r\n")); return };
    let s: String = b.iter().map(|&x| x as char).collect(); // one char per byte, so nothing is lost
    fn val<'a>(l: &'a str, k: &str) -> Option<&'a str> { Some(l.strip_prefix(k)?.trim_start().strip_prefix('=')?.trim()) }
    let get = |k: &str| s.lines().find_map(|l| val(l, k)); let num = |k: &str| get(k).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let now = (num("ScreenWidth"), num("ScreenHeight")); if get("FullScreen") == Some("0") || d3d9::modes().contains(&now) { return }
    log!("win", "saved size {}x{} does not fit this display, using {w}x{h}", now.0, now.1);
    let out: Vec<String> = s.split("\r\n").map(|l| if val(l, "ScreenWidth").is_some() { format!("ScreenWidth = {w}") } else if val(l, "ScreenHeight").is_some() { format!("ScreenHeight = {h}") } else { l.to_string() }).collect();
    let _ = std::fs::write(f, out.join("\r\n").chars().map(|c| c as u8).collect::<Vec<u8>>()); }
