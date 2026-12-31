# Settings

Click the gear in the title bar to open **Options**.

![Options, General page](./assets/en/settings.png)

Changes wait until you click **Apply** or **OK**. **Reset to Defaults** resets the page you are on, and **Reset All to Defaults** resets every page.

## General

- **Interface language:** English, Simplified or Traditional Chinese, Russian, Japanese, Korean or Vietlish (Vietnamese with English technical terms).
- **Restore on startup:** reopens your last session. Off by default.
- **Single-click mode:** opens items with one click instead of two.
- **Keep the object search:** keeps search text when you change list or database.
- **Saved passwords:** where the [encryption key](./password-key.md) is kept. This switch applies immediately.

### Storage location

**Data directory** is where DeBe keeps everything it saves. When you choose another folder, DeBe copies your data there first. A folder that already contains DeBe data is refused.

| File | Contents |
| --- | --- |
| `connections.json` | Connections, without passwords |
| `secrets.json`, `secret.key` | Encrypted passwords and their key |
| `ssh-hosts.json` | Trusted [SSH host keys](./ssh-host-keys.md) |
| `queries/` | Saved queries |
| `query-history.jsonl` | [Query history](./query-history.md) |
| `backups/`, `backups.json` | Backups and their saved profiles |
| `mcp-allowed.json`, `mcp-audit.jsonl` | [MCP](./mcp.md) access and its log |
| `settings.json`, `session.json`, `databases.json`, `transfers.json` | Options, the last session and remembered lists |

## Appearance

Choose a light, dark or system theme, and the font of the sidebar and the main area. `Ctrl` + mouse wheel over either one changes its text size.

## Editor

Font, line numbers and word wrap for SQL. A preview shows the result, and open tabs change too.

![Options, Editor page](./assets/en/settings-editor.png)

## Grid

![Options, Grid page](./assets/en/settings-grid.png)

- **Show field comments** and **Show field types** add lines under each column name. Both are on; turn them off for a shorter header.
- **Save changes when leaving a row** saves as you move on. Turn it off to save only with `Ctrl+S`.
- **Show field defaults** adds a Default column to the table designer.

## SQL Execution

![Options, SQL Execution page](./assets/en/settings-execution.png)

The row limit, the statement limit and what happens after an error. See [Stop and limit queries](./query-limits.md).

## Shortcuts

![Options, Shortcuts page](./assets/en/settings-shortcuts.png)

1. Search for a command.
2. Click its key and press the new combination. **Esc** cancels.

✕ removes a shortcut, and ↺ restores its default. DeBe marks two commands that share a key.

## About

The version and a link to the source code. DeBe does not check for updates yet.
