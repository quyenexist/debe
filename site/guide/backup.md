# Backup & restore

A DeBe backup is one compressed `.rgbak` file with the structure and rows of the objects you choose. Restoring needs only DeBe, not the server's own dump tools.

![Choosing what to back up](./assets/en/backup.png)

## Back up a database

1. Select the database and open **Backups**.
2. Click **New Backup**.
3. Tick the tables, views and functions to include.
4. Click **Start**. **Info Log** shows progress and errors.

To repeat the same backup later, enter a **Profile Name** and click **Save**.

## Restore

1. Select the backup and click **Restore Backup**.
2. Choose what to restore.
3. Start, and watch the log.

::: danger Restore replaces objects
Tables that already exist are dropped and created again from the backup. To look inside a backup safely, restore it into a new, empty database.
:::

**Extract SQL** turns a backup into a script you can read or run elsewhere.

## Where backups are kept

Backups are in `backups/` in the [data directory](./settings.md#storage-location), on this computer. They are compressed but not encrypted, so protect them like the database itself, and copy important ones to another place.

## Engines

Backups work on MySQL, MariaDB, PostgreSQL, SQL Server, Oracle and SQLite. ClickHouse, Redis and MongoDB do not have them.
