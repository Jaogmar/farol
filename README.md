<p align="center">
  <img src="assets/farol.svg" alt="As quatro luzes do farol: vermelho, amarelo, verde e cinza" width="232">
</p>

<h1 align="center">farol</h1>

<p align="center">
  <b>Um semáforo na bandeja do sistema para as suas sessões do Claude Code.</b><br>
  Mostra quem está trabalhando e quem precisa de você.
</p>

<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2021-b7410e?logo=rust&logoColor=white">
  <img alt="Linux | Windows | macOS" src="https://img.shields.io/badge/Linux%20%7C%20Windows%20%7C%20macOS-bandeja-43a047">
  <img alt="Sem rede" src="https://img.shields.io/badge/rede-nenhuma%20chamada-9e9e9e">
  <img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-fdc02f">
</p>

<p align="center">
  <a href="assets/demo.mp4"><img src="assets/demo.gif" alt="Demonstração do farol: quatro sessões do Claude Code, a luz vermelha na bandeja, o menu por projeto e a instalação" width="860"></a>
  <br><sub>Clique para ver o vídeo com som.</sub>
</p>

## Por quê?

Com várias sessões do Claude Code abertas em terminais diferentes, uma delas para e pede permissão para rodar um comando. Ela fica ali, esperando em silêncio atrás de outra janela, até você lembrar de olhar. Com o farol, basta olhar a cor na bandeja.

## O que cada cor significa

| Luz | Significado |
|:---:|---|
| 🔴 | uma sessão **precisa de você**: pedido de permissão ou pergunta (`AskUserQuestion`) |
| 🟡 | Claude trabalhando |
| 🟢 | Claude terminou e aguarda seu próximo prompt |
| ⚪ | nenhuma sessão aberta |

Com várias sessões abertas, vale a cor mais urgente.

## Instalação rápida

```sh
cargo build --release
./target/release/farol install
```

O `install`:

1. mostra o bloco `hooks` **antes e depois** e pede confirmação (`--yes` pula a pergunta);
2. copia o binário para `~/.local/bin/farol` (no Windows, `%LOCALAPPDATA%\farol\farol.exe`);
3. faz backup do `settings.json` (`settings.json.bak-farol-AAAAMMDD-HHMMSS`, em UTC) e **acrescenta** os hooks;
4. configura o autostart da bandeja e a inicia.

> [!NOTE]
> As sessões do Claude Code que já estavam abertas precisam ser reiniciadas para carregar os hooks.

### Requisitos

- **Linux**: um painel com suporte a StatusNotifierItem. KDE, XFCE e Cinnamon já vêm com ele. No **GNOME**, instale a extensão [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/). Não depende de GTK nem de bibliotecas de sistema além da libc.
- **Windows / macOS**: usam `tray-icon`. O build do macOS precisa ser feito num Mac.

## O menu

As sessões ficam agrupadas por projeto (a raiz do git ou a pasta), com a branch ao lado do nome. Os projetos mais urgentes aparecem primeiro:

```
Farol: 1 projeto precisa de você
────────────────────────────────
🔴 pdv-avalonia  ·  main
        🔴 precisa de você (permissão)  ·  agora
        🟡 trabalhando  ·  há 2 min
────────────────────────────────
🟡 farol  ·  master
        🟡 trabalhando  ·  há 1 min
────────────────────────────────
☑ Notificar quando precisar de você
☐ Notificar quando terminar
────────────────────────────────
Sair
```

- Quando dois projetos têm o mesmo nome em pastas diferentes, o nome ganha a pasta pai (`milium/api` e `pessoal/api`).
- O tooltip traz o resumo, por exemplo `1 precisa de você · 1 trabalhando`.
- As opções de notificação são marcadas direto no menu e ficam salvas no `config.json`.

## Seu `settings.json` está seguro

O farol mexe num arquivo que é seu, então segue estas regras:

- **JSON inválido → aborta** sem tocar no arquivo.
- **Só acrescenta** um grupo próprio em cada evento. Hooks de outras ferramentas ficam intactos.
- **Reconhece as próprias entradas** pelo comando `…/farol hook`. Reinstalar não duplica nada, e desinstalar devolve o arquivo ao que era.
- **Preserva** a ordem das chaves e o resto do arquivo.
- **Backup antes de gravar.** A gravação é atômica e mantém as permissões do arquivo.
- **Detecta corrida**: se o arquivo mudar entre a leitura e a gravação (o Claude salvou algo nesse meio-tempo, por exemplo), aborta.
- Respeita `CLAUDE_CONFIG_DIR`.

## Privacidade

O hook grava em `~/.cache/farol/sessions/<sessão>.json` (pasta `0700`) só estes campos: estado, evento, nome e caminho do projeto, branch do git, horário e PID do processo `claude`. A branch é lida do arquivo `.git/HEAD`, sem rodar o `git`.

**Comandos, prompts e conteúdo de arquivos não são gravados. O farol não faz nenhuma chamada de rede.**

<details>
<summary><b>Como funciona por dentro</b></summary>

<br>

```mermaid
flowchart LR
    CC["Claude Code<br/>(cada sessão)"] -- "hooks<br/>SessionStart, Stop, …" --> H["farol hook"]
    H -- "grava estado" --> S[("~/.cache/farol/<br/>sessions/*.json")]
    T["farol tray"] -- "lê a cada poll_ms" --> S
    T --> I["ícone colorido"]
    T --> M["menu por projeto"]
    T --> N["notificação"]
```

Cada evento do Claude Code vira um estado:

| Hook | Estado |
|---|---|
| `SessionStart` | 🟢 pronto |
| `UserPromptSubmit` | 🟡 trabalhando |
| `PreToolUse` (só `AskUserQuestion`) | 🔴 precisa de você |
| `Notification` (`permission_prompt`, `elicitation_dialog`) | 🔴 precisa de você |
| `PostToolUse`, `PostToolUseFailure` | 🟡 trabalhando (sai do vermelho depois que você aprova) |
| `Stop` | 🟢 terminou |
| `SessionEnd` | sessão removida |

No Linux, se o processo `claude` morre sem `SessionEnd` (o terminal foi fechado, por exemplo), a sessão some sozinha. Em qualquer sistema, sessões sem atividade há 12 h são descartadas.

</details>

## Configuração

Opcional, em `~/.config/farol/config.json`. As duas opções `notify_*` também podem ser alteradas pelo menu:

```json
{ "notify_waiting": true, "notify_done": false, "poll_ms": 700 }
```

## Comandos

| Comando | O que faz |
|---|---|
| `farol install [--yes]` | instala o binário, os hooks e o autostart |
| `farol uninstall [--yes]` | remove tudo o que o `install` colocou |
| `farol tray` | abre a bandeja (o autostart já faz isso) |
| `farol status` | mostra a cor e as sessões no terminal |
| `farol hook` | chamado pelos hooks do Claude Code; você não precisa rodar |

## Remover

```sh
farol uninstall
```

Remove **só** as entradas do farol no `settings.json`, também com backup e confirmação. Remove ainda o autostart, os estados e o binário.

## Estrutura do código

Uma pasta por funcionalidade, mais `core/` com o que é compartilhado:

```
src/
  main.rs      roteamento dos comandos
  core/        session (estado das sessões), config, paths
  hook/        farol hook: evento → estado, leitura do git, PID do claude
  tray/        farol tray: view (o que é mostrado), notificações, ícone, backends linux/desktop
  install/     farol install/uninstall: merge do settings.json, autostart, confirmação
  status.rs    farol status
```

`core/` não depende das outras pastas.

## Limitações

- Se você interromper o Claude com Esc no meio da resposta, o `Stop` não dispara, e a sessão fica amarela até o próximo prompt.

## Créditos

- Inspirado no [code-light-ai](https://github.com/cuihp/code-light-ai), escrito do zero em Rust.
- Vídeo de demonstração feito com [/brag](https://github.com/latent-spaces/brag) e [HyperFrames](https://hyperframes.heygen.com/). Música: "Happy Beats / Business Moves Vol. 11", de Sascha Ende ([ende.app](https://ende.app/en)), [CC BY 4.0](https://ende.app/en/standard-license). Efeitos sonoros: [Kenney](https://kenney.nl/) (CC0).

## Licença

MIT (declarada no `Cargo.toml`).
