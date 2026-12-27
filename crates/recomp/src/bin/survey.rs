use recomp::*; use rayon::prelude::*; use std::collections::BTreeMap;
fn main() {
    let r: Vec<_> = std::env::args().skip(1).collect::<Vec<_>>().par_iter().map(|p| {
        let pe = pe::Pe::load(p.rsplit('/').next().unwrap(), &std::fs::read(p).unwrap()); let a = analyze::analyze(&pe, &[]);
        let code: u64 = pe.sections.iter().filter(|s| s.flags & 0x2000_0000 != 0).map(|s| s.vsize as u64).sum(); let cov: u64 = a.insns.values().map(|i| i.len() as u64).sum();
        let mut m = BTreeMap::new(); for i in a.insns.values() { *m.entry(format!("{:?}", i.mnemonic())).or_insert(0u64) += 1; }
        println!("{:36} insns {:8} funcs {:6} code {:8} covered {:5.1}% tables {} unresolved {} bad {}", pe.name, a.insns.len(), a.funcs.len(), code, cov as f64 * 100. / code as f64, a.tables.len(), a.unresolved.len(), a.bad.len()); m }).collect();
    let mut t = BTreeMap::new(); for m in r { for (k, v) in m { *t.entry(k).or_insert(0) += v; } }
    let mut v: Vec<_> = t.into_iter().collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); println!("{} mnemonics", v.len()); for (k, n) in v { print!("{k}:{n} "); } println!();
}
