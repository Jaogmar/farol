//! `farol status`: mostra a cor e as sessões no terminal.

use crate::core::{paths, session};
use crate::tray::view::{self, View};

pub fn run() {
    let sessions = session::load_all(&paths::sessions_dir());
    let view = View::from_sessions(&sessions);
    println!("{} {}", view::dot(view.light), view.title);
    if !view.summary.is_empty() {
        println!("   {}", view.summary);
    }
    for l in view.text_lines() {
        println!("   {l}");
    }
}
