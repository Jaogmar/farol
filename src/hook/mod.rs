//! `farol hook`: chamado pelos hooks do Claude Code.
//!
//! Regra de ouro: nunca atrapalhar o Claude. Nada no stdout, sempre exit 0,
//! qualquer erro é ignorado. Não grava comandos, prompts nem conteúdo de arquivos.

mod event;
mod git;
mod process;

use crate::core::paths;
use crate::core::session::{self, Session};
use event::state_for;
use git::git_info;
use process::find_claude_pid;
use serde_json::Value;
use std::io::Read;
use std::path::Path;

const MAX_INPUT: u64 = 4 * 1024 * 1024;

pub fn run() {
    let mut input = String::new();
    if std::io::stdin()
        .take(MAX_INPUT)
        .read_to_string(&mut input)
        .is_err()
    {
        return;
    }
    let _ = handle(&input, &paths::sessions_dir(), find_claude_pid());
}

pub fn handle(input: &str, dir: &std::path::Path, pid: Option<u32>) -> Option<()> {
    let v: Value = serde_json::from_str(input).ok()?;
    let id = session::sanitize_id(v.get("session_id")?.as_str()?)?;
    let event = v.get("hook_event_name")?.as_str()?;

    if event == "SessionEnd" {
        session::remove(dir, &id);
        return Some(());
    }
    let state = state_for(&v)?;
    let cwd = v.get("cwd").and_then(Value::as_str).unwrap_or("").to_string();
    let (root, branch) = match git_info(Path::new(&cwd)) {
        Some((r, b)) => (r.to_string_lossy().into_owned(), b),
        None => (cwd.clone(), None),
    };
    let project = Path::new(&root)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?")
        .to_string();

    let s = Session {
        id,
        state,
        event: event.to_string(),
        project,
        cwd,
        ts: session::now(),
        pid,
        root,
        branch,
    };
    session::write(dir, &s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_writes_and_ends() {
        let dir = std::env::temp_dir().join(format!("farol-hook-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let inp = r#"{"session_id":"abc","hook_event_name":"UserPromptSubmit","cwd":"/x/meu-proj","prompt":"segredo"}"#;
        handle(inp, &dir, None).unwrap();
        let raw = std::fs::read_to_string(dir.join("abc.json")).unwrap();
        assert!(raw.contains("\"working\"") && raw.contains("meu-proj"));
        assert!(!raw.contains("segredo"), "não pode gravar o prompt");

        handle(r#"{"session_id":"abc","hook_event_name":"SessionEnd"}"#, &dir, None);
        assert!(!dir.join("abc.json").exists());

        assert!(handle("lixo", &dir, None).is_none());
        assert!(handle(r#"{"session_id":"../x","hook_event_name":"Stop"}"#, &dir, None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn handle_uses_git_root() {
        let base = std::env::temp_dir().join(format!("farol-hook-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("meu-repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("src/a")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/feat/nfe\n").unwrap();

        // grava root/projeto pela raiz do git, não pelo subdiretório
        let dir = base.join("state");
        let inp = format!(
            r#"{{"session_id":"g1","hook_event_name":"Stop","cwd":"{}"}}"#,
            repo.join("src/a").display()
        );
        handle(&inp, &dir, None).unwrap();
        let raw = std::fs::read_to_string(dir.join("g1.json")).unwrap();
        assert!(raw.contains(r#""project":"meu-repo""#), "{raw}");
        assert!(raw.contains(r#""branch":"feat/nfe""#), "{raw}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
