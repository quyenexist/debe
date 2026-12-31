# Sync

Sync compares two databases and makes the target match the source. Only the target changes.

![Row differences in the customers table](./assets/en/sync.png)

## Compare

1. Open **Sync** and click **New Sync**.
2. Choose the **Source** and **Target** connection and database.
3. Choose what to compare.
4. Click **Start Comparing**.

| Mode | What it does |
| --- | --- |
| **All (Structure + Data)** | Compares and updates both |
| **Structure Only** | Leaves rows alone |
| **Data Only** | Leaves table definitions alone |
| **Full Sync** | Recreates each target table and copies every row |

## Review

Select a table on the left. **Structure** shows both definitions, **Data** lists rows to insert, update or delete, and **SQL Preview** shows the script. **Recompare** checks one table again.

- A table without a primary key is marked **No key**, because its rows cannot be matched. Add a key first.
- Tables with text keys are compared up to a row limit. The table is marked incomplete when there are more.
- Under **Options**, **Include DELETE statements** decides whether extra rows in the target are removed.

## Apply

1. Tick the tables to change.
2. Click **Sync** and confirm.

Only tables shown in the list are written, so check the filter box first. **Generate Migration SQL** gives you the script instead, to review or run yourself.

::: warning Check the arrow
The arrow points from source to target. Take a [backup](./backup.md) of the target before the first run, above all with **Full Sync**.
:::

Enter a **Configuration name** and save to run the same comparison again later.
