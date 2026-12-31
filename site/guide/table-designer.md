# Table designer

Create a table or change its columns, indexes and keys without writing the SQL yourself.

![The columns of the orders table](./assets/en/table-designer.png)

Select a table and click **Design** (`Ctrl+D`), or click **New** for an empty table.

## Change columns

1. Click **Add** or **Insert** and type a name.
2. Pick a type, or type one such as `varchar(80)`.
3. Set the length, decimals, **Not Null**, default and primary key.
4. Check **SQL Preview**.
5. Click **Save** or press `Ctrl+S`.

Nothing reaches the server before you save. Changed columns stay highlighted until then, and **Undo** (`Ctrl+Z`) steps back.

- The panel under the list holds options for the selected column, such as **Auto Increment** or the values of an enum.
- **Copy** duplicates the selected columns under new names.
- **Move Up** and **Move Down** change the order. MySQL and MariaDB apply it to an existing table.
- An empty or repeated name is underlined, and the table cannot be saved until you fix it.

## Indexes, keys and checks

![The indexes of the orders table](./assets/en/table-designer-index.png)

- **Indexes:** **Add Index**, then click its **Fields** cell to choose columns and their sort order. The primary key is set on the **Fields** tab, so it is not listed here.
- **Foreign Keys:** choose the columns, the referenced table and what happens on update or delete.
- **Checks**, **Unique Keys**, **Triggers**, **Partition** and **Options** appear only for engines that support them.

## Read the preview

**SQL Preview** shows exactly what Save runs. Read it when you drop a column, change a type or edit a large table, because the server may rewrite the table or lose data. Take a [backup](./backup.md) first; DeBe does not make one for you.

On ClickHouse the designer covers columns, defaults and comments. On MongoDB a collection dialog replaces it.

## Keyboard

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab` | Next or previous cell |
| `Enter` or `F2` | Edit the cell |
| `Insert` | Insert a column |
| `Ctrl+Delete` | Delete the selected columns |
| `Ctrl+↑` / `Ctrl+↓` | Move the selected columns |
| `Ctrl+F` | Find a column |
| `F6` | Switch between the list and the panel below |
