# Supported engines

DeBe connects directly to nine databases, and to others through ODBC.

![Engines in the New Connection menu](./assets/en/engines.png)

| Engine | Versions | Good to know |
| --- | --- | --- |
| **MySQL / MariaDB** | 5.1+ / 10.0+ | Sequences on MariaDB only |
| **PostgreSQL** | 9.3+ | Manages [extensions](./extensions.md) |
| **SQL Server** | 2008 R2+ | Windows sign-in only in the Windows build |
| **Oracle** | 19c+ | No Oracle client needed |
| **SQLite** | 3.x | Opens files encrypted with SQLCipher 3 or 4 |
| **ClickHouse** | 23.9+ | Rows are read-only; import works |
| **Redis** | 2.8+ | Has its own [key pages](./redis.md) |
| **MongoDB** | 3.6+ | One document is one row |
| **ODBC** | Depends on the driver | Db2, Dameng DM8, DuckDB and others |

## What works where

| | MySQL,<br>MariaDB | PostgreSQL | SQL Server,<br>Oracle | SQLite | ClickHouse | Redis,<br>MongoDB |
| --- | :-: | :-: | :-: | :-: | :-: | :-: |
| Edit rows | ✓ | ✓ | ✓ | ✓ | – | ✓ |
| Table designer | ✓ | ✓ | ✓ | ✓ | partly | – |
| Views | ✓ | ✓ | ✓ | ✓ | ✓ | – |
| Functions | ✓ | ✓ | ✓ | – | – | – |
| Users | ✓ | ✓ | ✓ | – | – | – |
| Backup | ✓ | ✓ | ✓ | ✓ | – | – |
| [Transactions](./transactions.md) in the grid | ✓ | ✓ | – | ✓ | – | – |
| [Stop](./query-limits.md) on the server | ✓ | ✓ | – | ✓ | – | – |

DeBe hides what an engine cannot do.

## Connection fields

- **Oracle:** a service name, SID or TNS alias.
- **SQL Server:** the sign-in method and application name.
- **SQLite:** a file, and an encryption mode and key for SQLCipher.
- **Redis:** a key limit. Leave the username empty for password-only servers.
- **ClickHouse:** the HTTP port, usually 8123, or 8443 with TLS.
- **ODBC:** an installed driver or a connection string.

## Notes for older or unusual servers

- **SQL Server 2008 R2 and 2012** often offer only old TLS versions. If the connection fails, turn off **Use TLS/SSL**; DeBe then falls back to an unencrypted login when the server cannot do better.
- **ClickHouse before 23.9** can be browsed and queried, but table comments cannot be edited.
- **Db2** was tested with 11.5.8.0. **DuckDB** was tested with ODBC driver 2.0.1.0 and files from version 0.9.2 to 1.5.6.
- **Dameng** is the only ODBC database with the table designer and sequences.

## Spatial data

MySQL, MariaDB, PostGIS, SQL Server and ClickHouse spatial columns appear as text such as `POINT(105.8 21.0)`. The [Edit panel](./tables.md#edit-a-long-value) draws them. SQLite blobs and Oracle spatial objects are not decoded.
