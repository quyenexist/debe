# AI 客户端 MCP

DeBe 附带本地 MCP 服务 `rustgrid-mcp`，让 Codex 和 Claude Code 读取您启用的 MySQL、PostgreSQL 和 Redis 连接。客户端配置中不会出现数据库密码。

## 安装

在 [DeBe 仓库](https://github.com/quyenexist/debe) 的本地副本中构建服务，然后注册到客户端：

```sh
cargo build --locked --release -p rustgrid-mcp
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/rustgrid-mcp "$HOME/.local/bin/rustgrid-mcp"

# Codex
codex mcp add rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
# Claude Code
claude mcp add --scope user --transport stdio rustgrid -- "$HOME/.local/bin/rustgrid-mcp"
```

## 允许访问连接

1. 在 DeBe 中保存连接及其密码。请使用只读权限的专用账号。
2. 右键点击连接，选择 **启用只读 MCP…**，再点击 **允许访问** 确认。本机的所有 MCP 客户端共用此授权。
3. 新建一个客户端会话，让它列出连接。

同一菜单中的 **禁用 MCP 访问** 会阻止新的调用；已在执行的读取可能会继续完成。

## 客户端可以做什么

| 用途 | 工具 |
| --- | --- |
| 查找连接和对象 | `list_connections`、`list_databases`、`list_tables` |
| 查看表 | `describe_table`、`get_ddl`、`preview_table`（最多 10 行） |
| 用 SQL 读取 | `query`、`explain_query`：一条 `SELECT` 或 `WITH … SELECT` |
| 读取 Redis | `redis_get`（字符串，最多 128 KiB）、`redis_scan`（最多 200 个键） |
| 配合已打开的应用 | `open_in_editor`、`get_context` |

SQL 结果最多返回 200 行或 1 MB，调用在 20 秒后超时。

## 应用中的确认提示

- **打开草稿** 把客户端提供的 SQL 放入查询标签。点击 **运行** 之前不会执行任何内容；运行时使用该连接自身的权限，请先检查 SQL。
- **共享一次** 只发送一份快照：当前数据库、选中的 SQL、选中的单元格或选中的 JSON。每次请求都会重新询问。

这些提示需要应用处于打开状态，Windows 上暂不支持。

## 启用前须知

- 结果不会脱敏，AI 客户端可能把它们发送给提供商。
- SQL 检查只是数据库权限的补充，不能代替权限控制。请只授予账号目标数据的 `SELECT` 权限。
- 连接的数据库筛选只影响连接树，不会限制 MCP。
- 数据目录中的 `mcp-audit.jsonl` 记录调用的时间、工具、连接、耗时和是否成功，不记录 SQL、密码、Redis 键或结果。

限制、连接共享和数据库断言工具请参阅[技术参考](https://github.com/quyenexist/debe/blob/main/docs/MCP.md)（英文）。
