//! Desktop calendar window.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)] mod app;
#[cfg(windows)] mod corner;
#[cfg(windows)] mod editor;
#[cfg(windows)] mod fetch;
#[cfg(windows)] mod files;
#[cfg(windows)] mod google;
#[cfg(windows)] mod looks;
#[cfg(windows)] mod maker;
#[cfg(windows)] mod mine;
#[cfg(windows)] mod months;
#[cfg(windows)] mod peek;
#[cfg(windows)] mod quick;
#[cfg(windows)] mod search;
#[cfg(windows)] mod settings;
#[cfg(windows)] mod sheet;
#[cfg(windows)] mod slip;
#[cfg(windows)] mod sticker;
#[cfg(windows)] mod sync;
#[cfg(windows)] mod system;
#[cfg(windows)] mod toast;
#[cfg(windows)] mod web;

#[cfg(windows)]
fn main() { app::main() }
#[cfg(not(windows))]
fn main() { eprintln!("Playvas Calendar runs on Windows only.") }
