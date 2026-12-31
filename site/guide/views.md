# Views

Open **Views** on the Objects tab, or the Views branch in the tree, to see the views of the selected database.

![The Views list](./assets/en/views.png)

## Open a view

Double-click a view to see its rows. Filter, sort, find and export work as they do for a [table](./tables.md).

![Rows of the paid_orders view](./assets/en/view-data.png)

You can edit rows only when the engine can trace them back to one table with a key. The **Updatable** column shows what the server reports.

## Create or change a view

1. Click **New View**, or select one and click **Design View**.
2. Edit the `CREATE VIEW` statement under **Definition**.
3. Click **Preview** to see rows, or **Explain** to see the plan.
4. Check **SQL Preview**, then click **Save**.

Saving drops the old view and creates the new one, so permissions granted on the view may need to be granted again.

**Advanced** shows the definer, security, character set and similar details that the engine reports.

## Engines

Views work on every engine except Redis and MongoDB.
