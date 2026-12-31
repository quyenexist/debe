# Connections

A connection is a saved server address with its login, encryption and tunnel settings. Every connection lives in the tree on the left.

![A connection's context menu](./assets/en/connections.png)

## Add a connection

1. Click **New Connection** and choose an engine.
2. Fill in the address, port and username. The default database is optional.
3. Click **Test Connection**.
4. Click **Save & Connect**.

![A new MySQL connection](./assets/en/new-connection.png)

- **Remember password** stores the password encrypted, outside the connection file. Without it, DeBe asks each time you connect. See [Password encryption key](./password-key.md).
- Fields change with the engine: Oracle asks for a service name, SID or TNS alias, SQLite for a file, Redis for a key limit. See [Supported engines](./engines.md#connection-fields).

You can also drop a SQLite file onto the window.

## Encrypt the connection

New MySQL, MariaDB, PostgreSQL and SQL Server connections start with **Use TLS/SSL** on and the mode set to **Preferred**. Other engines start with it off.

![TLS settings](./assets/en/new-connection-tls.png)

| Mode | What happens |
| --- | --- |
| **Disabled** | No encryption. |
| **Preferred** | Encrypts when the server supports it, and connects without encryption when it does not. |
| **Required** | Encrypts or refuses to connect. The certificate is not checked. |
| **Verify CA** | Also checks that a trusted authority signed the certificate. |
| **Verify Identity** | Also checks that the certificate belongs to this host. |

Use **Verify Identity** for a server you reach over the internet. Not every engine offers every mode.

## Go through a tunnel

Turn on **Use an SSH/HTTP/SOCKS tunnel** to reach a server that is not directly accessible. You can chain several SSH and proxy hops. The database address is resolved from the last hop, so `localhost` means the machine at the end of the tunnel.

DeBe checks the identity of every SSH server before it sends a password or key. See [SSH host keys](./ssh-host-keys.md).

## Show only some databases

On the **Database** tab, turn on **Use custom database list** and tick the databases to show. The tree hides the rest; the server is not changed.

![Two of six databases selected](./assets/en/new-connection-database.png)

Type a name in the box at the bottom to add a database your account cannot list. DeBe marks names the server does not return.

## Advanced settings

![Timeouts, read-only mode and initialization SQL](./assets/en/new-connection-advanced.png)

- **Connect timeout**, **Query timeout** and **Keep-Alive** are in seconds.
- **Read-Only mode** blocks `INSERT`, `UPDATE`, `DELETE`, `DROP` and other writes on this connection. Use it for production servers you only read.
- **Session Initialization SQL** runs each time a session opens.
- **Compatibility mode**, on MySQL, keeps the server's SQL mode for StarRocks.

## Keep the tree in order

- **Groups:** right-click an empty part of the tree and choose **New Group**, then drag connections into it. Deleting a group keeps its connections.
- **Colors:** **Color → Red**, **Yellow** or **Green** tints a connection and all its tabs. Red for production is a good habit.
- **Search:** the box above the tree matches groups, connections, databases, schemas and tables that are already loaded. `sales.orders` finds a table in a schema.
- **Refresh:** reloads objects that were created outside DeBe.

## Move connections between computers

- **New Connection → Export Connections** writes the connections you tick to one `.rgc` file, with their groups.
- **New Connection → Import Connections** reads `.rgc` files, Navicat `.ncx` files, DBX JSON files and IntelliJ / DataGrip data sources.

::: warning Exported passwords
**Export passwords** encrypts them with a key built into the app, so anyone with DeBe can import the file. Treat it like a password.
:::

## Close or delete

- **Close Connection** disconnects and closes the account windows that use it. The connection stays in the tree.
- **Delete Connection** removes it and its saved password after you confirm.
- **Copy Connection** makes a second one to edit, for example for staging.
