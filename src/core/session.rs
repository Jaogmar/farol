//! Estado de cada sessão do Claude Code, gravado um arquivo JSON por sessão.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Sessões sem atualização há mais que isso são descartadas.
pub const STALE_SECS: u64 = 12 * 60 * 60;

/// A ordem importa: quanto maior, mais prioridade na cor agregada.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Idle,
    Done,
    Working,
    Waiting,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::Idle => "pronto",
            State::Done => "terminou, aguardando você",
            State::Working => "trabalhando",
            State::Waiting => "PRECISA DE VOCÊ",
        }
    }
}

/// Cor do farol, agregada entre todas as sessões.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Off,
    Green,
    Yellow,
    Red,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Session {
    #[serde(skip)]
    pub id: String,
    pub state: State,
    pub event: String,
    pub project: String,
    pub cwd: String,
    pub ts: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// Raiz do projeto (raiz do git, ou o próprio cwd). Agrupa as sessões.
    #[serde(default)]
    pub root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

impl Session {
    /// Chave de agrupamento por projeto.
    pub fn project_key(&self) -> &str {
        if self.root.is_empty() {
            &self.cwd
        } else {
            &self.root
        }
    }

    /// Texto do estado, com o motivo quando precisa de você.
    pub fn state_text(&self) -> &'static str {
        match (self.state, self.event.as_str()) {
            (State::Waiting, "Notification") => "precisa de você (permissão)",
            (State::Waiting, "PreToolUse") => "precisa de você (pergunta)",
            (s, _) => s.label(),
        }
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Aceita só `[A-Za-z0-9_-]`, para o id nunca virar um caminho.
pub fn sanitize_id(id: &str) -> Option<String> {
    let ok = !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| id.to_string())
}

pub fn ensure_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // a pasta pai (farol/) também fica privada
        if let Some(parent) = dir.parent() {
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// Gravação atômica: escreve num temporário e renomeia.
pub fn write(dir: &Path, s: &Session) -> std::io::Result<()> {
    ensure_dir(dir)?;
    let target = dir.join(format!("{}.json", s.id));
    let tmp = dir.join(format!(".{}.{}.tmp", s.id, std::process::id()));
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec(s)?)?;
    }
    fs::rename(&tmp, &target).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

pub fn remove(dir: &Path, id: &str) {
    let _ = fs::remove_file(dir.join(format!("{id}.json")));
}

#[cfg(target_os = "linux")]
pub fn pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(not(target_os = "linux"))]
pub fn pid_alive(_pid: u32) -> bool {
    true
}

/// Lê todas as sessões, apagando as mortas (processo encerrado) ou velhas.
pub fn load_all(dir: &Path) -> Vec<Session> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let now = now();
    let mut out = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(id) = name.strip_suffix(".json") else {
            continue;
        };
        if sanitize_id(id).is_none() {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(mut s) = serde_json::from_slice::<Session>(&bytes) else {
            continue;
        };
        let dead = s.pid.is_some_and(|p| !pid_alive(p));
        if dead || now.saturating_sub(s.ts) > STALE_SECS {
            let _ = fs::remove_file(&path);
            continue;
        }
        s.id = id.to_string();
        out.push(s);
    }
    // mais urgentes primeiro, depois por projeto
    out.sort_by(|a, b| b.state.cmp(&a.state).then(a.project.cmp(&b.project)));
    out
}

pub fn light(sessions: &[Session]) -> Light {
    match sessions.iter().map(|s| s.state).max() {
        None => Light::Off,
        Some(State::Waiting) => Light::Red,
        Some(State::Working) => Light::Yellow,
        Some(State::Done | State::Idle) => Light::Green,
    }
}

pub fn age(ts: u64) -> String {
    let secs = now().saturating_sub(ts);
    match secs {
        0..=59 => "agora".into(),
        60..=3599 => format!("há {} min", secs / 60),
        _ => format!("há {}h{:02}", secs / 3600, (secs % 3600) / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sess(id: &str, state: State) -> Session {
        Session {
            id: id.into(),
            state,
            event: "x".into(),
            project: id.into(),
            cwd: "/tmp".into(),
            ts: now(),
            pid: None,
            root: format!("/r/{id}"),
            branch: None,
        }
    }

    #[test]
    fn sanitize_rejects_paths() {
        assert!(sanitize_id("../etc/passwd").is_none());
        assert!(sanitize_id("").is_none());
        assert!(sanitize_id("a/b").is_none());
        assert_eq!(sanitize_id("abc-123_X").as_deref(), Some("abc-123_X"));
    }

    #[test]
    fn light_priority() {
        assert_eq!(light(&[]), Light::Off);
        assert_eq!(light(&[sess("a", State::Done)]), Light::Green);
        assert_eq!(
            light(&[sess("a", State::Done), sess("b", State::Working)]),
            Light::Yellow
        );
        assert_eq!(
            light(&[sess("a", State::Waiting), sess("b", State::Working)]),
            Light::Red
        );
    }

    #[test]
    fn write_load_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("farol-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        write(&dir, &sess("vivo", State::Working)).unwrap();
        let mut velho = sess("velho", State::Done);
        velho.ts = 1;
        write(&dir, &velho).unwrap();
        let mut morto = sess("morto", State::Done);
        morto.pid = Some(u32::MAX - 1);
        write(&dir, &morto).unwrap();

        let all = load_all(&dir);
        let ids: Vec<_> = all.iter().map(|s| s.id.as_str()).collect();
        #[cfg(target_os = "linux")]
        assert_eq!(ids, vec!["vivo"]);
        assert!(!dir.join("velho.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
