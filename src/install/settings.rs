//! Merge seguro dos hooks do farol no `settings.json` do Claude Code.
//!
//! Princípios (o oposto do que o code-light-ai faz):
//! - JSON inválido => aborta sem tocar no arquivo;
//! - só ACRESCENTA entradas próprias, nunca substitui as listas existentes;
//! - reconhece as próprias entradas e só remove essas (idempotente);
//! - backup antes de gravar, gravação atômica, preserva permissões;
//! - se o arquivo mudou entre a leitura e a gravação, aborta.

use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// (evento, matcher). `None` = sem matcher (casa com tudo).
pub const EVENTS: &[(&str, Option<&str>)] = &[
    ("SessionStart", None),
    ("UserPromptSubmit", None),
    ("PreToolUse", Some("AskUserQuestion")),
    ("PostToolUse", None),
    ("PostToolUseFailure", None),
    ("Notification", None),
    ("Stop", None),
    ("SessionEnd", None),
];

/// Monta o comando do hook. Barras normais também no Windows (o Claude roda via bash).
pub fn hook_command(bin: &Path) -> String {
    let p = bin.to_string_lossy().replace('\\', "/");
    format!("\"{p}\" hook")
}

/// Uma entrada é nossa se o comando é `<algo>/farol[.exe] hook`.
pub fn is_ours(cmd: &str) -> bool {
    let Some(prog) = cmd.trim().strip_suffix(" hook") else {
        return false;
    };
    let prog = prog.trim().trim_matches(|c| c == '"' || c == '\'');
    let name = prog.rsplit(['/', '\\']).next().unwrap_or("");
    name == "farol" || name == "farol.exe"
}

#[derive(Debug)]
pub enum Error {
    NotObject(&'static str),
    Io(std::io::Error),
    Json(serde_json::Error),
    Changed,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::NotObject(what) => write!(f, "formato inesperado: {what}; nada foi alterado"),
            Error::Io(e) => write!(f, "erro de arquivo: {e}"),
            Error::Json(e) => write!(f, "settings.json não é um JSON válido ({e}); nada foi alterado"),
            Error::Changed => write!(f, "o settings.json mudou durante a operação; nada foi alterado, tente de novo"),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Remove só as nossas entradas. Retorna se algo mudou.
pub fn unmerge(settings: &mut Value) -> Result<bool, Error> {
    let root = settings.as_object_mut().ok_or(Error::NotObject("raiz não é objeto"))?;
    let Some(hooks) = root.get_mut("hooks") else {
        return Ok(false);
    };
    let hooks = hooks.as_object_mut().ok_or(Error::NotObject("\"hooks\" não é objeto"))?;

    let mut changed = false;
    let mut emptied_events = Vec::new();
    for (event, groups) in hooks.iter_mut() {
        let Some(groups) = groups.as_array_mut() else { continue };
        let before = groups.len();
        groups.retain_mut(|group| {
            let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let n = list.len();
            list.retain(|h| !h.get("command").and_then(Value::as_str).is_some_and(is_ours));
            if list.len() != n {
                changed = true;
                // grupo que ficou vazio por nossa causa sai junto
                return !list.is_empty();
            }
            true
        });
        if groups.len() != before && groups.is_empty() {
            emptied_events.push(event.clone());
        }
    }
    for e in emptied_events {
        hooks.shift_remove(&e);
    }
    if changed && hooks.is_empty() {
        root.shift_remove("hooks");
    }
    Ok(changed)
}

/// Acrescenta as nossas entradas (removendo antes versões antigas delas).
pub fn merge(settings: &mut Value, command: &str) -> Result<(), Error> {
    unmerge(settings)?;
    let root = settings.as_object_mut().ok_or(Error::NotObject("raiz não é objeto"))?;
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or(Error::NotObject("\"hooks\" não é objeto"))?;

    for (event, matcher) in EVENTS {
        let groups = hooks
            .entry(*event)
            .or_insert_with(|| Value::Array(Vec::new()))
            .as_array_mut()
            .ok_or(Error::NotObject("um evento em \"hooks\" não é lista"))?;
        let mut group = json!({
            "hooks": [{ "type": "command", "command": command, "timeout": 5 }]
        });
        if let Some(m) = matcher {
            group
                .as_object_mut()
                .unwrap()
                .shift_insert(0, "matcher".into(), Value::String((*m).into()));
        }
        groups.push(group);
    }
    Ok(())
}

pub fn parse(text: &str) -> Result<Value, Error> {
    if text.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    let v: Value = serde_json::from_str(text).map_err(Error::Json)?;
    if !v.is_object() {
        return Err(Error::NotObject("raiz não é objeto"));
    }
    Ok(v)
}

pub fn render(v: &Value, original: &str) -> String {
    let mut s = serde_json::to_string_pretty(v).expect("serializar JSON");
    if original.is_empty() || original.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// Resultado do planejamento de uma alteração, antes de gravar.
pub struct Plan {
    pub path: PathBuf,
    pub original: Option<String>,
    pub new_text: String,
    pub hooks_before: String,
    pub hooks_after: String,
}

impl Plan {
    pub fn changes(&self) -> bool {
        self.original.as_deref() != Some(self.new_text.as_str())
    }
}

fn hooks_str(v: &Value) -> String {
    match v.get("hooks") {
        Some(h) => serde_json::to_string_pretty(h).unwrap_or_default(),
        None => "(sem hooks)".into(),
    }
}

/// Lê o arquivo e calcula o novo conteúdo, sem gravar nada.
pub fn plan(path: &Path, install_cmd: Option<&str>) -> Result<Plan, Error> {
    let original = match fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let text = original.as_deref().unwrap_or("");
    let mut v = parse(text)?;
    let hooks_before = hooks_str(&v);
    match install_cmd {
        Some(cmd) => merge(&mut v, cmd)?,
        None => {
            unmerge(&mut v)?;
        }
    }
    // conteúdo igual => mantém o texto original (não reformata à toa)
    let new_text = match &original {
        Some(t) if parse(t).is_ok_and(|o| o == v) => t.clone(),
        _ => render(&v, text),
    };
    Ok(Plan {
        path: path.to_path_buf(),
        hooks_after: hooks_str(&v),
        hooks_before,
        original,
        new_text,
    })
}

/// Grava o plano: confere se o arquivo não mudou, faz backup e troca atomicamente.
/// Retorna o caminho do backup, se houve.
pub fn apply(p: &Plan) -> Result<Option<PathBuf>, Error> {
    let current = match fs::read_to_string(&p.path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if current != p.original {
        return Err(Error::Changed);
    }
    let dir = p.path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;

    let backup = if p.original.is_some() {
        let b = dir.join(format!(
            "{}.bak-farol-{}",
            p.path.file_name().unwrap().to_string_lossy(),
            timestamp()
        ));
        fs::copy(&p.path, &b)?;
        Some(b)
    } else {
        None
    };

    let tmp = dir.join(format!(".settings.farol.{}.tmp", std::process::id()));
    fs::write(&tmp, &p.new_text)?;
    if let Ok(meta) = fs::metadata(&p.path) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    if let Err(e) = fs::rename(&tmp, &p.path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(backup)
}

/// AAAAMMDD-HHMMSS em UTC, sem dependências externas.
pub fn timestamp() -> String {
    let secs = crate::core::session::now() as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // algoritmo civil_from_days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: &str = "\"/home/u/.local/bin/farol\" hook";

    const ATUAL: &str = r#"{
  "statusLine": {
    "type": "command",
    "command": "bunx -y ccstatusline@latest",
    "padding": 0
  },
  "enabledPlugins": {
    "x@y": true
  },
  "theme": "dark",
  "autoCompactEnabled": false
}
"#;

    const COM_TERCEIROS: &str = r#"{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "notify-send pronto"
          }
        ]
      }
    ],
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "/opt/guard.sh"
          }
        ]
      }
    ]
  },
  "theme": "dark"
}
"#;

    fn install(text: &str) -> String {
        let mut v = parse(text).unwrap();
        merge(&mut v, CMD).unwrap();
        render(&v, text)
    }

    fn uninstall(text: &str) -> String {
        let mut v = parse(text).unwrap();
        unmerge(&mut v).unwrap();
        render(&v, text)
    }

    #[test]
    fn ours_detection() {
        assert!(is_ours(CMD));
        assert!(is_ours("farol hook"));
        assert!(is_ours("\"C:/Users/x/AppData/Local/farol/farol.exe\" hook"));
        assert!(!is_ours("notify-send pronto"));
        assert!(!is_ours("/opt/outrofarol hook"));
        assert!(!is_ours("farol hook && rm -rf /"));
    }

    #[test]
    fn install_only_adds_hooks_keeps_order() {
        let out = install(ATUAL);
        let v: Value = serde_json::from_str(&out).unwrap();
        let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        assert_eq!(
            keys,
            ["statusLine", "enabledPlugins", "theme", "autoCompactEnabled", "hooks"]
        );
        let orig: Value = serde_json::from_str(ATUAL).unwrap();
        for k in ["statusLine", "enabledPlugins", "theme", "autoCompactEnabled"] {
            assert_eq!(v[k], orig[k]);
        }
        assert_eq!(v["hooks"].as_object().unwrap().len(), EVENTS.len());
        assert_eq!(v["hooks"]["PreToolUse"][0]["matcher"], "AskUserQuestion");
    }

    #[test]
    fn third_party_hooks_preserved() {
        let out = install(COM_TERCEIROS);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "notify-send pronto");
        assert_eq!(v["hooks"]["Stop"][1]["hooks"][0]["command"], CMD);
        assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "/opt/guard.sh");
        assert_eq!(v["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn idempotent() {
        let once = install(COM_TERCEIROS);
        let twice = install(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn uninstall_restores_exactly() {
        assert_eq!(uninstall(&install(ATUAL)), ATUAL);
        assert_eq!(uninstall(&install(COM_TERCEIROS)), COM_TERCEIROS);
        assert_eq!(uninstall(&install(&install(ATUAL))), ATUAL);
    }

    #[test]
    fn invalid_json_aborts() {
        assert!(matches!(parse("{ \"theme\": "), Err(Error::Json(_))));
        assert!(matches!(parse("[1,2]"), Err(Error::NotObject(_))));
        let mut v: Value = serde_json::from_str(r#"{"hooks": []}"#).unwrap();
        assert!(merge(&mut v, CMD).is_err());
    }

    #[test]
    fn plan_apply_on_disk() {
        let dir = std::env::temp_dir().join(format!("farol-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("settings.json");

        // inválido: erro e arquivo intocado
        fs::write(&f, "{ quebrado").unwrap();
        assert!(plan(&f, Some(CMD)).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "{ quebrado");

        fs::write(&f, ATUAL).unwrap();
        let p = plan(&f, Some(CMD)).unwrap();
        assert!(p.changes());
        let bak = apply(&p).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&bak).unwrap(), ATUAL);

        // reinstalar não muda nada
        assert!(!plan(&f, Some(CMD)).unwrap().changes());

        // arquivo alterado entre plan e apply => aborta
        let p = plan(&f, None).unwrap();
        fs::write(&f, ATUAL).unwrap();
        assert!(matches!(apply(&p), Err(Error::Changed)));

        // desinstalar sem nada nosso não reformata
        assert!(!plan(&f, None).unwrap().changes());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ts_format() {
        let t = timestamp();
        assert_eq!(t.len(), 15);
        assert_eq!(&t[8..9], "-");
    }
}
