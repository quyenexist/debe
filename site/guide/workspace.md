# The main window

DeBe keeps connections on the left, your open work in tabs on the right, and the commands you use most in the title bar.

![Connections on the left, the Objects tab on the right](./assets/en/workspace.png)

## What is on screen

| Region | What it does |
| --- | --- |
| **Title bar** | Shows or hides the sidebar, **Search tables or commands**, **New Connection**, **New Query**, the right-hand pane, the theme and **Options** (the gear). |
| **Connections** | Groups, connections, databases, schemas and their objects, with a search box on top. |
| **Objects tab** | Lists of Tables, Views, Functions, Sequences, Users, Queries, Backups and Sync for the current selection. |
| **Other tabs** | One tab per open table, view, query, designer or routine. |
| **Status bar** | The connection, database and table behind the current tab. |

## Open something

1. Double-click a connection. DeBe uses the remembered password or asks for one.
2. Double-click a database to open it. The Objects tab now lists its tables.
3. Double-click a table, or select it and press **Enter**.

A single click only selects, so browsing the tree never connects to a server by accident. SQL Server, PostgreSQL and Oracle add a schema level below the database.

To skip the tree, press `Ctrl+Shift+P` (`⇧⌘P` on macOS) and type a table name. See [Search tables or commands](./command-search.md).

## Lists that follow the engine

DeBe hides the lists an engine cannot fill instead of greying them out:

| Engine | Hidden lists |
| --- | --- |
| MySQL | Sequences |
| SQLite | Users, Functions, Sequences |
| ClickHouse | Users, Functions, Sequences, Backups |
| Redis, MongoDB | Everything except Tables (Collections) and Queries |
| ODBC | Sequences, except on Dameng DM8 |

Lists that need an open database, such as Functions, appear once you open one.

## Tabs

- Each tab keeps its own page, filter, sort and selection.
- Drag a tab to move it. When tabs do not fit, scroll the strip with the wheel or its arrows.
- Right-click a tab to close it, the others, or all of them.

## The right-hand pane

The pane button in the title bar opens details beside your work. With a table row selected it shows the [row form](./tables.md#the-row-form); otherwise it shows **Object Info**:

- a connection's server version, host, port and user
- a database's character set, collation and owner
- a table's row count, sizes, timestamps and comment, with its `CREATE` statement under **DDL**

**Object Info** in a context menu opens the same pane for that item.

## Start where you left off

Three switches in **Options → General** change how the window behaves:

- **Restore on startup** reopens connections, databases, tabs and the window position. If the old position is off screen, the window is centered.
- **Single-click mode** opens items with one click.
- **Keep the object search** keeps each list's search text when you change database.
