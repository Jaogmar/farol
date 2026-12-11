//! Configuração do farol (`config.json`) e as opções de notificação do menu.

use crate::core::paths;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Notifica quando uma sessão passa a precisar de você.
    pub notify_waiting: bool,
    /// Notifica quando uma sessão termina a resposta.
    pub notify_done: bool,
    /// Intervalo de leitura dos estados, em milissegundos.
    pub poll_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            notify_waiting: true,
            notify_done: false,
            poll_ms: 700,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        std::fs::read(paths::config_file())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Salva em `~/.config/farol/config.json` (as opções do menu).
    pub fn save(&self) {
        let f = paths::config_file();
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let tmp = f.with_extension("json.tmp");
            if std::fs::write(&tmp, text + "\n").is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        }
    }

    pub fn poll(&self) -> Duration {
        Duration::from_millis(self.poll_ms.clamp(200, 10_000))
    }
}

/// Config compartilhada entre o menu (que altera) e o notificador (que lê).
pub type SharedConfig = Arc<Mutex<Config>>;

/// Opções de notificação que aparecem como caixas de seleção no menu.
#[derive(Clone, Copy, Debug)]
pub enum NotifyOption {
    Waiting,
    Done,
}

impl NotifyOption {
    pub const ALL: [NotifyOption; 2] = [NotifyOption::Waiting, NotifyOption::Done];

    pub fn label(self) -> &'static str {
        match self {
            NotifyOption::Waiting => "Notificar quando precisar de você",
            NotifyOption::Done => "Notificar quando terminar",
        }
    }

    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn id(self) -> &'static str {
        match self {
            NotifyOption::Waiting => "farol-notify-waiting",
            NotifyOption::Done => "farol-notify-done",
        }
    }

    pub fn get(self, cfg: &SharedConfig) -> bool {
        let c = cfg.lock().unwrap();
        match self {
            NotifyOption::Waiting => c.notify_waiting,
            NotifyOption::Done => c.notify_done,
        }
    }

    /// Inverte a opção e salva no config.json.
    pub fn toggle(self, cfg: &SharedConfig) {
        let mut c = cfg.lock().unwrap();
        match self {
            NotifyOption::Waiting => c.notify_waiting = !c.notify_waiting,
            NotifyOption::Done => c.notify_done = !c.notify_done,
        }
        c.save();
    }
}
