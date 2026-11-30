# Connect Mindle to agent harnesses

Mindle ships with a local **MCP (Model Context Protocol) server**. Any MCP-capable
agent harness can read the current project map, add or update tasks and ideas, replace
the whole plan, and bring Mindle to the front.

The bridge is local-only:

- It listens on `127.0.0.1` on a dynamic port.
- Every request requires a per-session token.
- The URL and token are written to `%APPDATA%\Mindle\bridge.json`.
- Nothing is uploaded.

**Mindle must be running** for an agent to read or change the plan.

## The MCP server

The installer places it next to the app:

```text
%LOCALAPPDATA%\Programs\Mindle\mindle-mcp.exe
```

The server reads `bridge.json` automatically, so you only need to point your harness
at the executable.

## Claude Desktop

Edit `%APPDATA%\Claude\claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "mindle": {
      "command": "C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"
    }
  }
}
```

Restart Claude Desktop.

## Claude Code

```powershell
claude mcp add mindle -- "C:\Users\YOU\AppData\Local\Programs\Mindle\mindle-mcp.exe"
```

Check it with `claude mcp list`.

## Cursor

Add `.cursor/mcp.json` to the project (or your user-level Cursor MCP config):

```json
{
  "mcpServers": {
    "mindle": {
      "command": "C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"
    }
  }
}
```

Reload Cursor.

## OpenCode

Add to `opencode.jsonc` (project or global):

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

Or use the CLI:

```powershell
opencode mcp add mindle --global -- "C:\Users\YOU\AppData\Local\Programs\Mindle\mindle-mcp.exe"
opencode mcp list
```

## Codex

Add to `~/.codex/config.toml`:

```toml
[mcp_servers.mindle]
command = "C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"
```

Restart Codex.

## Windsurf

Add an MCP server in Windsurf's MCP settings, or edit its `mcp_config.json`:

```json
{
  "mcpServers": {
    "mindle": {
      "command": "C:\\Users\\YOU\\AppData\\Local\\Programs\\Mindle\\mindle-mcp.exe"
    }
  }
}
```

## Tools exposed to the agent

| Tool | Purpose |
| --- | --- |
| `mindle_get_plan` | Read the project title, task tree, idea map, note summaries, links and stats |
| `mindle_get_notes` | Read every note with its full body |
| `mindle_status` | Check the bridge and return the project summary |
| `mindle_set_project` | Rename the current project root |
| `mindle_add_task` | Add a task under a parent, or under the project root |
| `mindle_update_task` | Rename, color or complete/uncomplete a task |
| `mindle_delete_task` | Delete a task and its subtree |
| `mindle_add_idea` | Add an idea with a note, color and links |
| `mindle_update_idea` | Update an idea or replace its links |
| `mindle_link_ideas` | Connect two ideas |
| `mindle_unlink_ideas` | Remove a connection |
| `mindle_delete_idea` | Delete an idea and its connections |
| `mindle_add_note` | Create a note with a body, color and pin state |
| `mindle_update_note` | Update a note's title, body, color or pin state |
| `mindle_delete_note` | Delete a note |
| `mindle_replace_plan` | Replace tasks and ideas, and optionally notes, with a complete project map |
| `mindle_focus` | Bring Mindle forward and focus a task, idea or note |

## Prompts that work well

- “Read the Mindle plan. Turn this repository into an ideation map of the architecture,
  risks and opportunities, plus a task tree for the next release. Replace the plan and
  focus the main idea.”
- “Add one idea for each unresolved question in this project, link related ideas, and
  add the concrete next steps as tasks under the current milestone.”
- “Mark the completed onboarding tasks done and add what remains, using the existing
  task IDs.”
- “Compare the current Mindle plan with the open issues, add a note with your findings,
  and update the plan. Don't delete anything without asking.”

## Manual HTTP access

For harnesses without MCP support, the same bridge is available over HTTP. Read
`%APPDATA%\Mindle\bridge.json` for the URL and token.

```powershell
$bridge = Get-Content "$env:APPDATA\Mindle\bridge.json" -Raw | ConvertFrom-Json
$headers = @{ "X-Mindle-Token" = $bridge.token }

Invoke-RestMethod "$($bridge.url)/v1/plan" -Headers $headers

$body = @{
  action = "add_task"
  args = @{ title = "Review the agent map" }
} | ConvertTo-Json -Depth 5

Invoke-RestMethod "$($bridge.url)/v1/command" -Method Post -Headers $headers `
  -ContentType "application/json" -Body $body
```

Endpoints:

- `GET /v1/health`
- `GET /v1/plan`
- `POST /v1/command` with `{ "action": "...", "args": { ... } }`

## Troubleshooting

- **“Could not reach Mindle”** — open the Mindle desktop app. The bridge starts with it.
- **401** — the token in `bridge.json` is stale or missing. Restart Mindle and retry.
- **504** — Mindle is busy or not repainting. Bring the window to the foreground.
- **MCP server not listed** — check the path to `mindle-mcp.exe` and restart the harness.
- **Port conflict** — Mindle tries ports `21337` through `21348`; read the actual URL from
  `bridge.json`.
