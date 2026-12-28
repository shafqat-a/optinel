# MikroTik in Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

Open **New Connection → MikroTik** or select **MikroTik** in the sidebar. Choose **Explore offline** to try the menus and edit sample records. **Connect to router** discards those edits and returns to the sign-in form.

![Optinel showing the MikroTik overview and interfaces in a test network](apple-ui/optinel-mikrotik.png)

## Connect to a router

Enter the router’s DNS name or IP address in **Connect to**. Enter the port separately. Use the address covered by the router certificate. Choose the service already configured on the router.

| Choice | RouterOS service | Default TCP port | What opens |
| --- | --- | --- | --- |
| REST · HTTPS | [www-ssl](https://manual.mikrotik.com/docs/developer-guides/rest-api/) on RouterOS 7 | 443 | Optinel |
| API-SSL | [api-ssl](https://manual.mikrotik.com/docs/developer-guides/api/) with a server certificate and modern login | 8729 | Optinel |
| Open WinBox | [winbox](https://manual.mikrotik.com/docs/cli-reference/ip/service/) | 8291 | A separately installed copy of WinBox |

1. Enter a RouterOS username and password. For a first look, use an account with read access. The [REST setup guide](https://manual.mikrotik.com/docs/developer-guides/rest-api/) describes the `read`, `api` and `rest-api` policies. Use an account with `write` only for configuration changes.
2. Under **Network**, choose **System routing** or **Require VPN**. If your VPN is offline, select **Connect VPN** beside the selector and wait for **Connected**. To add a VPN, [define or link it in VPNs](vpn.md), then refresh the list beside **Network**. Optinel blocks the session if that tunnel goes down. Changing a saved requirement takes an explicit **Save changes**.
3. The built-in client verifies the certificate against the system trust store. For a private CA, open **Certificate and WinBox → Browse** and select the trusted public CA certificates in a PEM file. This file replaces system roots for the profile. Keep it at that path. Never supply a private key.
4. Select **Connect** or press Enter in **Password**. No profile is saved by connecting. Select **+** beside **Disconnect** to open another router in its own tab. Each tab can use a different VPN, including for routers with the same address.

If only the WinBox service is available, set its port under **Certificate and WinBox** and choose **Open WinBox**. Optinel passes the address and port only. Sign in separately in WinBox. This shortcut is disabled when a VPN is required because the external process controls its own route. WinBox is optional and distributed separately.

## Save or edit a profile

**Open vault** unlocks the local store. Enter a profile name, optionally check **Include password when saving**, then select **Save router**. Select an entry in **Saved routers** to edit it. A key icon indicates a saved password. Leave the password blank to reuse it for the same destination, user, service, CA path and route. Enter a fresh password when changing any of those settings. Uncheck the box and save to forget a password. **Remove profile** removes the local entry after confirmation. It leaves the router configuration intact.

Saved profiles use the [local vault](vault-security.md) and stay on this device. Reload the saved list after changes in a different tab. Passwords are optional. Profiles and column layouts are separate, so removing a profile keeps the table layout.

## Work with tables

- Select **Columns**, toggle fields, then use the left and right arrows to arrange them. **Apply columns** saves the layout locally for that menu across routers. At least one field must remain visible. **Reset to defaults** restores the initial selection when you apply it.
- Click a heading to sort ascending, descending or return to router order. **Filter rows** searches the received fields, including hidden ones. Use the horizontal scrollbar on narrower windows and **Previous** or **Next** for lists over 64 rows.
- Select a row for details. Use **Edit** or double-click a writable row. **Review change** shows the intended router, record and changed fields. Check them before applying. Removing a record from the router requires a separate confirmation.
- The active view refreshes every five seconds. Selecting a row, opening the editor or choosing columns pauses automatic updates. **Auto · 5s** switches to manual refresh. Interface **Rx rate** and **Tx rate** use two traffic samples, so missing or reset counters show a dash.

| Menu | Available changes for supported static records |
| --- | --- |
| IP addresses, routes, DHCP leases, ARP, VLANs, address lists, simple queues, static DNS | Add, edit, enable, disable and remove. DNS edits apply to address records. |
| Interfaces, bridges, firewall filters, NAT | Edit selected fields, enable and disable. Rule order and actions stay unchanged. |
| Identity | Edit the router name. |
| Bridge ports, WiFi registrations, IPv6 addresses, health, packages, log | Inspect records. Dynamic entries throughout the app are read-only. |

## Before changing a real router

RouterOS applies writes immediately. Keep an independent way to recover access, especially when changing an interface, address, route or firewall rule. Optinel checks the displayed configuration against a new read before changing an existing record. Other administrators can still change the router between that read and the write. There is no automatic rollback or Safe Mode. If a write is interrupted, refresh and verify the router before trying again. Optinel never retries a write automatically.

## If the connection fails

- **No response** — check the [service, port and allowed client addresses](https://manual.mikrotik.com/docs/cli-reference/ip/service/), management firewall and selected network. Keep management access on a [trusted management network or VPN](https://manual.mikrotik.com/docs/getting-started/securing-your-router/).
- **TLS verification failed** — verify the service certificate, expiry, trust chain and DNS or IP subject alternative name. An anonymous TLS configuration cannot authenticate the router. Cleartext HTTP and the unencrypted API are unsupported.
- **Login failed** — check the account and group policies. API-SSL uses the username and password login over TLS. Legacy challenge login is unsupported.
- **Menu unavailable** — availability depends on RouterOS version, packages and permissions. For example, WiFi uses `/interface/wifi/registration-table`. There is no discovery, MAC login or general command console in this view.
- **Large replies** — one reply is limited to 4 MiB and 8,192 records, with a 32 KiB limit on individual words. Local filtering and paging happen after the read.
