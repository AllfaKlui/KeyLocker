#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod net;
#[cfg(windows)]
mod win;

fn main() {
    #[cfg(windows)]
    win::run();
    #[cfg(not(windows))]
    eprintln!("KeyLocker roda apenas no Windows. Para ver o desenho: cargo run --example preview");
}
