# 常见问题

## DeBe 与 RustGrid 是什么关系？

DeBe 是 [RustGrid](https://github.com/yisier/rustgrid) 的分支。RustGrid 是采用 Apache 2.0 许可的开源数据库客户端。DeBe 增加了本指南 **DeBe 独有功能** 中列出的内容，并合入 RustGrid 的修复，但不是 RustGrid 官方版本。DeBe 的问题请提交到 DeBe 的仓库。

## 在哪里下载 DeBe？

目前还没有现成的安装包。请按照仓库 README 中的步骤从源码构建。

## 可以导入其他客户端的连接吗？

可以。**新建连接 → 导入连接** 可读取 RustGrid 和 DeBe 的 `.rgc`、Navicat 的 `.ncx`、DBX JSON，以及 IntelliJ / DataGrip 数据源。

## 我的数据在哪里？

在您的电脑上，位置见 **选项 → 常规 → 存储位置**。每个文件的内容见 [存储位置](./settings.md#存储位置)。

## MySQL 8 可以不用 TLS 吗？

可以。即使不勾选 **使用 TLS/SSL**，DeBe 也会用服务器的公钥加密密码。但其余数据不加密，也不验证服务器身份，因此在不受您控制的网络中请使用 TLS。

新建的 MySQL 连接使用 **优先** 模式，服务器支持 TLS 时会自动启用。

## 为什么查询结果不能编辑？

只有来自一张表的结果才能保存更改。使用连接或分组的结果是只读的。ClickHouse 的数据始终只读。

## 为什么找不到某个列表或按钮？

可能是引擎不支持，或需要先打开数据库。见 [各引擎支持的功能](./engines.md#各引擎支持的功能)。
