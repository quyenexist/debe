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

## Database Assertion Harness

Run one trusted YAML file per business flow. Prepare fixtures and drive the application through its test API before running the checks. The standalone assertion runner only calls RustGrid MCP `query` and `redis_get`. It does not run setup commands, grant access, or change data.

1. Install [uv](https://docs.astral.sh/uv/) and put `rustgrid-mcp` on PATH, or set `RUSTGRID_MCP_BIN` to its absolute path. uv manages Python 3.10+ and PyYAML for the runner.
2. Copy [example.yaml](../tools/db-assert/example.yaml) to `db-assert.local.yaml` at the repository root. Replace the fixture IDs with enabled test profile IDs from `list_connections`, adapt queries and expected values, and remove unused cases. The local file is gitignored. Never add passwords or sensitive case names.
3. Run the suite manually from the repository root.

```sh
uv run --script tools/db-assert/run.py db-assert.local.yaml
```

Each list entry needs a unique name, connection_id, one of sql or key, and one expectation. The database override is optional. For example, after a checkout test creates order 42, verify its final status.

```yaml
- name: checkout settled
  connection_id: shop-test
  sql: SELECT status FROM orders WHERE id = 42
  timeout_s: 10
  expect: {scalar: paid}
```

| Expectation | Meaning |
|---|---|
| `scalar: paid` | Exactly one SQL row and column with this value |
| `rows: [[1, hello], [2, null]]` | All rows in order and all selected columns in order. Use ORDER BY. |
| `row_count: 0` | Exact returned row count. For large sets use COUNT(*) with scalar. |
| `value: "42"` | Exact Redis string. Use null to require a missing key. |

Quote numeric strings, dates and YAML booleans such as "on". SQL NULL and a missing SQL row are distinct. By default each case runs once. Set timeout_s to an integer from 1 to 120 to poll mismatches every 500 ms. MCP errors, timeouts and truncated results abort the suite. Results include case names and failure categories only. Exit codes are 0 for pass, 1 for mismatches and 2 for invalid input or execution errors.

### Automatic checks in Codex

The project [Stop hook](../.codex/hooks.json) runs at the end of each agent turn. Review the hook in a trusted checkout using [Codex hook controls](https://developers.openai.com/codex/hooks/). The command assumes a POSIX shell, git and python3. Ensure the agent environment can run uv and access RustGrid MCP. No local suite means no checks. Remove or rename the local suite to disable checks.

On failure the hook requests one follow-up, then checks again and reports any remaining failure without looping. The hook allows 150 seconds for the whole suite. For longer checks or a different flow, pass its YAML path directly to the CLI. Use the CLI exit code as a required CI gate.

### Named API flows

Ask an agent working in this repository to **run flow checkout**. With no TEST_API_URL the
agent instructions select the disposable Docker harness below. It runs the bundled
[checkout flow](../tools/db-assert/flows/checkout.yaml) against a temporary loopback API
and PostgreSQL database, then independently checks that no orders remain.

For your application, create `tools/db-assert/flows.local/<name>.yaml` (gitignored) or
`tools/db-assert/flows/<name>.yaml` (shared). Use a unique filename starting with an ASCII
letter or digit, followed by letters, digits, underscores or hyphens. Set the test API
origin and any tokens in the agent environment. Use a RustGrid MCP profile enabled for the
same test environment. Only run trusted flows. HTTP requests can change data.

```sh
uv run --script tools/db-assert/flow.py --list
uv run --script tools/db-assert/flow.py checkout --check
uv run --script tools/db-assert/flow.py checkout
```

The direct checkout CLI requires TEST_API_URL and the demo profile. The check command
validates the YAML and required environment variables offline. It cannot verify profile
grants, API availability or future response values. For a new flow, copy checkout.yaml
under a new name, adapt the following five fields, then ask the agent to run that name.

| Field | Contract |
|---|---|
| base_url | One HTTP(S) origin, for example `${env.TEST_API_URL}`. No redirects or proxy environment variables. |
| setup | Ordered list of HTTP requests to create fixtures. Can be empty. |
| steps | One or more business requests. The first failed request stops normal execution. |
| assertions | One or more existing MCP assertion cases, evaluated after all business requests succeed. |
| cleanup | Ordered list of HTTP requests. All are attempted in a finally block, including after partial setup. Use an empty list for flows without side effects. |

Each HTTP request needs a static name, method (GET, POST, PUT, PATCH or DELETE), path
beginning with / and status (one code or a list). Optional fields include json, headers,
timeout_s (1–120 seconds, default 15), capture and expect_json. Requests share cookies.
For example, a step can extract an ID and check a nested response field.

```yaml
- name: create invoice
  method: POST
  path: /invoices
  headers: {Authorization: "Bearer ${env.TEST_TOKEN}"}
  json: {reference: "${run_id}"}
  status: 201
  capture: {invoice_id: data.items.0.id}
  expect_json: {data.status: pending}
```

Use `${invoice_id}` in later values. Captures accept nonempty strings and integers.
A standalone placeholder preserves its type. Path and SQL captures must be simple IDs
using the filename character rules. Quote string IDs in SQL, e.g. `WHERE ref = '${run_id}'`.
Environment substitution in SQL is rejected. Keep secrets out of names, URLs and SQL.

Use the unique per-run `${run_id}` as a client reference for creation, verification and
cleanup. This permits idempotent cleanup even if the server created a record but the
response timed out. A cleanup failure fails the flow. A process kill or network outage
can leave fixtures behind, so use short-lived test data and retain the printed run ID.
Exit codes follow the assertion CLI. A failed HTTP status or JSON expectation yields 1.
Configuration and transport errors yield 2. The automatic Stop hook never runs write flows.

## Test harness

From the repository root with Docker, Python 3, uv and Rust installed:

```sh
uv run --no-project --with pyyaml==6.0.5 --with httpx==0.28.1 python -m unittest discover -s tools/db-assert
```

Run the integration tests including both assertion suites and the checkout flow:

```sh
python3 crates/rustgrid-mcp/harness.py
```

This launches fresh MySQL 8.4, PostgreSQL 16 and Redis 7 containers on randomly assigned loopback ports. The Rust tests use temporary profiles and encrypted credentials. They exercise the MCP protocol, allow/revoke, SQL rejection, row caps, PostgreSQL pool reuse between clients on Unix, Redis reads, log redaction and refusal of desktop calls without a GUI. The harness checks all three sample values directly after the tests, then removes its containers. It does not call an AI provider or test interactive approvals.
