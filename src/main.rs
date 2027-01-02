// no console window next to the island
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    let word = std::env::args().nth(1).unwrap_or_default();
    if word == "--quit" {
        // the installer asks for that, and nobody may be there to hear it
        let _ = island::program::call::Call::new()
            .and_then(|mut c| c.say(&island::program::talk::Said::Quit, &Default::default()));
        return;
    }
    win::program::crash::watch();
    if let Err(e) = win::app::run(&word) {
        win::program::crash::stopped(&e.to_string());
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Island only runs on Windows. The tests run anywhere: cargo test");
}
