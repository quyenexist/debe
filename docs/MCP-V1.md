# MySQL MCP V1

## Delivery plan

1. **Workspace and transport.** Ship a separate rustgrid-mcp binary using rmcp over stdio. Keep GUI startup independent. Verify initialization and tool discovery in both clients.
2. **Profiles and access.** Load the current RustGrid data directory and saved secrets by profile ID. Start with no profiles enabled. Skip other drivers and custom startup SQL. Never expose credentials in tool output.
3. **MySQL reads.** Support schema discovery, DDL, sample rows, one SELECT and EXPLAIN. Use session read-only mode, prepared statements, bounded results and timeouts.
4. **Verification.** Test rejection paths, then run the stdio protocol against disposable MySQL with an encrypted RustGrid fixture. Check both CLI registrations.
5. **Local rollout.** Install the binary, document opt-in and rollback. Keep production profiles disabled. Shared GUI sessions, writes, other engines and HTTP are out of scope.
