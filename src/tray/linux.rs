//! Bandeja no Linux via StatusNotifierItem (D-Bus), com `ksni`.
//! Funciona em KDE, XFCE, Cinnamon e GNOME (com a extensão AppIndicator).

use super::icon;
use super::notifier::{self, Notifier};
use super::view::{self, View};
use crate::core::config::{NotifyOption, SharedConfig};
use crate::core::paths;
use crate::core::session;
use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{Category, Icon, MenuItem, Status, ToolTip};

struct FarolTray {
    view: View,
    cfg: SharedConfig,
}

/// No menu, "_" vira atalho de teclado; "__" mostra um "_" literal.
fn menu_label(s: &str) -> String {
    s.replace('_', "__")
}

impl ksni::Tray for FarolTray {
    fn id(&self) -> String {
        "farol".into()
    }

    fn title(&self) -> String {
        self.view.title.clone()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        [22u32, 44]
            .into_iter()
            .map(|s| Icon {
                width: s as i32,
                height: s as i32,
                data: icon::argb(s, self.view.light),
            })
            .collect()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.view.title.clone(),
            description: self.view.summary.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let lines = self.view.text_lines();
        let body = if lines.is_empty() {
            "Nenhuma sessão ativa".to_string()
        } else {
            lines.join("\n")
        };
        notifier::notify(&self.view.title, &body);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        // itens informativos ficam "enabled" (sem ação) para não aparecerem apagados
        let info = |label: String| -> MenuItem<Self> {
            StandardItem {
                label: menu_label(&label),
                ..Default::default()
            }
            .into()
        };
        let mut items = vec![info(self.view.title.clone())];
        for g in &self.view.groups {
            items.push(MenuItem::Separator);
            items.push(info(g.header()));
            for (state, line) in &g.items {
                let d = view::dot(match state {
                    session::State::Waiting => session::Light::Red,
                    session::State::Working => session::Light::Yellow,
                    _ => session::Light::Green,
                });
                items.push(info(format!("        {d} {line}")));
            }
        }
        items.push(MenuItem::Separator);
        for opt in NotifyOption::ALL {
            items.push(
                CheckmarkItem {
                    label: opt.label().into(),
                    checked: opt.get(&self.cfg),
                    activate: Box::new(move |t: &mut Self| opt.toggle(&t.cfg)),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Sair".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        );
        items
    }

    /// Se o watcher sumir (ex.: gnome-shell reiniciou), continua e espera ele voltar.
    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
        true
    }
}

pub fn run(cfg: SharedConfig) -> Result<(), String> {
    let dir = paths::sessions_dir();
    let poll = cfg.lock().unwrap().poll();
    let mut notifier = Notifier::new(cfg.clone());
    let sessions = session::load_all(&dir);
    notifier.check(&sessions);
    let mut current = View::from_sessions(&sessions);

    let handle = FarolTray {
        view: current.clone(),
        cfg,
    }
    .spawn()
    .map_err(|e| format!("não consegui registrar o ícone na bandeja: {e}"))?;

    loop {
        std::thread::sleep(poll);
        if handle.is_closed() {
            return Err("o serviço da bandeja foi encerrado".into());
        }
        let sessions = session::load_all(&dir);
        notifier.check(&sessions);
        let view = View::from_sessions(&sessions);
        if view != current {
            current = view.clone();
            handle.update(move |t| t.view = view);
        }
    }
}
