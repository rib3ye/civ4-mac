//! Direct3D shader bytecode (1.1 to 3.0) to Metal Shading Language, and the text shared by all generated shaders.
use std::collections::BTreeSet; use std::fmt::Write;
#[derive(Clone, Debug, Default)] pub struct Info { pub vs: bool, pub major: u32, pub minor: u32, /** v register, usage, usage index */ pub inputs: Vec<(u32, u32, u32)>, /** 2 = 2D, 3 = cube, 4 = volume */ pub samplers: [u8; 16], pub nconst: u32 }
/// What a compiled variant depends on besides the bytecode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)] pub struct Var { /** vertex input kinds: 0 absent, 1 float, 2 unsigned, 3 signed */ pub inp: [u8; 16], pub tex: [u8; 8], pub proj: [u8; 8], pub afunc: u8, /** 0 none, 1 vertex factor, 2 exp, 3 exp2, 4 linear; +8 uses w */ pub fog: u8, pub sprite: bool, pub clip: u8, pub point: bool }
pub const PRELUDE: &str = r#"#include <metal_stdlib>
using namespace metal;
struct VU { float4 vp; float4 clip[6]; int4 i[16]; uint b; float fs, fe, fd; float ps, pmin, pmax, pad; float4 pscale; };
struct PU { float4 fogc; float fs, fe, fd, aref; float4 tf; float4 bem[8]; float4 lum[8]; float4 lb[4]; int4 i[16]; uint b; };
struct F { float4 pos [[position]]; float4 d0 [[user(d0)]]; float4 d1 [[user(d1)]]; float4 t0 [[user(t0)]]; float4 t1 [[user(t1)]]; float4 t2 [[user(t2)]]; float4 t3 [[user(t3)]]; float4 t4 [[user(t4)]]; float4 t5 [[user(t5)]]; float4 t6 [[user(t6)]]; float4 t7 [[user(t7)]]; float4 e0 [[user(e0)]]; float4 e1 [[user(e1)]]; float4 e2 [[user(e2)]]; float4 e3 [[user(e3)]]; float fog [[user(fg)]]; };
static float rcp_(float x){ return x==0?FLT_MAX:1/x; } static float rsq_(float x){ x=abs(x); return x==0?FLT_MAX:rsqrt(x); }
static float4 nrm_(float4 v){ return v*rsq_(dot(v.xyz,v.xyz)); } static float pow_(float a,float b){ a=abs(a); return a==0?(b==0?1.0:0.0):pow(a,b); } static float log_(float x){ x=abs(x); return x==0?-FLT_MAX:log2(x); }
static float4 lit_(float4 s){ float p=clamp(s.w,-127.9961f,127.9961f); return float4(1,max(s.x,0.f),s.x>0&&s.y>0?pow_(s.y,p):0,1); }
"#;
/// The text every effect begins with. It must stay as it is, or the list of known effects (gen/shaders.txt) no longer fits and each of them stops the picture at its first use.
pub fn prelude() -> String { if stretch() { PRELUDE.to_string() + STRETCH } else { PRELUDE.into() } }
const STRETCH: &str = "static float4 stretch_(float l, float4 c){ float y=.2+.8*dot(c.rgb,float3(.3,.59,.11)); return float4(y*(l>-.4?float3(.6):l>-1?float3(.2,1,.2):l>-1.6?float3(1,1,.1):l>-2.3?float3(1,.55,0):l>-3.2?float3(1,0,0):float3(1,0,1)),c.a); }\n";
pub fn vout(v: &Var) -> String { format!("struct V {{ float4 pos [[position, invariant]]; float4 d0 [[user(d0)]]; float4 d1 [[user(d1)]]; float4 t0 [[user(t0)]]; float4 t1 [[user(t1)]]; float4 t2 [[user(t2)]]; float4 t3 [[user(t3)]]; float4 t4 [[user(t4)]]; float4 t5 [[user(t5)]]; float4 t6 [[user(t6)]]; float4 t7 [[user(t7)]]; float4 e0 [[user(e0)]]; float4 e1 [[user(e1)]]; float4 e2 [[user(e2)]]; float4 e3 [[user(e3)]]; float fog [[user(fg)]]; {}{} }};\n", if v.point { "float psize [[point_size]];" } else { "" }, if v.clip > 0 { format!("float clip [[clip_distance]][{}];", v.clip) } else { String::new() }) }
pub const VINIT: &str = "V o; o.pos=float4(0,0,0,1); o.d0=1; o.d1=0; o.t0=o.t1=o.t2=o.t3=o.t4=o.t5=o.t6=o.t7=float4(0,0,0,1); o.e0=o.e1=o.e2=o.e3=0; o.fog=1; float psz=u.ps;\n";
/// Pixel centres differ by half a pixel between the two APIs; clip planes are given in clip space here.
pub fn vend(v: &Var) -> String { let mut s = String::new(); for i in 0..v.clip { let _ = write!(s, "o.clip[{i}]=dot(o.pos,u.clip[{i}]);"); } if v.point { s += "o.psize=clamp(psz,u.pmin,u.pmax);" } s + "o.pos.xy+=u.vp.xy*o.pos.w; return o; }\n" }
/// Alpha test and fog, applied to `c`.
pub fn pend(v: &Var) -> String { let mut s = String::new();
    if v.afunc > 1 || v.afunc == 0 && false { s += "{float a=round(saturate(c.a)*255);"; match v.afunc { 2 => s += "if(!(a<u.aref))", 3 => s += "if(!(a==u.aref))", 4 => s += "if(!(a<=u.aref))", 5 => s += "if(!(a>u.aref))", 6 => s += "if(!(a!=u.aref))", 7 => s += "if(!(a>=u.aref))", _ => s += "if(false)" } s += "discard_fragment();}\n" } else if v.afunc == 1 { s += "discard_fragment();\n" }
    if v.fog != 0 { let d = if v.fog & 8 != 0 { "(1/in.pos.w)" } else { "in.pos.z" }; let f = match v.fog & 7 { 1 => "in.fog".into(), 2 => format!("exp(-{d}*u.fd)"), 3 => format!("exp(-({d}*u.fd)*({d}*u.fd))"), _ => format!("(u.fe-{d})/(u.fe-u.fs)") }; let _ = writeln!(s, "c.rgb=mix(u.fogc.rgb,c.rgb,saturate({f}));"); } s }
pub fn texdecl(n: usize, t: u8) -> String { format!(",{}<float> T{n} [[texture({n})]],sampler S{n} [[sampler({n})]]", match t { 3 => "texturecube", 4 => "texture3d", _ => "texture2d" }) }
/// `CIV4_STRETCH=1`, to find what is blurry: every surface in a color for how many dots of the screen one dot of its texture covers: gray up to 1.3, green to 2, yellow to 3, orange to 5, red to 9, violet beyond.
pub fn stretch() -> bool { static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *S.get_or_init(|| std::env::var("CIV4_STRETCH").is_ok_and(|v| v == "1")) }
pub fn sample(n: usize, t: u8, uv: &str, how: &str) -> String { let s = format!("T{n}.sample(S{n},({uv}).{}{how})", if t == 2 || t == 0 { "xy" } else { "xyz" }); if n == 0 && (t == 2 || t == 0) && stretch() { format!("stretch_(T{n}.calculate_unclamped_lod(S{n},({uv}).xy),{s})") } else { s } }
fn field(u: u32, i: u32) -> String { match (u, i) { (0, _) | (9, _) => "pos".into(), (10, 0) => "d0".into(), (10, 1) => "d1".into(), (5, 0..=7) => format!("t{i}"), (11, _) => "fog".into(), (4, _) => "psz".into(), (6, _) => "e0".into(), (7, _) => "e1".into(), (3, _) => "e2".into(), _ => "e3".into() } }
pub struct Ins { pub op: u32, pub ctl: u32, pub co: bool, pub pred: bool, pub a: Vec<u32> }
pub fn decode(code: &[u32]) -> Vec<Ins> {
    let major = code[0] >> 8 & 0xff; let mut i = 1; let mut v = vec![];
    while i < code.len() { let t = code[i]; i += 1; if t & 0xffff == 0xffff { break } if t & 0xffff == 0xfffe { i += (t >> 16 & 0x7fff) as usize; continue }
        let n = if major >= 2 { (t >> 24 & 15) as usize } else if t & 0xffff == 81 { 5 } else { code[i..].iter().take_while(|x| *x >> 31 != 0).count() };
        v.push(Ins { op: t & 0xffff, ctl: t >> 16 & 0xff, co: t & 0x4000_0000 != 0, pred: t & 0x1000_0000 != 0, a: code[i..i + n].to_vec() }); i += n }
    v
}
/// Length in words, counting the end token.
pub fn len(code: impl Fn(usize) -> u32) -> usize { let mut i = 1; loop { let t = code(i); i += 1; if t & 0xffff == 0xffff { return i } if t & 0xffff == 0xfffe { i += (t >> 16 & 0x7fff) as usize } else if t & 0xffff == 81 { i += 5 } else if (code(0) >> 8 & 0xff) >= 2 { i += (t >> 24 & 15) as usize } } }
fn rtype(t: u32) -> u32 { t >> 28 & 7 | (t >> 11 & 3) << 3 }
pub fn info(code: &[u32]) -> Info {
    let mut r = Info { vs: code[0] >> 16 == 0xfffe, major: code[0] >> 8 & 0xff, minor: code[0] & 0xff, ..Default::default() };
    for i in decode(code) { if i.op == 31 { let (u, d) = (i.a[0], i.a[1]); match rtype(d) { 10 => r.samplers[(d & 15) as usize] = (u >> 27 & 15) as u8, 1 => r.inputs.push((d & 0x7ff, u & 31, u >> 16 & 15)), _ => {} } } else if i.op != 81 && i.op != 47 && i.op != 48 { let mut k = 0; while k < i.a.len() { let t = i.a[k]; if rtype(t) == 2 { r.nconst = r.nconst.max(if t & 0x2000 != 0 { 256 } else { (t & 0x7ff) + 4 }) } k += 1; if t & 0x2000 != 0 && r.major >= 2 { k += 1 } } } }
    r.nconst = r.nconst.min(if r.vs { 256 } else { 224 }); r
}
struct T<'a> { i: &'a Info, v: &'a Var, o: String, regs: BTreeSet<String>, ints: BTreeSet<String>, defs: BTreeSet<u32>, out: Vec<(u32, u32, u32, u32)>, cols: u32, depth: bool, pend: Option<(u32, String)>, loops: u32 }
impl T<'_> {
    fn reg(&mut self, t: u32, rel: Option<u32>) -> String {
        let n = t & 0x7ff; let k = rtype(t); let vs = self.i.vs;
        match k {
            0 => { let s = format!("r{n}"); self.regs.insert(s.clone()); s } 1 => { let s = format!("v{n}"); self.regs.insert(s.clone()); s }
            2 => if t & 0x2000 != 0 { let ix = match rel { Some(r) => { let c = ["x", "y", "z", "w"][(r >> 16 & 3) as usize]; if rtype(r) == 15 { "aL".into() } else { self.ints.insert("a0".into()); format!("a0.{c}") } } None => { self.ints.insert("a0".into()); "a0.x".into() } }; format!("c[clamp({ix}+{n},0,255)]") } else if self.defs.contains(&n) { format!("k{n}") } else { format!("c[{n}]") },
            3 => if vs { self.ints.insert("a0".into()); "a0".into() } else { let s = format!("t{n}"); self.regs.insert(s.clone()); s }
            4 => match n { 0 => "o.pos".into(), 1 => "o.fog".into(), _ => "psz".into() }, 5 => format!("o.d{n}"),
            6 => if self.i.major >= 3 { let s = format!("q{n}"); self.regs.insert(s.clone()); s } else { format!("o.t{n}") }
            7 => format!("float4(u.i[{n}])"), 8 => { self.cols |= 1 << n; format!("oC{n}") } 9 => { self.depth = true; "oZ".into() }
            14 => format!("((u.b>>{}&1)!=0)", n), 15 => "float4(aL)".into(), 17 => if n == 0 { "vpos".into() } else { "vface".into() }, 19 => { self.regs.insert("bool4 p0".into()); "p0".into() } _ => format!("/*reg {k}*/r0") }
    }
    fn src(&mut self, a: &[u32], p: &mut usize) -> String {
        let t = a[*p]; *p += 1; let rel = if t & 0x2000 != 0 && self.i.major >= 2 { *p += 1; Some(a[*p - 1]) } else { None }; let r = self.reg(t, rel); if rtype(t) == 14 { return if t >> 24 & 15 == 13 { format!("!{r}") } else { r } }
        let sw: String = (0..4).map(|i| b"xyzw"[(t >> (16 + 2 * i) & 3) as usize] as char).collect(); let s = if sw == "xyzw" { r } else { format!("{r}.{sw}") };
        match t >> 24 & 15 { 1 => format!("(-{s})"), 2 => format!("({s}-0.5)"), 3 => format!("(0.5-{s})"), 4 => format!("(2*{s}-1)"), 5 => format!("(1-2*{s})"), 6 => format!("(1-{s})"), 7 => format!("(2*{s})"), 8 => format!("(-2*{s})"), 9 => format!("({s}/{s}.z)"), 10 => format!("({s}/{s}.w)"), 11 => format!("abs({s})"), 12 => format!("(-abs({s}))"), 13 => format!("(!{s})"), _ => s }
    }
    /// Assign a float4 expression through the write mask, shift and saturate of a destination token.
    fn put(&mut self, d: u32, e: String, pred: &str, co: bool) {
        let k = rtype(d); let r = self.reg(d, None); let sh = (d >> 24 & 15) as i32; let sh = if sh > 7 { sh - 16 } else { sh }; let mut e = format!("({e})"); if sh != 0 { e = format!("({e}*{:?})", 2f32.powi(sh)) } if d >> 20 & 1 != 0 { e = format!("saturate({e})") }
        let m = d >> 16 & 15; let mask: String = (0..4).filter(|i| m >> i & 1 != 0).map(|i| b"xyzw"[i] as char).collect(); let scalar = k == 9 || k == 4 && d & 0x7ff != 0; let asg = |e: &str| if scalar { format!("{pred}{r}={e}.x;\n") } else if m == 15 { format!("{pred}{r}={e};\n") } else { format!("{pred}{r}.{mask}={e}.{mask};\n") };
        if co { self.pend = Some((0, asg("co"))); let _ = write!(self.o, "{{float4 co={e};\n"); return }
        if let Some((_, first)) = self.pend.take() { let _ = write!(self.o, "float4 cp={e};\n{first}{}}}\n", asg("cp")); return }
        self.o += &asg(&e);
    }
    fn tex(&mut self, n: usize, uv: &str, how: &str) -> String { let t = self.stype(n); sample(n, t, uv, how) }
    fn stype(&self, n: usize) -> u8 { if self.i.major >= 2 { self.i.samplers[n].max(2) } else { self.v.tex[n].max(2) } }
}
pub fn translate(code: &[u32], v: &Var) -> String {
    let inf = info(code); let ins = decode(code); let (vs, maj, min) = (inf.vs, inf.major, inf.minor); let mut t = T { i: &inf, v, o: String::new(), regs: BTreeSet::new(), ints: BTreeSet::new(), defs: BTreeSet::new(), out: vec![], cols: 0, depth: false, pend: None, loops: 0 }; let mut head = String::new(); let mut used = [false; 16];
    for i in &ins { if i.op == 81 { t.defs.insert(i.a[0] & 0x7ff); let f = |k: usize| { let x = f32::from_bits(i.a[k]); if x.is_finite() { format!("{x:?}f") } else { "FLT_MAX".into() } }; let _ = writeln!(head, "const float4 k{}=float4({},{},{},{});", i.a[0] & 0x7ff, f(1), f(2), f(3), f(4)); } }
    let mut idef = String::new();
    for (ix, i) in ins.iter().enumerate() {
        let co = ins.get(ix + 1).map(|n| n.co).unwrap_or(false); let a = &i.a; let op = i.op;
        if matches!(op, 0 | 81 | 0xfffd) { continue }
        if op == 48 { let n = a[0] & 0x7ff; let _ = writeln!(idef, "ui[{n}]=int4({},{},{},{});", a[1] as i32, a[2] as i32, a[3] as i32, a[4] as i32); continue } if op == 47 { let n = a[0] & 0x7ff; let _ = writeln!(idef, "ub=ub&~(1u<<{n})|{}u<<{n};", (a[1] != 0) as u32); continue }
        if op == 31 { let (u, d) = (a[0], a[1]); if rtype(d) == 6 && maj >= 3 { t.reg(d, None); t.out.push((d & 0x7ff, u & 31, u >> 16 & 15, d >> 16 & 15)) } continue }
        // flow control
        let mut p = 0; const CMP: [&str; 8] = ["", ">", "==", ">=", "<", "!=", "<=", ""]; let cc = CMP[(i.ctl & 7) as usize];
        match op { 40 => { let s = t.src(a, &mut p); let _ = writeln!(t.o, "if({}){{", if rtype(a[0]) == 19 { format!("{s}.x") } else { s }); continue } 41 => { let (x, y) = (t.src(a, &mut p), t.src(a, &mut p)); let _ = writeln!(t.o, "if({x}.x{cc}{y}.x){{"); continue } 42 => { t.o += "}else{\n"; continue } 43 => { t.o += "}\n"; continue }
            38 => { let n = a[0] & 0x7ff; t.loops += 1; let l = t.loops; let _ = writeln!(t.o, "for(int n{l}=0;n{l}<ui[{n}].x;n{l}++){{"); continue } 27 => { let n = a[1] & 0x7ff; t.loops += 1; let l = t.loops; let _ = writeln!(t.o, "for(int n{l}=0,aL=ui[{n}].y;n{l}<ui[{n}].x;n{l}++,aL+=ui[{n}].z){{"); continue } 39 | 29 => { t.o += "}\n"; continue } 44 => { t.o += "break;\n"; continue } 45 => { let (x, y) = (t.src(a, &mut p), t.src(a, &mut p)); let _ = writeln!(t.o, "if({x}.x{cc}{y}.x)break;"); continue } 96 => { let s = t.src(a, &mut p); let _ = writeln!(t.o, "if({s}.x)break;"); continue } 28 => continue, 25 | 26 | 30 => { eprintln!("shader: subroutines are not supported"); continue } _ => {} }
        let d = a[0]; p = 1; let mut pred = String::new(); if i.pred { let s = t.src(a, &mut p); let _ = write!(pred, "if({s}.x)"); }
        if op == 65 { if used.len() > 0 {} let r = t.reg(d, None); let m = if maj < 2 { "xyz".to_string() } else { (0..4).filter(|i| d >> (16 + i) & 1 != 0).map(|i| b"xyzw"[i] as char).collect() }; let _ = writeln!(t.o, "{pred}if(any({r}.{m}<0))discard_fragment();"); continue }
        // texture instructions
        if !vs && matches!(op, 64 | 66..=77 | 82..=89 | 93 | 95) && op != 88 {
            let n = (d & 0x7ff) as usize; let lb = |n: usize| format!(",bias(u.lb[{}].{})", n / 4, ["x", "y", "z", "w"][n % 4]);
            let e = if op == 66 && maj >= 2 { let uv = t.src(a, &mut p); let s = (a[p] & 15) as usize; used[s] = true; match i.ctl & 3 { 1 => t.tex(s, &format!("{uv}/{uv}.w"), &lb(s)), 2 => t.tex(s, &uv, &format!(",bias({uv}.w)")), _ => t.tex(s, &uv, &lb(s)) } }
                else if op == 95 { let uv = t.src(a, &mut p); let s = (a[p] & 15) as usize; used[s] = true; t.tex(s, &uv, &format!(",level({uv}.w)")) }
                else if op == 93 { let uv = t.src(a, &mut p); let s = (a[p] & 15) as usize; p += 1; let (x, y) = (t.src(a, &mut p), t.src(a, &mut p)); used[s] = true; let (g, m) = match t.stype(s) { 3 => ("gradientcube", "xyz"), 4 => ("gradient3d", "xyz"), _ => ("gradient2d", "xy") }; t.tex(s, &uv, &format!(",{g}({x}.{m},{y}.{m})")) }
                else if min == 4 && maj == 1 && op == 66 { let uv = t.src(a, &mut p); used[n] = true; t.tex(n, &uv, &lb(n)) } else if min == 4 && op == 64 { t.src(a, &mut p) } else if op == 89 { let (x, y) = (t.src(a, &mut p), t.src(a, &mut p)); format!("float4({x}.x+u.bem[{n}].x*{y}.x+u.bem[{n}].z*{y}.y,{x}.y+u.bem[{n}].y*{y}.x+u.bem[{n}].w*{y}.y,0,0)") }
                else { let tn = t.reg(d, None); let pj = |s: &str, k: u8| match k { 0 => s.to_string(), 2 => format!("{s}/{s}.y"), 3 => format!("{s}/{s}.z"), _ => format!("{s}/{s}.w") }; let row = |k: usize| format!("dot(t{}.xyz,s_.xyz)", k);
                    match op { 64 => format!("saturate({tn})"), 66 => { used[n] = true; let uv = pj(&tn, t.v.proj[n]); t.tex(n, &uv, &lb(n)) }
                        67 | 68 => { used[n] = true; let s = t.src(a, &mut p); let uv = pj(&tn, t.v.proj[n]); let q = format!("(({uv})+float4(u.bem[{n}].x*{s}.x+u.bem[{n}].z*{s}.y,u.bem[{n}].y*{s}.x+u.bem[{n}].w*{s}.y,0,0))"); let x = t.tex(n, &q, &lb(n)); if op == 68 { format!("{x}*saturate({s}.z*u.lum[{n}].x+u.lum[{n}].y)") } else { x } }
                        69 | 70 | 82 => { used[n] = true; let s = t.src(a, &mut p); let q = match op { 69 => format!("{s}.wxxx"), 70 => format!("{s}.yzzz"), _ => s }; t.tex(n, &q, &lb(n)) } 83 => { used[n] = true; let s = t.src(a, &mut p); t.tex(n, &format!("float4(dot({tn}.xyz,{s}.xyz),0,0,0)"), &lb(n)) } 85 => { let s = t.src(a, &mut p); format!("float4(dot({tn}.xyz,{s}.xyz))") }
                        71 | 73 => continue, _ => { let s = t.src(a, &mut p); for k in n.saturating_sub(2)..n { t.regs.insert(format!("t{k}")); } let _ = writeln!(t.o, "{{float4 s_={s};"); let q = if op == 72 { format!("float4({},{},0,0)", row(n - 1), row(n)) } else { format!("float4({},{},{},1)", row(n - 2), row(n - 1), row(n)) }; let x = match op { 72 | 74 => { used[n] = true; t.tex(n, &q, &lb(n)) } 76 | 77 => { used[n] = true; let ev = if op == 76 { t.src(a, &mut p) } else { format!("float4(t{}.w,t{}.w,t{n}.w,0)", n - 2, n - 1) }; let _ = writeln!(t.o, "float3 n_={q}.xyz;float3 e_={ev}.xyz;"); t.tex(n, "float4(2*dot(n_,e_)/dot(n_,n_)*n_-e_,1)", &lb(n)) } _ => q }; t.put(d, x, &pred, false); t.o += "}\n"; continue } } };
            t.put(d, e, &pred, co); continue
        }
        let mut s = vec![]; while p < a.len() { s.push(t.src(a, &mut p)) } let g = |k: usize| s.get(k).map(|x| x.as_str()).unwrap_or("0");
        if op == 46 || op == 1 && rtype(d) == 3 && vs { let m: String = (0..4).filter(|i| d >> (16 + i) & 1 != 0).map(|i| b"xyzw"[i] as char).collect(); t.ints.insert("a0".into()); let _ = writeln!(t.o, "a0.{m}=int4({}({})).{m};", if op == 46 { "round" } else { "floor" }, g(0)); continue }
        if op == 94 { let r = t.reg(d, None); let _ = writeln!(t.o, "{r}=({}{cc}{});", g(0), g(1)); continue }
        let mat = |r: usize, c: &str, t: &mut T| -> String { let b = a[2]; let row: Vec<String> = (0..r).map(|k| { let mut q = 0; let mut v = vec![b + k as u32]; v.extend_from_slice(&a[3..]); let y = t.src(&v, &mut q); format!("dot(({}).{c},({y}).{c})", g(0)) }).collect(); let mut row = row; while row.len() < 4 { row.push("0".into()) } format!("float4({})", row.join(",")) };
        let e = match op { 1 => g(0).into(), 2 => format!("{}+{}", g(0), g(1)), 3 => format!("{}-{}", g(0), g(1)), 4 => format!("{}*{}+{}", g(0), g(1), g(2)), 5 => format!("{}*{}", g(0), g(1)), 6 => format!("float4(rcp_({}.x))", g(0)), 7 => format!("float4(rsq_({}.x))", g(0)), 8 => format!("float4(dot(({}).xyz,({}).xyz))", g(0), g(1)), 9 => format!("float4(dot({},{}))", g(0), g(1)), 10 => format!("min({},{})", g(0), g(1)), 11 => format!("max({},{})", g(0), g(1)), 12 => format!("float4({}<{})", g(0), g(1)), 13 => format!("float4({}>={})", g(0), g(1)),
            14 => format!("float4(exp2({}.x))", g(0)), 78 if maj < 2 => format!("float4(exp2(floor({0}.x)),fract({0}.x),exp2({0}.x),1)", g(0)), 78 => format!("float4(exp2({}.x))", g(0)), 15 | 79 => format!("float4(log_({}.x))", g(0)), 16 => format!("lit_({})", g(0)), 17 => format!("float4(1,{0}.y*{1}.y,{0}.z,{1}.w)", g(0), g(1)), 18 => format!("mix({2},{1},{0})", g(0), g(1), g(2)), 19 => format!("fract({})", g(0)),
            20 => mat(4, "xyzw", &mut t), 21 => mat(3, "xyzw", &mut t), 22 => mat(4, "xyz", &mut t), 23 => mat(3, "xyz", &mut t), 24 => mat(2, "xyz", &mut t), 32 => format!("float4(pow_({}.x,{}.x))", g(0), g(1)), 33 => format!("float4(cross(({}).xyz,({}).xyz),0)", g(0), g(1)), 34 => format!("sign({})", g(0)), 35 => format!("abs({})", g(0)), 36 => format!("nrm_({})", g(0)), 37 => format!("float4(cos({0}.x),sin({0}.x),0,0)", g(0)),
            80 => if min == 4 { format!("select({2},{1},{0}>0.5)", g(0), g(1), g(2)) } else { format!("({}.w>0.5?{}:{})", g(0), g(1), g(2)) }, 88 => format!("select({2},{1},{0}>=0)", g(0), g(1), g(2)), 90 => format!("float4(dot(({}).xy,({}).xy)+({}).x)", g(0), g(1), g(2)), 91 => format!("dfdx({})", g(0)), 92 => format!("dfdy({})", g(0)), _ => { eprintln!("shader: unknown opcode {op}"); continue } };
        t.put(d, e, &pred, co);
    }
    // assemble
    let mut o = prelude(); let regs: Vec<String> = t.regs.iter().cloned().collect(); let loc = |x: &str| regs.iter().any(|r| r == x); let mut decl = String::new(); for r in &regs { if r.starts_with(['r', 'q']) { let _ = writeln!(decl, "float4 {r}=0;"); } else if r.starts_with("bool") { let _ = writeln!(decl, "{r};"); } } for r in &t.ints { let _ = writeln!(decl, "int4 {r}=0;"); }
    let ii = if t.o.contains("ui[") || !idef.is_empty() { "int4 ui[16];for(int q=0;q<16;q++)ui[q]=u.i[q];uint ub=u.b;\n" } else { "" }; let body = if ii.is_empty() { t.o.clone() } else { t.o.replace("u.i[", "ui[").replace("u.b>>", "ub>>") };
    if vs {
        o += &vout(v); o += "struct I {"; for (r, _, _) in &inf.inputs { match v.inp[*r as usize & 15] { 0 => {} k => { let _ = write!(o, "{} v{r} [[attribute({r})]];", ["", "float4", "uint4", "int4"][k as usize]); } } } let any = inf.inputs.iter().any(|r| v.inp[r.0 as usize & 15] != 0);
        let _ = write!(o, "}};\nvertex V vmain({}constant float4*c [[buffer(0)]],constant VU&u [[buffer(1)]]){{\n{VINIT}{head}{decl}{ii}{idef}", if any { "I in [[stage_in]]," } else { "" });
        for r in &regs { if let Some(n) = r.strip_prefix('v').and_then(|x| x.parse::<u32>().ok()) { let _ = writeln!(o, "float4 v{n}={};", if inf.inputs.iter().any(|i| i.0 == n) && v.inp[n as usize & 15] != 0 { format!("float4(in.v{n})") } else if inf.inputs.iter().any(|i| i.0 == n && i.1 == 10 && i.2 == 0) { "float4(1)".into() } else { "float4(0,0,0,1)".into() }); } }
        o += &body; for (r, u, i, m) in &t.out { let f = field(*u, *i); let f = if f == "psz" { f } else { format!("o.{f}") }; let mask: String = (0..4).filter(|i| m >> i & 1 != 0).map(|i| b"xyzw"[i] as char).collect(); let _ = if f == "psz" || f == "o.fog" { writeln!(o, "{f}=q{r}.x;") } else { writeln!(o, "{f}.{mask}=q{r}.{mask};") }; }
        if maj < 3 { o += "o.d0=saturate(o.d0);o.d1=saturate(o.d1);o.fog=saturate(o.fog);\n" } o += &vend(v);
    } else {
        let cols = if maj < 2 { 1 } else { t.cols | 1 }; o += "struct O {"; for k in 0..4 { if cols >> k & 1 != 0 { let _ = write!(o, "float4 c{k} [[color({k})]];"); } } if t.depth { o += "float z [[depth(any)]];" }
        o += "};\nfragment O pmain(F in [[stage_in]],bool ff [[front_facing]]"; if v.sprite { o += ",float2 pc [[point_coord]]" } o += ",constant float4*c [[buffer(0)]],constant PU&u [[buffer(1)]]"; for n in 0..16 { if used[n] { o += &texdecl(n, t.stype(n)) } }
        let _ = write!(o, "){{\n{head}{decl}{ii}{idef}float4 vpos=float4(in.pos.xy-0.5,0,0);float4 vface=ff?1:-1;float oZ=in.pos.z;\n"); for k in 0..4 { if cols >> k & 1 != 0 { let _ = writeln!(o, "float4 oC{k}=0;"); } }
        for n in 0..8 { if loc(&format!("t{n}")) { let _ = writeln!(o, "float4 t{n}={};", if v.sprite { "float4(pc,0,1)".into() } else { format!("in.t{n}") }); } }
        for r in &regs { if let Some(n) = r.strip_prefix('v').and_then(|x| x.parse::<u32>().ok()) { let f = if maj >= 3 { inf.inputs.iter().filter(|i| i.0 == n).map(|i| field(i.1, i.2)).next().unwrap_or("e3".into()) } else { format!("d{n}") }; let _ = writeln!(o, "float4 v{n}={};", if f == "fog" { "float4(in.fog)".into() } else { format!("in.{f}") }); } }
        o += &body; if maj < 2 { if !loc("r0") { o += "float4 r0=0;\n" } o += "oC0=r0;\n" } o += "float4 c_=oC0;\n{thread float4&c=c_;\n"; let mut pv = *v; if maj >= 3 { pv.fog = 0 } o += &pend(&pv); o += "}oC0=c_;\nO o_;"; for k in 0..4 { if cols >> k & 1 != 0 { let _ = write!(o, "o_.c{k}=oC{k};"); } } if t.depth { o += "o_.z=oZ;" } o += "return o_;}\n";
    } o
}
