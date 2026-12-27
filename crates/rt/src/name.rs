//! New games start with the leader name used last (the original always offers the name from its settings file, which it never changes).
//!
//! That name is `Alias` in CivilizationIV.ini. The game reads it at the start, writes it back now and then, and shows it in "Custom game"; "Play now" shows "[default]" instead, here it shows the name too. When the player gives themselves another name, in the window "Your details" before a game or during
//! one, it becomes the alias, in the file and in the running game. Names the game gives by itself (scenarios, players in a network game) are not. `CIV4_NAME=0`: as in the original.
use crate::{files, loader, log}; use x86::*;
/// void CvInitCore::setLeaderName(int player, const std::wstring& name) of the three rules libraries, and where the window "Your details" of each comes back to.
const LIBS: [(u32, u32); 3] = [(0x1011f950, 0x100460ac), (0x13421100, 0x133466f2), (0x13923d60, 0x1384795d)];
/// Where the windows before a game come back to.
const WINDOWS: [u32; 4] = [0x517af6, 0x53816c, 0x5321e1, 0x4f649b];
/// In CvInitCore: which player sits here, and the names (std::wstring, 0x1c bytes each).
const ACTIVE: u32 = 0xdc; const NAMES: u32 = 0x11c;
/// const std::wstring& CvInitCore::getLeaderName(int player, int form) of the three, and where "Your details" of "Play now" comes back to when it fills its first line.
const GET: [u32; 3] = [0x1011f810, 0x13420fc0, 0x13923c20]; const FILLS: [u32; 2] = [0x51735c, 0x517373];
/// Where the program keeps the addresses of CvGlobals::getInstance, CvGlobals::getSetupData and std::wstring::assign(const wchar_t*). The alias is a std::wstring at +0x18 of the setup data.
const INSTANCE: u32 = 0xbc195c; const SETUP: u32 = 0xbc1a6c; const ASSIGN: u32 = 0xa9c374; const ALIAS: u32 = 0x18;
static mut OLD: [Option<GuestFn>; 3] = [None; 3]; static mut OLD_GET: [Option<GuestFn>; 3] = [None; 3];
pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) { if std::env::var("CIV4_NAME").is_ok_and(|v| v == "0") { return }
    for (i, l) in LIBS.iter().enumerate() { if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == l.0) { OLD[i] = Some(f.1); loader::set_fn(l.0, set) } }
    for (i, a) in GET.iter().enumerate() { if let Some(f) = tables.iter().flat_map(|t| t.iter()).find(|x| x.0 == *a) { OLD_GET[i] = Some(f.1); loader::set_fn(*a, get) } } }
unsafe fn alias_of_game(c: &mut Cpu) -> u32 { c.r[1] = c.invoke(rd32(INSTANCE), &[]); c.invoke(rd32(SETUP), &[]) + ALIAS }
unsafe extern "C" fn get(c: &mut Cpu) {
    let (i, ret) = (GET.iter().position(|a| *a == c.eip).unwrap_or(0), rd32(c.r[4])); OLD_GET[i].unwrap_unchecked()(c);
    if !FILLS.contains(&ret) || c.eip != ret || rd32(c.r[0] + 0x14) != 0 { return }
    let r = c.r; let a = alias_of_game(c); let n = String::from_utf16_lossy(&text(a)); c.r = r; c.eip = ret; if n != "Player" && fits(&n) { c.r[0] = a }
}
/// A std::wstring of msvcp71: the text at +4 (in itself up to 7 letters, else its address), its length at +0x14, the room at +0x18.
unsafe fn text(s: u32) -> Vec<u16> { let n = rd32(s + 0x14).min(200); let a = if rd32(s + 0x18) < 8 { s + 4 } else { rd32(s + 4) }; (0..n).map(|i| (rd32((a + 2 * i) & !3) >> (((a + 2 * i) & 2) * 8)) as u16).collect() }
unsafe extern "C" fn set(c: &mut Cpu) {
    let (i, ret, core, who) = (LIBS.iter().position(|l| l.0 == c.eip).unwrap_or(0), rd32(c.r[4]), c.r[1], c.arg(0));
    if (ret == LIBS[i].1 || WINDOWS.contains(&ret)) && who < 64 && who == rd32(core + ACTIVE) {
        let (new, old) = (text(c.arg(1)), text(rd32(core + NAMES) + 0x1c * who)); let b = hold(); let known = new != old && keep(&new, ret); busy(b);
        if known { let (r, at, s) = (c.r, c.eip, c.arg(1)); let a = alias_of_game(c); c.r[1] = a; c.invoke(rd32(ASSIGN), &[if rd32(s + 0x18) < 8 { s + 4 } else { rd32(s + 4) }]); c.r = r; c.eip = at } }
    OLD[i].unwrap_unchecked()(c)
}
/// As it can stand in the settings file: one byte for each letter, nothing that means something there.
fn fits(n: &str) -> bool { !n.is_empty() && n != "0" && n.trim() == n && n.chars().count() < 32 && n.chars().all(|c| matches!(c as u32, 32..=126 | 0xa0..=0xff) && !";=[]\"%".contains(c)) }
fn ini() -> std::path::PathBuf { files::fsys().user.join("Documents/My Games/Beyond the Sword/CivilizationIV.ini") }
fn alias(l: &str) -> Option<&str> { Some(l.strip_prefix("Alias")?.trim_start().strip_prefix('=')?.trim()) }
fn write(n: &str) -> Option<()> { let f = ini(); let s: String = std::fs::read(&f).ok()?.iter().map(|&x| x as char).collect(); if s.lines().find_map(alias)? == n { return None }
    let out: Vec<String> = s.split('\n').map(|l| if alias(l).is_some() { format!("Alias = {n}{}", if l.ends_with('\r') { "\r" } else { "" }) } else { l.to_string() }).collect();
    let t = f.with_extension("ini.new"); std::fs::write(&t, out.join("\n").chars().map(|c| c as u8).collect::<Vec<u8>>()).ok()?; std::fs::rename(t, f).ok() }
fn keep(n: &[u16], from: u32) -> bool { let n = String::from_utf16_lossy(n); if !fits(&n) { return false } if write(&n).is_some() { log!("name", "the leader name for new games is changed ({from:x})") } true }
/// At the start: a name that was never chosen ("Player") becomes the one of the newest saved game, if there is any ("Anna AD-1933.CivBeyondSwordSave").
pub fn first() { if std::env::var("CIV4_NAME").is_ok_and(|v| v == "0") { return } let Ok(b) = std::fs::read(ini()) else { return }; let s: String = b.iter().map(|&x| x as char).collect(); if s.lines().find_map(alias) != Some("Player") { return }
    let Ok(d) = std::fs::read_dir(ini().with_file_name("Saves").join("single")) else { return };
    let n = d.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, of_save(e.file_name().to_str()?)?))).max(); if let Some((_, n)) = n { if fits(&n) && write(&n).is_some() { log!("name", "the leader name for new games is the one of the newest saved game") } } }
fn of_save(f: &str) -> Option<String> { let f = f.strip_suffix(".CivBeyondSwordSave")?; let (n, d) = f.rsplit_once(' ')?; let y = d.strip_prefix("AD-").or(d.strip_prefix("BC-"))?; (y.len() == 4 && y.bytes().all(|c| c.is_ascii_digit())).then(|| n.to_string()) }
