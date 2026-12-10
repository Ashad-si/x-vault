// Thin passthrough — all application logic lives in lib.rs (required for
// mobile builds and keeps the binary entry point minimal).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    x_vault_lib::run();
}
