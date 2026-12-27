//! The original's music. Beyond the Sword has its own song in the main menu, and in the Classical age it plays songs of Civilization III and of Warlords. Here the music of Civilization IV itself comes back, so three of the game's lists are changed while it reads them, never on disk:
//! - the main menu plays the original's theme,
//! - the Classical age plays the four long pieces the original has for it, and the silence between two songs is 10 seconds at most, the game's own smallest value (it was about 100 in the Classical age, then 50, 40, 30, 20),
//! - songs on the map have volume 100 instead of 70 (5 dB more; they were 6 dB below the menu's song and very quiet on a laptop). The slider in Options, Audio works as before.
//! "off" in the file "original music.txt" in the user folder, or CIV4_MUSIC=0: Beyond the Sword's own lists, from the next start. The game opens every XML file twice: all of them under their names on disk, for the checksum that
//! players of a network game compare, and in small letters the ones it reads. Only the second kind is changed.
use crate::files::fsys; use std::{fs::{self, File}, io::Read, ops::Range};
fn on() -> bool { std::env::var("CIV4_MUSIC").map_or_else(|_| fs::read_to_string(fsys().user.join("original music.txt")).map_or(true, |s| s.trim() != "off"), |v| v != "0") }
/// The diary names every song when it starts.
pub fn song(name: &str) { if crate::diary::on() && name.ends_with(".mp3") && (name.contains("\\soundtrack\\") || name.contains("\\diplomacy\\")) { crate::diary::note(&format!("song {}", name.rsplit('\\').next().unwrap())) } }
/// The file the game gets when it opens `name`: `f`, or a changed copy of it.
pub fn list(name: &str, f: File) -> File {
    if name.bytes().any(|b| b.is_ascii_uppercase()) || !name.ends_with(".xml") { return f }
    let (change, copy): (fn(&str) -> String, _) = if name.ends_with("\\xml\\gameinfo\\civ4erainfos.xml") { (eras, "eras.xml") } else if name.ends_with("\\xml\\audio\\audio2dscripts.xml") { (songs, "songs.xml") } else if name == "assets\\xml\\art\\civ4mainmenus.xml" { (menu, "menu.xml") } else { return f };
    let on = on(); if copy == "menu.xml" { crate::diary::note(if on { "original music on" } else { "original music off" }) } if !on { return f }
    let Ok(mut g) = f.try_clone() else { return f }; let mut b = vec![]; let r = g.read_to_end(&mut b); let _ = std::io::Seek::rewind(&mut g); if r.is_err() { return f } let x: String = b.iter().map(|&c| c as char).collect(); let y = change(&x); if x == y { return f }
    let p = fsys().user.join("Temp").join(copy); let y: Vec<u8> = y.chars().map(|c| c as u8).collect(); match fs::write(&p, y).and_then(|_| File::open(&p)) { Ok(n) => n, Err(_) => f }
}
fn between(x: &str, a: &str, b: &str) -> Option<Range<usize>> { let i = x.find(a)? + a.len(); Some(i..i + x[i..].find(b)?) }
fn each(x: &str, a: &str, b: &str, f: impl Fn(String) -> String) -> String { let (mut o, mut r) = (String::with_capacity(x.len()), x); while let Some(w) = between(r, a, b) { o += &r[..w.start]; o += &f(r[w.clone()].to_string()); r = &r[w.end..] } o + r }
fn eras(x: &str) -> String { each(x, "<EraInfo>", "</EraInfo>", |mut e| {
    if let Some(s) = between(&e, "<iSoundtrackSpace>", "</iSoundtrackSpace>") { if e[s.clone()].trim().parse::<u32>().is_ok_and(|n| n > 40) { e.replace_range(s, "40") } }
    if let Some(s) = between(&e, "<EraInfoSoundtracks>", "</EraInfoSoundtracks>") { let l = &e[s.clone()]; if e.contains("<Type>ERA_CLASSICAL</Type>") && l.contains("AS2D_SONG_ALEXANDER") && l.matches("<EraInfoSoundtrack>").count() == 19 {
        e.replace_range(s, &(1..5).map(|i| format!("<EraInfoSoundtrack>AS2D_ANCIENT_SOUNDTRACK_{i}</EraInfoSoundtrack>")).collect::<String>()) } } e }) }
fn songs(x: &str) -> String { each(x, "<Script2DSound>", "</Script2DSound>", |e| if e.contains("<SoundType>GAME_MUSIC</SoundType>") && e.contains("<bLooping>0</bLooping>") { e.replace("<iMinVolume>70</iMinVolume>", "<iMinVolume>100</iMinVolume>").replace("<iMaxVolume>70</iMaxVolume>", "<iMaxVolume>100</iMaxVolume>") } else { e }) }
fn menu(x: &str) -> String { each(x, "<Type>MAIN_MENU_CLASSICAL</Type>", "</MainMenu>", |e| e.replace("<Soundtrack>AS2D_OPENING_MENU</Soundtrack>", "<Soundtrack>AS2D_OPENING_MENU_VANILLA</Soundtrack>")) }
