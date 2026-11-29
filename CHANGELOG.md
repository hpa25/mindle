# Changelog

## 1.2.0 — 2026-11-29

### Added

- Local MCP bridge for Claude Code, Claude Desktop, Cursor, OpenCode, Codex and other agent harnesses
- Bundled `mindle-mcp.exe` MCP server over stdio
- Agent tools for reading the plan, adding/updating/deleting tasks and ideas, linking ideas, replacing the whole project map, renaming the project, and focusing the app
- Token-protected loopback API at `127.0.0.1` with automatic token discovery for the MCP server
- **Connect agent harnesses** panel with copy-ready configs for Claude/Cursor, Claude Code, OpenCode and Codex
- `docs/MCP.md` setup and prompt guide

### Changed

- The app repaints at a low rate while the agent bridge is active
- The MCP bridge is included in the installer and portable build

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
