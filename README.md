# Mindle

A calm, native to-do mindmap board — built in Rust with `eframe`/`egui`.

**Version 1.0.0**

![Mindle desktop app](assets/screenshot.png)

## What it does

- Branching task cards with drag-to-arrange and tidy auto-layout
- Subtasks and sibling tasks, inline renaming, branch colors
- Right-click card menu, plus dock actions with tooltips
- Checking a parent card completes its whole subtree; ancestors roll up automatically
- Progress ring, per-branch meters, and an all-done celebration toast
- Search, spatial arrow-key navigation, undo/redo, fit-to-screen, zoom
- Dark and light themes
- Autosaves a portable JSON board on this PC, with native import/export
- Native window icon, executable icon, desktop shortcut, and Start Menu shortcut

## Download

[Download the latest Windows installer](https://github.com/hpa25/mindle/releases/latest) from the **Releases** page.

## Install

Run `Mindle-Setup-1.0.0.exe`. It installs for your Windows account, creates
Desktop and Start Menu shortcuts, and adds a standard uninstaller. Administrator
rights are not required.

The installer places the app at:

```text
%LOCALAPPDATA%\Programs\Mindle\Mindle.exe
```

The app icon was generated with **Qwen-Image 2.1 in ComfyUI Desktop**. The selected
render and its model, seed, and prompt are recorded in
[`assets/generated/icon_info.json`](assets/generated/icon_info.json) and
[`assets/generated/icon_v1_dark.png`](assets/generated/icon_v1_dark.png). It was
processed into a transparent, multi-resolution Windows icon and embedded in the
executable and window.

## Controls

| Action | Control |
| --- | --- |
| Rename card | `F2` or double-click |
| Open card actions | Right-click a card |
| Add a subtask | `Tab` |
| Add a task at the same level | `Enter` |
| Check / uncheck | `Space` or the card checkbox |
| Delete card | `Delete` / `Backspace` |
| Move selection | Arrow keys |
| Pan | Drag empty canvas |
| Zoom | Mouse wheel / pinch, or the bottom-right controls |
| Tidy layout | `L` |
| Fit board | `F` |
| Search | `Ctrl K` |
| Undo / redo | `Ctrl Z` / `Ctrl Shift Z` |
| Add a task anywhere | Double-click empty canvas |
| All shortcuts | `?` or the menu |

## Build

Requirements: Windows, Rust with the MSVC toolchain, and the Visual Studio C++
build tools (for the Windows icon resource).

```powershell
cargo build --release
.\target\release\mindle.exe
```

The release executable embeds `assets/mindle.ico` and is built without a console
window. The runtime window icon is loaded from `assets/mindle_icon.png`.

Release artifacts are written to `release/`:

- `Mindle-Setup-1.0.0.exe` — per-user Windows installer with uninstaller
- `Mindle-1.0.0-portable.zip` — standalone executable, icon, and README
- `SHA256SUMS.txt` — checksums for the release files

The installer keeps user boards in `%APPDATA%\Mindle`; uninstalling does not
delete them.

## Data

The board and preferences are stored locally:

```text
%APPDATA%\Mindle\board.json
%APPDATA%\Mindle\settings.json
```

Use **Export board...** in the app menu for a portable JSON backup, or **Import
board...** to restore or move a board between machines. The JSON is compatible
with the single-file web version at [`../mindle.html`](../mindle.html).
