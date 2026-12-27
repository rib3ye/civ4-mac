//! Guest address space, VirtualAlloc regions and the heap behind HeapAlloc/malloc.
use std::collections::BTreeMap; use x86::*;
pub struct Mem { free: BTreeMap<u32, u32>, pub regions: BTreeMap<u32, u32>, bins: Vec<u32>, bump: u32, bump_end: u32, pub heap_bytes: u64 }
static mut MEM: Option<Mem> = None;
pub fn mem() -> &'static mut Mem { unsafe { MEM.as_mut().unwrap() } }
const PG: u32 = 0x1_0000;
pub fn init() { unsafe {
    let r = libc::mmap(BASE as *mut _, 1 << 32, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE | libc::MAP_FIXED, -1, 0);
    assert!(r as usize == BASE, "cannot reserve guest memory");
    // nothing may be mapped 64 KB before and after either: compiled code adds small displacements without wrapping around (recomp/src/emit.rs, `ha`)
    for a in [BASE - PG as usize, BASE + (1 << 32)] { let r = libc::mmap(a as *mut _, PG as usize, libc::PROT_NONE, libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE | libc::MAP_FIXED, -1, 0); assert!(r as usize == a, "cannot reserve the edges of guest memory"); }
    // everything above the first 64 KB is backed on demand; page 0 stays unmapped to catch null pointers
    let z = libc::mprotect((BASE + PG as usize) as *mut _, (1usize << 32) - PG as usize, libc::PROT_READ | libc::PROT_WRITE); assert_eq!(z, 0);
    // the gaps between the modules (addresses in recomp/src/bin/gen.rs)
    MEM = Some(Mem { free: BTreeMap::from([(0x2400_0000, 0x5000_0000), (0x0110_0000, 0x0ef0_0000), (0x1400_0000, 0x0400_0000), (0x8000_0000, 0x6000_0000)]), regions: BTreeMap::new(), bins: vec![0; 128], bump: 0, bump_end: 0, heap_bytes: 0 });
} }
impl Mem {
    /// Reserve whole 64 KB granules.
    pub fn region(&mut self, size: u32) -> u32 {
        let n = size.max(1).div_ceil(PG).saturating_mul(PG);
        // prefer the big range below 2 GB
        let pick = [0x2400_0000u32..0x7400_0000, 0x0110_0000..0x1000_0000, 0x1400_0000..0x1800_0000, 0x8000_0000..0xe000_0000].iter().find_map(|r| self.free.range(r.clone()).find(|(_, &s)| s >= n).map(|(&a, &s)| (a, s)));
        let Some((a, s)) = pick else { return 0 }; self.free.remove(&a); if s > n { self.free.insert(a + n, s - n); } self.regions.insert(a, n); a
    }
    pub fn unregion(&mut self, a: u32) -> bool {
        let Some(n) = self.regions.remove(&a) else { return false };
        // drop the pages: later use sees zeros again
        unsafe { libc::mmap((BASE + a as usize) as *mut _, n as usize, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE | libc::MAP_FIXED, -1, 0); }
        let (mut a, mut n) = (a, n); if let Some((&pa, &pn)) = self.free.range(..a).next_back() { if pa + pn == a { self.free.remove(&pa); a = pa; n += pn } } if let Some(&nn) = self.free.get(&(a + n)) { self.free.remove(&(a + n)); n += nn } self.free.insert(a, n); true
    }
    pub fn is_free(&self, a: u32, n: u32) -> bool { self.free.iter().any(|(&f, &m)| a < f + m && f < a + n) }
    fn class(n: u32) -> (usize, u32) { // 4 steps per power of two, minimum 16
        if n <= 64 { let k = n.div_ceil(16).max(1); return (k as usize - 1, k * 16) }
        let p = 31 - (n - 1).leading_zeros(); let step = 1 << (p - 2); let q = (n - (1 << p)).div_ceil(step); (((p - 6) * 4 + q) as usize + 3, (1 << p) + q * step)
    }
    /// 16-byte aligned block with a 16-byte header holding the size.
    pub fn alloc(&mut self, n: u32) -> u32 { unsafe {
        if n > 0x7000_0000 { return 0 } let want = n + 16;
        if want > 0x4_0000 { let a = self.region(want); if a == 0 { return 0 } wr32(a, n); wr32(a + 4, 0xB16B_10C5); self.heap_bytes += n as u64; return a + 16 }
        let (k, sz) = Self::class(want); self.heap_bytes += n as u64;
        let a = if self.bins[k] != 0 { let a = self.bins[k]; self.bins[k] = rd32(a + 8); a } else {
            if self.bump_end - self.bump < sz { let r = self.region(0x40_0000); if r == 0 { return 0 } self.bump = r; self.bump_end = r + 0x40_0000; }
            let a = self.bump; self.bump += sz; a };
        wr32(a, n); wr32(a + 4, 0xA110_C000 | k as u32); a + 16
    } }
    pub fn valid(&self, p: u32) -> bool { if p < 0x10010 || p & 15 != 0 { return false } unsafe { let t = rd32(p - 12); t == 0xB16B_10C5 || t & 0xffff_ff00 == 0xA110_C000 } }
    pub fn size(&self, p: u32) -> u32 { unsafe { rd32(p - 16) } }
    pub fn free(&mut self, p: u32) -> bool { unsafe {
        if p == 0 { return true } if !self.valid(p) { crate::log!("mem", "bad free {p:#x}"); return false } let a = p - 16; self.heap_bytes = self.heap_bytes.saturating_sub(rd32(a) as u64);
        let t = rd32(a + 4); if t == 0xB16B_10C5 { return self.unregion(a) } let k = (t & 0xff) as usize; wr32(a + 4, 0xDEAD_0000 | k as u32); wr32(a + 8, self.bins[k]); self.bins[k] = a; true
    } }
    pub fn realloc(&mut self, p: u32, n: u32) -> u32 { unsafe {
        if p == 0 { return self.alloc(n) } let old = self.size(p); let t = rd32(p - 12);
        if t != 0xB16B_10C5 { let (k, _) = Self::class(n.saturating_add(16).min(0x4_0000)); if n + 16 <= 0x4_0000 && k == (t & 0xff) as usize { wr32(p - 16, n); return p } }
        let q = self.alloc(n); if q != 0 { copy(p, q, old.min(n)); self.free(p); } q
    } }
}
pub fn alloc(n: u32) -> u32 { mem().alloc(n) }
pub fn zalloc(n: u32) -> u32 { let a = mem().alloc(n); if a != 0 { fill(a, 0, n) } a }
pub fn free(p: u32) { mem().free(p); }
pub fn copy(s: u32, d: u32, n: u32) { unsafe { std::ptr::copy(p::<u8>(s), p::<u8>(d), n as usize) } }
pub fn fill(d: u32, v: u8, n: u32) { unsafe { std::ptr::write_bytes(p::<u8>(d), v, n as usize) } }
pub fn bytes(a: u32, n: u32) -> &'static mut [u8] { unsafe { std::slice::from_raw_parts_mut(p::<u8>(a), n as usize) } }
pub fn put(a: u32, b: &[u8]) { bytes(a, b.len() as u32).copy_from_slice(b) }
/// Guest memory to a host structure.
pub fn copy_out(s: u32, d: *mut u8, n: u32) { unsafe { std::ptr::copy_nonoverlapping(p::<u8>(s), d, n as usize) } }
/// Is this guest address readable? (asks the system, so it is safe during a crash)
pub fn ok(a: u32) -> bool { unsafe { let pg = (BASE as usize + a as usize) & !16383; let mut v = 0i8; if libc::mincore(pg as *mut _, 16384, &mut v) != 0 { return false } let mut fd = [0i32; 2]; if libc::pipe(fd.as_mut_ptr()) != 0 { return false } let r = libc::write(fd[1], (BASE as usize + a as usize) as *const _, 1); libc::close(fd[0]); libc::close(fd[1]); r == 1 } }

/// Test hook: write every guest region and the program's own data to a file, as (address, length, bytes) records.
pub fn snap(path: &str) { use std::io::Write; let Ok(f) = std::fs::File::create(path) else { return }; let mut f = std::io::BufWriter::new(f);
    let mut put = |a: u32, n: u32| unsafe { let _ = f.write_all(&a.to_le_bytes()); let _ = f.write_all(&n.to_le_bytes()); let _ = f.write_all(std::slice::from_raw_parts((BASE + a as usize) as *const u8, n as usize)); };
    put(0x40_0000, 0xc0_0000); for (&a, &n) in mem().regions.iter() { put(a, n) } }
/// Test hook: report who changes this word (looked at on every Windows call).
pub static mut WATCH: (u32, u32) = (0, 0);
pub unsafe fn watched(c: &Cpu) { let v = rd32(WATCH.0); if v != WATCH.1 { eprintln!("[watch] {:x}: {:x} -> {:x} eip {:x}", WATCH.0, WATCH.1, v, c.eip); WATCH.1 = v; for x in crate::crash::guest_stack(c.r[4], 60) { eprintln!("    {:x?} {}", x.0, x.1) } } }
