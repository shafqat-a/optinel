# Optinel 三产品依赖图

[Optinel](https://github.com/shafqat-a/optinel) 是从 [NavOps](https://github.com/feigeCode/navop) 派生的项目。

![三产品依赖图](optinel-product-dependency-graph.png)

只统计**工作区内部 crate**（外部 crates.io / git 依赖略去），节点颜色表示该 crate 出现在哪些
产品的 `cargo tree` 里：

| 颜色 | 含义 | 数量 |
|---|---|---|
| 深灰 | 应用入口（`optinel` / `optinel-shell` / `optinel-data`） | 3 |
| 绿 | 三产品共有（公共壳、共享 UI、扩展、AI、笔记、账户相关） | 43 |
| 橙 | 全量 + 终端产品（`optinel-shell`） | 13 |
| 蓝 | 全量 + 数据产品（`optinel-data`） | 12 |

## Linux x86_64 各产品规模

| 产品 | feature | 工作区内部 crate |
|---|---|---:|
| `optinel`（全量） | `database` + `shell` | 69 |
| `optinel-shell` | 仅 `shell` | 57 |
| `optinel-data` | 仅 `database` | 56 |

`optinel_vpn` 提供各产品共享的路由规则与传输逻辑。三产品合计使用 71 个不同的工作区 crate，图中显示其 327 条内部依赖关系。

## 终端领域（仅全量 + shell）

```
shell_domain, terminal, terminal_view, sftp_view, ssh_form, known_hosts_view,
port_forwarding_view, remote_desktop, remote_desktop_view, runtime_sftp,
remote_image_preview, modem-transfer, windows_rdp_host
```

## 数据库领域（仅全量 + data）

```
data_domain, db, db-value, db_view, er_flow, ferrum-flow, mongodb_view, mongodb-runtime,
redis_view, redis-runtime, runtime_database, runtime_redis
```

## 边界

- `ssh` 与 `sftp`、`connection_tunnel` 三产品共有：数据库连接的 SSH 隧道（`connection_tunnel`
  → `ssh`）需要它们，属于数据库产品的合法后端依赖；终端/SFTP UI crate（`terminal_view`
  / `sftp_view` / `ssh_form`）只在全量 + shell 中出现。
- `optinel_app`（公共应用壳）三产品共有，但领域代码用 `#[cfg(feature = "database")]` /
  `#[cfg(feature = "shell")]` 排除，独立产品的依赖树中不再出现对方领域的任何 crate。

## 重新生成

```bash
python3 script/product-dependency-graph.py   # 需要 Pillow 和中文字体，输出 docs/design/optinel-product-dependency-graph.png
```
