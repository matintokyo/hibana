fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    hibana::run();
}
