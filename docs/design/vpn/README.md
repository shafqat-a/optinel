# VPN connections in Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

**Design reference** · [Open the interactive preview](preview.html) · [Review the six-page PDF](../../../output/pdf/Optinel-VPN-Design.pdf) · [See the route picker](choose.png) · [See a dropped VPN](blocked.png)

Create VPN profiles in Optinel, keep several connected, and choose which tunnel each SSH or RDP session must use. A connection can require a named VPN every time. Selecting a route for one session must leave other sessions and the laptop’s default route alone.

The [preview](preview.html) runs entirely in memory. It uses fictional addresses and simulates every connection, import, and failure. Use sample values only. Reset or reload to restore the examples. For the working Linux feature, see [Using VPNs in Optinel](../../vpn.md).

![Optinel showing three VPNs connected and different routes for two desktops with the same address](overview.png)

## Try the design

1. Choose **Connect** beside **Client desktop**. Pick **Client East** and connect. Both desktops use `10.20.0.12`. Office desktop goes through Office, while Client desktop goes through Client East. Build server uses Dev Lab.
2. Choose **Simulate VPN drop → Office**. Office desktop becomes **Blocked**. The other desktop and the SSH session remain connected.
3. Choose **Reconnect → Simulate failure**. No alternative route is tried. Choose **Retry → Connect both** to recover.
4. Choose **New VPN → WireGuard → Import sample .conf**. Review the sample in **VPN peer and DNS**, rename the profile, and save it. Choose **Add SSH or RDP → Require VPN** to assign it to a new connection.

## Saved rules and live sessions

The connection editor has one **Network route** setting. On the connections screen, the route column shows the saved rule. The status column shows the actual path of the open session. Click a tab to inspect the destination, rule, and live route together.

| Saved rule | What happens when the user connects | After a failure |
| --- | --- | --- |
| **System routing** | Use the laptop’s current network rules. An existing system VPN may carry traffic. | Report the normal connection error. Never imply a particular VPN was enforced. |
| **Ask every time** | Show connected and offline VPNs with their names, types, and status. Require an explicit choice. The choice belongs only to this session. | Stop if that VPN fails. A new user-initiated attempt asks again. |
| **Require VPN** | Resolve the saved VPN by its stable ID and show its name with a lock. An offline VPN prompts **Connect both** or **Cancel**. | Block on a missing profile, refusal, failed authentication, unavailable route, or drop. Never silently substitute another route. |

Keep existing SSH and RDP entries on **System routing** when upgrading. The preview starts new entries on **Ask every time**. If no VPN exists, offer **New VPN** from the connection editor. Creating a VPN this way returns to the unfinished form with its values preserved.

![The saved Office desktop rule requires the Office VPN](required.png)

### Everyday actions

- **Create and edit.** Open **New Connection → VPN** or **New VPN**. Choose a type, enter the endpoint and provider-specific details, then select the authentication source. Save without connecting. No manual setup in the laptop’s network settings is required for native profiles.
- **Connect and share.** A VPN can be connected independently or started by a dependent session. If it is already connected, reuse it. If two sessions request it together, run one sign-in flow. A user can cancel one waiting session without cancelling the other.
- **Close or disconnect.** Ending a remote session leaves the VPN up. Disconnecting a VPN lists every affected session and requires confirmation. Cancelling keeps everything running. An unexpected drop blocks affected sessions immediately.
- **Rename or remove.** Renaming a VPN preserves its links. Disconnect before changing its network settings. Block deletion while any saved connection requires it and list the connections to reassign. If a linked profile goes missing after a sync or restore, offer to re-link it before connecting.
- **Change a live route.** Confirm before ending the current session to save a new rule. Reconnect explicitly. Do not migrate a live SSH or RDP transport between tunnels.

## VPN profiles

The editor has **12 setup choices**. They include protocol types, enterprise login presets, and managed networks. Several presets may share one provider. These are proposed setup forms. Real compatibility must be verified for each provider, operating system, and authentication method.

![VPN profile editor with an imported WireGuard example](new-vpn.png)

| Setup choice | Main fields in the proposed editor |
| --- | --- |
| **WireGuard** | Import `.conf` or enter a tunnel address, peer public key, endpoint, allowed networks, DNS, and a private-key reference. [WireGuard setup](https://www.wireguard.com/quickstart/) |
| **OpenVPN** | Import `.ovpn`, review server, transport, trust certificates, and client authentication. [OpenVPN profile import](https://openvpn.net/connect-docs/import-profile/) |
| **L2TP/IPsec** | Gateway, username, optional domain, and a separate IPsec credential or certificate. [NetworkManager VPN providers](https://networkmanager.dev/docs/vpn/) |
| **IKEv2/IPsec** | Gateway, server identity, trust certificate, and EAP or certificate credentials. [strongSwan settings](https://docs.strongswan.org/docs/latest/features/networkManager.html) |
| **SSTP** | Server, username, domain, and gateway trust. Require provider validation before enabling session routing. [Provider status](https://networkmanager.dev/docs/vpn/) |
| **Cisco AnyConnect** | Gateway, group, and supported browser or credential sign-in. [OpenConnect protocols](https://www.infradead.org/openconnect/protocols.html) |
| **GlobalProtect** | Portal, gateway selection, and provider sign-in. [OpenConnect protocols](https://www.infradead.org/openconnect/protocols.html) |
| **Ivanti / Pulse** | Server, realm, and supported sign-in method. [OpenConnect protocols](https://www.infradead.org/openconnect/protocols.html) |
| **Fortinet SSL VPN** | Gateway and port, realm, and a sign-in challenge. Verify the specific gateway and provider before enabling routing. [Provider limitations](https://networkmanager.dev/docs/vpn/) |
| **OpenConnect** | Gateway, compatible protocol, authentication group, and credentials for other supported deployments. [OpenConnect protocols](https://www.infradead.org/openconnect/protocols.html) |
| **Tailscale** | Select a tailnet and device identity, then sign in through the provider. [Tailscale quickstart](https://tailscale.com/docs/how-to/quickstart) |
| **ZeroTier** | Network ID, device name, and membership approval. [ZeroTier setup](https://docs.zerotier.com/start/) |

**Provider availability.** Creating a profile, starting its tunnel, and enforcing a route for one session are separate capabilities. If a provider can only manage membership or cannot isolate a session, label it unavailable in the picker and explain why. A green VPN status alone is insufficient. The preview illustrates these limits with Tailscale, ZeroTier, SSTP, and Fortinet. Real support depends on the installed provider and verified route behavior.

**Authentication.** Use Optinel’s Keychain for secret references or prompt when connecting. Keep VPN and destination credentials separate. Handle browser sign-in, MFA, and certificate prompts before starting SSH or RDP. The proposed import flow reviews certificates, routes, DNS, and embedded credentials before saving. Never execute imported scripts or silently accept changes to the system default route. Keep raw secrets out of logs, exports, screenshots, and synced connection metadata.

## Connection lifecycle

1. Resolve the saved rule. For an explicit VPN, look up its stable profile ID. For a one-time choice, record the selected profile on this session only.
2. Verify that the provider can isolate the requested session. Obtain permission to start an offline profile. Show **Connecting**, **Waiting for sign-in**, **Connected**, **Offline**, or **Failed**, with a cancel action and an actionable reason on failure.
3. Establish the VPN and verify a usable route to the target. For a hostname, use the selected network’s DNS. If the name cannot be resolved there or the target is outside permitted routes, stop before sending destination credentials.
4. Start the remote transport inside the selected network. Cover both IPv4 and IPv6, SSH reconnects and child channels, RDP TCP and UDP, and any required jump server, proxy, or gateway. If a transport cannot honor the policy, explain the limitation and block it.
5. Display the actual route in the session details and on the connection row. For a drop, revoke the affected transport immediately, show **Blocked**, and keep other networks running. Recheck the rule and the live route before reconnecting, including after sleep or session restoration.

### Isolation requirements

| Record | Information that must remain distinct |
| --- | --- |
| VPN profile | Stable ID, name, kind, endpoint, provider settings, Keychain references, and configuration revision. A display name or interface number alone is insufficient. |
| Saved SSH or RDP entry | Destination, authentication reference, and one rule. Only **Require VPN** persists a VPN ID. |
| Live VPN | Profile ID, active tunnel instance, readiness, DNS and route capabilities, and dependent sessions. |
| Live remote session | Saved entry ID, chosen route, current tunnel instance, and observed transport state. Multiple windows may share a tunnel without sharing a connection. |

Two sites may both have a server at `10.20.0.12`. Session reuse, DNS caches, host trust decisions, and reconnects must distinguish their network contexts. A replacement tunnel needs a fresh binding even if the profile name is unchanged. Keep identity verification enabled. Do not reuse an SSH channel, trust exception, or RDP gateway from another network just because the endpoint matches.

Optinel already has saved connections, SSH jump and proxy settings, RDP gateway settings, and an SSH session cache. Treat the VPN as a prerequisite for the entire route. Preserve the existing transport settings within that route. Review [the connection model](../../../crates/core/src/storage/models.rs), [RDP settings](../../../crates/core/src/storage/rdp_settings/mod.rs), and [SSH connection identity](../../../crates/ssh/src/connection_key.rs) for the implementation.

## Acceptance checks for a real build

| Scenario | Expected result |
| --- | --- |
| Define a VPN in Optinel, close the app, then reopen it | The profile and saved rules survive. No VPN starts merely because a profile exists. |
| Three active VPNs and two desktops using the same IP | Both destinations are reached through their selected tunnels. Independent checks at each test endpoint confirm the route. |
| Ask every time | Cancelling opens no session. Two successive connections may choose different VPNs without changing the entry. |
| A required VPN is offline | Cancel leaves both connections closed. Accept starts the VPN first and connects to the target only after the route is verified. |
| Invalid credentials, cancelled MFA, DNS failure, or missing provider | Show a specific error and retry action. No destination lookup or connection escapes onto another interface. |
| A tunnel drops during a session, including an RDP UDP stream | Block all traffic for that session immediately. No fallback packets leave by another path. Unrelated sessions continue. |
| Two sessions share a VPN | One sign-in is sufficient. Closing either session leaves the other and the tunnel active. Disconnect warns about the remaining session. |
| Rename, delete, restore, or edit | The link survives a rename. Referenced profiles cannot be deleted silently. Missing links and changed routes need an explicit decision. |
| Suspend, resume, or reconnect | Verify the current tunnel instance before resuming traffic. A VPN name or a cached connected state is insufficient. |
| Existing connections, keyboard use, and accessibility | Existing connections retain system routing. Selection and dialogs work by keyboard, the route is readable without color, and controls remain reachable at enlarged zoom. |

The preview demonstrates the interactions with sample data. The Linux implementation has separate [tests and provider limits](../../vpn.md).
