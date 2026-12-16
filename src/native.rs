use crate::Event;
use gpui::{Image, ImageFormat};
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    ptr,
    sync::{Arc, OnceLock},
};
static EVENTS: OnceLock<async_channel::Sender<Event>> = OnceLock::new();
unsafe extern "C" {
    fn bm_tint(bytes: *const u8, len: usize) -> u32;
    fn bm_controls(x: f64, y: f64, w: f64, h: f64);
    fn bm_material(mode: i32);
    fn bm_glass() -> i32;
    fn bm_opaque() -> i32;
    fn bm_reduced() -> i32;
    fn bm_menu(flags: i32);
    fn bm_init();
    fn bm_visibility(show: i32);
    fn bm_shuffle(enabled: i32);
    fn bm_pin(pin: i32, mini_pinned: i32);
    fn bm_resize(w: f64, h: f64, pin: i32, activate: i32);
    fn bm_prompt(tag: i32, title: *const c_char, value: *const c_char, ok: *const c_char);
    fn bm_files();
    fn bm_audio(cmd: i32, arg: f64, url: *const c_char, serial: i64, mime: *const c_char);
    fn bm_probe(url: *const c_char, mime: *const c_char) -> i32;
    fn bm_pos() -> f64;
    fn bm_info(title: *const c_char, artist: *const c_char, album: *const c_char, duration: f64);
    fn bm_art(bytes: *const u8, len: usize);
    fn bm_key(action: i32, input: *const c_char, output: *mut *mut c_char) -> i32;
    fn bm_free(p: *mut c_char);
    fn bm_symbol(name: *const c_char, color: i32, receive: extern "C" fn(*const u8, usize));
}
#[unsafe(no_mangle)]
extern "C" fn bm_event(code: i32, v: f64, p: *const c_char) {
    let s = if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    };
    if let Some(tx) = EVENTS.get() {
        let _ = tx.try_send(Event::Control(code, v, s));
    }
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
pub fn init(tx: async_channel::Sender<Event>) {
    let _ = EVENTS.set(tx);
    unsafe { bm_init() }
}
pub fn show(v: bool) {
    unsafe { bm_visibility(v as i32) }
}
pub fn shuffle(enabled: bool) {
    unsafe { bm_shuffle(enabled as i32) }
}
pub fn pin(v: bool, mini_pinned: bool) {
    unsafe { bm_pin(v as i32, mini_pinned as i32) }
}
pub fn resize(w: f64, h: f64, pin: bool, activate: bool) {
    unsafe { bm_resize(w, h, pin as i32, activate as i32) }
}
pub fn prompt(tag: i32, title: &str, value: &str, ok: &str) {
    unsafe { bm_prompt(tag, c(title).as_ptr(), c(value).as_ptr(), c(ok).as_ptr()) }
}
pub fn files() {
    unsafe { bm_files() }
}
pub fn audio(cmd: i32, arg: f64) {
    unsafe { bm_audio(cmd, arg, ptr::null(), 0, ptr::null()) }
}
pub fn load(s: &crate::Stream, serial: u64, volume: f64, preload: bool) {
    unsafe {
        bm_audio(
            preload as i32,
            volume,
            c(&s.url).as_ptr(),
            serial as i64,
            c(s.mime()).as_ptr(),
        )
    }
}
pub fn probe(s: &crate::Stream) -> i32 {
    unsafe { bm_probe(c(&s.url).as_ptr(), c(s.mime()).as_ptr()) }
}
pub fn position() -> f64 {
    unsafe { bm_pos() }
}
pub fn info(t: &crate::model::Item) {
    unsafe {
        bm_info(
            c(&t.title).as_ptr(),
            c(&t.artist).as_ptr(),
            c(&t.album).as_ptr(),
            t.seconds(),
        )
    }
}
pub fn art(data: &[u8]) {
    unsafe { bm_art(data.as_ptr(), data.len()) }
}
pub fn key(action: i32, input: &str) -> anyhow::Result<Option<String>> {
    let mut raw = ptr::null_mut();
    let status = unsafe { bm_key(action, c(input).as_ptr(), &mut raw) };
    anyhow::ensure!(status == 0, "Связка ключей недоступна ({status})");
    if raw.is_null() {
        return Ok(None);
    }
    let result = unsafe { CStr::from_ptr(raw) }
        .to_string_lossy()
        .into_owned();
    unsafe { bm_free(raw) };
    Ok(Some(result))
}
thread_local! {
 static SYMBOLS:RefCell<HashMap<(&'static str,i32),Arc<Image>>>=RefCell::default();
 static PNG:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}
extern "C" fn receive(p: *const u8, n: usize) {
    PNG.with(|d| {
        d.borrow_mut()
            .extend_from_slice(unsafe { std::slice::from_raw_parts(p, n) })
    })
}
pub fn symbol(name: &'static str, color: i32) -> Arc<Image> {
    SYMBOLS.with(|s| {
        s.borrow_mut()
            .entry((name, color))
            .or_insert_with(|| {
                unsafe { bm_symbol(c(name).as_ptr(), color, receive) };
                Arc::new(Image::from_bytes(ImageFormat::Png, PNG.with(|d| d.take())))
            })
            .clone()
    })
}

pub fn menu(flags: i32) {
    unsafe { bm_menu(flags) }
}

pub fn reduced() -> bool {
    unsafe { bm_reduced() != 0 }
}

pub fn tint(b: &[u8]) -> u32 {
    unsafe { bm_tint(b.as_ptr(), b.len()) }
}

pub fn supports_glass() -> bool {
    unsafe { bm_glass() != 0 }
}
pub fn reduce_transparency() -> bool {
    unsafe { bm_opaque() != 0 }
}
pub fn material(mode: u8) {
    unsafe { bm_material(mode.into()) }
}

pub fn controls(b: gpui::Bounds<gpui::Pixels>) {
    unsafe {
        bm_controls(
            b.origin.x.to_f64(),
            b.origin.y.to_f64(),
            b.size.width.to_f64(),
            b.size.height.to_f64(),
        )
    }
}
