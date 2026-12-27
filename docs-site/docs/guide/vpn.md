# SSH 和 RDP 的 VPN 路由

在 Linux 中，可以同时保持多条 VPN 连接。下图使用独立测试网络。两个 RDP 会话分别通过不同的 WireGuard 隧道访问同一地址，SSH 通过第三条隧道连接。

![三个 VPN 会话](/images/optinel-multi.png)

## 创建 VPN

选择侧边栏的盾牌图标，然后点击 **New VPN**。输入名称并选择类型。可以手动填写，也可以导入单个对端的 WireGuard 配置或单个服务器的 OpenVPN TLS 配置。请保留原文件。修改文件后需重新导入。若已配置了匹配的 NetworkManager 连接，在 **Profile source** 中选择 **Link** 并在系统设置中启停。

在 **Allowed networks** 中填写目标网段，例如 `10.20.0.0/16`。VPN DNS 地址必须位于允许的网段内。可按需选择连接时询问或使用钥匙串。点击 **Check fields** 检查字段，再点击 **Save VPN** 保存。

## 选择网络路由

- **System routing** 使用当前系统路由。升级时原有连接保留此规则。
- **Ask every time** 每次启动会话时选择 VPN。新建 SSH 和 RDP 连接默认使用此规则。
- **Require VPN** 固定使用指定 VPN。若该 VPN 离线，点击 **Connect both** 先启动 VPN 再连接目标。

VPN 断开后，受影响的会话显示 **Blocked**。其他 VPN 上的会话继续运行。恢复后点击 **Reconnect**。关闭会话保留已连接的 VPN。

## 支持范围

路由需要 NetworkManager、Python 3、PyGObject 和 iproute2。RDP 还需要对应的扩展和 bubblewrap，使用 TCP 连接。WireGuard、OpenVPN 和 L2TP/IPsec 可在应用内定义并启动，需要相应的系统支持。AnyConnect、GlobalProtect、Ivanti / Pulse 和 OpenConnect 需要兼容的插件和登录代理。IKEv2/IPsec、SSTP 和 Fortinet 需关联已启动且可验证的系统隧道。Tailscale 和 ZeroTier 目前仅支持保存配置。
