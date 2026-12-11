//! Bandeja no Windows e no macOS via `tray-icon` + `tao`.

use super::icon;
use super::notifier::{self, Notifier};
use super::view::{self, View};
use crate::core::config::{NotifyOption, SharedConfig};
use crate::core::paths;
use crate::core::session;
use std::time::Instant;
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

const QUIT_ID: &str = "farol-sair";

fn build_menu(view: &View, cfg: &SharedConfig) -> Menu {
    let menu = Menu::new();
    let _ = menu.append(&MenuItem::new(&view.title, true, None));
    for g in &view.groups {
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&MenuItem::new(g.header(), true, None));
        for (state, line) in &g.items {
            let d = view::dot(match state {
                session::State::Waiting => session::Light::Red,
                session::State::Working => session::Light::Yellow,
                _ => session::Light::Green,
            });
            let _ = menu.append(&MenuItem::new(format!("      {d} {line}"), true, None));
        }
    }
    let _ = menu.append(&PredefinedMenuItem::separator());
    for opt in NotifyOption::ALL {
        let _ = menu.append(&CheckMenuItem::with_id(opt.id(), opt.label(), true, opt.get(cfg), None));
    }
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&MenuItem::with_id(QUIT_ID, "Sair", true, None));
    menu
}

fn build_icon(view: &View) -> Option<Icon> {
    let size = 32;
    Icon::from_rgba(icon::rgba(size, view.light), size, size).ok()
}

fn apply(tray: &TrayIcon, view: &View, cfg: &SharedConfig) {
    let _ = tray.set_icon(build_icon(view));
    let _ = tray.set_tooltip(Some(format!("{}\n{}", view.title, view.summary)));
    tray.set_menu(Some(Box::new(build_menu(view, cfg))));
}

pub fn run(cfg: SharedConfig) -> Result<(), String> {
    #[cfg(windows)]
    unsafe {
        // iniciado pelo autostart, não deixa uma janela de console aberta
        windows_sys::Win32::System::Console::FreeConsole();
    }

    #[allow(unused_mut)]
    let mut builder = EventLoopBuilder::new();
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }
    let event_loop = builder.build();

    let dir = paths::sessions_dir();
    let poll = cfg.lock().unwrap().poll();
    let mut notifier = Notifier::new(cfg.clone());
    let mut tray: Option<TrayIcon> = None;
    let mut current: Option<View> = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + poll);

        if let Event::NewEvents(StartCause::Init) = event {
            // no macOS o ícone precisa ser criado depois que o loop começou
            let sessions = session::load_all(&dir);
            notifier.check(&sessions);
            let view = View::from_sessions(&sessions);
            tray = TrayIconBuilder::new()
                .with_tooltip(&view.title)
                .with_menu(Box::new(build_menu(&view, &cfg)))
                .with_icon(build_icon(&view).expect("ícone"))
                .build()
                .ok();
            current = Some(view);
        }

        if let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == QUIT_ID {
                tray.take();
                *control_flow = ControlFlow::Exit;
                return;
            }
            if let Some(opt) = NotifyOption::ALL.into_iter().find(|o| ev.id == o.id()) {
                opt.toggle(&cfg);
                if let (Some(t), Some(v)) = (&tray, &current) {
                    apply(t, v, &cfg);
                }
            }
        }

        if let Event::NewEvents(StartCause::ResumeTimeReached { .. }) = event {
            let sessions = session::load_all(&dir);
            notifier.check(&sessions);
            let view = View::from_sessions(&sessions);
            if current.as_ref() != Some(&view) {
                if let Some(t) = &tray {
                    apply(t, &view, &cfg);
                }
                current = Some(view);
            }
        }
    });
}
