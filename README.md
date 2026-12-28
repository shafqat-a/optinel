<p align="center"><img src="resources/optinel-icon.png" alt="Optinel" width="112" /></p>

# Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

Optinel is a native desktop workspace for SSH, remote desktops, databases, terminals, notes and AI assistants. It uses Rust and [GPUI](https://gpui.rs), with Open Sans 3 and light and dark themes.

[简体中文](README_CN.md) · [Local build and interface](APPLE-UI.md) · [About](docs/apple-ui/optinel-about.png) · [VPN guide](docs/vpn.md) · [Interactive design](docs/design/vpn/preview.html)

![Optinel home screen with sample connections](docs/apple-ui/optinel-home.png)

## Manage a MikroTik router

Open **New Connection → MikroTik** and choose **REST · HTTPS** or **API-SSL**. Each router tab can use its own VPN. Choose **Explore offline** to try editing records and arranging table columns with sample data. See the [MikroTik guide](docs/mikrotik.md) for service ports, trusted certificates and supported changes.

![MikroTik in Optinel with a simulated router](docs/apple-ui/optinel-mikrotik.png)

## Link a LastPass login

Sign in through LastPass CLI 1.6.2 or later. Open **Keychain → LastPass**, choose **Browse** and select **Add link**. You can use a login or just the password in SSH, SFTP, RDP, VNC and VPN profiles. See [LastPass setup and access](docs/lastpass.md).

## Use a 1Password item

Open **Keychain → 1Password**, browse a vault or paste a field reference, and choose **Add link**. Select the link in an SSH, SFTP, remote desktop or VPN profile. The [1Password setup guide](docs/onepassword.md) covers the desktop app, CLI integration and local storage.

## Choose a VPN for SSH or RDP

Open the shield in the sidebar and select **New VPN**. In an SSH or RDP connection, set **Network route** to **Ask every time** to choose a VPN for each session. Select **Require VPN** to pin the connection to one profile. Existing entries keep **System routing** on upgrade.

Each routed tab shows its VPN. Search tabs by VPN name, or use the arrow in **VPNs → Remote connections** to return to an exact tab or split pane. Reconnecting, duplicating or splitting an SSH terminal uses the saved rule and starts a separate session.

On Linux, define a tunnel in Optinel, link a system VPN or select a connected Tailscale or ZeroTier network. OpenConnect profiles, including Fortinet SSL VPN, can prompt for a password, use Keychain or request desktop sign-in.

In this isolated test, two RDP sessions reach the same private IP and port through different WireGuard tunnels. SSH uses a third. If a tunnel drops, only sessions using it are blocked. The [VPN guide](docs/vpn.md) covers Linux requirements, provider support and recovery.

![Three VPNs carrying independent SSH and RDP sessions](docs/apple-ui/optinel-multi.png)

## Features

- **Databases** — MySQL, PostgreSQL, MariaDB, SQLite, DuckDB, SQL Server, Oracle, ClickHouse, TDengine, Dameng, KingbaseES, GBase, OceanBase, openGauss, IoTDB, and Oscar via extension drivers. SQL editor with plans, import/export, schema and data compare, ER diagrams.
- **Redis, MongoDB, MQTT** — key/value and document browsing plus MQTT pub/sub through an extension.
- **SSH and terminals** — local and remote shells, split panes, quick commands, broadcast input, session recording, and searchable logs.
- **Files and remote access** — SFTP/SCP/FTP/FTPS with remote editing, port forwarding, X11, RDP/VNC, Telnet, and serial.
- **AI and automation** — SQL generation and analysis, charts, terminal help, ACP agents (Codex, Claude Code, OpenCode), Agent Hub, and Public MCP.
- **Desktop and teams** — native themes, English/简体中文/繁體中文, encrypted sync, shared connections, extension marketplace, and Markdown notes.

Optinel is the complete build. The same workspace builds **Optinel Shell** (SSH, terminals, port forwarding, remote desktop) and **Optinel Data** (SQL, Redis, MongoDB, ER diagrams) as focused editions for narrower installs.

## Export for Ubuntu

On Ubuntu 26.04 amd64, run `./scripts/export-linux.sh` to build the current commit in `~/Downloads/Optinel`. Pass a directory to export somewhere else. See [Ubuntu quick start](LINUX.md) for how to launch either build. The [export guide](APPLE-UI.md#export-for-ubuntu) covers prerequisites, the Debian installer, the portable app and source checksums.

## Run locally

On a configured desktop, open **New Gen Apps → Optinel** or run `optinel`. Optinel reuses existing Navop settings and keychain references. A fresh installation uses its own Optinel directories. Run only one version against a shared profile at a time.

```bash
git clone --recurse-submodules https://github.com/shafqat-a/optinel.git
cd optinel
cargo +1.97.0 --config .cargo/english.toml run --locked -p optinel
```

See [the local build notes](APPLE-UI.md) for the laptop toolchain and install paths, and [CONTRIBUTING.md](CONTRIBUTING.md) for platform dependencies. Update this fork by building from source. Public release links and package managers for Navop distribute the original project.

## Vault security

New local secrets and password-protected exports use [Cascade v1](crates/optinel_cascade/README.md). Existing AES-GCM records remain readable. Back up your profile before selecting **Keychain → Security → Upgrade and verify**. Older builds cannot read converted records. See [storage and recovery](docs/vault-security.md). Building requires OpenSSL 3 development headers.

## Public MCP and upstream CLI

Optinel can expose host-authoritative tools to Codex, Claude, and other MCP clients. Enable **Settings > General > MCP > MCP Server**, choose Safe / Confirm / Auto, and limit exposed tools under **Tool Exposure**. The server binds to a loopback-only port and authenticates clients with a user-only discovery token.

```bash
npm install -g @navop/cli@latest
npx -y @navop/cli@latest skill install --target codex --scope user
```

`@navop/mcp` is the stdio bridge for native MCP clients (`npx -y @navop/mcp@latest`). See the [Public MCP guide](https://docs.navop.dev/en-US/guide/public-mcp) for client configuration.

## Credits

- The upstream repository and its license use the name **Navop**. The fork starts at [version 0.28.2](https://github.com/feigeCode/navop/commit/2455989c5a2da23669ec95898bd70c68dbba3dec). Drivers, extensions and the CLI keep their upstream identifiers.
- ER diagram rendering is based on [ferrum-flow](https://github.com/tu6ge/ferrum-flow).
- Markdown editing and rendering in Notes is based on [Velotype](https://github.com/manyougz/velotype).
- The SSH client is built on [russh](https://github.com/Eugeny/russh), patched in Navop as `v0.65.4-navop.1`.
- The terminal emulator core uses [Alacritty](https://github.com/alacritty/alacritty)'s `alacritty_terminal` crate for VT parsing, grid, and scrollback.

## License

Navop source code is licensed under [Apache License 2.0](LICENSE-APACHE). Navop-authored portions are additionally subject to the [Navop Supplementary License](NAVOP_LICENSE), which permits free redistribution through free distribution channels (such as GitHub Releases, Flatpak repositories, and free app stores) while prohibiting commercial resale, charging fees, competing products or services, and paid distribution platforms. Third-party components remain subject to their own licenses.

For licensing inquiries, contact xiaofei.hf@gmail.com.
