//! Turns a control-flow graph into nested Rust blocks and loops (Ramsey, "Beyond Relooper"),
//! falling back to a `match` state machine when the graph is irreducible or nests too deeply.
use std::collections::BTreeMap;
pub enum Term { Goto(usize), If(String, usize, usize), Switch(String, Vec<(Vec<u32>, usize)>, String), End }
pub struct Block { pub body: String, pub term: Term }
pub fn succ(t: &Term) -> Vec<usize> { match t { Term::Goto(a) => vec![*a], Term::If(_, a, b) => vec![*a, *b], Term::Switch(_, v, _) => v.iter().map(|x| x.1).collect(), Term::End => vec![] } }
struct S<'a> { b: &'a [Block], rpo: Vec<usize>, kids: Vec<Vec<usize>>, merge: Vec<bool>, head: Vec<bool>, out: String, depth: usize, max: usize }
pub fn structure(b: &[Block]) -> String {
    let n = b.len();
    // reverse postorder, iterative
    let mut rpo = vec![usize::MAX; n]; let mut order = vec![]; let mut seen = vec![false; n]; let mut st = vec![(0usize, 0usize)]; seen[0] = true;
    let sc: Vec<Vec<usize>> = b.iter().map(|x| succ(&x.term)).collect();
    while let Some((u, k)) = st.pop() { if k < sc[u].len() { st.push((u, k + 1)); let v = sc[u][k]; if !seen[v] { seen[v] = true; st.push((v, 0)); } } else { order.push(u) } }
    order.reverse(); for (i, &u) in order.iter().enumerate() { rpo[u] = i }
    let mut preds = vec![vec![]; n]; for &u in &order { for &v in &sc[u] { preds[v].push(u) } }
    let mut idom = vec![usize::MAX; n]; idom[0] = 0; let mut ch = true;
    while ch { ch = false; for &u in order.iter().skip(1) { let mut d = usize::MAX; for &q in &preds[u] { if idom[q] == usize::MAX { continue } if d == usize::MAX { d = q } else { let (mut x, mut y) = (q, d); while x != y { while rpo[x] > rpo[y] { x = idom[x] } while rpo[y] > rpo[x] { y = idom[y] } } d = x } } if d != idom[u] { idom[u] = d; ch = true } } }
    let dom = |a: usize, mut x: usize| { while rpo[x] > rpo[a] { x = idom[x] } x == a };
    let mut head = vec![false; n]; let mut fwd = vec![0; n]; let mut ok = true;
    for &u in &order { let mut s = sc[u].clone(); s.sort(); if !matches!(b[u].term, Term::If(..)) { s.dedup() } for v in s { if rpo[v] <= rpo[u] { if dom(v, u) { head[v] = true } else { ok = false } } else { fwd[v] += 1 } } }
    if ok {
        let mut kids = vec![vec![]; n]; for &u in order.iter().skip(1) { if fwd[u] > 1 { kids[idom[u]].push(u) } } // ascending rpo
        let mut s = S { b, rpo, kids, merge: fwd.iter().map(|&x| x > 1).collect(), head, out: String::new(), depth: 0, max: 0 };
        s.tree(0); if s.max < 120 { return s.out }
    }
    let mut o = String::from("let mut pc=0u32;'d:loop{match pc{\n");
    for &u in &order {
        o += &format!("{u}=>{{{}", b[u].body);
        match &b[u].term { Term::Goto(a) => o += &format!("pc={a};continue 'd;"), Term::If(c, x, y) => o += &format!("pc=if {c}{{{x}}}else{{{y}}};continue 'd;"), Term::Switch(e, v, d) => { o += &format!("match {e}{{"); for (k, t) in v { o += &format!("{}=>{{pc={t};continue 'd;}}", k.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("|")) } o += &format!("_=>{{{d}}}}}") } Term::End => {} }
        o += "}\n";
    }
    o + "_=>unreachable!()}}"
}
impl<'a> S<'a> {
    fn tree(&mut self, x: usize) {
        self.depth += 1; self.max = self.max.max(self.depth); if self.depth > 150 { self.depth -= 1; return }
        let k = self.kids[x].clone();
        if self.head[x] { self.out += &format!("'l{x}:loop{{"); self.within(x, &k); self.out += "}\n" } else { self.within(x, &k) }
        self.depth -= 1;
    }
    fn within(&mut self, x: usize, k: &[usize]) {
        // the merge node with the highest order number comes last, so its block is outermost
        for &y in k.iter().rev() { self.out += &format!("'b{y}:{{"); }
        let d0 = self.depth; self.depth += k.len(); self.max = self.max.max(self.depth);
        if self.depth > 150 { self.depth = d0; return }
        let b = self.b; self.out += &b[x].body;
        match &b[x].term {
            Term::End => {}
            Term::Goto(t) => self.br(x, *t),
            Term::If(c, t, f) => { self.out += &format!("if {c}{{"); self.br(x, *t); self.out += "}\n"; self.br(x, *f) }
            Term::Switch(e, v, d) => { self.out += &format!("match {e}{{\n"); for (ks, t) in v { self.out += &format!("{}=>{{", ks.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("|")); self.br(x, *t); self.out += "}\n" } self.out += &format!("_=>{{{d}}}}}\n") }
        }
        for &y in k { self.out += "}\n"; self.depth -= 1; self.tree(y) }
        self.depth = d0;
    }
    fn br(&mut self, x: usize, t: usize) { if self.rpo[t] <= self.rpo[x] { self.out += &format!("continue 'l{t};") } else if self.merge[t] { self.out += &format!("break 'b{t};") } else { self.tree(t) } }
}
pub fn index_blocks(starts: &[u32]) -> BTreeMap<u32, usize> { starts.iter().enumerate().map(|(i, &a)| (a, i)).collect() }
