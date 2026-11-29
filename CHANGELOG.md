# Changelog

## 1.1.0 — 2026-11-29

### Added

- Ideas workspace: freeform idea nodes with notes, colors and connections
- Tasks / Ideas switcher in the top bar, with `Ctrl 1` and `Ctrl 2` shortcuts
- Idea inspector for editing titles, notes, colors and linked ideas
- Link mode: connect any two ideas, with visible connection lines
- Idea search, arrow-key navigation, tidy layout, fit-to-screen and undo/redo
- Version history panel with Git-backed snapshots and local snapshot fallback
- Restore any snapshot; the current boards are kept in undo

### Changed

- Help card now covers both task and idea shortcuts
- Workspace views, selections and history are kept separate

## 1.0.0 — 2026-11-27

First public-ready release.

### Added

- Right-click context menu for cards: add subtask, add task, rename, delete
- Tooltips on the card action dock
- Version shown in the app menu
- Native Windows installer and portable release package
- Desktop and Start Menu shortcuts

### Changed

- Clearer undo/redo icons
- Help card now covers right-click actions
- First-run hint highlights the card actions menu
- Version metadata is embedded in the Windows executable

### Fixed

- Root card now shows the correct `·` separator instead of a mojibake `Â·`
- Prevented a view jump when pressing the mouse without dragging
