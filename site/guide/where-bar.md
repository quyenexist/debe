# WHERE bar

Table and view grids have a bar where you can type a condition instead of building it with the mouse. MongoDB collections use the Filter panel instead.

![Paid orders above 1000](./assets/en/table-where.png)

1. Click the field beside **WHERE** and type a condition, such as `status = 'paid' AND total > 1000`.
2. Press **Enter** or click ▷. The server returns only matching rows, so the row count and pages match too.
3. Click ✕ to show every row again.

**Esc** brings back the condition that is currently applied. The menu beside **WHERE** keeps the last 12 conditions for as long as the tab is open.

## What you can type

- `=`, `<>`, `<`, `<=`, `>`, `>=`
- `IS NULL`, `IS NOT NULL`
- `BETWEEN 10 AND 20`, `IN ('paid', 'shipped')`
- `LIKE 'A%'`, `LIKE '%son'`, `LIKE '%art%'`
- `AND`, `OR`, brackets, and `NOT` with `IN`, `BETWEEN` and `LIKE`

Put the column on the left and a value on the right. Functions, subqueries and comparisons between two columns are not accepted; DeBe tells you and leaves the rows unchanged.

## When a condition is not enough

Click **SQL** at the right end of the bar. DeBe opens the query behind the grid, with your condition, in a new query tab. Nothing runs until you run it.

## With Filter and Sort

The bar and the [Filter panel](./tables.md#filter) show the same conditions, so you can type one and adjust it in the panel. **ORDER BY** shows the current sort; click it to open the Sort panel.
