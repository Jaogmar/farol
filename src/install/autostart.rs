//! Inicia o `farol tray` junto com a sessão do usuário.

use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
fn file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("autostart").join("farol.desktop"))
}

#[cfg(target_os = "macos")]
fn file() -> Option<PathBuf> {
    Some(
        dirs::home_dir()?
            .join("Library")
            .join("LaunchAgents")
            .join("dev.farol.tray.plist"),
    )
}

#[cfg(target_os = "linux")]
fn content(bin: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Farol\nComment=Semáforo do Claude Code na bandeja\nExec=\"{}\" tray\nIcon=dialog-information\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n",
        bin.display()
    )
}

#[cfg(target_os = "macos")]
fn content(bin: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>dev.farol.tray</string>
  <key>ProgramArguments</key><array><string>{}</string><string>tray</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#,
        bin.display()
    )
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn enable(bin: &Path) -> std::io::Result<PathBuf> {
    let f = file().ok_or_else(|| std::io::Error::other("diretório de config não encontrado"))?;
    std::fs::create_dir_all(f.parent().unwrap())?;
    std::fs::write(&f, content(bin))?;
    Ok(f)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn disable() -> Option<PathBuf> {
    let f = file()?;
    std::fs::remove_file(&f).ok().map(|_| f)
}

#[cfg(windows)]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
pub fn enable(bin: &Path) -> std::io::Result<PathBuf> {
    let value = format!("\"{}\" tray", bin.display());
    let ok = std::process::Command::new("reg")
        .args(["add", RUN_KEY, "/v", "Farol", "/t", "REG_SZ", "/d", &value, "/f"])
        .status()?
        .success();
    if ok {
        Ok(PathBuf::from(format!(r"{RUN_KEY}\Farol")))
    } else {
        Err(std::io::Error::other("reg add falhou"))
    }
}

#[cfg(windows)]
pub fn disable() -> Option<PathBuf> {
    let ok = std::process::Command::new("reg")
        .args(["delete", RUN_KEY, "/v", "Farol", "/f"])
        .status()
        .ok()?
        .success();
    ok.then(|| PathBuf::from(format!(r"{RUN_KEY}\Farol")))
}
