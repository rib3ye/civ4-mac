//! Winsock on the Mac's own sockets. Constants and error numbers came from BSD in the first place, so most calls are handed straight over.
//! A guest SOCKET is the Mac's file number plus `H`. Test aid: with CIV4_LAN=<1..5> this copy is 10.77.0.<n> on a pretend network of copies on this Mac; nothing leaves the loopback device.
use crate::{gil, kernel::set_err, log, mem, text::{self, a as sa}}; use libc::{c_int, c_void, sockaddr, sockaddr_in, socklen_t}; use std::{collections::BTreeMap, sync::OnceLock}; use x86::*;
const H: u32 = 0x4000; const ANY: u32 = 0; const LO: u32 = 0x0100_007F; const ALL: u32 = !0; const SOL: u32 = 0xffff; const LEN: socklen_t = 16;
/// `ip`: the address the game asked to be bound to. `state`: 1 connecting, 2 failed to connect, with `err`.
#[derive(Clone, Copy, Default)] struct Sock { udp: bool, bound: bool, ip: u32, state: u8, err: c_int }
static mut SOCKS: BTreeMap<c_int, Sock> = BTreeMap::new(); static mut NTOA: u32 = 0; static mut HOST: u32 = 0;
fn host(p: u32) -> *mut c_void { (BASE + p as usize) as *mut c_void }
fn errno() -> c_int { std::io::Error::last_os_error().raw_os_error().unwrap_or(0) }
fn wsa(e: c_int) -> u32 { (match e { libc::EINPROGRESS => 35, libc::EBADF => 38, libc::EPIPE => 53, libc::EPERM => 13, libc::EOPNOTSUPP => 45, e => e }) as u32 + 10000 }
fn fail(c: &Cpu, e: c_int) -> u32 { set_err(c, wsa(e)); !0 }
fn done(c: &Cpu, r: c_int) -> u32 { if r < 0 { fail(c, errno()) } else { r as u32 } }
unsafe fn fd(s: u32) -> c_int { let f = s.wrapping_sub(H) as c_int; if SOCKS.contains_key(&f) { f } else { -1 } }
unsafe fn sock(f: c_int) -> &'static mut Sock { SOCKS.entry(f).or_default() }
fn dotted(a: u32) -> String { let b = a.to_le_bytes(); format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]) }
fn parse(s: &str) -> Option<u32> { s.trim().parse::<std::net::Ipv4Addr>().ok().map(|a| u32::from_le_bytes(a.octets())) }
// The pretend network: port p of copy n is port n * 10000 + squeeze(p) of 127.0.0.1. The game uses 2056 and GameSpy's 26900 and up and 13139.
fn squeeze(p: u32) -> Option<u32> { match p { 0..=6998 | 9000..=9999 => Some(p), 13139 => Some(6999), 26000..=27999 => Some(p - 19000), _ => None } }
fn stretch(q: u32) -> u32 { match q { 6999 => 13139, 7000..=8999 => q + 19000, _ => q } }
fn lan() -> u32 { static L: OnceLock<u32> = OnceLock::new(); *L.get_or_init(|| std::env::var("CIV4_LAN").ok().and_then(|v| v.parse().ok()).filter(|n| (1..=5).contains(n)).unwrap_or(0)) }
fn vip(n: u32) -> u32 { u32::from_le_bytes([10, 77, 0, n as u8]) }
fn mk(ip: u32, port: u16) -> sockaddr_in { sockaddr_in { sin_len: 16, sin_family: 2, sin_port: port.to_be(), sin_addr: libc::in_addr { s_addr: ip }, sin_zero: [0; 8] } }
/// Where a packet for `a` really goes: one place, on the pretend network possibly several or none.
fn targets(a: sockaddr_in) -> Vec<sockaddr_in> {
    if lan() == 0 { return vec![a] } let ip = a.sin_addr.s_addr; let Some(p) = squeeze(u16::from_be(a.sin_port) as u32) else { return vec![] };
    (1..=5).filter(|n| ip == ALL || ip == vip(255) || ip == vip(*n) || ip & 0xff == 127 && *n == lan()).map(|n| mk(LO, (n * 10000 + p) as u16)).collect()
}
fn source(a: sockaddr_in) -> sockaddr_in { if lan() == 0 { return a } let p = u16::from_be(a.sin_port) as u32; mk(vip(p / 10000), stretch(p % 10000) as u16) }
unsafe fn get(p: u32, n: u32) -> Result<sockaddr_in, c_int> { if p == 0 || n < 16 { return Err(libc::EFAULT) } if rd16(p) != 2 { return Err(libc::EAFNOSUPPORT) } Ok(mk(rd32(p + 4), u16::from_be(rd16(p + 2) as u16))) }
unsafe fn put(p: u32, n: u32, a: &sockaddr_in) { if p != 0 { wr16(p, 2); wr16(p + 2, a.sin_port as u32); wr32(p + 4, a.sin_addr.s_addr); wr32(p + 8, 0); wr32(p + 12, 0); if n != 0 { wr32(n, 16) } } }
unsafe fn bind(f: c_int, a: sockaddr_in) -> c_int {
    let mut b = a; let (ip, p) = (a.sin_addr.s_addr, u16::from_be(a.sin_port) as u32); sock(f).ip = ip;
    // Windows delivers broadcasts to a socket bound to one address of this machine, the Mac only to one bound to all.
    if sock(f).udp && ip & 0xff != 127 { b.sin_addr.s_addr = ANY }
    let go = |b: sockaddr_in| unsafe { libc::bind(f, &b as *const _ as *const sockaddr, LEN) };
    let r = if lan() == 0 { go(b) } else if p != 0 { match squeeze(p) { Some(p) => go(mk(LO, (lan() * 10000 + p) as u16)), None => { log!("net", "port {p} has no place on the pretend network"); 0 } } } else { (9000..10000).map(|p| go(mk(LO, (lan() * 10000 + p) as u16))).find(|r| *r == 0).unwrap_or(-1) };
    if r == 0 { sock(f).bound = true } r
}
unsafe fn ready(f: c_int) { if lan() != 0 && !sock(f).bound { bind(f, mk(ANY, 0)); } }
unsafe fn open(c: &Cpu, af: u32, ty: u32, proto: u32) -> u32 {
    if af != 2 && af != 0 { return fail(c, libc::EAFNOSUPPORT) } let f = libc::socket(libc::AF_INET, ty as c_int, proto as c_int); if f < 0 { return fail(c, errno()) }
    libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); opt(f, libc::SO_NOSIGPIPE, 1); let udp = ty == 2; if udp { opt(f, libc::SO_SNDBUF, 0x40000); } // the Mac's default allows no datagram over 9 KB
    SOCKS.insert(f, Sock { udp, ..Default::default() }); H + f as u32
}
unsafe fn opt(f: c_int, o: c_int, v: c_int) -> c_int { libc::setsockopt(f, libc::SOL_SOCKET, o, &v as *const _ as *const c_void, 4) }
/// Try without waiting; when the socket is a waiting one, wait outside the lock. Gives the result and the error number.
unsafe fn io(f: c_int, go: impl Fn(c_int) -> isize) -> (isize, c_int) {
    let r = go(libc::MSG_DONTWAIT); if r >= 0 { return (r, 0) } let e = errno(); if e != libc::EAGAIN || libc::fcntl(f, libc::F_GETFL) & libc::O_NONBLOCK != 0 { return (r, e) }
    gil::unlocked(|| loop { let r = go(0); if r >= 0 { return (r, 0) } let e = errno(); if e != libc::EINTR { return (r, if e == libc::EAGAIN { libc::ETIMEDOUT } else { e }) } })
}
unsafe fn send(c: &Cpu, s: u32, p: u32, n: u32, fl: u32, to: Option<sockaddr_in>) -> u32 {
    let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } ready(f); let mut r = (n as isize, 0);
    for a in match to { Some(a) => targets(a).into_iter().map(Some).collect(), None => vec![None] } { let a: Option<sockaddr_in> = a;
        r = io(f, |x| match &a { Some(a) => libc::sendto(f, host(p), n as usize, fl as c_int | x, a as *const _ as *const sockaddr, LEN), None => libc::send(f, host(p), n as usize, fl as c_int | x) }); }
    // A datagram nobody can take is simply lost on Windows.
    if r.0 < 0 && sock(f).udp && matches!(r.1, libc::EHOSTDOWN | libc::EHOSTUNREACH | libc::ENETUNREACH | libc::ENETDOWN | libc::ENOBUFS | libc::ECONNREFUSED | libc::EADDRNOTAVAIL) { log!("net", "datagram lost: {}", r.1); r = (n as isize, 0) }
    if r.0 < 0 { fail(c, r.1) } else { r.0 as u32 }
}
unsafe fn recv(c: &Cpu, s: u32, p: u32, n: u32, fl: u32, from: u32, fl_: u32) -> u32 {
    let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let mut a: sockaddr_in = std::mem::zeroed(); let pa = &mut a as *mut sockaddr_in; let mut over = false; let po = &mut over as *mut bool;
    let r = io(f, |x| { let mut v = libc::iovec { iov_base: host(p), iov_len: n as usize }; let mut m: libc::msghdr = std::mem::zeroed(); m.msg_name = pa as *mut c_void; m.msg_namelen = LEN; m.msg_iov = &mut v; m.msg_iovlen = 1; let r = libc::recvmsg(f, &mut m, fl as c_int | x); *po = r >= 0 && m.msg_flags & libc::MSG_TRUNC != 0; r });
    if r.0 < 0 { return fail(c, if r.1 == libc::ECONNREFUSED { libc::ECONNRESET } else { r.1 }) } if a.sin_family == 2 { put(from, fl_, &source(a)) } if over && sock(f).udp { return fail(c, libc::EMSGSIZE) } r.0 as u32
}
/// This machine's addresses: (address, netmask, Windows' flags), the one that leads to the internet first, loopback last.
unsafe fn ifaces() -> Vec<(u32, u32, u32)> {
    if lan() != 0 { return vec![(vip(lan()), 0x00FF_FFFF, 0x13), (LO, 0xFF, 0x15)] }
    let mut v = vec![]; let mut p = std::ptr::null_mut(); if libc::getifaddrs(&mut p) != 0 { return v } let mut i = p;
    while !i.is_null() { let x = &*i; let fl = x.ifa_flags as c_int; if !x.ifa_addr.is_null() && (*x.ifa_addr).sa_family == 2 && fl & libc::IFF_UP != 0 { let a = |q: *mut sockaddr| if q.is_null() { 0 } else { (*(q as *const sockaddr_in)).sin_addr.s_addr };
        v.push((a(x.ifa_addr), a(x.ifa_netmask), 1 | (fl & libc::IFF_BROADCAST != 0) as u32 * 2 | (fl & libc::IFF_LOOPBACK != 0) as u32 * 4 | (fl & libc::IFF_POINTOPOINT != 0) as u32 * 8 | (fl & libc::IFF_MULTICAST != 0) as u32 * 16)) } i = x.ifa_next; }
    libc::freeifaddrs(p);
    // Asking for a route sends nothing: a datagram socket is only told where it would send.
    let f = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0); let (to, mut me) = (mk(u32::from_le_bytes([192, 0, 2, 1]), 9), mk(0, 0)); let mut n = LEN;
    if libc::connect(f, &to as *const _ as *const sockaddr, LEN) == 0 { libc::getsockname(f, &mut me as *mut _ as *mut sockaddr, &mut n); } libc::close(f); let me = me.sin_addr.s_addr;
    v.sort_by_key(|x| if x.0 == me { 0 } else if x.2 & 4 != 0 { 3 } else if x.2 & 8 != 0 { 2 } else { 1 }); v
}
unsafe fn hostent(name: &str, ips: &[u32]) -> u32 {
    if HOST == 0 { HOST = mem::zalloc(1024) } let (b, n) = (HOST, ips.len().min(16) as u32); wr32(b, b + 512); text::puta(b + 512, name, 500); wr32(b + 4, b + 16); wr32(b + 16, 0); wr16(b + 8, 2); wr16(b + 10, 4); wr32(b + 12, b + 32);
    for i in 0..n { wr32(b + 32 + 4 * i, b + 128 + 4 * i); wr32(b + 128 + 4 * i, ips[i as usize]) } wr32(b + 32 + 4 * n, 0); b
}
const ME: &str = "Mac";
unsafe fn lookup(n: &str) -> Vec<u32> {
    if let Some(a) = parse(n) { return vec![a] } if n.is_empty() || n.eq_ignore_ascii_case(ME) { return ifaces().iter().filter(|x| x.2 & 4 == 0).map(|x| x.0).collect() } if n.eq_ignore_ascii_case("localhost") { return vec![LO] }
    // GameSpy closed in 2014: say so at once instead of keeping the player waiting.
    let l = n.to_ascii_lowercase(); if lan() != 0 || l == "gamespy.com" || l.ends_with(".gamespy.com") { return vec![] }
    let n = n.to_string(); gil::unlocked(|| std::net::ToSocketAddrs::to_socket_addrs(&(n.as_str(), 0)).map(|i| i.filter_map(|a| match a { std::net::SocketAddr::V4(a) => Some(u32::from_le_bytes(a.ip().octets())), _ => None }).collect()).unwrap_or_default())
}
/// How a connection attempt ended, once the socket reports anything at all.
unsafe fn settle(f: c_int) { if sock(f).state != 1 { return } let (mut a, mut n) = (mk(0, 0), LEN); if libc::getpeername(f, &mut a as *mut _ as *mut sockaddr, &mut n) == 0 { sock(f).state = 0 } else { let e = err_of(f); if e != 0 { sock(f).state = 2; sock(f).err = e } } }
unsafe fn err_of(f: c_int) -> c_int { let (mut e, mut n) = (0 as c_int, 4 as socklen_t); libc::getsockopt(f, libc::SOL_SOCKET, libc::SO_ERROR, &mut e as *mut _ as *mut c_void, &mut n); e }
unsafe fn select(c: &Cpu, r: u32, w: u32, e: u32, t: u32) -> u32 {
    let list = |p: u32| -> Vec<u32> { if p == 0 { vec![] } else { (0..rd32(p).min(1024)).map(|i| rd32(p + 4 + 4 * i)).collect() } }; let sets = [(r, list(r), libc::POLLIN), (w, list(w), libc::POLLOUT), (e, list(e), libc::POLLPRI)];
    if sets.iter().all(|s| s.1.is_empty()) { return fail(c, libc::EINVAL) } let mut pf = vec![];
    for (i, s) in sets.iter().enumerate() { for &x in &s.1 { let f = fd(x); if f < 0 { return fail(c, libc::EBADF) } let st = sock(f).state; if st == 2 && i > 0 { settle(f) }
        // The third set reports failed connections; the Mac's hang-up flag would report ordinary ends as well.
        pf.push(libc::pollfd { fd: if i == 2 && st == 0 { -1 } else { f }, events: s.2, revents: 0 }) } }
    let ms = if t == 0 { -1 } else { (rd32(t) as i32).saturating_mul(1000).saturating_add((rd32(t + 4) as i32 + 999) / 1000).max(0) }; let failed = (0..pf.len()).any(|i| pf[i].fd >= 0 && sock(pf[i].fd).state == 2);
    let (q, n) = (pf.as_mut_ptr(), pf.len() as libc::nfds_t); let mut k = libc::poll(q, n, 0); if k == 0 && ms != 0 && !failed { k = gil::unlocked(|| libc::poll(q, n, ms)) } if k < 0 && errno() != libc::EINTR { return fail(c, errno()) }
    for p in &pf { if p.fd >= 0 && p.revents != 0 { settle(p.fd) } } let (mut i, mut total) = (0, 0);
    for (j, s) in sets.iter().enumerate() { let mut m = 0; for &x in &s.1 { let p = pf[i]; i += 1; let st = if p.fd >= 0 { sock(p.fd).state } else { 0 };
            let hit = match j { 0 => p.revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 && st == 0, 1 => p.revents & (libc::POLLOUT | libc::POLLHUP | libc::POLLERR) != 0 && st == 0, _ => st == 2 }; if hit { wr32(s.0 + 4 + 4 * m, x); m += 1 } }
        if s.0 != 0 { wr32(s.0, m) } total += m }
    total
}
api! { WS2, "ws2_32.dll", c;
    ord115(v, p) { let v = v & 0xffff; let v = if v & 0xff > 2 || v == 0 { 0x202 } else { v }; mem::fill(p, 0, 400); wr16(p, v); wr16(p + 2, 0x202); text::puta(p + 4, "WinSock 2.0", 257); text::puta(p + 261, "Running", 129); wr16(p + 390, 0x7fff); wr16(p + 392, 65467); 0 } ord116() { 0 }
    ord111() { rd32(c.fs + 0x34) } ord112(e) { set_err(c, e); 0 } ord8(v) { v.swap_bytes() } ord14(v) { v.swap_bytes() } ord9(v) { (v as u16).swap_bytes() as u32 } ord15(v) { (v as u16).swap_bytes() as u32 }
    ord11(p) { parse(&sa(p)).unwrap_or(!0) } ord12(a) { if NTOA == 0 { NTOA = mem::zalloc(32) } text::puta(NTOA, &dotted(a), 32); NTOA } ord57(p, n) { text::puta(p, ME, n); 0 }
    ord52(n) { let s = sa(n); let v = lookup(&s); log!("net", "gethostbyname {s}: {}", v.iter().map(|a| dotted(*a)).collect::<Vec<_>>().join(" ")); if v.is_empty() { set_err(c, 11001); 0 } else { hostent(&s, &v) } }
    ord51(a, n, t) { set_err(c, 11001); 0 } ord53(n) { 0 } ord54(n) { 0 } ord55(n, p) { 0 } ord56(p, n) { 0 }
    ord23(a, t, p) { let s = open(c, a, t, p); log!("net", "socket type {t} = {s:x}"); s } WSASocketA(a, t, p, i, g, fl) { open(c, a, t, p) }
    ord3(s) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } log!("net", "close {s:x}"); SOCKS.remove(&f); done(c, libc::close(f)) }
    ord2(s, a, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let a = match get(a, n) { Ok(a) => a, Err(e) => return fail(c, e) }; let r = done(c, bind(f, a)); log!("net", "bind {s:x} {}:{} = {r:x} {}", dotted(a.sin_addr.s_addr), u16::from_be(a.sin_port), if r != 0 { rd32(c.fs + 0x34) } else { 0 }); r }
    ord4(s, a, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let a = match get(a, n) { Ok(a) => a, Err(e) => return fail(c, e) }; ready(f); let Some(b) = targets(a).pop() else { return fail(c, libc::ENETUNREACH) };
        let go = || { let r = unsafe { libc::connect(f, &b as *const _ as *const sockaddr, LEN) }; (r, if r < 0 { errno() } else { 0 }) }; let r = if libc::fcntl(f, libc::F_GETFL) & libc::O_NONBLOCK != 0 { go() } else { gil::unlocked(go) };
        log!("net", "connect {s:x} {}:{} = {:?}", dotted(a.sin_addr.s_addr), u16::from_be(a.sin_port), r); if r.0 == 0 { return 0 } if r.1 == libc::EINPROGRESS { sock(f).state = 1; return fail(c, libc::EAGAIN) } fail(c, r.1) }
    ord13(s, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } ready(f); done(c, libc::listen(f, (n as c_int).clamp(1, 128))) }
    ord1(s, a, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let mut p = mk(0, 0); let pp = &mut p as *mut sockaddr_in; let go = || { let mut n = LEN; let r = unsafe { libc::accept(f, pp as *mut sockaddr, &mut n) }; (r, if r < 0 { errno() } else { 0 }) };
        let r = if libc::fcntl(f, libc::F_GETFL) & libc::O_NONBLOCK != 0 { go() } else { gil::unlocked(go) }; if r.0 < 0 { return fail(c, r.1) } libc::fcntl(r.0, libc::F_SETFD, libc::FD_CLOEXEC); opt(r.0, libc::SO_NOSIGPIPE, 1); SOCKS.insert(r.0, Sock { bound: true, ..Default::default() }); put(a, n, &source(p)); H + r.0 as u32 }
    ord5(s, a, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let (mut p, mut l) = (mk(0, 0), LEN); let r = libc::getpeername(f, &mut p as *mut _ as *mut sockaddr, &mut l); if r < 0 { return fail(c, errno()) } put(a, n, &source(p)); 0 }
    ord6(s, a, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let (mut p, mut l) = (mk(0, 0), LEN); let r = libc::getsockname(f, &mut p as *mut _ as *mut sockaddr, &mut l); if r < 0 { return fail(c, errno()) } if p.sin_port == 0 { return fail(c, libc::EINVAL) }
        if lan() != 0 { p = source(p) } if sock(f).udp || lan() != 0 { p.sin_addr.s_addr = sock(f).ip } put(a, n, &p); 0 }
    ord22(s, h) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } done(c, libc::shutdown(f, h as c_int)) }
    ord19(s, p, n, f) { send(c, s, p, n, f, None) } ord20(s, p, n, f, a, l) { if a == 0 { return send(c, s, p, n, f, None) } match get(a, l) { Ok(t) => { let r = send(c, s, p, n, f, Some(t)); log!("netdata", "{s:x} to {}:{} {n} bytes = {r:x}", dotted(t.sin_addr.s_addr), u16::from_be(t.sin_port)); r } Err(e) => fail(c, e) } }
    ord16(s, p, n, f) { recv(c, s, p, n, f, 0, 0) } ord17(s, p, n, f, a, l) { let r = recv(c, s, p, n, f, a, l); if r != !0 && a != 0 { log!("netdata", "{s:x} from {}:{} {r} bytes", dotted(rd32(a + 4)), u16::from_be(rd16(a + 2) as u16)); } r }
    ord10(s, x, a) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } match x { 0x8004_667E => { let mut v = rd32(a) as c_int; done(c, libc::ioctl(f, libc::FIONBIO, &mut v)) }
        0x4004_667F => { let (mut v, mut n) = (0 as c_int, 4 as socklen_t); let r = if sock(f).udp { libc::getsockopt(f, libc::SOL_SOCKET, libc::SO_NREAD, &mut v as *mut _ as *mut c_void, &mut n) } else { libc::ioctl(f, libc::FIONREAD, &mut v) }; wr32(a, v as u32); done(c, r) } _ => { log!("net", "ioctlsocket {x:x}"); fail(c, libc::EINVAL) } } }
    ord21(s, l, o, v, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let x = if n >= 4 { rd32(v) } else if n > 0 { rd8(v) } else { 0 };
        let raw = |l: c_int, o: c_int, p: *const c_void, n: usize| unsafe { libc::setsockopt(f, l, o, p, n as socklen_t) };
        let r = match (l, o) { (SOL, 0x1005 | 0x1006) => { let t = libc::timeval { tv_sec: (x / 1000) as i64, tv_usec: (x % 1000 * 1000) as i32 }; raw(SOL as c_int, o as c_int, &t as *const _ as *const c_void, 16) }
            (SOL, 0x80) => { let g = libc::linger { l_onoff: rd16(v) as c_int, l_linger: rd16(v + 2) as c_int }; raw(SOL as c_int, libc::SO_LINGER_SEC, &g as *const _ as *const c_void, 8) } (SOL, 0xFFFF_FF7F | 0xFFFF_FFFB) => 0,
            // Windows takes any size; the Mac refuses what is over its limit.
            (SOL, 0x1001 | 0x1002) => { let mut z = (x as c_int).max(if sock(f).udp { 0x20000 } else { 2048 }); while opt(f, o as c_int, z) != 0 && z > 4096 { z /= 2 } 0 }
            (0, 14) => { let z = (x != 0) as c_int; raw(0, 28, &z as *const _ as *const c_void, 4) } (0, 12 | 13) => raw(0, o as c_int, host(v), 8), _ => { let z = x as c_int; raw(l as c_int, o as c_int, &z as *const _ as *const c_void, 4) } };
        let r = done(c, r); log!("net", "setsockopt {s:x} {l:x} {o:x} = {x} {}", if r == 0 { "ok" } else { "refused" }); r }
    ord7(s, l, o, v, n) { let f = fd(s); if f < 0 { return fail(c, libc::EBADF) } let (mut x, mut z) = ([0i32; 4], 16 as socklen_t);
        if (l, o) == (SOL, 0x1007) { settle(f); let e = if sock(f).state == 2 { std::mem::take(&mut sock(f).err) } else { err_of(f) }; x[0] = if e == 0 { 0 } else { wsa(e) as i32 } } else if libc::getsockopt(f, l as c_int, o as c_int, x.as_mut_ptr() as *mut c_void, &mut z) != 0 { return fail(c, errno()) }
        match (l, o) { (SOL, 0x80) => { wr16(v, x[0] as u32); wr16(v + 2, x[1] as u32); wr32(n, 4); return 0 } (SOL, 0x1005 | 0x1006) => x[0] = x[0] * 1000 + x[2] / 1000, _ => {} } if rd32(n) >= 4 { wr32(v, x[0] as u32); wr32(n, 4) } else if rd32(n) > 0 { wr8(v, x[0] as u32); wr32(n, 1) } 0 }
    ord18(n, r, w, e, t) { select(c, r, w, e, t) } ord151(s, f) { (0..rd32(f).min(1024)).any(|i| rd32(f + 4 + 4 * i) == s) as u32 }
    WSAIoctl(s, x, i, il, o, ol, r, ov, cb) { match x {
        // Each entry: flags, then address, broadcast address and netmask in 24 bytes each. Windows reports 255.255.255.255 for the broadcast address.
        0x4004_747F => { let v = ifaces(); let n = v.len() as u32 * 76; if ol < n { return fail(c, libc::EFAULT) } mem::fill(o, 0, n); for (i, x) in v.iter().enumerate() { let p = o + 76 * i as u32; log!("net", "interface {} mask {} flags {:x}", dotted(x.0), dotted(x.1), x.2); wr32(p, x.2); for (j, a) in [x.0, ALL, x.1].iter().enumerate() { let q = p + 4 + 24 * j as u32; wr16(q, 2); wr32(q + 4, *a) } } if r != 0 { wr32(r, n) } 0 }
        0x9800_000C => { if r != 0 { wr32(r, 0) } 0 } _ => { log!("net", "WSAIoctl {x:x}"); fail(c, libc::EOPNOTSUPP) } } }
}
