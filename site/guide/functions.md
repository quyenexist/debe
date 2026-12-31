# Functions & procedures

**Functions** on the Objects tab lists the stored functions and procedures of the open database. On Oracle it also lists packages and triggers.

![The Functions list](./assets/en/routines.png)

## Edit

1. Click **New Function**, or select a routine and click **Design Function**.
2. Edit the `CREATE` statement under **Definition**.
3. Check **SQL Preview**.
4. Click **Save** or press `Ctrl+S`.

Saving drops the old routine and creates the new one. **Information** shows its type, definer, security and other details.

![Details of a procedure](./assets/en/routine-info.png)

## Run

Click **Run Function**. DeBe opens a query tab with the call: a `SELECT` for a function, a `CALL` for a procedure. It runs at once when there are no arguments; otherwise fill them in and run it.

## Engines

MySQL, MariaDB, PostgreSQL, SQL Server and Oracle have stored routines. The list is hidden for other engines.
