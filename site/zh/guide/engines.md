# 支持的引擎

DeBe 可直接连接九种数据库，其他数据库通过 ODBC 连接。

![新建连接菜单中的引擎](./assets/zh/engines.png)

| 引擎 | 版本 | 说明 |
| --- | --- | --- |
| **MySQL / MariaDB** | 5.1+ / 10.0+ | 只有 MariaDB 有序列 |
| **PostgreSQL** | 9.3+ | 可管理 [扩展](./extensions.md) |
| **SQL Server** | 2008 R2+ | Windows 身份验证仅限 Windows 版 |
| **Oracle** | 19c+ | 无需安装 Oracle 客户端 |
| **SQLite** | 3.x | 可打开 SQLCipher 3 或 4 加密的文件 |
| **ClickHouse** | 23.9+ | 数据只读，可以导入 |
| **Redis** | 2.8+ | 有专门的 [键页面](./redis.md) |
| **MongoDB** | 3.6+ | 一个文档对应一行 |
| **ODBC** | 取决于驱动 | Db2、达梦 DM8、DuckDB 等 |

## 各引擎支持的功能

| | MySQL、<br>MariaDB | PostgreSQL | SQL Server、<br>Oracle | SQLite | ClickHouse | Redis、<br>MongoDB |
| --- | :-: | :-: | :-: | :-: | :-: | :-: |
| 编辑数据 | ✓ | ✓ | ✓ | ✓ | – | ✓ |
| 表设计器 | ✓ | ✓ | ✓ | ✓ | 部分 | – |
| 视图 | ✓ | ✓ | ✓ | ✓ | ✓ | – |
| 函数 | ✓ | ✓ | ✓ | – | – | – |
| 用户 | ✓ | ✓ | ✓ | – | – | – |
| 备份 | ✓ | ✓ | ✓ | ✓ | – | – |
| 网格中的 [事务](./transactions.md) | ✓ | ✓ | – | ✓ | – | – |
| 在服务器上 [停止](./query-limits.md) | ✓ | ✓ | – | ✓ | – | – |

引擎不支持的功能会隐藏。

## 连接字段

- **Oracle**：服务名、SID 或 TNS 别名。
- **SQL Server**：身份验证方式和应用程序名称。
- **SQLite**：文件，以及 SQLCipher 的加密模式和密钥。
- **Redis**：键数量上限。仅使用密码的服务器请把用户名留空。
- **ClickHouse**：HTTP 端口，通常为 8123，使用 TLS 时为 8443。
- **ODBC**：已安装的驱动或连接字符串。

## 旧版本和特殊服务器

- **SQL Server 2008 R2 和 2012** 往往只提供旧版 TLS。连接失败时，请取消 **使用 TLS/SSL**，服务器不支持更好的方式时，DeBe 会改用未加密的登录。
- **ClickHouse 23.9 之前的版本** 可以浏览和查询，但不能编辑表注释。
- **Db2** 使用 11.5.8.0 测试。**DuckDB** 使用 ODBC 驱动 2.0.1.0 测试，文件版本为 0.9.2 到 1.5.6。
- ODBC 数据库中只有 **达梦** 支持表设计器和序列。

## 空间数据

MySQL、MariaDB、PostGIS、SQL Server 和 ClickHouse 的空间列显示为文本，例如 `POINT(105.8 21.0)`，并可在 [编辑面板](./tables.md#编辑较长的值) 中绘制。SQLite 的 BLOB 和 Oracle 的空间对象不会解码。
