# Stop and limit queries

DeBe helps you avoid waiting for a query that takes too long or returns too much.

## Stop a query

Click **Stop** in the query toolbar.

| Engine | What Stop does |
| --- | --- |
| MySQL, MariaDB, PostgreSQL, SQLite | Asks the engine to end the statement. |
| Other engines | DeBe stops waiting, but the statement may still be running on the server. |

If the statement finished before the request arrived, DeBe says so and its changes are kept. Check that message before you run an `UPDATE` again.

## Row limit

DeBe reads at most 1,000 rows of a query result. When there are more, the result bar shows **First 1000 rows** and **Load more**, which runs the query again with twice the limit.

- Change the number under **Options → SQL Execution → Row limit per result**. `0` means no limit.
- The limit applies to plain queries on MySQL, MariaDB, PostgreSQL and SQLite.
- Exports always contain every row.

## Limit a script

Two more settings on the same page apply to scripts with several statements:

- **Statement limit per run** runs the first 20 statements and tells you about the rest. `0` means no limit.
- **Stop running a script when a statement fails** skips everything after the first error.
