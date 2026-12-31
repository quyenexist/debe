# Queries

Write SQL in a query tab, run it, and work with the results below.

![A query and its results](./assets/en/queries.png)

## Start

Click **New Query** or press `Ctrl+Q` (`⇧⌘N` on macOS). The tab uses the connection and database selected in the tree. Change either one in the tab's toolbar; other tabs are not affected.

You can also drop a `.sql` file onto the window. DeBe opens it without running it, and `Ctrl+S` saves back to the same file.

## Write

- Suggestions appear as you type: tables after `FROM` or `JOIN`, columns after `SELECT` or `WHERE`. Press `Ctrl+Space` to ask for them.
- **Format SQL** tidies the text. **Explain** shows the plan.
- `Ctrl+K` or `Ctrl+/` comments lines out, and `Alt+↑` / `Alt+↓` moves them.
- `Ctrl` + mouse wheel changes the text size.

## Run

| To run | Do this |
| --- | --- |
| Everything | **Run** or `Ctrl+R` |
| The selection | `Ctrl+Enter` |
| One statement | The run button beside its first line |

The statements of a script share one session, so `SET`, `USE` and transactions carry over where the engine supports them.

To end a long query, or to change how many rows and statements DeBe reads, see [Stop and limit queries](./query-limits.md).

## Read the results

- Each statement that returns rows gets its own **Result** tab. **Info** shows timing, row counts and errors.
- A result from one table can be edited like a [table](./tables.md#change-rows). Results from several tables are read-only.
- **Fields** jumps to a column, and **Cell Editor** (`F2`) opens a long value.
- **Export Results** saves one or more results. Several results can share one `.xlsx` file, one sheet each.

::: warning Changes from a script
DeBe cannot undo an `UPDATE` or `DELETE` you ran in a query tab. Start the script with `BEGIN` when you may need to roll back.
:::

## Save

`Ctrl+S` saves the query. A new query asks for a name; a saved one is overwritten. Saved queries are listed under **Queries**, where you can open, rename (`F2`) or delete them.

Queries you ran without saving are in the [history](./query-history.md).

## Run on several servers

Select a connection group and choose **New Query**. DeBe runs the same SQL on every connection in the group and gives each one its own result page.

- Closed connections are opened for the run.
- An error on one server does not stop the others.
- No database is selected, so write `database.table` or start with `USE`.
