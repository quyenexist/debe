# MySQL MCP V1

Historical design. See [current installation, permissions and test harness](MCP.md) for V2 through V4.

## Delivery plan

1. **Workspace and transport.** Ship a separate rustgrid-mcp binary using rmcp over stdio. Keep GUI startup independent. Verify initialization and tool discovery in both clients.
2. **Profiles and access.** Load the current RustGrid data directory and saved secrets by profile ID. Start with no profiles enabled. Skip other drivers and custom startup SQL. Never expose credentials in tool output.
3. **MySQL reads.** Support schema discovery, DDL, sample rows, one SELECT and EXPLAIN. Use session read-only mode, prepared statements, bounded results and timeouts.
4. **Verification.** Test rejection paths, then run the stdio protocol against disposable MySQL with an encrypted RustGrid fixture. Check both CLI registrations.
5. **Local rollout.** Install the binary, document opt-in and rollback. Keep production profiles disabled. Shared GUI sessions, writes, other engines and HTTP are out of scope.

## Install

Build from the fork's feat/mysql-mcp branch. Run these commands from the repository root.
The RustGrid GUI and MCP binary can run independently under the same OS user.

```sh
cargo build --locked --release -p rustgrid-mcp
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/rustgrid-mcp "$HOME/.local/bin/rustgrid-mcp"
codex mcp add rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
claude mcp add --scope user --transport stdio rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
```

## Enable access in RustGrid (V1.1)

Build the GUI from this fork with `cargo build --locked -p rustgrid-app`. Launch the resulting RustGrid executable. The upstream desktop build does not include the new menu.

1. Save a MySQL profile with a dedicated read-only database account and a saved password.
2. Right-click the connection in the sidebar, choose **Enable read-only MCP…**, review the scope and choose **Allow access**. The GUI can be disconnected from MySQL.
3. Use **Disable MCP access** on the same menu to revoke future calls from all clients. The GUI and CLI share the same permissions. Servers read the policy on every request.
4. Editing transport settings or credentials through the form revokes access. Enable it again after checking the new destination and account. Renaming alone preserves the grant.

The menu is available only for MySQL profiles outside StarRocks compatibility mode. No real profile is enabled during installation. Local changes to the permission list use an advisory writer lock and atomic file replacement.

## Enable a saved profile from the CLI

1. Create a MySQL connection in RustGrid with a dedicated account granted SELECT on approved tables only. Save the password. Restrict data at the database level. Do not grant FILE, EXECUTE or administrative privileges.
2. Run `rustgrid-mcp --profiles` locally. Copy the ID of the intended connection.
3. Run `rustgrid-mcp --allow ID`. Both clients can now access all databases and rows readable by that account. The profile's visible database list is a GUI filter only. Recheck grants when changing a profile.
4. Start a new client session. Ask it to call `list_connections`, then `list_tables` on an approved database.
5. Run `rustgrid-mcp --revoke ID` to block future calls. In-flight calls can finish.

The local CLI stores IDs in mcp-allowed.json and uses mcp-allowed.lock in the RustGrid data directory. The server reads this list and RustGrid profiles on each call. ConfigStore honors RUSTGRID_CONFIG_DIR and the GUI data directory pointer. If you override that variable, use the same value in both clients and the CLI.

The allowlist controls MCP tools, not OS-level access by programs running as your user. Local shell access can change this file. Tool results may be sent to the client’s AI provider. No masking is performed. Use sanitized views and restrict local permissions.

## Scope

- Each call opens a fresh read-only MySQL session with the saved TLS and tunnel settings. Unsaved passwords, StarRocks, GUI transactions and custom init SQL are unsupported.
- Tools: list_connections, list_databases, list_tables, describe_table, get_ddl, preview_table, query, explain_query.
- The query tools accept a conservative subset of MySQL SELECT, including CTEs. Use single-quoted strings. Comments, variables, double quotes, backslashes, locking reads and functions outside the allowlist are rejected. The server requires prepared statement support.
- Limits per process: four database calls at once, 15 seconds for SELECT on supported servers, 20 seconds for the connection and read together, 200 rows and 1 MB of JSON result per database call. The preview tool selects ten rows. Check truncated before drawing conclusions. Use SQL pagination for larger results. A single large field can still require memory while decoding. Binary values return byte counts. Empty results have no column metadata.
- Remove registrations with `codex mcp remove rustgrid` and `claude mcp remove --scope user rustgrid`.

## Verification

Run `cargo test --locked -p rustgrid-mcp`. The live test needs an isolated local MySQL instance and a user named reader with SELECT on fixture.*. Prepare the disposable database as an administrator:

```sql
CREATE DATABASE fixture;
CREATE TABLE fixture.sample(id INT PRIMARY KEY, doc JSON, label VARCHAR(32));
INSERT INTO fixture.sample VALUES (1, JSON_OBJECT('ok', true), 'hello');
```

Provide RG_TEST_PORT and RG_TEST_PASSWORD in the environment. Run
`cargo test --locked -p rustgrid-mcp --test stdio -- --include-ignored`.
Tests create an isolated RustGrid directory, save an encrypted password using ConfigStore and communicate with the executable over stdio.
