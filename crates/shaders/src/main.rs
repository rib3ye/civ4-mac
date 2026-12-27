//! The list of graphics effects that the app compiles while its menu comes up (crates/rt/src/warm.rs).
//!
//! `docs/shaders.txt` holds no shader of the game: only the ones our own code writes for Direct3D's fixed functions (`S`, `P`), and for each shader of the
//! game a fingerprint of its bytecode and the settings to translate it with (`T`). This finds the bytecode in the user's own files and translates it.
//!
//!   shaders <game folder> docs/shaders.txt gen/shaders.txt          for a build
//!   shaders make <game folder> <full list> docs/shaders.txt         how the public list was made from a full one
use rt::{shader::{self, Var}, warm::hash}; use std::{collections::HashMap, fmt::Write, fs, path::{Path, PathBuf}};
const HEAD: &str = "shaders 1\n";
fn files(d: &Path, out: &mut Vec<PathBuf>) { let Ok(r) = fs::read_dir(d) else { return }; for e in r.flatten() { let p = e.path(); if p.is_dir() { files(&p, out) } else if p.components().any(|c| c.as_os_str().eq_ignore_ascii_case("fxo")) { out.push(p) } } }
fn print(code: &[u32]) -> u64 { let b: Vec<u8> = code.iter().flat_map(|x| x.to_le_bytes()).collect(); hash(&String::from_utf8_lossy(&b), &format!("{}", b.len())) ^ code.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3)) }
/// Every shader inside the compiled effect files.
fn find(game: &Path) -> HashMap<u64, Vec<u32>> {
    let mut l = vec![]; files(game, &mut l); let mut out = HashMap::new();
    for p in l { let b = fs::read(&p).unwrap(); let w = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
        for i in (0..b.len().saturating_sub(8)).step_by(4) { let v = w(i).unwrap(); if !matches!(v >> 16, 0xfffe | 0xffff) || !matches!(v & 0xffff, 0x101..=0x104 | 0x200 | 0x201 | 0x300) { continue }
            if let Some(c) = cut(&|k| w(i + 4 * k)) { out.insert(print(&c), c); } } }
    out
}
/// The words of one shader up to its end mark; None when this is not one.
fn cut(w: &dyn Fn(usize) -> Option<u32>) -> Option<Vec<u32>> {
    let major = w(0)? >> 8 & 0xff; let mut i = 1;
    loop { let t = w(i)?; i += 1; if t == 0xffff { break } let op = t & 0xffff; if op == 0xfffe { i += (t >> 16 & 0x7fff) as usize; continue } if op > 96 && op != 0xfffd { return None }
        i += if op == 81 { 5 } else if major >= 2 { (t >> 24 & 15) as usize } else { let mut n = 0; while w(i + n)? >> 31 != 0 { n += 1 } n }; if i > 20_000 { return None } }
    (0..i).map(w).collect()
}
fn list(s: &str) -> Vec<(Vec<String>, String)> { let mut b = s.strip_prefix(HEAD).expect("another version of the list"); let mut v = vec![];
    while let Some((l, r)) = b.split_once('\n') { b = r; let f: Vec<String> = l.split(' ').map(String::from).collect(); let mut t = String::new(); if f[0] == "S" { let n: usize = f[3].parse().unwrap(); t = b[..n].into(); b = &b[n + 1..] } v.push((f, t)) } v }
fn line(v: &Var) -> String { let j = |a: &[u8]| a.iter().map(|x| x.to_string()).collect::<String>(); format!("{} {} {} {} {} {} {} {}", j(&v.inp), j(&v.tex), j(&v.proj), v.afunc, v.fog, v.sprite as u8, v.clip, v.point as u8) }
fn var(f: &[String]) -> Var { let a = |s: &str, o: &mut [u8]| for (x, c) in o.iter_mut().zip(s.bytes()) { *x = c - b'0' }; let n = |i: usize| f[i].parse::<u8>().unwrap(); let mut v = Var { afunc: n(3), fog: n(4), sprite: n(5) != 0, clip: n(6), point: n(7) != 0, ..Default::default() }; a(&f[0], &mut v.inp); a(&f[1], &mut v.tex); a(&f[2], &mut v.proj); v }
/// Read the settings back from a translated text; the ones that leave no sign in it are tried.
fn guess(t: &str, n: &str, h: u64, c: &[u32]) -> Option<Var> {
    let i = shader::info(c); if i.vs != (n == "vmain") { return None } let mut b = Var::default();
    for k in 0..16 { for (s, x) in [("float4", 1), ("uint4", 2), ("int4", 3)] { if t.contains(&format!("{s} v{k} [[attribute({k})]]")) && (x != 3 || b.inp[k] == 0) { b.inp[k] = x } } }
    for k in 0..8 { b.tex[k] = if t.contains(&format!("texturecube<float> T{k} ")) { 3 } else if t.contains(&format!("texture3d<float> T{k} ")) { 4 } else if t.contains(&format!("texture2d<float> T{k} ")) { 2 } else { 0 }; for (s, x) in [("y", 2), ("z", 3), ("w", 4)] { if t.contains(&format!("(t{k}/t{k}.{s})")) { b.proj[k] = x } } }
    b.point = t.contains("[[point_size]]"); b.sprite = t.contains("[[point_coord]]"); b.clip = (1..7).find(|k| t.contains(&format!("[[clip_distance]][{k}]"))).unwrap_or(0);
    for afunc in 0..9 { for fog in [0, 1, 2, 3, 4, 9, 10, 11, 12] { let v = Var { afunc, fog, ..b }; if hash(&shader::translate(c, &v), n) == h { return Some(v) } } } None
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let make = a[0] == "make"; let a = &a[make as usize..]; let found = find(Path::new(&a[0])); let mut o = String::from(HEAD); let (mut own, mut game, mut lost) = (0, 0, 0);
    for (f, t) in list(&fs::read_to_string(&a[1]).unwrap()) { match f[0].as_str() {
        "S" if make && t.contains("constant float4*c [[buffer(0)]]") => { let h = u64::from_str_radix(&f[1], 16).unwrap(); match found.iter().find_map(|(p, c)| guess(&t, &f[2], h, c).map(|v| (p, v))) { Some((p, v)) => { let _ = writeln!(o, "T {} {} {p:x} {}", f[1], f[2], line(&v)); game += 1 } None => { eprintln!("not found: {} {}", f[1], f[2]); lost += 1 } } }
        "S" => { let _ = write!(o, "{}\n{t}\n", f.join(" ")); own += 1 }
        "T" => { let h = u64::from_str_radix(&f[1], 16).unwrap(); let p = u64::from_str_radix(&f[3], 16).unwrap(); let t = found.get(&p).map(|c| shader::translate(c, &var(&f[4..]))); match t { Some(t) if hash(&t, &f[2]) == h => { let _ = write!(o, "S {} {} {}\n{t}\n", f[1], f[2], t.len()); game += 1 } _ => lost += 1 } }
        _ => { let _ = writeln!(o, "{}", f.join(" ")); } } }
    fs::write(&a[2], o).unwrap(); println!("{own} effects of our own, {game} from the game's {} shaders, {lost} not found", found.len());
}
