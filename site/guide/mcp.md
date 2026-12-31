# MCP for AI clients

DeBe includes a local MCP server, `rustgrid-mcp`, that lets Codex and Claude Code read the MySQL, PostgreSQL and Redis connections you enable. The client configuration never contains a database password.

## Install

Build the server from a checkout of the [DeBe repository](https://github.com/quyenexist/debe), then register it with your client:

```sh
cargo build --locked --release -p rustgrid-mcp
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/rustgrid-mcp "$HOME/.local/bin/rustgrid-mcp"

# Codex
codex mcp add rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
# Claude Code
claude mcp add --scope user --transport stdio rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
```

## Allow a connection

1. Save a connection and its password in DeBe. Use a dedicated read-only account.
2. Right-click the connection, choose **Enable read-only MCP…** and confirm with **Allow access**. Every MCP client on this computer shares the grant.
3. Start a new client session and ask it to list the connections.

**Disable MCP access** in the same menu stops new calls; a read that is already running may finish.

## What a client can do

| Task | Tools |
| --- | --- |
| Find connections and objects | `list_connections`, `list_databases`, `list_tables` |
| Inspect a table | `describe_table`, `get_ddl`, `preview_table` (up to 10 rows) |
| Read with SQL | `query`, `explain_query`: one `SELECT` or `WITH … SELECT` |
| Read Redis | `redis_get` (strings up to 128 KiB), `redis_scan` (up to 200 keys) |
| Work with the open app | `open_in_editor`, `get_context` |

SQL results stop at 200 rows or 1 MB, and calls time out after 20 seconds.

## Prompts in the app

- **Open draft** puts SQL from the client in a query tab. Nothing runs until you press **Run**, and it then runs with the connection's own privileges, so review it first.
- **Share once** sends one snapshot: the active database, the selected SQL, the selected cells or the selected JSON value. Each request asks again.

These prompts need the app to be open and are not available on Windows.

## Before you enable it

- Results are not masked, and the AI client may send them to its provider.
- The SQL checks supplement the database's privileges; they do not replace them. Grant the account `SELECT` on the intended data only.
- The database filter of a connection only changes the tree. It does not limit MCP.
- `mcp-audit.jsonl` in the data directory records the time, tool, connection, duration and success of calls. It does not record SQL, passwords, Redis keys or results.

The [technical reference](https://github.com/quyenexist/debe/blob/main/docs/MCP.md) covers limits, connection sharing and the database assertion tools.
