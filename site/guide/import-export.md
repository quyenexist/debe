# Import & export

Two wizards move rows between a database and your files.

## Import a file

Click **Import** in the table list or grid.

![Choose the kind of file](./assets/en/import.png)

1. **Choose import type:** Excel, CSV or text.
2. **Choose source:** pick the file. Every worksheet becomes one row with a target table.
3. **Field mapping:** DeBe matches columns by name. Fix any that are wrong; unmatched columns are skipped.
4. **Start import:** watch the log for rows that fail.

### Into a new table

If no table has the target name, DeBe ticks **Create Table** and works out the column types from the data. A column named `id` becomes the primary key. Check the types afterwards: decimals become `decimal(20,6)` and long text becomes `longtext` on MySQL.

::: warning Dates are read day first
`03/04/2025` is imported as 3 April. Use `2025-04-03` in the file to be safe.
:::

## Export tables

Select one or more tables and click **Export**.

![Choose the file format](./assets/en/export.png)

1. **Choose format:** `.xlsx`, `.csv`, `.sql` or `.txt`.
2. **Choose tables** and where each file goes.
3. **Choose fields:** all are selected at first.
4. **Export options:** column titles and what to do after an error, then start.

**Export** in a table grid first asks whether you want all records or the ones on screen. The second choice keeps your filter and sort.

For query results, use **Export Results** in the [query tab](./queries.md#read-the-results).

## Which format

| You want to | Use |
| --- | --- |
| Open it in a spreadsheet | `.xlsx` |
| Move a very large table | `.csv`, which needs less memory than `.xlsx` |
| Insert the rows into the same engine | `.sql` |
| Keep the structure and the data | A [backup](./backup.md) |
