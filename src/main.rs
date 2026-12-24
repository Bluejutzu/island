// no console window next to the island
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    if let Err(e) = win::app::run() {
        win::tell(&format!("Island had to stop.\n\n{e}"));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Island only runs on Windows. The tests run anywhere: cargo test");
}
