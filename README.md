<p align="center">
  <img src="assets/mindle_icon.png" width="104" alt="Mindle app icon">
</p>

<h1 align="center">Mindle</h1>

<p align="center">
  <strong>A calmer way to get things done.</strong><br>
  A local-first to-do mindmap, idea board and notes app for Windows, built in Rust.
</p>

<p align="center">
  <a href="https://github.com/hpa25/mindle/releases/latest">
    <img src="https://img.shields.io/badge/Download_for_Windows-v1.3.0-ef6f5e?style=for-the-badge&logo=windows11&logoColor=white" alt="Download Mindle for Windows">
  </a>
  <a href="https://hpa25.github.io/mindle/">
    <img src="https://img.shields.io/badge/Website-hpa25.github.io%2Fmindle-4f91d6?style=for-the-badge" alt="Mindle website">
  </a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-1c2029?style=flat-square" alt="Windows 10 and 11">
  <img src="https://img.shields.io/badge/built_with-Rust%20%2B%20egui-e2a03f?style=flat-square" alt="Built with Rust and egui">
  <img src="https://img.shields.io/github/v/release/hpa25/mindle?style=flat-square&color=57a773" alt="Latest release">
  <img src="https://img.shields.io/github/stars/hpa25/mindle?style=flat-square&color=8a71d8" alt="GitHub stars">
</p>

<p align="center">
  <a href="https://hpa25.github.io/mindle/"><strong>Website</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/hpa25/mindle/releases/latest"><strong>Download</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/hpa25/mindle/releases/tag/v1.3.0"><strong>Release notes</strong></a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md"><strong>Changelog</strong></a>
</p>

![Mindle desktop app with a branching to-do board](assets/screenshot.png)

## Why Mindle

Most to-do apps give you a longer list. Mindle gives your work a shape. Start with
one card, branch into subtasks, and watch progress roll back up the tree. When a
thought is still fuzzy, switch to **Ideas** and grow a freeform map of nodes instead.
It is a single native Windows app — no account, no cloud, no browser engine, no telemetry.

## Highlights

- **A board that thinks in branches.** Drag cards anywhere, or press `L` and Mindle
  tidies the whole tree.
- **An Ideas space for the fuzzy part.** Switch to Ideas for freeform idea nodes with
  notes, colors and connections. No checkboxes, no progress — just thinking.
- **A Notes workspace for context.** Keep meeting notes, research and agent handoffs
  beside the plan. Search, pin, color and autosave every note.
- **Progress rolls up.** Check a subtask and its branch meter moves with it. Complete
  a parent to finish its whole subtree in one pass.
- **Keyboard-first.** `Tab` adds a subtask or connected idea, `Enter` adds a task or
  free idea, `F2` renames, arrows move, `Ctrl K` searches. Right-click for actions.
- **Version history.** Commit snapshots to a local Git timeline and restore any
  version. If Git is not installed, Mindle falls back to local snapshots.
- **Find anything fast.** Search dims the rest of the board and jumps between matches
  without losing your place.
- **Yours, locally.** Boards autosave to your Windows profile as portable JSON.
  No account, no sync service, no telemetry.
- **Small and native.** One Rust executable using native Windows drawing. No Electron,
  no bundled browser, no background updater.
- **Dark and light themes**, undo/redo, zoom, fit-to-screen, and an all-done celebration.

## Download

| Build | Best for |
| --- | --- |
| **[Mindle-Setup-1.3.0.exe](https://github.com/hpa25/mindle/releases/download/v1.3.0/Mindle-Setup-1.3.0.exe)** | Normal install with Desktop and Start Menu shortcuts |
| **[Mindle-1.3.0-portable.zip](https://github.com/hpa25/mindle/releases/download/v1.3.0/Mindle-1.3.0-portable.zip)** | No install; extract and run `Mindle.exe` |
| **[SHA256SUMS.txt](https://github.com/hpa25/mindle/releases/download/v1.3.0/SHA256SUMS.txt)** | Verify your download |

Windows 10 / 11, x64. Free. The installer is currently unsigned, so SmartScreen may
ask for confirmation the first time you run it.

Prefer to try before installing? **[Open the browser demo](https://hpa25.github.io/mindle/demo.html)** —
no download, no account.

## Install

Run `Mindle-Setup-1.3.0.exe`. It installs for your Windows account at:

```text
%LOCALAPPDATA%\Programs\Mindle\Mindle.exe
```

Administrator rights are not required. The uninstaller is listed in Windows Settings,
and your boards are kept in `%APPDATA%\Mindle` — uninstalling does not delete them.

## Controls

| Action | Control |
| --- | --- |
| Switch Tasks / Ideas / Notes | `Ctrl 1` / `Ctrl 2` / `Ctrl 3`, or the top-bar toggle |
| New note | `Ctrl N` in Notes |
| Rename card / idea | `F2` or double-click |
| Open card actions | Right-click a card |
| Add a subtask / connected idea | `Tab` |
| Add a task / free idea | `Enter` |
| Connect two ideas | **Link** on the idea dock, or right-click → Connect |
| Edit an idea note | Select it and use the Idea details panel |
| Check / uncheck a task | `Space` or the card checkbox |
| Delete card / idea | `Delete` / `Backspace` |
| Move selection | Arrow keys |
| Pan | Drag empty canvas |
| Zoom | Mouse wheel / pinch, or the bottom-right controls |
| Tidy layout | `L` |
| Fit board | `F` |
| Search | `Ctrl K` |
| Undo / redo | `Ctrl Z` / `Ctrl Shift Z` |
| Add a task or idea anywhere | Double-click empty canvas |
| Version history | Menu → Version history… |
| All shortcuts | `?` or the menu |

## Build

Requirements: Windows, Rust with the MSVC toolchain, and the Visual Studio C++ build
tools (for the Windows icon resource).

```powershell
git clone https://github.com/hpa25/mindle.git
cd mindle
cargo build --release
.\target\release\mindle.exe
```

The release executable embeds `assets/mindle.ico` and is built without a console
window. The runtime window icon is loaded from `assets/mindle_icon.png`.

Release artifacts are written to `release/`:

- `Mindle-Setup-1.3.0.exe` — per-user Windows installer with uninstaller
- `Mindle-1.3.0-portable.zip` — standalone executable, icon, MCP server, and README
- `SHA256SUMS.txt` — checksums for the release files

The installer keeps user boards in `%APPDATA%\Mindle`; uninstalling does not
delete them.

## Agent harnesses (MCP)

Mindle runs a local, token-protected bridge and ships with `mindle-mcp.exe`, a stdio
MCP server. Agents can read the current plan and notes, add or update tasks, ideas and
notes, link ideas, replace the whole project map, and focus Mindle on an item.

**Claude Desktop / Cursor**

```json
{
  "mcpServers": {
    "mindle": {
      "command": "C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"
    }
  }
}
```

**Claude Code**

```powershell
claude mcp add mindle -- "C:\Users\YOU\AppData\Local\Programs\Mindle\mindle-mcp.exe"
```

**OpenCode**

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "servers": {
      "mindle": {
        "type": "local",
        "command": ["C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"],
        "protocol": "legacy"
      }
    }
  }
}
```

**Codex**

```toml
[mcp_servers.mindle]
command = "C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"
```

Mindle must be open. The bridge only listens on `127.0.0.1`; the URL and a per-session
token live in `%APPDATA%\Mindle\bridge.json`. See [`docs/MCP.md`](docs/MCP.md) for all
tools, prompts, HTTP access and troubleshooting.

## Data and privacy

The board, ideas, notes and preferences are stored locally:

```text
%APPDATA%\Mindle\board.json
%APPDATA%\Mindle\ideas.json
%APPDATA%\Mindle\notes.json
%APPDATA%\Mindle\settings.json
%APPDATA%\Mindle\versions\    (Git snapshot repository)
%APPDATA%\Mindle\snapshots\   (fallback snapshots, if Git is unavailable)
```

Use **Export board...**, **Export ideas...** or **Export notes...** in the app menu for
a portable JSON backup, or the matching **Import** commands to restore or move data
between machines. The task JSON is compatible with
[the browser demo](https://hpa25.github.io/mindle/demo.html). Nothing is uploaded.

## Design

The app icon was generated with **Qwen-Image 2.1 in ComfyUI Desktop**. The selected
render and its model, seed, and prompt are recorded in
[`assets/generated/icon_info.json`](assets/generated/icon_info.json) and
[`assets/generated/icon_v1_dark.png`](assets/generated/icon_v1_dark.png). It was
processed into a transparent, multi-resolution Windows icon and embedded in the
executable and window.

## Links

- **Website:** https://hpa25.github.io/mindle/
- **Live demo:** https://hpa25.github.io/mindle/demo.html
- **Releases:** https://github.com/hpa25/mindle/releases
- **Issues:** https://github.com/hpa25/mindle/issues
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)
