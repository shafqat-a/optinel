# SSH 和 RDP 的 VPN 路由

在 Linux 中，可以同时保持多条 VPN 连接。下图使用独立测试网络。两个 RDP 会话分别通过不同的 WireGuard 隧道访问同一地址，SSH 通过第三条隧道连接。

![三个 VPN 会话](/images/optinel-multi.png)

## 创建 VPN

选择侧边栏的盾牌图标，然后点击 **New VPN**。输入名称并选择类型。可以手动填写，也可以导入单个对端的 WireGuard 配置或单个服务器的 OpenVPN TLS 配置。请保留原文件。修改文件后需重新导入。若已配置了匹配的 NetworkManager 连接，在 **Profile source** 中选择 **Link**。保存后在 **VPNs** 中点击 **Connect**，由 NetworkManager 处理登录。**Disconnect** 也会断开其他应用所用的这条系统 VPN。

在 **Allowed networks** 中填写目标网段，例如 `10.20.0.0/16`。VPN DNS 地址必须位于允许的网段内。可按需选择连接时询问或使用钥匙串。点击 **Check fields** 检查字段，再点击 **Save VPN** 保存。

## 选择网络路由

- **System routing** 使用当前系统路由。升级时原有连接保留此规则。
- **Ask every time** 每次启动会话时选择 VPN。新建 SSH 和 RDP 连接默认使用此规则。
- **Require VPN** 固定使用指定 VPN。对于应用内创建或链接的 VPN，点击 **Connect both** 先启动 VPN 再连接目标。Tailscale 和 ZeroTier 需在各自的客户端中启动。

VPN 断开后，受影响的会话显示 **Blocked**。其他 VPN 上的会话继续运行。恢复后点击 **Reconnect**。关闭会话保留已连接的 VPN。

标签页会显示当前 VPN 的名称。空间不足时，非活动标签页只显示盾牌图标，悬停即可查看详情。可以在 **Tabs** 中按 VPN 名称搜索。在 **Remote connections** 中，点击 **End session** 旁边的箭头，即可跳到对应的标签页或分屏。即使两个会话使用同一台主机和同一条 VPN，也可以根据编号区分。

SSH 断开后按 **Enter** 重连。复制标签页或分屏时会建立独立会话。**Ask every time** 允许重新选择 VPN，**Require VPN** 会继续要求原来的 VPN。如果保存的规则已更改，请从连接库重新打开连接。

全屏 RDP 窗口的标题会显示所选 VPN，便于区分连接到相同地址的会话。

重启 Optinel 后，使用 VPN 的 SSH 和 RDP 标签页会保持离线。在 SSH 终端中按 **Enter**，或在 RDP 标签页中点击 **Reconnect**。Optinel 会先检查 VPN 规则，再提示输入 SSH 凭据。使用 **Ask every time** 时可重新选择 VPN，使用 **Require VPN** 时只能通过指定的 VPN 连接。取消后该标签页保持断开，其他标签页不受影响。

不同 VPN 中的相同内网地址可能对应不同的服务器。Optinel 会按 VPN 分别校验 SSH 主机密钥，请核对所选网络中服务器的指纹。通过另一条 VPN 重连时，跟随终端的 SFTP 面板会清空原有文件列表，再加载新服务器的文件。手动切换到独立文件服务器的面板会保留自己的连接。

下图中，两个 RDP 会话连接到同一地址和端口。**Via** 标明每个会话当前使用的 VPN。断开 **Gateway South** 的 AnyConnect 隧道后，只有通过该隧道的会话被阻止。**Client East** 的 WireGuard 会话仍保持连接。

![同一台远程桌面分别通过 WireGuard 和 AnyConnect 连接](/images/optinel-mixed.png)

## 支持范围

路由需要 NetworkManager、Python 3、PyGObject 和 iproute2。RDP 还需要对应的扩展和 bubblewrap，使用 TCP 连接。使用主机名连接时，建议填写允许网段内的 VPN DNS 地址。

| 类型 | 连接方式 |
| --- | --- |
| WireGuard、OpenVPN | 在应用内创建或导入，OpenVPN 需要对应的 NetworkManager 插件。 |
| L2TP/IPsec | 使用 L2TP 插件。分别提供账户密码和 IPsec 预共享密钥。 |
| SSTP | 使用 SSTP 插件。网关使用私有 CA 时可选择 PEM 格式的 CA 证书。 |
| IKEv2/IPsec | 可关联带有独立 XFRM 接口的系统连接。应用内启动需要 strongSwan 插件和隔离路由配置。 |
| Fortinet SSL VPN、AnyConnect、GlobalProtect、Ivanti / Pulse、OpenConnect | 安装 OpenConnect 客户端和 NetworkManager 插件。Fortinet 支持网关端口和 Realm。 |
| Tailscale、ZeroTier | 先在对应客户端中加入网络。填写 Tailnet 名称或 DNS 后缀，或 16 位十六进制 ZeroTier 网络 ID。 |

OpenConnect 支持 **Ask when connecting**、**Keychain** 和 **Desktop sign-in**。需要多因素验证或浏览器登录时，选择桌面登录并使用兼容的 NetworkManager 登录代理。实际支持情况取决于网关。

在 Tailscale 或 ZeroTier 客户端中连接后，点击 **Refresh**。Optinel 会核对网络身份和隧道接口。移除本地配置不会退出已加入的网络。外部客户端的系统路由仍然有效。L2TP 和 SSTP 还可能为 PPP 对端本身添加一条主机路由。

**IKEv2 管理员设置会影响所有由 NetworkManager 管理的 strongSwan 连接。** Optinel 不会自动更改系统设置。请先阅读[隔离路由说明](/en-US/guide/vpn#ikev2-routing)，再决定是否在专用环境中启用。
