//! Raiz do projeto e branch, lidas direto dos arquivos do git (sem rodar `git`).

use std::path::{Path, PathBuf};

/// Acha a raiz do git subindo a partir de `cwd` e lê a branch do HEAD.
/// Só lê arquivos (não roda `git`), para manter o hook em ~1 ms.
pub fn git_info(cwd: &Path) -> Option<(PathBuf, Option<String>)> {
    let mut dir = cwd;
    for _ in 0..40 {
        let dot = dir.join(".git");
        if dot.is_dir() {
            return Some((dir.to_path_buf(), read_head(&dot)));
        }
        if dot.is_file() {
            // worktree/submódulo: ".git" é um arquivo "gitdir: <caminho>"
            let text = std::fs::read_to_string(&dot).ok()?;
            let gitdir = text.trim().strip_prefix("gitdir:")?.trim();
            let gitdir = if Path::new(gitdir).is_absolute() {
                PathBuf::from(gitdir)
            } else {
                dir.join(gitdir)
            };
            return Some((dir.to_path_buf(), read_head(&gitdir)));
        }
        dir = dir.parent()?;
    }
    None
}

fn read_head(gitdir: &Path) -> Option<String> {
    let head = std::fs::read_to_string(gitdir.join("HEAD")).ok()?;
    let head = head.trim();
    let name = match head.strip_prefix("ref:") {
        Some(r) => {
            let r = r.trim();
            r.strip_prefix("refs/heads/").unwrap_or(r).to_string()
        }
        // HEAD destacado: mostra o hash curto
        None => head.get(..7)?.to_string(),
    };
    (!name.is_empty()).then(|| name.chars().take(60).collect())
}

/// Sobe a árvore de processos até achar o `claude` (para saber se a sessão morreu).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_branch_and_root() {
        let base = std::env::temp_dir().join(format!("farol-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("meu-repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("src/a")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/feat/nfe\n").unwrap();
        let (root, br) = git_info(&repo.join("src/a")).unwrap();
        assert_eq!(root, repo);
        assert_eq!(br.as_deref(), Some("feat/nfe"));

        // worktree: .git é arquivo apontando para outro gitdir
        let wt = base.join("wt");
        let gd = base.join("gitdir-wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::create_dir_all(&gd).unwrap();
        std::fs::write(gd.join("HEAD"), "0123456789abcdef\n").unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", gd.display())).unwrap();
        let (root, br) = git_info(&wt).unwrap();
        assert_eq!(root, wt);
        assert_eq!(br.as_deref(), Some("0123456"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
