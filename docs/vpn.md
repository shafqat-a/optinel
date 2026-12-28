# Using VPNs in Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

You can open the same private address through different networks at the same time. In this example, two RDP sessions reach `10.20.0.12:3390` through Client East and Dev Lab. An SSH session reaches `10.20.0.12:2222` through Office WG. These screenshots come from an isolated Linux test with sample connections.

![Two RDP sessions and an SSH session each using a different VPN](apple-ui/optinel-multi.png)

For credentials stored in [LastPass](lastpass.md) or [1Password](onepassword.md), create a local Keychain link first. Choose **Keychain** in the VPN editor, then select the linked password field. The login for the SSH or RDP destination can use a different item.

In [MikroTik](mikrotik.md), select **Require VPN** under **Network**. If the VPN is offline, select **Connect VPN** before connecting to the router. Each router tab has an independent session. A saved required route must be explicitly changed and saved before connecting through another network.

## Connect a saved system VPN

Open **VPNs** using the shield in the sidebar. Select **Connect** on an offline **System VPN**. NetworkManager uses the existing connection and handles any sign-in prompt. Optinel can also detect a VPN you started from the desktop.

- **Connected** means Optinel found the active tunnel and verified its interface. You can use it for SSH, RDP or MikroTik.
- **Unavailable** means the link, service or provider needs attention. Read the message below the row. If the saved connection changed, use **Edit VPN** to link it again.
- **Blocked** means the system tunnel is active but Optinel could not verify the route. Check the interface before relying on it.
- **Disconnect** stops the system VPN for other apps too. Review the affected sessions and confirm. The saved NetworkManager connection stays in place.

Linked VPNs keep their system routes. A full-tunnel VPN can change how other apps reach the internet. For isolated routes, define a VPN in Optinel instead.

## Define a VPN

1. Click the **shield** in the left sidebar and choose **New VPN**. You can also choose **New Connection → VPN**.
2. Enter a unique **Profile name** and select **VPN type**. If NetworkManager lists a matching connection, **Profile source** lets you choose **Define in Optinel** or **Link · name**. A link uses the existing system profile and its credentials.
3. For a linked profile, skip to **Allowed networks**. Otherwise, enter the gateway and provider details or import a supported WireGuard `.conf` or OpenVPN `.ovpn` file. Choose **Ask when connecting** or a **Keychain** entry where available. Keep the VPN credentials separate from the SSH or desktop credentials.
4. Under **Allowed networks**, enter the destination networks in CIDR notation, separated by commas. For example, `10.20.0.0/16` includes `10.20.0.12`. If the server is named, provide up to three **VPN DNS** addresses inside the allowed networks or use DNS supplied by the tunnel. Name resolution for a routed session stays on that tunnel.
5. Select **Check fields**, then **Save VPN**. Saving does not start a VPN. Choose **Connect** on the saved row. For Tailscale or ZeroTier, connect in the respective client and choose **Refresh**.

![New WireGuard profile with an import option and authentication choices](apple-ui/optinel-create.png)

Optinel stores local profile metadata under `vpn/profiles.json` in the application data directory. On Linux, the catalog is written with owner-only permissions. An import keeps the original file path and a fingerprint. Keep the file and its referenced certificates and keys in place. Import it again after editing it. WireGuard import supports one peer. OpenVPN import supports a single TLS client endpoint. Unsupported directives, shell hooks and password files are rejected.

## Choose a route for a saved SSH or RDP connection

Select **Network route** in the connection editor, or click the rule on the **Remote connections** row in the VPN tab.

| Rule | When the connection opens |
| --- | --- |
| **System routing** | Use the computer’s current routes. An existing system VPN may carry traffic. This is the default for older connections. |
| **Ask every time** | Choose a VPN for just this session. Opening the same saved connection again lets you pick another VPN. New SSH and RDP forms default to this rule. |
| **Require VPN · name** | Only that saved VPN can be used. If it is offline, choose **Connect both** to start a linked or app-defined VPN before opening the session. A missing or unavailable VPN blocks the connection. |

[See the VPN picker](apple-ui/optinel-picker.png) · [See a required VPN](apple-ui/optinel-required.png)

A profile rename keeps the rule attached to the same VPN. Changing the saved rule for an open connection prompts you before closing its tabs. To route two tabs differently, leave **Ask every time** selected and choose a VPN each time you connect.

## Find the right session

Each routed tab shows the VPN it opened with. When space is tight, inactive tabs show a shield. Hover over a tab to see the VPN name, type and route rule. The tab badge and **VPNs → Remote connections** show the current status. You can also search **Tabs** by VPN name. For split terminals the main tab follows the focused pane.

In **VPNs → Remote connections**, the tab and pane numbers identify sessions even when they have the same host and VPN. Select the arrow beside **End session** to jump to that exact tab or pane. **End session** closes only that session and its attached tools. The VPN stays available to other sessions.

To reconnect a disconnected SSH terminal, press **Enter**. **Duplicate Tab** and **Split Right** also start independent sessions. With **Ask every time** you can choose a different VPN. With **Require VPN** the same profile is required. Canceling the picker leaves the original session alone. If the saved route has changed, reopen the connection from the library.

Fullscreen RDP windows include the selected VPN in the window title so you can tell two sessions to the same address apart.

After a restart, SSH and RDP tabs that use a VPN stay offline until you reconnect. Press **Enter** in an SSH terminal or select **Reconnect** in an RDP tab. Optinel checks the VPN rule before asking for SSH credentials. With **Ask every time**, pick a VPN again. With **Require VPN**, Optinel uses the required profile. Canceling keeps the tab disconnected. Other tabs keep their own routes.

The same private IP can lead to different servers on different VPNs. Optinel checks SSH host keys separately for each VPN. Verify the fingerprint for the server on the selected network. When you reconnect through another VPN, the attached SFTP panel clears the previous file list and loads the new server’s files. A separate file server you selected manually keeps its own connection.

## If a tunnel drops

Optinel marks its sessions **Blocked**. The other tunnels and their sessions stay connected. Check the named tunnel, gateway, allowed networks and VPN DNS. Select **Reconnect** to start a new session. The app enforces a required profile again and prompts again for a one-time choice. Closing a remote tab leaves its VPN connected. To stop a linked or app-defined VPN, use **Disconnect** and review the affected sessions.

![Dev Lab is offline and its RDP session is blocked. The other sessions remain connected.](apple-ui/optinel-drop.png)

## Linux support

The editor offers 12 VPN types. Linux needs Python 3, PyGObject, the NetworkManager bindings and iproute2. Optinel starts VPNs through NetworkManager with the signed-in user’s permissions. Tailscale and ZeroTier use their own running clients.

| VPN type | What to enter | What starts it |
| --- | --- | --- |
| WireGuard | One peer, or import a `.conf` file. | NetworkManager |
| OpenVPN | Server, transport, CA and account, or import a TLS client `.ovpn` file. | OpenVPN plugin |
| L2TP/IPsec | Gateway, account, optional domain, password and separate IPsec pre-shared key. | L2TP plugin |
| SSTP | Gateway, account, optional domain and a PEM CA file if your server uses a private CA. | SSTP plugin |
| IKEv2/IPsec | Gateway, server identity, EAP username and password, and optional CA. | strongSwan plugin with isolated routing, or a linked system VPN |
| Fortinet SSL VPN | Gateway with optional port, for example `vpn.example.org:10443`. Enter the realm if needed. | OpenConnect with Fortinet support |
| Cisco AnyConnect, GlobalProtect, Ivanti / Pulse | Gateway or portal and the sign-in details from your administrator. | OpenConnect plugin |
| OpenConnect | Choose AnyConnect, GP, Pulse, NC, F5, Array or Fortinet. | OpenConnect plugin |
| Tailscale | Tailnet name or DNS suffix and an optional local device name. | Sign in with Tailscale |
| ZeroTier | 16-digit hexadecimal network ID and optional 10-digit local node ID. | Join the network in ZeroTier and wait for approval |

### Sign in with OpenConnect

On Ubuntu the client and plugin packages are `openconnect`, `network-manager-openconnect` and `vpnc-scripts`. The desktop dialog may also need `network-manager-openconnect-gnome` and a compatible NetworkManager secret agent.

* **Ask when connecting** prompts for the VPN password. **Keychain** retrieves a saved entry. Both use the OpenConnect client for password sign-in. Optinel passes the short-lived session credentials to a temporary NetworkManager connection.
* Choose **Desktop sign-in** if your gateway asks for browser approval or a second factor. Complete the request in the provider dialog. Supported prompts vary with the gateway and desktop agent. See the [OpenConnect protocol guide](https://www.infradead.org/openconnect/manual.html) and [Fortinet notes](https://www.infradead.org/openconnect/fortinet.html).

### IKEv2 routing

You can link a compatible IKEv2 system connection and start it in Optinel. Optinel needs a unique XFRM interface. For an app-defined profile, [strongSwan’s NetworkManager daemon](https://docs.strongswan.org/docs/latest/features/networkManager.html) must leave route installation to NetworkManager.

**Administrator setup affects all NetworkManager strongSwan connections.** Review existing profiles before making any change. Optinel never installs this configuration. On a dedicated setup, use the [provided settings](../scripts/linux/zz-optinel.conf) as `/etc/strongswan.d/zz-optinel.conf`, owned by root with mode `0644`. The root-owned main file `/etc/strongswan.conf` must end with an active `include strongswan.d/*.conf` line. The snippet must load last. The files and folder must be protected from group and other writes. Apply the policy in a fresh VPN session and refresh the profile. Optinel blocks the route if the policy is missing or unexpected routes appear.

### How sessions stay separate

Optinel checks the tunnel interface and routing rules before opening the session. Enter a VPN DNS server for private hostnames when the tunnel supplies none. Optinel blocks a hostname lookup if no permitted DNS server is available. It never retries a required connection on the system route.

For Tailscale and ZeroTier, use **Refresh** to check the external client. The local user needs read access to `tailscale status --json` or `zerotier-cli -j info` and `zerotier-cli -j listnetworks`. Optinel checks membership, addresses and the matching TUN or TAP interface. Removing a profile leaves the external network in place.

A linked or externally managed VPN keeps its system routes. For L2TP and SSTP the kernel may add a host route to the PPP peer itself. App-defined destination networks use a separate routing table for each tunnel. If the operating system or plugin cannot provide the expected interface, the connection is blocked.

RDP through a VPN requires the RDP provider, Python 3 and bubblewrap. It uses a TCP relay in a private network namespace. A separate RD Gateway and external SSH `ProxyCommand` cannot be used with an enforced VPN.

### What was tested

* **Tunnel traffic.** WireGuard, OpenVPN, L2TP/IPsec, IKEv2, SSTP and AnyConnect passed traffic between isolated Linux peers. We opened SSH and xrdp sessions over three WireGuard tunnels at once.
* **Enterprise sign-in.** The Fortinet, GlobalProtect and F5 test servers verified OpenConnect sign-in and the handoff to NetworkManager. Each server then refused the tunnel by design. The installed NetworkManager dialog also completed a simulated Fortinet second-factor challenge.
* **Managed networks.** Tailscale and ZeroTier tests used synthetic membership reports and Linux TUN/TAP interfaces.

These tests leave live enterprise gateways, company MFA, Windows logon and real managed-network accounts unverified.

We also opened **Office desktop** twice at the same IP and port. The **Via** labels show which VPN each session used. We checked that one TCP socket used WireGuard and the other used AnyConnect. Disconnecting AnyConnect blocked only the session through **Gateway South**. The **Client East** session stayed connected.

![Office desktop connected through Client East using WireGuard and through Gateway South using AnyConnect](apple-ui/optinel-mixed.png)

[Gateway test instructions](../scripts/vpn-lab/README.md) · [Back to Optinel](../README.md) · [Design notes](https://github.com/shafqat-a/optinel/tree/optinel/docs/design/vpn) · [Interactive preview](design/vpn/preview.html)
