# Linux VPN integration tests

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

Run from the repository root. The Python checks use synthetic credentials and responses. The network tests run in temporary Linux namespaces. They never need production VPN accounts.

## Fast checks

```bash
python3 -I crates/optinel_vpn/provider/test_provider.py
python3 -I crates/optinel_vpn/provider/test_networks.py
python3 -I scripts/test-vpn-helper.py
cargo +1.97.0 --config .cargo/english.toml test --locked -p optinel_vpn
```

The helper check uses Bubblewrap. The Rust suite leaves the privileged WireGuard case for the routing script below.

## Tunnel checks

Use a normal account with noninteractive sudo access on a trusted Linux test machine. The scripts create new network, mount and PID namespaces. The gateway harness provides temporary system configuration, D-Bus, NetworkManager, generated certificates and credentials, and a server in a second network namespace. Its client verifies that an unprivileged TCP socket bound to the selected interface reaches the peer and that the ordinary route to that destination is unchanged.

```bash
scripts/test-vpn-routing.sh
scripts/test-vpn-networkmanager.sh
scripts/test-vpn-gateways.sh l2tp
scripts/test-vpn-gateways.sh ikev2
scripts/test-vpn-gateways.sh sstp
scripts/test-vpn-gateways.sh anyconnect
```

The first script tests overlapping addresses on three WireGuard tunnels, DNS and loss of one interface. The second tests volatile profiles, two saved WireGuard profiles with the same name, reconnects and stale disconnect requests, OpenVPN when installed, and simulated Tailscale and ZeroTier membership on real TUN/TAP devices. The four traffic tests exercise the NetworkManager plugins. L2TP, IKEv2 and SSTP each repeat the TCP test using a saved NetworkManager connection. SSTP and AnyConnect also try an unrelated CA before using the test CA.

The gateway harness targets Ubuntu 26.04 with a merged `/usr`. It needs Python 3, PyGObject, `gir1.2-nm-1.0`, iproute2, util-linux, D-Bus, NetworkManager, OpenSSL, `/dev/net/tun` and PPP support for L2TP and SSTP. The IPsec cases use the packaged strongSwan configuration templates under `/usr/share/strongswan/templates/config`.

| Case | Client | Local server |
| --- | --- | --- |
| `l2tp` | NetworkManager-l2tp and strongSwan | strongSwan starter and xl2tpd |
| `ikev2` | NetworkManager-strongSwan and charon-nm | strongSwan starter with EAP-MSCHAPv2 support |
| `sstp` | NetworkManager-sstp and sstp-client | [accel-ppp 1.15.0](https://github.com/accel-ppp/accel-ppp/releases/tag/1.15.0) built for `/usr` with SSTP, TLS, CHAP secrets and MSCHAPv2 |
| `anyconnect` | NetworkManager-openconnect, OpenConnect and vpnc-scripts | ocserv |

To avoid installing server packages on the test computer, supply an optional second argument with a **trusted** staging directory containing the extra `/usr` files. The script copies its contents into a temporary filesystem as root and uses a read-only overlay. Include all required libraries. Only use packages or builds you trust to run as root.

```bash
scripts/test-vpn-gateways.sh anyconnect /path/to/staged/usr
```

The IKEv2 test uses [the isolation policy](../linux/zz-optinel.conf) only inside its disposable system. Read the [VPN guide](../../docs/vpn.md#ikev2-routing) before considering an administrator configuration change on a workstation. These tests do not certify vendor gateways, real MFA flows or Windows logon.

## Optional OpenConnect sign-in checks

Use the original [OpenConnect 9.12 test servers](https://gitlab.com/openconnect/openconnect/-/tree/v9.12/tests) in the staged directory. Put `fake-fortinet-server.py`, `fake-gp-server.py` and `fake-f5-server.py` under `share/optinel-test/` inside that directory. Supply Flask and its dependencies for the system Python. This was tested with Flask 3.1 and Werkzeug 3.1.

```bash
scripts/test-vpn-gateways.sh fortinet /path/to/staged/usr
scripts/test-vpn-gateways.sh gp /path/to/staged/usr
scripts/test-vpn-gateways.sh f5 /path/to/staged/usr
```

The harness checks each fixture’s SHA-256 digest, adjusts the temporary copy for current Werkzeug cookie handling and runs it as an unprivileged user. The real client must return temporary sign-in details. The installed NetworkManager plugin must then reach the correct tunnel endpoint and report the server’s deliberate refusal. The GlobalProtect fixture keeps its test session in memory for one follow-up request with the issued authentication cookie. This lets the fixture verify the settings when NetworkManager starts a separate client process. The Fortinet case also checks the requested realm and rejection of a password-only attempt when a second factor is required. These fixtures do not carry VPN traffic.
