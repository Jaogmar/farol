//! O que a bandeja (e o `farol status`) mostra: cor, título, resumo e projetos.

use crate::core::session::{self, Light, Session, State};
use std::collections::HashMap;

pub fn dot(l: Light) -> &'static str {
    match l {
        Light::Red => "🔴",
        Light::Yellow => "🟡",
        Light::Green => "🟢",
        Light::Off => "⚪",
    }
}

fn rank(l: Light) -> u8 {
    match l {
        Light::Red => 3,
        Light::Yellow => 2,
        Light::Green => 1,
        Light::Off => 0,
    }
}

/// Um projeto (raiz do git ou pasta) com as sessões abertas nele.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: String,
    pub branch: Option<String>,
    pub light: Light,
    /// Uma linha por sessão: "estado · idade"
    pub items: Vec<(State, String)>,
}

impl Group {
    pub fn header(&self) -> String {
        match &self.branch {
            Some(b) => format!("{} {}  ·  {b}", dot(self.light), self.name),
            None => format!("{} {}", dot(self.light), self.name),
        }
    }
}

/// O que a bandeja mostra num dado momento.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub light: Light,
    pub title: String,
    /// Contagem por estado, ex.: "1 precisa de você · 2 trabalhando".
    pub summary: String,
    pub groups: Vec<Group>,
}

/// Nome de exibição por projeto. Se dois projetos têm o mesmo nome em pastas
/// diferentes, acrescenta a pasta pai ("milium/api" e "pessoal/api").
fn display_names(sessions: &[Session]) -> HashMap<String, String> {
    let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
    for s in sessions {
        let keys = by_name.entry(s.project.as_str()).or_default();
        if !keys.contains(&s.project_key()) {
            keys.push(s.project_key());
        }
    }
    let mut out = HashMap::new();
    for (name, keys) in by_name {
        for key in &keys {
            let label = if keys.len() > 1 {
                let parent = std::path::Path::new(key)
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
                if parent.is_empty() {
                    name.to_string()
                } else {
                    format!("{parent}/{name}")
                }
            } else {
                name.to_string()
            };
            out.insert(key.to_string(), label);
        }
    }
    out
}

impl View {
    pub fn from_sessions(sessions: &[Session]) -> Self {
        let names = display_names(sessions);
        let mut by_key: HashMap<&str, Vec<&Session>> = HashMap::new();
        for s in sessions {
            by_key.entry(s.project_key()).or_default().push(s);
        }

        let mut groups: Vec<Group> = by_key
            .into_iter()
            .map(|(key, mut ss)| {
                // mais urgente primeiro, depois a mais recente
                ss.sort_by(|a, b| b.state.cmp(&a.state).then(b.ts.cmp(&a.ts)));
                let latest = ss.iter().max_by_key(|s| s.ts).unwrap();
                let owned: Vec<Session> = ss.iter().map(|s| (*s).clone()).collect();
                Group {
                    name: names.get(key).cloned().unwrap_or_else(|| key.to_string()),
                    branch: latest.branch.clone(),
                    light: session::light(&owned),
                    items: ss
                        .iter()
                        .map(|s| (s.state, format!("{}  ·  {}", s.state_text(), session::age(s.ts))))
                        .collect(),
                }
            })
            .collect();
        groups.sort_by(|a, b| rank(b.light).cmp(&rank(a.light)).then(a.name.cmp(&b.name)));

        let light = session::light(sessions);
        let red = groups.iter().filter(|g| g.light == Light::Red).count();
        let title = match light {
            Light::Off => "Farol: nenhuma sessão do Claude".to_string(),
            Light::Red if red == 1 => "Farol: 1 projeto precisa de você".to_string(),
            Light::Red => format!("Farol: {red} projetos precisam de você"),
            Light::Yellow => "Farol: Claude trabalhando".to_string(),
            Light::Green => "Farol: Claude aguardando você".to_string(),
        };

        let count = |st: &[State]| sessions.iter().filter(|s| st.contains(&s.state)).count();
        let summary = [
            (count(&[State::Waiting]), "precisa de você", "precisam de você"),
            (count(&[State::Working]), "trabalhando", "trabalhando"),
            (count(&[State::Done]), "terminou", "terminaram"),
            (count(&[State::Idle]), "pronta", "prontas"),
        ]
        .iter()
        .filter(|(n, _, _)| *n > 0)
        .map(|(n, one, many)| format!("{n} {}", if *n == 1 { one } else { many }))
        .collect::<Vec<_>>()
        .join("  ·  ");

        View {
            light,
            title,
            summary,
            groups,
        }
    }

    /// Versão em texto (tooltip, notificação do clique, `farol status`).
    pub fn text_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for g in &self.groups {
            out.push(g.header());
            for (_, line) in &g.items {
                out.push(format!("      {line}"));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, root: &str, state: State, ts_ago: u64) -> Session {
        let name = std::path::Path::new(root).file_name().unwrap().to_str().unwrap();
        Session {
            id: id.into(),
            state,
            event: if state == State::Waiting { "Notification".into() } else { "x".into() },
            project: name.into(),
            cwd: format!("{root}/src"),
            ts: session::now() - ts_ago,
            pid: None,
            root: root.into(),
            branch: Some("main".into()),
        }
    }

    #[test]
    fn groups_by_project_sorted_by_urgency() {
        let v = View::from_sessions(&[
            s("1", "/w/erp", State::Done, 720),
            s("2", "/w/farol", State::Working, 60),
            s("3", "/w/pdv", State::Working, 120),
            s("4", "/w/pdv", State::Waiting, 0),
        ]);
        assert_eq!(v.light, Light::Red);
        assert_eq!(v.title, "Farol: 1 projeto precisa de você");
        let names: Vec<_> = v.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["pdv", "farol", "erp"]);
        assert_eq!(v.groups[0].items.len(), 2);
        assert_eq!(v.groups[0].items[0].0, State::Waiting);
        assert!(v.groups[0].items[0].1.contains("permissão"));
        assert_eq!(v.groups[0].header(), "🔴 pdv  ·  main");
        assert_eq!(v.summary, "1 precisa de você  ·  2 trabalhando  ·  1 terminou");
    }

    #[test]
    fn same_name_different_folders() {
        let v = View::from_sessions(&[
            s("1", "/home/j/milium/api", State::Done, 0),
            s("2", "/home/j/pessoal/api", State::Done, 0),
        ]);
        let mut names: Vec<_> = v.groups.iter().map(|g| g.name.clone()).collect();
        names.sort();
        assert_eq!(names, ["milium/api", "pessoal/api"]);
    }

    #[test]
    fn empty() {
        let v = View::from_sessions(&[]);
        assert_eq!(v.light, Light::Off);
        assert!(v.groups.is_empty() && v.summary.is_empty());
    }
}
