//! farol: semáforo na bandeja do sistema para sessões do Claude Code.

mod core;
mod hook;
mod install;
mod status;
mod tray;

use std::process::ExitCode;

const HELP: &str = "\
farol: semáforo do Claude Code na bandeja do sistema

USO:
    farol install [--yes]     instala o binário, os hooks (merge seguro) e o autostart
    farol uninstall [--yes]   remove só os hooks do farol, o autostart e os estados
    farol tray                mostra o ícone na bandeja
    farol status              lista as sessões e a cor atual
    farol hook                (uso interno) chamado pelos hooks do Claude Code

CORES:
    vermelho  uma sessão precisa de você (permissão, pergunta)
    amarelo   Claude trabalhando
    verde     Claude terminou e aguarda seu próximo prompt
    cinza     nenhuma sessão aberta
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let yes = args.iter().any(|a| a == "--yes" || a == "-y");
    let result = match args.first().map(String::as_str) {
        Some("hook") => {
            hook::run();
            return ExitCode::SUCCESS;
        }
        Some("tray") => tray::run(),
        Some("install") => install::install(yes),
        Some("uninstall") => install::uninstall(yes),
        Some("status") => {
            status::run();
            Ok(())
        }
        Some("--version" | "-V") => {
            println!("farol {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("help" | "--help" | "-h") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("comando desconhecido: {other}\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("farol: {e}");
            ExitCode::FAILURE
        }
    }
}
