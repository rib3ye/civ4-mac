use recomp::{analyze::*, pe::Pe}; use std::collections::*;
fn main() { let p = std::env::args().nth(1).unwrap(); let pe = Pe::load("x", &std::fs::read(p).unwrap()); let a = analyze(&pe, &[]);
 // unresolved indirect jumps
 let mut h: BTreeMap<String, usize> = BTreeMap::new(); for u in &a.unresolved { *h.entry(format!("{}", a.insns[u])).or_default() += 1; } println!("unresolved {:?}", h.iter().take(25).collect::<Vec<_>>());
 // where do weak functions' pointers live?
 let weak: BTreeSet<u32> = a.funcs.iter().copied().filter(|f| !a.strong.contains(f)).collect(); let mut incode = 0; let mut inside = 0;
 for &r in &pe.relocs { let v = pe.u32_at(r); if weak.contains(&v) && pe.is_code(pe.base + r) && a.insns.range(..=pe.base + r).next_back().map(|(k, i)| k + i.len() as u32 <= pe.base + r).unwrap_or(true) { incode += 1 } }
 for w in &weak { if a.labels.contains(w) { inside += 1 } }
 println!("strong {} weak {} from tables in code {} also labels {} aligned16 {}", a.strong.len(), weak.len(), incode, inside, weak.iter().filter(|w| *w & 15 == 0).count()); }
