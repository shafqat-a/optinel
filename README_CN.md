<p align="center"><img src="resources/optinel-icon.png" alt="Optinel" width="112" /></p>

# Optinel

[Optinel](https://github.com/shafqat-a/optinel) 是从 [NavOps](https://github.com/feigeCode/navop) 派生的项目。

Optinel 使用 Rust 与 [GPUI](https://gpui.rs) 构建。可以在一个窗口中管理 SSH、远程桌面、数据库、终端、笔记和 AI 助手。界面使用 Open Sans 3，支持浅色和深色主题。

[English](README.md) · [本地构建与界面说明](APPLE-UI.md) · [关于](docs/apple-ui/optinel-about.png) · [VPN 使用说明](docs/vpn.md) · [离线设计预览](docs/design/vpn/preview.html)

![Optinel 首页示例](docs/apple-ui/optinel-home.png)

## 管理 MikroTik 路由器

打开 **新建连接 → MikroTik**，选择 **REST · HTTPS** 或 **API-SSL**。每个路由器标签页可使用独立的 VPN。选择 **Explore offline** 即可用示例数据练习编辑记录和调整表格列。端口、证书和可编辑项目详见 [MikroTik 使用说明](docs/mikrotik.md)。

![Optinel 中的 MikroTik 模拟路由器](docs/apple-ui/optinel-mikrotik.png)

## 使用 LastPass

通过 LastPass CLI 1.6.2 或更新版本登录，在 **钥匙串 → LastPass** 中点击 **Browse** 选择条目，然后选择 **Add link**。SSH、SFTP、RDP、VNC 和 VPN 可使用登录信息或仅密码链接。详见 [LastPass 配置说明](docs/lastpass.md)。

## 使用 1Password

在 **钥匙串 → 1Password** 中选择保管库条目或粘贴字段引用，点击 **Add link**。SSH、SFTP、远程桌面和 VPN 可使用这些本地链接。请参阅 [1Password 配置说明](docs/onepassword.md) 了解桌面应用和 CLI 的设置方法。

## 为 SSH 和 RDP 选择 VPN

在左侧盾牌图标中选择 **New VPN** 即可定义或关联 VPN。在 SSH 或 RDP 的 **Network route** 中选择 **Ask every time**，每次打开会话时可选择不同的 VPN。选择 **Require VPN** 可将连接固定到指定 VPN。升级时，已有连接继续使用 **System routing**。

使用 VPN 的标签页会显示 VPN 名称。可按 VPN 名称搜索，或点击 **VPNs → Remote connections** 中的箭头跳转到对应标签页或分屏。SSH 重连、复制标签页和分屏会按照保存的规则建立独立会话。

在 Linux 上，可以在 Optinel 中定义隧道、关联系统 VPN，或选择已连接的 Tailscale 和 ZeroTier 网络。Fortinet SSL VPN 等 OpenConnect 配置支持连接时询问密码、使用钥匙串或通过桌面登录。

下图是隔离测试环境中的三个会话。两个 RDP 会话通过不同的 WireGuard 隧道访问同一个 IP 和端口，SSH 使用第三条隧道。某条 VPN 断开时，仅使用该 VPN 的会话会被阻止。有关 Linux 依赖和各类型的支持情况，请参阅 [VPN 使用说明](docs/vpn.md)。

![Optinel 中的三个 VPN 会话](docs/apple-ui/optinel-multi.png)

## 功能

- **数据库** —— MySQL、PostgreSQL、MariaDB、SQLite、DuckDB、SQL Server、Oracle、ClickHouse、TDengine；达梦、金仓、GBase、OceanBase、openGauss、IoTDB、Oscar 通过扩展驱动接入。SQL 编辑器、执行计划、导入导出、结构与数据比较、ER 图。
- **Redis / MongoDB / MQTT** —— Key 与文档浏览，以及通过扩展提供的 MQTT 订阅与发布。
- **SSH 与终端** —— 本地/远程终端、分屏、快捷命令、广播输入、会话录制与可搜索日志。
- **文件与远程访问** —— SFTP/SCP/FTP/FTPS 与远程编辑、端口转发、X11、RDP/VNC、Telnet、串口。
- **AI 与自动化** —— SQL 生成与分析、图表、终端协助、ACP Agent（Codex、Claude Code、OpenCode）、Agent Hub 与 Public MCP。
- **桌面与团队** —— 原生主题、English/简体中文/繁體中文、加密同步、共享连接、扩展市场与 Markdown 笔记。

Optinel 是完整版本。同一份源码还会构建 **Optinel Shell**（SSH、终端、端口转发、远程桌面）和 **Optinel Data**（SQL、Redis、MongoDB、ER 图）两个范围更小的版本，适合只需要其中一部分能力的安装场景。

## 导出 Ubuntu 安装包

在 Ubuntu 26.04 amd64 上运行 `./scripts/export-linux.sh` 即可将当前提交导出到 `~/Downloads/Optinel`。也可将其他输出目录作为参数传入。启动方法请参阅 [Ubuntu 快速上手](LINUX.md)。详见[导出说明](APPLE-UI.md#export-for-ubuntu)，包括依赖、Debian 安装包、便携版和源码校验。

## 从源码运行

完成安装后，通过 **New Gen Apps → Optinel** 或 `optinel` 启动。首次使用时，Optinel 会沿用现有 Navop 配置和钥匙串引用。全新安装使用独立的 Optinel 目录。请勿同时让两个版本写入同一份配置。

```bash
git clone --recurse-submodules https://github.com/shafqat-a/optinel.git
cd optinel
cargo +1.97.0 --config .cargo/english.toml run --locked -p optinel
```

详见 [本地构建说明](APPLE-UI.md) 和 [开发指南](CONTRIBUTING.md)。此分支通过本地构建更新。上游的安装包和更新源仍属于原项目。

## 密钥库安全

新写入的本地凭据和受密码保护的导出文件使用 [Cascade v1](crates/optinel_cascade/README.md)。旧版 AES-GCM 记录仍可读取。在 **钥匙串 → Security → Upgrade and verify** 中手动升级之前，请备份整个配置目录。旧版本无法读取转换后的记录。详见[存储和恢复说明](docs/vault-security.md)。编译需要 OpenSSL 3 开发头文件。

## Public MCP 和上游 CLI

Optinel 可以把宿主侧的工具开放给 Codex、Claude 和其他 MCP 客户端。在 **设置 > 通用 > MCP > MCP Server** 启用，选择 Safe / Confirm / Auto 权限档位，并在 **Tool Exposure** 中限定工具范围。服务只监听回环地址，客户端需使用仅当前用户可读的发现令牌。

```bash
npm install -g @navop/cli@latest
npx -y @navop/cli@latest skill install --target codex --scope user
```

`@navop/mcp` 只是原生 MCP 客户端的 stdio 桥接（`npx -y @navop/mcp@latest`）。客户端配置见 [Public MCP 指南](https://docs.navop.dev/guide/public-mcp)。

## 致谢

- 上游仓库和许可证使用 **Navop** 这一名称。分支起点为 [0.28.2 版](https://github.com/feigeCode/navop/commit/2455989c5a2da23669ec95898bd70c68dbba3dec)。驱动、扩展和 CLI 继续使用原有标识。
- ER 图渲染基于 [ferrum-flow](https://github.com/tu6ge/ferrum-flow)。
- 笔记（Notes）的 Markdown 编辑与渲染基于 [Velotype](https://github.com/manyougz/velotype)。
- SSH 客户端基于 [russh](https://github.com/Eugeny/russh)，Navop 内部使用打过补丁的 `v0.65.4-navop.1`。
- 终端模拟器内核使用 [Alacritty](https://github.com/alacritty/alacritty) 的 `alacritty_terminal` crate，负责 VT 解析、grid 与 scrollback。

## 许可证

Navop 源代码基于 [Apache License 2.0](LICENSE-APACHE) 开源。Navop 自有代码还须遵守 [Navop 补充协议](NAVOP_LICENSE)，该协议允许通过免费分发渠道（如 GitHub Releases、Flatpak 仓库和免费应用商店）免费分发，但禁止商业转售、收取费用、竞争性产品或服务以及付费分发平台。第三方组件继续适用其各自的许可证。

如有许可证与版权相关问题，请联系 xiaofei.hf@gmail.com。
