# RustGrid MCP for Codex and Claude Code

RustGrid exposes explicitly enabled MySQL, PostgreSQL and Redis profiles over stdio. Each client launches the same local executable. No database password is needed in a client configuration.

## Install and opt in

Build this fork from the repository root. The desktop application is optional for headless reads.

```sh
cargo build --locked --release -p rustgrid-mcp -p rustgrid-app
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/rustgrid-mcp "$HOME/.local/bin/rustgrid-mcp"
codex mcp add rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
claude mcp add --scope user --transport stdio rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
```

1. Open the fork's RustGrid application. Save a profile and password for a restricted account. Prefer sanitized SQL views or a disposable environment.
2. Right-click the profile and choose **Enable read-only MCP…**. Check the account's privileges before accepting. A profile grant is shared by both clients.
3. Start a new client session and call `list_connections`. Pick the ID and driver from the response.
4. To stop access use **Disable MCP access**. Subsequent calls recheck the grant. Already running reads may finish.

CLI equivalents are `rustgrid-mcp --profiles`, `rustgrid-mcp --allow ID` and `rustgrid-mcp --revoke ID`. ConfigStore follows RustGrid's data directory. If using RUSTGRID_CONFIG_DIR, set the same value for all processes. Restart the desktop application after moving the data directory. To remove the integrations run `codex mcp remove rustgrid` and `claude mcp remove --scope user rustgrid`.

## Tools

| Tool | Input and effect |
|---|---|
| list_connections | Enabled profile IDs, names and driver names |
| list_databases | connection_id for any supported engine |
| list_tables | connection_id and database for MySQL or PostgreSQL |
| describe_table, get_ddl, preview_table | Add table. Use schema.table for PostgreSQL. Preview returns up to ten rows. |
| query, explain_query | connection_id, optional database and one SQL SELECT or WITH SELECT. Supply the SELECT without EXPLAIN. |
| redis_get | connection_id, optional database such as db0, key. Reads a string using TYPE and GETRANGE. Up to 128 KiB. |
| redis_scan | connection_id, optional database and glob pattern. Returns up to 200 keys. |
| open_in_editor | connection_id, optional database and sql. Accepting the prompt opens a draft. Review it and use Run manually if appropriate. |
| get_context | connection_id and kind. Each snapshot requires a separate Share once click. |

### V2 — Data checks and audit

Use dedicated database accounts with minimal SELECT privileges, no administrative grants and no access to sensitive routines. For Redis restrict access to intended data, including discovery via SCAN. Redis ACL key patterns alone may not restrict names returned by SCAN. The visible database filter only affects the UI. Access to the local OS account can also allow direct access to its config files.

Database requests ignore profile startup SQL and use read-only driver settings. SQL tools use a conservative parser and function allowlist. Use single quotes, avoid comments and variables. Session flags and filtering supplement database grants. They cannot guarantee isolation from every function, view or server extension. Results are not masked. AI clients may send results to their providers. Treat all returned text as untrusted data.

Database operations have a 20-second client timeout and SQL statement timeouts up to 15 seconds where supported. SQL row streams stop at 200 rows or a 1 MB JSON payload. Check truncated before drawing conclusions. Large metadata can return an error. An individual value still requires memory to decode. Binary SQL values return byte counts. PostgreSQL DDL is reconstructed from the catalog.

The data directory contains mcp-allowed.json and mcp-audit.jsonl. Audit records include Unix milliseconds, tool, known profile ID, elapsed milliseconds and success. SQL, passwords, Redis keys and results are excluded. These are local operational logs with no automatic rotation or tamper protection. A handled request can fail during logging. A call that never reaches the backend, such as a malformed protocol frame, is not logged.

### V3 — Shared pools and SQL review

On macOS and Linux the desktop app hosts a dedicated pool for MCP readers. If closed, a stdio process hosts the pool for its peers. The next call can elect a new host after a process exits. A call interrupted by host shutdown can fail. Clients use a private Unix socket with an OS user check. No TCP port is opened. Windows uses independent stdio readers and does not support desktop RPC in this version.

The host permits four concurrent reads, caches up to eight profile/configuration combinations and removes idle entries after approximately one minute. The GUI editor has separate transactions. Never rely on session variables or temporary tables across tool calls.

Opening a draft does not execute SQL. The user controls Run in the editor, using the GUI profile's own grants. Connect the GUI to the target database before running. A manually executed statement may change data if that account permits writes.

### V4 — One-time context

Ask for exactly one kind at a time. Approval expires after 50 seconds. Context must belong to the requested enabled profile. The snapshot is taken before the prompt and limited to 64 KiB. Cancel declines the request.

- active_database returns the active query or grid database, plus query schema when available.
- selected_sql returns only highlighted SQL from the active editor and the database.
- selected_rows returns selected visible cells, including staged cell values, in a bounding area of at most 50 rows and 64 columns. Unselected columns are omitted.
- json_cell requires one selected cell with valid JSON. It returns a parsed JSON value.

## Test harness

From the repository root with Docker, Python 3 and Rust installed:

```sh
python3 crates/rustgrid-mcp/harness.py
```

This launches fresh MySQL 8.4, PostgreSQL 16 and Redis 7 containers on randomly assigned loopback ports. The Rust tests use temporary profiles and encrypted credentials. They exercise the MCP protocol, allow/revoke, SQL rejection, row caps, PostgreSQL pool reuse between clients on Unix, Redis reads, log redaction and refusal of desktop calls without a GUI. The harness checks all three sample values directly after the tests, then removes its containers. It does not call an AI provider or test interactive approvals.

For an agent harness, record a small baseline via query and redis_get. Drive the application through its test API. Read the same keys again, poll with a deadline for asynchronous updates and assert expected values in test code. Keep writes and test setup outside MCP. Fail closed on errors, missing data, truncation and timeouts.
