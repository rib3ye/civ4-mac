//! The few SDL3 calls we need, declared by hand.
use std::ffi::{c_char, c_int, c_void};
#[link(name = "SDL3")] extern "C" { pub fn SDL_GetPowerInfo(seconds: *mut i32, percent: *mut i32) -> i32;
    pub fn SDL_Init(f: u32) -> bool; pub fn SDL_GetError() -> *const c_char; pub fn SDL_RestoreWindow(w: *mut c_void) -> bool; pub fn SDL_SetHint(n: *const c_char, v: *const c_char) -> bool; pub fn SDL_SetAppMetadata(n: *const c_char, v: *const c_char, i: *const c_char) -> bool;
    pub fn SDL_CreateWindow(t: *const c_char, w: c_int, h: c_int, f: u64) -> *mut c_void; pub fn SDL_GetWindowSizeInPixels(w: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool; pub fn SDL_PushEvent(e: *mut c_void) -> bool; pub fn SDL_SetWindowSize(w: *mut c_void, x: c_int, y: c_int) -> bool; pub fn SDL_SetWindowFullscreen(w: *mut c_void, f: bool) -> bool; pub fn SDL_GetWindowSize(w: *mut c_void, x: *mut c_int, y: *mut c_int) -> bool; pub fn SDL_ShowWindow(w: *mut c_void) -> bool; pub fn SDL_SetWindowPosition(w: *mut c_void, x: c_int, y: c_int) -> bool; pub fn SDL_GetWindowFlags(w: *mut c_void) -> u64; pub fn SDL_RaiseWindow(w: *mut c_void) -> bool;
    pub fn SDL_Metal_CreateView(w: *mut c_void) -> *mut c_void; pub fn SDL_Metal_GetLayer(v: *mut c_void) -> *mut c_void;
    pub fn SDL_WaitEventTimeout(e: *mut u64, ms: i32) -> bool; pub fn SDL_PollEvent(e: *mut u64) -> bool; pub fn SDL_StartTextInput(w: *mut c_void) -> bool;
    pub fn SDL_RunOnMainThread(f: extern "C" fn(*mut c_void), u: *mut c_void, wait: bool) -> bool;
    pub fn SDL_CreateSurfaceFrom(w: c_int, h: c_int, fmt: u32, px: *const c_void, pitch: c_int) -> *mut c_void; pub fn SDL_DestroySurface(s: *mut c_void); pub fn SDL_CreateColorCursor(s: *mut c_void, x: c_int, y: c_int) -> *mut c_void; pub fn SDL_CreateSystemCursor(i: c_int) -> *mut c_void; pub fn SDL_SetCursor(c: *mut c_void) -> bool; pub fn SDL_ShowCursor() -> bool; pub fn SDL_HideCursor() -> bool; pub fn SDL_WarpMouseInWindow(w: *mut c_void, x: f32, y: f32);
    pub fn SDL_ShowSimpleMessageBox(f: u32, t: *const c_char, m: *const c_char, w: *mut c_void) -> bool; pub fn SDL_SetClipboardText(t: *const c_char) -> bool; pub fn SDL_GetClipboardText() -> *mut c_char;
    pub fn SDL_GetPrimaryDisplay() -> u32; pub fn SDL_GetDesktopDisplayMode(d: u32) -> *const [u32; 12];
    pub fn SDL_OpenAudioDeviceStream(d: u32, spec: *const [i32; 3], cb: Option<extern "C" fn(*mut c_void, *mut c_void, c_int, c_int)>, u: *mut c_void) -> *mut c_void; pub fn SDL_PutAudioStreamData(s: *mut c_void, b: *const c_void, n: c_int) -> bool; pub fn SDL_ResumeAudioStreamDevice(s: *mut c_void) -> bool; pub fn SDL_GetAudioStreamDevice(s: *mut c_void) -> u32; pub fn SDL_GetAudioDeviceName(d: u32) -> *const std::ffi::c_char; pub fn SDL_GetAudioDeviceFormat(d: u32, spec: *mut [i32; 3], n: *mut c_int) -> bool;
}
/// Run on the main thread and wait. Must not be called with the guest lock needed by the main thread.
pub fn on_main<T, F: FnOnce() -> T>(f: F) -> T {
    struct P<T, F> { f: Option<F>, r: Option<T> } extern "C" fn go<T, F: FnOnce() -> T>(u: *mut c_void) { let p = unsafe { &mut *(u as *mut P<T, F>) }; p.r = Some((p.f.take().unwrap())()); }
    let mut p = P { f: Some(f), r: None }; unsafe { SDL_RunOnMainThread(go::<T, F>, &mut p as *mut _ as *mut c_void, true); } p.r.unwrap()
}
