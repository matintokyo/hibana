pub mod app;
pub mod atlas;
pub mod audio;
pub mod draw;
pub mod gpu;
pub mod marks;
pub mod session;
pub mod sim;

pub fn run() {
    app::run();
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    app::run();
}
