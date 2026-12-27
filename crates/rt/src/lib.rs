//! The Windows side of the port: what the recompiled code expects from the operating system.
#![allow(static_mut_refs, non_snake_case, clippy::missing_safety_doc)]
#[macro_use] pub mod api;
pub mod table; pub mod view; pub mod bubble; pub mod size; pub mod still; pub mod hint; pub mod name; pub mod textsize; pub mod icons; pub mod buttons; pub mod small; pub mod ground; pub mod units; pub mod flicker; pub mod edges; pub mod boot; pub mod crash; pub mod freed; pub mod shader; pub mod ff; pub mod gpu; pub mod warm; pub mod d3d9; pub mod sdl; pub mod user; pub mod gdi; pub mod letters; pub mod sound; pub mod music; pub mod popup; pub mod trace; pub mod slice; pub mod route; pub mod load; pub mod globe; pub mod city; pub mod prof; pub mod stops; pub mod diary; pub mod remote; pub mod mem; pub mod gil; pub mod loader; pub mod seh; pub mod kernel; pub mod files; pub mod text; pub mod misc; pub mod net;
pub use x86::*;
/// Log when CIV4_LOG contains the topic (or "all").
pub fn topic(t: &str) -> bool { use std::sync::OnceLock; static L: OnceLock<String> = OnceLock::new(); let l = L.get_or_init(|| std::env::var("CIV4_LOG").unwrap_or_default()); l == "all" || l.split(',').any(|x| x == t) }
/// The same question, remembered at each place that asks.
#[macro_export] macro_rules! on { ($t:expr) => {{ static S: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2); match S.load(std::sync::atomic::Ordering::Relaxed) { 2 => { let b = $crate::topic($t); S.store(b as u8, std::sync::atomic::Ordering::Relaxed); b } v => v == 1 } }} }
#[macro_export] macro_rules! log { ($t:expr, $($a:tt)*) => { if $crate::on!($t) { eprintln!("[{}] {}", $t, format!($($a)*)); } } }
/// Every hand-written Windows library.
pub fn tables() -> Vec<&'static [api::Api]> { vec![misc::CON, misc::ADV2, kernel::K32, files::FILES, misc::ADV, misc::OLE, misc::OAUT, misc::SHELL, misc::SHLW, misc::VERSION, misc::TIMER, net::WS2, user::USER, user::CHARW, user::EXTRA, gdi::GDI, d3d9::D9, sound::DSOUND, sound::WAVE, sound::MORE] }
