# Tables & data grid

Double-click a table to see and edit its rows. Views and query results use the same grid.

![The orders table](./assets/en/tables.png)

## Read rows

- A page holds 1,000 rows. The gear in the footer changes that to anything from 100 to 10,000, or turns **Limit Records** off.
- The pager moves between pages, and you can type a page number.
- The header shows each column's type and comment. Turn those lines off in **Options → Grid**.
- Spatial values appear as readable text (WKT) and can be drawn in the Edit panel.

On MongoDB collections, **Table / JSON** switches the page between rows and complete documents.

## Change rows

1. Double-click a cell, press **Enter**, or start typing.
2. Press **Enter** or **Tab** to finish the cell. The change is staged, not saved.
3. Move to another row, or press `Ctrl+S`, to save.

The footer counts staged changes, and ✓ and ✕ save or discard them. To save only with `Ctrl+S`, turn off **Save changes when leaving a row** in **Options → Grid**.

- **+** adds a row. The button beside it duplicates the selected row, without its auto-increment value.
- **−** deletes the selected rows.
- With several cells selected, typing or pasting fills all of them.
- To save several changes and decide later, use a [transaction](./transactions.md).

::: warning Tables without a primary key
DeBe finds the row by comparing every column, so an edit can also match an identical row. Add a primary key where you can.
:::

## Edit a long value

Press **F2** or click **Edit** to open the selected cell in a panel under the grid.

![A JSON value in the Edit panel](./assets/en/table-edit.png)

| Tab | Use it for |
| --- | --- |
| **Text** | Long text |
| **JSON** | Formatted JSON; invalid JSON cannot be saved |
| **Hex** | The first 16 KB of a binary value, read-only |
| **Image** | Pictures, including SVG text and `data:image` values |
| **Geometry** | A drawing of a spatial value, with its type and SRID |

**Save** writes the value and keeps the panel open. **F2** saves and closes it. **Esc** closes it without saving.

If a shape looks mirrored, use **Swap X/Y**. DeBe does this for you when the coordinates are clearly latitude first.

## Filter

For a quick condition, type it in the [WHERE bar](./where-bar.md). **Filter** builds the same condition with menus.

![Two conditions joined with AND](./assets/en/table-filter.png)

- **+** adds a condition or a group, and **−** removes one. Click **AND** to change it to **OR**.
- Clear a check box to skip a condition without deleting it.
- **Apply** runs the filter on the server, so page and row counts match.

## Sort

**Sort** holds a list of columns. The first one wins; drag a rule to change the order.

![Two sort rules](./assets/en/table-sort.png)

Click **Apply** to sort the whole table on the server, not only the rows on screen.

## Find and replace

**Find** (`Ctrl+F`) searches the page you are looking at.

![Matches highlighted in the note column](./assets/en/table-find.png)

- **F3** and **Shift+F3** move between matches.
- **Aa** matches case, and the button beside it matches whole words.
- **Replace** and **Replace All** stage their changes. Save them with `Ctrl+S`.

NULL and binary cells are skipped. Read-only grids and query results can be searched but not replaced.

## Choose columns

**Fields** (`Ctrl+Shift+F`) shows, hides and reorders columns.

![The Fields list](./assets/en/table-fields.png)

- Click a column name to jump to it. This works in query results too.
- Tick boxes and drag, then click **OK**. DeBe remembers the layout for this table.
- Right-click a column header to freeze it at the left or hide it.

## The row form

The button at the right end of the footer opens the selected row as a form. It is easier than scrolling sideways in a wide table.

![The selected row as a form](./assets/en/table-form.png)

**Enter** or `Ctrl+S` saves. **Esc** restores the field. Dates have a picker, and JSON has a **Format** switch.

## Work with whole tables

These actions are in the object list's toolbar and context menu.

| Action | Result |
| --- | --- |
| **Design** (`Ctrl+D`) | Opens the [table designer](./table-designer.md). |
| **Import**, **Export** | Opens the [wizards](./import-export.md). |
| **Script As** | Writes a `SELECT`, `INSERT`, `UPDATE` or `DELETE` for the table. |
| **Dump SQL File** | Saves the table as a script. |
| **Copy** | Duplicates the table, with or without its rows. |
| **Rename** (`F2`) | Renames it in place. |
| **Empty Table**, **Truncate Table**, **Delete** | Asks first, then removes rows or the table. |

- `Ctrl` + click, `Shift` + click or a drag selects several tables. Actions for one table only, such as **Design**, are then disabled.
- `Ctrl+C` copies the table names. `Ctrl+V` in the list duplicates the copied tables after you confirm.
- The detailed layout shows row counts, sizes and comments. Click a header to sort, or **Configure Columns** to choose what it shows.
