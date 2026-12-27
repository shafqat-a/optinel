# Using VPNs in Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

You can open the same private address through different networks at the same time. In this example, two RDP sessions reach `10.20.0.12:3390` through Client East and Dev Lab. An SSH session reaches `10.20.0.12:2222` through Office WG. These screenshots come from an isolated Linux test with sample connections.

![Two RDP sessions and an SSH session each using a different VPN](apple-ui/optinel-multi.png)

## Define a VPN

1. Click the **shield** in the left sidebar and choose **New VPN**. You can also choose **New Connection → VPN**.
2. Enter a unique **Profile name** and select **VPN type**. If NetworkManager lists a matching connection, **Profile source** lets you choose **Define in Optinel** or **Link · name**. Linked profiles are started and stopped in the system network settings.
3. Enter the gateway and provider details, or import a supported WireGuard `.conf` or OpenVPN `.ovpn` file. Choose **Ask when connecting** or a **Keychain** entry where available. Keep the VPN credentials separate from the SSH or desktop credentials.
4. Under **Allowed networks**, enter the destination networks in CIDR notation, separated by commas. For example, `10.20.0.0/16` includes `10.20.0.12`. If the server is named, provide up to three **VPN DNS** addresses inside the allowed networks or use DNS supplied by the tunnel. Name resolution for a routed session stays on that tunnel.
5. Select **Check fields**, then **Save VPN**. Saving leaves the VPN offline. Use **Connect** on its row to start it independently.

![New WireGuard profile with an import option and authentication choices](apple-ui/optinel-create.png)

Optinel stores local profile metadata under `vpn/profiles.json` in the application data directory. On Linux, the catalog is written with owner-only permissions. An import keeps the original file path and a fingerprint. Keep the file and its referenced certificates and keys in place. Import it again after editing it. WireGuard import supports one peer. OpenVPN import supports a single TLS client endpoint. Unsupported directives, shell hooks and password files are rejected.

## Choose a route for a saved SSH or RDP connection

Select **Network route** in the connection editor, or click the rule on the **Remote connections** row in the VPN tab.

| Rule | When the connection opens |
| --- | --- |
| **System routing** | Use the computer’s current routes. An existing system VPN may carry traffic. This is the default for older connections. |
| **Ask every time** | Choose a VPN for just this session. Opening the same saved connection again lets you pick another VPN. New SSH and RDP forms default to this rule. |
| **Require VPN · name** | Only that saved VPN can be used. If it is offline, choose **Connect both** to start it first, or cancel. A missing or unavailable VPN blocks the connection. |

[See the VPN picker](apple-ui/optinel-picker.png) · [See a required VPN](apple-ui/optinel-required.png)

A profile rename keeps the rule attached to the same VPN. Changing the saved rule for an open connection prompts you before closing its tabs. To route two tabs differently, leave **Ask every time** selected and choose a VPN each time you connect.

## If a tunnel drops

Optinel marks its sessions **Blocked**. The other tunnels and their sessions stay connected. Check the named tunnel, gateway, allowed networks and VPN DNS. Select **Reconnect** to start a new session. The app enforces a required profile again and prompts again for a one-time choice. Closing a remote tab leaves its VPN connected. To intentionally stop an app-managed tunnel, use **Disconnect** and review the affected sessions.

![Dev Lab is offline and its RDP session is blocked. The other sessions remain connected.](apple-ui/optinel-drop.png)

## Linux support

The 12 choices in the editor have different connection requirements. Linux routing uses NetworkManager, Python 3 with PyGObject and the NetworkManager bindings, and iproute2. The desktop must allow the current user to activate the chosen provider.

| VPN type | How to use it |
| --- | --- |
| WireGuard | Define one peer or import a configuration. NetworkManager handles WireGuard directly. |
| OpenVPN | Define the server, transport and CA, or import a TLS client profile. Requires the OpenVPN plugin. |
| L2TP/IPsec | Enter the gateway, account, password and IPsec pre-shared key. Requires the L2TP plugin. |
| Cisco AnyConnect, GlobalProtect, Ivanti / Pulse, OpenConnect | Requires the OpenConnect plugin and a compatible desktop sign-in agent. Gateway policies and authentication support vary. |
| IKEv2/IPsec, SSTP, Fortinet SSL VPN | Link a compatible, already active NetworkManager connection. Optinel must be able to identify a unique tunnel interface. |
| Tailscale, ZeroTier | You can save the profile. Per-session routing is unavailable for these managed networks. |

RDP through a VPN requires the RDP provider, Python 3 and bubblewrap. It uses a TCP relay in a private network namespace. A separate RD Gateway and external SSH `ProxyCommand` cannot be used with an enforced VPN. A linked system profile retains its existing system routes. The app cannot undo system-wide routing changes made by another VPN client.

The Linux test setup exercised three simultaneous WireGuard tunnels, OpenVPN with TLS, interactive SSH and RDP to xrdp. Windows login, enterprise MFA and the remaining provider gateways still need testing in their own environments.

[Back to Optinel](../README.md) · [Design reference and interactive preview](design/vpn/README.md)
