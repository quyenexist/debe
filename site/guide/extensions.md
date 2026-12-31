# Extensions

Add, update or remove PostgreSQL extensions such as `pgcrypto` or `hstore`.

![Extensions in the analytics database](./assets/en/extensions.png)

Right-click a PostgreSQL database and choose **Extensions**. Installed extensions come first, then those the server can install. Extensions belong to one database, so repeat the steps for each database that needs one.

## Install

1. Select an extension marked **Available** and click **Install**.
2. Choose a version and, if offered, a schema.
3. Tick **CASCADE** to install the extensions it needs as well. This requires PostgreSQL 9.6 or later.
4. Check the SQL and click **Install**.

If your account lacks permission, the server's message appears and the form stays open. Installing usually needs a superuser; from PostgreSQL 13, some trusted extensions need only `CREATE` on the database.

## Change

- **Update** moves to a newer version, when the server has one.
- **Set Schema** moves the extension's objects, when the extension allows it.
- **Edit Comment** changes its description.

## Remove

Click **Drop** and confirm.

::: warning CASCADE when dropping
Here **CASCADE** also deletes everything that uses the extension, including table columns of its types.
:::
