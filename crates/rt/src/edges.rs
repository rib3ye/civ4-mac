//! Test aid (command `letters <file>`): where every letter and every other flat piece of the next whole picture lies on the screen, in points. tools/tests/overlap.py finds in it texts that touch what they should not.
//! `L x0 y0 x1 y1 cut size draw character` : the ink of a letter; cut 1 = something is missing at the left or right, 2 = above or below; size in pixels; draw = in which order it was drawn.
//! `Q x0 y0 x1 y1 draw width height visible` : a piece of the interface; pieces with the same number were drawn at once from one texture of that size; visible: 0 to 255.
//! After that the whole piece (x0 y0 x1 y1, without what is cut off) and the part of the texture it shows, in texels: tools/tests/stretch.py finds in it pictures that are wider or higher than they should be.
use std::fmt::Write;
/// 1: asked for, 2: a picture is being written down.
pub static mut ON: u8 = 0; static mut FILE: String = String::new(); static mut OUT: String = String::new(); static mut DRAW: u32 = 0;
pub unsafe fn ask(f: &str) { FILE = f.to_string(); ON = 1 }
/// Once per picture, when it is complete.
pub unsafe fn picture() { match ON { 1 => { ON = 2; OUT.clear(); DRAW = 0 } 2 => { ON = 0; let t = format!("{FILE}.new"); let _ = std::fs::write(&t, &OUT); let _ = std::fs::rename(&t, &FILE); OUT = String::new() } _ => () } }
/// `quads`: place on the screen and in the texture (0 to 1), and how much of it can be seen (0 to 255); `clip`: outside of it nothing is drawn.
pub unsafe fn draw(quads: &[([f32; 4], [f32; 4], u32)], mem: u32, w: u32, h: u32, clip: [i32; 4]) {
    DRAW += 1; let row = if h <= 64 { crate::gdi::row(mem, w, h) } else { None }; let c = clip.map(|v| v as f32);
    for &(p, t, alpha) in quads { let (x0, y0, x1, y1) = (p[0].max(c[0]), p[1].max(c[1]), p[2].min(c[2]), p[3].min(c[3])); if x1 <= x0 || y1 <= y0 || alpha < 8 { continue }
        let Some(r) = row else { let _ = writeln!(OUT, "Q {x0:.1} {y0:.1} {x1:.1} {y1:.1} {DRAW} {w} {h} {alpha} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", p[0], p[1], p[2], p[3], t[0] * w as f32, t[1] * h as f32, t[2] * w as f32, t[3] * h as f32); continue };
        // the letter whose place in the row this is, and how much of a point one texel is
        let (kx, ky) = ((p[2] - p[0]) / ((t[2] - t[0]) * w as f32), (p[3] - p[1]) / ((t[3] - t[1]) * h as f32)); let Some(g) = crate::gdi::which(r, t[0] * w as f32, (t[0] + t[2]) / 2. * w as f32, (t[1] + t[3]) / 2. * h as f32) else { continue };
        let at = |x: f32, y: f32| (p[0] + (x - t[0] * w as f32) * kx, p[1] + (y - t[1] * h as f32) * ky); let ((a, b), (d, e)) = (at(g.0, g.1), at(g.2, g.3)); if g.5 <= ' ' { continue }
        // one texel of each edge may be missing without anything being lost
        let cut = (a < x0.max(p[0]) - 1.01 || d > x1.min(p[2]) + 1.01) as u8 | ((b < y0.max(p[1]) - 1.01 || e > y1.min(p[3]) + 1.01) as u8) << 1; let _ = writeln!(OUT, "L {:.1} {:.1} {:.1} {:.1} {cut} {} {DRAW} {}", a.max(x0), b.max(y0), d.min(x1), e.min(y1), g.4, g.5); }
}
