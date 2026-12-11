//! Notificações do sistema nas transições de estado das sessões.

use crate::core::config::SharedConfig;
#[cfg(target_os = "linux")]
use crate::core::paths;
use crate::core::session::{Session, State};
use std::collections::HashMap;

/// Dispara notificações nas transições de estado.
pub struct Notifier {
    cfg: SharedConfig,
    prev: Option<HashMap<String, State>>,
}

impl Notifier {
    pub fn new(cfg: SharedConfig) -> Self {
        Notifier { cfg, prev: None }
    }

    pub fn check(&mut self, sessions: &[Session]) {
        let now: HashMap<String, State> =
            sessions.iter().map(|s| (s.id.clone(), s.state)).collect();
        if let Some(prev) = &self.prev {
            let cfg = self.cfg.lock().unwrap().clone();
            for s in sessions {
                if prev.get(&s.id) == Some(&s.state) {
                    continue;
                }
                let where_ = match &s.branch {
                    Some(b) => format!("{} ({b})", s.project),
                    None => s.project.clone(),
                };
                match s.state {
                    State::Waiting if cfg.notify_waiting => {
                        notify(&format!("Claude {}", s.state_text()), &where_)
                    }
                    State::Done if cfg.notify_done => notify("Claude terminou", &where_),
                    _ => {}
                }
            }
        }
        self.prev = Some(now);
    }
}

pub fn notify(summary: &str, body: &str) {
    let (summary, body) = (summary.to_string(), body.to_string());
    // em thread para não travar a bandeja se o serviço de notificação demorar
    std::thread::spawn(move || {
        let mut n = notify_rust::Notification::new();
        n.appname("Farol").summary(&summary).body(&body);
        #[cfg(target_os = "linux")]
        if let Some(icon) = claude_icon() {
            n.icon(&icon);
        }
        let _ = n.show();
    });
}

/// Logo do Claude (do material-icon-theme, licença MIT), embutido no binário.
#[cfg(target_os = "linux")]
const CLAUDE_SVG: &[u8] = include_bytes!("../../assets/claude.svg");

/// Grava o ícone no diretório de estado na primeira vez e devolve o caminho.
/// O servidor de notificações aceita um caminho absoluto como ícone.
#[cfg(target_os = "linux")]
fn claude_icon() -> Option<String> {
    let dir = paths::state_dir();
    let path = dir.join("claude.svg");
    if std::fs::read(&path).ok().as_deref() != Some(CLAUDE_SVG) {
        crate::core::session::ensure_dir(&dir).ok()?;
        std::fs::write(&path, CLAUDE_SVG).ok()?;
    }
    path.to_str().map(String::from)
}
