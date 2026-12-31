# Users & privileges

**Users** lists the accounts on the server. It is available for MySQL, MariaDB, PostgreSQL, SQL Server and Oracle.

![Accounts on a MySQL server](./assets/en/users.png)

Switch to **Roles** to see roles instead.

## Create or change an account

Click **New User**, or select an account and click **Edit User**.

![Editing an account](./assets/en/user-editor.png)

| Page | What you set |
| --- | --- |
| **General** | Name, host, password, expiry, lock and hourly limits |
| **Server Privileges** | Rights on the whole server |
| **Database Privileges** | Rights on one database or chosen tables |
| **Roles** | The roles the account belongs to |
| **SQL Preview** | The exact statements **Save** will run |

Pages and fields differ between engines. Renaming a MySQL account keeps its privileges.

## Privileges on one object

**Object Privileges** shows what the selected account can do with each object, and lets you grant or revoke it.

::: warning Do not lock yourself out
Before you change the account you are signed in with, keep a second administrator session open. Read **SQL Preview** before every save.
:::

The password you set here belongs to the database account. It does not change the password DeBe remembers for a connection.
