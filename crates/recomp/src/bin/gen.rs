//! Lays the modules out in guest memory, applies relocations, and writes gen/: relocated images,
//! a manifest for the loader, and one Rust crate per slice of code.
use recomp::{analyze::*, emit::*, pe::Pe}; use rayon::prelude::*;
use std::{collections::*, fmt::Write, fs, path::Path};
const G: &str = "game/original/game/Civ4"; const BTS: &str = "game/original/game/Civ4/Beyond the Sword";
fn main() {
    let mods: Vec<(String, u32, bool)> = vec![
        (format!("{BTS}/Civ4BeyondSword.exe"), 0x40_0000, false), (format!("{BTS}/Assets/CvGameCoreDLL.dll"), 0x1000_0000, false),
        (format!("{BTS}/boost_python-vc71-mt-1_32.dll"), 0x1100_0000, false), (format!("{BTS}/zlib1.dll"), 0x1110_0000, false), (format!("{BTS}/hapdbg.dll"), 0x1120_0000, false),
        ("game/dx/d3dx9_33.dll".into(), 0x1200_0000, false), ("game/dx/d3dx9_31.dll".into(), 0x1300_0000, false), (format!("{BTS}/binkw32.dll"), 0x1800_0000, true), (format!("{BTS}/python24.dll"), 0x1e00_0000, false),
        (format!("{BTS}/Mss32.dll"), 0x2110_0000, true), (format!("{BTS}/vort_dls.dll"), 0x2120_0000, false), (format!("{G}/Miles/win32/mssmp3.asi"), 0x2210_0000, true),
        (format!("{G}/Assets/Python/System/_socket.pyd"), 0x2300_0000, false), (format!("{G}/Assets/Python/System/unicodedata.pyd"), 0x2310_0000, false),
        (format!("{BTS}/msxml3.dll"), 0x7498_0000, false), (format!("{BTS}/msvcr71.dll"), 0x7c34_0000, true), (format!("{BTS}/msvcp71.dll"), 0x7c3a_0000, false),
        // the two bundled mods with a game library of their own
        (format!("{BTS}/Mods/The Road to War/Assets/CvGameCoreDLL.dll"), 0x1330_0000, false), (format!("{BTS}/Mods/Rhye's and Fall of Civilization/Assets/CvGameCoreDLL.dll"), 0x1380_0000, false),
    ];
    let pes: Vec<(Pe, bool)> = mods.par_iter().map(|(p, base, cons)| {
        let mut name = p.rsplit('/').next().unwrap().to_lowercase(); if let Some((_, r)) = p.split_once("/Mods/") { write!(name, "@{}", r.split('/').next().unwrap().to_lowercase()).unwrap() } // library@mod
        let mut pe = Pe::load(&name, &fs::read(p).unwrap()); let d = base.wrapping_sub(pe.base);
        if d != 0 { assert!(!pe.relocs.is_empty()); for r in pe.relocs.clone() { let v = pe.u32_at(r).wrapping_add(d); pe.image[r as usize..r as usize + 4].copy_from_slice(&v.to_le_bytes()); } pe.base = *base; for v in pe.exports.values_mut().chain(pe.export_ordinals.values_mut()) { *v = v.wrapping_add(d) } for i in &mut pe.imports { i.iat = i.iat.wrapping_add(d) } }
        (pe, *cons) }).collect();
    let byname: HashMap<&str, &Pe> = pes.iter().map(|(p, _)| (p.name.as_str(), p)).collect();
    let resolve = |dll: &str, name: &str| -> Option<u32> { let dll = if dll == "msvcrt.dll" { "msvcr71.dll" } else { dll }; let p = byname.get(dll)?; if let Some(o) = name.strip_prefix('#') { p.export_ordinals.get(&o.parse().ok()?).copied() } else { p.exports.get(name).copied() } };
    fs::create_dir_all("gen/images").unwrap(); let mut man = String::new();
    for (p, _) in &pes {
        fs::write(format!("gen/images/{}.img", p.name), &p.image).unwrap();
        writeln!(man, "module\t{}\t{:x}\t{:x}\t{:x}", p.name, p.base, p.size, p.entry).unwrap();
        for s in &p.sections { writeln!(man, "section\t{:x}\t{:x}\t{:x}", s.va, s.vsize.max(s.rsize), s.flags).unwrap(); }
        for (n, a) in &p.exports { writeln!(man, "export\t{n}\t{a:x}").unwrap(); } for (n, a) in &p.export_ordinals { writeln!(man, "export\t#{n}\t{a:x}").unwrap(); }
        for i in &p.imports { writeln!(man, "import\t{}\t{}\t{:x}\t{:x}", i.dll, i.name, i.iat, resolve(&i.dll, &i.name).unwrap_or(0)).unwrap(); if byname.contains_key(i.dll.as_str()) && resolve(&i.dll, &i.name).is_none() { eprintln!("unresolved import {} {}", i.dll, i.name) } }
    }
    fs::write("gen/manifest.tsv", man).unwrap();
    let extra: Vec<u32> = fs::read_to_string("docs/extra_functions.txt").unwrap_or_default().split_whitespace().filter_map(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16).ok()).collect();
    let hooks: BTreeSet<u32> = fs::read_to_string("docs/hooks.txt").unwrap_or_default().lines().filter_map(|x| u32::from_str_radix(x.split(' ').next()?, 16).ok()).collect();
    let only: Vec<String> = std::env::args().skip(1).collect();
    let mut names = vec![]; let mut huge = vec![]; let (mut tf, mut ti, mut tb) = (0, 0, 0); let mut all: BTreeSet<String> = BTreeSet::new();
    let ana: Vec<Analysis> = pes.par_iter().map(|(p, _)| analyze(p, &extra)).collect();
    let known: BTreeSet<u32> = ana.iter().flat_map(|a| a.funcs.iter().copied().filter(|f| a.insns.contains_key(f))).collect();
    let maps: (Vec<BTreeMap<u32, u32>>, Vec<BTreeMap<u32, String>>) = pes.iter().map(|(p, _)| (p.imports.iter().filter_map(|i| resolve(&i.dll, &i.name).filter(|t| known.contains(t)).map(|t| (i.iat, t))).collect::<BTreeMap<_, _>>(), p.imports.iter().filter(|i| i.dll == "kernel32.dll" && builtin(&i.name).is_some()).map(|i| (i.iat, i.name.clone())).collect::<BTreeMap<_, _>>())).unzip();
    let never = pes.iter().flat_map(|(p, _)| ["_CxxThrowException", "exit", "_exit", "abort", "?terminate@@YAXXZ", "longjmp"].iter().filter_map(|n| p.exports.get(*n).copied())).collect();
    let mut prog = recomp::frame::Prog { pes: &pes, ana, known, imports: maps.0, host: maps.1, never, room: BTreeSet::new(), open: BTreeSet::new(), sums: HashMap::new() };
    if std::env::var("FRAMES").is_ok() { prog.refine(); return } let recomp::frame::Prog { ana, known, .. } = prog;
    for ((p, cons), a) in pes.iter().zip(&ana) {
        if !only.is_empty() && !only.contains(&p.name) { continue }
        let imports: BTreeMap<u32, u32> = p.imports.iter().filter_map(|i| resolve(&i.dll, &i.name).filter(|t| known.contains(t)).map(|t| (i.iat, t))).collect();
        let host: BTreeMap<u32, String> = p.imports.iter().filter(|i| i.dll == "kernel32.dll" && builtin(&i.name).is_some()).map(|i| (i.iat, i.name.clone())).collect();
        let tiny = if *cons { BTreeMap::new() } else { small(a, &known, &host).into_iter().filter(|x| !hooks.contains(&x.0)).collect() }; let env = Env { pe: p, a, imports: &imports, host: &host, known: &known, small: &tiny, hooks: &hooks, conservative: *cons };
        // tail jumps may target a branch label that is a function of its own only when it is in `known`
        let list: Vec<u32> = a.funcs.iter().copied().filter(|f| known.contains(f)).collect();
        let outs: Vec<(u32, Out)> = list.par_iter().filter_map(|&f| function(&env, f).map(|o| (f, o))).collect();
        let big = outs.iter().max_by_key(|o| o.1.code.len()).unwrap(); println!("{:32} functions {:6} insns {:8} text {:7} KB  built in {:5}  largest {:x} {} KB", p.name, outs.len(), outs.iter().map(|o| o.1.insns).sum::<usize>(), outs.iter().map(|o| o.1.code.len()).sum::<usize>() / 1024, tiny.len(), big.0, big.1.code.len() / 1024);
        let stem: String = p.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let mut chunks: Vec<Vec<&(u32, Out)>> = vec![vec![]]; let mut sz = 0;
        for o in &outs { if sz > 1_600_000 { chunks.push(vec![]); sz = 0 } sz += o.1.code.len(); chunks.last_mut().unwrap().push(o); tf += 1; ti += o.1.insns; tb += o.1.code.len(); }
        for (n, ch) in chunks.iter().enumerate() {
            let name = format!("g_{stem}_{n:03}"); let own: BTreeSet<u32> = ch.iter().map(|o| o.0).collect(); let ext: BTreeSet<u32> = ch.iter().flat_map(|o| o.1.calls.iter().copied()).filter(|c| !own.contains(c)).collect();
            let mut s = String::from("#![allow(warnings,overflowing_literals,unconditional_panic,arithmetic_overflow,unconditional_recursion)]\nuse x86::*;\nextern \"C\"{"); for e in ext { write!(s, "fn f_{e:x}(c:&mut Cpu);").unwrap() } s += "}\n"; for o in ch { s += &o.1.code } s += "pub static T:&[(u32,GuestFn)]=&["; for o in ch { write!(s, "(0x{0:x},f_{0:x}),", o.0).unwrap() } s += "];\n";
            put(&format!("gen/{name}/src/lib.rs"), &s); put(&format!("gen/{name}/Cargo.toml"), &format!("[package]\nname=\"{name}\"\nversion=\"0.1.0\"\nedition=\"2021\"\n[lib]\ndoctest=false\ntest=false\n[dependencies]\nx86={{path=\"../../crates/x86\"}}\n")); if ch.iter().any(|o| o.1.code.len() > 1_000_000) { huge.push(name.clone()) } names.push(name.clone()); all.insert(name);
        }
    }
    // optimize everything; the few slices with a function of more than 1 MB of text less, or they take minutes
    let mut prof = String::from("[workspace]\nresolver=\"2\"\nmembers=[\"g_*\",\"all\",\"../crates/app\"]\n[profile.release]\nopt-level=2\ndebug=0\nincremental=false\ncodegen-units=4\noverflow-checks=false\npanic=\"abort\"\n");
    for n in ["rt", "interp", "x86", "fontdue"] { write!(prof, "[profile.release.package.{n}]\nopt-level=3\n").unwrap() } for n in &huge { write!(prof, "[profile.release.package.{n}]\nopt-level=1\n").unwrap() }
    put("gen/Cargo.toml", &prof);
    put("gen/all/Cargo.toml", &format!("[package]\nname=\"gen_all\"\nversion=\"0.1.0\"\nedition=\"2021\"\n[dependencies]\nx86={{path=\"../../crates/x86\"}}\n{}", names.iter().map(|n| format!("{n}={{path=\"../{n}\"}}\n")).collect::<String>()));
    put("gen/all/src/lib.rs", &format!("pub static TABLES:&[&[(u32,x86::GuestFn)]]=&[{}];\n", names.iter().map(|n| format!("{n}::T,")).collect::<String>()));
    for d in fs::read_dir("gen").unwrap().flatten() { let n = d.file_name().into_string().unwrap(); if n.starts_with("g_") && !all.contains(&n) { fs::remove_dir_all(d.path()).unwrap() } }
    let mut slow: Vec<(String, usize)> = SLOW.lock().unwrap().clone().into_iter().collect(); slow.sort_by_key(|x| std::cmp::Reverse(x.1)); println!("interpreted one by one: {}", slow.iter().map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>().join(", "));
    println!("total functions {tf} insns {ti} text {} MB crates {}", tb >> 20, names.len());
}
/// Write only when changed, so cargo keeps what it already built.
fn put(p: &str, s: &str) { let p = Path::new(p); if fs::read_to_string(p).map(|o| o == s).unwrap_or(false) { return } fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap() }
