# 设置

点击标题栏的齿轮打开 **选项**。

![选项的常规页](./assets/zh/settings.png)

更改在点击 **应用** 或 **确定** 后生效。**恢复默认** 重置当前页，**全部恢复默认** 重置所有页。

## 常规

- **界面语言**：英语、简体中文、繁体中文、俄语、日语、韩语或 Vietlish（保留英文术语的越南语）。
- **启动时恢复**：重新打开上次的会话。默认关闭。
- **单击模式**：单击即可打开，无需双击。
- **保留对象搜索**：切换列表或数据库时保留搜索文字。
- **已保存的密码**：[加密密钥](./password-key.md) 的存放位置。此开关立即生效。

### 存储位置

**数据目录** 是 DeBe 保存所有内容的文件夹。选择其他文件夹时，DeBe 会先把数据复制过去。已包含 DeBe 数据的文件夹不能选用。

| 文件 | 内容 |
| --- | --- |
| `connections.json` | 连接，不含密码 |
| `secrets.json`、`secret.key` | 加密的密码及其密钥 |
| `ssh-hosts.json` | 已信任的 [SSH 主机密钥](./ssh-host-keys.md) |
| `queries/` | 保存的查询 |
| `query-history.jsonl` | [查询历史](./query-history.md) |
| `backups/`、`backups.json` | 备份及其配置 |
| `mcp-allowed.json`、`mcp-audit.jsonl` | [MCP](./mcp.md) 的授权和日志 |
| `settings.json`、`session.json`、`databases.json`、`transfers.json` | 选项、上次会话和记住的列表 |

## 外观

选择浅色、深色或跟随系统的主题，以及侧栏和主区域的字体。在任一区域按住 `Ctrl` 滚动滚轮可调整字号。

## 编辑器

设置 SQL 的字体、行号和自动换行。页面上方有预览，已打开的标签也会更新。

![选项的编辑器页](./assets/zh/settings-editor.png)

## 表格

![选项的表格页](./assets/zh/settings-grid.png)

- **展示备注** 和 **展示类型** 在列名下方增加一行。两者默认开启，关闭后表头更矮。
- **离开行时保存修改** 会在移动到其他行时保存。关闭后只用 `Ctrl+S` 保存。
- **展示默认值** 在表设计器中增加默认值列。

## SQL 执行

![选项的 SQL 执行页](./assets/zh/settings-execution.png)

设置行数上限、语句上限，以及出错后的处理方式。见 [停止与限制查询](./query-limits.md)。

## 快捷键

![选项的快捷键页](./assets/zh/settings-shortcuts.png)

1. 搜索命令。
2. 点击它的按键并按下新的组合，**Esc** 取消。

✕ 删除快捷键，↺ 恢复默认。两个命令使用同一按键时，DeBe 会标出冲突。

## 关于

显示版本和源代码链接。DeBe 目前不检查更新。
