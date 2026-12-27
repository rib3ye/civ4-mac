//! The shapes of the letters. The outline of a letter is first adjusted to the rows of pixels by the instructions in the font file, as Windows does:
//! round letters then end exactly on the base line, and thin strokes fill whole rows. Without that the lowest row of an "o" is a faint one, and over
//! the black shadow that the game draws under its letters the "o" looks cut off. Nothing moves sideways, so all widths stay as they are.
//! CIV4_HINT=0: without the instructions.
use ab_glyph_rasterizer::{point, Point, Rasterizer}; use skrifa::{outline::*, prelude::*, raw::FontRef, GlyphId, MetadataProvider}; use std::collections::HashMap;
/// Where the picture of a letter lies: `xmin` right of the pen, `ymin` above the base line (its lower edge), and its size.
pub struct Ink { pub xmin: i32, pub ymin: i32, pub width: usize, pub height: usize }
#[derive(Default)] struct Lines { v: Vec<[(f32, f32); 4]>, start: (f32, f32), at: (f32, f32), low: (f32, f32), high: (f32, f32), any: bool }
impl Lines { fn to(&mut self, p: [(f32, f32); 3]) { self.v.push([self.at, p[0], p[1], p[2]]); for q in [self.at, p[0], p[1], p[2]] { if !self.any { self.low = q; self.high = q; self.any = true } self.low = (self.low.0.min(q.0), self.low.1.min(q.1)); self.high = (self.high.0.max(q.0), self.high.1.max(q.1)) } self.at = p[2] } }
impl OutlinePen for Lines {
    fn move_to(&mut self, x: f32, y: f32) { self.close(); self.start = (x, y); self.at = (x, y) }
    fn line_to(&mut self, x: f32, y: f32) { let a = self.at; self.to([a, (x, y), (x, y)]) }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) { let p = self.at; let m = |u: f32, v: f32| u + (v - u) * 2. / 3.; self.to([(m(p.0, a), m(p.1, b)), (m(x, a), m(y, b)), (x, y)]) }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.to([(a, b), (c, d), (x, y)]) }
    fn close(&mut self) { if self.at != self.start { let s = self.start; self.line_to(s.0, s.1) } }
}
fn wanted() -> bool { static W: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *W.get_or_init(|| std::env::var("CIV4_HINT").as_deref() != Ok("0")) }
/// The letter `c` of the font file `data`, `px` pixels high, and how much of every pixel it covers. None: the font cannot be read this way.
pub fn draw(data: &'static [u8], c: char, px: f32) -> Option<(Ink, Vec<u8>)> {
    static mut KNOWN: Option<HashMap<(usize, u32), Option<HintingInstance>>> = None;
    if !wanted() { return None } let f = FontRef::new(data).ok()?; let all = f.outline_glyphs(); let g = all.get(f.charmap().map(c).unwrap_or(GlyphId::NOTDEF))?; let mut l = Lines::default();
    #[allow(static_mut_refs)] let h = unsafe { KNOWN.get_or_insert_with(HashMap::new) }.entry((data.as_ptr() as usize, px.to_bits())).or_insert_with(|| { let target = Target::Smooth { mode: SmoothMode::Normal, symmetric_rendering: true, preserve_linear_metrics: true }; HintingInstance::new(&all, Size::new(px), LocationRef::default(), HintingOptions { engine: Engine::AutoFallback, target }).ok() });
    g.draw(DrawSettings::hinted(h.as_ref()?, false), &mut l).ok()?; l.close(); if !l.any { return Some((Ink { xmin: 0, ymin: 0, width: 0, height: 0 }, vec![])) }
    let (x, y) = (l.low.0.floor(), l.high.1.ceil()); let (width, height) = ((l.high.0.ceil() - x) as usize, (y - l.low.1.floor()) as usize); let p = |q: (f32, f32)| -> Point { point(q.0 - x, y - q.1) };
    let mut r = Rasterizer::new(width, height); for s in &l.v { if s[0] == s[1] && s[2] == s[3] { r.draw_line(p(s[0]), p(s[3])) } else { r.draw_cubic(p(s[0]), p(s[1]), p(s[2]), p(s[3])) } }
    let mut o = vec![0u8; width * height]; r.for_each_pixel(|i, a| if let Some(q) = o.get_mut(i) { *q = (a.min(1.) * 255. + 0.5) as u8 }); Some((Ink { xmin: x as i32, ymin: y as i32 - height as i32, width, height }, o))
}
