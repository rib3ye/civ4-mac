//! The computer players' turns in small pieces, with a picture after each.
//!
//! In one call of `CvGame::update` the game lets a computer player move its units, group after group, then runs that player's cities and goes on
//! with the next player, until some unit is busy with a move that can be seen. No picture is drawn meanwhile, and late in a game that stops the
//! screen for a second. `moves` below takes the same steps in the same order as `CvGame::updateMoves` (CvGame.cpp) and
//! `CvPlayerAI::AI_unitUpdate` (CvPlayerAI.cpp), but once `BUDGET` is used up it notes where it is and goes back; the game draws, and the next
//! `CvGame::update` goes on at that place. What `update` does besides (scores, timers, dead players) waits until the last piece is done, so the
//! computer players find everything as they would without the pictures in between, and decide the same.
//!
//! Some of these pieces are long themselves: a player's cities and research, or one group that looks for a way to twenty places. `between` draws a
//! picture from inside such a piece, at the start of functions chosen for it (`Kind::Pause`): the second half of the exe's own function for one
//! picture (scene, interface, drawing). What could change the game is left out: its first half (keys, network messages, `CvGame::update`), the
//! window messages (clicks) and the step that loads a game or leaves it. All that waits for the next picture of the usual kind.
//!
//! Not in network games: there every machine must take the same steps between two pictures. CIV4_SLICE=0 switches it off, other numbers are ms.
use crate::{loader, on}; use std::{collections::{HashMap, VecDeque}, sync::OnceLock, time::{Duration, Instant}}; use x86::*;
include!("slice_table.rs");
fn budget() -> Duration { static B: OnceLock<Duration> = OnceLock::new(); *B.get_or_init(|| Duration::from_millis(std::env::var("CIV4_SLICE").ok().and_then(|v| v.parse().ok()).unwrap_or(25))) }
/// When `between` draws: a little later than `moves` would stop, because after a stop there the player can do something.
fn pause() -> Duration { static B: OnceLock<Duration> = OnceLock::new(); *B.get_or_init(|| std::env::var("CIV4_PAUSE").ok().and_then(|v| v.parse().ok()).map_or(budget() * 6 / 5, Duration::from_millis)) }
/// The functions that something stands in front of.
#[derive(Clone, Copy, PartialEq)] enum Kind { Update, DoTurn, War, Moves, Timers, TurnTimer, Assign, Verify, Group, Pause, Sight, Groups, Network }
#[derive(Clone, Copy)] struct Spot { kind: Kind, f: GuestFn, l: &'static Lib, /** counts only when called from here (0 = from anywhere) */ from: [u32; 4] }
static mut SPOTS: Option<HashMap<u32, Spot>> = None;
/// The groups that `AI_unitUpdate` has not asked yet: by number for a computer player (it works through a sorted copy of its list), the next
/// one in the player's own list for the automatic units of a human player.
enum Rest { Ids(VecDeque<u32>), From(u32) }
/// What a player's turn does next. `Missions` holds the place in the player's list of groups.
enum Step { Start, Units(Rest), Moved, Missions(Option<u32>), End }
struct Cut { game: u32, turn: u32, count: u32, player: u32, step: Step }
static mut CUT: Option<Cut> = None; static mut REST: Option<Rest> = None;
/// The game calls `update` four times a second. While something is left to do it shall come again right after the next picture, so the time of the
/// last call, which the exe keeps in its CMessageControl, is moved back. This is what stood there when the turn was first cut.
static mut BEGAN: Option<u32> = None; const LAST_SLICE: u32 = 0x3194;
/// Is this call of `update` one that may stop early, and does it go on with an earlier one? Pieces done in it; when the first piece since the last picture began.
static mut CUTS: bool = false; static mut RESUMED: bool = false; static mut WORK: u32 = 0; static mut SINCE: Option<Instant> = None;
/// Test aid (topic "ai"): what happened since the last picture, in ms.
static mut T: Vec<(f64, String)> = vec![]; static mut LAST: Option<Instant> = None;
unsafe fn ms() -> f64 { LAST.map_or(0., |l| l.elapsed().as_secs_f64() * 1e3) }
unsafe fn say(s: impl FnOnce() -> String) { if on!("ai") || crate::diary::on() { T.push((ms(), s())) } }
unsafe fn over() -> bool { CUTS && WORK > 0 && (NESTED > 0 || SINCE.is_some_and(|t| t.elapsed() >= budget())) }

/// Pictures drawn by `between` in this call of `update`; is one being drawn; the exe's picture function that called `update` (its ebp).
static mut NESTED: u32 = 0; static mut DRAWING: bool = false; static mut FRAME: u32 = 0;
/// The exe's function for one picture, where it calls `update` (the return address) and where its second half begins.
const CALLED: u32 = 0x415321; const HALF: u32 = 0x415335;
/// Seconds since the last picture for the exe's own frame (at `[ebp-0x1c]`, with the time at `[ebp-0x24]`); it notes the time of the last picture in its CMessageControl.
unsafe fn clock(c: &mut Cpu, l: &'static Lib, bp: u32) { let g = c.invoke(l.gc, &[]); let last = rd32(on_(c, l.control, g, &[]) + LAST_SLICE + 4); let now = crate::kernel::ms(); wr32(bp - 0x24, now); wr32(bp - 0x1c, (now.wrapping_sub(last) as f32 * 0.001).clamp(0., 0.25).to_bits()) }
/// Is it time for a picture from inside a piece?
/// Is this picture drawn from inside a piece?
pub fn nested() -> bool { unsafe { DRAWING } }
/// Moments at which a picture would show something the game never means to show. `BLIND`: `CvTeam::changeExtraWaterSeeFromCount` (a team learns to see farther over water) takes the view of every
/// square from every team, works out all trade networks, and only then gives it back; all units would be gone for a while. `SAFE`: which searches may be interrupted. The one for trade networks
/// also runs in the middle of a unit's step, when squares are revealed one by one: the unit has left its old square and is not on the new one yet. So it counts only inside the functions that are
/// called when a change is complete (`GROUPS`).
static mut BLIND: bool = false; static mut GIVING: bool = false; static mut GROUPS: bool = false; static mut SAFE: bool = true; static mut FINDERS: [u32; 6] = [0; 6];
#[inline(always)] unsafe fn due() -> bool { CUTS && FRAME != 0 && !DRAWING && !BLIND && SINCE.is_some_and(|t| t.elapsed() >= pause()) }
static mut LIB: Option<&'static Lib> = None;
/// Test aid: CIV4_PAUSES=address,address,… (hex) draws only from inside these functions.
fn wanted(at: u32) -> bool { static W: OnceLock<Option<Vec<u32>>> = OnceLock::new(); W.get_or_init(|| std::env::var("CIV4_PAUSES").ok().map(|v| v.split(',').filter_map(|x| u32::from_str_radix(x, 16).ok()).collect())).as_ref().is_none_or(|v| v.contains(&at)) }
/// For the report of a crash: from inside which functions the last pictures were drawn (the function, where it was called from, the time).
static mut WHERE: [(u32, u32, u32); 16] = [(0, 0, 0); 16]; static mut NWHERE: usize = 0;
pub unsafe fn report() { if NWHERE == 0 { return } eprintln!("pictures from inside a piece: {NWHERE}{}, now {}; the last ones:", if DRAWING { ", one right now" } else { "" }, crate::kernel::ms()); for i in NWHERE.saturating_sub(16)..NWHERE { let (f, r, t) = WHERE[i % 16]; eprintln!("  {t} in {f:x} from {r:x}") } }
/// The function from inside which the current picture is drawn, 0 for a normal one.
pub unsafe fn place() -> u32 { if DRAWING { WHERE[(NWHERE - 1) % 16].0 } else { 0 } }
/// Draw a picture now, in the middle of the game's calculation. false: that ended in a jump out of here, the caller must return at once.
unsafe fn between(c: &mut Cpu) -> bool {
    let b = hold(); if on!("nested") { eprintln!("[nested] picture {} from {:x}", crate::gpu::g().st.frames, c.eip); crate::seh::backtrace(c) } DRAWING = true; WHERE[NWHERE % 16] = (c.eip, rd32(c.r[4]), crate::kernel::ms()); NWHERE += 1; let keep = std::ptr::read(c); let l = LIB.unwrap_unchecked(); let g = c.invoke(l.gc, &[]); KEPT = finders(c, l, g).into_iter().filter(|&f| f != 0).map(|f| Finder::new(f)).collect(); c.r = keep.r;
    // the stack frame as the first half of the function leaves it
    let e = c.r[4]; let bp = e - 8; wr32(e - 4, HOST_RET); wr32(bp, c.r[5]); wr32(bp - 4, 0); wr32(bp - 8, 0xa507fd); wr32(bp - 0xc, rd32(c.fs)); wr32(c.fs, bp - 0xc);
    wr32(bp - 0x88, c.r[3]); wr32(bp - 0x8c, c.r[6]); wr32(bp - 0x90, c.r[7]); c.r[4] = bp - 0x90; wr32(bp - 0x10, c.r[4]); let app = rd32(FRAME - 0x18); wr32(bp - 0x18, app);
    clock(c, l, bp); c.r[5] = bp; c.r[7] = app; c.eip = HALF; busy(0); interp::run(c); let fine = c.eip == HOST_RET || c.landed(HOST_RET, e); busy(1);
    DRAWING = false; if !fine { busy(b); return false } std::ptr::write(c, keep); for k in KEPT.iter() { k.put_back() }
    NESTED += 1; SINCE = Some(Instant::now()); say(|| match KEPT.iter().filter(|k| k.places.is_some()).count() { 0 => "goes on".into(), n => format!("goes on (the picture searched with {n})") }); KEPT.clear(); busy(b); true
}

pub unsafe fn install(tables: &[&[(u32, GuestFn)]]) {
    let all: HashMap<u32, GuestFn> = tables.iter().flat_map(|t| t.iter().copied()).collect(); crate::route::install(&all);
    if !budget().is_zero() || crate::route::wanted() { if let (Some(&a), Some(&b)) = (all.get(&A_SEARCH), all.get(&A_NODE)) { SEARCH = Some(a); NODE = Some(b); loader::set_fn(A_SEARCH, search); loader::set_fn(A_NODE, node) } }
    if budget().is_zero() && !on!("ai") { return } let mut m = HashMap::new();
    for (at, l) in LIBS.iter().enumerate() { if !all.contains_key(&l.update) { continue }
        for (a, kind) in [(l.update, Kind::Update), (l.do_turn, Kind::DoTurn), (l.war, Kind::War), (l.moves, Kind::Moves), (l.timers, Kind::Timers), (l.turn_timer, Kind::TurnTimer), (l.assign, Kind::Assign), (l.verify, Kind::Verify), (l.group, Kind::Group), (l.sight, Kind::Sight), (l.groups, Kind::Groups), (l.player_groups, Kind::Network), (l.plot_groups, Kind::Network)].into_iter().chain(PAUSES[at].iter().chain(FROM[at].iter().map(|(a, _)| a)).map(|&a| (a, Kind::Pause))) { let Some(&f) = all.get(&a) else { eprintln!("[slice] no function at {a:x}"); continue }; m.insert(a, Spot { kind, f, l, from: { let mut v = FROM[at].iter().filter(|x| x.0 == a).map(|x| x.1).chain(NETS[at].iter().copied().filter(|_| a == l.plot_groups)); std::array::from_fn(|_| v.next().unwrap_or(0)) } }); loader::set_fn(a, hook) }
    }
    SPOTS = Some(m); if budget().is_zero() { return }
    if let Some(&a) = all.get(&A_WRITE) { WRITE = Some(a); loader::set_fn(A_WRITE, write) }
    if let (Some(&a), Some(&b)) = (all.get(&A_INPUT), all.get(&A_LATER)) { INPUT = Some(a); LATER = Some(b); loader::set_fn(A_INPUT, input); loader::set_fn(A_LATER, later) }
}
/// Left out of the second half of the picture function in `between`. A_INPUT: the interface library takes the window messages; the click on a button
/// is carried out there. A_LATER: counts down the pictures until the next scene (a load, the main menu); at 1 the caller goes there, and the game that
/// a piece is just working on is gone. (The usual pictures call both directly, not through here.)
const A_INPUT: u32 = 0x759de0; const A_LATER: u32 = 0x415cf0; static mut INPUT: Option<GuestFn> = None; static mut LATER: Option<GuestFn> = None;
unsafe extern "C" fn input(c: &mut Cpu) { if DRAWING { c.r[0] = 1; c.ret(4) } else { INPUT.unwrap_unchecked()(c) } }
unsafe extern "C" fn later(c: &mut Cpu) { if DRAWING { c.r[0] = 0; c.ret(0) } else { LATER.unwrap_unchecked()(c) } }
/// A save (the automatic one comes in the middle of `CvGame::doTurn`) is written in hundreds of thousands of small parts, 0.3 s late in a game.
const A_WRITE: u32 = 0x68b350; static mut WRITE: Option<GuestFn> = None;
unsafe extern "C" fn write(c: &mut Cpu) { TICK = TICK.wrapping_add(1); if TICK & 63 == 0 && due() && wanted(A_WRITE) && !between(c) { return } WRITE.unwrap_unchecked()(c) }
// The exe's search for a way (A*) can take 0.2 s on a big map, so a picture may also come in the middle of one, before the next place is looked at.
// The object that searches (in ecx: 0x50 bytes, with a table of columns of places at +0x4c) keeps its last result, and the game reads that later.
// So everything a picture changes in one of the six that belong to the game's rules is put back afterwards: the object itself, and if the picture
// searched with it also its places. The interface has one of its own. Others are made for one search and thrown away (CvPlot::updateIrrigated):
// nothing of theirs may be touched here, their memory is soon used for something else.
const A_SEARCH: u32 = 0x693e00; const A_NODE: u32 = 0x6940b0; const HEAD: usize = 0x50; const PLACE: usize = 0x58;
struct Finder { at: u32, head: [u8; HEAD], places: Option<Vec<u8>> }
static mut SEARCH: Option<GuestFn> = None; static mut NODE: Option<GuestFn> = None; static mut TICK: u32 = 0; static mut KEPT: Vec<Finder> = vec![];
impl Finder {
    unsafe fn new(at: u32) -> Finder { Finder { at, head: std::ptr::read(hp(at) as *const _), places: None } }
    unsafe fn columns(&self) -> impl Iterator<Item = (usize, usize)> { let at = self.at; let n = rd32(at + 0x20) as usize * PLACE; let t = rd32(at + 0x4c); (0..if t == 0 { 0 } else { rd32(at + 0x1c) }).map(move |x| (hp(rd32(t + 4 * x)), n)) }
    unsafe fn keep_places(&mut self) { if self.places.is_none() { let mut v = vec![]; for (p, n) in self.columns() { v.extend_from_slice(std::slice::from_raw_parts(p as *const u8, n)) } self.places = Some(v) } }
    unsafe fn put_back(&self) { std::ptr::write(hp(self.at) as *mut _, self.head); if let Some(v) = &self.places { let mut o = 0; for (p, n) in self.columns() { std::ptr::copy_nonoverlapping(v.as_ptr().add(o), p as *mut u8, n); o += n } } }
}
unsafe extern "C" fn search(c: &mut Cpu) {
    if DRAWING { let b = hold(); let f = c.r[1]; if let Some(k) = KEPT.iter_mut().find(|k| k.at == f) { k.keep_places() } busy(b) }
    let old = SAFE; let f = c.r[1]; SAFE = f != 0 && (FINDERS[..4].contains(&f) || f == FINDERS[5] && GROUPS); SEARCH.unwrap_unchecked()(c); SAFE = old
}
unsafe extern "C" fn node(c: &mut Cpu) { TICK = TICK.wrapping_add(1); if TICK & 7 == 0 && SAFE && due() && wanted(A_NODE) && !between(c) { return } crate::route::place(c, NODE.unwrap_unchecked()) }
fn twice() -> bool { static B: OnceLock<bool> = OnceLock::new(); *B.get_or_init(|| std::env::var("CIV4_TWICE").is_ok()) }
unsafe fn finders(c: &mut Cpu, l: &Lib, g: u32) -> [u32; 6] { [l.f_path, l.f_step, l.f_route, l.f_border, l.f_area, l.f_plotgroup].map(|f| on_(c, f, g, &[])) }
/// Call a function of the game on the object `this`.
unsafe fn on_(c: &mut Cpu, f: u32, this: u32, args: &[u32]) -> u32 { c.r[1] = this; c.invoke(f, args) }
unsafe fn is(c: &mut Cpu, f: u32, this: u32) -> bool { on_(c, f, this, &[]) & 0xff != 0 }
unsafe extern "C" fn hook(c: &mut Cpu) {
    let Spot { kind, f, l, from } = SPOTS.as_ref().unwrap_unchecked()[&c.eip]; let this = c.r[1];
    match kind {
        Kind::Update => {
            let b = hold(); let g = c.invoke(l.gc, &[]); let ic = on_(c, l.init_core, g, &[]); let found = finders(c, l, g); CUTS = !budget().is_zero() && !is(c, l.net, this) && on_(c, l.mp_option, ic, &[0]) & 0xff == 0;
            let (n, t) = (on_(c, l.count, this, &[]), on_(c, l.turn, this, &[])); if CUT.as_ref().is_some_and(|x| !CUTS || x.game != this || x.count != n || x.turn != t) { say(|| "place lost".into()); CUT = None; BEGAN = None }
            GAME = this + l.dirty + 4; if n.wrapping_sub(COUNT) > 1 { crate::user::SAVED.store(crate::kernel::ms(), std::sync::atomic::Ordering::Relaxed) } COUNT = n; RESUMED = CUT.is_some(); WORK = 0; if SINCE.is_none() { SINCE = Some(Instant::now()) } let d = this + l.dirty; let old = rd8(d); if RESUMED { wr8(d, 0) } say(|| format!("update {n}{}", if RESUMED { " goes on" } else { "" })); busy(b);
            (BLIND, GIVING, GROUPS, SAFE) = (false, false, false, true); FINDERS = found; NESTED = 0; LIB = Some(l); FRAME = if rd32(c.r[4]) == CALLED { c.r[5] } else { 0 }; c.r[1] = this; c.eip = l.update; f(c); if c.eip == UNWIND { return } let b = hold(); let back = c.eip; if NESTED > 0 { clock(c, l, FRAME) } FRAME = 0; if RESUMED && old != 0 { wr8(d, 1) } RESUMED = false;
            let m = on_(c, l.control, g, &[]) + LAST_SLICE; if CUT.is_some() { let v = rd32(m); if BEGAN.is_none() { BEGAN = Some(v) } wr32(m, v.wrapping_sub(10_000)) } else if let Some(v) = BEGAN.take() { wr32(m, v) }
            c.eip = back; busy(b)
        }
        Kind::Moves => { let b = hold(); if CUTS { moves(c, l, this); busy(b); c.ret(0) } else { let t = ms(); busy(b); f(c); let b = hold(); say(|| format!("moves {:.0}", ms() - t)); busy(b) } }
        Kind::DoTurn => { let b = hold(); let t = ms(); busy(b); f(c); let b = hold(); WORK += 1; say(|| format!("game's turn {:.0}", ms() - t)); busy(b) }
        Kind::Group => {
            let ret = rd32(c.r[4]); let (node, player) = (c.r[6], c.r[5]); let b = hold(); let t = ms(); busy(b); f(c); if c.eip != ret { return }
            let b = hold(); WORK += 1; say(|| format!("group {this:x} {:.0}{}", ms() - t, if c.r[0] & 0xff != 0 { " busy" } else { "" }));
            // end the loop of AI_unitUpdate here by answering "busy"; `moves` notes the rest
            if c.r[0] & 0xff == 0 && (ret == l.site_human || ret == l.site_computer) && over() {
                let rest = if ret == l.site_human { (node != 0).then(|| Rest::From(rd32(node + 4))) } else { let mut v = VecDeque::new(); let mut n = rd32(node + 8); while n != 0 { v.push_back(rd32(n + 4)); n = rd32(n + 8) } (!v.is_empty()).then_some(Rest::Ids(v)) };
                let _ = player; if rest.is_some() { REST = rest; c.r[0] |= 1 }
            }
            busy(b)
        }
        Kind::Pause => { if due() && (from[0] == 0 || from.contains(&rd32(c.r[4]))) && wanted(c.eip) && !between(c) { return } f(c) }
        Kind::Sight => { let give = c.arg(0) & 0xff != 0; if give { GIVING = true } else { BLIND = true } f(c); if give { (BLIND, GIVING) = (false, false) } }
        // called at the end of `Sight`: everything can be seen again
        Kind::Groups => {
            // Left out the first time (0.05 s in one piece without a picture): whether squares are connected depends on what a team has ever seen, not on what it sees at the moment, so the same work done again
            // a moment later, when the view is back, finds the same. CIV4_TWICE=1: both times, as in the original.
            if BLIND && !GIVING && !twice() { let b = hold(); if on!("ai") { eprintln!("[ai] networks left out while nobody sees anything") } busy(b); return c.ret(0) }
            if GIVING { BLIND = false } let old = GROUPS; GROUPS = true; f(c); GROUPS = old }
        // one player's networks (war, peace, a new technology), or one square's after it got another owner, a road or a fort; nothing is half done then
        Kind::Network => { let old = GROUPS; GROUPS |= from[0] == 0 || from.contains(&rd32(c.r[4])); f(c); GROUPS = old }
        // not again when an earlier call goes on, and not before the last piece is done
        Kind::War if RESUMED => c.ret(0), Kind::Timers | Kind::TurnTimer | Kind::Assign if CUT.is_some() => c.ret(0), Kind::Verify if CUT.is_some() && rd32(c.r[4]) == l.verify_ret => c.ret(0),
        _ => f(c),
    }
}
/// Is a game running? (`CvGame::isFinalInitialized`; the byte behind the one for the scores.)
pub unsafe fn running() -> bool { GAME != 0 && rd8(GAME) != 0 }
static mut GAME: u32 = 0; static mut COUNT: u32 = 0;
/// `CvGame::updateMoves`, from the start or from where the last call stopped.
unsafe fn moves(c: &mut Cpu, l: &'static Lib, game: u32) {
    let mut cut = CUT.take(); let first = cut.as_ref().map_or(0, |x| x.player);
    for i in first..l.players {
        let p = c.invoke(l.player, &[i]); let mut step = cut.take().map_or(Step::Start, |x| x.step); if !is(c, l.alive, p) || !is(c, l.active, p) { continue }
        loop {
            if over() { let (count, turn) = (on_(c, l.count, game, &[]) + 1, on_(c, l.turn, game, &[])); say(|| format!("stop at player {i}: {}", match &step { Step::Start => "start".into(), Step::Units(Rest::Ids(v)) => format!("{} groups", v.len()), Step::Units(_) => "own units".into(), Step::Moved => "moved".into(), Step::Missions(_) => "missions".into(), Step::End => "end".to_string() })); CUT = Some(Cut { game, turn, count, player: i, step }); return }
            step = match step {
                Step::Start => if is(c, l.auto, p) { Step::Missions(None) } else { say(|| format!("units of player {i}")); REST = None; on_(c, rd32(rd32(p) + 0x20), p, &[]); match REST.take() { Some(r) => Step::Units(r), None => Step::Moved } },
                Step::Units(r) => match units(c, l, p, r) { Some(r) => Step::Units(r), None => Step::Moved },
                Step::Moved => { if !is(c, l.human, p) && !is(c, l.busy, p) && on_(c, l.ready, p, &[1]) & 0xff == 0 { on_(c, l.set_auto, p, &[1]); } if is(c, l.auto, p) { Step::Missions(None) } else { break } }
                Step::Missions(at) => { let t = ms(); let r = missions(c, l, p, at); say(|| format!("missions {:.0}", ms() - t)); match r { Some(at) => Step::Missions(Some(at)), None => Step::End } }
                // this ends the player's turn (its cities, its research) and starts the next one's
                Step::End => { if !is(c, l.busy, p) { let t = ms(); on_(c, l.set_auto, p, &[0]); WORK += 1; say(|| format!("turn of player {i} {:.0}", ms() - t)) } break }
            };
        }
    }
}
/// The rest of the loop in `AI_unitUpdate`. Returns what is left when the time is used up.
unsafe fn units(c: &mut Cpu, l: &'static Lib, p: u32, rest: Rest) -> Option<Rest> {
    let ask = |c: &mut Cpu, id: u32| { let g = on_(c, l.by_id, p, &[id]); g != 0 && { let f = rd32(rd32(g) + 0x18); on_(c, f, g, &[]) & 0xff != 0 } };
    match rest {
        Rest::Ids(mut v) => { while let Some(id) = v.pop_front() { if ask(c, id) { break } if !v.is_empty() && over() { return Some(Rest::Ids(v)) } } }
        Rest::From(id) => { let mut n = on_(c, l.head, p, &[]); while n != 0 && rd32(n + 4) != id { n = rd32(n + 8) } while n != 0 { let id = rd32(n + 4); n = rd32(n + 8); if ask(c, id) { break } if n != 0 && over() { return Some(Rest::From(rd32(n + 4))) } } }
    }
    None
}
/// Every group goes on with the mission it was given. `at`: the game's own counter in the list of groups.
unsafe fn missions(c: &mut Cpu, l: &'static Lib, p: u32, at: Option<u32>) -> Option<u32> {
    let e = c.r[4]; c.r[4] -= 4; let v = c.r[4]; wr32(v, at.unwrap_or(0)); let mut left = None;
    let mut g = on_(c, if at.is_some() { l.next } else { l.first }, p, &[v, 0]);
    while g != 0 { on_(c, l.mission, g, &[]); WORK += 1; if over() { left = Some(rd32(v)); break } g = on_(c, l.next, p, &[v, 0]) }
    c.r[4] = e; left
}
/// A picture is done.
pub unsafe fn picture(frame: u32) { SINCE = None; if (on!("ai") || crate::diary::on()) && SPOTS.is_some() { let d = ms(); if d >= crate::prof::limit(100.) { if on!("ai") { eprintln!("[ai] picture {frame}: {d:.0} ms"); for (t, s) in T.iter() { eprintln!("  {t:7.1} {s}") } } LONGEST = longest() } T.clear(); LAST = Some(Instant::now()) } }
static mut LONGEST: String = String::new();
/// The four longest waits between two notes of this picture, for the diary.
unsafe fn longest() -> String { let mut v = vec![]; let mut at = 0.; for (t, s) in T.iter() { v.push((t - at, s.as_str())); at = *t } if v.is_empty() { return String::new() } v.push((ms() - at, "end of the picture")); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.iter().take(4).filter(|x| x.0 >= 5.).map(|x| format!("; {:.0} ms before \"{}\"", x.0, x.1)).collect() }
pub unsafe fn last() -> String { std::mem::take(&mut LONGEST) }
