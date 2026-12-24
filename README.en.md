<div align="center">

# Claude Manager

**All your Claude Code accounts in one window, and in your pocket.**

A Go server keeps your sessions alive. A native Rust window and an Android app show them.<br>
Close the window, switch accounts or carry on from your phone, and Claude keeps working.

[![Download](https://img.shields.io/badge/download-v0.5.0-2ea44f)](https://github.com/luchoespejo/claude-manager/releases/latest)
![Server](https://img.shields.io/badge/server-Go-00ADD8?logo=go&logoColor=white)
![Window](https://img.shields.io/badge/window-Rust%20%2B%20GPUI-B7410E?logo=rust&logoColor=white)
![Phone](https://img.shields.io/badge/phone-Flutter-02569B?logo=flutter&logoColor=white)
[![License](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENSE)

[**Install**](#install) · [What it does](#what-it-does) · [How it's built](#how-its-built) · [Español](README.md)

![Claude Manager: workspaces on the left, the conversation with Claude in the center](docs/img/pantalla-principal.png)

</div>

> The window, the server and the phone app speak English and Spanish: they follow your system, and you can choose in Settings. The docs are in Spanish for now.

## Why

If you use Claude Code with more than one account (work, personal, a client), you end up with loose terminals, sessions that die with their
window, and no idea what each one is doing. Around them sit your Jira board, your pull requests and your phone, each on its own. Claude Manager
brings it together:

- **One window, several accounts.** Every session knows which account and folder it runs in, and shows whether it is working, done or waiting
  for you.
- **Sessions outlive the window.** They live in the server. Close everything, come back, and they are still there.
- **From the card to the pull request in one program.** Open a session from a Jira card and review a PR with Claude, in the same window.
- **It runs on your machine.** There is no cloud behind it and no new account: it uses the Claude Code logins you already have.

## What it does

### Jira: from card to session

Your cards as a list or a board, across all your Jira accounts. From a card you open a Claude session in its repo, with a suggested branch and the
context already written. The sprint views show what is left, what is stuck and how fast cards are closing.

![Sprint pace: open cards day by day, with a projection](docs/img/escritorio-jira.png)

Changing a status or reassigning a card always asks first.

### GitHub: Claude reviews, you publish

The pull requests waiting for your review and your own, across your repos, with their checks. Pick one and read its description and changes right
there. **Revisar con Claude** ("review with Claude") opens a session with a reviewer you defined: its role, its skill and its account.

![A pull request open next to the list, with its description and changes](docs/img/escritorio-prs.png)

The reviewer is told not to publish anything without showing you the text first. Commenting, approving, requesting changes and merging are yours to
do, from the window.

### Chat or terminal

The same session can be seen as a chat or as the usual terminal. In the chat, the paths Claude mentions open with a click, and you can dictate. On
Linux there is also a hands-free conversation mode: you talk, Claude answers, and it listens again.

![Claude reviewing a pull request, in one of the light themes](docs/img/escritorio-tema-claro.png)

### On your phone

An Android app to follow your sessions from anywhere: it tells you when Claude needs you, answers permissions and questions, takes dictation and
sends files. It reaches your computer over [Tailscale](https://tailscale.com), with nothing exposed to the internet.

<p align="center">
  <img src="docs/img/movil-codigo.png" width="190" alt="List of sessions">
  <img src="docs/img/movil-chat.png" width="190" alt="Conversation with Claude">
  <img src="docs/img/movil-prs.png" width="190" alt="Pull requests">
  <img src="docs/img/movil-visor-marfil.png" width="190" alt="A document, in a light theme">
</p>

### And also

| | |
|---|---|
| **Git and files** | Changes, staging, commits with the repo's hooks, commit graph and file viewer. Pushing stays in the terminal, on purpose. |
| **Worktrees** | A new session can get its own folder and branch, to work on two things in the same repo at once. |
| **Jump to** | `Ctrl+Shift+P` and a couple of letters take you to any session, folder or screen. |
| **Other computers** | The window of another of your machines, through an SSH tunnel. |
| **Limits and usage** | What is left of each account's 5-hour and weekly limits, and the memory and CPU of each session. |
| **Themes** | 17, light and dark, with previews. |

<table>
<tr>
<td><img src="docs/img/escritorio-jira-tablero.png" alt="Jira board"></td>
<td><img src="docs/img/escritorio-sesion-git.png" alt="A terminal with the git panel"></td>
</tr>
<tr>
<td><img src="docs/img/escritorio-grilla.png" alt="Two sessions side by side"></td>
<td><img src="docs/img/escritorio-buscador.png" alt="Jump to"></td>
</tr>
</table>

Every screenshot comes from a test instance with made-up data.

## How it's built

Two programs on your computer, and an app on your phone. That split is why closing the window doesn't stop anything:

```mermaid
flowchart LR
    V["<b>Window</b><br/>Rust + GPUI"] -- "HTTP and WebSocket<br/>on 127.0.0.1" --> S
    C["<b>Phone app</b><br/>Flutter"] -- "Tailscale" --> S
    subgraph S["<b>Server</b> · Go"]
        direction TB
        T["Claude Code sessions<br/>(one terminal each)"]
        I["Jira · GitHub · git"]
        O["Alerts · dictation"]
    end
    S --> CC["Claude Code<br/>with your accounts"]
```

| | Server | Window |
|---|---|---|
| **What it is** | Owns everything: terminals, accounts, Jira, GitHub and what gets saved | What you see. It asks the server for data and draws it |
| **Language** | Go | Rust, with [GPUI](https://www.gpui.rs), the engine of the Zed editor, and Alacritty's terminal engine |
| **Why that one** | It spends its time waiting for Claude, the disk and the network, and has to stay up for days. It builds fast, into a single file | It has to draw terminals without stuttering. It uses the GPU and loads no browser |
| **Where** | [`cmd/`](cmd/claude-manager) and [`internal/`](internal) | [`escritorio/`](escritorio) |
| **If it closes** | Sessions stop | Nothing happens: they live in the server |

The server only listens on `127.0.0.1`. The phone comes in through a single filter with a closed list of routes. More in
[docs/ARQUITECTURA.md](docs/ARQUITECTURA.md), in Spanish.

## Install

You need [Claude Code](https://claude.com/claude-code). Everything is in the
[latest release](https://github.com/luchoespejo/claude-manager/releases/latest).

**Linux.** Extract it into a folder that will stay put, because the service runs from there:

```bash
mkdir -p ~/apps/claude-manager && tar xzf claude-manager-linux-amd64.tar.gz -C ~/apps/claude-manager
~/apps/claude-manager/claude-manager -instalar
```

**Windows.** Install [Git for Windows](https://git-scm.com/download/win), then run `Claude-Manager-Setup-<version>.exe`. It isn't signed: SmartScreen
warns you the first time, and **More info → Run anyway** continues.

**Android.** Install `claude-manager.apk` and link it from **Ajustes › Celular y remoto** (settings, phone and remote) on your computer.

When you open it, the account you already use with Claude Code is there. Add the others in **Settings › Claude accounts**.

If you'd rather list them in a file, it goes in `~/.config/claude-manager/profiles.json` (on Windows, `%AppData%\claude-manager\profiles.json`):

```json
{ "profiles": [
  { "name": "work",     "label": "Work",     "configDir": "~/.claude",          "color": "#ff8a3d" },
  { "name": "personal", "label": "Personal", "configDir": "~/.claude-personal", "color": "#4fb3ff" }
] }
```

Pull requests need the [GitHub CLI](https://cli.github.com), signed in. Jira needs an Atlassian API token, which you add in the settings.

| System | Status |
|---|---|
| Linux | Daily use. |
| Windows | Being tested. Every release is installed and opened on a real Windows first. The window can't record audio yet. |
| macOS | Compiles, never run. |

## Build

With Go 1.25 or newer, and Rust:

```bash
git clone https://github.com/luchoespejo/claude-manager.git && cd claude-manager
go build -o claude-manager ./cmd/claude-manager                      # the server
(cd escritorio && cargo build --release)                             # the window
install -m755 escritorio/target/release/claude-manager-escritorio claude-manager-nativa
./claude-manager                                                     # opens the window next to it
```

`scripts/empaquetar.sh` builds every release file in containers.

## Contributing

Pull requests are welcome. What would help most today is trying it on Windows, running it on macOS for the first time, and fixing English that sounds off.
[CONTRIBUTING.md](CONTRIBUTING.md) is in Spanish; issues and pull requests in English are fine. For vulnerabilities, see [SECURITY.md](SECURITY.md).

## License

[AGPL-3.0-or-later](LICENSE): use it, study it, change it. If you distribute a modified version, or offer it over a network, you have to share its
source too. Third-party software and fonts are listed in [TERCEROS.md](TERCEROS.md).

Claude and Claude Code are trademarks of Anthropic. This is an independent project, not affiliated with or endorsed by Anthropic.
