//! `farol tray`: ícone na bandeja do sistema.

mod icon;
mod notifier;
pub mod view;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as backend;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod desktop;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use desktop as backend;

use crate::core::config::Config;
use crate::core::{paths, session};
use std::sync::{Arc, Mutex};

/// Garante uma única instância. O lock vale enquanto o arquivo ficar aberto.
fn single_instance() -> Option<std::fs::File> {
    let dir = paths::state_dir();
    session::ensure_dir(&dir).ok()?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("tray.lock"))
        .ok()?;
    f.try_lock().ok()?;
    Some(f)
}

pub fn run() -> Result<(), String> {
    let _lock = single_instance().ok_or("o farol tray já está rodando")?;
    let cfg = Arc::new(Mutex::new(Config::load()));
    backend::run(cfg)
}
