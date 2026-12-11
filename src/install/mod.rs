//! `farol install` e `farol uninstall`.

mod autostart;
mod prompt;
mod settings;

use crate::core::paths;
use prompt::{confirm, show_plan};
use std::path::{Path, PathBuf};

/// Copia o binário atual para o local fixo de instalação.
fn install_binary() -> Result<PathBuf, String> {
    let src = std::env::current_exe().map_err(|e| e.to_string())?;
    let dst = paths::installed_bin();
    if same_file(&src, &dst) {
        return Ok(dst);
    }
    let dir = dst.parent().unwrap();
    std::fs::create_dir_all(dir).map_err(|e| format!("criar {}: {e}", dir.display()))?;
    // copia para temporário e renomeia: funciona mesmo com o tray antigo rodando
    let tmp = dir.join(".farol.new");
    std::fs::copy(&src, &tmp).map_err(|e| format!("copiar binário: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::rename(&tmp, &dst).map_err(|e| format!("instalar em {}: {e}", dst.display()))?;
    Ok(dst)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

pub fn install(yes: bool) -> Result<(), String> {
    let bin = paths::installed_bin();
    let cmd = settings::hook_command(&bin);
    let plan = settings::plan(&paths::settings_file(), Some(&cmd)).map_err(|e| e.to_string())?;

    if plan.changes() {
        show_plan(&plan);
        if !confirm("Aplicar essas mudanças no settings.json?", yes) {
            return Err("cancelado; nada foi alterado".into());
        }
    }

    let bin = install_binary()?;
    println!("✔ binário em {}", bin.display());

    if plan.changes() {
        match settings::apply(&plan).map_err(|e| e.to_string())? {
            Some(b) => println!("✔ hooks adicionados (backup: {})", b.display()),
            None => println!("✔ hooks adicionados ({} criado)", plan.path.display()),
        }
    } else {
        println!("✔ hooks já estavam instalados, settings.json não foi alterado");
    }

    match autostart::enable(&bin) {
        Ok(f) => println!("✔ autostart: {}", f.display()),
        Err(e) => println!("⚠ não consegui configurar o autostart: {e}"),
    }

    // inicia a bandeja agora (se já estiver rodando, a nova instância sai sozinha)
    let started = std::process::Command::new(&bin)
        .arg("tray")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok();
    if started {
        println!("✔ bandeja iniciada");
    }
    if !bin_dir_in_path(&bin) {
        println!(
            "ℹ {} não está no PATH; para usar `farol status` direto, adicione-o.",
            bin.parent().unwrap().display()
        );
    }
    println!("\nSessões do Claude Code já abertas precisam ser reiniciadas para carregar os hooks.");
    Ok(())
}

fn bin_dir_in_path(bin: &Path) -> bool {
    let Some(dir) = bin.parent() else { return false };
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d == dir))
        .unwrap_or(false)
}

pub fn uninstall(yes: bool) -> Result<(), String> {
    let plan = settings::plan(&paths::settings_file(), None).map_err(|e| e.to_string())?;
    if plan.changes() {
        show_plan(&plan);
        if !confirm("Remover os hooks do farol do settings.json?", yes) {
            return Err("cancelado; nada foi alterado".into());
        }
        let backup = settings::apply(&plan).map_err(|e| e.to_string())?;
        println!(
            "✔ hooks do farol removidos{}",
            backup
                .map(|b| format!(" (backup: {})", b.display()))
                .unwrap_or_default()
        );
    } else {
        println!("✔ nenhum hook do farol no settings.json");
    }

    if let Some(f) = autostart::disable() {
        println!("✔ autostart removido: {}", f.display());
    }
    let state = paths::state_dir();
    if std::fs::remove_dir_all(&state).is_ok() {
        println!("✔ estados removidos: {}", state.display());
    }
    let bin = paths::installed_bin();
    if bin.exists() {
        match std::fs::remove_file(&bin) {
            Ok(()) => println!("✔ binário removido: {}", bin.display()),
            Err(e) => println!("⚠ remova manualmente {} ({e})", bin.display()),
        }
    }
    println!("\nSe a bandeja ainda estiver aberta, use \"Sair\" no menu dela.");
    Ok(())
}
