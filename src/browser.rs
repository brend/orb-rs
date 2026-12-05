//! WebAssembly bindings for the browser host in web/orb.js.
use crate::game::{Canvas, Keyboard};

pub struct Browser;

#[link(wasm_import_module = "orb")]
unsafe extern "C" {
    fn key_held(ptr: *const u8, len: usize) -> i32;
    fn key_pressed(ptr: *const u8, len: usize) -> i32;
    fn clear(ptr: *const u8, len: usize);
    fn rect(x: f64, y: f64, w: f64, h: f64, ptr: *const u8, len: usize);
    fn circle(x: f64, y: f64, radius: f64, ptr: *const u8, len: usize);
    fn text(
        x: f64,
        y: f64,
        size: f64,
        ptr: *const u8,
        len: usize,
        color: *const u8,
        color_len: usize,
    );
}

// The JS host reads borrowed UTF-8 bytes synchronously during each import call.
impl Keyboard for Browser {
    fn held(&self, code: &str) -> bool {
        unsafe { key_held(code.as_ptr(), code.len()) != 0 }
    }
    fn pressed(&self, code: &str) -> bool {
        unsafe { key_pressed(code.as_ptr(), code.len()) != 0 }
    }
}

impl Canvas for Browser {
    fn clear(&mut self, color: &str) {
        unsafe { clear(color.as_ptr(), color.len()) }
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: &str) {
        unsafe { rect(x, y, w, h, color.as_ptr(), color.len()) }
    }
    fn circle(&mut self, x: f64, y: f64, radius: f64, color: &str) {
        unsafe { circle(x, y, radius, color.as_ptr(), color.len()) }
    }
    fn text(&mut self, x: f64, y: f64, size: f64, value: &str, color: &str) {
        unsafe {
            text(
                x,
                y,
                size,
                value.as_ptr(),
                value.len(),
                color.as_ptr(),
                color.len(),
            )
        }
    }
}

/// Export the two entry points used by the browser host from a wasm cdylib.
#[macro_export]
macro_rules! browser_game {
    ($scene:expr) => {
        std::thread_local! {
            static GAME: std::cell::RefCell<$crate::game::Game> =
                std::cell::RefCell::new($crate::game::Game::new(Box::new($scene)));
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn orb_update(seconds: f64) {
            GAME.with_borrow_mut(|game| game.update(&$crate::browser::Browser, seconds));
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn orb_draw(alpha: f64) {
            GAME.with_borrow(|game| game.draw(&mut $crate::browser::Browser, alpha));
        }
    };
}
