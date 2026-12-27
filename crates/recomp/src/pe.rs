//! Minimal PE32 reader.
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
pub struct Section { pub name: String, pub va: u32, pub vsize: u32, pub raw: u32, pub rsize: u32, pub flags: u32 }
#[derive(Clone, Debug)]
pub struct Import { pub dll: String, pub name: String, pub iat: u32 }
pub struct Pe {
    pub name: String, pub base: u32, pub entry: u32, pub size: u32,
    pub sections: Vec<Section>, pub image: Vec<u8>,
    pub imports: Vec<Import>, pub exports: BTreeMap<String, u32>, pub export_ordinals: BTreeMap<u32, u32>,
    pub forwards: BTreeMap<String, String>, pub relocs: Vec<u32>,
}
impl Pe {
    pub fn u32_at(&self, rva: u32) -> u32 { let i = rva as usize; self.image.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).unwrap_or(0) }
    pub fn u16_at(&self, rva: u32) -> u16 { let i = rva as usize; self.image.get(i..i + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap())).unwrap_or(0) }
    pub fn cstr(&self, rva: u32) -> String { let s = &self.image[rva as usize..]; let n = s.iter().position(|&c| c == 0).unwrap(); String::from_utf8_lossy(&s[..n]).into_owned() }
    pub fn is_code(&self, va: u32) -> bool { let r = va.wrapping_sub(self.base); self.sections.iter().any(|s| s.flags & 0x2000_0000 != 0 && r >= s.va && r < s.va + s.vsize) }
    pub fn load(name: &str, f: &[u8]) -> Pe {
        let g32 = |o: usize| u32::from_le_bytes(f[o..o + 4].try_into().unwrap());
        let g16 = |o: usize| u16::from_le_bytes(f[o..o + 2].try_into().unwrap());
        let pe = g32(0x3c) as usize; assert_eq!(&f[pe..pe + 4], b"PE\0\0");
        let (ns, optsz, opt) = (g16(pe + 6) as usize, g16(pe + 20) as usize, pe + 24);
        let (entry, base, size, hdr) = (g32(opt + 16), g32(opt + 28), g32(opt + 56), g32(opt + 60) as usize);
        let mut image = vec![0u8; size as usize]; image[..hdr].copy_from_slice(&f[..hdr]);
        let mut sections = vec![];
        for i in 0..ns {
            let o = opt + optsz + i * 40;
            let s = Section { name: String::from_utf8_lossy(&f[o..o + 8]).trim_end_matches('\0').into(), vsize: g32(o + 8), va: g32(o + 12), rsize: g32(o + 16), raw: g32(o + 20), flags: g32(o + 36) };
            let n = (s.rsize as usize).min(f.len().saturating_sub(s.raw as usize)).min(size as usize - s.va as usize);
            image[s.va as usize..s.va as usize + n].copy_from_slice(&f[s.raw as usize..s.raw as usize + n]);
            sections.push(s);
        }
        let dir = |i: usize| (g32(opt + 96 + i * 8), g32(opt + 100 + i * 8));
        let mut p = Pe { name: name.into(), base, entry, size, sections, image, imports: vec![], exports: Default::default(), export_ordinals: Default::default(), forwards: Default::default(), relocs: vec![] };
        let (ex, exs) = dir(0);
        if ex != 0 {
            let (ob, nf, nn) = (p.u32_at(ex + 16), p.u32_at(ex + 20), p.u32_at(ex + 24));
            let (af, an, ao) = (p.u32_at(ex + 28), p.u32_at(ex + 32), p.u32_at(ex + 36));
            for i in 0..nf { let r = p.u32_at(af + i * 4); if r != 0 && !(r >= ex && r < ex + exs) { p.export_ordinals.insert(ob + i, base + r); } }
            for i in 0..nn {
                let nm = p.cstr(p.u32_at(an + i * 4)); let r = p.u32_at(af + 4 * p.u16_at(ao + i * 2) as u32);
                if r >= ex && r < ex + exs { let t = p.cstr(r); p.forwards.insert(nm, t); } else { p.exports.insert(nm, base + r); }
            }
        }
        let (mut im, _) = dir(1);
        while im != 0 && p.u32_at(im + 12) != 0 {
            let dll = p.cstr(p.u32_at(im + 12)).to_lowercase(); let iat = p.u32_at(im + 16);
            let mut t = if p.u32_at(im) != 0 { p.u32_at(im) } else { iat }; let mut a = iat;
            while p.u32_at(t) != 0 {
                let v = p.u32_at(t); let name = if v >> 31 != 0 { format!("#{}", v & 0xffff) } else { p.cstr(v + 2) };
                p.imports.push(Import { dll: dll.clone(), name, iat: base + a }); t += 4; a += 4;
            }
            im += 20;
        }
        let (mut r, rs) = dir(5); let end = r + rs;
        while r != 0 && r + 8 <= end {
            let (pg, sz) = (p.u32_at(r), p.u32_at(r + 4)); if sz < 8 { break }
            for o in (8..sz).step_by(2) { let e = p.u16_at(r + o); if e >> 12 == 3 { p.relocs.push(pg + (e & 0xfff) as u32); } }
            r += sz;
        }
        p
    }
}
