//! Desktop calendar window.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)] mod app;
#[cfg(windows)] mod editor;
#[cfg(windows)] mod search;
#[cfg(windows)] mod settings;
#[cfg(windows)] mod sheet;
#[cfg(windows)] mod system;
#[cfg(windows)] mod toast;

#[cfg(windows)]
fn main() { app::main() }
#[cfg(not(windows))]
fn main() { eprintln!("Playvas Calendar runs on Windows only.") }
