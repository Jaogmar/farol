//! Locais de arquivos usados pelo farol, por plataforma.

use std::path::PathBuf;

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// Diretório de configuração do Claude Code (respeita `CLAUDE_CONFIG_DIR`).
pub fn claude_dir() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => home().join(".claude"),
    }
}

pub fn settings_file() -> PathBuf {
    claude_dir().join("settings.json")
}

/// Diretório de estado (sessões). `FAROL_STATE_DIR` sobrescreve, útil em testes.
pub fn state_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("FAROL_STATE_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    dirs::cache_dir().unwrap_or_else(|| home().join(".cache")).join("farol")
}

pub fn sessions_dir() -> PathBuf {
    state_dir().join("sessions")
}

pub fn config_file() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| home().join(".config"))
        .join("farol")
        .join("config.json")
}

/// Onde o `install` coloca o binário (os hooks apontam para cá).
pub fn installed_bin() -> PathBuf {
    if cfg!(windows) {
        dirs::data_local_dir()
            .unwrap_or_else(|| home().join("AppData").join("Local"))
            .join("farol")
            .join("farol.exe")
    } else {
        home().join(".local").join("bin").join("farol")
    }
}
