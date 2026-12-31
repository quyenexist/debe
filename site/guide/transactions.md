# Transactions

On MySQL, MariaDB, PostgreSQL and SQLite tables, **Begin Transaction** in the toolbar keeps the saves of that tab uncommitted until you decide:

![An open transaction: Commit and Rollback replace Begin Transaction](./assets/en/transactions.png)

- Saves and deletes run inside the transaction. The tab shows them; other tabs and other users do not see them yet. **Commit** counts them.
- **Commit** writes edits that are still staged, then makes everything permanent. **Rollback** undoes every save since the transaction began and drops staged edits.
- Closing the tab, its database, its connection or the app asks first when saves are not committed, then rolls them back.
- If the server ends the session, nothing is committed and the grid says so; choose **Rollback** to continue.

An open transaction can hold locks that block other users, so end it soon. MySQL tables on a non-transactional engine such as MyISAM cannot be rolled back.
