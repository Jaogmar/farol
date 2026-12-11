//! Perguntas e saídas de terminal do `install`/`uninstall`.

use super::settings;
use std::io::Write;

pub fn confirm(question: &str, yes: bool) -> bool {
    if yes {
        return true;
    }
    print!("{question} [s/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(0) => {
            println!("\n(sem terminal interativo para confirmar; revise acima e rode de novo com --yes)");
            return false;
        }
        Err(_) => return false,
        Ok(_) => {}
    }
    matches!(line.trim().to_lowercase().as_str(), "s" | "sim" | "y" | "yes")
}

pub fn show_plan(p: &settings::Plan) {
    println!("Arquivo: {}", p.path.display());
    println!("\n--- hooks ANTES ---\n{}", p.hooks_before);
    println!("\n+++ hooks DEPOIS +++\n{}\n", p.hooks_after);
    println!("(as outras chaves do arquivo não são alteradas)");
}
