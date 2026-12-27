//! Declaring host functions. Arguments are read from the guest stack; the body's value goes to eax.
use x86::*;
pub struct Api { pub dll: &'static str, pub name: &'static str, pub f: GuestFn }
/// With CIV4_APIS=a,b only calls whose names contain one of these are logged.
pub fn wanted(n: &str) -> bool { static W: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new(); let w = W.get_or_init(|| std::env::var("CIV4_APIS").unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect()); w.is_empty() || w.iter().any(|x| n.contains(x.as_str())) }
/// Leave a host function: put the result in eax and pop the arguments, unless an exception is unwinding through us.
#[inline(always)] pub unsafe fn leave(c: &mut Cpu, esp: u32, r: u32, pop: u32) { busy(0); if c.eip == UNWIND { return } c.r[0] = r; c.r[4] = esp; c.ret(pop) }
#[macro_export] macro_rules! count { () => { 0u32 }; ($h:ident $($t:ident)*) => { 1u32 + $crate::count!($($t)*) } }
#[macro_export] macro_rules! api {
    ($tab:ident, $dll:expr, $c:ident; $($name:ident($($a:ident),*) $body:block)*) => {
        #[allow(non_snake_case, unused_variables, unused_mut, unused_assignments, unreachable_code, clippy::all)] mod $tab { use super::*;
            $(pub unsafe extern "C" fn $name($c: &mut Cpu) {
                let esp = $c.r[4]; $crate::gil::tick($c); let mut _n = 0u32; $(let mut $a = $c.arg(_n); _n += 1;)* $c.eip = 0;
                let pr = $crate::on!("hitch"); if pr { $crate::prof::enter(stringify!($name)) } let r: u32 = (|| -> u32 { $body })(); if pr { $crate::prof::leave() }
                if $crate::on!("api") && $crate::api::wanted(stringify!($name)) { eprintln!("[api {}] {}({}) = {:#x}", $c.tid, stringify!($name), { let v: Vec<String> = vec![$(format!("{:x}", $a)),*]; v.join(",") }, r); if $crate::on!("ret") { eprintln!("    from {}", $crate::crash::guest_stack($c.r[4], 5).iter().map(|x| x.1.clone()).collect::<Vec<_>>().join(" ")) } }
                $crate::api::leave($c, esp, r, 4 * $crate::count!($($a)*)); })* }
        pub static $tab: &[$crate::api::Api] = &[$($crate::api::Api { dll: $dll, name: stringify!($name), f: $tab::$name }),*];
    };
}
/// Same, for an interface: the names become vtable slots in order.
#[macro_export] macro_rules! vtable { ($tab:ident, $c:ident; $($t:tt)*) => { $crate::api!($tab, "com", $c; $($t)*); } }
