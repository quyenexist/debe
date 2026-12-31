# Query history

**History** in the query toolbar (`Ctrl+Shift+H`, `Cmd+Shift+H` on macOS) lists the queries you ran, newest first, with the time, connection, database, duration and whether they failed. Type to search, then press **Enter** or click to open one in a new tab; it does not run until you run it.

![Query History](./assets/en/query-history.png)

The history stays on this computer in `query-history.jsonl` in the configuration directory. DeBe keeps the last 1,000 queries. Statements that contain passwords and scripts over 64 KB are not recorded. **Clear History** deletes it.
