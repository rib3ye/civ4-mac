//! "Text size" in Options, Graphics. The game has all its letters from eight lines `GFont("Sylfaen", "Regular", 16, ...)` in a theme file it
//! reads once at the start; the numbers in them are changed while it reads that file, never on disk. The choice, in percent, is in "text size.txt" beside the game's settings (extras/TextSize.py writes it); 100 or no file = as in the
//! original. CIV4_TEXT=130 for tests. The screens with places too narrow for bigger letters are changed by tools/textsize.py.
use crate::files::fsys; use std::{fs::{self, File}, io::Read};
pub fn percent() -> u32 { std::env::var("CIV4_TEXT").ok().or_else(|| fs::read_to_string(fsys().user.join("Documents/My Games/Beyond the Sword/text size.txt")).ok()).and_then(|s| s.trim().parse().ok()).filter(|p| (100..=150).contains(p)).unwrap_or(100) }
/// The file the game gets when it opens `name`: `f`, or a copy with bigger letters.
pub fn theme(name: &str, f: File) -> File {
    if !name.to_ascii_lowercase().ends_with("civ4theme_common.thm") { return f } let p = unsafe { crate::size::letters() }; unsafe { NOW = p } crate::diary::note(&format!("text size {} %, letters {p} %", percent()));
    let Ok(mut g) = f.try_clone() else { return f }; let mut b = vec![]; let r = g.read_to_end(&mut b); let _ = std::io::Seek::rewind(&mut g); if r.is_err() { return f }
    let x: String = b.iter().map(|&c| c as char).collect(); let y: Vec<u8> = x.split_inclusive('\n').map(|l| line(l, p)).collect::<String>().chars().map(|c| c as u8).collect();
    let t = fsys().user.join("Temp/theme.thm"); match fs::write(&t, y).and_then(|_| File::open(&t)) { Ok(n) => n, Err(_) => f }
}
/// Two kinds of letters that never grow, for texts that have no room when the others are bigger (TextSize.fit; the copyright text on the picture at the start, CvIntroMovieScreen.py): `<font=0>`, as big as the smallest of the original, and `<font=0b>`, the biggest below the grown `<font=1>`. The themes have both switched off or not at all, and nothing in the original asks for them. No size may be one of the four that grow (the list of fonts further down knows them by their size).
fn fixed(p: u32) -> (u32, u32) { let one = (12 * p + 50) / 100; if p == 100 { (11, 13) } else { (12, (12..15).rev().find(|n| *n < one).unwrap_or(12)) } }
/// GFont("name", "style", SIZE, ...
fn line(l: &str, p: u32) -> String {
    let Some(i) = l.find("GFont(\"") else { return l.into() }; if l.trim_start().starts_with("//") { return l.into() } let mut at = i; for _ in 0..2 { match l[at..].find(',') { Some(k) => at += k + 1, None => return l.into() } }
    let s = at + l[at..].len() - l[at..].trim_start().len(); let e = s + l[s..].bytes().take_while(u8::is_ascii_digit).count(); let Ok(n) = l[s..e].parse::<u32>() else { return l.into() };
    let own = format!("{}{}{}", &l[..s], (n * p + 50) / 100, &l[e..]); if !l.contains(".Size1_Normal") { return own }
    let (a, b) = fixed(p); let more = |name: &str, px: u32| format!("{}{px}{}", l[..s].replacen("Size1_Normal", name, 1), &l[e..]); more("Size0_Normal", a) + &more("Size0_Bold", b) + &own
}
#[cfg(test)] mod t { #[test] fn lines() { assert_eq!(super::line("\tGFont .A = GFont(\"Sylfaen\",\t\"Bold\",\t\t22, X(1, 2));\r\n", 130), "\tGFont .A = GFont(\"Sylfaen\",\t\"Bold\",\t\t29, X(1, 2));\r\n"); assert_eq!(super::line("// GFont(\"a\", \"b\", 10)", 130), "// GFont(\"a\", \"b\", 10)"); assert_eq!(super::line("\tGFont\t.Size1_Normal = GFont(\"Sylfaen\", \"Regular\",\t12, X);\r\n", 130), "\tGFont\t.Size0_Normal = GFont(\"Sylfaen\", \"Regular\",\t12, X);\r\n\tGFont\t.Size0_Bold = GFont(\"Sylfaen\", \"Regular\",\t14, X);\r\n\tGFont\t.Size1_Normal = GFont(\"Sylfaen\", \"Regular\",\t16, X);\r\n"); for p in [100, 110, 120, 130] { let (a, b) = super::fixed(p); for n in [12, 14, 16, 22] { let g = (n * p + 50) / 100; assert!(g != a && g != b) } } } }

use crate::{loader, log}; use std::{collections::HashMap, sync::atomic::{AtomicI32, Ordering::Relaxed}}; use x86::*;
/// While the game runs: Cmd and + or -, or the list in Options. Every font is one object, painted once, and all windows point to these objects. For another size the game's own function paints a second one,
/// and the two exchange what is in them; what a font had is kept, so each size is painted once. font* make(data, description, frame): [0] name, [1] style, [2] flags, [3] float size.
const MAKE: u32 = 0x816030; static mut OLD: Option<GuestFn> = None;
/// One picture of the menus before a game (they have their own loop).
const MENU: u32 = 0x530290; static mut MENU_OLD: Option<GuestFn> = None;
/// What is exchanged: from the description to the pages of letters. Before it: the function tables and who holds the object.
const PART: (u32, u32) = (0x14, 0x870);
struct Font { data: u32, device: u32, desc: [u32; 10], frame: Vec<u8>, /** size at 100 % */ base: u32, had: HashMap<u32, Vec<u8>> }
static mut FONTS: Vec<Font> = vec![]; static mut NOW: u32 = 0; static mut MINE: bool = false;
/// The size now, in percent (0 before the start).
pub unsafe fn now() -> u32 { NOW }
/// Steps asked for with the keys and not yet done.
static STEPS: AtomicI32 = AtomicI32::new(0); static LOOK: AtomicI32 = AtomicI32::new(0);
pub const SIZES: [u32; 4] = [100, 110, 120, 130];
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) { let Some(x) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == MAKE) else { return }; OLD = Some(x.1); loader::set_fn(MAKE, make);
    if let Some(x) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == MENU) { MENU_OLD = Some(x.1); loader::set_fn(MENU, menu) } }
unsafe extern "C" fn menu(c: &mut Cpu) { crate::popup::each(c); MENU_OLD.unwrap_unchecked()(c) }
#[allow(static_mut_refs)] unsafe extern "C" fn make(c: &mut Cpu) {
    let (device, i, f) = (c.r[1], c.arg(1), c.arg(2)); let desc: [u32; 10] = std::array::from_fn(|k| rd32(i + 4 * k as u32)); let frame = if f == 0 { vec![] } else { crate::mem::bytes(f, 0x18).to_vec() };
    OLD.unwrap_unchecked()(c); let data = c.r[0]; if MINE || data < 0x10000 || NOW == 0 { return } let px = f32::from_bits(desc[3]) as u32;
    let Some(base) = [12, 14, 16, 22].into_iter().find(|b| (b * NOW + 50) / 100 == px) else { return }; let b = hold(); log!("size", "font {data:x} {:x} {px} of {base}, frame {frame:x?}", desc[2]); FONTS.retain(|x| x.data != data); FONTS.push(Font { data, device, desc, frame, base, had: HashMap::new() }); busy(b)
}
/// A key with Cmd held: + makes the letters bigger, - smaller.
pub fn key(way: i32) { STEPS.fetch_add(way, Relaxed); }
/// The file was written by the list in Options, or another resolution leaves more or less for the letters.
pub fn look() { LOOK.store(1, Relaxed) }
/// The interface was laid out anew: the screens have to follow.
pub fn again() { LOOK.store(2, Relaxed) }
/// What the letters get of the size chosen (size.rs), for extras/TextSize.py.
pub fn part(p: u32) { let _ = fs::write(fsys().user.join("Temp/letters.txt"), p.to_string()); }
fn file() -> std::path::PathBuf { fsys().user.join("Documents/My Games/Beyond the Sword/text size.txt") }
/// Once per picture.
#[allow(static_mut_refs)] pub unsafe fn picture(c: &mut Cpu) {
    if FONTS.is_empty() { return } let (n, l) = (STEPS.swap(0, Relaxed), LOOK.swap(0, Relaxed)); if n == 0 && l == 0 { return }
    let old = percent(); let all = if n != 0 { let at = SIZES.iter().rposition(|&s| s <= old).unwrap_or(0) as i32; SIZES[(at + n).clamp(0, SIZES.len() as i32 - 1) as usize] } else { old }; if n != 0 && all != old { let _ = fs::write(file(), all.to_string()); crate::diary::note(&format!("text size {all} %")) }
    let want = crate::size::choose(all); if want == NOW && l != 2 { return } let b = hold(); let (r, e) = (c.r, c.eip); let t = std::time::Instant::now(); let new = want != NOW; if new { swap(c, want) } if let Some((a, z)) = crate::size::before() { crate::popup::moved(c, a, z) }
    if let Some(m) = loader::ld().find("python24.dll") { let ex = &m.exports; if let (Some(&run), true) = (ex.get("PyRun_SimpleString"), rd32(0x1e1b_87bc) != 0) { let s = crate::text::newa(&format!("try:\n\timport TextSize; TextSize.changed({want})\nexcept:\n\timport traceback; traceback.print_exc()\n")); c.invoke(run, &[s]); crate::mem::free(s) } else { log!("size", "no Python") } }
    if new || std::env::var_os("CIV4_RENEW").is_some() { crate::popup::RENEW = 2 } log!("size", "all {:.1} ms", t.elapsed().as_secs_f64() * 1e3); c.r = r; c.eip = e; busy(b)
}
/// Other letters in every font.
#[allow(static_mut_refs)] unsafe fn swap(c: &mut Cpu, want: u32) {
    let t = std::time::Instant::now();
    FONTS.retain(|f| rd32(f.data) == 0xab91c8 && rd32(f.data + 0x20) == (((f.base * NOW + 50) / 100) as f32).to_bits()); // still the font it was
    for f in FONTS.iter_mut() {
        let (at, len) = (f.data + PART.0, (PART.1 - PART.0) as usize); let mine = crate::mem::bytes(f.data + PART.0, len as u32).to_vec();
        if !f.had.contains_key(&want) {
            c.r[4] -= 0x100; let (d, k) = (c.r[4] + 0x40, c.r[4] + 0x80); for (i, v) in f.desc.iter().enumerate() { wr32(d + 4 * i as u32, *v) } wr32(d, rd32(at)); wr32(d + 4, rd32(at + 4)); wr32(d + 12, (((f.base * want + 50) / 100) as f32).to_bits()); crate::mem::put(k, &f.frame);
            c.r[1] = f.device; MINE = true; let x = c.invoke(MAKE, &[0, d, if f.frame.is_empty() { 0 } else { k }]); MINE = false; c.r[4] += 0x100; if x < 0x10000 { continue } f.had.insert(want, crate::mem::bytes(x + PART.0, len as u32).to_vec());
        }
        crate::mem::put(at, &f.had[&want]); f.had.insert(NOW, mine);
    }
    NOW = want; log!("size", "letters {want} %: fonts {:.1} ms", t.elapsed().as_secs_f64() * 1e3)
}
